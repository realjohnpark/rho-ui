//! TEMPORARY PROBE, never merged.
#![allow(clippy::all, clippy::pedantic, warnings)]
use super::*;

const PROBE_MODELS: usize = 60;

fn probe_models() -> Vec<(String, String)> {
    let mut models = vec![
        ("small".to_owned(), "Small".to_owned()),
        ("large".to_owned(), "Large".to_owned()),
    ];
    for i in 0..PROBE_MODELS {
        models.push((format!("m{i}"), format!("Mistral Large {i}")));
    }
    models
}

fn set_probe_models(fake: &FakeDaemon, extra: Option<&str>) {
    let mut models = probe_models();
    if let Some(extra) = extra {
        models.push((extra.to_owned(), extra.to_owned()));
    }
    let models: Vec<(&str, &str)> = models
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    fake.set_models(&models);
}

#[test]
fn probe_headless() {
    for (name, chrome, percent, tall) in [
        ("probe-linux-winchrome", true, 100, false),
        ("probe-linux-winchrome-tall", true, 100, true),
        ("probe-linux-winchrome125-tall", true, 125, true),
    ] {
        let mut ui = Harness::start(name, Script::default());
        if tall {
            ui.act(|window, cx| {
                window.resize(size(px(1500.), px(1000.)));
                window.bounds_changed(cx);
            });
        }
        set_probe_models(ui.fake(), None);
        if chrome {
            ui.cx.update(|cx| {
                let chrome = Chrome::windows(cx);
                cx.set_global(chrome);
            });
        }
        set_ui_scale(&mut ui, percent);
        open_settings(&mut ui);
        open_settings_page(&mut ui, "Rho");
        for picker in ["setting-model", "setting-general.title_model"] {
            ui.click(picker);
            ui.settle();
            ui.save_shot(&format!("{picker}-open"));
            set_probe_models(ui.fake(), Some("added"));
            ui.settle();
            ui.save_shot(&format!("{picker}-refreshed"));
            ui.act(|window, cx| window.press("escape", cx));
            ui.settle();
        }
    }
}

#[cfg(windows)]
mod real {
    use super::*;
    use gpui_kit::AsyncApp;

