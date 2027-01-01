//! Model-space shortcuts and buttons feed exactly the same prompt dispatcher.
use super::*;

impl VibocerosApp {
    pub(in crate::app) fn handle_mode_shortcut(&mut self, ui: &egui::Ui) {
        // Several key/text pairs can arrive in one frame on a busy viewport.
        // Re-check the prompt after each one, stopping at the first literal.
        while self.command_input.is_empty() && self.consume_mode_key(ui) {}
    }

    fn consume_mode_key(&mut self, ui: &egui::Ui) -> bool {
        use egui::Event;
        if self.editing_text(ui.ctx()) {
            return false;
        }
        let focused = ui.memory(|m| m.focused());
        if focused.is_some_and(|id| id != input_id()) {
            return false;
        }
        let Some((index, key, modifiers, repeat, has_text)) = ui.input(|input| {
            let (index, event) = input.events.iter().enumerate().find(|(_, event)| {
                matches!(
                    event,
                    Event::Key { pressed: true, .. }
                        | Event::Paste(_)
                        | Event::Text(_)
                        | Event::Ime(_)
                )
            })?;
            let Event::Key {
                key,
                modifiers,
                repeat,
                ..
            } = event
            else {
                return None;
            };
            if key.name().len() != 1 {
                return None;
            }
            // Consume only the associated text event. Preserve later keystrokes,
            // pasted words and composed text even when they arrive in this frame.
            let has_text = match input.events.get(index + 1) {
                Some(Event::Text(text)) if text.eq_ignore_ascii_case(key.name()) => true,
                Some(Event::Text(_) | Event::Ime(_) | Event::Paste(_)) => return None,
                _ => false,
            };
            Some((index, *key, *modifiers, *repeat, has_text))
        }) else {
            return false;
        };
        let response = if repeat {
            if self.command_line.held_mode_key != Some(key) {
                return false;
            }
            None
        } else {
            self.command_line.held_mode_key = None;
            let alt = modifiers == egui::Modifiers::ALT;
            if !self.has_command_prompt() || (!alt && (focused.is_some() || modifiers.any())) {
                return false;
            }
            let number = key.name().parse::<usize>().ok().filter(|n| {
                let count = self.edge_candidate_count();
                !alt && count <= 9 && (1..=count).contains(n)
            });
            let response = if let Some(number) = number {
                number.to_string()
            } else if let Some(mode) = self.prompt_modes().into_iter().find(|mode| {
                (alt || !mode.modified()) && mode.key.is_some_and(|c| key.name().starts_with(c))
            }) {
                mode.value(true)
            } else {
                return false;
            };
            self.command_line.held_mode_key = Some(key);
            Some(response)
        };
        ui.input_mut(|input| {
            input.events.drain(index..=index + usize::from(has_text));
        });
        if let Some(response) = response {
            self.run_prompt_response(response);
            ui.ctx().request_repaint();
        }
        true
    }

    fn run_prompt_response(&mut self, response: String) {
        self.command_line.responding = true;
        self.command_input.clone_from(&response);
        self.run_command();
        // Some legacy getters leave their option in the editor on success.
        if self.command_input == response {
            self.command_input.clear();
        }
        self.command_line.responding = false;
    }

    pub(in crate::app) fn submit_editor(&mut self) {
        self.submit_command_text(true);
    }

    // Headless text accepts complete option tokens, never editor abbreviations.
    // Use the same response path so a submitted option cannot disable the next key.
    pub(in crate::app) fn submit_command_text(&mut self, abbreviate: bool) {
        let text = self.command_input.trim();
        if !text.is_empty()
            && let Some(mode) = self.prompt_modes().into_iter().find(|mode| {
                (abbreviate
                    && text.len() == 1
                    && text.as_bytes()[0].is_ascii_alphabetic()
                    && mode
                        .key
                        .is_some_and(|key| key.eq_ignore_ascii_case(&(text.as_bytes()[0] as char))))
                    || (mode.toggle.is_none() && mode.token.eq_ignore_ascii_case(text))
            })
        {
            self.run_prompt_response(mode.value(true));
        } else {
            self.run_command();
        }
    }

    pub(in crate::app) fn show_prompt_actions(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        let modes = self.prompt_modes();
        let mut submit = false;
        let mut escape = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            submit = ui
                .button("Enter")
                .on_hover_text("Submit the current response")
                .clicked();
            escape = ui
                .button("Esc")
                .on_hover_text("Dismiss this prompt")
                .clicked();
            if self.edge_candidate_count() > 0 {
                ui.separator();
                chosen = self.edge_candidate_buttons(ui);
                return;
            }
            if modes.is_empty() {
                return;
            }
            ui.separator();
            ui.add_enabled_ui(self.command_input.is_empty(), |ui| {
                let mut shown = 0;
                for (index, mode) in modes.iter().enumerate() {
                    let reserve = if index + 1 < modes.len() { 78. } else { 0. };
                    let shortcut = mode.shortcut();
                    let label = mode.value(false);
                    let button_font = egui::TextStyle::Button.resolve(ui.style());
                    let width = |text: &str| {
                        ui.painter()
                            .layout_no_wrap(
                                text.to_owned(),
                                button_font.clone(),
                                ui.visuals().text_color(),
                            )
                            .size()
                            .x
                    };
                    if ui.available_width() < reserve + width(&shortcut) + width(&label) + 24. {
                        break;
                    }
                    let key = RichText::new(shortcut)
                        .strong()
                        .color(ui.visuals().hyperlink_color);
                    let response = ui.add(egui::Button::new((label, key)));
                    if response
                        .on_hover_text("Choose this mode or press its shortcut in the viewport")
                        .clicked()
                    {
                        chosen = Some(mode.value(true));
                    }
                    shown += 1;
                }
                if shown < modes.len() {
                    ui.menu_button("More", |ui| {
                        for mode in &modes[shown..] {
                            if ui
                                .add(
                                    egui::Button::new(mode.value(false))
                                        .shortcut_text(mode.shortcut()),
                                )
                                .clicked()
                            {
                                chosen = Some(mode.value(true));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        if escape {
            if !self.cancel_file_path_action() {
                self.cancel_current_prompt_or_selection();
            }
        } else if submit {
            self.submit_editor();
        } else if let Some(response) = chosen {
            self.run_prompt_response(response);
        } else {
            return;
        }
        ui.ctx().request_repaint();
    }
}
