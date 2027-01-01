//! Keep numbered edge choices in the same fixed row as the command options.
use super::*;
use edge_commands::EdgePrompt;

impl Options {
    pub(super) fn edge(&mut self, edge: &EdgePrompt) {
        match edge {
            EdgePrompt::Choice(selection) => {
                for choice in selection.choices() {
                    self.add(&[choice.name()]);
                }
            }
            EdgePrompt::Match(p) => self.add(p.choices()),
            _ => (),
        }
    }

    pub(super) fn hole(&mut self, hole: &untrim_holes::HolePrompt) {
        match hole.question {
            Some("MaximumEdgeLength") => (),
            Some(_) => self.add(&["Yes", "No"]),
            None if hole.candidate_count() == 0 => {
                for &name in hole.option_names() {
                    match name {
                        "KeepTrimObjects" => self.toggle(name, hole.options.keep_trim_objects),
                        "All" | "AllSimilar" => self.toggle(name, hole.options.all),
                        _ => self.add(&[name]),
                    }
                }
                if hole.can_undo() {
                    self.add(&["Undo"]);
                }
            }
            None => (),
        }
    }
}

impl VibocerosApp {
    pub(super) fn edge_candidate_count(&self) -> usize {
        if self.plane_prompt.is_some()
            || self.set_view_prompt.is_some()
            || self.component_selection.has_choices()
        {
            return 0;
        }
        if let Some(edge) = &self.edge_prompt {
            return edge.candidate_count();
        }
        self.hole_prompt
            .as_ref()
            .map_or(0, |hole| hole.candidate_count())
    }

    pub(super) fn edge_candidate_buttons(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let count = self.edge_candidate_count();
        let mut chosen = None;
        let mut hover = None;
        egui::ScrollArea::horizontal()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..count {
                        let number = (i + 1).to_string();
                        let button = ui.button(&number);
                        if button.hovered() {
                            hover = Some(i);
                        }
                        if button.clicked() {
                            chosen = Some(number);
                        }
                    }
                });
            });
        if let Some(edge) = &mut self.edge_prompt {
            edge.hover_candidate(hover);
        }
        if let Some(hole) = &mut self.hole_prompt {
            hole.hover_candidate(hover);
        }
        chosen
    }
}
