//! Private draft state; every system mutation is explicitly reviewed.
mod appearance;
pub(super) mod bundle_page;
mod chrome;
mod default_apps_page;
mod display_page;
mod input_page;
pub(super) mod panel;
mod shortcut_page;
mod system_pages;
mod wallpaper_page;
use bd_fetch::graphics::Display;
use bd_gui::{DesktopTheme, FontScale, Icon, ModalScope, TextField};
use bd_gui::{
    prelude::*,
    ui::{
        App, AppContext, Context, Div, Entity, Pixels, Result as UiResult, SharedString, Size,
        Task, Window, WindowBounds, WindowHandle,
    },
};
use bd_settings::{
    display,
    model::{Outcome, Output, Request, Snapshot},
    services::{self, Services},
    shortcuts, wallpaper,
};
use bd_system::{Authorization, Error, audio};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Taskbar,
    DefaultApps,
    Bundles,
    Wallpaper,
    Display,
    Input,
    Audio,
    Connectivity,
    Shortcuts,
}
impl Page {
    pub const ALL: [Self; 10] = [
        Self::Appearance,
        Self::Taskbar,
        Self::DefaultApps,
        Self::Bundles,
        Self::Wallpaper,
        Self::Display,
        Self::Input,
        Self::Audio,
        Self::Connectivity,
        Self::Shortcuts,
    ];
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(name))
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Taskbar => "Taskbar",
            Self::DefaultApps => "Default apps",
            Self::Bundles => "Bundles",
            Self::Wallpaper => "Wallpaper",
            Self::Display => "Display",
            Self::Input => "Input",
            Self::Audio => "Audio",
            Self::Connectivity => "Connectivity",
            Self::Shortcuts => "Shortcuts",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Contrast,
            Self::Taskbar => Icon::PanelBottom,
            Self::DefaultApps => Icon::Apps,
            Self::Bundles => Icon::Download,
            Self::Wallpaper => Icon::Image,
            Self::Display => Icon::Monitor,
            Self::Input => Icon::Mouse,
            Self::Audio => Icon::Speaker,
            Self::Connectivity => Icon::Network,
            Self::Shortcuts => Icon::Keyboard,
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Appearance => "Colors and text size",
            Self::Taskbar => "Apps, workspaces & placement",
            Self::DefaultApps => "What opens links, files and folders",
            Self::Bundles => "Import & export appearance",
            Self::Wallpaper => "Desktop background",
            Self::Display => "Display preferences for session startup",
            Self::Input => "Layout, repeat, pointer",
            Self::Audio => "Output devices and volume",
            Self::Connectivity => "Wi-Fi & Bluetooth",
            Self::Shortcuts => "Keyboard shortcuts",
        }
    }
}
/// One subject on a page: the quick settings tile, with room for full controls.
fn section(icon: Icon, title: impl Into<SharedString>) -> Div {
    bd_gui::tile()
        .p_3()
        .gap_2()
        .child(bd_gui::tile_title(icon, title))
}
pub struct ControlCenter {
    pub page: Page,
    pub place: panel::Place,
    pub taskbar: Entity<bd_desktop::views::LayoutView>,
    pub bundles: bundle_page::BundlePanel,
    pub fixture: bool,
    pub busy: bool,
    pub status: String,
    pub theme_draft: DesktopTheme,
    pub theme_before: DesktopTheme,
    pub scale_draft: FontScale,
    pub scale_before: FontScale,
    pub displays: Vec<Display>,
    pub connector: usize,
    pub resolution: usize,
    pub refresh: Entity<TextField>,
    pub vrr: bool,
    /// Latest volume asked for and its output, until the system confirms it.
    pub wanted_volume: Option<(audio::Id, u8)>,
    /// What the services say now.
    pub sample: Snapshot,
    /// `None` for a fixture, which changes nothing.
    services: Option<Arc<Services>>,
    pub pending: Option<Request>,
    pub defaults: default_apps_page::DefaultApps,
    /// A network is being joined or looked for, which can take a minute.
    pub wifi_busy: bool,
    pub wifi: system_pages::WifiPanel,
    pub shortcut_state: Result<shortcuts::Loaded, String>,
    pub shortcut_fields: BTreeMap<String, Entity<TextField>>,
    pub pending_shortcuts: Option<shortcuts::Plan>,
    pub input: input_page::InputPanel,
    pub pending_input: Option<bd_settings::input_profile::Export>,
    pub wallpaper: wallpaper_page::WallpaperPanel,
    pub pending_wallpaper: Option<wallpaper::Review>,
    pub modal: ModalScope,
}
/// The ordinary Settings window around these pages, optionally of one size.
pub fn open_window(
    cx: &mut App,
    size: Option<Size<Pixels>>,
    pages: impl FnOnce(&mut App) -> Entity<ControlCenter> + 'static,
) -> Task<UiResult<WindowHandle<ControlCenter>>> {
    let mut options = bd_gui::AppWindowSpec::standard("org.babydragon.settings")
        .expect("valid Settings window")
        .with_transparent(true)
        .options(cx);
    if let (Some(size), Some(WindowBounds::Windowed(bounds))) = (size, &mut options.window_bounds) {
        bounds.size = size;
    }
    cx.open_window(options, move |w, cx| {
        w.set_window_title("Settings");
        pages(cx)
    })
}
impl ControlCenter {
    /// Changes the person made here that closing would lose.
    pub fn unsaved(&self, cx: &App) -> bool {
        let changed = |draft_differs: bool, applied: bool| draft_differs && !applied;
        self.modal.is_open()
            || self.taskbar.read(cx).unsaved()
            || self.wallpaper.staged()
            || self.shortcuts_edited(cx)
            || self.input.edited(cx)
            || self.wifi.edited(cx)
            || changed(
                self.theme_draft != self.theme_before,
                self.theme_draft == bd_gui::active_theme(),
            )
            || changed(
                self.scale_draft != self.scale_before,
                self.scale_draft == bd_gui::active_font_scale(),
            )
    }
    pub fn new(page: Page, fixture: bool, cx: &mut Context<Self>) -> Self {
        let refresh = cx
            .new(|cx| TextField::try_new("Refresh rate", "Hz", "60", 16, cx).expect("valid field"));
        cx.observe(&refresh, |_, _, cx| cx.notify()).detach();
        let wallpaper = wallpaper_page::WallpaperPanel::new(fixture, cx);
        cx.observe(&wallpaper.path, |view, field, cx| {
            view.wallpaper.path_edited(field.read(cx).text());
            cx.notify();
        })
        .detach();
        let mut view = Self {
            page,
            place: panel::Place::Window,
            taskbar: cx.new(|cx| bd_desktop::views::LayoutView::new(fixture, cx)),
            bundles: bundle_page::BundlePanel::new(fixture, cx),
            fixture,
            busy: false,
            status: String::new(),
            theme_draft: bd_gui::active_theme(),
            theme_before: bd_gui::active_theme(),
            scale_draft: bd_gui::active_font_scale(),
            scale_before: bd_gui::active_font_scale(),
            displays: vec![],
            connector: 0,
            resolution: 0,
            refresh,
            vrr: false,
            wanted_volume: None,
            sample: Snapshot::default(),
            services: None,
            pending: None,
            defaults: Default::default(),
            wifi_busy: false,
            wifi: system_pages::WifiPanel::new(cx),
            shortcut_state: Err("Reading compositor schema…".into()),
            shortcut_fields: BTreeMap::new(),
            pending_shortcuts: None,
            input: input_page::InputPanel::new(cx),
            pending_input: None,
            wallpaper,
            pending_wallpaper: None,
            modal: ModalScope::new(cx),
        };
        if page == Page::DefaultApps {
            view.refresh_defaults(cx);
        }
        if fixture {
            view.displays = display::fixture();
            view.sample = bd_settings::model::fixture();
            view.accept_shortcuts(Ok(shortcuts::Loaded::synthetic()), cx);
        } else {
            view.follow_services(cx);
            view.refresh(false, cx);
        }
        view
    }
    fn follow_services(&mut self, cx: &mut Context<Self>) {
        let services = match Services::start() {
            Ok(services) => Arc::new(services),
            Err(error) => {
                self.status = format!("System controls are unavailable: {error}");
                return;
            }
        };
        let mut state = services.state();
        self.services = Some(services);
        cx.spawn(async move |weak, cx| {
            while state.changed().await.is_ok() {
                let sample = state.borrow_and_update().clone();
                let shown = weak.update(cx, |view, cx| {
                    view.sample = sample;
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
    /// Ask a service once, then say how it went. Only if the system wants the
    /// person to authenticate, Settings moves out of the way and asks again.
    fn ask(
        &self,
        request: Request,
        done: impl FnOnce(&mut Self, Result<Outcome, Error>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(services) = self.services.clone() else {
            return;
        };
        cx.spawn(async move |weak, cx| {
            let mut result = services
                .request(request.clone(), Authorization::Silent)
                .await;
            if result == Err(Error::AuthenticationRequired) {
                panel::uncover(&weak, cx).await;
                result = services.request(request, Authorization::Interactive).await;
            }
            let _ = weak.update(cx, |view, cx| {
                done(view, result, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub fn refresh(&mut self, show_status: bool, cx: &mut Context<Self>) {
        if self.fixture
            || self.busy
            || self.wallpaper.busy
            || self.wallpaper.picking
            || self.pending.is_some()
            || self.pending_shortcuts.is_some()
            || self.pending_wallpaper.is_some()
            || self.pending_input.is_some()
        {
            return;
        }
        self.busy = true;
        cx.spawn(async move |weak, cx| {
            let (displays, shortcuts, wallpaper) = cx
                .background_executor()
                .spawn(async move { (display::discover(), shortcuts::load(), wallpaper::saved()) })
                .await;
            let _ = weak.update(cx, |view, cx| {
                view.displays = displays;
                view.connector = 0;
                view.resolution = 0;
                view.accept_shortcuts(shortcuts, cx);
                view.wallpaper.accept_saved(wallpaper, cx);
                view.busy = false;
                view.send_volume(cx);
                if show_status {
                    view.status = "Refreshed. No changes made.".into();
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub fn review(&mut self, pending: Request, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || self.pending.is_some()
            || self.pending_shortcuts.is_some()
            || self.pending_wallpaper.is_some()
            || self.pending_input.is_some()
        {
            return;
        }
        self.pending = Some(pending);
        self.modal.open(w, cx);
        cx.notify();
    }
    pub fn cancel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        self.pending_shortcuts = None;
        self.pending_wallpaper = None;
        self.pending_input = None;
        self.modal.close(w, cx);
        cx.notify();
    }
    pub fn apply(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.fixture || self.busy {
            return;
        }
        let Some(request) = self.pending.take() else {
            return;
        };
        self.modal.close(w, cx);
        self.run(request, cx);
    }
    /// The output that sound plays through, with its exact device.
    pub fn output(&self) -> Option<&Output> {
        let outputs = self.sample.outputs.as_ref()?.as_ref().ok()?;
        outputs.iter().find(|output| output.is_default)
    }
    /// Things that are easily undone happen at once, at the control itself.
    pub fn act(&mut self, request: Request, cx: &mut Context<Self>) {
        if !self.busy && !self.modal.is_open() {
            self.run(request, cx);
        }
    }
    fn run(&mut self, request: Request, cx: &mut Context<Self>) {
        if self.services.is_none() {
            return;
        }
        self.busy = true;
        let success = request.done();
        let done =
            move |view: &mut Self, result: Result<Outcome, Error>, cx: &mut Context<Self>| {
                view.busy = false;
                view.status = match result {
                    Ok(_) => success,
                    Err(error) => services::explain(&error),
                };
                view.send_volume(cx);
            };
        self.ask(request, done, cx);
    }
    /// Follow the slider. While one change is being applied, only the newest
    /// value waits, so a drag never queues up stale volumes.
    pub fn set_volume(&mut self, value: u8, cx: &mut Context<Self>) {
        if self.services.is_none() || self.modal.is_open() {
            return;
        }
        if let Some(device) = self.output().and_then(|output| output.device.as_ref()) {
            self.wanted_volume = Some((device.id, value));
            self.send_volume(cx);
            cx.notify();
        }
    }
    fn send_volume(&mut self, cx: &mut Context<Self>) {
        let (false, Some((id, value))) = (self.busy, self.wanted_volume) else {
            return;
        };
        let shown = self.output().and_then(|output| {
            let device = output.device.as_ref()?;
            (device.id == id).then_some(output.volume)
        });
        // An output that was replaced is left alone.
        if shown.is_none_or(|volume| volume == u16::from(value)) {
            self.wanted_volume = None;
            return;
        }
        self.busy = true;
        let done =
            move |view: &mut Self, result: Result<Outcome, Error>, cx: &mut Context<Self>| {
                view.busy = false;
                let newest = view.wanted_volume == Some((id, value));
                match result {
                    // The slider itself shows the new volume, also before the watch.
                    Ok(_) => view.show_volume(id, value),
                    Err(error) if newest => view.status = services::explain(&error),
                    Err(_) => {}
                }
                if newest {
                    view.wanted_volume = None;
                } else {
                    view.send_volume(cx);
                }
            };
        self.ask(Request::Volume(id, value), done, cx);
    }
    fn show_volume(&mut self, id: audio::Id, value: u8) {
        if let Some(Ok(outputs)) = &mut self.sample.outputs {
            for output in outputs {
                if output.device.as_ref().is_some_and(|d| d.id == id) {
                    output.volume = value.into();
                }
            }
        }
    }
}
