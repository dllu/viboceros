//! Command editing, completion, and recall, independent of modeling state.
use super::*;
mod completion;
mod hints;
mod history;
mod modes;
pub(super) use completion::available_commands;
#[cfg(test)]
pub(super) use completion::command_completions;

pub(super) fn input_id() -> egui::Id {
    egui::Id::new("main_command_input")
}

#[derive(Default)]
pub(super) struct CommandLineState {
    history: history::History,
    responding: bool,
    held_mode_key: Option<egui::Key>,
    completion: completion::CompletionState,
    completion_cursor: Option<usize>,
    pub(super) file_path: Option<shortcuts::FileAction>,
}

impl CommandLineState {
    pub fn load() -> (Self, Option<String>) {
        let (history, error) = history::History::load(history::default_path());
        (
            Self {
                history,
                ..Self::default()
            },
            error,
        )
    }

    pub fn remember(&mut self, input: &str) -> Option<String> {
        self.completion.reset();
        self.history.remember(input).err().map(|error| {
            format!(
                "Command history could not be saved; recall remains available this session: {error}"
            )
        })
    }
}

impl VibocerosApp {
    pub(super) fn has_command_prompt(&self) -> bool {
        !self.command_file_child_idle()
            || self.command_file.is_active()
            || self.command_line.file_path.is_some()
            || self.selection_menu.is_some()
            || self.block_session.is_some()
            || self.subcurve_prompt.is_some()
            || self.length_choices.is_some()
            || self.length_units_pending
    }

    pub(super) fn command_line_idle(&self) -> bool {
        !self.command_file.waiting_for_filename()
            && self.selection_menu.is_none()
            && self.layer_prompt.is_none()
            && self.direction_session.is_none()
            && self.curve_connect_session.is_none()
            && self.curve_extend_session.is_none()
            && self.curve_match_session.is_none()
            && self.curve_seam_session.is_none()
            && self.surface_seam_session.is_none()
            && self.end_analysis_pick.is_none()
            && self.zoom_factor_pending.is_none()
            && self.snap_size_pending.is_none()
            && self.active_command.is_none()
            && self.nested_measurement.is_none()
            && self.surface_path_prompt.is_none()
            && self.shell_prompt.is_none()
            && self.merge_face_prompt.is_none()
            && self.boolean_two_prompt.is_none()
            && self.planar_boolean_prompt.is_none()
            && self.loft_prompt.is_none()
            && self.tween_surfaces_prompt.is_none()
            && self.blend_surface_prompt.is_none()
            && self.fillet_surface_prompt.is_none()
            && self.curve_boolean_prompt.is_none()
            && self.refinement_prompt.is_none()
            && self.select_uv_prompt.is_none()
            && self.edge_pattern_prompt.is_none()
            && self.chain_prompt.is_none()
            && self.reparameterize_prompt.is_none()
            && self.object_prompt.is_none()
            && self.group_prompt.is_none()
            && self.intersection_prompt.is_none()
            && self.edge_prompt.is_none()
            && self.hole_prompt.is_none()
            && self.unjoin_prompt.is_none()
            && self.edge_fillet_prompt.is_none()
            && self.crease_prompt.is_none()
            && self.soft_crease_prompt.is_none()
            && self.plane_prompt.is_none()
            && self.set_view_prompt.is_none()
            && !self.use_extrusions_prompt
            && !self.remember_copy_prompt
            && self.edge_zoom_prompt.is_none()
            && !self.component_selection.has_choices()
    }

    pub(super) fn remember_command_input(&mut self, input: &str) {
        if self.command_line.responding
            || self.command_file.is_dispatching()
            || self.command_file.waiting_for_filename()
        {
            return;
        }
        if input.is_empty() {
            return;
        }
        if self.set_view_options_active()
            && self
                .set_view_prompt
                .as_ref()
                .unwrap()
                .prompt
                .answer(input)
                .is_ok()
        {
            return;
        }
        let name = input.split_whitespace().next().unwrap_or("");
        let command_name = name.trim_start_matches(['\'', '_', '-']);
        if self.length_units_pending
            || (self.length_chain_available() && command_name.eq_ignore_ascii_case("Units"))
        {
            return;
        }
        if self.chain_prompt.is_some() && command_name.eq_ignore_ascii_case("Undo") {
            return;
        }
        let explicit_command = self.commands.recognizes(command_name)
            || command_name.eq_ignore_ascii_case("CPlane")
            || command_name.eq_ignore_ascii_case("CopyCPlaneToAll")
            || command_name.eq_ignore_ascii_case("CopyCPlaneSettingsToAll")
            || command_name.eq_ignore_ascii_case("SynchronizeCPlanes")
            || command_name.eq_ignore_ascii_case("NamedView")
            || command_name.eq_ignore_ascii_case("NamedCPlane")
            || command_name.eq_ignore_ascii_case("ReadViewportsFromFile")
            || command_name.eq_ignore_ascii_case("SetActiveViewport")
            || command_name.eq_ignore_ascii_case("SetMaximizedViewport")
            || command_name.eq_ignore_ascii_case("ViewportProperties")
            || viboceros_command::interface::COMMAND_NAMES
                .iter()
                .any(|n| n.eq_ignore_ascii_case(command_name));
        if (self.command_line_idle() || explicit_command)
            && let Some(error) = self.command_line.remember(input)
        {
            self.push_log(error);
        }
    }

