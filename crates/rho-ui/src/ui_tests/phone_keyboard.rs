//! What a phone's own keyboard leaves of its page held upright, where the
//! user writes the message or answers what the agent asks.

use gpui_kit::{point, InputEvent as _, ScrollDelta, ScrollEvent, TouchEvent, TouchPhase};

use super::{history::tap, *};
use crate::keys::AsPage;

const PAGE: (f32, f32) = (402., 731.);
const TYPING: (f32, f32) = (402., 432.);

const DRAFT: &str = "A message of a few lines, long enough to wrap in a narrow composer. ";

/// A phone's page with a reply on it.
fn start(name: &'static str) -> Harness {
    let mut ui = Harness::start(name, Script::default());
    replied(&mut ui);
    ui.cx.update(|cx| cx.set_global(AsPage));
    ui.act(|window, _| window.activate_window());
    scale_window(&mut ui, 100, PAGE);
    ui
}

/// The composer's text box, and the caret in it, if it was drawn.
fn composer_box(ui: &mut Harness) -> (Bounds<Pixels>, Option<Bounds<Pixels>>) {
    let app = ui.app.clone();
    ui.cx.update(|cx| {
        let view = app.read(cx).active_session().expect("a session is open");
        view.read(cx).composer_box(cx)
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

fn write_long_draft(ui: &mut Harness) {
    for _ in 0..8 {
        ui.act(|window, cx| window.input(DRAFT, cx));
    }
    ui.settle();
}

#[track_caller]
fn assert_whole(ui: &mut Harness, ids: &[&'static str]) {
    for &id in ids {
        assert!(is_whole(ui, id), "{id} leaves the page");
    }
}

/// A long draft scrolls in the composer, which takes half of the page at
/// most, whatever was added to the message: its caret and Send stay in view,
/// under the end of the reply.
#[test]
fn a_long_draft_takes_half_of_a_phones_page() {
    let mut ui = start("phone-draft");
    let said = SharedString::from(format!("user-{}", ui.session().entries().len()));
    // Its reply is a line, so the message stays on the page.
    ui.send("list the files");
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "approval-allow-once")
    });
    ui.click("approval-allow-once");
    ui.wait_for_session("the answered turn", |session| {
        session.state() == &RunState::Idle
    });
    tap_composer(&mut ui);
    scale_window(&mut ui, 100, TYPING);
    write_long_draft(&mut ui);
    let check = |ui: &mut Harness, shot: &str, lines: f32| {
        ui.shot(shot);
        assert_whole(ui, &["composer", "composer-send"]);
        let height = ui.bounds_of("composer").size.height;
        assert!(height <= px(TYPING.1 / 2.), "{height:?} for {shot}");
        let (text, caret) = composer_box(ui);
        let caret = caret.expect("the caret is drawn");
        assert!(
            text.contains(&caret.origin) && text.contains(&caret.bottom_right()),
            "the caret at {caret:?} is in {text:?}"
        );
        assert!(text.size.height >= px(20. * lines), "{text:?} for {shot}");
    };
    check(&mut ui, "draft", 5.);

    ui.paste(pasted_png(320, 180, RED));
    ui.wait_until("the image", |window, _, _| {
        composer_attachments(window).len() == 1
    });
    ui.settle();
    check(&mut ui, "attachment", 2.);

    // Images share a row; each quote takes one of its own.
    scale_window(&mut ui, 100, PAGE);
    ui.settle();
    for n in 1..=7 {
        let said = ui.bounds_of(said.clone());
        ui.select_and_copy(said);
        ui.wait_until("the offer to quote it", |window, _, _| {
            is_visible(window, "add-to-prompt")
        });
        ui.click("add-to-prompt");
        ui.wait_until("the quote", |_, cx, app| {
            let view = app.active_session().expect("a session is open");
            let prompt = view.read(cx).composer_prompt(cx);
            prompt.text().matches("> list the files").count() == n
        });
        ui.settle();
    }
    scale_window(&mut ui, 100, TYPING);
    ui.settle();
    check(&mut ui, "quotes", 2.);
}

/// Why a message can't go stays over it as the box makes room for that, and
/// as the keyboard goes and comes back: only another message ends it.
#[test]
fn a_refusal_stays_as_the_composer_fits_a_phones_page() {
    let mut ui = start("phone-refusal");
    ui.fake().hold(Answers::PromptAnswers);
    ui.send("list files");
    ui.wait_for_session("its turn", |session| session.state().is_busy());
    ui.type_in("/side why?");
    ui.act(|window, cx| window.press("enter", cx));
    for size in [PAGE, TYPING, PAGE] {
        scale_window(&mut ui, 100, size);
        ui.settle();
        assert_whole(&mut ui, &["composer-refusal", "composer"]);
    }
    ui.shot("refused");
    ui.type_in("!");
    ui.settle();
    ui.act(|window, _| assert!(!is_visible(window, "composer-refusal")));
}

/// What the agent asks folds to its header while the user writes a message,
/// only in a page too short for both: a whole phone's page and a narrow
/// window on a computer show all of it, wherever the keyboard is.
#[test]
fn a_request_folds_only_in_a_short_page() {
    let mut ui = start("phone-request-folds");
    ui.send("list the files");
    ui.type_in(DRAFT);
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "input-card")
    });
    for (size, whole) in [
        (PAGE, true),
        ((480., 900.), true),
        ((1000., 432.), true),
        (TYPING, false),
    ] {
        scale_window(&mut ui, 100, size);
        ui.shot(&format!("{}x{}", size.0, size.1));
        ui.act(|window, cx| {
            assert!(window.has_focused_input(cx), "the message has the keyboard");
            for id in ["input-card-body", "approval-allow-once"] {
                assert_eq!(is_visible(window, id), whole, "{id} at {size:?}");
            }
        });
        assert_whole(&mut ui, &["input-header"]);
    }
}

