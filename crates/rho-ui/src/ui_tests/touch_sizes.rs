//! A phone's page, whose controls take a finger, and a wider window, whose
//! controls keep their own sizes.

use gpui_kit::{point, MouseButton, Role};
use rho_ui_core::BrowserDriver;

use super::browser::{browse, running, take_over};
use super::*;
use crate::{design::FINGER, right_panel::BrowserSurface};

/// A phone upright, and the narrowest.
const PHONES: [(f32, f32); 2] = [(402., 731.), (320., 568.)];

/// A phone on its side.
const LOW: (f32, f32) = (700., 320.);

/// The least of a control's shorter side.
const NARROW: Pixels = px(40.);

const COMPACT: &str = "setting-general.auto_compact";

/// But for a switch, whose area around its track takes its presses
/// ([`a_press_in_a_controls_margin_works_it_once`]).
const PRESSED: [Role; 10] = [
    Role::Button,
    Role::CheckBox,
    Role::ComboBox,
    Role::Link,
    Role::ListItem,
    Role::ListBoxOption,
    Role::MenuItem,
    Role::RadioButton,
    Role::Tab,
    Role::TreeItem,
];

/// Controls that stay smaller, by the start of their IDs: Kit fixes the
/// height of Settings' list of pages and of a page's Reset, the area around the questions' chevron
/// takes its presses, and the rest are lines of the transcript's text.
const SMALLER: [&str; 6] = [
    "sidebar-item",
    "reset",
    "questions-toggle",
    "step-line",
    "worked-",
    "copy-reply",
];

fn start(name: &'static str) -> Harness {
    let mut ui = Harness::start(name, Script::default());
    ui.wait_until("saved sessions", |window, _, _| {
        is_visible(window, "session-local-s1")
    });
    ui
}

/// Opens the saved session, and waits until it takes a message.
fn open_session(ui: &mut Harness) {
    ui.click("session-local-s1");
    ui.wait_until("its history", |window, _, _| {
        is_usable(window, "config-panel")
    });
    ui.settle();
}

/// Asserts a finger hits each control drawn in `state`, and none is cut off
/// at the window's side.
fn a_finger_hits_each(ui: &mut Harness, state: &str) {
    ui.settle();
    ui.shot(state);
    let mut missed = Vec::new();
    ui.act(|window, _| {
        let right = window.viewport_size().width;
        for control in gpui_kit::base::test_support::snapshots(window) {
            let pressed = control.role().is_some_and(|role| PRESSED.contains(&role));
            if !pressed || !control.visible() {
                continue;
            }
            let id = control.path().last().map(ToString::to_string);
            let id = id.unwrap_or_default();
            if SMALLER.iter().any(|smaller| id.starts_with(smaller)) {
                continue;
            }
            let bounds = control.bounds();
            let (width, height) = (bounds.size.width, bounds.size.height);
            let hit = width.min(height) >= NARROW && width.max(height) >= FINGER;
            if !hit || bounds.left() < Pixels::ZERO || bounds.right() > right {
                missed.push((id, bounds));
            }
        }
    });
    assert_eq!(missed, [], "{state}");
}

/// Presses `id`'s control `down` from its middle, out of what it draws.
fn press_below(ui: &mut Harness, id: &'static str, down: Pixels) {
    let drawn = ui.bounds_of(id);
    let at = drawn.center() + point(Pixels::ZERO, down);
    assert!(!drawn.contains(&at), "{id} at {drawn:?}");
    ui.act(|window, cx| {
        window.pointer_move(at, None, cx);
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
    });
    ui.settle();
}

/// On a phone's page no control of the screens a session needs is smaller
/// than a finger, or past the window's side.
#[test]
fn a_finger_hits_every_control_of_a_phones_page() {
    for phone in PHONES {
        let mut ui = start("touch-sizes");
        scale_window(&mut ui, 100, phone);
        a_finger_hits_each(&mut ui, "start");
        ui.toggle_pane("toggle-sidebar");
        a_finger_hits_each(&mut ui, "sidebar");
        open_session(&mut ui);
        a_finger_hits_each(&mut ui, "session");
        for menu in ["session-menu", "config-mode", "config-panel"] {
            ui.click(menu);
            a_finger_hits_each(&mut ui, menu);
            ui.act(|window, cx| window.press("escape", cx));
            ui.settle();
        }
        ui.toggle_panel_key();
        a_finger_hits_each(&mut ui, "panel");
        ui.click("open-surface-files");
        a_finger_hits_each(&mut ui, "files");
        ui.toggle_panel_key();

        ui.send("list files");
        ui.wait_until("the approval", |window, _, _| {
            is_visible(window, "approval-allow-once")
        });
        a_finger_hits_each(&mut ui, "approval");
        ui.click("approval-allow-once");
        ui.wait_until("the turn's end", |window, _, _| {
            is_visible(window, "composer-send")
        });
        ui.send("questions");
        ui.wait_until("the question", |window, _, _| {
            is_visible(window, "question-lang-rust")
        });
        a_finger_hits_each(&mut ui, "question");

        ui.act(|window, cx| window.press("secondary-k", cx));
        a_finger_hits_each(&mut ui, "commands");
        ui.act(|window, cx| window.press("escape", cx));
        ui.settle();
        ui.toggle_pane("toggle-sidebar");
        ui.click("open-settings");
        a_finger_hits_each(&mut ui, "settings");
        for page in ["Appearance", "About"] {
            open_settings_page(&mut ui, page);
            a_finger_hits_each(&mut ui, page);
            ui.click("settings-back");
        }
    }
}

