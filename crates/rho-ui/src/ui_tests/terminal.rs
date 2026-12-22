//! The terminal beyond its shell: its scrollback, its links, and what a
//! dropped connection leaves. What the shell gets is in
//! `the_terminal_surface_runs_a_shell`.

#![cfg(unix)]

use gpui_kit::{point, InputEvent as _, Modifiers, MouseMoveEvent, Point, ScrollDelta};
use rho_ui_core::{fake_sshd::FakeSshd, REDIAL_WAIT};

use super::*;
use crate::{
    desktop::Handed,
    machines::{MachineId, MachineStatus, RemoteMachine},
};

impl Harness {
    /// Runs `command` in the terminal's shell.
    fn run_in_terminal(&mut self, command: &str) {
        self.input_method(|input, cx| input.commit_text(command, cx));
        self.press_in_terminal("enter");
    }

    /// Waits for the terminal to show `line`, the last a command prints, and
    /// the shell's prompt after it, so nothing more moves the screen.
    fn wait_for_prompt_after(&mut self, line: &str) {
        self.wait_for_terminal(line, |lines| {
            lines.windows(2).any(|pair| pair == [line, "$"])
        });
    }

    fn press_in_terminal(&mut self, key: &str) {
        self.act(|window, cx| window.press(key, cx));
    }

    /// The numbers on the terminal's screen, as `seq` prints them.
    fn terminal_numbers(&mut self) -> Vec<u32> {
        let lines = self.terminal_lines();
        lines.iter().filter_map(|line| line.parse().ok()).collect()
    }
}

/// The lines above the screen are reached with Shift+Page Up and the
/// scrollbar, and typing goes back to the bottom. A full-screen program
/// that takes no mouse has none: it gets the wheel as arrow keys, and
/// Shift+Page Up itself.
#[test]
fn the_terminal_scrolls_back_without_the_wheel() {
    let mut ui = Harness::with_terminal("terminal-scrollback");
    ui.run_in_terminal("seq 200");
    ui.wait_for_prompt_after("200");
    let bottom = ui.terminal_numbers();
    shots(&mut ui, "bottom");
    ui.press_in_terminal("shift-pageup");
    let up = ui.terminal_numbers();
    assert!(up[0] < bottom[0], "{} is above {}", up[0], bottom[0]);
    shots(&mut ui, "scrolled-up");
    ui.press_in_terminal("shift-pagedown");
    assert_eq!(ui.terminal_numbers(), bottom);

    // The scrollbar runs down the terminal's right edge.
    let terminal = ui.bounds_of("terminal");
    let track = point(terminal.right() - px(3.), terminal.top() + px(6.));
    ui.act(|window, cx| {
        window.pointer_down(track, MouseButton::Left, cx);
        window.pointer_up(track, MouseButton::Left, cx);
    });
    assert_eq!(ui.terminal_numbers()[0], 1, "a click at its top");
    ui.press_in_terminal("x");
    ui.wait_for_terminal("the bottom, where it was typed", |lines| {
        lines.iter().any(|line| line == "$ x")
    });

    ui.press_in_terminal("ctrl-u");
    ui.run_in_terminal(r"printf '\033[?1049h\033[Hready\n'; cat -v");
    ui.wait_for_terminal("the full-screen program", |lines| lines[0] == "ready");
    ui.act(|window, cx| {
        // By the pixel, as the app glides a notch: a line is 20 high.
        let up = ScrollDelta::Pixels(point(px(0.), px(45.)));
        let down = ScrollDelta::Pixels(point(px(0.), px(-30.)));
        window.scroll("terminal", up, cx);
        window.scroll("terminal", down, cx);
        window.press("shift-pageup", cx);
    });
    ui.wait_for_terminal("the wheel as arrows, then the key", |lines| {
        lines[1] == "^[[A^[[A^[[B^[[5;2~"
    });
}

