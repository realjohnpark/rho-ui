//! A daemon that refuses to list its sessions or their jobs, its
//! connection up: the sidebar says each list is stale until it answers. And
//! one slow to list them while its jobs change. And lists another client
//! changed.

use std::{path::Path, time::Duration};

use gpui_kit::{
    test::{TestQueryExt as _, TestWindowExt as _},
    WindowVisibility,
};

use rho_ui_core::{
    fake_daemon::{Answers, FakeDaemon, Pose, Script, Started},
    JobFeed, NewSessionMark,
};

use super::{
    advance_until, bounds, click_label, is_visible, keep, menu_labels, restore, Harness, Machines,
};
use crate::{app::RELIST, machines::SessionKey};

/// Whether element `id` is in sight.
fn shows(ui: &mut Harness, id: &'static str) -> bool {
    ui.cx
        .update_window(ui.window, |_, window, _| is_visible(window, id))
        .expect("window is open")
}

/// Lists the daemon goes on refusing each show why in the sidebar's footer,
/// the connection staying up, and the warnings clear once it answers. The
/// job feed asks again every [`JobFeed::POLL`]; the sessions are listed
/// again as the jobs change.
#[test]
fn refused_lists_show_stale_until_the_daemon_answers() {
    let script = Script {
        failed_session_lists: usize::MAX,
        failed_job_reads: 1,
        ..Script::default()
    };
    let mut ui = Harness::start("stale-lists", script);
    ui.wait_until("the jobs shown stale", |window, _, _| {
        is_visible(window, "jobs-error-local")
    });
    advance_until(&mut ui, JobFeed::POLL, "the sessions shown stale", |ui| {
        shows(ui, "sessions-error-local")
    });
    ui.shot("stale");

    ui.fake().fail_session_lists(0);
    ui.fake().start_session("s1", "next", "Next", Started::Idle);
    advance_until(&mut ui, JobFeed::POLL, "both lists current", |ui| {
        ui.cx
            .update_window(ui.window, |_, window, _| {
                !is_visible(window, "sessions-error-local")
                    && !is_visible(window, "jobs-error-local")
                    && is_visible(window, "session-local-s1")
            })
            .expect("window is open")
    });
    assert_eq!(ui.fake().hellos(), 1, "the connection stayed up");
    ui.shot("current");
}

/// A session list refused once is read again without a word: at launch the
/// last session still reopens, and later the rows stay as they are.
#[test]
fn a_session_list_refused_once_is_read_again_quietly() {
    let (local, remote) = (restore::machine(), restore::machine());
    let state = restore::saved(&local, &remote);
    remote.fail_session_lists(1);
    let mut ui = restore::launch(&local, &remote, &state);
    advance_until(&mut ui, JobFeed::POLL, "the last session reopened", |ui| {
        assert!(!shows(ui, "sessions-error-box"), "no error");
        let app = ui.app.clone();
        ui.cx.update(|cx| app.read(cx).active_session().is_some())
    });

    remote.fail_session_lists(1);
    remote.save_session("later", Path::new("/w/later"), "Later");
    // Its job has the sessions listed again.
    remote.start_session("old", "child", "Child", Started::Idle);
    advance_until(&mut ui, JobFeed::POLL, "the list read again", |ui| {
        assert!(!shows(ui, "sessions-error-box"), "no error");
        assert!(shows(ui, "session-box-old"), "the row stays");
        let app = ui.app.clone();
        ui.cx.update(|cx| {
            let listed = app.read(cx).listed_sessions(cx);
            listed.iter().any(|(key, _)| key.id.as_str() == "later")
        })
    });
}