    fn out() -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-shots");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn sleep(ms: u64, cx: &mut AsyncApp) {
        let timer = cx.update(|cx| cx.background_executor().timer(Duration::from_millis(ms)));
        timer.await;
    }

    async fn shot(name: &str, handle: AnyWindowHandle, cx: &mut AsyncApp) {
        // The frame the platform's own loop last drew, not one made for the shot.
        let image = cx
            .update_window(handle, |_, window, _| {
                eprintln!("shot scale {} viewport {:?}", window.scale_factor(), window.viewport_size());
                window.render_to_image()
            })
            .unwrap();
        match image {
            Ok(image) => image.save(out().join(format!("d3d-{name}.png"))).unwrap(),
            Err(error) => eprintln!("PROBE no image {name}: {error:#}"),
        }
        // What the desktop shows.
        let path = out().join(format!("desktop-{name}.png"));
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $i.Save('{}')",
            path.display()
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status();
        eprintln!("PROBE shot {name}: desktop {status:?}");
    }

    async fn wait(
        what: &str,
        handle: AnyWindowHandle,
        cx: &mut AsyncApp,
        ready: impl Fn(&Window) -> bool,
    ) {
        for _ in 0..600 {
            if cx.update_window(handle, |_, window, _| ready(window)).unwrap() {
                return;
            }
            sleep(20, cx).await;
        }
        shot("timeout", handle, cx).await;
        eprintln!("PROBE timed out: {what}");
        std::process::exit(3);
    }

    async fn click(id: &'static str, handle: AnyWindowHandle, cx: &mut AsyncApp) {
        wait(id, handle, cx, |window| is_usable(window, id)).await;
        cx.update_window(handle, |_, window, cx| window.click(id, cx)).unwrap();
    }

    #[test]
    fn probe_d3d() {
        let fake = FakeDaemon::start(Script::default());
        keep(&fake, &["s1", "old"]);
        set_probe_models(&fake, None);
        fake.set_rho_home(Path::new("/nonexistent/rho"));
        fake.set_shell(&TEST_SHELL);
        let target = fake.target();
        let state = StateDb::in_memory();
        let app = gpui_kit::application().with_assets(crate::Assets::new(""));
        app.run(move |cx| {
            crate::init(cx, &state);
            cx.set_global(crate::desktop::Desktop::Kept {
                handed: Rc::default(),
                cache: std::env::temp_dir(),
            });
            let mut settings = Settings::default();
            settings.local_cli.set(ForgeCli::Gh, "/nonexistent/gh".to_owned());
            "/nonexistent/clones".clone_into(&mut settings.local_clone_folder);
            settings.appearance = Appearance::Dark;
            settings.apply(cx);
            let keychain = Keychain::memory();
            let launch = LaunchConfig {
                plain: false,
                dir: LaunchDir::Given(std::env::temp_dir()),
                local: Targets { daemon: target.clone(), rho: None },
                remote: fake_remote(keychain.clone(), HeartbeatClock::default(), vec![], vec![], None),
                keychain,
                notifier: Notifier::Kept(Rc::default()),
            };
            let sidebar = SidebarState::load(&state);
            let options = crate::window_options(cx);
            let db = state.clone();
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| RhoApp::new(launch, sidebar, Projects::default(), db, window, cx))
            });
            cx.spawn(async move |cx| {
                let (handle, _app) = opening.await.unwrap();
                cx.update(|cx| cx.activate(true));
                cx.update_window(handle, |_, window, _| eprintln!("PROBE gpu {:?}", window.gpu_specs())).unwrap();
                click("open-settings", handle, cx).await;
                wait("settings", handle, cx, |w| is_visible(w, "setting-ui-font")).await;
                sleep(1000, cx).await;
                shot("settings", handle, cx).await;
                // A plain Select on the first page.
                click("setting-ui-font", handle, cx).await;
                sleep(1000, cx).await;
                shot("font-open", handle, cx).await;
                cx.update_window(handle, |_, w, cx| w.press("escape", cx)).unwrap();
                sleep(500, cx).await;
                let row = |window: &Window| {
                    window.find_all_by_label("Rho").into_iter()
                        .find(|e| e.path().contains(&ElementId::from("sidebar-item")))
                        .map(|r| r.bounds().center())
                };
                wait("rho page", handle, cx, |w| row(w).is_some()).await;
                cx.update_window(handle, |_, w, cx| {
                    let at = row(w).unwrap();
                    w.pointer_down(at, MouseButton::Left, cx);
                    w.pointer_up(at, MouseButton::Left, cx);
                }).unwrap();
                sleep(1000, cx).await;
                shot("rho-page", handle, cx).await;
                for (percent, tall) in [(100u16, false), (125, false), (100, true), (125, true)] {
                    if tall {
                        cx.update_window(handle, |_, w, _| w.resize(size(px(1500.), px(1000.)))).unwrap();
                        sleep(500, cx).await;
                    }
                    let tag = format!("{percent}{}", if tall { "-tall" } else { "" });
                    cx.update(|cx| {
                        let mut settings = cx.global::<Settings>().clone();
                        settings.ui_scale = UiScale::from_percent(percent).unwrap();
                        settings.apply(cx);
                    });
                    sleep(500, cx).await;
                    for picker in ["setting-model", "setting-general.title_model"] {
                        click(picker, handle, cx).await;
                        sleep(1000, cx).await;
                        shot(&format!("{picker}-{tag}-open"), handle, cx).await;
                        set_probe_models(&fake, Some(&format!("added{tag}")));
                        sleep(1000, cx).await;
                        shot(&format!("{picker}-{tag}-refreshed"), handle, cx).await;
                        if tag == "100" {
                            // Does typing and Enter pick, whatever is drawn?
                            cx.update_window(handle, |_, w, cx| w.input("Large 4", cx)).unwrap();
                            sleep(500, cx).await;
                            shot(&format!("{picker}-typed"), handle, cx).await;
                            cx.update_window(handle, |_, w, cx| w.press("enter", cx)).unwrap();
                            sleep(500, cx).await;
                            let value = cx.update_window(handle, |_, w, _| w.find(picker).value().map(str::to_owned)).unwrap();
                            eprintln!("PROBE typed 'Large 4' + Enter in {picker}: {value:?}");
                        } else {
                            cx.update_window(handle, |_, w, cx| w.press("escape", cx)).unwrap();
                        }
                        sleep(500, cx).await;
                    }
                }
                eprintln!("PROBE done");
                std::process::exit(0);
            })
            .detach();
        });
    }
}
