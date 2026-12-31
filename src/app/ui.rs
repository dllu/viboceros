//! Application frame, panels, keyboard input, and viewport layout.
use super::*;

impl eframe::App for VibocerosApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        preferences::save_zoom_scale(storage, self.zoom_scale);
        preferences::save_zoom_extents_borders(storage, self.zoom_extents_borders);
        preferences::save_named_view_policy(storage, self.named_view_policy);
        preferences::save_viewport_tabs_visible(storage, self.viewport_tabs_visible);
        preferences::save_viewport_tab_alignment(storage, self.viewport_tab_alignment);
        preferences::save_four_view_projection(storage, self.four_view_projection);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.show_frame(ui, frame.wgpu_render_state());
    }
}

impl VibocerosApp {
    pub(super) fn show_frame(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&eframe::egui_wgpu::RenderState>,
    ) {
        self.show_edge_analysis(ui);
        self.show_curvature_graph(ui);
        self.show_direction_analysis(ui);
        self.show_draft_angle_analysis(ui);
        self.show_curvature_analysis(ui);
        self.show_point_deviation(ui);
        self.show_curve_deviation(ui);
        self.validate_orient_guide();
        self.validate_array_curve_surface();
        self.validate_mesh_polyline();
        self.validate_surface_interpolation();
        self.suspend_surface_interpolation_close(ui.input(|i| i.modifiers.alt));
        self.validate_short_path();
        self.validate_surface_offset();
        self.validate_curve_offset();
        self.validate_orient_edge();
        self.validate_curve_array();
        self.validate_surface_array();
        self.validate_orient_surface();
        self.validate_flow_guides();
        self.validate_surface_flow();
        self.validate_spiral_rail();
        self.validate_conic_curve();
        self.validate_rectangle_curve();
        self.validate_ellipse_curve();
        self.validate_arc_extension_source();
        self.validate_curve_line();
        self.validate_arc_blend();
        self.validate_line_normal();
        self.validate_line_reference();
        self.validate_tangent_sources();
        self.validate_circle_around_curve();
        self.validate_blend_surface();
        self.validate_match_surface();
        self.validate_fillet_surface();
        self.validate_curve_chamfer();
        self.validate_curve_connect();
        self.validate_curve_extend();
        self.validate_curve_match();
        self.validate_curve_seams();
        self.validate_loft();
        self.validate_surface_seam();
        self.validate_curve_fillet();
        self.validate_fillet_corners();
        self.validate_align();
        self.validate_radius_source();
        self.validate_curvature_source();
        self.validate_distribute();
        self.validate_offset_mesh();
        self.validate_offset_surface();
        self.validate_curve_boolean();
        self.validate_chain();
        self.validate_sweep_two_rails();
        self.validate_length_choices();
        self.validate_edge_pattern();
        self.validate_select_uv();
        self.validate_refinement();
        self.validate_reparameterize();
        self.validate_direction();
        self.validate_tween_surfaces();
        self.validate_boolean_two();
        self.validate_rebuild_preview();
        self.validate_weight_preview();
        self.validate_soft_crease();
        self.handle_interface_shortcuts(ui);
        self.handle_document_shortcuts(ui);
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) && !self.cancel_file_path_action()
        {
            if self.selection_menu.is_none()
                && self.command_line_idle()
                && !self.command_input.is_empty()
            {
                self.command_input.clear();
            } else {
                self.cancel_current_prompt_or_selection();
            }
        }
        if self.drain_command_file() {
            ui.ctx().request_repaint();
        }
        self.capture_global_command_typing(ui);
        if self.selection_menu.is_none()
            && self
                .reparameterize_prompt
                .as_ref()
                .is_none_or(|p| !p.has_menu())
            && (!ui.ctx().egui_wants_keyboard_input()
                || (self.command_focus_requested && !ui.ctx().text_edit_focused()))
            && ui.input_mut(|input| {
                command_line::consume_exact_key(input, egui::Modifiers::NONE, egui::Key::Enter)
            })
        {
            self.run_command();
        }
        if self.active_command.is_none()
            && self.curve_connect_session.is_none()
            && self.curve_extend_session.is_none()
            && self.curve_match_session.is_none()
            && self.curve_seam_session.is_none()
            && self.surface_seam_session.is_none()
            && self.nested_measurement.is_none()
            && self.selection_menu.is_none()
            && self.object_prompt.is_none()
            && self.boolean_two_prompt.is_none()
            && self.planar_boolean_prompt.is_none()
            && self.tween_surfaces_prompt.is_none()
            && self.blend_surface_prompt.is_none()
            && self.fillet_surface_prompt.is_none()
            && self.curve_boolean_prompt.is_none()
            && self.refinement_prompt.is_none()
            && self.select_uv_prompt.is_none()
            && self.edge_pattern_prompt.is_none()
            && self.chain_prompt.is_none()
            && self.reparameterize_prompt.is_none()
            && self.direction_session.is_none()
            && self.group_prompt.is_none()
            && self.intersection_prompt.is_none()
            && self.edge_prompt.is_none()
            && self.hole_prompt.is_none()
            && self.unjoin_prompt.is_none()
            && self.shell_prompt.is_none()
            && self.merge_face_prompt.is_none()
            && self.edge_fillet_prompt.is_none()
            && self.crease_prompt.is_none()
            && self.soft_crease_prompt.is_none()
            && self.plane_prompt.is_none()
            && self.set_view_prompt.is_none()
            && !self.remember_copy_prompt
            && self.edge_zoom_prompt.is_none()
            && (self.document.selected_object_count() > 0
                || self.document.selected_control_points().next().is_some())
            && !self.editing_text(ui.ctx())
            && ui.input(|input| {
                input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace)
            })
        {
            self.execute_command("Delete");
        }
        self.show_toolbar(ui);
        self.show_grid_settings(ui);
        self.show_weight_dialog(ui.ctx());
        self.show_layers(ui);
        self.show_block_manager(ui.ctx());
        self.show_block_edit(ui.ctx());
        self.show_replace_block_chooser(ui.ctx());
        self.show_command_line(ui);
        self.update_edge_blend_preview(ui.ctx());
        self.cutting_preview.poll();
        let _ = self.show_viewport_tabs(ui);
        let model_input_active = self.set_view_prompt.is_none() && !self.remember_copy_prompt;
        let end_analysis_picking = model_input_active && self.end_analysis_pick.is_some();
        let drafting = self.viewport_drafting_input(
            end_analysis_picking,
            ui.input(|input| input.modifiers.shift),
        );
        let mut viewport_outputs = (0..self.viewports.len())
            .map(|_| ViewportOutput::default())
            .collect::<Vec<_>>();
        let active_viewport = self.active_viewport;
        let maximized_viewport = self.maximized_viewport;
        let zoom_window_pending = self.zoom_window_pending && !end_analysis_picking;
        let selection_window_override = (model_input_active && !end_analysis_picking)
            .then_some(self.selection_window_override)
            .flatten();
        let circular_selection = if end_analysis_picking || !model_input_active {
            None
        } else {
            self.circular_selection
        };
        let zoom_target = if end_analysis_picking {
            None
        } else {
            self.zoom_target
        };
        let object_filter = if self.picking_edge_blend_edit() {
            Some(viboceros_command::ObjectSelectionFilter::Any)
        } else if self.picking_mesh_trim_target() {
            None
        } else if self.selecting_insert_source() {
            Some(viboceros_command::ObjectSelectionFilter::MeshAndSubD)
        } else if self.insert_prompt().is_some() {
            None
        } else if self.picking_face_append() {
            Some(viboceros_command::ObjectSelectionFilter::FaceAppend)
        } else if self.picking_mesh_polyline() || self.picking_offset_mesh_flips() {
            Some(viboceros_command::ObjectSelectionFilter::Mesh)
        } else if self.picking_surface_path_boundary() {
            Some(viboceros_command::ObjectSelectionFilter::SurfaceComponents)
        } else if end_analysis_picking || self.surface_path_prompt.is_some() {
            Some(viboceros_command::ObjectSelectionFilter::Curves)
        } else if self.picking_surface_offset_points() {
            Some(viboceros_command::ObjectSelectionFilter::Points)
        } else {
            self.viewport_object_filter()
        };
        let selection_preview = self.selection_preview_filter();
        let path_boundary = self
            .surface_path_prompt
            .as_ref()
            .and_then(|session| session.picked_boundary(&self.document));
        let mut selection_preview_ids = self
            .object_prompt
            .as_ref()
            .and_then(|prompt| prompt.special_selection.as_ref())
            .map(|ids| ids.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        selection_preview_ids.extend(self.block_edit_picked_sources());
        selection_preview_ids.extend(
            self.surface_path_prompt
                .as_ref()
                .and_then(|session| session.selected_rail(&self.document)),
        );
        selection_preview_ids.extend(
            path_boundary
                .filter(|boundary| {
                    boundary.face.is_none()
                        || self.document.object(boundary.object).is_some_and(|object| {
                            matches!(object.geometry(), Geometry::NurbsSurface(_))
                        })
                })
                .map(|boundary| boundary.object),
        );
        if let Some(session) = &self.offset_mesh_session {
            selection_preview_ids.extend(session.flip_picks());
        }
        selection_preview_ids.extend(
            self.subcurve_prompt
                .as_ref()
                .and_then(subcurve_prompt::SubcurvePrompt::temporary_reference)
                .filter(|reference| reference.source().1.is_none())
                .map(|reference| reference.object_id()),
        );
        selection_preview_ids.extend(
            self.divide_subcurve_editor()
                .and_then(|editor| editor.reference.as_ref())
                .filter(|reference| reference.source().1.is_none() && reference.current(&self.document))
                .map(|reference| reference.object_id()),
        );
        selection_preview_ids.extend(self.surface_offset_selected_points());
        selection_preview_ids.extend(
            self.refinement_prompt
                .as_ref()
                .and_then(refinement::Prompt::object),
        );
        selection_preview_ids.extend(
            self.reparameterize_prompt
                .as_ref()
                .and_then(|p| p.preview_id()),
        );
        if let Some(id) = self
            .selection_menu
            .as_ref()
            .and_then(|menu| menu.choice.object_ids.get(menu.highlighted))
        {
            selection_preview_ids.push(*id);
        }
        let cloud_removal = self
            .object_prompt
            .as_ref()
            .and_then(|prompt| prompt.cloud_removal.as_ref());
        let point_cloud_remove_target = if end_analysis_picking || !model_input_active {
            None
        } else {
            cloud_removal.map(|removal| removal.target)
        };
        let point_cloud_highlights = cloud_removal
            .map(|removal| removal.indices.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        let preview_curve = if model_input_active {
            self.curve_draft_preview()
        } else {
            None
        };
        let subcurve_preview = if model_input_active {
            self.curve_boolean_subcurve_preview()
                .or_else(|| self.subcurve_draft_preview())
        } else {
            None
        };
        let orient_markers = self
            .orient_points_session
            .as_ref()
            .map(orient_points::Session::markers);
        let division_preview = model_input_active
            .then(|| self.divide_preview_points())
            .flatten();
        let subcurve_hover = self.subcurve_preview_hover();
        let mirror_preview = self
            .transform_session
            .as_ref()
            .and_then(|session| session.mirror_preview(self.active_command))
            .filter(|_| model_input_active && self.plane_prompt.is_none());
        let translation_preview = self
            .translation_session
            .as_ref()
            .and_then(|session| session.preview())
            .filter(|_| model_input_active && self.plane_prompt.is_none());
        let affine_preview = self
            .transform_session
            .as_ref()
            .and_then(|session| {
                session.affine_preview(
                    self.active_command,
                    self.drafting_plane.unwrap_or_else(|| {
                        self.viewports[self.active_viewport].construction_plane()
                    }),
                    self.document.tolerance(),
                )
            })
            .or_else(|| {
                self.set_point_sources
                    .as_ref()
                    .and_then(|sources| sources.affine_preview(self.active_command))
            })
            .or_else(|| {
                self.orient_edge_session
                    .as_ref()
                    .and_then(orient_edge::Session::preview)
            })
            .or_else(|| {
                self.orient_curve_session
                    .as_ref()
                    .and_then(orient_curve::Session::preview)
            })
            .or_else(|| {
                self.array_curve_surface_session
                    .as_ref()
                    .and_then(array_curve_surface::Session::preview)
            })
            .or_else(|| {
                self.orient_points_session
                    .as_ref()
                    .and_then(orient_points::Session::preview)
            })
            .or_else(|| {
                self.orient_surface_session
                    .as_ref()
                    .and_then(orient_surface::Session::preview)
            })
            .filter(|_| model_input_active && self.plane_prompt.is_none());
        let instance_preview = self
            .array_surface_session
            .as_ref()
            .and_then(array_surface::Session::preview)
            .or_else(|| {
                self.curve_array_session
                    .as_ref()
                    .and_then(curve_array::Session::preview)
            })
            .filter(|_| model_input_active);
        let plane_object_pick = self
            .plane_prompt
            .as_ref()
            .is_some_and(construction_plane::PlanePrompt::requests_object);
        let plane_surface_pick = self
            .plane_prompt
            .as_ref()
            .is_some_and(construction_plane::PlanePrompt::requests_surface);
        let plane_curve_pick = self
            .plane_prompt
            .as_ref()
            .is_some_and(construction_plane::PlanePrompt::requests_curve);
        let face_pick = if self.picking_mesh_trim_target() {
            Some(FacePickMode::MeshAny)
        } else if self.picking_surface_boundary()
            || self.selecting_curvature_source()
            || self.picking_offset_surface_sources()
            || self
                .offset_surface_session
                .as_ref()
                .is_some_and(|s| !s.wants_point())
        {
            Some(FacePickMode::SurfaceAndBrepAny)
        } else if self.merge_face_prompt.is_some() {
            Some(FacePickMode::MeshAndBrepAny)
        } else if self.picking_fillet_surface()
            || self.picking_surface_interpolation_face()
            || self.picking_short_path_face()
            || self.picking_surface_offset_face()
            || self.picking_orient_surface()
            || self.picking_array_surface()
            || self.picking_surface_array()
            || self.picking_flow_surface()
            || self.picking_surface_flow()
            || self.picking_line_normal()
            || self.selecting_move_normal_reference()
            || self.picking_uv_reference()
            || self.picking_mirror_object()
            || self.picking_scale_by_plane_object()
        {
            Some(FacePickMode::SurfaceAndBrepAny)
        } else if plane_object_pick && !plane_curve_pick {
            Some(if plane_surface_pick {
                FacePickMode::SurfaceAndBrepAny
            } else {
                FacePickMode::MeshAndBrepAny
            })
        } else if self
            .hole_prompt
            .as_ref()
            .is_some_and(untrim_holes::HolePrompt::picking_faces)
            || self.picking_extract_faces()
            || self.shell_prompt.is_some()
        {
            Some(FacePickMode::SurfaceAndBrepAny)
        } else if matches!(
            self.active_command,
            Some(
                InteractiveCommand::ExtractMeshFaces { .. }
                    | InteractiveCommand::ExtractConnectedMeshFaces { .. }
                    | InteractiveCommand::ExtractMeshPart { .. }
            )
        ) {
            Some(FacePickMode::Mesh)
        } else if self.active_command == Some(InteractiveCommand::DeleteFaces) {
            Some(FacePickMode::MeshAndBrep)
        } else if matches!(
            self.active_command,
            Some(
                InteractiveCommand::ExtractSrf { .. }
                    | InteractiveCommand::DupFaceBorder { .. }
                    | InteractiveCommand::ExtractIsocurve { .. }
                    | InteractiveCommand::DomainFace
                    | InteractiveCommand::SplitSurfaceIsocurve { .. }
                    | InteractiveCommand::ExtendSrf { .. }
                    | InteractiveCommand::EvaluateUv { .. }
            )
        ) {
            Some(FacePickMode::SurfaceAndBrep)
        } else {
            None
        }
        .filter(|_| plane_object_pick || model_input_active && self.plane_prompt.is_none());
        let extend_source_pick = self.picking_curve_extend_source();
        let loft_edge_pick = self.picking_loft_edges();
        let sweep_rail_edge_pick = self.picking_sweep_edges() || self.picking_sweep_two_rail_edges();
        let divide_subcurve_pick = self.picking_divide_subcurve_source();
        let edge_pick = (extend_source_pick || loft_edge_pick || sweep_rail_edge_pick || self
            .edge_prompt
            .as_ref()
            .is_some_and(edge_commands::EdgePrompt::picking_edge)
            || self
                .hole_prompt
                .as_ref()
                .is_some_and(untrim_holes::HolePrompt::picking_edges)
            || self
                .blend_surface_prompt
                .as_ref()
                .is_some_and(blend_surface::Prompt::selecting)
            || self.picking_face_edge()
            || self.picking_curve_match_edge()
            || self.picking_subcurve_edge()
            || divide_subcurve_pick
            || (self.picking_orient_curve()
                || self.picking_orient_edge()
                || self.picking_surface_offset_curve())
            || self.picking_array_curve()
            || self.picking_curve_array()
            || self.picking_draft_pull_curve()
            || self.picking_flow_guide()
            || self.picking_spiral_rail()
            || self.picking_conic_curve()
            || self.picking_rectangle_curve()
            || self.picking_ellipse_curve()
            || self.picking_curve_line()
            || (self.picking_arc_blend() || self.picking_blend_curve())
            || self.picking_line_curve()
            || self.picking_arc_extension_curve()
            || self.picking_tangent_curve()
            || self.picking_circle_around_curve()
            || self.picking_pipe_rail()
            || self.picking_splop_reference_curve())
            && self.plane_prompt.is_none()
            && model_input_active
            && !end_analysis_picking;
        let split_selection = self
            .edge_prompt
            .as_ref()
            .and_then(edge_commands::EdgePrompt::split_selection)
            .filter(|_| model_input_active && self.plane_prompt.is_none() && !end_analysis_picking);
        let normal_curve = self
            .translation_session
            .as_ref()
            .and_then(|session| session.normal.as_ref())
            .filter(|normal| {
                normal.direction.is_none()
                    && self.point_filter.is_none()
                    && self.point_constraint.is_none()
            })
            .and_then(|normal| normal.curve.as_ref());
        let edge_curve = split_selection
            .map(viboceros_command::SplitEdgeSelection::curve)
            .or_else(|| {
                self.line_input.filter(|i| i.wants_normal_origin())?;
                self.line_normal.as_ref()?.source.as_ref()?.curve()
            })
            .or_else(|| self.curve_line.as_ref()?.input.base_curve())
            .or_else(|| {
                self.arc_blend_session
                    .as_ref()?
                    .cursor_curve(self.plane_prompt.is_some())
            })
            .or_else(|| {
                self.blend_curve_session
                    .as_ref()
                    .filter(|_| self.plane_prompt.is_none())?
                    .cursor_curve()
            })
            .or(normal_curve)
            .or_else(|| {
                self.refinement_prompt
                    .as_ref()
                    .and_then(refinement::Prompt::cursor_curve)
            })
            .or_else(|| {
                self.conic_session
                    .as_ref()
                    .and_then(conic::Session::cursor_curve)
            })
            .or_else(|| {
                self.ellipse_session
                    .as_ref()
                    .and_then(ellipse::Session::cursor_curve)
            })
            .or_else(|| {
                self.circle_around_session
                    .as_ref()
                    .and_then(circle_around::Session::cursor_curve)
            })
            .or_else(|| {
                self.rectangle_session
                    .as_ref()
                    .or_else(|| self.plane_surface_session.as_ref().map(|s| &s.rectangle))
                    .or_else(|| {
                        self.rectangle_primitive_session
                            .as_ref()
                            .filter(|s| s.building_rectangle())
                            .map(|s| &s.rectangle)
                    })
                    .or_else(|| self.surface_flow_session.as_ref()?.plane.as_ref())
                    .and_then(rectangle::InputSession::cursor_curve)
            })
            .or_else(|| {
                self.orient_edge_session
                    .as_ref()
                    .filter(|_| self.point_filter.is_none() && self.point_constraint.is_none())
                    .and_then(orient_edge::Session::cursor_curve)
            })
            .or_else(|| {
                self.surface_offset_session
                    .as_ref()
                    .filter(|_| self.point_filter.is_none() && self.point_constraint.is_none())
                    .and_then(surface_curve_offset::Session::cursor_curve)
            })
            .or_else(|| {
                self.orient_curve_session
                    .as_ref()
                    .filter(|_| self.point_filter.is_none() && self.point_constraint.is_none())
                    .and_then(orient_curve::Session::cursor_curve)
            })
            .or_else(|| {
                self.array_curve_surface_session
                    .as_ref()
                    .filter(|_| self.point_filter.is_none() && self.point_constraint.is_none())
                    .and_then(array_curve_surface::Session::cursor_curve)
            })
            .or_else(|| {
                self.curve_array_session
                    .as_ref()
                    .filter(|_| self.point_filter.is_none() && self.point_constraint.is_none())
                    .and_then(curve_array::Session::cursor_curve)
            });
        let edge_curve = edge_curve.or_else(|| {
            self.orient_surface_session
                .as_ref()
                .and_then(orient_surface::Session::sphere_cursor_curve)
        });
        let edge_curve = edge_curve.or_else(|| {
            let reference = self.subcurve_prompt.as_ref()?.temporary_reference()?;
            (self.plane_prompt.is_none()
                && self.point_filter.is_none()
                && self.point_constraint.is_none())
            .then_some(reference.curve())
        });
        let edge_curve = edge_curve.or_else(|| {
            let reference = self.object_prompt.as_ref()?.divide_inputs.editor()?.reference.as_ref()?;
            (model_input_active && self.plane_prompt.is_none() && reference.current(&self.document))
                .then_some(reference.curve())
        });
        let surface_path = self.surface_path_prompt.as_ref().filter(|_| {
            model_input_active
                && self.plane_prompt.is_none()
                && self.point_filter.is_none()
                && self.point_constraint.is_none()
        });
        let edge_curve = edge_curve
            .or_else(|| surface_path?.point_curve(&self.document))
            .or_else(|| {
                self.curve_match_session
                    .as_ref()
                    .filter(|_| self.plane_prompt.is_none())?
                    .guide()
                    .map(|guide| guide.curve())
            });
        let surface_path_extrusion = surface_path.and_then(|path| path.preview(&self.document));
        let surface_path_boundary =
            surface_path.and_then(|path| path.boundary_preview(&self.document));
        let edge_parameters = surface_path.map_or_else(
            || split_selection.map_or(&[][..], viboceros_command::SplitEdgeSelection::parameters),
            |session| session.point_markers(),
        );
        let edge_distance_parameters =
            split_selection.and_then(viboceros_command::SplitEdgeSelection::distance_parameters);
        let edge_endpoints = match &self.edge_prompt {
            Some(edge_commands::EdgePrompt::Choice(selection)) if edge_pick => {
                Some(selection.endpoints())
            }
            _ => None,
        };
        let edge_analysis_view = self
            .commands
            .edge_analysis_view(&self.document)
            .ok()
            .flatten();
        let curvature_graph_view = self
            .commands
            .curvature_graph_view(&self.document)
            .ok()
            .flatten();
        let blend_curvature_display = self.blend_curvature_display();
        let direction_analysis_view = self.commands.direction_analysis_view(&self.document);
        let draft_angle_analysis_view = self.commands.draft_angle_analysis_view(&self.document);
        let curvature_analysis_view = self.commands.curvature_analysis_view(&self.document);
        let face_pack_view = self
            .face_pack_preview
            .view(
                &self.document,
                self.object_prompt
                    .as_ref()
                    .filter(|p| p.phase != object_selection::ObjectPromptPhase::Selecting)
                    .map(|p| &p.description),
            )
            .ok()
            .flatten();
        let deviation_view = self
            .commands
            .point_deviation_view(&self.document)
            .ok()
            .flatten();
        let curve_deviation_view = self.commands.curve_deviation_view(&self.document);
        let edge_zoom_view = self.commands.edge_zoom_view(&self.document).ok().flatten();
        let mut edge_highlights = self
            .edge_prompt
            .as_ref()
            .map_or_else(Vec::new, edge_commands::EdgePrompt::highlights);
        edge_highlights.extend(self.pipe_edge_highlights());
        if let Some(prompt) = &self.loft_prompt {
            edge_highlights.extend(prompt.edge_highlights());
        }
        if let Some(guide) = self.curve_match_guide()
            && let Some(edge) = guide.source().1
        {
            edge_highlights.push(crate::viewport::EdgePick { object: guide.object_id(), edge });
        }
        if let Some(prompt) = &self.hole_prompt {
            edge_highlights.extend(prompt.highlights());
        }
        if let Some(prompt) = &self.blend_surface_prompt {
            edge_highlights.extend(prompt.highlights());
        }
        if self.unjoin_prompt.is_none()
            && self.shell_prompt.is_none()
            && self.merge_face_prompt.is_none()
            && self.edge_fillet_prompt.is_none()
            && self.crease_prompt.is_none()
            && self.soft_crease_prompt.is_none()
            && self.shrink_prompt_mode().is_none()
            && !self.to_subd_pending()
            && !self.picking_subdivide()
            && self.extrude_subd_session.is_none()
            && self.inset_session.is_none()
            && !self.picking_extract_faces()
        {
            self.component_selection.valid_picks(&self.document);
        }
        let raw_mesh_face_highlights = self.component_selection.raw_face_picks(&self.document);
        let edge_document =
            edge_fillet::edit::source_document(&self.edge_blend_edit, &self.document);
        let mut component_highlights = self.component_selection.highlights(edge_document);
        component_highlights.extend(path_boundary.and_then(|boundary| {
            let index = boundary.face?;
            // Untrimmed surfaces use the same face picker but have no BrepFace component.
            matches!(
                self.document.object(boundary.object)?.geometry(),
                Geometry::Brep(_)
            )
            .then_some(crate::viewport::ComponentPick {
                object: boundary.object,
                kind: viboceros_command::ComponentSelectionKind::BrepFace,
                index,
            })
        }));
        component_highlights.extend(self.curve_offset_edge_highlights());
        if let Some(reference) = self
            .subcurve_prompt
            .as_ref()
            .and_then(subcurve_prompt::SubcurvePrompt::temporary_reference)
        {
            if let Some(edge) = reference.source().1 {
                component_highlights.push(crate::viewport::ComponentPick {
                    object: reference.object_id(),
                    index: edge,
                    kind: viboceros_command::ComponentSelectionKind::BrepEdge,
                });
            }
        }
        if let Some(p) = &self.fillet_surface_prompt {
            component_highlights.extend(p.highlights());
        }
        component_highlights.extend(
            self.merge_face_highlight()
                .filter(|p| p.kind != viboceros_command::ComponentSelectionKind::MeshFace),
        );
        let parametric_pick = model_input_active
            && (self.picking_reparameterize()
                || self
                    .refinement_prompt
                    .as_ref()
                    .is_some_and(refinement::Prompt::selecting)
                || self
                    .select_uv_prompt
                    .as_ref()
                    .is_some_and(|p| p.selecting()));
        let parametric_highlights = self
            .reparameterize_prompt
            .as_ref()
            .map(|p| p.highlights())
            .unwrap_or_default();
        let component_highlight_segments = self.merge_face_mesh_wires();
        let component_preselection = self.component_preselection_available();
        let control_point_pick = model_input_active
            && self.edge_pattern_prompt.is_none()
            && self.control_point_picking_available();
        let loop_pick = (model_input_active
            && self.edge_pattern_prompt.is_some()
            && self.plane_prompt.is_none()
            && !end_analysis_picking)
            .then_some(crate::viewport::ComponentPickFilter::MeshAndSubDEdges);
        let component_pick = loop_pick.or_else(|| {
            self.hole_prompt
                .as_ref()
                .and_then(|prompt| {
                    if !model_input_active || self.plane_prompt.is_some() || end_analysis_picking {
                        None
                    } else if prompt.picking_edges() {
                        Some(crate::viewport::ComponentPickFilter::Edges)
                    } else if prompt.picking_faces() {
                        Some(crate::viewport::ComponentPickFilter::Faces)
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    ((self.unjoin_prompt.is_some()
                        || self.edge_fillet_prompt.is_some()
                            && !self.adjusting_edge_blend()
                            && !self.edge_blend_waiting_for_next_size()
                            && !self.picking_edge_blend_edit())
                        && model_input_active
                        && self.plane_prompt.is_none()
                        && self.nested_measurement.is_none()
                        && !end_analysis_picking)
                        .then_some(if self.picking_edge_blend_faces() {
                            crate::viewport::ComponentPickFilter::BrepFaces
                        } else {
                            crate::viewport::ComponentPickFilter::Edges
                        })
                })
        });
        let component_pick = component_pick.or_else(|| {
            (((self.crease_prompt.is_some() && self.insert_prompt().is_none())
                || self.picking_soft_crease_edges())
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::Crease)
        });
        let component_pick = component_pick.or_else(|| {
            (self.picking_inset()
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::InsetFaces)
        });
        let component_pick = component_pick.or_else(|| {
            (self.picking_extrude_subd()
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::SubDExtrude)
        });
        let component_pick = component_pick.or_else(|| {
            (self.picking_extract_faces()
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::SurfaceAndSubDFaces)
        });
        let component_pick = component_pick.or_else(|| {
            ((self.shell_prompt.is_some())
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::Faces)
        });
        let component_pick = component_pick.or_else(|| {
            (self.picking_nonplanar_threshold()
                && model_input_active
                && self.plane_prompt.is_none()
                && !end_analysis_picking)
                .then_some(crate::viewport::ComponentPickFilter::RawMeshFaces)
        });
        let fence_selection = if end_analysis_picking || !model_input_active {
            None
        } else {
            self.fence_selection.as_ref()
        };
        let lasso_selection = if end_analysis_picking || !model_input_active {
            None
        } else {
            self.lasso_selection.as_ref()
        };
        let fence_curve_pick = fence_selection.is_some_and(|state| state.curve_pick);
        let curve_region_pick = model_input_active
            && (fence_curve_pick
                || self.boundary_selection.is_some()
                || (self.picking_pipe_rail() && !self.picking_pipe_chain())
                || matches!(
                    self.active_command,
                    Some(InteractiveCommand::SelVolumePipe { source: None, .. })
                ));
        let volume_object_pick = model_input_active
            && matches!(
                self.active_command,
                Some(InteractiveCommand::SelVolumeObject { .. })
            );
        let end_markers = self
            .end_analysis
            .as_ref()
            .and_then(|analysis| {
                collect_end_markers(
                    &self.document,
                    analysis.sources.iter().copied(),
                    analysis.options,
                )
                .ok()
            })
            .unwrap_or_default();
        let current_end_marker = self.end_analysis.as_ref().and_then(|analysis| {
            (!end_markers.is_empty()).then_some(analysis.current % end_markers.len())
        });
        let end_marker_color = self.end_analysis.as_ref().and_then(|analysis| {
            analysis
                .use_single_marker_color
                .then_some(analysis.marker_color)
        });
        let tween_corner_controls = self.tween_corner_controls().to_vec();
        let normal_surface = model_input_active
            .then(|| {
                self.orient_surface_location()
                    .or_else(|| {
                        self.surface_interpolation_session
                            .as_ref()?
                            .cursor_surface()
                    })
                    .or_else(|| self.short_path_session.as_ref()?.cursor_surface())
                    .or_else(|| self.surface_offset_session.as_ref()?.cursor_surface())
                    .or_else(|| self.select_uv_prompt.as_ref().and_then(|p| p.surface()))
                    .or_else(|| self.line_normal_surface())
                    .or_else(|| self.move_normal_surface())
                    .or_else(|| {
                        self.refinement_prompt
                            .as_ref()
                            .and_then(refinement::Prompt::surface)
                    })
            })
            .flatten();
        let selecting_normal = model_input_active
            && (self.picking_line_normal() || self.selecting_move_normal_reference());
        let curve_or_edge_pick = edge_pick
            && (extend_source_pick || loft_edge_pick || sweep_rail_edge_pick || self.picking_subcurve_edge()
                || divide_subcurve_pick
                || (self.picking_orient_curve()
                    || self.picking_orient_edge()
                    || self.picking_surface_offset_curve())
                || self.picking_array_curve()
                || self.picking_curve_array()
                || self.picking_draft_pull_curve()
                || self.picking_flow_guide()
                || self.picking_spiral_rail()
                || self.picking_conic_curve()
                || self.picking_rectangle_curve()
                || self.picking_ellipse_curve()
                || self.picking_curve_line()
                || self.picking_arc_blend()
                || (self.picking_blend_curve() && !self.picking_blend_surface_edge())
                || self.picking_line_curve()
                || self.picking_arc_extension_curve()
                || self.picking_tangent_curve()
                || self.picking_circle_around_curve()
                || (self.picking_pipe_rail() && !self.picking_pipe_chain())
                || self.picking_splop_reference_curve());
        let preview_document = surface_rebuild::viewport_document(
            edge_document,
            self.boolean_two_prompt.as_ref().and_then(|p| p.scene()),
            self.blend_surface_prompt
                .as_ref()
                .and_then(|p| p.scene())
                .or_else(|| {
                    self.edge_prompt
                        .as_ref()
                        .and_then(edge_commands::EdgePrompt::scene)
                })
                .or_else(|| self.tween_surfaces_prompt.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.fillet_surface_prompt.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.curve_fillet_session.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.offset_surface_session.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.curve_boolean_prompt.as_ref().and_then(|p| p.scene())),
            self.rebuild_preview
                .as_ref()
                .and_then(|p| p.scene())
                .or_else(|| self.refinement_prompt.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.weight_prompt.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.soft_crease_prompt.as_ref().and_then(|p| p.scene()))
                .or_else(|| self.crease_prompt.as_ref().and_then(|p| p.scene())),
        );
        let document = if self.nested_measurement.is_some() {
            &self.document
        } else {
            preview_document
        };
        let surface_apex = self
            .surface_extrusion_sources
            .as_ref()
            .filter(|_| model_input_active && self.plane_prompt.is_none())
            .and_then(|sources| sources.apex_draft(&self.document));
        let surface_extrusion = self
            .surface_extrusion_sources
            .as_ref()
            .filter(|_| {
                model_input_active
                    && self.plane_prompt.is_none()
                    && self.nested_measurement.is_none()
            })
            .and_then(|sources| sources.linear_preview(&self.document, self.active_command));
        let twist_preview = self
            .twist_session
            .as_ref()
            .and_then(|s| s.preview(self.active_command));
        let bend_preview = self.bend_session.as_ref().and_then(|s| {
            s.preview(
                self.active_command,
                self.commands.transform_scalar_default("Bend"),
            )
        });
        let stretch_preview = self
            .stretch_session
            .as_ref()
            .and_then(|s| s.preview(self.active_command));
        let taper_preview = self.taper_session.as_ref().and_then(|s| {
            s.preview(
                self.active_command,
                self.viewports[self.active_viewport].construction_plane(),
            )
        });
        let maelstrom_preview = self
            .maelstrom_session
            .as_ref()
            .filter(|_| self.circle_around_session.is_none() && self.tangent_session.is_none())
            .and_then(|s| {
                s.preview(
                    self.active_command,
                    self.viewports[self.active_viewport].construction_plane(),
                )
            });
        let surface_session = self
            .orient_surface_session
            .as_ref()
            .filter(|_| model_input_active);
        let surface_normals = self
            .viewports
            .iter()
            .map(|v| v.construction_plane().z_axis().as_vector())
            .collect::<Vec<_>>();
        let angle_plane = matches!(
            self.active_command,
            Some(
                InteractiveCommand::Twist {
                    points: [Some(_), Some(_), _],
                    ..
                } | InteractiveCommand::Maelstrom {
                    initial: Some(_),
                    ..
                }
            )
        )
        .then_some(self.drafting_plane)
        .flatten()
        .or_else(|| {
            if let Some(InteractiveCommand::ScaleByPlane(prompt)) = self.active_command {
                prompt
                    .plane
                    .zip(prompt.origin)
                    .map(|(plane, origin)| plane.with_origin(origin))
            } else {
                None
            }
        })
        .or_else(|| {
            maelstrom_preview
                .and_then(|p| p.circle_getter)
                .and_then(viboceros_command::circle_input::CircleInput::mouse_plane)
        });
        let angle_plane = angle_plane
            .or_else(|| self.curve_boolean_prompt.as_ref()?.plane())
            .or_else(|| {
                self.subd_ellipsoid_session
                    .as_ref()
                    .and(self.drafting_plane)
            })
            .or_else(|| self.torus_session.as_ref().and(self.drafting_plane))
            .or_else(|| self.subd_sphere_session.as_ref().and(self.drafting_plane))
            .or_else(|| self.subd_axial_session.as_ref().and(self.drafting_plane))
            .or_else(|| {
                self.circle_around_session
                    .as_ref()?
                    .input
                    .map(viboceros_command::circle_around_input::Input::frame)
            })
            .or_else(|| surface_session.and_then(orient_surface::Session::angle_plane))
            .or_else(|| self.polygon_session.as_ref()?.input.mouse_plane())
            .or_else(|| self.pyramid_session.as_ref()?.input.mouse_plane())
            .or_else(|| self.rectangle_mouse_plane())
            .or_else(|| {
                self.conic_session
                    .as_ref()
                    .and_then(|s| s.input.mouse_plane())
            });
        let solid_axial_input = (model_input_active && self.plane_prompt.is_none())
            .then(|| self.solid_axial_preview_input())
            .flatten();
        let pipe_preview = self
            .pipe_session
            .as_ref()
            .filter(|_| model_input_active && self.plane_prompt.is_none())
            .and_then(pipe::Session::preview);
        let offset_preview = self
            .curve_offset_session
            .as_ref()
            .filter(|_| model_input_active && self.plane_prompt.is_none())
            .and_then(|session| session.preview(self.document.tolerance()));
        let cutting_draft = self.cutting_draft();
        let cutting_sources = cutting_draft.and_then(|draft| self.cutting_sources(draft));
        let cutting_preview =
            cutting_draft
                .zip(cutting_sources.as_ref())
                .map(|(draft, sources)| crate::viewport::CuttingPreview {
                    draft,
                    bounds: &sources.bounds,
                    extent: sources.extent,
                    result: self
                        .cutting_preview
                        .result(draft, sources, self.document.tolerance()),
                });
        let polygon_input = self
            .polygon_session
            .as_ref()
            .filter(|_| {
                model_input_active
                    && self.plane_prompt.is_none()
                    && self.circle_around_session.is_none()
            })
            .map(|session| session.input);
        let pyramid_input = self
            .pyramid_session
            .as_ref()
            .filter(|_| {
                model_input_active
                    && self.plane_prompt.is_none()
                    && self.circle_around_session.is_none()
            })
            .map(|s| s.input);
        let solid_axial_fit = model_input_active
            .then(|| {
                self.solid_axial_fit_preview()
                    .or_else(|| self.maelstrom_fit_preview())
            })
            .flatten();
        let tapered_extrusion = self
            .tapered_extrusion_session
            .as_ref()
            .filter(|_| {
                model_input_active
                    && self.plane_prompt.is_none()
                    && self.nested_measurement.is_none()
            })
            .and_then(|session| session.preview_edges(&self.document, self.active_command));
        let translation_constraint = model_input_active
            .then(|| {
                self.translation_constraint()
                    .or_else(|| surface_extrusion.map(|preview| preview.constraint))
                    .or_else(|| self.tapered_distance_constraint())
                    .or_else(|| self.line_axis_constraint())
                    .or_else(|| pyramid_input?.point_constraint())
                    .or_else(|| {
                        solid_axial_input
                            .and_then(viboceros_command::solid_axial::Input::height_constraint)
                    })
                    .or_else(|| {
                        self.refinement_prompt
                            .as_ref()
                            .and_then(refinement::Prompt::destination_constraint)
                    })
                    .or_else(|| self.conic_session.as_ref()?.input.point_constraint())
            })
            .flatten();
        let curve_points = self
            .plane_prompt
            .as_ref()
            .map_or(self.curve_points.as_slice(), |prompt| {
                prompt.points.as_slice()
            });
        let point_filter = self
            .plane_prompt
            .is_none()
            .then_some(self.point_filter.filter(|_| model_input_active))
            .flatten();
        let point_constraint = self
            .plane_prompt
            .is_none()
            .then_some(self.point_constraint.filter(|_| model_input_active))
            .flatten();
        let connect_first = self
            .picking_curve_connect()
            .then(|| self.connect_first_id())
            .flatten();
        let curve_connect_pick = model_input_active && connect_first.is_some();
        let selection_excluded_object = self
            .planar_boolean_prompt
            .as_ref()
            .and_then(|p| p.first)
            .or_else(|| {
                self.fillet_surface_prompt
                    .as_ref()
                    .and_then(|p| p.excluded())
            })
            .or(connect_first)
            .or_else(|| self.curve_match_first_id());
        let selection_allowed_objects = self
            .offset_surface_session
            .as_ref()
            .filter(|_| self.nested_measurement.is_none())
            .map(|s| s.ids())
            .or_else(|| {
                self.offset_mesh_session
                    .as_ref()
                    .filter(|s| s.flipping())
                    .map(|s| s.ids())
            })
            .or_else(|| {
                (self.plane_prompt.is_none() && self.nested_measurement.is_none())
                    .then(|| self.divide_direction_sources())
                    .flatten()
            })
            .or_else(|| {
                self.object_prompt
                    .as_ref()
                    .and_then(|p| self.curvature_graph_selection_ids(p.description.command))
                    .or_else(|| {
                        self.reparameterize_prompt
                            .as_ref()
                            .filter(|p| p.selecting())
                            .and_then(|p| p.source_id())
                            .map(|id| [id].into_iter().collect())
                    })
                    .or_else(|| {
                        self.refinement_prompt
                            .as_ref()
                            .filter(|p| p.selecting())
                            .map(|p| {
                                self.document
                                    .selectable_objects()
                                    .filter(|o| p.accepts(o.geometry()))
                                    .map(|o| o.id())
                                    .collect()
                            })
                    })
            });
        let selection_allowed_objects = if self.picking_edge_blend_edit() {
            Some(
                self.document
                    .selectable_objects()
                    .filter(|object| object.geometry_snapshot().edge_blend_recipe().is_some())
                    .map(|object| object.id())
                    .collect(),
            )
        } else if self
            .select_uv_prompt
            .as_ref()
            .is_some_and(|p| p.selecting())
        {
            Some(
                self.document
                    .selectable_objects()
                    .filter(|o| viboceros_command::select_uv_rows::accepts(o.geometry()))
                    .map(|o| o.id())
                    .collect(),
            )
        } else {
            selection_allowed_objects
        };
        let viewport_positions = &self.viewport_positions;
        let catenary_input = self
            .catenary_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let spiral_input = self
            .spiral_session
            .as_ref()
            .map(|s| s.input.clone())
            .filter(|_| model_input_active);
        let hyperbola_input = self
            .hyperbola_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let circle_preview = model_input_active.then(|| self.circle_preview()).flatten();
        let torus_fit_preview = model_input_active
            .then(|| self.torus_fit_preview())
            .flatten();
        let mesh_sphere_topology = self.mesh_sphere_preview_topology();
        let mesh_sphere_fit_preview = model_input_active
            .then(|| self.mesh_sphere_fit_preview())
            .flatten();
        let sphere_preview = model_input_active
            .then(|| self.sphere_preview_input())
            .flatten();
        let circle_deform_input = self
            .circle_deform_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let tangent_input = self
            .tangent_session
            .as_ref()
            .filter(|_| model_input_active)
            .map(|s| crate::viewport::TangentPreview {
                sphere: s.sphere(),
                mesh_sphere_topology,
                contacts: &s.input,
                output: s.output,
                arc: s.support.as_ref(),
                arc_output: self.arc_deform_session.map(|s| s.output()),
            });
        let circle_around_output = self
            .circle_around_session
            .as_ref()
            .and_then(|s| s.output)
            .filter(|_| model_input_active);
        let arc_output = self
            .arc_deform_session
            .map(|s| s.output())
            .filter(|_| model_input_active);
        let arc_preview = self
            .arc_preview()
            .map(|p| {
                (
                    p,
                    self.drafting_plane.unwrap_or_else(|| {
                        self.viewports[self.active_viewport].construction_plane()
                    }),
                )
            })
            .filter(|_| model_input_active);
        let arc_extension_input = self
            .arc_extension_session
            .as_ref()
            .map(|s| &s.input)
            .filter(|_| model_input_active);
        let arc_tilted_input = self
            .arc_tilted_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let circle_around_input = self
            .circle_around_session
            .as_ref()
            .and_then(|s| Some((s.input?, s.sphere())))
            .filter(|_| model_input_active);
        let ellipse_input = self
            .ellipse_session
            .as_ref()
            .filter(|s| s.ellipsoid_output().is_none())
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let ellipsoid_preview = model_input_active
            .then(|| self.ellipsoid_preview())
            .flatten();
        let parabola_input = self
            .parabola_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let paraboloid_input = self
            .paraboloid_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active && self.plane_prompt.is_none());
        let conic_input = self
            .conic_session
            .as_ref()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let conic_reference = self
            .conic_session
            .as_ref()
            .and_then(|s| s.reference.as_ref())
            .filter(|_| model_input_active);
        let rectangle_input = self
            .rectangle_getter()
            .map(|s| s.input)
            .filter(|_| model_input_active);
        let mesh_boundary_edges = self
            .face_create_session
            .as_ref()
            .filter(|s| edge_pick && s.boundary_pick())
            .map(|s| s.boundary_segments());
        let insert_edges = match self.crease_prompt.as_ref() {
            Some(crease::Prompt::Insert(p)) => p.session.as_ref().map(|s| s.source_edges()),
            _ => None,
        };
        let insert_mesh = match self.crease_prompt.as_ref() {
            Some(crease::Prompt::Insert(p)) => {
                p.session.as_ref().and_then(|s| s.source_pick_mesh())
            }
            _ => None,
        };
        let length_pick = self.chain_prompt.is_none()
            && (self.length_chain_available() || self.nested_length_wants_source())
            && model_input_active;
        let mut length_highlights = self.length_choice_highlights().to_vec();
        length_highlights.extend(self.nested_length_highlights());
        let nested_length_guides = self
            .nested_measurement
            .as_ref()
            .map_or_else(Vec::new, nested_measurement::Session::length_guides);
        let srf_pt_input = model_input_active.then(|| self.srf_pt_input()).flatten();
        let surface_point_grid = self
            .surface_point_grid_session
            .as_ref()
            .filter(|_| model_input_active)
            .and_then(surface_point_grid::Session::preview);
        let selecting_perpendicular = model_input_active
            && (self.picking_curve_line()
                || (self.picking_arc_blend() || self.picking_blend_curve()));
        let isocurve_guides = self
            .curve_offset_session
            .as_ref()
            .map(curve_offset::Session::portion_guides)
            .unwrap_or_else(|| {
                self.refinement_prompt
                    .as_ref()
                    .map_or(&[], refinement::Prompt::guides)
            });
        let distribution_source_pick = self.selecting_distribution_sources();
        let radius_input = self
            .radius_session
            .as_ref()
            .filter(|_| {
                model_input_active
                    && self.plane_prompt.is_none()
                    && self.object_prompt.is_none()
                    && matches!(self.active_command, Some(InteractiveCommand::Radius { .. }))
            })
            .and_then(|session| session.viewport_input(self.document.selected_object_count() != 0));
        let curvature_session = self
            .curvature_session
            .as_ref()
            .filter(|_| model_input_active && self.plane_prompt.is_none());
        let alignment_curve_pick = self
            .align_session
            .as_ref()
            .filter(|_| self.picking_alignment_curve())
            .map(align::Session::sources);
        let placement_preview = if model_input_active && self.plane_prompt.is_none() {
            self.align_session
                .as_ref()
                .and_then(align::Session::preview)
                .or_else(|| {
                    self.distribute_session
                        .as_ref()
                        .and_then(distribute::Session::layout_preview)
                        .map(viboceros_command::distribute::Layout::placement)
                })
        } else {
            None
        };
        let edge_blend_double_click = self.edge_fillet_prompt.is_some()
            && !self.picking_edge_blend_chain()
            && component_pick == Some(crate::viewport::ComponentPickFilter::Edges);
        let mut sweep_rail_highlights = self.sweep_two_rails
            .as_ref()
            .into_iter()
            .flat_map(|session| session.rail_targets())
            .filter(|target| matches!(target, viboceros_command::chain_selection::Target::Edge(..)))
            .chain(self.sweep_session.iter().flat_map(sweep::Session::rail_targets))
            .collect::<Vec<_>>();
        let chain_highlights = self.chain_prompt.as_ref()
            .map_or(length_highlights.as_slice(), |p| p.highlights());
        let chain_highlights = if model_input_active && !sweep_rail_highlights.is_empty() {
            sweep_rail_highlights.extend_from_slice(chain_highlights);
            sweep_rail_highlights.as_slice()
        } else {
            chain_highlights
        };
        let chain_pick =
            self.chain_prompt.is_some() && !self.picking_edge_blend_chain() && model_input_active;
        let edge_handle_input = model_input_active
            && self.plane_prompt.is_none()
            && self.nested_measurement.is_none()
            && !self.zoom_window_pending
            && self.zoom_target.is_none();
        let edge_blend_handles = if edge_handle_input {
            self.edge_blend_size_handles()
        } else {
            Vec::new()
        };
        let edge_placement_curves = if edge_handle_input {
            self.edge_handle_placement_curves(edge_document)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let edge_blend_handle_mode = self.edge_handle_mode(&edge_placement_curves);
        let show_edge_blend_handles = self.show_edge_size_handles();
        let sweep = self.sweep_session.as_ref().filter(|_| edge_handle_input);
        let curve_seam_editor = self.curve_seam_session.as_ref()
            .filter(|session| edge_handle_input && !session.selecting())
            .map(|session| &session.editor)
            .or_else(|| sweep.and_then(sweep::Session::seam_editor))
            .or_else(|| self.sweep_two_rails.as_ref()
                .filter(|_| edge_handle_input)
                .and_then(sweep_two_rails::Session::seam_editor))
            .or_else(|| self.object_prompt.as_ref()
                .filter(|_| edge_handle_input)
                .and_then(|pending| pending.divide.as_ref())
                .and_then(|session| session.seam_editor(&self.document)));
        let loft = self.loft_prompt.as_ref().filter(|_| edge_handle_input);
        let surface_draft_wires = if edge_handle_input {
            loft.map(loft::Prompt::preview_wires)
                .or_else(|| self.sweep_session.as_ref().map(sweep::Session::preview_wires))
                .or_else(|| self.sweep_two_rails.as_ref().map(sweep_two_rails::Session::preview_wires))
                .unwrap_or(&[])
        } else {
            &[]
        };
        let sweep_slash = self.sweep_two_rails.as_ref()
            .filter(|_| edge_handle_input)
            .and_then(sweep_two_rails::Session::slash_input);
        let divide_portions = self.object_prompt.as_ref()
            .filter(|_| model_input_active)
            .map_or_else(Vec::new, |pending| pending.divide_inputs.curves(&self.document).collect());
        let seam_markers = curve_seam_editor.map(curve_seam::Editor::markers)
            .or_else(|| sweep.and_then(sweep::Session::alignment_markers))
            .or_else(|| loft.map(loft::Prompt::seam_markers));
        let surface_seam = self.surface_seam_session.as_ref()
            .filter(|_| edge_handle_input)
            .and_then(surface_seam::Session::overlay);
        let viewports = &mut self.viewports;
        if let Some(render_state) = render_state {
            crate::viewport_gpu::set_viewport_count(render_state, viewports.len());
        }
        egui::CentralPanel::default().show(ui, |ui| {
            let available = ui.available_rect_before_wrap();
            let indices = (0..viewports.len())
                .filter(|index| *index != active_viewport)
                .chain(std::iter::once(active_viewport));
            for index in indices {
                if maximized_viewport.is_none() || maximized_viewport == Some(index) {
                    let position = if maximized_viewport.is_some() {
                        [0.0, 1.0, 0.0, 1.0]
                    } else {
                        viewport_positions[index]
                    };
                    let rect = viewport_rect(available, position);
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(index)
                            .max_rect(rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    child.set_clip_rect(rect);
                    viewport_outputs[index] = viewports[index].show(
                        &mut child,
                        document,
                        ViewportInput {
                            direction: self
                                .direction_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map(direction::Session::overlay),
                            surface_apex,
                            surface_extrusion,
                            tapered_extrusion,
                            surface_path_extrusion,
                            surface_path_boundary,
                            insert_edges,
                            insert_mesh,
                            offset_mesh_preview: self
                                .offset_mesh_session
                                .as_ref()
                                .and_then(|s| s.preview()),
                            placement_preview,
                            alignment_curve_pick,
                            radius_input,
                            curvature_input: curvature_session.and_then(curvature::Session::input),
                            curvature_guides: curvature_session
                                .and_then(curvature::Session::guides),
                            alignment_plane_preview: self
                                .align_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .and_then(align::Session::rectangle_preview),
                            distribution_source_pick,
                            offset_subd_edges: self.offset_subd_session.as_ref().map(|s| s.edges()),
                            inset_edges: self.inset_session.as_ref().map(|s| s.edges()),
                            extrude_subd_edges: self
                                .extrude_subd_session
                                .as_ref()
                                .map(|s| s.edges()),
                            soft_crease: self.soft_crease_prompt.as_ref().and_then(|p| p.overlay()),
                            drafting,
                            evaluate_point: match self.active_command {
                                Some(InteractiveCommand::EvaluatePoint {
                                    options,
                                    pending: None,
                                }) if model_input_active && self.plane_prompt.is_none() => {
                                    Some(options)
                                }
                                _ => None,
                            },
                            angle_plane,
                            point_filter,
                            point_constraint,
                            translation_constraint,
                            curve_line_input: self
                                .curve_line
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map(|s| &s.input),
                            line_input: self
                                .line_input
                                .filter(|_| model_input_active && self.plane_prompt.is_none()),
                            normal_surface,
                            mesh_constraint: self
                                .mesh_polyline_session
                                .as_ref()
                                .and_then(polyline_on_mesh::Session::index),
                            surface_curve_close_point: self
                                .surface_interpolation_session
                                .as_ref()
                                .and_then(surface_interpolation::Session::close_point)
                                .or_else(|| self.mesh_polyline_session.as_ref()?.close_point()),
                            zoom_window: zoom_window_pending,
                            rect_selection_mode: selection_window_override,
                            circular_selection: match circular_selection {
                                Some(CircularSelectionState::PickCenter(_)) => {
                                    Some(CircularSelectionInput::PickCenter)
                                }
                                Some(CircularSelectionState::PickRadius {
                                    mode,
                                    center,
                                    viewport,
                                }) if viewport == index => {
                                    Some(CircularSelectionInput::PickRadius { mode, center })
                                }
                                Some(CircularSelectionState::PickRadius { .. }) => {
                                    Some(CircularSelectionInput::Waiting)
                                }
                                None => None,
                            },
                            fence_selection: match fence_selection {
                                Some(state) if state.curve_pick => None,
                                Some(state) if state.viewport.is_none() => {
                                    Some(FenceSelectionInput::PickFirst)
                                }
                                Some(state) if state.viewport == Some(index) => {
                                    Some(FenceSelectionInput::Continue(&state.points))
                                }
                                Some(_) => Some(FenceSelectionInput::Waiting),
                                None => None,
                            },
                            lasso_selection: match lasso_selection {
                                Some(state)
                                    if state.viewport.is_none()
                                        || state.viewport == Some(index) =>
                                {
                                    Some(LassoSelectionInput::Capture {
                                        points: &state.points,
                                        mode: state.mode,
                                    })
                                }
                                Some(_) => Some(LassoSelectionInput::Waiting),
                                None => None,
                            },
                            zoom_target: match zoom_target {
                                Some(ZoomTargetState::PickTarget) => {
                                    Some(ZoomTargetInput::PickTarget)
                                }
                                Some(ZoomTargetState::PickWindow { target, viewport })
                                    if viewport == index =>
                                {
                                    Some(ZoomTargetInput::PickWindow(target))
                                }
                                Some(ZoomTargetState::PickWindow { .. }) => {
                                    Some(ZoomTargetInput::Waiting)
                                }
                                None => None,
                            },
                            object_filter: if self.offset_subd_session.is_some() {
                                Some(viboceros_command::ObjectSelectionFilter::SubD)
                            } else if selecting_perpendicular {
                                Some(viboceros_command::ObjectSelectionFilter::Curves)
                            } else if selecting_normal {
                                Some(viboceros_command::ObjectSelectionFilter::Parametric)
                            } else if plane_object_pick {
                                Some(viboceros_command::ObjectSelectionFilter::Any)
                            } else if end_analysis_picking || curve_region_pick {
                                Some(viboceros_command::ObjectSelectionFilter::Curves)
                            } else if volume_object_pick {
                                Some(viboceros_command::ObjectSelectionFilter::Any)
                            } else {
                                object_filter
                            },
                            selection_excluded_object,
                            curve_connect_pick,
                            selection_allowed_objects: selection_allowed_objects.as_ref(),
                            selection_preview: if self.surface_path_prompt.is_some()
                                || plane_object_pick
                                || end_analysis_picking
                                || curve_region_pick
                                || volume_object_pick
                            {
                                None
                            } else {
                                selection_preview
                            },
                            selection_preview_ids: &selection_preview_ids,
                            point_cloud_remove_target,
                            point_cloud_highlights: &point_cloud_highlights,
                            isocurve_guides,
                            select_uv_rows: self.select_uv_prompt.as_ref().and_then(|p| p.picker()),
                            control_removal: self
                                .refinement_prompt
                                .as_ref()
                                .and_then(refinement::Prompt::control_removal),
                            blend_curve: self
                                .blend_curve_session
                                .as_ref()
                                .filter(|s| {
                                    model_input_active
                                        && self.plane_prompt.is_none()
                                        && !s.flip
                                        && !s.point_prompt
                                })
                                .map(|s| s.preview_input()),
                            blend_curve_curvature: blend_curvature_display
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none()),
                            arc_blend: self
                                .arc_blend_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map(|s| s.preview_input()),
                            preview_curve: self
                                .blend_curve_session
                                .as_ref()
                                .and_then(|s| s.preview_input().preview())
                                .or_else(|| {
                                    self.arc_blend_session
                                        .as_ref()
                                        .and_then(|s| s.preview_input().preview())
                                })
                                .or(preview_curve.as_deref())
                                .or_else(|| {
                                    subcurve_preview
                                        .as_ref()
                                        .filter(|p| p.show_curve)
                                        .map(|p| &p.geometry.curve)
                                })
                                .or_else(|| {
                                    self.ribbon_session
                                        .as_ref()
                                        .filter(|_| model_input_active && self.plane_prompt.is_none())
                                        .and_then(|s| s.portion_preview(&self.document))
                                }),
                            preview_polycurves: self
                                .fillet_corners_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map_or(&[], fillet_corners::Session::preview),
                            edge_blend_curves: if model_input_active && self.plane_prompt.is_none()
                            {
                                self.edge_blend_preview.curves()
                            } else {
                                &[]
                            },
                            edge_blend_handles: &edge_blend_handles,
                            show_edge_blend_handles,
                            edge_blend_handle_mode,
                            preview_curves: self
                                .ribbon_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .and_then(|s| s.preview_curves(&self.document))
                                .or_else(|| {
                                    self.curve_connect_session
                                        .as_ref()
                                        .filter(|_| curve_connect_pick)
                                        .and_then(|s| s.preview_curves(&self.document))
                                })
                                .or_else(|| {
                                    self.curve_match_session
                                        .as_ref()
                                        .filter(|_| model_input_active && self.plane_prompt.is_none())
                                        .and_then(curve_match::Session::preview)
                                })
                                .or_else(|| {
                                    self.curve_extend_session
                                        .as_ref()
                                        .filter(|_| model_input_active && self.plane_prompt.is_none())
                                        .and_then(curve_extend::Session::preview)
                                })
                                .or_else(|| {
                                    self.face_create_session
                                        .as_ref()
                                        .map(face_create::Session::preview_curves)
                                })
                                .or_else(|| {
                                    self.subd_ellipsoid_session
                                        .as_ref()
                                        .map(subd_ellipsoid::Session::preview_curves)
                                })
                                .or_else(|| {
                                    self.subd_sphere_session
                                        .as_ref()
                                        .map(subd_sphere::Session::preview_curves)
                                })
                                .or_else(|| {
                                    self.subd_axial_session
                                        .as_ref()
                                        .map(subd_axial::Session::preview_curves)
                                })
                                .or_else(|| {
                                    self.rectangle_primitive_session
                                        .as_ref()
                                        .map(rectangle_primitives::Session::preview_curves)
                                })
                                .or_else(|| {
                                    self.surface_offset_session
                                        .as_ref()
                                        .map(surface_curve_offset::Session::preview_curves)
                                        .or_else(|| {
                                            self.short_path_session
                                                .as_ref()
                                                .map(short_path::Session::preview_curves)
                                        })
                                        .or_else(|| {
                                            self.surface_interpolation_session
                                                .as_ref()
                                                .map(surface_interpolation::Session::preview_curves)
                                        })
                                        .or_else(|| {
                                            self.mesh_polyline_session
                                                .as_ref()
                                                .map(polyline_on_mesh::Session::preview_curves)
                                        })
                                })
                                .unwrap_or_default(),
                            preview_points: orient_markers
                                .as_deref()
                                .or_else(|| {
                                    self.surface_interpolation_session
                                        .as_ref()
                                        .map(surface_interpolation::Session::points)
                                })
                                .or_else(|| {
                                    self.mesh_polyline_session
                                        .as_ref()
                                        .map(polyline_on_mesh::Session::points)
                                })
                                .or(division_preview.as_deref())
                                .or_else(|| {
                                    self.refinement_prompt
                                        .as_ref()
                                        .and_then(refinement::Prompt::markers)
                                })
                                .unwrap_or_else(|| {
                                    subcurve_preview
                                        .as_ref()
                                        .map_or(&[], |p| &p.geometry.endpoints)
                                }),
                            mirror_preview,
                            translation_preview,
                            affine_preview,
                            instance_preview,
                            catenary_input,
                            spiral_input: spiral_input.as_ref(),
                            hyperbola_input,
                            parabola_input,
                            paraboloid_input,
                            ellipse_input,
                            ellipsoid_preview,
                            tangent: tangent_input,
                            arc_tilted_input,
                            arc_extension_input,
                            arc_output,
                            arc_preview,
                            circle_around_input,
                            solid_axial_input,
                            pipe_preview,
                            cutting_preview,
                            offset_preview,
                            polyline_input: self
                                .polyline_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map(|session| crate::viewport::PolylinePreview {
                                    input: &session.input,
                                    direction_lock: session.direction_lock,
                                }),
                            polygon_input,
                            pyramid_input,
                            solid_axial_fit,
                            torus_preview_curves: self
                                .torus_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .map_or(&[], torus::Session::preview_curves),
                            torus_fit_preview,
                            mesh_torus_preview: self
                                .torus_session
                                .as_ref()
                                .filter(|_| model_input_active && self.plane_prompt.is_none())
                                .and_then(torus::Session::mesh_preview),
                            mesh_sphere_topology,
                            mesh_sphere_fit_preview,
                            sphere_preview,
                            circle_around_output,
                            circle_preview,
                            circle_deform_input,
                            conic_input,
                            conic_reference,
                            rectangle_input,
                            box_square_plane: rectangle_input.and_then(|_| {
                                self.rectangle_primitive_session.as_ref()?.square_plane()
                            }),
                            rectangle_mesh_counts: rectangle_input.and_then(|_| {
                                self.rectangle_primitive_session
                                    .as_ref()?
                                    .mesh_plane_preview_counts()
                            }),
                            srf_pt_input,
                            surface_point_grid,
                            surface_flow_preview: self
                                .surface_flow_session
                                .as_ref()
                                .and_then(|s| s.preview())
                                .filter(|_| model_input_active),
                            flow_preview: self
                                .flow_session
                                .as_ref()
                                .and_then(flow::Session::preview)
                                .filter(|_| model_input_active),
                            flow_local_preview: self
                                .flow_session
                                .as_ref()
                                .and_then(flow::Session::local_preview)
                                .filter(|_| model_input_active),
                            twist_preview,
                            bend_preview,
                            stretch_preview,
                            taper_preview,
                            maelstrom_preview,
                            orient_surface_preview: surface_session
                                .and_then(|s| s.deformation(surface_normals[index])),
                            face_pick,
                            parametric_pick,
                            parametric_highlights: &parametric_highlights,
                            component_preselection,
                            control_point_pick,
                            component_pick,
                            edge_blend_double_click,
                            component_previews: self
                                .edge_pattern_prompt
                                .as_ref()
                                .map_or(&[], |p| p.preview()),
                            component_highlights: &component_highlights,
                            raw_mesh_face_highlights: Some(&raw_mesh_face_highlights),
                            component_highlight_segments: &component_highlight_segments,
                            edge_pick,
                            edge_contact_pick: extend_source_pick || loft_edge_pick || matches!(
                                self.edge_prompt,
                                Some(edge_commands::EdgePrompt::Match(_))
                            ),
                            mesh_boundary_edges,
                            curve_or_edge_pick,
                            chain_pick,
                            length_pick,
                            nested_length_guides: &nested_length_guides,
                            chain_highlights,
                            point_deviation: deviation_view.as_ref(),
                            curve_deviation: curve_deviation_view.as_ref(),
                            edge_analysis: edge_analysis_view.as_ref(),
                            curvature_graph: curvature_graph_view.as_ref(),
                            direction_analysis: self
                                .offset_surface_session
                                .as_ref()
                                .map(|s| s.directions())
                                .or(direction_analysis_view.as_ref()),
                            draft_angle_analysis: draft_angle_analysis_view.as_ref(),
                            curvature_analysis: curvature_analysis_view.as_ref(),
                            face_packs: face_pack_view.as_ref(),
                            edge_zoom: edge_zoom_view.as_ref(),
                            edge_highlights: &edge_highlights,
                            edge_endpoints,
                            edge_curve,
                            edge_parameters,
                            edge_distance_parameters,
                            end_markers: &end_markers,
                            curve_seams: seam_markers.as_deref().and_then(|markers| {
                                curve_seam_editor.map(|editor| editor.overlay(markers, index))
                                    .or_else(|| sweep?.alignment_overlay(markers))
                                    .or_else(|| loft?.seam_overlay(markers, index))
                            }),
                            surface_draft_wires,
                            curve_portions: &divide_portions,
                            sweep_slash,
                            surface_seam,
                            current_end_marker,
                            end_marker_color,
                            surface_corners: &tween_corner_controls,
                        },
                        curve_points,
                        index,
                        index == active_viewport,
                    );
                }
            }
            ui.advance_cursor_after_rect(available);
        });
        if let Some((viewport, event)) = viewport_outputs
            .iter()
            .enumerate()
            .find_map(|(viewport, output)| output.curve_seam_event.map(|event| (viewport, event)))
            && self.apply_curve_seam_event(viewport, event)
        {
            ui.ctx().request_repaint();
        }
        if edge_handle_input {
            self.update_loft_seam_preview(ui.ctx());
        }
        let surface_seam_contact = viewport_outputs
            .iter()
            .filter_map(|output| output.surface_seam_contact)
            .max_by_key(|contact| contact.accept);
        if self.update_surface_seam_contact(surface_seam_contact) {
            ui.ctx().request_repaint();
        }
        let parametric_menu_consumed = self.show_reparameterize_menu(ui, &viewport_outputs);
        let menu_action = self.show_selection_menu(ui);
        let mut menu_consumed = parametric_menu_consumed || menu_action.is_some();
        if let Some(object_id) = menu_action {
            let choice = self.selection_menu.take().unwrap().choice;
            if let Some(object_id) = object_id {
                self.apply_viewport_selection_click(
                    SelectionClick {
                        object_id: Some(object_id),
                        mode: choice.mode,
                    },
                    Some((choice.viewport, choice.pointer)),
                );
            }
        } else if let Some(menu) = self.selection_menu.as_mut() {
            if ui.input(|input| {
                (!ui.ctx().egui_wants_keyboard_input() && input.key_pressed(egui::Key::Enter))
                    || input.pointer.secondary_clicked()
            }) {
                let click = menu.highlighted_click();
                let pick = (menu.choice.viewport, menu.choice.pointer);
                self.selection_menu = None;
                self.apply_viewport_selection_click(click, Some(pick));
                menu_consumed = true;
            } else if ui.input(|input| input.pointer.primary_clicked()) {
                let pointer = ui.input(|input| input.pointer.interact_pos());
                let original = pointer.is_some_and(|pointer| {
                    viewport_outputs.iter().enumerate().any(|(index, output)| {
                        (output.selection_choice.is_some() || output.selection_click.is_some())
                            && menu.is_original_pick(index, pointer)
                    })
                });
                if original {
                    menu.cycle();
                    menu_consumed = true;
                } else {
                    self.selection_menu = None;
                    menu_consumed = !viewport_outputs.iter().any(|output| {
                        output.selection_choice.is_some()
                            || output
                                .selection_click
                                .as_ref()
                                .is_some_and(|click| click.object_id.is_some())
                    });
                }
            }
        }
        let mut handled_action = false;
        if self.update_edge_blend_placement_hover(
            viewport_outputs
                .iter()
                .find_map(|output| output.edge_blend_placement_hover),
        ) {
            ui.ctx().request_repaint();
        }
        let edge_hover = viewport_outputs
            .iter()
            .find_map(|output| output.edge_hover_parameter);
        if let Some(parameter) = edge_hover {
            self.hover_divide_subcurve(parameter);
        }
        self.update_surface_path_boundary_preview(edge_hover, ui.ctx());
        let drafting_hover = viewport_outputs
            .iter()
            .enumerate()
            .find_map(|(viewport, output)| {
                output
                    .drafting_hover
                    .map(|point| (point, viewport, output.drafting_hover_is_free))
            });
        let alignment_hover = viewport_outputs
            .iter()
            .enumerate()
            .find_map(|(viewport, output)| {
                (output.drafting_resolved_hover.is_some() || output.alignment_curve_hover.is_some())
                    .then_some((
                        output.drafting_resolved_hover,
                        output.alignment_curve_hover,
                        viewport,
                    ))
            });
        let (align_point, align_curve, align_view) =
            alignment_hover.unwrap_or((None, None, self.active_viewport));
        if self.update_align_preview(align_point, align_curve, align_view) {
            ui.ctx().request_repaint();
        }
        let direction_readout = viewport_outputs
            .iter()
            .find_map(|output| output.direction_readout);
        if self.update_direction_readout(direction_readout) {
            ui.ctx().request_repaint();
        }
        if !ui.input(|input| {
            input.pointer.primary_down()
                || input.pointer.button_released(egui::PointerButton::Primary)
        }) {
            let radius_hover = viewport_outputs
                .iter()
                .enumerate()
                .find_map(|(view, output)| {
                    let (pixel, hit) = output.radius_hover?;
                    Some((view, pixel, hit))
                });
            if self.update_radius_hover(radius_hover) {
                ui.ctx().request_repaint();
            }
            let curvature_hover = viewport_outputs
                .iter()
                .enumerate()
                .find_map(|(view, output)| {
                    let (pixel, hit) = output.curvature_hover?;
                    Some((view, pixel, hit))
                });
            if self.update_curvature_hover(curvature_hover) {
                ui.ctx().request_repaint();
            }
        }
        let resolved_drafting_hover = viewport_outputs
            .iter()
            .find_map(|output| output.drafting_resolved_hover);
        let apex_hover = (model_input_active && self.plane_prompt.is_none())
            .then_some(resolved_drafting_hover)
            .flatten();
        if self.update_edge_blend_distance_hover(apex_hover) {
            ui.ctx().request_repaint();
        }
        if self.update_surface_apex_hover(apex_hover) {
            ui.ctx().request_repaint();
        }
        self.update_loft_pole_preview(apex_hover, ui.ctx());
        if edge_handle_input {
            self.update_sweep_preview(apex_hover, ui.ctx());
            let slash_point = viewport_outputs.iter()
                .filter_map(|output| output.sweep_slash_point)
                .max_by_key(|pick| pick.accept);
            self.update_sweep_two_rail_preview(
                apex_hover,
                slash_point.map(|pick| (pick.rail, pick.point)),
                ui.ctx(),
            );
        }
        self.update_tapered_extrusion_preview(apex_hover, ui.ctx());
        self.update_ribbon_preview(apex_hover, ui.ctx());
        self.update_curve_extend_preview(apex_hover, ui.ctx());
        self.update_curve_connect_preview(
            viewport_outputs
                .iter()
                .find_map(|output| output.curve_connect_hover),
            ui.ctx(),
        );
        if self.observe_surface_extrusion_hover(apex_hover) {
            ui.ctx().request_repaint();
        }
        if self.update_distribute_preview(resolved_drafting_hover) {
            ui.ctx().request_repaint();
        }
        if self.update_offset_mesh_preview(drafting_hover) {
            ui.ctx().request_repaint();
        }
        if self.update_fillet_corners_preview(drafting_hover.map(|(point, _, _)| point)) {
            ui.ctx().request_repaint();
        }
        let offset_draft = viewport_outputs
            .iter()
            .find_map(|output| output.offset_draft);
        self.sync_curve_offset_preview(offset_draft, ui.ctx());
        let cutting_plan = viewport_outputs
            .iter_mut()
            .find_map(|output| output.cutting_plan.take());
        for (index, output) in viewport_outputs.into_iter().enumerate() {
            if let Some(preview) = output.mirror_preview
                && self.update_mirror_preview(preview)
            {
                ui.ctx().request_repaint();
            }
            if let Some(preview) = output.translation_preview
                && self.update_translation_preview(preview)
            {
                ui.ctx().request_repaint();
            }
            if let Some(preview) = output.affine_preview
                && self.update_affine_preview(preview)
            {
                ui.ctx().request_repaint();
            }
            if let Some(angle) = output.twist_preview
                && self.update_twist_preview(angle)
            {
                ui.ctx().request_repaint();
            }
            if let Some(point) = output.bend_preview
                && self.update_bend_preview(point)
            {
                ui.ctx().request_repaint();
            }
            if let Some(point) = output.stretch_preview
                && self.update_stretch_preview(point)
            {
                ui.ctx().request_repaint();
            }
            if let Some(point) = output.taper_preview
                && self.update_taper_preview(point)
            {
                ui.ctx().request_repaint();
            }
            if let Some(cursor) = output.maelstrom_preview
                && self.update_maelstrom_preview(cursor)
            {
                ui.ctx().request_repaint();
            }
            if let Some(point) = output.orient_surface_preview
                && self.update_orient_surface_preview(point, surface_normals[index])
            {
                ui.ctx().request_repaint();
            }
            if output.activated {
                self.active_viewport = index;
            }
            if output.toggle_maximized {
                self.active_viewport = index;
                self.maximized_viewport = if self.maximized_viewport == Some(index) {
                    None
                } else {
                    Some(index)
                };
                continue;
            }
            if !handled_action && !menu_consumed {
                let direction_click = output.direction_click.is_some();
                let edge_size_input = output.edge_blend_handle.is_some();
                let slash_pick = output.sweep_slash_point.is_some_and(|pick| pick.accept);
                handled_action = self.handle_viewport_action(output);
                if handled_action && (direction_click || edge_size_input || slash_pick) {
                    ui.ctx().request_repaint();
                }
            }
        }
        self.cutting_preview.update(
            cutting_draft
                .filter(|_| cutting_draft == self.cutting_draft())
                .zip(cutting_plan),
            cutting_sources,
            self.document.tolerance(),
            ui.ctx(),
        );
        if subcurve_hover != self.subcurve_preview_hover() {
            ui.ctx().request_repaint();
        }
    }
}
