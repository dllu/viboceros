//! Resolve overlapping viewport hits while preserving the original pick and modifiers.
use super::*;

impl VibocerosApp {
    /// Return true if the menu consumed the pick, so it cannot also hit the viewport.
    pub(super) fn show_selection_menu(
        &mut self,
        ui: &egui::Ui,
        outputs: &[ViewportOutput],
    ) -> bool {
        let Some(menu) = self.selection_menu.as_mut() else {
            return false;
        };
        // ui.input holds egui's context lock. Query focus before entering it.
        let keyboard = !ui.ctx().egui_wants_keyboard_input();
        let (accept, next, previous, pointer_moved, click) = ui.input(|input| {
            (
                input.pointer.secondary_clicked()
                    || (keyboard && input.key_pressed(egui::Key::Enter)),
                keyboard && input.key_pressed(egui::Key::ArrowDown),
                keyboard && input.key_pressed(egui::Key::ArrowUp),
                input.pointer.delta() != egui::Vec2::ZERO,
                input
                    .pointer
                    .primary_clicked()
                    .then(|| input.pointer.interact_pos())
                    .flatten(),
            )
        });
        let original = click.is_some_and(|pointer| {
            outputs.iter().enumerate().any(|(index, output)| {
                (output.selection_choice.is_some() || output.selection_click.is_some())
                    && menu.is_original_pick(index, pointer)
            })
        });
        let navigated = next || previous || original;
        if next || original {
            menu.cycle();
        } else if previous {
            let count = menu.choice.object_ids.len();
            menu.highlighted = (menu.highlighted + count - 1) % count;
        }
        let mut picked = None;
        let mut hovered = None;
        egui::Window::new("Selection Menu")
            .id(egui::Id::new("viewport_selection_menu"))
            .fixed_pos(menu.choice.pointer + egui::vec2(12.0, 12.0))
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for (index, id) in menu.choice.object_ids.iter().copied().enumerate() {
                            let Some(object) = self.document.object(id) else {
                                continue;
                            };
                            let kind = match object.geometry() {
                                viboceros_document::Geometry::Point(_) => "point",
                                viboceros_document::Geometry::TextDot(_) => "annotation dot",
                                viboceros_document::Geometry::Text(_) => "model text",
                                viboceros_document::Geometry::Leader(_) => "text leader",
                                viboceros_document::Geometry::PointCloud(_) => "point cloud",
                                viboceros_document::Geometry::Line(_) => "line",
                                viboceros_document::Geometry::Circle(_) => "circle",
                                viboceros_document::Geometry::Arc(_) => "arc",
                                viboceros_document::Geometry::Ellipse(_) => "ellipse",
                                viboceros_document::Geometry::Polyline(_) => "polyline",
                                viboceros_document::Geometry::NurbsCurve(_)
                                | viboceros_document::Geometry::PolyCurve(_) => "curve",
                                viboceros_document::Geometry::NurbsSurface(_) => "surface",
                                viboceros_document::Geometry::Brep(_) => "polysurface",
                                viboceros_document::Geometry::Mesh(_)
                                | viboceros_document::Geometry::EmptyMesh => "mesh",
                                viboceros_document::Geometry::SubD(_) => "SubD",
                                viboceros_document::Geometry::BlockInstance(_) => "block instance",
                            };
                            let label = object.attributes().name().map_or_else(
                                || format!("{}. {kind}", index + 1),
                                |name| format!("{}. {name} ({kind})", index + 1),
                            );
                            let response = ui.selectable_label(index == menu.highlighted, label);
                            if navigated && index == menu.highlighted {
                                response.scroll_to_me(None);
                            }
                            if response.hovered() && pointer_moved {
                                hovered = Some(index);
                            }
                            if response.clicked() {
                                picked = Some(Some(id));
                            }
                        }
                        if ui.button("None").clicked() {
                            picked = Some(None);
                        }
                    });
            });
        if let Some(index) = hovered
            && !navigated
            && index != menu.highlighted
        {
            menu.highlighted = index;
            ui.ctx().request_repaint();
        }
        if picked.is_none() && accept {
            picked = Some(menu.highlighted_click().object_id);
        }
        if let Some(object) = picked {
            let choice = self.selection_menu.take().unwrap().choice;
            if let Some(id) = object {
                self.apply_viewport_selection_click(
                    SelectionClick {
                        object_id: Some(id),
                        mode: choice.mode,
                    },
                    Some((choice.viewport, choice.pointer)),
                );
            }
            ui.ctx().request_repaint();
            return true;
        }
        if navigated {
            ui.ctx().request_repaint();
            return true;
        }
        if click.is_some() {
            self.selection_menu = None;
            ui.ctx().request_repaint();
            // A new hit starts its own pick. An empty click only dismisses this menu.
            return !outputs.iter().any(|output| {
                output.selection_choice.is_some()
                    || output
                        .selection_click
                        .as_ref()
                        .is_some_and(|click| click.object_id.is_some())
            });
        }
        false
    }
}