/// A list read page by page lands though the jobs change before every
/// page: a lead at rest, which only that list has, holds the workers its
/// orchestrator started, rather than each standing on its own, and until
/// it lands they wait for it out of sight, but for one that asks for an
/// approval. A change the read came too late for shows once it is read
/// again.
#[test]
fn a_list_lands_while_the_jobs_keep_changing() {
    let daemon = FakeDaemon::start(Script::default());
    daemon.save_lead("lead", Path::new("/w/lead"), "Ship the parser", &[]);
    daemon.start_session("lead", "orch", "Parser", Started::Idle);
    daemon.save_session("plain", Path::new("/w/plain"), "Plain");
    let workers: Vec<String> = (1..=6).map(|n| format!("w{n}")).collect();
    for worker in &workers {
        daemon.start_session("orch", worker, worker, Started::Idle);
    }
    keep(&daemon, &["lead", "plain"]);
    daemon.hold(Answers::SessionLists);
    let mut ui = Harness::open_with(
        "busy-lists",
        daemon.target(),
        Some(daemon),
        Machines::default(),
    );
    ui.wait_until("the jobs followed", |window, _, _| {
        is_visible(window, "new-session")
    });

    // Each round a worker's turn starts or ends, then one page is answered.
    let listed = |ui: &mut Harness| ui.label("session-local-lead").is_some();
    let mut title = String::new();
    let turns = workers.iter().flat_map(|id| [(id, true), (id, false)]);
    for (worker, starts) in turns {
        advance_until(&mut ui, JobFeed::POLL, "a page asked", |ui| {
            ui.fake().waiting(Answers::SessionLists) > 0
        });
        title = format!("Plain, {worker} working: {starts}");
        ui.fake().retitle("plain", &title);
        // The first worker asks for an approval, which never waits.
        let asks = starts && worker == "w1";
        if asks {
            ui.fake().pose(worker, Pose::Approval("cargo test"));
        } else if starts {
            ui.fake().pose(worker, Pose::Working);
        } else {
            ui.fake().finish(worker);
        }
        let work = if starts {
            Started::Working
        } else {
            Started::Idle
        };
        wait_for_work(&mut ui, worker, work);
        if !listed(&mut ui) {
            // The job of its orchestrator, at rest, says who started that.
            let head = "session-local-orch";
            if asks {
                assert!(ui.label(head).is_some(), "{worker} asks, so shows");
            } else {
                assert_eq!(ui.label(head), None, "{worker} waits for its lead");
            }
            let own = format!("session-local-{worker}");
            assert_eq!(ui.label(own), None, "{worker} is under its orchestrator");
        }
        let asked = ui.fake().detailed_lists();
        ui.fake().release(Answers::SessionLists);
        ui.fake().hold(Answers::SessionLists);
        advance_until(&mut ui, JobFeed::POLL, "the next page asked", |ui| {
            ui.fake().detailed_lists() > asked
        });
        if listed(&mut ui) {
            break;
        }
    }
    ui.shot("busy");
    assert!(
        listed(&mut ui),
        "the list landed while workers' turns came and went"
    );
    assert_eq!(ui.label("session-local-w1"), None, "under its lead");

    ui.fake().release(Answers::SessionLists);
    ui.wait_for_label("session-local-plain", &title);
}

/// The app on `daemon`, whose sessions `ids` are kept.
fn open(name: &'static str, daemon: FakeDaemon, ids: &[&str]) -> Harness {
    keep(&daemon, ids);
    Harness::open_with(name, daemon.target(), Some(daemon), Machines::default())
}

/// Waits for the app to hear that session `id` is at work, or at rest.
fn wait_for_work(ui: &mut Harness, id: &str, work: Started) {
    let key = SessionKey::local(id);
    advance_until(ui, JobFeed::POLL, "the session's work", |ui| {
        let app = ui.app.clone();
        ui.cx.update(|cx| app.read(cx).listed_busy(&key, cx)) == (work == Started::Working)
    });
}

/// Has the app read the list again, as when the user comes back to it.
fn come_back(ui: &mut Harness) {
    let app = ui.app.clone();
    ui.act(|_, cx| {
        app.update(cx, |app, cx| {
            app.set_visibility(WindowVisibility::Visible, cx);
        });
    });
}

