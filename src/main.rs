// The same AppSpec drives the native window and the examples/hello headless CLI.
// No console behind the window on Windows, except for the renders of a debug build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use hush::{State, spec};
use rune::{
    App, AppHandle, CloseResponse, MenuItem, QuitResponse, Titlebar, Tray, TrayEvent, TrayIcon,
    TrayItem, TraySpec,
};
#[cfg(target_os = "macos")]
mod layers;
const ID: &str = if hush::PREVIEW {
    "xyz.srlgpta.hush.preview"
} else {
    "xyz.srlgpta.hush"
};
/// The setup file is Hush itself with the parts to install attached, and Windows calls Hush once more to
/// remove it. Returns at once when it was only started.
#[cfg(windows)]
fn setup() {
    use rune_update::win_install::{ProductSpec, WinFileAssoc, run_if_asked_with_product};
    let kind = |ext: &str| {
        WinFileAssoc::new(ext, "Hush.Markdown")
            .with_mime("text/markdown")
            .with_description("Markdown note")
            .with_role("Editor")
    };
    run_if_asked_with_product(
        || {
            Some(
                ProductSpec::new("Hush", ID, "hush.exe", env!("CARGO_PKG_VERSION"))
                    // No links of its own.
                    .with_scheme("")
                    .with_publisher("Saral Gupta")
                    .with_homepage("https://hush.srlgpta.xyz")
                    .with_file_types(vec![kind("md"), kind("markdown")]),
            )
        },
        // Notes and settings stay when Hush goes.
        || None,
    )
}
/// Notes named on the command line, as paths from the folder they were typed in.
fn named(args: &[std::ffi::OsString], cwd: Option<&std::path::Path>) -> Vec<std::path::PathBuf> {
    args.iter()
        .filter(|a| !a.to_string_lossy().starts_with("--") && !a.to_string_lossy().contains("://"))
        .map(|a| cwd.map_or_else(|| a.into(), |dir| dir.join(a)))
        .filter(|p| p.is_file())
        .collect()
}
fn main() {
    #[cfg(windows)]
    setup();
    let headless = rune::is_headless();
    if !headless {
        rune::set_app_id(ID);
        // A second launch only hands over what it was asked to open.
        if !cfg!(target_os = "macos") && !rune::single_instance(ID) {
            return;
        }
    }
    // Transparent so glass can show the desktop through the window. Solid themes fill it.
    let app = App::new(spec())
        .transparent(hush::see_through())
        .titlebar(Titlebar::new(44.).own_frame(true))
        .chrome(rune::Chrome {
            full_size_content: true,
            // Their middles, and so the bar's, are 22 points down.
            traffic_lights: Some((18., 15.)),
            drag_regions: true,
        })
        // Replaces the standard Close item: a tab closes first, then the window.
        .menu_item(
            MenuItem::new("Close", State::close)
                .menu("File")
                .key_equivalent("cmd+w".parse().unwrap()),
        )
        .on_open_files(State::open_files)
        .on_open_args(|s, launch, tx| {
            s.come_back();
            let files = named(launch.args(), launch.cwd());
            if !files.is_empty() {
                s.open_files(&files, tx)
            }
        })
        .on_close_request(|s, _| {
            if s.flush() {
                CloseResponse::Close
            } else {
                CloseResponse::Defer
            }
        })
        .on_quit_request(|s, _| {
            if s.flush() {
                QuitResponse::Quit
            } else {
                QuitResponse::Defer
            }
        })
        .on_rest(State::rest)
        .on_quit(|s, _| {
            s.flush();
        });
    if headless {
        app.run();
        return;
    }
    #[cfg(target_os = "macos")]
    let app = app.on_frame_drawn(|_| layers::sweep());
    let handle = app.handle();
    let app = app.on_ready(move |_| {
        let h = handle.clone();
        handle.update(move |s, tx| {
            s.connect(h);
            // A Mac hands files over by itself.
            if !cfg!(target_os = "macos") {
                let args: Vec<_> = std::env::args_os().skip(1).collect();
                let files = named(&args, std::env::current_dir().ok().as_deref());
                if !files.is_empty() {
                    s.open_files(&files, tx)
                }
            }
        });
        // The tray's icon waits for the first page to be up.
        tray(handle.clone())
    });
    // Not every Linux desktop has a tray to come back from, so there closing the window is the end.
    if cfg!(target_os = "linux") {
        app.run()
    } else {
        app.keep_running().run()
    }
}
/// Hush's place in the menu bar, or the tray, for as long as it runs.
fn tray(handle: AppHandle<State>) {
    let mut pixels = vec![0u8; 36 * 36 * 4];
    for (i, half) in [5, 11, 16, 11, 5].into_iter().enumerate() {
        for y in 18 - half..18 + half {
            for x in 2 + i * 7..6 + i * 7 {
                pixels[(y * 36 + x) * 4 + 3] = 255;
            }
        }
    }
    // Only a Mac colours it to suit the bar. This grey reads on a light one and on a dark one.
    if !cfg!(target_os = "macos") {
        for px in pixels.as_chunks_mut::<4>().0 {
            px[..3].fill(148)
        }
    }
    let tray = TraySpec::new(ID, "Hush", TrayIcon::rgba(36, 36, pixels).template(true)).menu(vec![
        TrayItem::action("capture", "Quick Capture"),
        TrayItem::action("open", "Open Hush"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit Hush"),
    ]);
    let tray = Tray::new(tray, move |ev| match ev {
        TrayEvent::Menu(id) if id == "quit" => handle.request_quit(),
        TrayEvent::Menu(id) if id == "open" => handle.open(),
        TrayEvent::Menu(_) | TrayEvent::Activate { .. } => {
            handle.update(|s, tx| s.quick_capture(tx))
        }
        _ => {}
    });
    std::mem::forget(tray)
}
