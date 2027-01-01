//! Resolve overlapping viewport hits while preserving the original pick and modifiers.
use super::*;
use crate::viewport::CurveContact;

impl SelectionMenu {
    pub(super) fn contact(&self) -> Option<&CurveContact> {
        self.contacts.get(self.highlighted)
    }
}

impl VibocerosApp {
    pub(super) fn choose_curve_contact(
        &mut self,
        contacts: Vec<CurveContact>,
        pointer: Option<egui::Pos2>,
    ) {
        match contacts.as_slice() {
            [] => self.push_log("Pick a visible, unlocked curve or surface edge".into()),
            [hit] => self.accept_curve_contact(hit),
            _ => {
                self.selection_menu = Some(SelectionMenu {
                    choice: SelectionChoice {
                        object_ids: contacts.iter().map(|hit| hit.object).collect(),
                        pointer: pointer.unwrap_or(egui::Pos2::ZERO),
                        mode: SelectionMode::Replace,
                        viewport: self.active_viewport,
                    },
                    contacts,
                    highlighted: 0,
                });
            }
        }
    }

    fn accept_curve_contact(&mut self, hit: &CurveContact) {
        if !self.document.is_object_selectable(hit.object)
            || !self
                .document
                .object(hit.object)
                .is_some_and(|object| hit.source.shares_storage_with(object.geometry_snapshot()))
        {
            self.push_log("Curve changed or became unavailable. Pick again.".into());
            return;
        }
        if self.curve_line.is_some() {
            self.pick_curve_line_at(hit.object, hit.edge, hit.point);
            self.line_accepted_point = None;
        } else if self.picking_tangent_curve() {
            self.pick_tangent_at(hit.object, hit.edge, hit.point);
        } else if self.picking_arc_extension_curve() {
            self.pick_arc_extension_at(hit.object, hit.edge, hit.point);
        } else if self.picking_line_curve() {
            self.pick_line_reference_at(hit.object, hit.edge, hit.point);
        }
    }
}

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
                (output.selection_choice.is_some()
                    || output.selection_click.is_some()
                    || output.curve_line_click.is_some())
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
        let mut picked = ui.input(|input| {
            if !keyboard {
                return None;
            }
            input.events.iter().find_map(|event| {
                let egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                else {
                    return None;
                };
                let index = key.name().parse::<usize>().ok()?.checked_sub(1)?;
                (modifiers.is_none() && index < menu.choice.object_ids.len()).then_some(Some(index))
            })
        });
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
                            let mut label = object.attributes().name().map_or_else(
                                || format!("{}. {kind}", index + 1),
                                |name| format!("{}. {name} ({kind})", index + 1),
                            );
                            if let Some(edge) = menu.contacts.get(index).and_then(|hit| hit.edge) {
                                label.push_str(&format!(" • edge {}", edge + 1));
                            }
                            let response = ui.selectable_label(index == menu.highlighted, label);
                            if navigated && index == menu.highlighted {
                                response.scroll_to_me(None);
                            }
                            if response.hovered() && pointer_moved {
                                hovered = Some(index);
                            }
                            if response.clicked() {
                                picked = Some(Some(index));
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
            picked = Some(Some(menu.highlighted));
        }
        if let Some(index) = picked {
            let mut menu = self.selection_menu.take().unwrap();
            if let Some(index) = index {
                menu.highlighted = index;
                if let Some(hit) = menu.contact() {
                    self.accept_curve_contact(hit);
                } else {
                    self.apply_viewport_selection_click(
                        menu.highlighted_click(),
                        Some((menu.choice.viewport, menu.choice.pointer)),
                    );
                }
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
                        .curve_line_click
                        .as_ref()
                        .is_some_and(|hits| !hits.is_empty())
                    || output.picked_point.is_some()
                    || output
                        .selection_click
                        .as_ref()
                        .is_some_and(|click| click.object_id.is_some())
            });
        }
        false
    }
}
