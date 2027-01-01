use super::{ControlCenter, section};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, action_button, col, list_row, note, row, toggle_row,
};
use bd_gui::{
    prelude::*,
    ui::{ClipboardItem, Context, Div, div, px},
};

impl ControlCenter {
    pub fn display_page(&self, cx: &mut Context<Self>) -> Div {
        let mut connectors = col().gap_1();
        for (i, d) in self.displays.iter().enumerate() {
            connectors = connectors.child(
                list_row(("display", i), self.connector == i)
                    .child(d.connector.clone())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.connector = i;
                        v.resolution = 0;
                        cx.notify();
                    })),
            );
        }
        let Some(selected) = self.displays.get(self.connector) else {
            return col()
                .gap_3()
                .child(section(Icon::Monitor, "No display found").child(
                    "Refresh to query advertised resolutions. No physical DRM device is opened.",
                ));
        };
        let mut modes = row().flex_wrap().gap_2();
        for (i, mode) in selected.advertised_modes.iter().enumerate() {
            modes = modes.child(
                list_row(("mode", i), self.resolution == i)
                    .child(mode.clone())
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.resolution = i;
                        cx.notify();
                    })),
            );
        }
        let args = bd_settings::display::launcher_args(
            selected,
            selected
                .advertised_modes
                .get(self.resolution)
                .map(String::as_str)
                .unwrap_or(""),
            self.refresh.read(cx).text(),
            self.vrr,
        );
        let preview = args
            .as_ref()
            .map(|a| a.join(" "))
            .unwrap_or_else(|e| e.to_string());
        col().gap_3()
            .child(section(Icon::Monitor, "Connected displays").child(connectors)
                .child(note("Linux sysfs reports connected connectors and advertised resolutions, not the live scanout resolution or refresh.")))
            .child(section(Icon::Settings, "Next session").child(modes)
                .child(row().gap_3().child("Refresh (Hz)").child(div().w(px(120.)).child(self.refresh.clone())))
                .child(toggle_row("vrr","Request VRR (opt-in)",self.vrr).on_click(cx.listener(|v,_,_,cx| {v.vrr = !v.vrr;cx.notify();})))
                .child(note("Typed refresh and VRR support are verified by bd-compositor on native startup; this is not a live display change.")))
            .child(section(Icon::Document, "Startup command")
                .child(div().bg(bd_gui::canvas_bg()).rounded_md().p_3().text_size(bd_gui::scale_font(px(13.))).child(preview))
                .child(row().child(action_button("copy-mode","Copy command",ButtonVariant::Primary,
                    if args.is_ok() && !self.fixture {ActionAvailability::Ready} else {ActionAvailability::Disabled},
                    move |_,_,cx| {
                        if let Ok(args)=&args { cx.write_to_clipboard(ClipboardItem::new_string(args.join(" "))); }
                    })))
                .child(note("Run only from an explicitly logged-in spare text VT with the native session package. No host display, compositor or config is changed here.")))
    }
}
