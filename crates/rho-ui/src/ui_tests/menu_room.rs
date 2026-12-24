//! Menus and pickers in a window shorter than they are, a phone's under its
//! keyboard.

use gpui_kit::{point, InputEvent as _, ScrollDelta, ScrollEvent};
use rho_ui_core::fake_daemon::export::Exports;

use super::*;

/// As high as a phone held on its side, and as narrow as a phone's layout
/// needs it.
const SHORT: (f32, f32) = (700., 320.);
/// The same above its keyboard.
const STRIP: (f32, f32) = (700., 149.);

/// Opens the session `old`.
fn start(name: &'static str) -> Harness {
    let script = Script {
        // For a menu longer than the strip.
        exports: Exports::Held,
        ..Script::default()
    };
    let mut ui = Harness::start(name, script);
    scale_window(&mut ui, 100, SHORT);
    ui.wait_until("saved sessions", |window, _, _| {
        is_visible(window, "toggle-sidebar")
    });
    ui.toggle_pane("toggle-sidebar");
    ui.click("session-local-old");
    ui.wait_until("the session, open to change", |window, _, _| {
        is_usable(window, "config-panel")
    });
    ui.settle();
    ui
}

/// Kit lets a menu run off a short window. Its last item is still reached.
#[test]
fn a_menu_fits_a_short_window() {
    let mut ui = start("menu-room");
    for (page, name) in [(SHORT, "short"), (STRIP, "strip")] {
        scale_window(&mut ui, 100, page);
        ui.click("session-menu");
        ui.act(|window, cx| window.press("up", cx));
        ui.settle();
        shots(&mut ui, name);
        assert!(is_whole(&mut ui, "popup-menu"), "{name}");
        assert!(last_is_whole(&mut ui, "popup-menu"), "{name}");
        ui.act(|window, cx| window.press("escape", cx));
        ui.settle();
    }
}

/// The model picker is whole, with its levels clear of the list, and has a
/// model to pick above the keyboard its search raises.
#[test]
fn the_model_picker_fits_a_short_window() {
    let mut ui = start("model-room");
    ui.click("config-panel");
    ui.settle();
    shots(&mut ui, "short");
    ui.act(|window, _| {
        let panel = window.find("config-panel-content");
        let bar = window.find("config-reasoning-low").bounds();
        assert!(within(window, &panel));
        for row in window.elements() {
            let in_list = row.path().contains(&"config-panel-content".into())
                && (row.path().iter()).any(|part| part.to_string().starts_with("model-"));
            assert!(
                !in_list || !row.visible() || row.bounds().top() < bar.top(),
                "{:?} is under the levels",
                row.path().last()
            );
        }
    });
    scale_window(&mut ui, 100, STRIP);
    shots(&mut ui, "strip");
    assert!(is_whole(&mut ui, "config-panel-content"));
    // The headings may take the rows there is room for, and the model found
    // scroll in under them.
    ui.act(|window, cx| window.input("small", cx));
    ui.settle();
    let panel = ui.bounds_of("config-panel-content");
    ui.act(|window, cx| {
        let down = ScrollEvent {
            position: panel.center() + point(px(0.), px(20.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-1000.))),
            ..Default::default()
        };
        window.dispatch_event(down.to_platform_input(), cx);
    });
    ui.settle();
    shots(&mut ui, "strip-end");
    let model = ui.bounds_of("model-fake/small");
    assert_eq!(panel.intersect(&model), model, "no room for a model");
}
