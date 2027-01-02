use super::{ControlCenter, section, wallpaper_page::render_image};
use bd_gui::{
    ActionAvailability, ButtonVariant, DesktopTheme, FontScale, Icon, TextField, action_button,
    col, note, row,
};
use bd_gui::{
    prelude::*,
    ui::{
        AppContext, AsyncApp, Context, Div, Entity, ObjectFit, PathPromptOptions, RenderImage,
        WindowHandle, div, img, px,
    },
};
use bd_settings::{bundles, wallpaper};
use bd_theme::{Theme, settings::ThemeStore};
use std::{path::PathBuf, sync::Arc};

pub struct BundlePanel {
    source: Entity<TextField>,
    destination: Entity<TextField>,
    name: Entity<TextField>,
    icons: Entity<TextField>,
    reviewed_path: String,
    review: Option<bundles::Review>,
    preview: Option<Arc<RenderImage>>,
    busy: bool,
    private_store: Option<ThemeStore>,
}
impl BundlePanel {
    pub fn new(fixture: bool, cx: &mut Context<ControlCenter>) -> Self {
        let field = |cx: &mut Context<ControlCenter>, label, hint, value| {
            cx.new(|cx| TextField::try_new(label, hint, value, 4096, cx).expect("valid field"))
        };
        let source = field(
            cx,
            "Bundle manifest",
            "/absolute/bundle/appearance.json",
            "",
        );
        let destination = field(cx, "New export directory", "/absolute/new-bundle", "");
        let name = field(cx, "Bundle name", "Appearance name", "My Baby Dragon");
        let icons = field(cx, "XDG icon theme", "hicolor", "");
        for f in [&source, &destination, &name, &icons] {
            cx.observe(f, |_, _, cx| cx.notify()).detach();
        }
        Self {
            source,
            destination,
            name,
            icons,
            reviewed_path: String::new(),
            review: None,
            preview: fixture.then(|| render_image(wallpaper::fixture_pixels())),
            busy: false,
            private_store: None,
        }
    }
}
fn available(ready: bool) -> ActionAvailability {
    if ready {
        ActionAvailability::Ready
    } else {
        ActionAvailability::Disabled
    }
}
fn vesper_example() -> Option<PathBuf> {
    let relative = "vesper-dusk/appearance.json";
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(repo) = exe.ancestors().nth(3)
    {
        roots.push(repo.join("assets/bundles"));
    }
    if let Some(dir) = std::env::var_os("BD_SETTINGS_BUNDLE_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        roots.push(dir);
    }
    roots.push(PathBuf::from("/usr/share/baby-dragon/bundles"));
    let dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    roots.extend(
        std::env::split_paths(&dirs)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("baby-dragon/bundles")),
    );
    roots
        .into_iter()
        .map(|root| root.join(relative))
        .filter_map(|p| p.canonicalize().ok())
        .find(|p| p.is_file())
}
impl ControlCenter {
    fn browse_bundle(&mut self, cx: &mut Context<Self>) {
        if self.fixture || self.bundles.busy {
            return;
        }
        self.bundles.busy = true;
        cx.spawn(async move |weak, cx| {
            super::panel::uncover(&weak, cx).await;
            let picker = cx.update(|cx| {
                cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Select an appearance.json bundle manifest".into()),
                })
            });
            let result = picker.await;
            let _ = weak.update(cx, |v, cx| {
                v.bundles.busy = false;
                if let Ok(Ok(Some(paths))) = result
                    && let Some(path) = paths.into_iter().next()
                    && let Some(text) = path.to_str()
                {
                    v.bundles.source.update(cx, |f, cx| {
                        let _ = f.set_text(text, cx);
                    });
                    v.import_bundle(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn import_bundle(&mut self, cx: &mut Context<Self>) {
        if (self.fixture && self.bundles.private_store.is_none()) || self.bundles.busy {
            return;
        }
        let path = self.bundles.source.read(cx).text().to_owned();
        let selected = path.clone();
        self.bundles.busy = true;
        self.bundles.review = None;
        self.bundles.preview = None;
        cx.notify();
        let store = self.bundles.private_store.clone();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    store
                        .or_else(ThemeStore::user)
                        .ok_or("No shared settings location.".into())
                        .and_then(|s| bundles::Review::load(&PathBuf::from(&path), &s))
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.bundles.busy = false;
                match result {
                    Ok(review) if v.bundles.source.read(cx).text() == selected => {
                        v.bundles.preview = review
                            .preview
                            .as_ref()
                            .map(|p| render_image(p.pixels.clone()));
                        v.bundles.reviewed_path = selected;
                        v.bundles.review = Some(review);
                        v.status = "Bundle preview ready. Nothing has been changed.".into();
                    }
                    Ok(_) => v.status = "Manifest path changed; preview again.".into(),
                    Err(e) => v.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn apply_bundle(&mut self, cx: &mut Context<Self>) {
        if (self.fixture && self.bundles.private_store.is_none())
            || self.bundles.busy
            || self.bundles.source.read(cx).text() != self.bundles.reviewed_path
        {
            return;
        }
        let Some(review) = self.bundles.review.take() else {
            return;
        };
        self.bundles.busy = true;
        cx.notify();
        let store = self.bundles.private_store.clone();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    store
                        .or_else(ThemeStore::user)
                        .ok_or("No shared settings location.".into())
                        .and_then(|s| review.apply(&s))
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.bundles.busy = false;
                v.bundles.preview = None;
                v.status = result.map_or_else(
                    |e| e,
                    |_| {
                        "Appearance saved atomically. Watching apps and desktop update live.".into()
                    },
                );
                v.refresh(false, cx);
                cx.notify();
            });
        })
        .detach();
    }
    fn export_bundle(&mut self, cx: &mut Context<Self>) {
        if (self.fixture && self.bundles.private_store.is_none()) || self.bundles.busy {
            return;
        }
        let path = PathBuf::from(self.bundles.destination.read(cx).text());
        let name = self.bundles.name.read(cx).text().to_owned();
        let icons = self.bundles.icons.read(cx).text().to_owned();
        let theme = bd_gui::active_theme()
            .id()
            .parse::<Theme>()
            .expect("shared theme");
        let scale = bd_gui::active_font_scale();
        self.bundles.busy = true;
        cx.notify();
        let store = self.bundles.private_store.clone();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    store
                        .or_else(ThemeStore::user)
                        .ok_or("No shared settings location.".into())
                        .and_then(|s| {
                            bundles::export(
                                &path,
                                &name,
                                (!icons.is_empty()).then_some(icons.as_str()),
                                &s,
                                theme,
                                scale,
                            )
                        })
                })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.bundles.busy = false;
                v.status = result.map_or_else(
                    |e| e,
                    |_| {
                        "New bundle directory exported. No active appearance setting was changed."
                            .into()
                    },
                );
                cx.notify();
            });
        })
        .detach();
    }
    pub fn bundle_page(&self, cx: &mut Context<Self>) -> Div {
        let review = self.bundles.review.as_ref();
        let valid =
            review.is_some() && self.bundles.source.read(cx).text() == self.bundles.reviewed_path;
        let theme = review
            .and_then(|r| DesktopTheme::from_id(r.theme.name()))
            .unwrap_or(DesktopTheme::Vesper);
        let scale = review.map_or(FontScale::DEFAULT, |r| r.scale);
        let palette = theme.palette();
        let illustrated = valid || self.fixture;
        let example = vesper_example();
        let example_available = example.is_some();
        let mut preview = col().gap_2();
        if illustrated {
            preview = preview
                .child(format!(
                    "{} · {} · {}%",
                    review.map_or("Synthetic preview", |r| r.name.as_str()),
                    theme.label(),
                    scale.percent()
                ))
                .child(format!(
                    "System font · XDG icons: {}",
                    review.map_or("hicolor", |r| r.icons.as_str())
                ))
                .child(
                    row().gap_1().children(
                        [
                            palette.canvas,
                            palette.raised,
                            palette.accent,
                            palette.success,
                            palette.alert,
                        ]
                        .into_iter()
                        .map(|c| div().flex_1().h(px(26.)).rounded_sm().bg(c)),
                    ),
                )
                .child(
                    div()
                        .text_size(px(18.) * scale.factor())
                        .child("Aa  The quick brown fox"),
                );
            if let Some(image) = self.bundles.preview.clone() {
                preview = preview.child(
                    img(image)
                        .w_full()
                        .h(px(180.))
                        .object_fit(ObjectFit::Contain),
                );
            } else {
                preview = preview.child("Built-in wallpaper");
            }
        }
        col().gap_3()
            .child(section(Icon::Download, "Import appearance bundle")
              .child(note("Select the manifest from an extracted local bundle. Only its named sibling image is read. No icon installation or code execution."))
              .child(self.bundles.source.clone())
              .child(row().gap_2().child(action_button("bundle-browse","Browse…",ButtonVariant::Secondary,available(!self.fixture&&!self.bundles.busy),cx.listener(|v,_,_,cx|v.browse_bundle(cx)))).child(action_button("bundle-preview","Preview bundle",ButtonVariant::Secondary,available(!self.fixture&&!self.bundles.busy),cx.listener(|v,_,_,cx|v.import_bundle(cx)))))
              .child(row().gap_2().child(action_button("bundle-vesper","Preview Vesper Dusk",ButtonVariant::Secondary,available(example_available&&!self.fixture&&!self.bundles.busy),cx.listener(move|v,_,_,cx|{if let Some(path)=example.as_ref().and_then(|p|p.to_str()){v.bundles.source.update(cx,|f,cx|{let _=f.set_text(path,cx);});v.import_bundle(cx);}}))).when(!example_available,|r|r.child(note("Sample not installed"))))
              .child(preview)
              .child(row().child(action_button("bundle-apply","Apply reviewed bundle",ButtonVariant::Primary,available(valid&&!self.fixture&&!self.bundles.busy),cx.listener(|v,_,_,cx|v.apply_bundle(cx))))))
            .child(section(Icon::Send, "Export current appearance")
              .child(note("Creates a new directory with the current palette, scale and wallpaper. Optional installed icon theme ID overrides only the exported manifest; default is the current theme/hicolor."))
              .child(self.bundles.name.clone()).child(self.bundles.icons.clone()).child(self.bundles.destination.clone())
              .child(row().child(action_button("bundle-export","Export new bundle",ButtonVariant::Primary,available(!self.fixture&&!self.bundles.busy),cx.listener(|v,_,_,cx|v.export_bundle(cx)))))
              .child(note("Font family remains the system default. Icons use the named installed theme where supported and fall back when unavailable.")))
    }
}

