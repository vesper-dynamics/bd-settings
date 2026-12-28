use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, Role, action_button, card, col, color, progress_bar, row,
    section_label,
};
use bd_settings::model::Intent;
use gpui::{Context, Div, div, prelude::*, px};

fn note(message: &str) -> Div {
    div()
        .text_size(px(12.))
        .text_color(color(Role::Muted))
        .child(message.to_owned())
}
impl ControlCenter {
    fn available(&self) -> ActionAvailability {
        if self.busy {
            ActionAvailability::Busy
        } else {
            ActionAvailability::Ready
        }
    }
    pub fn audio_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(a) = &self.sample.audio else {
            return card().p_3().child(section_label("Audio unavailable")).child(note("WirePlumber must be running with wpctl list / inspect support. Refresh to try again."));
        };
        let volume = self
            .volume
            .read(cx)
            .text()
            .parse::<u8>()
            .ok()
            .filter(|v| *v <= 100 && u16::from(*v) != a.volume);
        let mut sinks = col().gap_1();
        for sink in &a.sinks {
            let default = sink == &a.default;
            let intent = Intent::DefaultSink {
                expected: a.clone(),
                target: sink.clone(),
            };
            sinks = sinks.child(
                div().id(("sink", sink.id)).child(
                    row()
                        .gap_2()
                        .justify_between()
                        .child(div().flex_1().truncate().child(sink.name.clone()))
                        .child(if default {
                            div()
                                .text_color(color(Role::Accent))
                                .text_size(px(12.))
                                .child("Default")
                                .into_any_element()
                        } else {
                            action_button(
                                "select-output",
                                "Review default",
                                ButtonVariant::Secondary,
                                self.available(),
                                cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)),
                            )
                            .into_any_element()
                        }),
                ),
            );
        }
        let expected = a.clone();
        let mute = Intent::Mute {
            expected: a.clone(),
        };
        col().gap_3()
            .child(card().p_3().child(section_label("Default output")).child(a.default.name.clone())
                .child(row().justify_between().child(div().text_size(px(26.)).child(format!("{}%",a.volume))).child(note(if a.muted {"Muted"} else {"Unmuted"})))
                .child(progress_bar(f32::from(a.volume)/100.,Role::Accent))
                .child(row().gap_2().flex_wrap().child(div().w(px(110.)).child(self.volume.clone())).child("%")
                    .child(action_button("volume-review","Review volume",ButtonVariant::Primary,
                        if volume.is_some(){self.available()}else{ActionAvailability::Disabled}, cx.listener(move |v,_,w,cx| {
                            if let Some(value)=volume { v.review(Intent::Volume{expected:expected.clone(),value},w,cx); }
                        })))
                    .child(action_button("mute-review",if a.muted{"Review unmute"}else{"Review mute"},ButtonVariant::Secondary,self.available(),cx.listener(move |v,_,w,cx|v.review(mute.clone(),w,cx)))))
                .child(note("Volume edits are capped at 100%. Review compares the observed default sink, serial, volume and mute before applying.")))
            .child(card().p_3().child(section_label("Output devices")).child(sinks).child(note("Changing the default is deliberate; currently playing streams may not follow.")))
    }
    pub fn connectivity_page(&self, cx: &mut Context<Self>) -> Div {
        let mut network = card().p_3().child(section_label("NetworkManager")).child(
            row()
                .justify_between()
                .child("Internet connectivity")
                .child(
                    self.sample
                        .connectivity
                        .clone()
                        .unwrap_or_else(|| "Unknown".into()),
                ),
        );
        if let Some(wifi) = &self.sample.wifi {
            let intent = Intent::Wifi {
                expected: wifi.clone(),
            };
            network=network.child(row().justify_between().child(if wifi.enabled{"Wi-Fi enabled"}else{"Wi-Fi disabled"})
                .child(action_button("wifi",if wifi.enabled{"Review turn off"}else{"Review turn on"},ButtonVariant::Secondary,
                    if wifi.hardware_enabled {self.available()} else {ActionAvailability::Disabled},
                    cx.listener(move |v,_,w,cx|v.review(intent.clone(),w,cx)))))
                .child(note(if wifi.hardware_enabled {"Wi-Fi radio changes affect the whole system, including other desktop sessions. Explicit confirmation required."}else{"Hardware radio switch is blocked; cannot change Wi-Fi."}));
        } else {
            network = network.child(note(
                "NetworkManager state unavailable; no controls enabled.",
            ));
        }
        let mut bluetooth = card().p_3().child(section_label("Bluetooth adapters"));
        if self.sample.bluetooth.is_empty() {
            bluetooth = bluetooth.child(note(
                "No accessible running BlueZ adapter. No service is started.",
            ));
        }
        for (i, b) in self.sample.bluetooth.iter().enumerate() {
            let intent = Intent::Bluetooth {
                expected: b.clone(),
            };
            bluetooth = bluetooth.child(
                div().id(("bluetooth", i)).child(
                    row()
                        .justify_between()
                        .child(format!(
                            "{} · {}",
                            b.path.rsplit('/').next().unwrap_or("adapter"),
                            if b.powered { "On" } else { "Off" }
                        ))
                        .child(action_button(
                            "power",
                            if b.powered {
                                "Review turn off"
                            } else {
                                "Review turn on"
                            },
                            ButtonVariant::Secondary,
                            self.available(),
                            cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)),
                        )),
                ),
            );
        }
        col().gap_3().child(network).child(bluetooth.child(note("A power change targets one reviewed adapter, may disconnect devices, and uses normal system policy. No pairing or credential access.")))
    }
    pub fn shortcuts_page(&self) -> Div {
        let rows = [
            ("Super + Space", "Open launcher"),
            ("Super + Enter", "Launch terminal"),
            ("Super + Q", "Close focused window"),
            ("Super + F", "Toggle fullscreen"),
            ("Alt + Tab", "Cycle windows"),
            ("Super + Left / Right", "Snap window left / right"),
            ("Super + Up / Down", "Maximize / minimize"),
            ("Super + 1–4", "Switch workspace"),
            ("Super + Shift + 1–4", "Move window to workspace"),
            ("Ctrl + Alt + Esc", "Exit native session only"),
            ("Ctrl + Alt + Fn", "Switch VT in native session"),
        ];
        card().p_3().child(section_label("Built-in bd-compositor bindings"))
            .child(note("Read-only. The compositor has no runtime keybinding configuration yet. Launcher/terminal and native shortcuts require their corresponding backend or launch options."))
            .children(rows.into_iter().map(|(key,action)|row().py_2().justify_between().child(action).child(bd_gui::kbd(key))))
    }
}
