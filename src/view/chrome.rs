use super::{ControlCenter, Page};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, canvas_bg, col, color, divider_h,
    drag_spacer, header_window_buttons, icon_view, keyboard_group, resize_grips, row,
    titlebar_shell,
};
use gpui::{Context, Div, Window, div, prelude::*, px};

impl ControlCenter {
    fn chrome(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        titlebar_shell()
            .child(
                row()
                    .gap_2()
                    .h_full()
                    .px_2()
                    .child(icon_view(Icon::Settings, 18., Role::Accent))
                    .child("Settings")
                    .when(client, |d| {
                        d.on_mouse_down(gpui::MouseButton::Left, |e, w, _| {
                            if e.click_count == 2 {
                                w.zoom_window()
                            } else {
                                w.start_window_move()
                            }
                        })
                        .on_mouse_down(gpui::MouseButton::Right, |e, w, _| {
                            w.show_window_menu(e.position)
                        })
                    }),
            )
            .when(!self.fixture, |d| {
                d.child(action_button(
                    "refresh",
                    if self.busy {
                        "Refreshing…"
                    } else {
                        "Refresh"
                    },
                    ButtonVariant::Ghost,
                    if self.busy {
                        ActionAvailability::Busy
                    } else {
                        ActionAvailability::Ready
                    },
                    cx.listener(|v, _, _, cx| {
                        if v.page == Page::Taskbar {
                            v.taskbar.update(cx, |taskbar, cx| taskbar.refresh(cx));
                        } else {
                            v.refresh(true, cx);
                            if v.page == Page::Connectivity {
                                v.refresh_wifi(false, cx);
                            }
                        }
                    }),
                ))
            })
            .child(drag_spacer(client))
            .child(header_window_buttons(w, |_, w, _| w.remove_window()))
    }
    fn dialog(&self, cx: &mut Context<Self>) -> Div {
        if let Some(plan) = &self.pending_wallpaper {
            return self.wallpaper_dialog(plan, cx);
        }
        if let Some(plan) = &self.pending_input {
            return self.input_dialog(plan, cx);
        }
        if let Some(plan) = &self.pending_shortcuts {
            return self.shortcut_dialog(plan, cx);
        }
        self.modal.dialog("Apply reviewed change?",540.,col().gap_3()
            .child(self.pending.as_ref().map_or(String::new(),|i|i.description()))
            .child("This affects the live system service, not just the Baby Dragon window. The observed target is checked again before Apply.")
            .child(row().justify_end().child(action_button("cancel","Cancel",ButtonVariant::Secondary,ActionAvailability::Ready,cx.listener(|v,_,w,cx|v.cancel(w,cx))))
                .child(action_button("apply","Apply",ButtonVariant::Primary,if self.fixture{ActionAvailability::Disabled}else{ActionAvailability::Ready}, cx.listener(|v,_,w,cx|v.apply(w,cx))))),
            cx.listener(|v,_,w,cx|v.cancel(w,cx)))
    }
}
impl gpui::Render for ControlCenter {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.modal.is_open() {
            return div()
                .relative()
                .size_full()
                .bg(canvas_bg())
                .child(self.dialog(cx))
                .children(resize_grips(w))
                .into_any_element();
        }
        let mut sidebar = col()
            .id("settings-categories")
            .min_h(px(0.))
            .overflow_y_scroll()
            .gap_1()
            .w(px(190.))
            .flex_none()
            .p_3()
            .bg(color(Role::Panel));
        for p in Page::ALL {
            sidebar = sidebar.child(
                bd_gui::list_row(p.name(), self.page == p)
                    .tab_index(0)
                    .role(gpui::Role::Button)
                    .aria_label(p.name())
                    .aria_selected(self.page == p)
                    .child(div().text_size(bd_gui::scale_font(px(14.))).child(p.name()))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.page = p;
                        if p == Page::Connectivity {
                            v.refresh_wifi(false, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let body = match self.page {
            Page::Taskbar => col().size_full().child(self.taskbar.clone()),
            Page::Bundles => self.bundle_page(cx),
            Page::Appearance => self.appearance(f32::from(w.viewport_size().width), cx),
            Page::Wallpaper => self.wallpaper_page(cx),
            Page::Display => self.display_page(cx),
            Page::Input => self.input_page(cx),
            Page::Audio => self.audio_page(cx),
            Page::Connectivity => self.connectivity_page(cx),
            Page::Shortcuts => self.shortcuts_page(cx),
        };
        keyboard_group(div().relative())
            .when(
                matches!(w.window_decorations(), gpui::Decorations::Client { .. })
                    && !w.is_maximized()
                    && !w.is_fullscreen(),
                |d| d.rounded_xl().overflow_hidden(),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(canvas_bg())
            .text_size(bd_gui::scale_font(px(16.)))
            .text_color(color(Role::Body))
            .child(self.chrome(w, cx))
            // Keep the page geometry aligned with its existing taskbar controls.
            .when(self.page == Page::Taskbar, |d| d.child(divider_h()))
            .child(
                div().flex().flex_1().min_h(px(0.)).child(sidebar).child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(0.))
                        .p_4()
                        .gap_3()
                        .child(
                            row().justify_between().gap_2().child(
                                col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(bd_gui::scale_font(px(22.)))
                                            .child(self.page.name()),
                                    )
                                    .child(
                                        div()
                                            .text_size(bd_gui::scale_font(px(12.)))
                                            .text_color(color(Role::Muted))
                                            .child(self.page.detail()),
                                    ),
                            ),
                        )
                        .child(
                            div()
                                .id("page-scroll")
                                .flex_1()
                                .min_h(px(0.))
                                .when(self.page != Page::Taskbar, |d| d.overflow_y_scroll())
                                .pr_2()
                                .child(body),
                        ),
                ),
            )
            .when(
                !self.status.is_empty() || self.fixture || self.page == Page::Taskbar,
                |d| {
                    d.child(divider_h()).child(
                        row()
                            .px_3()
                            .py_2()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(bd_gui::scale_font(px(12.)))
                                    .text_color(color(Role::Muted))
                                    .child(
                                        if self.status.is_empty() && self.page == Page::Taskbar {
                                            "Save to apply taskbar changes.".to_owned()
                                        } else {
                                            self.status.clone()
                                        },
                                    ),
                            )
                            .when(self.fixture, |d| {
                                d.child(
                                    div()
                                        .text_size(bd_gui::scale_font(px(12.)))
                                        .text_color(color(Role::Muted))
                                        .child("Fixture · read-only"),
                                )
                            }),
                    )
                },
            )
            .children(resize_grips(w))
            .into_any_element()
    }
}
