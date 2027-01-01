//! Options are responses to the current getter, never independent model edits.
use super::*;
use InteractiveCommand as Cmd;
mod construction;
mod edges;
mod extrusion;
mod selection;
mod shortcuts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Mode {
    pub token: &'static str,
    pub key: Option<char>,
    toggle: Option<bool>,
}

impl Mode {
    fn value(self, toggle: bool) -> String {
        match self.toggle {
            None => self.token.to_owned(),
            Some(value) => format!(
                "{}={}",
                self.token,
                if value ^ toggle { "Yes" } else { "No" }
            ),
        }
    }

    fn modified(self) -> bool {
        // A number, relative coordinate or world coordinate must always be typeable.
        self.key
            .is_some_and(|key| key.is_ascii_digit() || matches!(key, 'R' | 'W'))
    }

    fn shortcut(self) -> String {
        let Some(key) = self.key else {
            return String::new();
        };
        if self.modified() {
            format!("Alt+{key}")
        } else {
            key.to_string()
        }
    }
}

#[derive(Default)]
struct Options(Vec<Mode>);

impl Options {
    fn add(&mut self, tokens: &[&'static str]) {
        self.allowed(tokens, |_| true);
    }

    fn allowed(&mut self, tokens: &[&'static str], allowed: impl Fn(&str) -> bool) {
        for &token in tokens {
            if !allowed(token) || self.0.iter().any(|mode| mode.token == token) {
                continue;
            }
            // Prefer the initial, then a capital inside the word, then a free
            // letter. Reserve other initials so adding Bisector doesn't steal A.
            let free = |key| !self.0.iter().any(|mode| mode.key == Some(key));
            let initial = token
                .chars()
                .next()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_uppercase())
                .filter(|&c| free(c));
            let key = initial.or_else(|| {
                token
                    .chars()
                    .filter(char::is_ascii_alphabetic)
                    .filter(|letter| {
                        let c = letter.to_ascii_uppercase();
                        free(c) && !tokens.iter().any(|other| other.starts_with(c))
                    })
                    .min_by_key(|c| {
                        (
                            matches!(c.to_ascii_uppercase(), 'R' | 'W'),
                            c.is_ascii_lowercase(),
                        )
                    })
                    .map(|c| c.to_ascii_uppercase())
            });
            self.0.push(Mode {
                token,
                key,
                toggle: None,
            });
        }
    }
}

impl VibocerosApp {
    pub(in crate::app) fn prompt_modes(&self) -> Vec<Mode> {
        let mut modes = Options::default();
        self.collect_modes(&mut modes);
        // Short unit names can exhaust every letter they contain. Assign
        // spare Alt+digits only after reserving the mnemonic keys.
        if modes.0.iter().any(|m| m.key.is_none()) {
            let mut used = [false; 10];
            for digit in modes.0.iter().filter_map(|m| m.key?.to_digit(10)) {
                used[digit as usize] = true;
            }
            let mut spare = "1234567890"
                .chars()
                .filter(|c| !used[*c as usize - '0' as usize]);
            for mode in &mut modes.0 {
                if mode.key.is_none() {
                    mode.key = spare.next();
                }
            }
        }
        modes.0
    }