/// A lead at work, whose job doesn't say it is one, first shows once the
/// list has it, among the leads. A session that asks for an approval shows
/// at once.
#[test]
fn a_lead_at_work_first_shows_among_the_leads() {
    let daemon = FakeDaemon::start(Script::default());
    daemon.save_lead("lead", Path::new("/w/lead"), "Ship the parser", &[]);
    daemon.save_session("plain", Path::new("/w/plain"), "Fix the docs");
    daemon.pose("lead", Pose::Working);
    daemon.pose("plain", Pose::Approval("cargo test"));
    daemon.hold(Answers::SessionLists);
    let mut ui = open("lead-first-shows", daemon, &["lead", "plain"]);
    wait_for_work(&mut ui, "lead", Started::Working);
    ui.shot("held");
    assert_eq!(
        ui.label("session-local-lead"),
        None,
        "its place isn't known"
    );
    assert!(ui.label("session-local-plain").is_some(), "it asks");

    ui.fake().release(Answers::SessionLists);
    ui.wait_until("the lead", |window, _, _| {
        is_visible(window, "session-local-lead")
    });
    ui.shot("listed");
    assert!(is_above(
        &mut ui,
        "session-local-lead",
        "session-local-plain"
    ));
}

/// Connecting reads the list once, whether the jobs come before it or
/// after: that the app hears of them for the first time is no change.
#[test]
fn a_connection_reads_the_list_once() {
    for held in [Answers::SessionLists, Answers::JobLists] {
        let daemon = FakeDaemon::start(Script::default());
        for id in ["busy", "plain"] {
            daemon.save_session(id, Path::new("/w/plain"), id);
        }
        daemon.pose("busy", Pose::Working);
        daemon.hold(held);
        let mut ui = open("one-read", daemon, &["busy", "plain"]);
        if held == Answers::SessionLists {
            wait_for_work(&mut ui, "busy", Started::Working);
        } else {
            ui.wait_until("the list", |window, _, _| {
                is_visible(window, "session-local-plain")
            });
        }
        ui.fake().release(held);
        wait_for_work(&mut ui, "busy", Started::Working);
        ui.wait_until("the list read", |window, _, app| {
            is_visible(window, "session-local-plain") && !app.reads_sessions()
        });
        let connecting = ui.fake().detailed_lists();
        come_back(&mut ui);
        ui.wait_until("another read", |_, _, app| !app.reads_sessions());
        let one = ui.fake().detailed_lists() - connecting;
        assert_eq!(connecting, one, "{held:?} held: the pages of one read");
    }
}

/// A change made here while the list is read leaves the read going: it
/// lands with the change laid over it, and another read follows once the
/// daemon has the change.
#[test]
fn a_list_under_way_outlasts_a_change_made_here() {
    let mut ui = at_rest("change-while-read");
    ui.fake().retitle("newest", "Renamed elsewhere");
    ui.fake().hold(Answers::SessionLists);
    come_back(&mut ui);
    ui.wait_for_daemon("the list asked for", |fake| {
        fake.waiting(Answers::SessionLists) == 1
    });

    ui.fake().hold(Answers::SessionChanges);
    ui.act(|window, cx| window.right_click("session-local-older", cx));
    click_label(&mut ui, "Pin");
    ui.wait_for_daemon("the pin asked for", |fake| {
        fake.waiting(Answers::SessionChanges) == 1
    });
    ui.fake().release(Answers::SessionLists);
    ui.wait_for_label("session-local-newest", "Renamed elsewhere");
    let pinned = |ui: &mut Harness| is_above(ui, "session-local-older", "session-local-newest");
    assert!(pinned(&mut ui), "the list says it isn't");

    ui.fake().retitle("newest", "Listed after");
    ui.fake().release(Answers::SessionChanges);
    ui.wait_for_label("session-local-newest", "Listed after");
    assert!(pinned(&mut ui));
}

/// A list that took over a minute to come is read again within minutes, not
/// hours.
#[test]
fn a_slow_list_is_read_again_within_minutes() {
    let mut ui = at_rest("slow-list");
    ui.fake().hold(Answers::SessionLists);
    come_back(&mut ui);
    ui.wait_for_daemon("the list asked for", |fake| {
        fake.waiting(Answers::SessionLists) == 1
    });
    ui.cx.advance_clock(Duration::from_secs(71));
    ui.fake().release(Answers::SessionLists);
    ui.wait_until("the slow list", |_, _, app| !app.reads_sessions());

    ui.fake().retitle("older", "Renamed elsewhere");
    for _ in 0..11 {
        ui.cx.advance_clock(RELIST);
        ui.frame();
    }
    ui.wait_for_label("session-local-older", "Renamed elsewhere");
}

