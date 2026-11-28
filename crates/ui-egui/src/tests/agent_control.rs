//! The question whether an AI agent may control this window (VC-17): Allow takes input only once
//! the question has been on screen for a moment, never from automation; Don't Allow answers no;
//! and the question waits for a dialog already open.

use std::path::PathBuf;

use serde_json::json;
use vansoncraft_engine::Session;

use super::plugins::{at, window};
use crate::VansoncraftApp;
use crate::dialogs::{self, agent_control};

fn app() -> VansoncraftApp {
    let mut app = VansoncraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
    app
}

fn ask() -> agent_control::AgentControlAsk {
    let folder = PathBuf::from(if cfg!(windows) { "C:\\Users\\An\\Documents\\VansonCraft" } else { "/home/an/Documents/VansonCraft" });
    agent_control::AgentControlAsk { port: 7990, read: vec![folder.clone()], write: vec![folder] }
}

fn asking(app: &VansoncraftApp) -> bool {
    app.ui.dialog.as_ref().is_some_and(|d| d.kind == agent_control::KIND)
}

fn allow_enabled(h: &super::plugins::Window) -> bool {
    use egui_kittest::kittest::{NodeT, Queryable};
    !h.get_by_label("Allow").accesskit_node().is_disabled()
}

#[test]
fn the_person_allows_once_the_question_was_shown_for_a_moment() {
    use egui_kittest::kittest::Queryable;
    let mut h = window(app());
    h.state_mut().ask_agent_control(ask());
    assert!(asking(h.state()));
    at(&mut h, 10.0);
    at(&mut h, 10.0);
    assert!(!allow_enabled(&h), "disabled when it first shows");
    h.get_by_label("Allow").click();
    at(&mut h, 10.1);
    assert!(asking(h.state()) && h.state_mut().take_agent_control_answer().is_none(), "a click too early allows nothing");
    // Automation can't answer for the person, even once the question has been shown.
    at(&mut h, 10.6);
    assert!(allow_enabled(&h));
    h.state_mut().ui.answering_control = true;
    assert!(dialogs::confirm(h.state_mut()).is_err());
    h.state_mut().ui.answering_control = false;
    assert!(asking(h.state()) && h.state_mut().take_agent_control_answer().is_none());
    h.get_by_label("Allow").click();
    at(&mut h, 10.7);
    assert!(!asking(h.state()));
    assert_eq!(h.state_mut().take_agent_control_answer(), Some((ask(), true)));
    assert_eq!(h.state_mut().take_agent_control_answer(), None, "once");
}

#[test]
fn dont_allow_answers_no_at_once() {
    use egui_kittest::kittest::Queryable;
    let mut h = window(app());
    h.state_mut().ask_agent_control(ask());
    // The first frame measures the window; the second draws it.
    at(&mut h, 5.0);
    at(&mut h, 5.0);
    h.get_by_label("Don't Allow").click();
    at(&mut h, 5.0);
    assert!(!asking(h.state()));
    assert_eq!(h.state_mut().take_agent_control_answer(), Some((ask(), false)));
}

#[test]
fn the_question_waits_for_a_dialog_already_open() {
    let mut app = app();
    dialogs::confirm::ask(&mut app, "Delete the swatch?", "", "swatch.delete", json!({}));
    app.ask_agent_control(ask());
    assert_eq!(app.ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(dialogs::confirm::KIND), "the dialog open stays");
    dialogs::cancel(&mut app);
    let mut h = window(app);
    at(&mut h, 1.0);
    assert!(asking(h.state()), "asked once the other dialog closed");
}
