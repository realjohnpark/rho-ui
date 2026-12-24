//! What a phone's own keyboard leaves of the page: half of it upright, and
//! a few lines on its side. The user writes the message, or answers what
//! the agent asks, in that.

use gpui_kit::{point, InputEvent as _, ScrollDelta, ScrollEvent, TouchEvent, TouchPhase};

use super::{history::tap, *};
use crate::{keys::AsPage, window_fit::on_phone::OnPhone};

/// A phone's page, and what its keyboard leaves of it.
struct Phone {
    /// Ends the name of its screenshots.
    name: &'static str,
    page: (f32, f32),
    typing: (f32, f32),
}

const UPRIGHT: Phone = Phone {
    name: "upright",
    page: (402., 731.),
    typing: (402., 432.),
};
const ON_ITS_SIDE: Phone = Phone {
    name: "side",
    page: (700., 320.),
    typing: (700., 149.),
};
const SMALL: Phone = Phone {
    name: "small",
    page: (320., 568.),
    typing: (320., 228.),
};

const DRAFT: &str = "A message of a few lines, long enough to wrap in a narrow composer. ";

/// A phone's page with a long reply on it.
fn start(name: &'static str, phone: &Phone) -> Harness {
    let mut ui = Harness::start(name, Script::default());
    replied(&mut ui);
    ui.cx.update(|cx| cx.set_global(AsPage));
    ui.act(|window, _| window.activate_window());
    scale_window(&mut ui, 100, phone.page);
    ui
}

/// The composer's text box, and the caret in it.
fn composer_box(ui: &mut Harness) -> (Bounds<Pixels>, Bounds<Pixels>) {
    let app = ui.app.clone();
    ui.cx.update(|cx| {
        let view = app.read(cx).active_session().expect("a session is open");
        let (text, caret) = view.read(cx).composer_box(cx);
        (text, caret.expect("the caret is drawn"))
    })
}

/// Taps the composer's text, which gives it the keyboard.
fn tap_composer(ui: &mut Harness) {
    let position = composer_box(ui).0.center();
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        ui.act(|window, cx| {
            let touch = TouchEvent {
                phase,
                position,
                ..TouchEvent::default()
            };
            window.dispatch_event(touch.to_platform_input(), cx);
        });
    }
    ui.act(|window, cx| assert!(window.has_focused_input(cx)));
}