/// Exercise the same GPUI handlers used by the buttons, with a dedicated store
/// and synthetic files. No real settings/service effects are permitted.
pub(crate) async fn private_flow(handle: WindowHandle<ControlCenter>, cx: &mut AsyncApp) {
    let temp = tempfile::tempdir().expect("private directory");
    let store = ThemeStore::at(temp.path().join("settings.json"));
    if let Some(sample) = vesper_example() {
        let example = bundles::Review::load(&sample, &store).expect("approved sample decodes");
        assert_eq!(example.name, "Vesper Dusk");
        assert!(example.preview.is_some());
        assert!(!store.path().exists());
    }

    let source = temp.path().join("source");
    let source_store = ThemeStore::at(temp.path().join("original").join("settings.json"));
    let image = temp.path().join("synthetic.png");
    wallpaper::fixture_pixels().save(&image).unwrap();
    let preview = wallpaper::prepare(&image).unwrap();
    source_store
        .write_wallpaper(None, &bd_theme::settings::Wallpaper::Image(preview.file))
        .unwrap();
    bundles::export(
        &source,
        "Synthetic bundle",
        Some("Breeze"),
        &source_store,
        Theme::Ocean,
        FontScale::new(125).unwrap(),
    )
    .unwrap();
    let manifest = source.join("appearance.json");
    handle
        .update(cx, |v, _, cx| {
            v.bundles.private_store = Some(store.clone());
            v.bundles.source.update(cx, |f, cx| {
                f.set_text(manifest.to_str().unwrap(), cx).unwrap()
            });
            v.import_bundle(cx);
        })
        .unwrap();
    wait_flow(handle, cx).await;
    handle
        .update(cx, |v, _, _| {
            assert!(
                v.bundles.review.is_some() && v.bundles.preview.is_some(),
                "{}",
                v.status
            )
        })
        .unwrap();
    assert!(!store.path().exists());
    handle.update(cx, |v, _, cx| v.apply_bundle(cx)).unwrap();
    wait_flow(handle, cx).await;
    assert_eq!(
        store.read_snapshot().unwrap().appearance.theme,
        Some(Theme::Ocean)
    );
    assert_eq!(store.read_icon_theme().unwrap().as_deref(), Some("Breeze"));
    let export = temp.path().join("export");
    handle
        .update(cx, |v, _, cx| {
            v.bundles.destination.update(cx, |f, cx| {
                f.set_text(export.to_str().unwrap(), cx).unwrap()
            });
            v.export_bundle(cx);
        })
        .unwrap();
    wait_flow(handle, cx).await;
    assert!(export.join("appearance.json").is_file());
    assert_eq!(
        std::fs::read(export.join("wallpaper.png")).unwrap(),
        std::fs::read(&image).unwrap()
    );
    handle.update(cx, |v, _, cx| v.import_bundle(cx)).unwrap();
    wait_flow(handle, cx).await;
    store.write_font_scale(FontScale::DEFAULT).unwrap();
    let expected = std::fs::read(store.path()).unwrap();
    handle.update(cx, |v, _, cx| v.apply_bundle(cx)).unwrap();
    wait_flow(handle, cx).await;
    handle
        .update(cx, |v, _, _| {
            assert!(v.status.contains("changed"), "{}", v.status)
        })
        .unwrap();
    assert_eq!(std::fs::read(store.path()).unwrap(), expected);
    println!(
        "PASS actual Control Center preview, explicit Apply, export, stale refusal and icon preference"
    );
}
async fn wait_flow(handle: WindowHandle<ControlCenter>, cx: &mut AsyncApp) {
    for _ in 0..150 {
        if !handle.update(cx, |v, _, _| v.bundles.busy).unwrap() {
            return;
        }
        cx.background_executor()
            .timer(std::time::Duration::from_millis(20))
            .await;
    }
    panic!("bundle action did not complete");
}