/// While Rho is down, the sidebar's button that brings it back takes a
/// finger: nothing else on the page works.
#[test]
fn a_finger_brings_rho_back() {
    let mut ui = start("touch-down");
    scale_window(&mut ui, 100, PHONES[1]);
    ui.toggle_pane("toggle-sidebar");
    ui.fake().crash();
    ui.wait_until("the crash", |window, _, _| {
        is_visible(window, "retry-local")
    });
    a_finger_hits_each(&mut ui, "crashed");
    ui.click("retry-local");
    connected(&mut ui, &MachineId::local());
    ui.fake().stop();
    ui.wait_until("the stop", |window, _, _| {
        is_visible(window, "start-daemon-local")
    });
    a_finger_hits_each(&mut ui, "stopped");
}

/// The browser's toolbar and tabs take a finger too, and keep to a phone's
/// width while the person drives, when they are the most. Upright, back and
/// forward go into the menu, so that the address keeps its least width.
#[test]
fn a_finger_hits_every_control_of_a_phones_browser() {
    let (mut ui, key) = browse("touch-browser");
    take_over(&mut ui);
    let mut two = running(&["tab-1", "tab-2"], "tab-2");
    two.driver = BrowserDriver::User;
    ui.fake().set_browser(&key.id, two);
    ui.wait_until("two tabs", |window, _, _| {
        is_visible(window, "browser-tab-row")
    });
    // The panel shuts as the window gets narrow.
    scale_window(&mut ui, 100, PHONES[0]);
    ui.toggle_panel_key();
    let least = BrowserSurface::ADDRESS_MIN.to_pixels(px(16.));
    for (phone, least) in PHONES.into_iter().zip([least, Pixels::ZERO]) {
        scale_window(&mut ui, 100, phone);
        ui.wait_until("the browser on a phone", |window, _, _| {
            is_visible(window, "browser-more")
        });
        a_finger_hits_each(&mut ui, "driven");
        let [address, field] = ["browser-url", "browser-url-field"].map(|id| ui.bounds_of(id).size);
        assert_eq!(address.height, field.height, "the address covers its field");
        assert!(address.width >= least, "{address:?} has room for a host");
    }
}

/// A finger that lands beside a switch's track, or beside the questions'
/// chevron, works it once.
#[test]
fn a_press_in_a_controls_margin_works_it_once() {
    let mut ui = start("touch-margins");
    scale_window(&mut ui, 100, PHONES[0]);
    ui.toggle_pane("toggle-sidebar");
    open_session(&mut ui);
    ui.send("questions");
    ui.wait_until("the question", |window, _, _| {
        is_visible(window, "question-lang-rust")
    });
    let edge = FINGER / 2. - px(1.);
    press_below(&mut ui, "questions-toggle", edge);
    ui.act(|window, _| {
        assert!(!is_visible(window, "question-lang-rust"), "minimized");
    });

    ui.toggle_pane("toggle-sidebar");
    ui.click("open-settings");
    ui.settle();
    open_settings_page(&mut ui, "Rho");
    let is_on = |window: &Window| window.try_find(COMPACT).and_then(|it| it.checked());
    ui.wait_until("the switch", |window, _, _| is_on(window) == Some(true));
    press_below(&mut ui, COMPACT, edge);
    ui.wait_until("a press beside the track", |window, _, _| {
        is_on(window) == Some(false)
    });
    ui.click(COMPACT);
    ui.wait_until("a press on the track", |window, _, _| {
        is_on(window) == Some(true)
    });
}

/// In a page as low as a phone's on its side, the answers a finger hits
/// leave what the card asks as much room as smaller ones, and stay in the
/// card.
#[test]
fn a_low_pages_answers_take_no_room_from_the_request() {
    let mut ui = start("touch-low");
    scale_window(&mut ui, 100, LOW);
    ui.toggle_pane("toggle-sidebar");
    open_session(&mut ui);
    ui.send("list files");
    ui.wait_until("the approval", |window, _, _| {
        is_visible(window, "approval-allow-once")
    });
    a_finger_hits_each(&mut ui, "approval");
    let [card, body, answer] =
        ["input-card", "input-card-body", "approval-allow-once"].map(|id| ui.bounds_of(id));
    // The gap, a 24 px answer, the card's padding and its border.
    assert_eq!(card.bottom() - body.bottom(), px(8. + 24. + 12. + 1.));
    assert!(answer.top() >= body.bottom(), "{answer:?} over {body:?}");
    assert!(
        answer.bottom() < card.bottom(),
        "{answer:?} out of {card:?}"
    );
}

/// A wider window's controls keep their sizes, whatever a phone's take.
#[test]
fn a_wide_windows_controls_keep_their_sizes() {
    let mut ui = start("touch-wide");
    scale_window(&mut ui, 100, (1024., 700.));
    ui.click("session-local-s1");
    ui.settle();
    for (id, side) in [
        ("session-menu", 32.),
        ("composer-attach", 32.),
        ("composer-send", 32.),
    ] {
        assert_eq!(ui.bounds_of(id).size, size(px(side), px(side)), "{id}");
    }
}