/// On a phone's side with its keyboard away, an approval shows all of its
/// command, not the end of it alone, over answers a finger hits.
#[test]
fn an_approval_shows_its_command_on_a_phones_side() {
    let mut ui = start("phone-side-approval");
    scale_window(&mut ui, 100, (700., 320.));
    ui.send("list the files");
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "input-card")
    });
    ui.settle();
    ui.shot("approval");
    let (command, middle) = (
        ui.bounds_of("approval-subject"),
        ui.bounds_of("input-card-body"),
    );
    assert_eq!(
        middle.intersect(&command),
        command,
        "the command in {middle:?}"
    );
    assert_whole(
        &mut ui,
        &[
            "input-header",
            "approval-allow-once",
            "approval-deny",
            "composer",
        ],
    );
}

/// A narrow window on a computer is a phone's page too. There a mouse opens
/// what a short one folds, and brings back what the request hides of the
/// message; a tall one hides nothing.
#[test]
fn a_mouse_reaches_all_of_a_narrow_window() {
    let mut ui = Harness::start("narrow-mouse", Script::default());
    replied(&mut ui);
    ui.act(|window, _| window.activate_window());
    ui.send("list the files");
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "input-card")
    });
    ui.type_in(DRAFT);
    ui.paste(pasted_png(320, 180, RED));
    let answers = ["approval-allow-once", "approval-deny", "input-text"];
    let sees = |ui: &mut Harness, shot: &str, request: bool, image: bool| {
        ui.settle();
        ui.shot(shot);
        ui.act(|window, _| {
            for id in answers {
                assert_eq!(is_visible(window, id), request, "{id}: {shot}");
            }
            let images = usize::from(image);
            assert_eq!(composer_attachments(window).len(), images, "{shot}");
        });
        assert_whole(ui, &["composer", "composer-stop", "config-mode"]);
    };
    scale_window(&mut ui, 100, (700., 900.));
    sees(&mut ui, "tall", true, true);

    scale_window(&mut ui, 100, (700., 432.));
    sees(&mut ui, "short-writing", false, true);
    ui.click("questions-toggle");
    sees(&mut ui, "short-asks", true, false);
    click_label(&mut ui, "Prompt");
    sees(&mut ui, "short-writing-again", false, true);

    // The header does as its button.
    ui.click("input-header");
    sees(&mut ui, "short-asks-again", true, false);
    ui.click("approval-allow-once");
    ui.wait_for_session("the answered turn", |session| {
        session.state() == &RunState::Idle
    });
    ui.act(|window, _| assert_eq!(composer_attachments(window).len(), 1));
}