/// A session started and done while a list was read, which that list
/// lacks, keeps its row until one asked for since.
#[test]
fn a_child_started_while_the_list_is_read_keeps_its_row() {
    let daemon = FakeDaemon::start(Script::default());
    daemon.save_lead("lead", Path::new("/w/lead"), "Ship the parser", &[]);
    let mut ui = open("child-while-read", daemon, &["lead"]);
    ui.wait_until("the lead", |window, _, app| {
        is_visible(window, "session-local-lead") && !app.reads_sessions()
    });
    ui.fake().retitle("lead", "Listed");
    // Past the read's last request, the first page's again: no answer of
    // it has what is saved from then on.
    let first = ui.fake().detailed_lists();
    come_back(&mut ui);
    ui.wait_until("the pages of one read", |_, _, app| !app.reads_sessions());
    let pages = ui.fake().detailed_lists() - first;
    ui.fake().retitle("lead", "Listed again");
    ui.fake().hold(Answers::SessionLists);
    let asked = ui.fake().detailed_lists();
    come_back(&mut ui);
    for page in 1..=pages {
        ui.wait_for_daemon("a page asked for", |fake| {
            fake.detailed_lists() == asked + page
        });
        if page < pages {
            ui.fake().release(Answers::SessionLists);
            ui.fake().hold(Answers::SessionLists);
        }
    }
    ui.fake()
        .start_session("lead", "worker", "Write the lexer", Started::Working);
    wait_for_work(&mut ui, "worker", Started::Working);

    let app = ui.app.clone();
    let has_worker = |ui: &mut Harness| {
        ui.cx.update(|cx| {
            let rows = app.read(cx).listed_sessions(cx);
            rows.iter()
                .any(|(id, _)| *id == SessionKey::local("worker"))
        })
    };
    ui.fake().finish("worker");
    wait_for_work(&mut ui, "worker", Started::Idle);
    assert!(has_worker(&mut ui), "its turn ended");
    ui.fake().release(Answers::SessionLists);
    ui.fake().hold(Answers::SessionLists);
    ui.wait_for_label("session-local-lead", "Listed again");
    assert!(has_worker(&mut ui), "that list was asked for before");
    ui.fake().release(Answers::SessionLists);
    ui.wait_until("the next list", |_, _, app| !app.reads_sessions());
    assert!(has_worker(&mut ui));
}

/// Three saved sessions, newest first, none with work under way, and their
/// jobs listed once: no change of the jobs has the app read them again.
fn at_rest(name: &'static str) -> Harness {
    let daemon = FakeDaemon::start(Script::default());
    for id in ["oldest", "older", "newest"] {
        daemon.save_session(id, Path::new("/w/plain"), id);
    }
    keep(&daemon, &["oldest", "older", "newest"]);
    let mut ui = Harness::open_with(name, daemon.target(), Some(daemon), Machines::default());
    ui.wait_until("the saved sessions", |window, _, _| {
        is_visible(window, "session-local-newest") && is_visible(window, "session-local-oldest")
    });
    ui.wait_until("the first lists read", |_, _, app| !app.reads_sessions());
    ui
}

fn is_above(ui: &mut Harness, top: &'static str, below: &'static str) -> bool {
    ui.cx
        .update_window(ui.window, |_, window, _| {
            bounds(window, top)
                .zip(bounds(window, below))
                .is_some_and(|(top, below)| top.origin.y < below.origin.y)
        })
        .expect("window is open")
}

/// A window that can't be seen asks for nothing while no work changes, and
/// reads the list once it can. What another client renamed and pinned then
/// shows with nothing done here.
#[test]
fn a_change_made_elsewhere_shows_in_a_window_left_alone() {
    let mut ui = at_rest("changed-elsewhere");
    let app = ui.app.clone();
    let reads = |ui: &mut Harness| ui.cx.update(|cx| app.read(cx).reads_sessions());
    let see = |ui: &mut Harness, visibility| {
        ui.act(|_, cx| app.update(cx, |app, cx| app.set_visibility(visibility, cx)));
    };
    see(&mut ui, WindowVisibility::Hidden);
    ui.fake().retitle("older", "Renamed meanwhile");
    for _ in 0..5 {
        ui.cx.advance_clock(RELIST);
        assert!(!reads(&mut ui), "out of sight");
    }
    see(&mut ui, WindowVisibility::Visible);
    ui.wait_for_label("session-local-older", "Renamed meanwhile");

    ui.fake().retitle("oldest", "Renamed elsewhere");
    ui.fake().set_mark("oldest", &NewSessionMark::Pinned);
    advance_until(&mut ui, RELIST, "the rename and the pin", |ui| {
        ui.label("session-local-oldest").as_deref() == Some("Renamed elsewhere")
            && is_above(ui, "session-local-oldest", "session-local-newest")
    });
}