/// Whether each of `ids` is whole in the page.
#[track_caller]
fn assert_whole(ui: &mut Harness, ids: &[&'static str]) {
    ui.act(|window, _| {
        let page = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        for &id in ids {
            let element = window.find(id);
            let at = element.bounds();
            let whole = page.intersect(&at) == at;
            assert!(whole && element.visible(), "{id} at {at:?} in {page:?}");
        }
    });
}

/// A long draft scrolls in the composer, its caret and Send in view, and
/// upright the reply it is about keeps a few lines over it. On the phone's
/// side the composer has the page, and so does the find bar.
#[test]
fn a_long_draft_scrolls_over_a_phones_keyboard() {
    for (phone, reply_keeps) in [(UPRIGHT, px(160.)), (SMALL, px(60.)), (ON_ITS_SIDE, px(0.))] {
        let mut ui = start("phone-draft", &phone);
        tap_composer(&mut ui);
        scale_window(&mut ui, 100, phone.typing);
        for _ in 0..8 {
            ui.act(|window, cx| window.input(DRAFT, cx));
        }
        ui.shot(&format!("draft-{}", phone.name));
        assert_whole(&mut ui, &["composer", "composer-send"]);
        let (text, caret) = composer_box(&mut ui);
        assert!(
            text.contains(&caret.origin) && text.contains(&caret.bottom_right()),
            "the caret at {caret:?} is in {text:?}"
        );
        let top = if phone.typing.1 > 300. {
            ui.bounds_of("title-bar").bottom()
        } else {
            px(0.)
        };
        let reply = ui.bounds_of("composer").top() - top;
        assert!(reply >= reply_keeps, "{reply:?} of the reply");

        ui.act(|window, cx| window.press("secondary-f", cx));
        ui.settle();
        ui.act(|window, cx| window.input("the", cx));
        ui.shot(&format!("find-{}", phone.name));
        assert_whole(&mut ui, &["find-bar", "find-next", "find-close"]);
        let found = ui.bounds_of("transcript").size.height;
        assert!(found >= px(80.), "{found:?} to show what it found");
    }
}

/// The names that complete a command show over the composer, however long
/// the draft they are typed into.
#[test]
fn completions_fit_over_a_phones_keyboard() {
    for phone in [UPRIGHT, ON_ITS_SIDE] {
        let mut ui = start("phone-completions", &phone);
        tap_composer(&mut ui);
        scale_window(&mut ui, 100, phone.typing);
        for _ in 0..8 {
            ui.act(|window, cx| window.input(DRAFT, cx));
        }
        ui.act(|window, cx| {
            window.press("secondary-home", cx);
            window.input("/", cx);
        });
        ui.settle();
        ui.shot(&format!("completions-{}", phone.name));
        assert_whole(&mut ui, &["composer", "completion-menu"]);
        let menu = ui.bounds_of("completion-menu");
        assert!(menu.size.height >= px(60.), "two names at least: {menu:?}");
        assert!(menu.bottom() <= ui.bounds_of("composer").top());
        let (text, caret) = composer_box(&mut ui);
        assert!(text.contains(&caret.center()), "{caret:?} in {text:?}");
    }
}

/// What the agent asks and the message under it give way to each other: the
/// one the user writes in is whole, with what sends it, and the other keeps
/// what was written in it, a tap away.
#[test]
fn a_request_and_the_message_share_a_phones_page() {
    for (phone, folded) in [(UPRIGHT, "input-header"), (ON_ITS_SIDE, "questions-toggle")] {
        let mut ui = start("phone-request", &phone);
        ui.send("questions");
        ui.wait_until("the question", |window, _, _| {
            is_visible(window, "input-card")
        });
        ui.shot(&format!("asks-{}", phone.name));
        assert_whole(
            &mut ui,
            &["input-header", "approval-decline", "questions-next"],
        );

        tap_composer(&mut ui);
        scale_window(&mut ui, 100, phone.typing);
        for _ in 0..8 {
            ui.act(|window, cx| window.input(DRAFT, cx));
        }
        ui.shot(&format!("writing-{}", phone.name));
        assert_whole(&mut ui, &["input-header", "composer", "composer-stop"]);
        let draft = ui.composer_text();
        ui.act(|window, _| assert!(!is_visible(window, "input-card-body")));
        // What the composer opens stays open, though it takes the keyboard.
        ui.click("config-panel");
        ui.settle();
        ui.act(|window, cx| {
            assert!(is_visible(window, "config-panel-content"));
            window.press("escape", cx);
        });

        // No field takes the tap, so the phone's keyboard goes.
        tap(&mut ui, &folded.into());
        scale_window(&mut ui, 100, phone.page);
        ui.act(|window, cx| {
            assert!(!window.has_focused_input(cx));
            let down = ScrollEvent {
                position: window.find("input-card-body").bounds().center(),
                delta: ScrollDelta::Pixels(point(px(0.), px(-1000.))),
                ..Default::default()
            };
            window.dispatch_event(down.to_platform_input(), cx);
        });
        ui.act(|window, cx| window.click("question-lang-other", cx));
        scale_window(&mut ui, 100, phone.typing);
        ui.act(|window, cx| window.input("Zig", cx));
        ui.settle();
        ui.shot(&format!("answering-{}", phone.name));
        assert_whole(
            &mut ui,
            &["question-lang-other", "approval-decline", "questions-next"],
        );
        ui.click("questions-next");
        scale_window(&mut ui, 100, phone.page);
        assert_eq!(ui.composer_text(), draft);
        ui.click("questions-submit");
        ui.wait_for_session("the answered turn", |session| {
            session.state() == &RunState::Idle
        });
        assert_eq!(last_reply(&mut ui), "you answered checks=test; lang=Zig");
    }
}

/// The answers to a request stay in view with its text box, and a few lines
/// of what it asks, whatever the phone's keyboard leaves.
#[test]
fn a_requests_answers_stay_over_a_phones_keyboard() {
    let asks: [(&str, &'static str, &[&'static str]); 3] = [
        (
            "list the files",
            "input-text",
            &[
                "approval-allow-once",
                "approval-allow-session",
                "approval-deny",
            ],
        ),
        ("plan", "input-text", &["approval-keep-planning"]),
        (
            "secret",
            "secret-value",
            &["secret-save", "approval-decline"],
        ),
    ];
    for phone in [UPRIGHT, ON_ITS_SIDE] {
        for (prompt, field, answers) in asks {
            let mut ui = start("phone-answers", &phone);
            ui.send(prompt);
            ui.wait_until("the request", |window, _, _| {
                is_visible(window, "input-card")
            });
            assert_whole(&mut ui, answers);
            tap(&mut ui, &field.into());
            scale_window(&mut ui, 100, phone.typing);
            ui.shot(&format!("{prompt}-{}", phone.name));
            assert_whole(&mut ui, answers);
            assert_whole(&mut ui, &[field]);
            let asked = ui.bounds_of("input-card-body").size.height;
            assert!(asked >= px(40.), "{asked:?} of what {prompt} asks");
            let [card, body] = ["input-card", "input-card-body"].map(|id| ui.bounds_of(id));
            for &answer in answers {
                let at = ui.bounds_of(answer);
                let clear = at.top() >= body.bottom() && at.bottom() <= card.bottom();
                assert!(clear, "{answer} at {at:?} under {body:?} in {card:?}");
            }
        }
    }
}