/// What the agent asks and the message under it give way to each other: the
/// one the user is busy with is whole, with what sends it and the permission
/// mode, and the other keeps what was written in it, a tap away.
#[test]
fn a_request_and_the_message_share_a_short_page() {
    let mut ui = start("phone-request");
    ui.send("questions");
    ui.wait_until("the question", |window, _, _| {
        is_visible(window, "input-card")
    });
    tap_composer(&mut ui);
    scale_window(&mut ui, 100, TYPING);
    write_long_draft(&mut ui);
    ui.paste(pasted_png(320, 180, RED));
    ui.wait_until("the image", |window, _, _| {
        composer_attachments(window).len() == 1
    });
    ui.shot("writing");
    assert_whole(
        &mut ui,
        &["input-header", "composer", "composer-stop", "config-mode"],
    );
    let draft = ui.composer_text();
    // What the composer opens stays by its button, though it takes the
    // keyboard.
    ui.click("config-panel");
    ui.settle();
    ui.act(|window, cx| {
        assert!(!is_visible(window, "input-card-body"));
        assert!(is_visible(window, "config-scope-started"));
        window.press("escape", cx);
    });

    tap(&mut ui, &"questions-toggle".into());
    ui.settle();
    ui.shot("asks");
    assert_whole(
        &mut ui,
        &[
            "input-header",
            "approval-decline",
            "questions-next",
            "composer",
            "config-mode",
        ],
    );
    ui.act(|window, cx| {
        assert!(
            composer_attachments(window).is_empty(),
            "the request's room"
        );
        let down = ScrollEvent {
            position: window.find("input-card-body").bounds().center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-1000.))),
            ..Default::default()
        };
        window.dispatch_event(down.to_platform_input(), cx);
    });
    ui.act(|window, cx| window.click("question-lang-other", cx));
    ui.act(|window, cx| window.input("Zig", cx));
    ui.settle();
    ui.shot("answering");
    assert_whole(
        &mut ui,
        &["question-lang-other", "approval-decline", "questions-next"],
    );

    tap_composer(&mut ui);
    ui.settle();
    assert_eq!(ui.composer_text(), draft);
    ui.act(|window, _| assert_eq!(composer_attachments(window).len(), 1));
    tap(&mut ui, &"questions-toggle".into());
    ui.settle();
    ui.click("questions-next");
    ui.click("questions-submit");
    ui.wait_for_session("the answered turn", |session| {
        session.state() == &RunState::Idle
    });
    assert_eq!(last_reply(&mut ui), "you answered checks=test; lang=Zig");
}

/// Where the keyboard leaves room for a request or the message, not both, one
/// that comes while the user writes shows its header and leaves them the
/// keyboard. Opened, it can be read and answered, with the permission mode in
/// sight, and the message is there to go back to.
#[test]
fn a_request_can_be_answered_in_a_cramped_page() {
    let cases = [
        (
            "secret",
            "question-reason",
            &["secret-value", "secret-save", "approval-decline"][..],
        ),
        (
            "list the files",
            "approval-subject",
            &["approval-allow-once", "approval-deny"],
        ),
        (
            "questions",
            "question-lang-rust",
            &["approval-decline", "questions-next"],
        ),
    ];
    for (asks, words, answers) in cases {
        let mut ui = start("phone-cramped");
        ui.send(asks);
        ui.type_in("half a message");
        ui.wait_until("the request", |window, _, _| {
            is_visible(window, "input-header")
        });
        for size in [(320., 228.), (667., 149.)] {
            let shot = |what: &str| format!("{}-{}x{}-{what}", &asks[..4], size.0, size.1);
            scale_window(&mut ui, 100, size);
            ui.shot(&shot("writing"));
            ui.act(|window, cx| assert!(window.has_focused_input(cx), "{asks} at {size:?}"));
            assert_whole(
                &mut ui,
                &["input-header", "composer", "composer-stop", "config-mode"],
            );

            tap(&mut ui, &"questions-toggle".into());
            ui.settle();
            scroll_card(&mut ui, px(1000.));
            ui.shot(&shot("asks"));
            assert_whole(&mut ui, &["input-header", "input-card", "config-mode"]);
            let middle = ui.bounds_of("input-card-body").size.height;
            assert!(
                middle >= px(24.),
                "{middle:?} is under a line: {asks} at {size:?}"
            );
            assert_reached_in_card(&mut ui, words);
            for id in answers {
                assert_reached_in_card(&mut ui, id);
            }
            ui.shot(&shot("answers"));

            tap(&mut ui, &"questions-toggle".into());
            ui.settle();
            assert_eq!(ui.composer_text(), "half a message");
        }
    }
}

