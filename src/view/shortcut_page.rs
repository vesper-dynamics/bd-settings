//! Draft-only keybinding editor; normalizing validator belongs to compositor.
use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, Role, TextField, action_button, card, col, color, row,
    section_label,
};
use bd_settings::shortcuts::{self, Config, Loaded, Plan};
use gpui::{AppContext, Context, Div, Window, div, prelude::*, px};

impl ControlCenter {
    pub fn accept_shortcuts(&mut self, state: Result<Loaded, String>, cx: &mut Context<Self>) {
        self.shortcut_fields.clear();
        if let Ok(loaded) = &state {
            for action in &loaded.schema.actions {
                let current = loaded
                    .current
                    .bindings
                    .get(action)
                    .cloned()
                    .unwrap_or_default();
                let name = shortcuts::label(action).to_owned();
                let field = cx.new(move |cx| {
                    TextField::new(name, "Super+Key", current, 32, cx)
                        .expect("bounded shortcut field")
                });
                cx.observe(&field, |_, _, cx| cx.notify()).detach();
                self.shortcut_fields.insert(action.clone(), field);
            }
        }
        self.shortcut_state = state;
        cx.notify();
    }
    fn draft(&self, cx: &Context<Self>) -> Result<Config, String> {
        let loaded = self.shortcut_state.as_ref().map_err(Clone::clone)?;
        let draft = Config {
            version: loaded.schema.version,
            bindings: self
                .shortcut_fields
                .iter()
                .map(|(a, field)| (a.clone(), field.read(cx).text().trim().to_owned()))
                .collect(),
        };
        loaded.schema.validate(&draft)?;
        Ok(draft)
    }
    fn review_shortcuts(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.pending.is_some() || self.pending_shortcuts.is_some() {
            return;
        }
        let result = (|| {
            let draft = self.draft(cx)?;
            self.shortcut_state
                .as_ref()
                .map_err(Clone::clone)?
                .review(draft)
        })();
        match result {
            Ok(plan) => {
                self.pending_shortcuts = Some(plan);
                self.modal.open(w, cx);
            }
            Err(error) => self.status = error,
        }
        cx.notify();
    }
    fn apply_shortcuts(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.fixture || self.busy {
            return;
        }
        let Some(plan) = self.pending_shortcuts.take() else {
            return;
        };
        self.modal.close(w, cx);
        self.busy = true;
        cx.spawn(async move |weak,cx|{
            let result=cx.background_executor().spawn(async move{
                plan.persist()?;
                Ok::<Result<Loaded,String>,String>(shortcuts::load())
            }).await;
            let _=weak.update(cx,|v,cx|{
                v.busy=false;
                match result {
                    Ok(loaded)=>{
                        v.accept_shortcuts(loaded,cx);
                        v.status="Shortcut configuration saved. Restart the Baby Dragon session to activate it.".into();
                    },
                    Err(error)=>v.status=error,
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
    fn reset_shortcut_draft(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if let Ok(loaded) = &self.shortcut_state {
            for (action, field) in &self.shortcut_fields {
                if let Some(chord) = loaded.schema.defaults.bindings.get(action) {
                    field.update(cx, |f, cx| {
                        let _ = f.set_text(chord.clone(), cx);
                    });
                }
            }
        }
        cx.notify();
    }
    pub fn shortcuts_page(&self, cx: &mut Context<Self>) -> Div {
        let Ok(loaded) = &self.shortcut_state else {
            return card().p_3().child(section_label("Shortcut editor unavailable"))
                .child(self.shortcut_state.as_ref().err().cloned().unwrap_or_default())
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("Update bd-compositor and Refresh. No inferred schema or settings writes are attempted."));
        };
        let draft = self.draft(cx);
        let changed = draft.as_ref().is_ok_and(|d| d != &loaded.current);
        let explanation = match &draft {
            Ok(_) if changed => "Draft valid. Review changes before saving.".into(),
            Ok(_) => "No changes relative to the loaded config.".into(),
            Err(e) => e.clone(),
        };
        let mut rows = col().gap_2();
        for action in &loaded.schema.actions {
            let Some(field) = self.shortcut_fields.get(action) else {
                continue;
            };
            rows = rows.child(
                row()
                    .gap_3()
                    .child(div().flex_1().child(shortcuts::label(action).to_owned()))
                    .child(
                        div()
                            .w(px(128.))
                            .text_size(bd_gui::TypeScale::sm())
                            .text_color(color(Role::Muted))
                            .child(
                                loaded
                                    .current
                                    .bindings
                                    .get(action)
                                    .cloned()
                                    .unwrap_or_default(),
                            ),
                    )
                    .child(div().w(px(164.)).child(field.clone())),
            );
        }
        col().gap_3()
            .child(card().p_3().child(section_label("Global shortcuts · next Baby Dragon session"))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child(
                    if loaded.persisted{"Loaded saved config. It may differ from the current session's active shortcuts."}else{"Default bindings; no custom settings file exists."}))
                .child(row().gap_3().child(div().flex_1().text_color(color(Role::Muted)).text_size(bd_gui::TypeScale::sm()).child("Action"))
                    .child(div().w(px(128.)).text_color(color(Role::Muted)).text_size(bd_gui::TypeScale::sm()).child("Saved / default"))
                    .child(div().w(px(164.)).text_color(color(Role::Muted)).text_size(bd_gui::TypeScale::sm()).child("Draft")))
                .child(rows)
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(if draft.is_err(){Role::Error}else{Role::Muted})).child(explanation))
                .child(row().justify_end()
                    .child(action_button("shortcut-reset","Draft defaults",ButtonVariant::Secondary,
                        if self.busy{ActionAvailability::Busy}else{ActionAvailability::Ready},cx.listener(|v,_,_,cx|v.reset_shortcut_draft(cx))))
                    .child(action_button("shortcut-review","Review bindings",ButtonVariant::Primary,
                        if self.busy{ActionAvailability::Busy}else if changed{ActionAvailability::Ready}else{ActionAvailability::Disabled},
                        cx.listener(|v,_,w,cx|v.review_shortcuts(w,cx)))))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("Use Super or Alt with A–Z, Space, Enter, Tab or arrow key names. Exact capitalization. Duplicate bindings are rejected. Refresh discards the unsaved draft.")))
            .child(card().p_3().child(section_label("Reserved / immutable"))
                .children(loaded.schema.reserved.iter().map(|r|row().py_1().child(bd_gui::kbd(r.clone()))))
                .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("Workspace switching, overview, tiling, media and recovery/VT keys cannot be edited here.")))
    }
    pub fn shortcut_dialog(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        self.modal.dialog("Review shortcut configuration",540.,col().gap_3()
            .children(plan.changes().into_iter().map(|s|div().child(s)))
            .child("Apply validates the exact reviewed binding set using bd-compositor and atomically saves the config only if it has not changed. Restart Baby Dragon to activate. No running session is modified.")
            .child(row().justify_end().child(action_button("cancel-shortcut","Cancel",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.cancel(w,cx))))
                .child(action_button("apply-shortcut","Apply",ButtonVariant::Primary,
                    if self.fixture{ActionAvailability::Disabled}else{ActionAvailability::Ready},cx.listener(|v,_,w,cx|v.apply_shortcuts(w,cx))))),
            cx.listener(|v,_,w,cx|v.cancel(w,cx)))
    }
}
