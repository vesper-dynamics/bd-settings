use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, DesktopTheme, FontScale, Role, action_button, col, color,
    row, section_label,
};
use gpui::{Context, Div, div, prelude::*, px};

impl ControlCenter {
    pub fn appearance(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let active = bd_gui::active_theme();
        let mut palettes = col().gap_2();
        let columns = if width >= 1040. {
            3
        } else if width >= 810. {
            2
        } else {
            1
        };
        for chunk in DesktopTheme::ALL.chunks(columns) {
            let mut line = row().gap_2();
            for &theme in chunk {
                let p = theme.palette();
                let selected = self.theme_draft == theme;
                line = line.child(
                    div()
                        .id(("palette", theme as u32))
                        .flex_1()
                        .min_w(px(0.))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if selected {
                            color(Role::Accent)
                        } else {
                            color(Role::Border).opacity(0.4)
                        })
                        .rounded_xl()
                        .bg(color(if selected { Role::Panel } else { Role::Raised }))
                        .hover(|d| d.border_color(color(Role::Accent).opacity(0.6)))
                        .p_3()
                        .tab_index(0)
                        .role(gpui::Role::Button)
                        .aria_selected(selected)
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.theme_draft = theme;
                            v.theme_before = bd_gui::active_theme();
                            cx.notify()
                        }))
                        .child(
                            row()
                                .justify_between()
                                .child(div().child(theme.label()))
                                .child(
                                    div()
                                        .text_size(bd_gui::scale_font(px(11.)))
                                        .text_color(color(Role::Muted))
                                        .child(if theme == active {
                                            "Active"
                                        } else if selected {
                                            "Draft"
                                        } else {
                                            ""
                                        }),
                                ),
                        )
                        .child(
                            row().gap_1().pt_2().children(
                                [p.canvas, p.raised, p.accent, p.success, p.alert]
                                    .into_iter()
                                    .map(|c| div().flex_1().h(px(24.)).rounded_sm().bg(c)),
                            ),
                        ),
                );
            }
            palettes = palettes.child(line);
        }
        let allowed = !self.fixture && self.theme_draft != active && self.theme_before == active;
        let sync_error = bd_gui::theme_sync_error(cx);
        col().gap_4().child(self.scale_card(cx)).child(
            col()
                .gap_2()
                .child(
                    row()
                        .justify_between()
                        .child(section_label("Colors"))
                        .child(action_button(
                            "apply-theme",
                            "Apply palette",
                            ButtonVariant::Primary,
                            if allowed {
                                ActionAvailability::Ready
                            } else {
                                ActionAvailability::Disabled
                            },
                            cx.listener(|v, _, _, cx| {
                                if !v.fixture
                                    && v.theme_before == bd_gui::active_theme()
                                    && bd_gui::choose_shared_theme(cx, v.theme_draft)
                                {
                                    v.status =
                                        "Palette change requested; apps update after save.".into();
                                } else {
                                    v.status =
                                        "Palette not applied; select the desired palette again."
                                            .into();
                                }
                                cx.notify();
                            }),
                        )),
                )
                .child(palettes)
                .when_some(sync_error, |d, error| {
                    d.child(bd_gui::banner(error, Role::Error))
                })
                .when(
                    self.theme_before != active && self.theme_draft != active,
                    |d| {
                        d.child(
                            div()
                                .text_size(bd_gui::TypeScale::sm())
                                .text_color(color(Role::Muted))
                                .child("Palette changed elsewhere. Select again to apply."),
                        )
                    },
                ),
        )
    }
    fn scale_card(&self, cx: &mut Context<Self>) -> Div {
        let active = bd_gui::active_font_scale();
        let draft = self.scale_draft;
        let can_apply = !self.fixture && active != draft && self.scale_before == active;
        let available = |b: bool| {
            if b {
                ActionAvailability::Ready
            } else {
                ActionAvailability::Disabled
            }
        };
        let preview = div()
            .rounded_md()
            .p_3()
            .bg(color(Role::Raised))
            .child(
                div()
                    .text_size(px(18.) * draft.factor())
                    .child("Aa  The quick brown fox"),
            )
            .child(
                div()
                    .text_size(px(13.) * draft.factor())
                    .text_color(color(Role::Muted))
                    .child("App controls and documents"),
            );
        col().gap_2().child(section_label("Text size")).child(preview)
            .child(row().gap_2().flex_wrap()
                .child(action_button("scale-down", "−", ButtonVariant::Secondary, available(draft.percent() > FontScale::MIN), cx.listener(|v,_,_,cx| {
                    let p=v.scale_draft.percent().saturating_sub(5).max(FontScale::MIN);
                    v.scale_before=bd_gui::active_font_scale();
                    v.scale_draft=FontScale::new(p).expect("validated scale");
                    cx.notify();
                })))
                .child(div().text_size(bd_gui::TypeScale::md()).child(format!("{}%",draft.percent())))
                .child(action_button("scale-up", "+", ButtonVariant::Secondary, available(draft.percent() < FontScale::MAX), cx.listener(|v,_,_,cx| {
                    let p=(v.scale_draft.percent()+5).min(FontScale::MAX);
                    v.scale_before=bd_gui::active_font_scale();
                    v.scale_draft=FontScale::new(p).expect("validated scale");
                    cx.notify();
                })))
                .child(action_button("scale-reset", "Reset", ButtonVariant::Ghost, available(draft != FontScale::DEFAULT), cx.listener(|v,_,_,cx| {
                    v.scale_before=bd_gui::active_font_scale();
                    v.scale_draft=FontScale::DEFAULT;
                    cx.notify();
                })))
                .child(div().flex_1())
                .when(draft != active, |d| d.child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child(format!("Current · {}%",active.percent()))))
                .child(action_button("apply-scale","Apply text size",ButtonVariant::Primary,available(can_apply),cx.listener(|v,_,_,cx| {
                    if !v.fixture && v.scale_before == bd_gui::active_font_scale() && bd_gui::choose_shared_font_scale(cx,v.scale_draft) {
                        v.status="Text size change requested; apps update after save.".into();
                    } else {
                        v.status="Scale not applied; choose the desired scale again.".into();
                    }
                    cx.notify();
                }))))
            .child(div().text_size(bd_gui::TypeScale::sm()).text_color(color(Role::Muted)).child("80–150% · shared app text and controls. Terminal fonts and fixed-size labels are unchanged."))
    }
}
