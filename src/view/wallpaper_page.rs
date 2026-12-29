//! Explicit wallpaper selection, bounded preview and review state. Browsing or
//! loading a preview never persists settings or changes a host desktop.
use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, Role, TextField, action_button, card, col, color, row,
    section_label,
};
use bd_settings::wallpaper::{self, Review};
use bd_theme::settings::{ThemeStore, Wallpaper};
use gpui::{
    AppContext, Context, Div, Entity, PathPromptOptions, RenderImage, Window, div, prelude::*, px,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct WallpaperPanel {
    pub path: Entity<TextField>,
    pub busy: bool,
    pub picking: bool,
    text_snapshot: String,
    generation: u64,
    saved: Result<Option<Wallpaper>, String>,
    draft: Option<Wallpaper>,
    preview: Option<Arc<RenderImage>>,
    note: String,
}
pub(super) fn render_image(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.as_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}
impl WallpaperPanel {
    pub fn new(fixture: bool, cx: &mut Context<ControlCenter>) -> Self {
        let path = cx.new(|cx| {
            TextField::new(
                "Absolute wallpaper image path",
                "/home/.../wallpaper.png",
                "",
                4096,
                cx,
            )
            .expect("valid path field")
        });
        Self {
            path,
            busy: false,
            picking: false,
            text_snapshot: String::new(),
            generation: 0,
            saved: if fixture {
                Ok(None)
            } else {
                Err("Reading shared wallpaper preference…".into())
            },
            draft: None,
            preview: fixture.then(|| render_image(wallpaper::fixture_pixels())),
            note: if fixture {
                "Synthetic example · no image file read".into()
            } else {
                "Select Browse or enter an absolute image path, then preview.".into()
            },
        }
    }
    pub fn path_edited(&mut self, text: &str) {
        if self.text_snapshot != text {
            self.text_snapshot = text.into();
            self.generation = self.generation.wrapping_add(1);
            self.draft = None;
            self.preview = None;
            self.note = "Path changed. Preview before reviewing the background.".into();
        }
    }
    fn set_path(&mut self, text: String, cx: &mut Context<ControlCenter>) {
        self.path_edited(&text);
        self.path.update(cx, |field, cx| {
            let _ = field.set_text(text, cx);
        });
    }
    pub fn accept_saved(
        &mut self,
        saved: Result<Option<Wallpaper>, String>,
        cx: &mut Context<ControlCenter>,
    ) {
        let path = match &saved {
            Ok(Some(Wallpaper::Image(file))) => file.path().to_string_lossy().into_owned(),
            _ => String::new(),
        };
        self.saved = saved;
        self.set_path(path, cx);
        self.draft = None;
        self.preview = None;
        self.note =
            "Preference refreshed. Previewing reads only a path you explicitly choose.".into();
        cx.notify();
    }
    fn review(&self) -> Result<Review, String> {
        let expected = self.saved.clone()?;
        let choice = self
            .draft
            .clone()
            .ok_or("Preview an image or choose the default before Review.")?;
        if expected.as_ref() == Some(&choice) {
            return Err("No wallpaper changes.".into());
        }
        Ok(Review { expected, choice })
    }
}
fn description(choice: &Wallpaper) -> String {
    match choice {
        Wallpaper::Default => "Built-in Baby Dragon background".into(),
        Wallpaper::Image(file) => format!(
            "{} × {} px · {:.1} MiB · {}",
            file.width(),
            file.height(),
            file.size() as f64 / (1024. * 1024.),
            file.path().display()
        ),
    }
}
impl ControlCenter {
    fn preview_wallpaper(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.fixture
            || self.busy
            || self.wallpaper.busy
            || self.wallpaper.picking
            || self.pending_wallpaper.is_some()
        {
            return;
        }
        if !path.is_absolute() {
            self.wallpaper.note = "Enter an absolute local image path.".into();
            cx.notify();
            return;
        }
        let Some(text) = path.to_str() else {
            self.wallpaper.note = "Choose an image with a UTF-8 local path.".into();
            cx.notify();
            return;
        };
        // Enforce the same path-field byte bound before rendering a preview.
        if text.len() > 4096 || text.chars().any(char::is_control) {
            self.wallpaper.note =
                "Image path is too long or contains unsupported characters.".into();
            cx.notify();
            return;
        }
        self.wallpaper.set_path(text.to_owned(), cx);
        self.wallpaper.generation = self.wallpaper.generation.wrapping_add(1);
        let generation = self.wallpaper.generation;
        self.wallpaper.busy = true;
        self.wallpaper.draft = None;
        self.wallpaper.preview = None;
        self.wallpaper.note = "Inspecting selected image…".into();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { wallpaper::prepare(&path) })
                .await;
            let _ = weak.update(cx, |v, cx| {
                v.wallpaper.busy = false;
                if v.wallpaper.generation != generation {
                    cx.notify();
                    return;
                }
                match result {
                    Ok(preview) => {
                        v.wallpaper.preview = Some(render_image(preview.pixels));
                        v.wallpaper.draft = Some(Wallpaper::Image(preview.file));
                        v.wallpaper.note =
                            "Full-image preview ready; desktop framing may crop. Review to apply."
                                .into();
                    }
                    Err(error) => v.wallpaper.note = format!("Preview refused: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn browse_wallpaper(&mut self, cx: &mut Context<Self>) {
        if self.fixture || self.busy || self.wallpaper.busy || self.wallpaper.picking {
            return;
        }
        self.wallpaper.picking = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a Baby Dragon wallpaper".into()),
        });
        cx.spawn(async move |weak, cx| {
            let result = picker.await;
            let _ = weak.update(cx, |v, cx| {
                v.wallpaper.picking = false;
                if let Ok(Ok(Some(paths))) = result
                    && let Some(path) = paths.into_iter().next()
                {
                    v.preview_wallpaper(path, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn default_wallpaper(&mut self, cx: &mut Context<Self>) {
        if self.fixture || self.busy || self.wallpaper.busy || self.wallpaper.picking {
            return;
        }
        self.wallpaper.set_path(String::new(), cx);
        self.wallpaper.draft = Some(Wallpaper::Default);
        self.wallpaper.preview = None;
        self.wallpaper.note = "Built-in background staged. Review before saving.".into();
        cx.notify();
    }
    fn review_wallpaper(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.fixture
            || self.busy
            || self.wallpaper.busy
            || self.wallpaper.picking
            || self.pending_wallpaper.is_some()
        {
            return;
        }
        match self.wallpaper.review() {
            Ok(plan) => {
                self.pending_wallpaper = Some(plan);
                self.modal.open(w, cx);
            }
            Err(e) => self.wallpaper.note = e,
        }
        cx.notify();
    }
    fn apply_wallpaper(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.fixture || self.busy {
            return;
        }
        let Some(plan) = self.pending_wallpaper.take() else {
            return;
        };
        self.modal.close(w, cx);
        let Some(store) = ThemeStore::user() else {
            self.wallpaper.note = "Shared configuration directory unavailable.".into();
            cx.notify();
            return;
        };
        self.busy = true;
        cx.spawn(async move|weak,cx|{
            let (result,choice)=cx.background_executor().spawn(async move{
                (plan.persist(&store),plan.choice)
            }).await;
            let _=weak.update(cx,|v,cx|{
                v.busy=false;
                match result{
                    Ok(())=>{
                        v.wallpaper.saved=Ok(Some(choice));
                        v.wallpaper.note="Wallpaper saved. Baby Dragon desktop observes the shared preference; Plasma is not changed.".into();
                        v.status="Reviewed wallpaper preference saved.".into();
                    }
                    Err(error)=>v.wallpaper.note=format!("Wallpaper not applied: {error}"),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
    pub fn wallpaper_page(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.wallpaper;
        let available = if self.fixture {
            ActionAvailability::Disabled
        } else if self.busy || s.busy || s.picking {
            ActionAvailability::Busy
        } else {
            ActionAvailability::Ready
        };
        let saved = match &s.saved {
            Ok(Some(choice)) => description(choice),
            Ok(None) => "Built-in background (no configured preference)".into(),
            Err(error) => error.clone(),
        };
        let draft = s.draft.as_ref().map(description).unwrap_or_else(|| {
            if self.fixture {
                "Synthetic background preview".into()
            } else {
                "No selection staged".into()
            }
        });
        let preview = div()
            .w_full()
            .h(px(320.))
            .rounded_lg()
            .bg(bd_gui::canvas_bg())
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .when_some(s.preview.clone(), |d, image| {
                d.child(
                    gpui::img(image)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Contain),
                )
            })
            .when(s.preview.is_none(), |d| {
                d.child(div().text_color(color(Role::Muted)).child(
                    if matches!(s.draft, Some(Wallpaper::Default)) {
                        "Built-in background · default selected"
                    } else {
                        "Select an image to preview"
                    },
                ))
            });
        col().gap_3()
            .child(card().p_3().child(section_label("Saved Baby Dragon background")).child(div().text_size(bd_gui::TypeScale::base()).child(saved))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("Changes apply to Baby Dragon only, not Plasma or any other desktop.")))
            .child(card().p_3().child(section_label("Choose wallpaper"))
                .child(row().gap_2().child(div().flex_1().min_w(px(0.)).child(s.path.clone()))
                    .child(action_button("browse-wallpaper","Browse…",ButtonVariant::Secondary,available,cx.listener(|v,_,_,cx|v.browse_wallpaper(cx))))
                    .child(action_button("preview-wallpaper","Preview",ButtonVariant::Secondary,
                        if !Path::new(s.path.read(cx).text()).is_absolute(){ActionAvailability::Disabled}else{available},
                        cx.listener(|v,_,_,cx|{let path=PathBuf::from(v.wallpaper.path.read(cx).text());v.preview_wallpaper(path,cx);}))))
                .child(preview).child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child(draft))
                .child(row().justify_between().child(action_button("default-wallpaper","Use default",ButtonVariant::Secondary,available,cx.listener(|v,_,_,cx|v.default_wallpaper(cx))))
                    .child(action_button("review-wallpaper","Review wallpaper",ButtonVariant::Primary,if s.review().is_ok(){available}else{ActionAvailability::Disabled},cx.listener(|v,_,w,cx|v.review_wallpaper(w,cx)))))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child(s.note.clone()))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("PNG/JPEG/WebP · 32 MiB encoded · 8192 px edge · 32 Mi-pixel limit. The original file is never copied, rewritten or deleted.")))
    }
    pub fn wallpaper_dialog(&self, plan: &Review, cx: &mut Context<Self>) -> Div {
        self.modal.dialog("Review Baby Dragon wallpaper",540.,col().gap_3()
            .child(section_label("Currently configured"))
            .child(plan.expected.as_ref().map_or_else(||"Built-in background".into(),description))
            .child(section_label("New background"))
            .child(description(&plan.choice))
            .child("Apply checks the saved preference and the selected file identity again. Only the shared wallpaper preference changes; the image and other desktop settings stay untouched.")
            .child(row().justify_end().child(action_button("cancel-wallpaper","Cancel",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.cancel(w,cx))))
                .child(action_button("apply-wallpaper","Apply wallpaper",ButtonVariant::Primary,if self.fixture{ActionAvailability::Disabled}else{ActionAvailability::Ready},cx.listener(|v,_,w,cx|v.apply_wallpaper(w,cx))))),
            cx.listener(|v,_,w,cx|v.cancel(w,cx)))
    }
}
