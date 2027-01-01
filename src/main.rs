mod view;
use bd_desktop::settings_panel::PanelRequest;
use gpui::{App, AppContext};
use view::{ControlCenter, Page};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut fixture = false;
    let mut headless = false;
    let mut page = Page::Appearance;
    let mut bundle_flow = false;
    let mut panel = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "bd-settings [--page PAGE | --fixture PAGE | --headless-check PAGE] [--panel REQUEST]\nNative Baby Dragon Control Center. Read-only until reviewed Apply."
                );
                return;
            }
            "--bundle-flow-check"
                if std::env::var("BD_SETTINGS_BUNDLE_CHECK").as_deref() == Ok("private") =>
            {
                fixture = true;
                headless = true;
                bundle_flow = true;
                page = Page::Bundles;
            }
            "--page" | "--fixture" | "--headless-check" => {
                fixture = arg != "--page";
                headless = arg == "--headless-check";
                let Some(p) = args.next().as_deref().and_then(Page::parse) else {
                    eprintln!(
                        "Choose appearance, taskbar, 'default apps', bundles, wallpaper, display, input, audio, connectivity or shortcuts"
                    );
                    std::process::exit(2);
                };
                page = p;
            }
            // Used by the shell: grow out of its quick settings.
            "--panel" => {
                panel = args.next().as_deref().and_then(PanelRequest::parse);
                if panel.is_none() {
                    eprintln!("Invalid panel request");
                    std::process::exit(2);
                }
            }
            _ => {
                eprintln!("Unknown option");
                std::process::exit(2);
            }
        }
    }
    let application = if headless {
        gpui_platform::headless()
    } else {
        bd_gui::application()
    };
    let passed = std::rc::Rc::new(std::cell::Cell::new(false));
    let done = passed.clone();
    application.run(move |cx: &mut App| {
        bd_gui::start_theme_sync(
            cx,
            bd_gui::DesktopTheme::Dark,
            fixture.then_some(bd_gui::DesktopTheme::Dark),
        );
        if let Some(request) = panel {
            let pages = cx.new(|cx| ControlCenter::new(page, fixture, cx));
            return view::panel::open(pages, request, cx);
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let opening = view::open_window(cx, None, move |cx| {
            cx.new(|cx| ControlCenter::new(page, fixture, cx))
        });
        cx.spawn(async move |cx| match opening.await {
            Ok(handle) => {
                cx.update(|cx| cx.activate(true));
                if bundle_flow {
                    view::bundle_page::private_flow(handle, cx).await;
                    done.set(true);
                    cx.update(|cx| cx.quit());
                } else if headless {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(250))
                        .await;
                    done.set(true);
                    cx.update(|cx| cx.quit())
                }
            }
            Err(e) => {
                eprintln!("Cannot open Control Center: {e}");
                cx.update(|cx| cx.quit())
            }
        })
        .detach();
    });
    if headless && !passed.get() {
        std::process::exit(1);
    }
    if headless {
        println!("PASS synthetic headless Control Center");
    }
}