/// A window that can't be seen still reads the list as work changes: a
/// session another client began meanwhile notifies as its turn ends, which
/// it does only once listed.
#[test]
fn a_session_begun_while_out_of_sight_notifies() {
    let mut ui = at_rest("begun-out-of-sight");
    ui.blur();
    let app = ui.app.clone();
    ui.act(|_, cx| {
        app.update(cx, |app, cx| {
            app.set_visibility(WindowVisibility::Hidden, cx);
        });
    });
    // Coming to the front to lose the focus has the list read too.
    ui.wait_until("no list being read", |_, _, app| !app.reads_sessions());
    ui.fake()
        .save_session("begun", Path::new("/w/plain"), "Begun elsewhere");
    ui.fake().pose("begun", Pose::Working);
    advance_until(&mut ui, JobFeed::POLL, "its turn", |ui| {
        ui.label("session-local-begun-busy").is_some()
    });
    ui.fake().finish("begun");
    advance_until(&mut ui, JobFeed::POLL, "its notification", |ui| {
        let posted = ui.notifications.borrow();
        posted.iter().any(|told| told.tag == "session-local-begun")
    });
}

/// A mark being saved holds back every read of the list, which would show
/// the session without it: the row stays where the user put it.
#[test]
fn a_list_read_waits_for_the_mark_being_saved() {
    let mut ui = at_rest("mark-saving");
    ui.fake().hold(Answers::SessionChanges);
    ui.act(|window, cx| window.right_click("session-local-older", cx));
    click_label(&mut ui, "Pin");
    ui.wait_for_daemon("the pin asked for", |fake| {
        fake.waiting(Answers::SessionChanges) == 1
    });

    // Each of these has the app read the list: work that starts, the
    // window coming to the front, and time.
    let asked = ui.fake().detailed_lists();
    ui.fake().pose("oldest", Pose::Working);
    advance_until(&mut ui, JobFeed::POLL, "the work", |ui| {
        ui.label("session-local-oldest-busy").is_some()
    });
    let app = ui.app.clone();
    ui.act(|_, cx| {
        app.update(cx, |app, cx| {
            app.set_visibility(WindowVisibility::Visible, cx);
        });
    });
    ui.cx.advance_clock(RELIST);
    ui.frame();
    assert_eq!(ui.fake().detailed_lists(), asked, "no list read meanwhile");
    assert!(is_above(
        &mut ui,
        "session-local-older",
        "session-local-newest"
    ));

    ui.fake().retitle("newest", "Listed after");
    ui.fake().release(Answers::SessionChanges);
    ui.wait_for_label("session-local-newest", "Listed after");
    assert!(is_above(
        &mut ui,
        "session-local-older",
        "session-local-newest"
    ));
}

/// A list read again while a new title is typed changes the rows around
/// it, and leaves the title being typed alone.
#[test]
fn a_rename_being_typed_outlasts_a_list_read_again() {
    let mut ui = at_rest("rename-typed");
    ui.act(|window, cx| window.right_click("session-local-older", cx));
    click_label(&mut ui, "Rename…");
    ui.act(|window, cx| window.input("Half of ", cx));
    ui.fake().retitle("older", "Another's title");
    ui.fake().retitle("oldest", "Renamed elsewhere");
    ui.fake().set_mark("oldest", &NewSessionMark::Pinned);
    advance_until(&mut ui, RELIST, "the list read again", |ui| {
        ui.label("session-local-oldest").as_deref() == Some("Renamed elsewhere")
    });
    ui.act(|window, cx| {
        window.input("a title", cx);
        window.press("enter", cx);
    });
    ui.wait_for_daemon("the whole title saved", |fake| {
        fake.title("older").as_deref() == Some("Half of a title")
    });
}

