// The same AppSpec drives the native window and the examples/hello headless CLI.
use hush::{State, spec};
use rune::{
    App, AppHandle, CloseResponse, MenuItem, QuitResponse, Titlebar, Tray, TrayEvent, TrayIcon,
    TrayItem, TraySpec,
};
fn main() {
    // Transparent so glass can show the desktop through the window. Solid themes fill it.
    let app = App::new(spec())
        .transparent(true)
        .titlebar(Titlebar::new(44.))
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
    if rune::is_headless() {
        app.run();
        return;
    }
    let handle = app.handle();
    // The menu bar's icon waits for the first page to be up.
    app.keep_running()
        .on_ready(move |_| {
            let h = handle.clone();
            handle.update(move |s, _| s.connect(h));
            tray(handle.clone())
        })
        .run()
}
/// Hush's place in the menu bar, for as long as it runs.
fn tray(handle: AppHandle<State>) {
    let mut pixels = vec![0u8; 36 * 36 * 4];
    for (i, half) in [5, 11, 16, 11, 5].into_iter().enumerate() {
        for y in 18 - half..18 + half {
            for x in 2 + i * 7..6 + i * 7 {
                pixels[(y * 36 + x) * 4 + 3] = 255;
            }
        }
    }
    let tray = TraySpec::new(
        if hush::PREVIEW {
            "xyz.srlgpta.hush.preview"
        } else {
            "xyz.srlgpta.hush"
        },
        "Hush",
        TrayIcon::rgba(36, 36, pixels).template(true),
    )
    .menu(vec![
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