    pub(super) fn capture_global_command_typing(&mut self, root: &mut egui::Ui) {
        if root.ctx().text_edit_focused()
            || root.input(|input| input.modifiers.command || input.modifiers.alt)
        {
            return;
        }
        if self.command_line_idle() && self.command_line.file_path.is_none() {
            let older = root.input_mut(|input| {
                consume_exact_key(input, egui::Modifiers::NONE, egui::Key::ArrowUp)
            });
            let newer = root.input_mut(|input| {
                consume_exact_key(input, egui::Modifiers::NONE, egui::Key::ArrowDown)
            });
            if (older || newer)
                && let Some(text) = self
                    .command_line
                    .history
                    .navigate(&self.command_input, older)
            {
                self.command_input = text;
                self.command_line.completion.reset();
                self.command_focus_requested = true;
            }
        }
        let typed = root.input_mut(|input| {
            let mut typed = String::new();
            input.events.retain(|event| {
                if let egui::Event::Text(text) = event
                    && text.chars().any(|character| !character.is_control())
                {
                    typed.push_str(text);
                    false
                } else {
                    true
                }
            });
            typed
        });
        if !typed.is_empty() {
            self.queue_command_text(&typed);
        }
    }

    fn queue_command_text(&mut self, typed: &str) {
        self.command_input.push_str(typed);
        self.command_line.completion.reset();
        self.command_focus_requested = true;
    }

    pub(super) fn reset_file_path_input(&mut self) {
        self.command_input.clear();
        self.command_line.completion.reset();
        self.command_line.completion_cursor = None;
    }

    fn refresh_command_completion(&mut self, idle: bool) {
        if self.command_line.file_path.is_some() {
            self.command_line
                .completion
                .refresh_path(&self.command_input);
        } else {
            self.command_line
                .completion
                .refresh(&self.commands, &self.command_input, idle);
        }
    }

