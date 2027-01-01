//! Open a single file/folder or a native OS picker; no writes to source documents.
mod view;
use gpui::{App, AppContext};
use std::path::PathBuf;
fn main() {
    let mut headless = false;
    let mut path = None;
    let mut capture = false;
    for arg in std::env::args_os().skip(1) {
        if arg == "--help" || arg == "-h" {
            println!(
                "bd-viewer [FILE|FOLDER] | --capture NEW.png\nRead-only image and PDF viewer. Arrow keys browse; PgUp/PgDn change PDF pages; +/- zoom, F fit, R rotate view."
            );
            return;
        }
        if arg == "--capture" {
            if capture || path.is_some() {
                eprintln!("Specify --capture NEW.png");
                std::process::exit(2);
            }
            capture = true;
            continue;
        }
        if arg == "--headless-check" {
            headless = true;
            continue;
        }
        if path.replace(PathBuf::from(arg)).is_some() {
            eprintln!("Usage: bd-viewer [FILE|FOLDER] | --capture NEW.png");
            std::process::exit(2)
        }
    }
    if capture {
        if headless {
            eprintln!("Capture is never part of headless-check");
            std::process::exit(2);
        }
        let Some(path) = path.as_ref() else {
            eprintln!("Specify --capture NEW.png");
            std::process::exit(2);
        };
        if let Err(error) = bd_viewer::capture::capture_to(path) {
            eprintln!("Capture refused: {error}");
            std::process::exit(2);
        }
    }
    if headless && path.is_none() {
        eprintln!("--headless-check requires a synthetic file/folder");
        std::process::exit(2)
    }
    let app = if headless {
        gpui_platform::headless()
    } else {
        bd_gui::application()
    };
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let result = passed.clone();
    app.run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        bd_gui::start_theme_sync(cx, bd_gui::DesktopTheme::Dragon, None);
        let Ok(spec) = bd_gui::AppWindowSpec::standard("org.babydragon.viewer") else {
            cx.quit();
            return;
        };
        let mut options = spec.options(cx, None);
        #[cfg(target_os = "linux")]
        {
            options.window_background = gpui::WindowBackgroundAppearance::Transparent;
        }
        let opened = cx.open_window(options, move |window, cx| {
            window.set_window_title("Baby Dragon Viewer");
            cx.new(|cx| view::Viewer::new(path, window, cx))
        });
        cx.spawn(async move |cx| match opened.await {
            Ok(window) => {
                cx.update(|cx| cx.activate(true));
                if headless {
                    for _ in 0..320 {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(50))
                            .await;
                        let ready = cx
                            .update(|app| window.update(app, |v, _, _| v.ready()).unwrap_or(false));
                        if ready {
                            result.set(true);
                            break;
                        }
                    }
                    cx.update(|cx| cx.quit());
                }
            }
            Err(e) => {
                eprintln!("Cannot open Viewer: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    if headless && !passed.get() {
        eprintln!("Viewer smoke did not decode fixture");
        std::process::exit(1)
    }
    if headless {
        println!("PASS native headless viewer decoded and painted fixture")
    }
}
