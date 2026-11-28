//! The question whether an AI agent may control this window (VC-17, ADR 0003).
//!
//! `vansoncraft-cli mcp --launch` starts VansonCraft when an agent needs it. When VansonCraft is
//! already open without its control port, that launch doesn't open a second window: it asks this
//! one ([`AgentControlAsk`]), and this dialog asks the person. Allow opens the control port, with
//! the agent's files confined to the folders the launch names; Don't Allow leaves the window as it
//! is. As with a plug-in install ([`super::plugin`]), Allow takes input only after the question
//! has been on screen for [`super::plugin::APPROVAL_DELAY`] in the focused window, and never from
//! automation: an agent can't answer for the person.

use std::path::PathBuf;

use serde_json::json;

use super::plugin::Shown;
use super::{DialogAction, DialogSpec};
use crate::VansoncraftApp;
use crate::state::Dialog;
use crate::widgets;

/// The dialog kind.
pub const KIND: &str = "agentControl";

/// What a launch for an agent asks: the control port to open, and the folders the agent's files
/// may be read from and written to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentControlAsk {
    pub port: u16,
    pub read: Vec<PathBuf>,
    pub write: Vec<PathBuf>,
}

/// A question waiting for the person's answer.
pub(crate) struct PendingAgentControl {
    pub(crate) ask: AgentControlAsk,
    pub(crate) shown: Shown,
}

/// No OK in the shared footer: Allow is in the body, a `Sense::click` button, which Enter clicks
/// only when it has the keyboard focus.
pub(super) const SPEC: DialogSpec = DialogSpec {
    heading: |_| tl!("Let an AI agent control VansonCraft?").to_string(),
    body_with_actions: Some(body),
    confirm,
    ok: None,
    max_width: Some(440.0),
    ..DialogSpec::FORM
};

impl VansoncraftApp {
    /// Ask the person whether an agent may control this window (`ask`). A question already
    /// waiting is replaced; another dialog open now is shown first.
    pub fn ask_agent_control(&mut self, ask: AgentControlAsk) {
        self.pending_agent_control = Some(PendingAgentControl { ask, shown: Shown::default() });
        self.show_agent_control();
    }

    /// The person's answer, once: the ask and whether they allowed it. The app opens the control
    /// port on an allowed one.
    pub fn take_agent_control_answer(&mut self) -> Option<(AgentControlAsk, bool)> {
        self.agent_control_answer.take()
    }

    /// The folders an allowed agent asked for are no longer the ones the person was shown (or no
    /// longer folders): the control port stays closed, and the person is told in the status bar.
    pub fn tell_agent_control_changed(&mut self) {
        self.ui.status =
            tl!("The AI agent's folders changed after you were asked, so VansonCraft doesn't listen for it: let the agent try again.").to_string();
    }

    /// An agent asked for control port `port` while this window already listens on one, which a
    /// window has only one of: the person is told in the status bar, as the agent's launch was
    /// told the window would ask them.
    pub fn tell_agent_control_taken(&mut self, port: u16) {
        self.ui.status = crate::i18n::fmt(
            tl!(
                "An AI agent asked to control this window on port {port}, but VansonCraft already listens on another port: close VansonCraft and let the agent start it again."
            ),
            &[("port", &port.to_string())],
        );
    }

    /// Open the question when no other dialog is: called each frame while one waits.
    pub(crate) fn show_agent_control(&mut self) {
        if self.pending_agent_control.is_some() && self.ui.dialog.is_none() {
            if let Some(p) = self.pending_agent_control.as_mut() {
                p.shown = Shown::default();
            }
            self.ui.dialog = Some(Dialog::new(KIND, json!({})));
        }
    }
}

/// The folders, one a line, for the question.
fn folders(list: &[PathBuf]) -> String {
    if list.is_empty() {
        return tl!("none").to_string();
    }
    list.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")
}

fn body(app: &mut VansoncraftApp, ui: &mut egui::Ui, _: &mut Dialog) -> DialogAction {
    let Some(pending) = app.pending_agent_control.as_mut() else { return DialogAction::Cancel };
    let enabled = pending.shown.drawn(ui);
    let dim = crate::theme::Tokens::get(ui.ctx()).text_dim;
    let port = pending.ask.port.to_string();
    ui.label(crate::i18n::fmt(
        tl!("An AI agent asks to draw in this window. VansonCraft will listen for it on port {port} of this computer."),
        &[("port", &port)],
    ));
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tl!("It may open files only in:")).strong());
    ui.label(egui::RichText::new(folders(&pending.ask.read)).color(dim));
    ui.label(egui::RichText::new(tl!("It may save files only in:")).strong());
    ui.label(egui::RichText::new(folders(&pending.ask.write)).color(dim));
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(tl!("Allow only if you set up the agent yourself. It can change open documents until VansonCraft is closed.")).color(dim),
    );
    ui.add_space(16.0);
    let mut action = DialogAction::None;
    let row = egui::vec2(ui.min_rect().width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::primary_button_enabled(ui, tl!("Allow"), enabled).clicked() && pending.shown.ready() {
            action = DialogAction::Confirm;
        }
        pending.shown.released(ui);
        ui.add_space(8.0);
        if widgets::secondary_button(ui, tl!("Don't Allow")).clicked() {
            action = DialogAction::Cancel;
        }
    });
    action
}

/// Allow: the answer for the app to act on, if the person pressed it once the question had been
/// shown long enough. Automation is refused and the question stays.
fn confirm(app: &mut VansoncraftApp, _: &Dialog) -> Result<serde_json::Value, String> {
    if app.automation_is_acting() {
        return Err("Only the person at the keyboard can let an AI agent control VansonCraft".into());
    }
    if app.pending_agent_control.as_ref().is_some_and(|p| !p.shown.ready()) {
        return Ok(json!({ "pending": KIND }));
    }
    app.ui.dialog = None;
    if let Some(p) = app.pending_agent_control.take() {
        app.agent_control_answer = Some((p.ask, true));
    }
    Ok(json!({ "allowed": true }))
}

/// Don't Allow (or the dialog closed): the answer is no.
pub(crate) fn cancel(app: &mut VansoncraftApp) {
    if let Some(p) = app.pending_agent_control.take() {
        app.agent_control_answer = Some((p.ask, false));
    }
}