    pub(super) fn show_command_line(&mut self, root: &mut egui::Ui) {
        egui::Panel::bottom("command_line")
            .resizable(true)
            .default_size(120.0)
            .show(root, |ui| {
                // Reserve four rows even when empty so logging a command
                // cannot move the viewport underneath the next pick.
                let row_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                let idle = !self.has_command_prompt();
                self.refresh_command_completion(idle);
                let actions = !idle
                    && self.command_line.file_path.is_none()
                    && self.selection_menu.is_none()
                    && !self.command_file.is_active();
                let suggestions = !self.command_line.completion.candidates.is_empty();
                let (area, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 4.0 * row_height),
                    egui::Sense::hover(),
                );
                let mut history = ui.new_child(egui::UiBuilder::new().max_rect(area));
                let rows = if actions || suggestions { 3.0 } else { 4.0 };
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_height(rows * row_height)
                    .show(&mut history, |ui| {
                        for line in &self.command_log {
                            ui.label(line);
                        }
                    });
                if actions || suggestions {
                    let mut strip = area;
                    strip.min.y = strip.max.y - row_height;
                    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(strip));
                    if actions {
                        self.show_prompt_actions(&mut row);
                    } else {
                        egui::ScrollArea::horizontal()
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .show(&mut row, |ui| self.show_completions(ui));
                    }
                }
                ui.separator();
                let set_view_prompt = self
                    .set_view_prompt
                    .as_ref()
                    .filter(|_| self.set_view_options_active())
                    .map(|session| session.prompt);
                let file_path = self.command_line.file_path;
                ui.horizontal(|ui| {
                    let label = if let Some(action) = file_path {
                        action.label()
                    } else if self.layer_prompt.is_some() {
                        "Layer"
                    } else if self.merge_face_prompt.is_some() {
                        "MergeCoplanarFace"
                    } else if self.use_extrusions_prompt {
                        "UseExtrusions"
                    } else if self.remember_copy_prompt {
                        "RememberCopyOptions"
                    } else if let Some(prompt) = &self.edge_zoom_prompt {
                        prompt.command
                    } else if self.zoom_factor_pending.is_some() {
                        "Zoom Factor"
                    } else if self.plane_prompt.is_some() {
                        "CPlane"
                    } else if set_view_prompt.is_some() {
                        "SetView"
                    } else if self.length_units_pending {
                        "Length units"
                    } else if self.picking_edge_blend_chain()
                        || self.chain_prompt.as_ref().is_some_and(|p| p.sweep_rail())
                    {
                        "ChainEdges"
                    } else if self.chain_prompt.is_some() {
                        "SelChain"
                    } else if self.measuring_edge_blend_radius() {
                        "FromCurve"
                    } else if let Some(kind) = self.nested_measurement_kind() {
                        kind.name()
                    } else if let Some(p) = &self.edge_pattern_prompt {
                        p.command()
                    } else if self.select_uv_prompt.is_some() {
                        "SelUV"
                    } else if let Some(prompt) = &self.refinement_prompt {
                        prompt.command_name()
                    } else if self.reparameterize_prompt.is_some() {
                        "Reparameterize"
                    } else if self.curve_boolean_prompt.is_some() {
                        "CurveBoolean"
                    } else if self.fillet_surface_prompt.is_some() {
                        "FilletSrf"
                    } else if self.blend_surface_prompt.is_some() {
                        "BlendSrf"
                    } else if self.loft_prompt.is_some() {
                        "Loft"
                    } else if self.tween_surfaces_prompt.is_some() {
                        "TweenSurfaces"
                    } else if self.shell_prompt.is_some() {
                        "Shell"
                    } else if self.surface_path_prompt.is_some() {
                        "ExtrudeSrfAlongCrv"
                    } else if let Some(p) = &self.planar_boolean_prompt {
                        p.command
                    } else if self.boolean_two_prompt.is_some() {
                        "Boolean2Objects"
                    } else if let Some(prompt) = &self.object_prompt {
                        prompt.label()
                    } else if self.group_prompt.is_some() {
                        "AddToGroup"
                    } else if let Some(prompt) = &self.intersection_prompt {
                        prompt.name()
                    } else if let Some(prompt) = &self.edge_prompt {
                        prompt.name()
                    } else if let Some(prompt) = &self.hole_prompt {
                        prompt.name()
                    } else if let Some(prompt) = &self.crease_prompt {
                        prompt.command()
                    } else if self.soft_crease_prompt.is_some() {
                        "SubDCrease"
                    } else if let Some(prompt) = self.edge_fillet_prompt {
                        prompt.name()
                    } else if self.unjoin_prompt.is_some() {
                        "UnjoinEdge"
                    } else if self.component_selection.has_choices() {
                        "Select component"
                    } else {
                        self.active_command
                            .map_or("Command", InteractiveCommand::name)
                    };
                    ui.label(RichText::new(format!("{label}:")).strong());
                    let id = input_id();
                    let focused = ui.memory(|memory| memory.focused() == Some(id));
                    let submit = focused
                        && ui.input_mut(|input| {
                            consume_exact_key(input, egui::Modifiers::NONE, egui::Key::Enter)
                        });
                    let (tab, reverse, older, newer) = if focused
                        && (idle
                            || (self.active_command.is_none() && self.command_input.is_empty()))
                    {
                        ui.input_mut(|input| {
                            // Consume Shift+Tab first: plain Tab must not steal it.
                            let reverse = idle
                                && consume_exact_key(input, egui::Modifiers::SHIFT, egui::Key::Tab);
                            let tab = reverse
                                || consume_exact_key(input, egui::Modifiers::NONE, egui::Key::Tab);
                            let older = idle
                                && file_path.is_none()
                                && consume_exact_key(
                                    input,
                                    egui::Modifiers::NONE,
                                    egui::Key::ArrowUp,
                                );
                            let newer = idle
                                && file_path.is_none()
                                && consume_exact_key(
                                    input,
                                    egui::Modifiers::NONE,
                                    egui::Key::ArrowDown,
                                );
                            (tab, reverse, older, newer)
                        })
                    } else {
                        (false, false, false, false)
                    };
                    if tab || older || newer {
                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                    }
                    if older || newer {
                        if let Some(text) = self
                            .command_line
                            .history
                            .navigate(&self.command_input, older)
                        {
                            self.command_input = text;
                            self.command_line.completion.reset();
                            self.command_focus_requested = true;
                        }
                    } else if tab
                        && !reverse
                        && file_path.is_none()
                        && self.command_input.is_empty()
                    {
                        self.apply_interface_command(
                            viboceros_command::interface::InterfaceCommand::SubDDisplayToggle,
                        );
                        self.command_focus_requested = true;
                    } else if tab && let Some(text) = self.command_line.completion.cycle(reverse) {
                        self.command_line.completion_cursor = Some(completion_cursor(&text));
                        self.command_input = text;
                        self.command_focus_requested = true;
                    }
                    let hint = self.command_hint();
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.command_input)
                            .id(id)
                            .lock_focus(true)
                            .return_key(None)
                            .desired_width(f32::INFINITY)
                            .hint_text(hint),
                    );
                    if response.changed() {
                        self.command_line.completion.reset();
                        ui.ctx().request_repaint();
                    }
                    if self.command_focus_requested {
                        let cursor = self
                            .command_line
                            .completion_cursor
                            .take()
                            .unwrap_or_else(|| self.command_input.chars().count());
                        request_command_focus(ui.ctx(), id, &response, cursor);
                        self.command_focus_requested = false;
                    }
                    if submit {
                        self.submit_editor();
                        if self.has_command_prompt() && self.command_input.is_empty() {
                            response.surrender_focus();
                            return;
                        }
                        request_command_focus(
                            ui.ctx(),
                            id,
                            &response,
                            self.command_input.chars().count(),
                        );
                    }
                });
                if self.set_view_prompt.is_none() {
                    self.show_curve_match_controls(ui);
                    self.show_edge_choices(ui);
                    self.show_hole_choices(ui);
                    self.show_rebuild_choices(ui);
                    self.show_component_choices(ui);
                    self.show_replace_block_choices(ui);
                }
            });
    }

    fn show_completions(&mut self, ui: &mut egui::Ui) {
        let completion = &self.command_line.completion;
        if !completion.candidates.is_empty() {
            let mut chosen = None;
            let start = completion.selected.unwrap_or(0) / 8 * 8;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Tab / Shift+Tab:").small());
                for (index, candidate) in
                    completion.candidates.iter().enumerate().skip(start).take(8)
                {
                    let selected = completion.selected == Some(index);
                    let response = ui.selectable_label(selected, &candidate.label);
                    if selected && self.command_focus_requested {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        chosen = Some(index);
                    }
                }
                if completion.candidates.len() > 8 {
                    ui.small(format!("{} matches", completion.candidates.len()));
                }
            });
            if let Some(index) = chosen
                && let Some(text) = self.command_line.completion.choose(index)
            {
                self.command_line.completion_cursor = Some(completion_cursor(&text));
                self.command_input = text;
                self.command_focus_requested = true;
            }
        }
    }
}