/// Ctrl+click (Cmd on macOS) opens the web page under the pointer, as a
/// link in a message does; a click without it opens nothing, nor does a
/// drag that selects.
#[test]
fn a_terminal_link_opens_with_the_modifier_held() {
    let mut ui = Harness::with_terminal("terminal-link");
    ui.run_in_terminal(
        r"printf 'at \033]8;;https://real.dev/\033\\http://shown.dev\033]8;;\033\\\n'",
    );
    ui.wait_for_prompt_after("at http://shown.dev");
    let (_, cell) = ui.terminal_cell("at http://shown.dev", 6);
    let hover = |ui: &mut Harness, position: Point<Pixels>, modifiers: Modifiers| {
        ui.act(|window, cx| {
            let event = MouseMoveEvent {
                position,
                modifiers,
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        });
        ui.label("terminal-link-address")
    };
    assert_eq!(hover(&mut ui, cell.center(), Modifiers::default()), None);
    ui.click_terminal(cell.center(), ClickOptions::new());
    assert_eq!(*ui.handed.borrow(), [], "a plain click selects");

    let held = ui.cx.update(|cx| Modifiers::secondary_key(cx));
    assert_eq!(
        hover(&mut ui, cell.center(), held).as_deref(),
        Some("https://real.dev/"),
        "where it goes, not what it says"
    );
    shots(&mut ui, "held");
    let (_, end) = ui.terminal_cell("at http://shown.dev", 12);
    ui.act(|window, cx| {
        let drag = |position| {
            MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                modifiers: held,
            }
            .to_platform_input()
        };
        window.pointer_down(cell.center(), MouseButton::Left, cx);
        window.dispatch_event(drag(end.center()), cx);
        window.pointer_up(end.center(), MouseButton::Left, cx);
    });
    assert_eq!(*ui.handed.borrow(), [], "a drag selects");
    ui.click_terminal(cell.center(), ClickOptions::new().with_modifiers(held));
    assert_eq!(
        *ui.handed.borrow(),
        [Handed::Page("https://real.dev/".to_owned())]
    );
}

/// A terminal whose machine's connection drops keeps its last screen and
/// the lines above it, to scroll and copy but not to type in, also when
/// Restart is pressed too soon. Once the machine is back, Restart, which Tab
/// reaches, starts a shell that has the keyboard.
#[test]
fn a_dropped_link_keeps_the_terminals_last_screen() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let home = dir.path().join("home");
    let remote = FakeDaemon::start(Script::default());
    remote.set_shell(&TEST_SHELL);
    reconnect::install_rho(&home, &remote);
    remote.save_session("build", &home, "build");
    keep(&remote, &["build"]);
    let sshd = FakeSshd::start(&home);
    let mut settings = Settings::default();
    settings.machines = vec![RemoteMachine::new("box")];
    let local = FakeDaemon::start(Script::default());
    let mut ui = Harness::open_with(
        "terminal-dropped",
        local.target(),
        Some(local),
        Machines {
            settings,
            remote_ssh: vec![("box".to_owned(), sshd.target())],
            ..Machines::default()
        },
    );
    ui.wait_until("box's session", |window, _, _| {
        is_visible(window, "session-box-build")
    });
    ui.click("session-box-build");
    ui.wait_for_session("the replayed history", |session| !session.is_replaying());
    ui.toggle_panel_key();
    ui.click("open-surface-terminal");
    ui.wait_for_shell();
    ui.click("terminal");
    // It takes the mouse, which would keep a drag from selecting.
    ui.run_in_terminal(r"seq 100; printf '\033[?1000hbuild failed\n'");
    ui.wait_for_prompt_after("build failed");

    sshd.unreachable();
    sshd.cut();
    ui.wait_until("the shell stopped", |window, _, _| {
        is_visible(window, "terminal-stopped")
    });
    shots(&mut ui, "stopped");
    let screen = ui.terminal_lines();
    assert!(screen.iter().any(|line| line == "build failed"));
    ui.press_in_terminal("x");
    assert_eq!(ui.terminal_lines(), screen, "it takes no typing");
    let (_, first) = ui.terminal_cell("build failed", 0);
    let (_, last) = ui.terminal_cell("build failed", 4);
    let (from, to) = (first.left_center(), last.right_center());
    ui.act(|window, cx| {
        window.drag(from + point(px(1.), px(0.)), to - point(px(1.), px(0.)), cx);
    });
    assert_eq!(ui.copy_from_terminal().as_deref(), Some("build"));
    let there = MachineId::remote("box");
    ui.wait_until("the machine gone", |_, cx, app| {
        app.machine_status(&there, cx) == Some(MachineStatus::Connecting)
    });
    ui.click("terminal-restart");
    ui.wait_until("nothing to restart it on yet", |window, _, _| {
        is_visible(window, "terminal-stopped")
    });
    assert_eq!(ui.terminal_lines(), screen);
    ui.click("terminal");
    ui.press_in_terminal("shift-pageup");
    assert!(ui.terminal_numbers()[0] < 70, "the lines above are kept");

    sshd.reachable();
    ui.poll(
        WAIT,
        "the machine back",
        |ui| {
            ui.cx.advance_clock(REDIAL_WAIT);
            ui.frame();
            let app = ui.app.clone();
            ui.cx.update(|cx| {
                matches!(
                    app.read(cx).machine_status(&there, cx),
                    Some(MachineStatus::Ready { .. })
                )
            })
        },
        Harness::labels_seen,
    );
    ui.press_in_terminal("tab");
    ui.shot("restart-focused");
    ui.press_in_terminal("enter");
    ui.wait_for_shell();
    ui.act(|window, cx| {
        assert!(!is_visible(window, "terminal-stopped"));
        window.press("y", cx);
    });
    ui.wait_for_terminal("what is typed next", |lines| {
        lines.iter().any(|line| line == "$ y")
    });
}
