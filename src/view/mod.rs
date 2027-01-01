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
use bd_gui::{DesktopTheme, FontScale, Icon, TextField, interaction::ModalScope};
use bd_settings::{
    backend, display,
    model::{Intent, Sink, Snapshot},
    network,
};
use bd_settings::{shortcuts, wallpaper};
use gpui::{
    App, AppContext, Context, Div, Entity, ParentElement, Pixels, SharedString, Size, Styled,
    Window, WindowHandle,
};
use std::collections::BTreeMap;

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
    pub wanted_volume: Option<(Sink, u8)>,
    pub sample: Snapshot,
    pub pending: Option<Intent>,
    pub defaults: default_apps_page::DefaultApps,
    pub networks: Result<Vec<network::Network>, &'static str>,
    pub wifi_busy: bool,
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
) -> gpui::Task<gpui::Result<WindowHandle<ControlCenter>>> {
    let mut options = bd_gui::AppWindowSpec::standard("org.babydragon.settings")
        .expect("valid Settings window")
        .options(cx, None);
    if let (Some(size), Some(gpui::WindowBounds::Windowed(bounds))) =
        (size, &mut options.window_bounds)
    {
        bounds.size = size;
    }
    #[cfg(target_os = "linux")]
    {
        options.window_background = gpui::WindowBackgroundAppearance::Transparent;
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
        let refresh =
            cx.new(|cx| TextField::new("Refresh rate", "Hz", "60", 16, cx).expect("valid field"));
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
            pending: None,
            defaults: Default::default(),
            networks: if fixture {
                Ok(network::fixture())
            } else {
                Err("Choose Scan to find Wi-Fi networks")
            },
            wifi_busy: false,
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
            view.accept(bd_settings::model::fixture(), cx);
            view.accept_shortcuts(Ok(shortcuts::Loaded::synthetic()), cx);
        } else {
            view.refresh(false, cx);
            if page == Page::Connectivity {
                view.refresh_wifi(false, cx);
            }
        }
        view
    }
    pub fn refresh_wifi(&mut self, scan: bool, cx: &mut Context<Self>) {
        if self.fixture || self.wifi_busy {
            return;
        }
        self.wifi_busy = true;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { network::list(scan) })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.networks = result;
                v.wifi_busy = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub fn join_wifi(&mut self, target: network::Network, cx: &mut Context<Self>) {
        if self.fixture || self.wifi_busy || target.active {
            return;
        }
        self.wifi_busy = true;
        cx.spawn(async move |weak, cx| {
            if target.protected() {
                panel::uncover(&weak, cx).await;
            }
            let (result, list) = cx
                .background_executor()
                .spawn(async move { (network::join(&target), network::list(false)) })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.wifi_busy = false;
                v.networks = list;
                v.status = match result {
                    Ok(network::Join::Connected) => "Connected to Wi-Fi.".into(),
                    Ok(network::Join::PromptOpened) => {
                        "Complete the NetworkManager prompt, then refresh.".into()
                    }
                    Err(e) => e.into(),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn accept(&mut self, sample: Snapshot, cx: &mut Context<Self>) {
        self.sample = sample;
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
            let (sample, displays, shortcuts, wallpaper) = cx
                .background_executor()
                .spawn(async move {
                    (
                        backend::read(),
                        display::discover(),
                        shortcuts::load(),
                        wallpaper::saved(),
                    )
                })
                .await;
            let _ = weak.update(cx, |view, cx| {
                view.accept(sample, cx);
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
    pub fn review(&mut self, pending: Intent, w: &mut Window, cx: &mut Context<Self>) {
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
        let Some(intent) = self.pending.take() else {
            return;
        };
        self.modal.close(w, cx);
        self.run_intent(intent, cx);
    }
    /// Reversible audio adjustments are deliberate at the control itself.
    pub fn apply_audio_now(&mut self, intent: Intent, cx: &mut Context<Self>) {
        if self.fixture
            || self.busy
            || self.modal.is_open()
            || !matches!(intent, Intent::Mute { .. } | Intent::DefaultSink { .. })
        {
            return;
        }
        self.run_intent(intent, cx);
    }
    /// Follow the slider. While one change is being applied, only the newest
    /// value waits, so a drag never queues up stale volumes.
    pub fn set_volume(&mut self, value: u8, cx: &mut Context<Self>) {
        if self.fixture || self.modal.is_open() {
            return;
        }
        if let Some(audio) = &self.sample.audio {
            self.wanted_volume = Some((audio.default.clone(), value));
            self.send_volume(cx);
            cx.notify();
        }
    }
    fn send_volume(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (Some((sink, value)), Some(expected)) = (&self.wanted_volume, &self.sample.audio)
        else {
            self.wanted_volume = None;
            return;
        };
        if *sink != expected.default || expected.volume == u16::from(*value) {
            self.wanted_volume = None;
            return;
        }
        let (expected, value) = (expected.clone(), *value);
        self.run_intent(Intent::Volume { expected, value }, cx);
    }
    fn run_intent(&mut self, intent: Intent, cx: &mut Context<Self>) {
        self.busy = true;
        let volume = match intent {
            Intent::Volume { value, .. } => Some(value),
            _ => None,
        };
        cx.spawn(async move |weak, cx| {
            let (result, sample) = cx
                .background_executor()
                .spawn(async move {
                    let result = backend::apply(&intent);
                    let sample=backend::read();
                    let result=result.and_then(|()|if intent.applied(&sample) { Ok(()) } else { Err("Change requested, but not confirmed. Refresh to check actual state.") });
                    (result, sample)
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.accept(sample, cx);
                v.busy = false;
                if v.wanted_volume.as_ref().map(|(_, value)| *value) == volume {
                    v.wanted_volume = None;
                } else {
                    v.send_volume(cx);
                }
                v.status = match result {
                    // The slider itself shows the new volume.
                    Ok(()) if volume.is_some() => String::new(),
                    Ok(()) => "Updated.".into(),
                    Err(e) => e.into(),
                };
                if v.page==Page::Connectivity {v.refresh_wifi(false,cx);}
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
