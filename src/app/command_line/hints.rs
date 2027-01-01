//! The editor, viewport and Python interface all report the same active stage.
use super::*;
use InteractiveCommand as Cmd;

impl VibocerosApp {
    pub(in crate::app) fn command_hint(&self) -> String {
        let set_view_prompt = self
            .set_view_prompt
            .as_ref()
            .filter(|_| self.set_view_options_active())
            .map(|session| session.prompt);
        if self.command_line.file_path.is_some() {
            "Path to a 3DM file • Enter to confirm • Esc to cancel"
        } else if self.selection_menu.is_some() {
            "Choose an object • 1–9 to select • ↑/↓ to cycle • Enter to select • Esc to cancel"
        } else if self.command_file.waiting_for_filename() {
            "Enter the path to a command file"
        } else if self.copy_cplane_source.is_some() {
            "Click the source viewport or press Enter to use the active viewport"
        } else if self.zoom_window_pending {
            "Drag a window around the area to zoom"
        } else if let Some(state) = self.zoom_target {
            match state {
                ZoomTargetState::PickTarget => "Pick the zoom target",
                ZoomTargetState::PickWindow { .. } => "Pick a window corner",
            }
        } else if self.selection_window_override.is_some() {
            "Drag a rectangle to select objects"
        } else if let Some(state) = self.circular_selection {
            match state {
                CircularSelectionState::PickCenter(_) => "Pick the center of the selection circle",
                CircularSelectionState::PickRadius {..} => "Pick a point on the selection circle",
            }
        } else if self.boundary_selection.is_some() {
            "Select a closed boundary curve"
        } else if self.lasso_selection.is_some() {
            "Drag around the objects to select"
        } else if let Some(fence) = &self.fence_selection {
            if fence.curve_pick { "Select a fence curve" } else { "Pick points along the fence • Enter to finish" }
        } else if let Some(prompt) = &self.merge_face_prompt {
            if prompt.first.is_some() { "Pick another face on the same object" } else { "Pick a face to merge" }
        } else if let Some(prompt) = &self.layer_prompt {
            if let Some(action) = &prompt.operation { return format!("Layer {action} • Enter a layer name"); }
            "Choose a layer operation • Enter to finish"
        } else if self.end_analysis_pick.is_some() {
            "Pick curves; Enter finishes, Esc cancels"
        } else if self.snap_size_pending.is_some() {
            "Enter a positive grid snap spacing; Enter or Esc cancels"
        } else if self.zoom_factor_pending.is_some() {
            "Enter a positive factor; Enter or Esc cancels"
        } else if self.plane_prompt.is_some() {
            "Define the construction plane; Esc returns to the previous prompt"
        } else if self.use_extrusions_prompt {
            "Extrusion or Polysurface; Enter accepts, Esc cancels"
        } else if self.remember_copy_prompt {
            "Yes or No; Enter accepts, Esc cancels"
        } else if self.edge_zoom_prompt.is_some() {
            "All, Current, Next, Previous or Mark; Enter or Esc ends"
        } else if let Some(prompt) = set_view_prompt {
            prompt.message()
        } else if self.distance_units_prompt {
            "Enter a Distance unit name or Model_Units"
        } else if let Some(hint) = self
            .nested_measurement_hint()
            .or_else(|| self.surface_apex_hint())
        {
            hint
        } else if let Some(p) = &self.select_uv_prompt {
            p.hint()
        } else if let Some(p) = &self.refinement_prompt {
            p.hint()
        } else if let Some(p) = &self.direction_session {
            p.hint()
        } else if let Some(p) = &self.reparameterize_prompt {
            p.hint()
        } else if let Some(p) = &self.curve_boolean_prompt {
            if p.selecting() {
                "Select curves; Enter continues, Esc cancels"
            } else {
                "Pick regions or AllRegions; DeleteInput / CombineRegions / Output / SimplifyCurves; Enter accepts, Esc cancels"
            }
        } else if let Some(p) = self
            .curve_connect_session
            .as_ref()
            .filter(|_| self.subcurve_prompt.is_none())
        {
            p.hint()
        } else if let Some(p) = &self.curve_extend_session {
            p.hint()
        } else if let Some(p) = &self.curve_match_session {
            p.hint()
        } else if let Some(p) = &self.curve_seam_session {
            p.hint()
        } else if let Some(p) = &self.surface_seam_session {
            p.hint()
        } else if let Some(p) = &self.curve_chamfer_session {
            p.hint()
        } else if let Some(p) = &self.distribute_session {
            p.hint()
        } else if let Some(p) = &self.offset_mesh_session {
            p.hint()
        } else if let Some(p) = &self.offset_surface_session {
            p.hint()
        } else if let Some(p) = &self.ribbon_session {
            p.hint()
        } else if let Some(p) = &self.curve_fillet_session {
            p.hint()
        } else if let Some(p) = &self.fillet_surface_prompt {
            p.hint()
        } else if let Some(p) = &self.blend_surface_prompt {
            p.hint()
        } else if let Some(p) = self.chain_prompt.as_ref().filter(|p| p.sweep_rail()) {
            p.hint()
        } else if let Some(p) = &self.sweep_session {
            p.hint()
        } else if let Some(p) = &self.sweep_two_rails {
            p.hint()
        } else if let Some(p) = &self.loft_prompt {
            p.hint()
        } else if let Some(p) = &self.tween_surfaces_prompt {
            p.hint()
        } else if let Some(p) = self.shell_prompt {
            if p.awaiting_thickness {
                "Shell thickness; Enter a distance with optional units"
            } else {
                "Select faces to remove; Thickness / DeleteInput; Enter applies, Esc cancels"
            }
        } else if let Some(prompt) = &self.surface_path_prompt {
            prompt.hint()
        } else if self.planar_boolean_prompt.is_some() {
            "Pick a planar surface; Esc cancels"
        } else if let Some(prompt) = &self.boolean_two_prompt {
            if prompt.cycling() {
                "Click for next result; Enter accepts, Esc cancels"
            } else {
                "Select two surfaces or polysurfaces; Enter previews, Esc cancels"
            }
        } else if let Some(p) = &self.chain_prompt {
            p.hint()
        } else if self.edge_pattern_prompt.is_some() {
            edge_pattern_selection::HINT
        } else if self.length_units_pending {
            "Enter a unit name or Model_Units; Esc cancels Length"
        } else if let Some(prompt) = &self.subcurve_prompt {
            prompt.hint()
        } else if let Some(session) = &self.curve_offset_session {
            return session.prompt();
        } else if let Some(prompt) = &self.object_prompt {
            return prompt.selection_hint();
        } else if let Some(prompt) = &self.group_prompt {
            prompt.hint()
        } else if let Some(prompt) = &self.intersection_prompt {
            prompt.hint()
        } else if let Some(prompt) = &self.edge_prompt {
            prompt.hint()
        } else if let Some(prompt) = &self.hole_prompt {
            if prompt.question == Some("MaximumEdgeLength") {
                return format!("{} <{}>", prompt.hint(), prompt.options.maximum_edge_length);
            }
            prompt.hint()
        } else if let Some(prompt) = &self.crease_prompt {
            prompt.hint()
        } else if let Some(prompt) = &self.soft_crease_prompt {
            prompt.hint()
        } else if self.picking_edge_blend_faces() {
            edge_fillet::FACE_EDGES_HINT
        } else if let Some(prompt) = self.edge_fillet_prompt {
            prompt.hint()
        } else if self.unjoin_prompt.is_some() {
            "Select joined edges; Enter applies, Esc cancels"
        } else if self.component_selection.has_choices() {
            "Choose a component by number, or pick again"
        } else if self.replacing_block() {
            "Pick a replacement instance or choose a definition; Esc cancels"
        } else if let Some(command) = self.active_command {
            return self.construction_hint(command);
        } else {
            "Type a command • Tab to complete • ↑ for history"
        }.to_owned()
    }

