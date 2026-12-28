use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, DesktopTheme, Role, action_button, card, col, color, row,
    section_label,
};
use gpui::{Context, Div, div, prelude::*, px};

impl ControlCenter {
    pub fn appearance(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let active = bd_gui::active_theme();
        let mut palettes = col().gap_2();
        let columns = if width >= 850. {
            3
        } else if width >= 620. {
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
                        .border_color(color(if selected { Role::Accent } else { Role::Border }))
                        .rounded_lg()
                        .bg(color(Role::Raised))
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
                                        .text_size(px(11.))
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
        let status = bd_gui::theme_sync_error(cx).unwrap_or_else(|| "Other Baby Dragon apps watch the shared palette. Selecting a card only stages a draft.".into());
        col().gap_4()
            .child(card().p_3().child(section_label("Shared color palette")).child(palettes)
                .child(row().pt_2().justify_between().child(div().text_size(px(12.)).text_color(color(Role::Muted)).child(format!("Draft · {}   /   Active · {}",self.theme_draft.label(),active.label())))
                .child(action_button("apply-theme","Apply palette",ButtonVariant::Primary,
                    if allowed {ActionAvailability::Ready} else {ActionAvailability::Disabled},
                    cx.listener(|v,_,_,cx| {
                        if !v.fixture && v.theme_before == bd_gui::active_theme() && bd_gui::choose_shared_theme(cx,v.theme_draft) {
                            v.status="Palette change requested; active palette updates after the shared write succeeds.".into();
                        } else { v.status="Palette not applied; select the desired palette again.".into(); }
                        cx.notify();
                    }))))
                .child(div().text_size(px(12.)).text_color(color(Role::Muted)).child(status)))
            .child(card().p_3().child(section_label("UI font scale"))
                .child(div().text_size(px(18.)).child("Aa   100% · standard type scale"))
                .child(div().text_size(px(12.)).text_color(color(Role::Muted)).child("Read-only. The shared GUI currently uses fixed typography sizes; a suite-wide font-scale setting requires a framework contract.")))
    }
}