// Egui's consume_key deliberately ignores extra Shift/Alt modifiers. Keep
// text-selection and platform shortcuts intact by matching these keys exactly.
pub(super) fn consume_exact_key(
    input: &mut egui::InputState,
    modifiers: egui::Modifiers,
    key: egui::Key,
) -> bool {
    let mut found = false;
    input.events.retain(|event| {
        let matched = matches!(event, egui::Event::Key { key: event_key, modifiers: event_modifiers, pressed: true, .. } if *event_key == key && *event_modifiers == modifiers);
        found |= matched;
        !matched
    });
    found
}

fn completion_cursor(text: &str) -> usize {
    let directory = text.ends_with("/\"") || cfg!(windows) && text.ends_with("\\\"");
    text.chars().count() - usize::from(directory)
}

fn request_command_focus(
    context: &egui::Context,
    id: egui::Id,
    response: &egui::Response,
    cursor: usize,
) {
    // Re-requesting existing focus resets egui's keyboard lock filter, which
    // makes the next Tab/arrow move focus to a suggestion instead of editing.
    if !context.memory(|memory| memory.has_focus(id)) {
        response.request_focus();
    }
    context.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        )
    });
    let mut state = egui::TextEdit::load_state(context, id).unwrap_or_default();
    let cursor = egui::text::CCursor::new(cursor);
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
    egui::TextEdit::store_state(context, id, state);
}

#[cfg(test)]
pub(super) mod tests {
    use std::path::PathBuf;
    pub(in crate::app) struct TempDirectory(pub PathBuf);
    impl TempDirectory {
        pub fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "viboceros-command-line-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
