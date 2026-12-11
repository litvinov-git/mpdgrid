//! The keys as GPUI sees them: actions, and the key bindings made from the config's `[keys]`.
//!
//! Every binding lives in the `Mpdgrid` key context of the root view. Most are off while a text field has the keyboard
//! (`!Input`, the context gpui-component's input sets), so letters type; the arrows, Enter and Esc work there too.
//! While a list of letters is open (the sort list, the options) the root also has the `Choosing` context.

use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};
use mpdgrid_core::{config::Keys, keys::Bind};
use std::rc::Rc;

actions!(
    mpdgrid,
    [Search, Sort, Options, Help, ToggleView, Next, Previous, PlayPause, SeekBack, SeekForward, Confirm, Cancel]
);

/// Moves the highlight one step (`way` indexes `Direction::ALL`), or with Shift focuses the page that way.
#[derive(Clone, Default, PartialEq, Action)]
#[action(namespace = mpdgrid, no_json)]
pub struct Move {
    pub way: usize,
    pub focus: bool,
}

/// A letter or digit pressed in an open list of letters.
#[derive(Clone, Default, PartialEq, Action)]
#[action(namespace = mpdgrid, no_json)]
pub struct Pick {
    pub letter: char,
}

/// The key context of the root view.
pub const CONTEXT: &str = "Mpdgrid";

/// GPUI's spelling of a configured key: `ctrl-shift-f`.
fn stroke(bind: &Bind) -> String {
    // `?` is Shift and the `/` key.
    let (key, question) = if bind.key == "?" { ("/", true) } else { (bind.key.as_str(), false) };
    let modifiers = [(bind.ctrl, "ctrl"), (bind.alt, "alt"), (bind.shift == Some(true) || question, "shift")];
    modifiers.into_iter().filter(|(on, _)| *on).map(|(_, name)| format!("{name}-")).collect::<String>() + key
}

/// Binds the config's keys, the fixed keys and the letters of the open lists.
pub fn bind(cx: &mut App, keys: &Keys) {
    let mut all = Vec::new();
    let mut add = |strokes: &str, action: &dyn Fn() -> Box<dyn Action>, context: &str| {
        let context = Rc::new(KeyBindingContextPredicate::parse(context).expect("a key context"));
        all.push(KeyBinding::load(strokes, action(), Some(context), false, None, cx).expect("a key"));
    };
    let typing = format!("{CONTEXT} && !Input");
    let choosing = format!("{CONTEXT} && Choosing");
    let on = |bind: &Bind| stroke(bind);
    add(&on(&keys.search), &|| Box::new(Search), &typing);
    add(&on(&keys.sort), &|| Box::new(Sort), &typing);
    add(&on(&keys.options), &|| Box::new(Options), &typing);
    add(&on(&keys.help), &|| Box::new(Help), &typing);
    add(&on(&keys.view), &|| Box::new(ToggleView), &typing);
    add(&on(&keys.next), &|| Box::new(Next), &typing);
    add(&on(&keys.previous), &|| Box::new(Previous), &typing);
    for ((_, bind), way) in keys.motions().into_iter().zip(0..) {
        add(&on(bind), &|| Box::new(Move { way, focus: false }), &typing);
        add(&on(&bind.shifted()), &|| Box::new(Move { way, focus: true }), &typing);
    }
    add("space", &|| Box::new(PlayPause), &typing);
    add("left", &|| Box::new(SeekBack), &typing);
    add("right", &|| Box::new(SeekForward), &typing);
    // Up, Down, Enter and Esc also work in a text field; these come after the field's own and win over them.
    for (name, way) in [("up", 0), ("down", 2)] {
        add(name, &|| Box::new(Move { way, focus: false }), CONTEXT);
    }
    add("enter", &|| Box::new(Confirm), CONTEXT);
    add("escape", &|| Box::new(Cancel), CONTEXT);
    for letter in ('a'..='z').chain('0'..='9') {
        add(&letter.to_string(), &|| Box::new(Pick { letter }), &choosing);
    }
    cx.bind_keys(all);
}
