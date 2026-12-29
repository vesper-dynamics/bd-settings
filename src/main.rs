mod view;
use gpui::{App, AppContext};
use view::{ControlCenter, Page};

fn main() {
    let mut args = std::env::args().skip(1);
    let mut fixture = false;
    let mut headless = false;
    let mut page = Page::Appearance;
    let mut bundle_flow = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "bd-settings [--page PAGE | --fixture PAGE | --headless-check PAGE]\nNative Baby Dragon Control Center. Read-only until reviewed Apply."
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
                        "Choose appearance, taskbar, bundles, wallpaper, display, input, audio, connectivity or shortcuts"
                    );
                    std::process::exit(2);
                };
                page = p;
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
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        bd_gui::start_theme_sync(
            cx,
            bd_gui::DesktopTheme::Vesper,
            fixture.then_some(bd_gui::DesktopTheme::Vesper),
        );
        let Ok(spec) = bd_gui::AppWindowSpec::standard("org.babydragon.settings") else {
            cx.quit();
            return;
        };
        let mut options = spec.options(cx, None);
        #[cfg(target_os = "linux")]
        {
            options.window_background = gpui::WindowBackgroundAppearance::Transparent;
        }
        let opening = cx.open_window(options, move |w, cx| {
            w.set_window_title("Settings");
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