/// The card's middle scrolls to show `id` whole, or nothing but `id`.
#[track_caller]
fn assert_reached_in_card(ui: &mut Harness, id: &'static str) {
    let (at, middle) = (ui.bounds_of(id), ui.bounds_of("input-card-body"));
    scroll_card(ui, middle.bottom() - at.bottom());
    let (at, middle) = (ui.bounds_of(id), ui.bounds_of("input-card-body"));
    let shown = middle.intersect(&at).size.height;
    let most = at.size.height.min(middle.size.height);
    assert!(
        shown >= most - px(1.),
        "{shown:?} of {id} at {at:?} in {middle:?}"
    );
}

fn scroll_card(ui: &mut Harness, by: Pixels) {
    ui.act(|window, cx| {
        let scroll = ScrollEvent {
            position: window.find("input-card-body").bounds().center(),
            delta: ScrollDelta::Pixels(point(px(0.), by)),
            ..Default::default()
        };
        window.dispatch_event(scroll.to_platform_input(), cx);
    });
    ui.settle();
}

/// Find has the composer's place in a cramped page, and gives it back as it
/// closes or as the user writes on.
#[test]
fn find_and_the_message_take_turns_in_a_cramped_page() {
    let mut ui = start("phone-find");
    for size in [(320., 228.), (667., 149.)] {
        scale_window(&mut ui, 100, PAGE);
        ui.act(|window, cx| window.press("secondary-f", cx));
        scale_window(&mut ui, 100, size);
        ui.shot(&format!("find-{}x{}", size.0, size.1));
        assert_whole(&mut ui, &["find-field", "find-close"]);
        ui.act(|window, _| assert!(!is_visible(window, "composer"), "at {size:?}"));

        scale_window(&mut ui, 100, PAGE);
        tap_composer(&mut ui);
        scale_window(&mut ui, 100, size);
        ui.shot(&format!("message-{}x{}", size.0, size.1));
        assert_whole(&mut ui, &["composer", "composer-send", "config-mode"]);

        scale_window(&mut ui, 100, PAGE);
        ui.act(|window, cx| window.press("secondary-f", cx));
        scale_window(&mut ui, 100, size);
        ui.act(|window, cx| window.press("escape", cx));
        ui.settle();
        assert_whole(&mut ui, &["composer", "composer-send", "config-mode"]);
    }
}

/// A tap on a button of the find bar takes the keyboard from its field, and
/// leaves the bar there though a request waits for its room.
#[test]
fn finds_buttons_keep_the_bar_over_a_request() {
    let mut ui = start("phone-find-request");
    ui.send("list the files");
    ui.wait_until("the request", |window, _, _| {
        is_visible(window, "input-card")
    });
    ui.act(|window, cx| window.press("secondary-f", cx));
    ui.act(|window, cx| window.input("list", cx));
    ui.wait_until("a match", |window, _, _| is_usable(window, "find-next"));
    scale_window(&mut ui, 100, (320., 228.));
    ui.click("find-next");
    ui.settle();
    ui.shot("next");
    assert_whole(&mut ui, &["find-field", "find-close", "input-header"]);
    ui.click("find-close");
    ui.settle();
    ui.shot("closed");
    assert_whole(&mut ui, &["input-header", "input-card", "config-mode"]);
}
