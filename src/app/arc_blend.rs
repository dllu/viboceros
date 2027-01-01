//! Ordered curve picks and cached ArcBlend preview outside document history.
use super::*;
mod adjustment;
mod picking;
mod radius;
mod subcurve;
use viboceros_command::arc_blend::Input;
#[derive(Clone)]
pub(super) struct Session {
    pub input: Input,
    pub pointer: Option<egui::Pos2>,
    binding: Option<(ObjectId, Option<usize>)>,
    candidate: Option<(f64, Input)>,
    pub(super) radius_prompt: bool,
    subcurve: Option<crate::app::curve_portion::Editor>,
}
impl Session {
    pub(super) fn hint(&self) -> String {
        if let Some(editor) = &self.subcurve {
            editor.hint().into()
        } else if self.radius_prompt {
            format!(
                "Radius difference <{}>",
                self.input.last_radius_difference()
            )
        } else if self.input.active_handle() == Some(viboceros_command::arc_blend::Handle::Ratio) {
            format!(
                "{}; RadiusDifference={}; zero or end snap applies the target",
                self.input.prompt(),
                self.input.last_radius_difference()
            )
        } else if self.input.ready() && self.input.active_handle().is_none() {
            let preferences = self.input.preferences();
            format!(
                "{}; Trim={}{}",
                self.input.prompt(),
                if preferences.trim { "Yes" } else { "No" },
                if preferences.trim {
                    format!("; Join={}", if preferences.join { "Yes" } else { "No" })
                } else {
                    String::new()
                }
            )
        } else {
            self.input.prompt().into()
        }
    }
    pub(super) fn mode_options(&self) -> &'static [&'static str] {
        use viboceros_command::arc_blend::Handle;
        if self.binding.is_some() || self.radius_prompt || self.subcurve.is_some() {
            return &[];
        }
        match self.input.active_handle() {
            Some(Handle::Ratio) => &["RadiusDifference"],
            Some(_) => &[],
            None if !self.input.ready() => &["SubCrv"],
            None if self.input.preferences().trim => &[
                "Ratio",
                "RadiusDifference",
                "AlternateSolution",
                "Trim",
                "Join",
            ],
            None => &["Ratio", "RadiusDifference", "AlternateSolution", "Trim"],
        }
    }

    pub(super) fn cursor_curve(
        &self,
        plane_prompt_active: bool,
    ) -> Option<&viboceros_geometry::NurbsCurve> {
        if plane_prompt_active || self.radius_prompt {
            None
        } else if let Some(editor) = &self.subcurve {
            editor.reference.as_ref().map(|r| r.curve())
        } else {
            self.input.adjustment_curve()
        }
    }
    pub(super) fn preview_input(&self) -> &Input {
        self.candidate
            .as_ref()
            .map_or(&self.input, |(_, input)| input)
    }
}
impl VibocerosApp {
    pub(super) fn try_start_arc_blend(&mut self, text: &str) -> bool {
        let words = text.split_whitespace().collect::<Vec<_>>();
        if words.first().is_none_or(|w| {
            !w.trim_start_matches(['_', '-'])
                .eq_ignore_ascii_case("ArcBlend")
        }) {
            return false;
        }
        if words[1..].iter().any(|w| {
            viboceros_command::line::normal::parse_binding(w).is_some()
                || w.split_once('=').is_some_and(|(k, _)| {
                    k.trim_start_matches('_').eq_ignore_ascii_case("SubCrv")
                        || k.trim_start_matches('_').eq_ignore_ascii_case("SubCrvWrap")
                })
        }) {
            return false;
        }
        let mut input = Input::with_preferences(
            self.document.tolerance(),
            self.commands.arc_blend_preferences(),
        )
        .expect("registry stores finite ArcBlend settings");
        for w in &words[1..] {
            match input.option_with_units(w, self.document.units()) {
                Ok(true) => {}
                Ok(false) => return false,
                Err(e) => {
                    self.push_log(format!("Error: {e}"));
                    return true;
                }
            }
        }
        self.cancel_interactive_command(false);
        self.document.clear_selection();
        self.arc_blend_session = Some(Session {
            input,
            pointer: None,
            binding: None,
            candidate: None,
            radius_prompt: false,
            subcurve: None,
        });
        self.active_command = Some(InteractiveCommand::ArcBlend);
        self.push_log(format!("> {text}"));
        self.arc_blend_prompt();
        true
    }
    fn arc_blend_prompt(&mut self) {
        if let Some(s) = &self.arc_blend_session {
            // Accepted edits survive cancellation. Hover candidates never enter
            // this state, and preferences do not create document history.
            self.commands
                .remember_arc_blend_preferences(s.input.preferences());
            let prompt = s.hint();
            let warning = (!s.radius_prompt && s.input.active_handle().is_none())
                .then(|| s.input.warning())
                .flatten();
            let message = format!("ArcBlend: {prompt}; Esc cancels");
            if let Some(warning) = warning {
                self.push_log(warning.into());
            }
            self.push_log(message);
        }
    }
    pub(super) fn validate_arc_blend(&mut self) {
        if self.arc_blend_session.as_ref().is_some_and(|s| {
            !s.input.current(&self.document)
                || s.subcurve
                    .as_ref()
                    .and_then(|p| p.reference.as_ref())
                    .is_some_and(|r| !r.current(&self.document))
        }) {
            let s = self.arc_blend_session.as_mut().unwrap();
            s.input.reset(self.document.tolerance());
            s.binding = None;
            s.candidate = None;
            s.radius_prompt = false;
            s.subcurve = None;
            self.push_log("ArcBlend reference changed; pick the curves again".into());
            self.arc_blend_prompt();
        }
    }
    pub(super) fn picking_arc_blend(&self) -> bool {
        self.plane_prompt.is_none()
            && self.arc_blend_session.as_ref().is_some_and(|s| {
                !s.input.ready() && s.subcurve.as_ref().is_none_or(|p| p.reference.is_none())
            })
    }
    pub(super) fn continue_arc_blend(&mut self, text: &str) -> bool {
        if self.arc_blend_session.is_none() || self.plane_prompt.is_some() {
            return false;
        }
        if text == "!" {
            self.cancel_interactive_command(false);
            return true;
        }
        self.validate_arc_blend();
        if self.continue_arc_blend_subcurve(text) {
            return true;
        }
        if matches!(text, "Cancel" | "_Cancel")
            && self.arc_blend_session.as_ref().unwrap().radius_prompt
        {
            // Native typed cancellation accepts the numeric default and
            // returns to the caller getter. A second Cancel ends the command.
            return self.continue_arc_blend_radius("");
        }
        if matches!(text, "!" | "Cancel" | "_Cancel") {
            self.cancel_interactive_command(false);
            return true;
        }
        if self.continue_arc_blend_radius(text) {
            return true;
        }
        if self
            .arc_blend_session
            .as_ref()
            .unwrap()
            .input
            .active_handle()
            .is_some()
        {
            return self.continue_arc_blend_adjustment(text);
        }
        if text.trim_start_matches('_').eq_ignore_ascii_case("Ratio")
            && self
                .arc_blend_session
                .as_ref()
                .is_some_and(|s| s.input.ready())
        {
            self.select_arc_blend_handle(viboceros_command::arc_blend::Handle::Ratio);
            self.command_input.clear();
            return true;
        }
        if text.is_empty() {
            let arguments = self.arc_blend_session.as_ref().unwrap().input.arguments();
            match arguments.and_then(|args| self.commands.execute(&mut self.document, &args)) {
                Ok(message) => {
                    self.cancel_interactive_command(false);
                    self.push_log(message);
                }
                Err(e) => self.push_log(format!("Error: {e}")),
            }
            return true;
        }
        let words = text.split_whitespace().collect::<Vec<_>>();
        if let Some((id, kind)) = words
            .first()
            .and_then(|w| viboceros_command::line::normal::parse_binding(w))
        {
            let edge = match kind {
                viboceros_command::line::normal::Component::Object => None,
                viboceros_command::line::normal::Component::Edge(e) => Some(e),
                _ => {
                    self.push_log("ArcBlend requires a curve or edge".into());
                    return true;
                }
            };
            self.arc_blend_session.as_mut().unwrap().binding = Some((id, edge));
            if words.len() == 1 {
                return true;
            }
            return self.arc_blend_binding_point(&words[1..].join(" "));
        }
        if self.arc_blend_session.as_ref().unwrap().binding.is_some() {
            return self.arc_blend_binding_point(text);
        }
        let mut next = self.arc_blend_session.as_ref().unwrap().input.clone();
        for word in words {
            match next.option_with_units(word, self.document.units()) {
                Ok(true) => {}
                Ok(false) => {
                    self.push_log(format!("Error: unknown ArcBlend input {word}"));
                    return true;
                }
                Err(e) => {
                    self.push_log(format!("Error: {e}"));
                    return true;
                }
            }
        }
        self.arc_blend_session.as_mut().unwrap().input = next;
        self.arc_blend_prompt();
        true
    }
}
