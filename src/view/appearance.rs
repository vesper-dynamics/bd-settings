use super::{ControlCenter, section};
use bd_gui::{
    ActionAvailability, ButtonVariant, DesktopTheme, FontScale, Icon, Role, action_button, col,
    color, note, row, slider, tile, tile_title,
};
use bd_gui::{
    prelude::*,
    ui::{A11yRole, Context, Div, div, px},
};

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
                        .role(A11yRole::Button)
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
        col().gap_3().child(self.scale_card(cx)).child(
            tile()
                .p_3()
                .gap_2()
                .child(
                    row()
                        .justify_between()
                        .child(tile_title(Icon::Contrast, "Colors"))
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
                                    && bd_gui::choose_shared_theme(cx, v.theme_draft).is_ok()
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
                    d.child(bd_gui::banner(error.to_string(), Role::Error))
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
        section(Icon::Document, "Text size")
            .child(preview)
            .child(
                row()
                    .child(
                        slider(
                            "text-size",
                            "Text size",
                            draft.percent() as u8,
                            FontScale::MIN as u8..=FontScale::MAX as u8,
                        )
                        .step(5)
                        .on_change(cx.processor(
                            |v: &mut Self, value: u8, _, cx| {
                                v.scale_before = bd_gui::active_font_scale();
                                v.scale_draft = FontScale::new(value.into())
                                    .expect("slider stays in the supported range");
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .text_right()
                            .text_size(bd_gui::TypeScale::sm())
                            .child(format!("{}%", draft.percent())),
                    ),
            )
            .child(
                row()
                    .justify_end()
                    .child(
                        note(if draft != active {
                            format!("Now {}%. Terminals keep their own size.", active.percent())
                        } else {
                            "Terminals keep their own size.".into()
                        })
                        .flex_1(),
                    )
                    .child(action_button(
                        "scale-reset",
                        "Reset",
                        ButtonVariant::Ghost,
                        available(draft != FontScale::DEFAULT),
                        cx.listener(|v, _, _, cx| {
                            v.scale_before = bd_gui::active_font_scale();
                            v.scale_draft = FontScale::DEFAULT;
                            cx.notify();
                        }),
                    ))
                    .child(action_button(
                        "apply-scale",
                        "Apply text size",
                        ButtonVariant::Primary,
                        available(can_apply),
                        cx.listener(|v, _, _, cx| {
                            if !v.fixture
                                && v.scale_before == bd_gui::active_font_scale()
                                && bd_gui::choose_shared_font_scale(cx, v.scale_draft).is_ok()
                            {
                                v.status =
                                    "Text size change requested; apps update after save.".into();
                            } else {
                                v.status =
                                    "Scale not applied; choose the desired scale again.".into();
                            }
                            cx.notify();
                        }),
                    )),
            )
    }
}