/// A rename an open session heard while a list without it was being read,
/// and whose undoing nothing here followed, goes with the next list, though
/// that says what the last one did.
#[test]
fn a_rename_undone_unheard_goes_with_the_next_list() {
    let mut ui = at_rest("rename-undone");
    ui.click("session-local-oldest");
    ui.wait_for_daemon("the session open", |fake| fake.followers("oldest") == 1);
    // Else the hold may catch a read's last page, which no other follows.
    ui.wait_until("no list being read", |_, _, app| !app.reads_sessions());
    ui.fake().hold(Answers::SessionLists);
    advance_until(&mut ui, RELIST, "a list asked for", |ui| {
        ui.fake().waiting(Answers::SessionLists) > 0
    });
    // On to the second page, which has the session: the first is read twice.
    let asked = ui.fake().detailed_lists();
    ui.fake().release(Answers::SessionLists);
    ui.fake().hold(Answers::SessionLists);
    ui.wait_for_daemon("its page asked for", |fake| fake.detailed_lists() > asked);
    ui.fake().retitle("oldest", "Renamed elsewhere");
    ui.wait_for_label("session-local-oldest", "Renamed elsewhere");
    ui.fake().release(Answers::SessionLists);
    ui.wait_until("that list read", |_, _, app| !app.reads_sessions());

    ui.click("new-session");
    ui.wait_for_daemon("it let go", |fake| fake.followers("oldest") == 0);
    ui.fake().retitle("oldest", "oldest");
    advance_until(&mut ui, RELIST, "the title it had", |ui| {
        ui.label("session-local-oldest").as_deref() == Some("oldest")
    });
}

/// A row's menu stays where it opened as a list read again moves the row
/// from under it, and still acts on that row's session.
#[test]
fn a_rows_menu_stays_as_its_row_moves() {
    let mut ui = at_rest("menu-stays");
    ui.act(|window, cx| window.right_click("session-local-older", cx));
    let place = |ui: &mut Harness| {
        ui.cx
            .update_window(ui.window, |_, window, _| {
                let item = window.try_find_by_label("Rename…")?;
                Some(item.bounds())
            })
            .expect("window is open")
    };
    let opened = place(&mut ui).expect("the menu");
    let row = ui.bounds_of("session-local-older");
    ui.fake().set_mark("oldest", &NewSessionMark::Pinned);
    advance_until(&mut ui, RELIST, "another row above", |ui| {
        is_above(ui, "session-local-oldest", "session-local-older")
    });
    assert_ne!(ui.bounds_of("session-local-older"), row, "it moved");
    ui.shot("moved");
    assert_eq!(place(&mut ui), Some(opened), "the menu didn't");

    click_label(&mut ui, "Rename…");
    ui.act(|window, cx| {
        window.input("The one asked for", cx);
        window.press("enter", cx);
    });
    ui.wait_for_daemon("its title saved", |fake| {
        fake.title("older").as_deref() == Some("The one asked for")
    });
}

/// A row's menu closes once its session leaves the list, or the sidebar
/// collapses, and the keyboard is back where it was.
#[test]
fn a_rows_menu_closes_as_its_session_leaves() {
    let mut ui = at_rest("menu-closes");
    ui.click("session-local-newest");
    ui.wait_for_session("the session", |session| session.id().as_str() == "newest");
    ui.act(|window, cx| window.right_click("session-local-older", cx));
    ui.act(|window, _| assert!(!menu_labels(window).is_empty(), "the menu"));
    ui.fake().set_mark("older", &NewSessionMark::Done);
    advance_until(&mut ui, RELIST, "the session settled", |ui| {
        !shows(ui, "session-local-older")
    });
    ui.frame();
    ui.act(|window, cx| {
        assert!(menu_labels(window).is_empty(), "no menu");
        window.input("typed", cx);
    });

    ui.act(|window, cx| window.right_click("session-local-oldest", cx));
    ui.act(|window, _| assert!(!menu_labels(window).is_empty(), "the menu"));
    ui.act(|window, cx| window.press("secondary-b", cx));
    ui.settle();
    ui.act(|window, cx| {
        assert!(menu_labels(window).is_empty(), "no menu over the rail");
        window.input(" on", cx);
    });
    assert_eq!(ui.composer_text(), "typed on");
}
