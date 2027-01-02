//! Explicitly reviewed, new-file-only input profile export.
use super::{ControlCenter, section};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, TextField, action_button, col, color, note, row,
    toggle_row,
};
use bd_gui::{
    prelude::*,
    ui::{App, AppContext, Context, Div, Entity, Window, div, px},
};
use bd_settings::input_profile::{Acceleration, Export, Profile};
use std::path::PathBuf;

pub struct InputPanel {
    fields: Vec<Entity<TextField>>,
    mouse: bool,
    adaptive: bool,
}
const FIELDS: [(&str, &str, &str, usize); 7] = [
    ("Keyboard layouts", "us,de", "us", 256),
    ("Variants", "dvorak,", "", 256),
    ("XKB options", "grp:alt_shift_toggle", "", 1024),
    ("Repeat rate (Hz)", "0–100", "25", 8),
    ("Repeat delay (ms)", "100–2000", "200", 8),
    ("Mouse speed", "−1 to 1", "0.0", 16),
    ("New profile path", "/absolute/path/input.json", "", 4096),
];
impl InputPanel {
    pub fn new(cx: &mut Context<ControlCenter>) -> Self {
        let fields = FIELDS
            .iter()
            .map(|&(name, placeholder, value, limit)| {
                let f = cx.new(|cx| {
                    TextField::try_new(name, placeholder, value, limit, cx).expect("valid field")
                });
                cx.observe(&f, |_, _, cx| cx.notify()).detach();
                f
            })
            .collect();
        Self {
            fields,
            mouse: false,
            adaptive: true,
        }
    }
    pub fn edited(&self, cx: &App) -> bool {
        self.mouse
            || !self.adaptive
            || self
                .fields
                .iter()
                .zip(FIELDS)
                .any(|(field, (_, _, value, _))| field.read(cx).text() != value)
    }
    fn draft(&self, cx: &Context<ControlCenter>) -> Result<Profile, String> {
        let val = |i: usize| self.fields[i].read(cx).text();
        Profile::from_fields(
            val(0),
            val(1),
            val(2),
            val(3),
            val(4),
            self.mouse.then_some((
                if self.adaptive {
                    Acceleration::Adaptive
                } else {
                    Acceleration::Flat
                },
                val(5),
            )),
        )
    }
    fn field(&self, i: usize) -> Div {
        row()
            .gap_3()
            .child(div().w(px(156.)).child(FIELDS[i].0))
            .child(div().flex_1().min_w(px(0.)).child(self.fields[i].clone()))
    }
}
impl ControlCenter {
    fn review_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.modal.is_open() {
            return;
        }
        match self.input.draft(cx).and_then(|p| {
            Export::review(
                p,
                PathBuf::from(self.input.fields[6].read(cx).text().trim()),
            )
        }) {
            Ok(plan) => {
                self.pending_input = Some(plan);
                self.modal.open(w, cx);
            }
            Err(e) => self.status = e,
        }
        cx.notify();
    }
    fn save_input(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.fixture || self.busy {
            return;
        }
        let Some(plan) = self.pending_input.take() else {
            return;
        };
        self.modal.close(w, cx);
        self.busy = true;
        cx.spawn(async move |weak,cx|{
            let result=cx.background_executor().spawn(async move{
                plan.persist()?;
                Ok::<_,String>(plan.path().to_path_buf())
            }).await;
            let _=weak.update(cx,|v,cx|{
                v.busy=false;
                v.status=match result{
                    Ok(path)=>format!("Validated, saved new input profile: {}. Select it explicitly at next session startup.",path.display()),
                    Err(e)=>e
                };cx.notify();
            });
        }).detach();
        cx.notify();
    }
    pub fn input_page(&self, cx: &mut Context<Self>) -> Div {
        let draft = self.input.draft(cx);
        let valid = draft.is_ok() && !self.input.fields[6].read(cx).text().trim().is_empty();
        col().gap_3()
        .child(section(Icon::Keyboard, "Keyboard")
            .children((0..5).map(|i|self.input.field(i)))
            .child(note("Comma-separated XKB layouts, optional matching variants and options. Repeat rate 0 disables repeat. Layouts are compiled by the compositor during Apply.")))
        .child(section(Icon::Mouse, "Pointer")
            .child(toggle_row("native-mouse","Include session-local mouse acceleration",self.input.mouse).on_click(cx.listener(|v,_,_,cx|{v.input.mouse = !v.input.mouse;cx.notify();})))
            .when(self.input.mouse,|d|d.child(toggle_row("adaptive-mouse","Adaptive acceleration (off = flat)",self.input.adaptive).on_click(cx.listener(|v,_,_,cx|{v.input.adaptive = !v.input.adaptive;cx.notify();}))).child(self.input.field(5)))
            .child(note("Leave mouse options off for a nested session. The outer desktop controls nested mouse acceleration.")))
        .child(section(Icon::Document, "Save a new session profile")
            .child(self.input.field(6))
            .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(if draft.is_ok(){Role::Muted}else{Role::Error})).child(draft.as_ref().err().cloned().unwrap_or_else(||"No existing file is overwritten. Use --input-profile /absolute/file.json when you explicitly start a Baby Dragon session.".into())))
            .child(row().child(action_button("review-input","Review and save",ButtonVariant::Primary,if self.busy{ActionAvailability::Busy}else if valid{ActionAvailability::Ready}else{ActionAvailability::Disabled},cx.listener(|v,_,w,cx|v.review_input(w,cx))))))
    }
    pub fn input_dialog(&self, plan: &Export, cx: &mut Context<Self>) -> Div {
        self.modal.dialog("Review new input profile",540.,col().gap_3()
            .child(plan.path().display().to_string())
            .child(div().bg(bd_gui::canvas_bg()).rounded_md().p_3().text_size(bd_gui::TypeScale::sm()).child(plan.profile().json()))
            .child("Apply compiles the exact keyboard profile with bd-compositor and saves only a new file. No live seat or Plasma settings change.")
            .child(row().justify_end().child(action_button("cancel-input","Cancel",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.cancel(w,cx))))
                .child(action_button("save-input","Apply",ButtonVariant::Primary,if self.fixture{ActionAvailability::Disabled}else{ActionAvailability::Ready},cx.listener(|v,_,w,cx|v.save_input(w,cx))))),
            cx.listener(|v,_,w,cx|v.cancel(w,cx)))
    }
}
