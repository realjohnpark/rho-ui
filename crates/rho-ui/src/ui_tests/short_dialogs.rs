//! Dialogs in a window much shorter than they are, a phone's under its
//! keyboard: Kit cuts off what it doesn't scroll.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{point, ScrollDelta};

use super::{configured, *};
use crate::confirm::{Confirmation, Stakes};

/// As high as a phone held on its side, and as narrow as a phone's layout
/// needs it.
const SHORT: (f32, f32) = (700., 320.);
/// The same above its keyboard.
const STRIP: (f32, f32) = (700., 149.);

/// The palette's last command is reached, and all a question says, with its
/// buttons in view throughout.
#[test]
fn a_palette_and_a_question_reach_their_end_in_a_short_window() {
    let mut ui = Harness::start("short-dialogs", Script::default());
    for (page, name) in [(SHORT, "short"), (STRIP, "strip")] {
        scale_window(&mut ui, 100, page);
        ui.act(|window, cx| window.dispatch_action(Box::new(crate::ShowCommands), cx));
        ui.settle();
        ui.act(|window, cx| window.press("up", cx));
        ui.settle();
        shots(&mut ui, &format!("{name}-commands"));
        assert!(last_is_whole(&mut ui, "command-list"), "{name}");
        ui.act(|window, cx| window.press("escape", cx));
        ui.settle();
    }

    ui.act(|window, cx| {
        let question = Confirmation {
            icon: Lucide::Trash,
            stakes: Stakes::Loss,
            title: "Remove box?".into(),
            // More than the strip has room for.
            consequence: "Its sessions stay on the machine. ".repeat(20).into(),
            confirm: "Remove".into(),
        };
        question.ask(window, cx, |_, _| {});
    });
    ui.settle();
    shots(&mut ui, "question");
    assert!(is_whole(&mut ui, "confirm-ok"));
    let down = ScrollDelta::Pixels(point(px(0.), px(-1000.)));
    ui.act(|window, cx| window.scroll("surface", down, cx));
    ui.settle();
    let says = ui.bounds_of("confirm-says");
    assert!(says.bottom() <= ui.bounds_of("confirm-ok").top(), "cut off");
}

/// A form longer than the window scrolls to its buttons.
#[test]
fn a_form_scrolls_to_its_buttons_in_a_short_window() {
    let mut ui = configured::open_with_s1("short-form", Script::default());
    scale_window(&mut ui, 100, SHORT);
    configured::reveal(&mut ui, "hooks-add");
    ui.click("hooks-add");
    // The field may be under the window's end.
    ui.wait_until("the form", |window, _, _| {
        window.try_find("hooks-command").is_some()
    });
    ui.settle();
    shots(&mut ui, "form");

    assert!(
        !is_whole(&mut ui, "hooks-save"),
        "a form longer than the page"
    );
    for _ in 0..4 {
        let down = ScrollDelta::Pixels(point(px(0.), px(-400.)));
        // Settings is the dialog under it.
        ui.act(|window, cx| window.within("dialog-1").scroll("surface", down, cx));
        ui.settle();
    }
    shots(&mut ui, "form-end");
    assert!(is_whole(&mut ui, "hooks-save"));
}
