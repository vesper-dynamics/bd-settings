use super::{ControlCenter, Page};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, canvas_bg, col, color, divider_h,
    drag_spacer, icon_button, icon_view, keyboard_group, resize_grips, row, titlebar_shell,
};
use gpui::{Context, Div, Window, div, prelude::*, px};

impl ControlCenter {
    fn chrome(&self, w: &Window) -> Div {
        let client = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
        let controls = w.window_controls();
        let maximized = w.is_maximized();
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
            .child(drag_spacer(client))
            .when(client, |d| {
                d.when(controls.minimize, |d| {
                    d.child(
                        icon_button("min", Icon::Minimize, "Minimize", false)
                            .on_click(|_, w, _| w.minimize_window()),
                    )
                })
                .when(controls.maximize, |d| {
                    d.child(
                        icon_button(
                            "max",
                            if maximized {
                                Icon::Restore
                            } else {
                                Icon::Maximize
                            },
                            "Maximize or restore",
                            false,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                })
                .child(
                    icon_button("close", Icon::Close, "Close", false)
                        .on_click(|_, w, _| w.remove_window()),
                )
            })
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
            .gap_2()
            .w(px(190.))
            .flex_none()
            .p_3()
            .bg(color(Role::Panel))
            .child(
                div()
                    .text_size(bd_gui::scale_font(px(12.)))
                    .text_color(color(Role::Muted))
                    .child("SETTINGS"),
            );
        for p in Page::ALL {
            sidebar = sidebar.child(
                bd_gui::list_row(p.name(), self.page == p)
                    .tab_index(0)
                    .child(
                        col()
                            .gap_1()
                            .child(div().text_size(bd_gui::scale_font(px(14.))).child(p.name()))
                            .child(
                                div()
                                    .text_size(bd_gui::scale_font(px(11.)))
                                    .text_color(color(Role::Muted))
                                    .child(p.detail()),
                            ),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.page = p;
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
            .size_full()
            .flex()
            .flex_col()
            .bg(canvas_bg())
            .text_size(bd_gui::scale_font(px(16.)))
            .text_color(color(Role::Body))
            .child(self.chrome(w))
            .child(divider_h())
            .child(
                div().flex().flex_1().min_h(px(0.)).child(sidebar).child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(0.))
                        .p_4()
                        .gap_3()
                        .child(
                            row()
                                .justify_between()
                                .gap_2()
                                .child(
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
                                )
                                .child(action_button(
                                    "refresh",
                                    "Refresh",
                                    ButtonVariant::Secondary,
                                    if self.fixture {
                                        ActionAvailability::Disabled
                                    } else if self.busy {
                                        ActionAvailability::Busy
                                    } else {
                                        ActionAvailability::Ready
                                    },
                                    cx.listener(|v, _, _, cx| {
                                        if v.page == Page::Taskbar {
                                            v.taskbar.update(cx, |taskbar, cx| taskbar.refresh(cx));
                                        } else {
                                            v.refresh(cx);
                                        }
                                    }),
                                )),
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
            .child(divider_h())
            .child(
                row()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_size(bd_gui::scale_font(px(12.)))
                            .text_color(color(Role::Muted))
                            .child(self.status.clone()),
                    )
                    .child(
                        div()
                            .text_size(bd_gui::scale_font(px(12.)))
                            .text_color(color(Role::Accent))
                            .child(if self.fixture {
                                "Synthetic fixture · read-only"
                            } else {
                                "Explicit changes only"
                            }),
                    ),
            )
            .children(resize_grips(w))
            .into_any_element()
    }
}
