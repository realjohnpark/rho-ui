//! The transcript on a phone's page, where text has the width to itself.

use gpui_kit::point;

use super::{history::tap, *};
use crate::design::FINGER;

const PHONE: (f32, f32) = (390., 844.);

/// The words in view in element `id`, read by selecting across each of its
/// lines both ways, as a selection keeps to the cell of a table it starts in.
fn words_in_view(ui: &mut Harness, id: &SharedString) -> String {
    let bounds = ui.bounds_of(id.clone());
    let (left, right) = (bounds.left() + px(1.), bounds.right() - px(1.));
    let mut words = String::new();
    let mut y = bounds.top() + px(6.);
    while y < bounds.bottom() {
        for (from, to) in [(left, right), (right, left)] {
            ui.act(|window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                window.drag(point(from, y), point(to, y), cx);
                window.press("secondary-c", cx);
            });
            let copied = (ui.cx).update(|cx| cx.read_from_clipboard());
            words += &copied.and_then(|item| item.text()).unwrap_or_default();
        }
        y += px(16.);
    }
    words
}

/// A finger can't hover, so what a message or a card shows on hover shows on
/// a tap: under its text, which has the whole width, and moving none of it.
#[test]
fn a_tap_on_a_phones_page_shows_what_hovering_would() {
    let script = Script {
        old_cards: true,
        ..Script::default()
    };
    let mut ui = Harness::start("narrow-taps", script);
    ui.wait_until("saved sessions", |window, _, _| {
        is_visible(window, "session-local-old")
    });
    ui.click("session-local-old");
    ui.wait_for_session("the replayed cards", |session| {
        !session.is_replaying() && matches!(session.entries().last(), Some(Entry::Agent(_)))
    });
    scale_window(&mut ui, 100, PHONE);

    // The reply before the cards, which is above the last one.
    let entries = ui.session().entries().to_vec();
    let (last, ix) = {
        let mut replies = (0..entries.len()).rev();
        let mut next = || replies.find(|&ix| matches!(entries[ix], Entry::Agent(_)));
        (next().expect("a reply"), next().expect("a reply before it"))
    };
    let id = |suffix: &str| SharedString::from(format!("reply-{ix}{suffix}"));
    let (text, copy) = (id("-text"), id("-copy"));
    let words = ui.bounds_of(text.clone());
    assert_eq!(words.size.width, ui.bounds_of(id("")).size.width);
    let below = SharedString::from(format!("reply-{last}"));
    let was = ui.bounds_of(below.clone());
    ui.act(|window, _| assert!(!is_visible(window, copy.clone())));
    tap(&mut ui, &text);
    ui.settle();
    shots(&mut ui, "reply");
    ui.act(|window, _| assert!(is_visible(window, copy.clone()), "a tap shows Copy"));
    assert_eq!(ui.bounds_of(below), was, "what is below stays put");
    assert!(ui.bounds_of(copy.clone()).top() >= words.bottom());
    let mut button = Bounds::default();
    ui.act(|window, _| button = window.within(copy.clone()).find("copy-reply").bounds());
    let takes_finger = button.size.width >= FINGER && button.size.height >= FINGER;
    assert!(takes_finger, "a finger hits {button:?}");
    // At its upper edge, over the text's last line.
    let edge = point(button.center().x, button.top() + px(4.));
    ui.act(|window, cx| window.drag(edge, edge, cx));
    let copied = (ui.cx).update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    let Entry::Agent(reply) = &entries[ix] else {
        unreachable!("it is a reply");
    };
    assert_eq!(copied.as_deref(), Some(reply.text()));

    let opens = "card-n-question-open-0";
    ui.act(|window, _| assert!(!is_visible(window, opens)));
    tap(&mut ui, &"card-n-question-line-0".into());
    ui.settle();
    shots(&mut ui, "card");
    ui.act(|window, _| assert!(is_visible(window, opens), "a tap shows Open session"));
    tap(&mut ui, &opens.into());
    ui.wait_for_session("the session the question is from", |session| {
        session.id().as_str() == "s1"
    });
}

/// Code and tables have the whole width too, and wrap in it. A table has room
/// for five columns: Kit makes none narrower than 4 rem, and cuts off the rest.
#[test]
fn wide_code_and_tables_wrap_in_a_phones_whole_width() {
    let mut ui = Harness::start("narrow-wide", Script::default());
    replied(&mut ui);
    let words = "the measure was taken before the list laid the row out";
    let reply = format!(
        "```text\n{words} codeend\n```\n\nBetween.\n\n\
         | Crate | Slowest test | Owner | Lines | Last |\n| --- | --- | --- | --- | --- |\n\
         | rho-ui | reopened session | views | 912 | zulu |"
    );
    let id = ui.session().id().clone();
    ui.fake().deliver(&id, &reply);
    ui.wait_for_session("the wide reply", |session| {
        session.state() == &RunState::Idle
            && matches!(session.entries().last(), Some(Entry::Agent(last)) if last.text() == reply)
    });
    scale_window(&mut ui, 100, PHONE);
    let ix = ui.session().entries().len() - 1;
    let text = SharedString::from(format!("reply-{ix}-text"));
    let row = ui.bounds_of(SharedString::from(format!("reply-{ix}")));
    assert_eq!(ui.bounds_of(text.clone()).size.width, row.size.width);
    shots(&mut ui, "wrapped");
    let seen = words_in_view(&mut ui, &text);
    for end in ["codeend", "zulu"] {
        assert!(seen.contains(end), "{end} is in view: {seen}");
    }
}
