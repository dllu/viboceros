//! Use the same option descriptors that own the selection workflow. Entering
//! a submenu replaces the parent options until the user returns to it.
use super::*;
use object_selection::{ObjectPromptPhase as Phase, PendingObjectCommand};
use viboceros_command::{BooleanSelectionOption, ChoiceSelectionOption};

impl Options {
    pub(super) fn toggle(&mut self, token: &'static str, value: bool) {
        self.add(&[token]);
        if let Some(mode) = self.0.iter_mut().find(|m| m.token == token) {
            mode.toggle = Some(value);
        }
    }

    fn toggles(&mut self, options: &[BooleanSelectionOption]) {
        for option in options {
            self.toggle(option.name, option.value);
        }
    }

    fn choices(&mut self, choices: &[ChoiceSelectionOption]) {
        for choice in choices {
            self.add(&[choice.name]);
            if let Some(toggle) = &choice.toggle
                && toggle.values.contains(&choice.value)
            {
                self.add(&[toggle.name]);
            }
        }
    }

    pub(super) fn selection(&mut self, pending: &PendingObjectCommand) {
        if pending.special_selection.is_some() {
            self.add(&["SelAll", "SelNone"]);
            return;
        }
        let desc = &pending.description;
        match pending.phase {
            Phase::MenuChoice { menu, choice } => {
                self.add(desc.menus[menu].choices[choice].choices)
            }
            Phase::Choice(index) => self.add(desc.choices[index].choices),
            Phase::Menu(index) => {
                let menu = &desc.menus[index];
                self.choices(&menu.choices);
                if menu.boolean_options_available() {
                    self.toggles(&menu.options);
                }
            }
            Phase::Options if desc.workflow.answers_immediately() => self.add(&["Yes", "No"]),
            Phase::Selecting | Phase::Options => {
                if desc.command == "ModifyRadius" {
                    self.add(&["Radius", "Diameter", "Area", "Circumference"]);
                }
                if pending.phase == Phase::Selecting {
                    match desc.command {
                        "Length" => self.add(&["Units", "SelChain"]),
                        "CrvDeviation" | "Ribbon" | "Divide" => self.add(&["SubCrv"]),
                        "ExplodeBlock" => self.add(&["AllBlocks"]),
                        _ => {}
                    }
                    if !desc.allows_selection_options() {
                        return;
                    }
                } else {
                    for menu in &desc.menus {
                        self.add(&[menu.name]);
                    }
                }
                self.choices(&desc.choices);
                self.toggles(&desc.options);
            }
            _ => {}
        }
    }
}