    fn construction_hint(&self, command: Cmd) -> String {
        if let Some(s) = &self.orient_points_session {
            return s.hint();
        }
        if let Some(s) = &self.tangent_session {
            if s.support.is_some() {
                return "Pick the side of the tangent arc".into();
            }
            return s.input.prompt();
        }
        if let Some(s) = &self.curve_line {
            return format!("{} • {}", s.input.kind().name(), s.input.prompt());
        }
        if let Some(input) = self.line_input {
            return self.line_normal_prompt().unwrap_or(input.prompt()).into();
        }
        if let Some(s) = &self.polyline_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.arc_extension_session {
            return s.input.prompt().into();
        }
        if let Some(s) = &self.arc_tilted_session {
            return s.input.prompt().into();
        }
        if let Some(s) = &self.circle_deform_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.ellipse_session {
            if let Some(prompt) = self
                .subd_ellipsoid_session
                .as_ref()
                .and_then(|base| base.input.pending_prompt())
            {
                return prompt.into();
            }
            if let Some(prompt) = s.ellipsoid_output().and_then(|o| o.pending_prompt()) {
                return prompt;
            }
            return s.hint().into();
        }
        if let Some(s) = &self.catenary_session {
            return s.hint();
        }
        if let Some(s) = &self.spiral_session {
            return s.hint();
        }
        if let Some(s) = &self.hyperbola_session {
            return s.hint();
        }
        if let Some(s) = &self.parabola_session {
            return s.hint().into();
        }
        if let Some(s) = &self.paraboloid_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.arc_blend_session {
            return s.hint();
        }
        if let Some(s) = &self.circle_around_session {
            return self.circle_around_hint(s);
        }
        if self.picking_rectangle_curve()
            || self.picking_conic_curve()
            || self.picking_array_curve()
            || self.picking_curve_array()
        {
            return "Select a curve or surface edge".into();
        }
        if let Some(s) = &self.polygon_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.pyramid_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.solid_axial_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.torus_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.subd_axial_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.subd_sphere_session {
            return s.input.prompt();
        }
        if let Some(s) = &self.rectangle_primitive_session {
            return s.hint();
        }
        if let Some(s) = self.rectangle_getter() {
            return if s.cursor_curve().is_some() {
                "Pick the center on the selected curve".into()
            } else {
                s.input.prompt().into()
            };
        }
        if let Cmd::Sphere { input, output } = command {
            return output.pending_prompt().unwrap_or_else(|| input.prompt());
        }
        command
            .prompt()
            .strip_prefix(command.name())
            .and_then(|s| s.strip_prefix(": "))
            .unwrap_or(command.prompt())
            .to_owned()
    }
}