/// The answers wrap where a small phone's card has no room for them on a
/// line; none is cut off at its side.
#[test]
fn a_small_phones_card_holds_each_answer() {
    let mut ui = start("phone-small-card", &SMALL);
    ui.send("questions");
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "questions-next")
    });
    ui.click("question-lang-rust");
    ui.click("questions-next");
    ui.settle();
    ui.shot("second");
    let card = ui.bounds_of("input-card");
    for answer in ["approval-decline", "questions-skip", "questions-submit"] {
        let at = ui.bounds_of(answer);
        assert_eq!(card.intersect(&at), at, "{answer} in {card:?}");
    }
}

/// The button that opens the sidebar lies on the title bar, and goes and
/// comes back with it: left behind, it would cover what the user writes in.
/// The open sidebar shuts by its own, however little of the page is left.
#[test]
fn the_sidebars_button_goes_with_the_title_bar() {
    const PAGE: (f32, f32) = (750., 320.);
    const TYPING: (f32, f32) = (750., 149.);
    let mut ui = start("phone-button", &ON_ITS_SIDE);
    let _phone = OnPhone::new();
    scale_window(&mut ui, 100, PAGE);
    let is_there = |ui: &mut Harness| {
        let mut there = false;
        ui.act(|window, _| there = is_visible(window, "toggle-sidebar"));
        there
    };
    assert!(is_there(&mut ui));

    tap_composer(&mut ui);
    scale_window(&mut ui, 100, TYPING);
    ui.shot("composer");
    assert!(!is_there(&mut ui), "over the composer");
    ui.act(|window, cx| window.press("secondary-f", cx));
    ui.settle();
    assert!(!is_there(&mut ui), "over the find bar");
    ui.act(|window, cx| window.press("escape", cx));

    scale_window(&mut ui, 100, PAGE);
    assert!(is_there(&mut ui), "back with the title bar");
    ui.click("toggle-sidebar");
    ui.settle();
    scale_window(&mut ui, 100, TYPING);
    ui.act(|window, _| assert!(is_visible(window, "beside-side")));
    ui.click("toggle-sidebar");
    ui.settle();
    ui.act(|window, _| assert!(!is_visible(window, "beside-side")));

    scale_window(&mut ui, 100, PAGE);
    ui.act(|window, cx| window.press("secondary-n", cx));
    ui.settle();
    // Which projects it is for is asked over it.
    ui.act(|window, cx| window.press("escape", cx));
    ui.settle();
    assert!(is_there(&mut ui), "on a new session's page");
    tap(&mut ui, &"input-state".into());
    scale_window(&mut ui, 100, TYPING);
    ui.shot("draft");
    assert!(!is_there(&mut ui), "over a new session's composer");
}