    fn collect_modes(&self, modes: &mut Options) {
        if self.command_line.file_path.is_some()
            || self.command_file.is_active()
            || self.selection_menu.is_some()
            || self.component_selection.has_choices()
            || self.copy_cplane_source.is_some()
            || self.fence_selection.is_some()
            || self.zoom_target.is_some()
            || self.zoom_window_pending
            || self.zoom_factor_pending.is_some()
            || self.snap_size_pending.is_some()
            || self.nested_measurement.is_some()
            || self.length_units_pending
            || self.distance_units_prompt
            || self.divide_subcurve_editor().is_some()
            || self.measuring_edge_blend_radius()
            || self.end_analysis_pick.is_some()
            || self.point_filter.is_some()
        {
            return;
        }
        if let Some(p) = &self.plane_prompt {
            modes.add(p.mode_options());
        } else if self.set_view_options_active() {
            modes.add(self.set_view_prompt.as_ref().unwrap().prompt.choices());
        } else if self.region_selection_active() {
            modes.add(&["Window", "Crossing", "InvertWindow", "InvertCrossing"]);
        } else if self.merge_face_prompt.is_some() {
            modes.add(&["MergeAllCoplanar"]);
        } else if let Some(layer) = &self.layer_prompt {
            if layer.operation.is_none() {
                modes.add(&[
                    "New", "Current", "On", "Off", "Lock", "Unlock", "Delete", "List",
                ]);
            }
        } else if self.use_extrusions_prompt {
            modes.add(&["Extrusion", "Polysurface"]);
        } else if self.remember_copy_prompt {
            modes.add(&["Yes", "No"]);
        } else if self.set_view_prompt.is_some() {
            return;
        } else if let Some(p) = &self.subcurve_prompt {
            if !p.delete && p.temporary.is_none() {
                modes.toggle("Copy", p.copy);
                modes.toggle("FromMidpoint", p.from_midpoint);
                modes.add(&[
                    if p.mode == viboceros_command::subcurve_input::SubcurveMode::Shorten {
                        "Mode=MarkEnds"
                    } else {
                        "Mode=Shorten"
                    },
                ]);
            }
            if p.locked_forward.is_some() {
                modes.add(&["Direction=Free"]);
            }
        } else if let Some(p) = &self.chain_prompt {
            modes.add(&p.mode_options());
        } else if self.edge_zoom_prompt.is_some() {
            modes.add(&["All", "Current", "Next", "Previous", "Mark"]);
        } else if let Some(p) = &self.refinement_prompt {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.curve_connect_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.curve_extend_session {
            modes.add(&p.mode_options());
        } else if let Some(p) = &self.curve_match_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.curve_seam_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.surface_seam_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.curve_boolean_prompt {
            modes.add(&p.mode_options());
        } else if let Some(p) = &self.face_create_session {
            modes.add(&p.mode_options());
        } else if let Some(crease::Prompt::Spin(p)) = &self.crease_prompt {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.sweep_session {
            modes.add(&p.mode_options());
        } else if let Some(p) = &self.sweep_two_rails {
            modes.add(&p.mode_options());
        } else if let Some(edge) = &self.edge_prompt {
            modes.edge(edge);
        } else if let Some(hole) = &self.hole_prompt {
            modes.hole(hole);
        } else if let Some(p) = &self.direction_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.distribute_session {
            modes.add(p.mode_options());
        } else if let Some(p) = &self.offset_mesh_session {
            modes.add(&p.mode_options());
        } else if let Some(p) = &self.ribbon_session {
            modes.add(p.mode_options());
        } else if let Some(s) = &self.offset_surface_session {
            modes.add(&s.mode_options());
        } else if let Some(s) = &self.orient_points_session {
            modes.toggle("Copy", s.options.copy);
            modes.add(s.scale_options());
        } else if let Some(s) = &self.curve_offset_session {
            modes.add(&s.mode_options());
        } else if let Some(prompt) = &self.intersection_prompt {
            modes.add(prompt.mode_options());
        } else if let Some(pending) = &self.object_prompt {
            if let Some(s) = &pending.mesh_from_lines {
                modes.add(s.mode_options());
            } else if pending.description.command == "Ribbon" {
                let getter = self.ribbon_source_getter();
                if getter.is_none() {
                    modes.add(&["SubCrv"]);
                }
                modes.add(ribbon::modes(getter, self.commands.ribbon_options().loose));
            } else {
                modes.selection(pending);
            }
        } else if let Some(session) = &self.curve_fillet_session {
            modes.add(session.mode_options());
        } else if let Some(session) = &self.curve_chamfer_session {
            modes.add(session.mode_options());
        } else if let Some(prompt) = self.edge_fillet_prompt {
            modes.add(&prompt.mode_options(self));
        } else if let Some(prompt) = &self.loft_prompt {
            modes.add(&prompt.mode_options());
        } else if let Some(prompt) = &self.fillet_surface_prompt {
            use viboceros_command::fillet_surface::Trim;
            let options = &prompt.options;
            modes.toggle("Extend", options.extend);
            if options.trim == Trim::Yes {
                modes.toggle("Join", options.join);
            }
            if !options.join {
                modes.allowed(&["Trim=Yes", "Trim=No", "Trim=Split"], |s| {
                    !s.ends_with(options.trim.token())
                });
            }
        } else if let Some(prompt) = self.shell_prompt {
            if !prompt.awaiting_thickness {
                modes.add(&["Thickness"]);
                modes.toggle("DeleteInput", prompt.options.delete_input);
            }
        } else if let Some(command) = self.active_command {
            self.construction_modes(command, modes);
        }
    }

    fn edit_modes(&self, cmd: Cmd, modes: &mut Options) {
        match cmd {
            Cmd::EvaluatePoint { pending, .. } => {
                use evaluate_point::OptionName;
                modes.add(match pending {
                    None => &["Label", "CoordinateSystem", "Style"],
                    Some(OptionName::CoordinateSystem) => &["World", "CPlane"],
                    Some(OptionName::Style) => &["Dot", "Leader"],
                });
            }
            Cmd::Move { start: None }
                if self
                    .translation_session
                    .as_ref()
                    .is_some_and(|s| s.normal.is_none()) =>
            {
                modes.add(&["Normal", "Vertical"]);
            }
            Cmd::Copy { start: None } => modes.add(&["Vertical", "InPlace"]),
            Cmd::Copy { .. } if self.translation_session.as_ref().is_some_and(|s| s.applied) => {
                modes.add(&["FromLastPoint", "UseLastDistance", "UseLastDirection"]);
            }
            Cmd::Mirror { start: None } => {
                modes.add(&["Copy", "3Point", "Object", "XAxis", "YAxis", "ZAxis"])
            }
            Cmd::MirrorObject
            | Cmd::Rotate3D {
                points: [_, None, _] | [None, _, _],
            } => {}
            _ if self.transform_session.is_some() => modes.add(&["Copy"]),
            Cmd::Angle {
                points: [None, _, _],
            } => modes.add(&["TwoObjects"]),
            Cmd::Distance { start, .. } => {
                modes.add(&["Units"]);
                if start.is_some() {
                    modes.add(&["Undo"]);
                }
            }
            Cmd::Points if self.points_session.is_some() => modes.add(&["Undo"]),
            Cmd::Lines | Cmd::Curve { .. } | Cmd::InterpCrv { .. } => {
                if !self.curve_points.is_empty() {
                    modes.add(&["Undo"]);
                }
                if self.curve_points.len() >= 3 {
                    modes.add(&["Close"]);
                    if cmd != Cmd::Lines {
                        modes.add(&["Sharp"]);
                    }
                }
            }
            Cmd::ProjectDirection { start: Some(_) } => modes.add(&["Undo"]),
            Cmd::RemapCPlane => modes.add(&["CPlane", "View"]),
            Cmd::Align { options, .. } if options.mode.is_none() => {
                modes.allowed(
                    &[
                        "Left",
                        "Right",
                        "Top",
                        "Bottom",
                        "HorizCenter",
                        "VertCenter",
                        "Concentric",
                        "ToLine",
                        "ToPlane",
                        "ToFitPlane",
                        "ToCurve",
                    ],
                    |name| {
                        name != "ToFitPlane"
                            || self.document.selected_object_count() >= 3
                            || self.document.selected_control_points().next().is_some()
                            || self.has_alignment_components()
                    },
                );
            }
            _ => modes.extrusion(cmd, self),
        }
    }
}