impl object_selection::PendingObjectCommand {
    fn selection_hint(&self) -> String {
        use viboceros_command::ObjectSelectionFilter as Filter;
        let hint = self.hint();
        let (Some(filter), Some(rest)) =
            (self.selection_filter(), hint.strip_prefix("Select objects"))
        else {
            return hint.to_owned();
        };
        let target = match filter {
            Filter::Points => "points",
            Filter::Grips => "control or edit points",
            Filter::Curves => "curves",
            Filter::ClosedCurves | Filter::MeshPatchHoles => "closed curves",
            Filter::ClosedPolylines => "closed polylines",
            Filter::ClosedSurfaces => "closed surfaces",
            Filter::LineCurves => "straight lines",
            Filter::CircularCurves => "circles or arcs",
            Filter::Polylines => "polylines",
            Filter::Mesh => "meshes",
            Filter::SubD => "SubD objects",
            Filter::MeshAndSubD | Filter::FaceAppend => "meshes or SubD objects",
            Filter::Surfaces => "single surfaces",
            Filter::SurfaceComponents => "surfaces or polysurfaces",
            Filter::Parametric | Filter::Beziers => "curves or surfaces",
            Filter::Section
            | Filter::Direction
            | Filter::MeshSplitCutters
            | Filter::DeviationTargets => "curves, surfaces, polysurfaces or meshes",
            Filter::ProjectTargets
            | Filter::EdgeAnalysis
            | Filter::Cap
            | Filter::PolygonCount
            | Filter::CoplanarFaces => "surfaces, polysurfaces or meshes",
            Filter::SurfaceAnalysis | Filter::DiagnosticEdges | Filter::Volume => {
                "surfaces, polysurfaces, meshes or SubD objects"
            }
            Filter::Extrusions => "extrusions",
            Filter::Grouped => "grouped objects",
            Filter::Blocks => "block instances",
            Filter::PointCloud | Filter::PointCloudRemoveTarget => "point clouds",
            Filter::PointCloudSources => "points or meshes",
            Filter::PointCloudAddSources => "points or point clouds",
            Filter::HiddenObjects => "hidden objects",
            Filter::LockedObjects => "locked objects",
            _ => return hint.to_owned(),
        };
        format!("Select {target}{rest}")
    }
}
