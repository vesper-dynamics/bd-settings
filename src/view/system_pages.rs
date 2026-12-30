use super::ControlCenter;
use bd_gui::{
    ActionAvailability, ButtonVariant, Role, action_button, card, col, color, progress_bar, row,
    section_label,
};
use bd_settings::model::Intent;
use gpui::{Context, Div, div, prelude::*, px};

fn note(message: &str) -> Div {
    div()
        .text_size(bd_gui::scale_font(px(12.)))
        .text_color(color(Role::Muted))
        .child(message.to_owned())
}
impl ControlCenter {
    fn available(&self) -> ActionAvailability {
        if self.fixture {
            ActionAvailability::Disabled
        } else if self.busy {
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
                                .text_size(bd_gui::scale_font(px(12.)))
                                .child("Default")
                                .into_any_element()
                        } else {
                            action_button(
                                "select-output",
                                "Select",
                                ButtonVariant::Secondary,
                                self.available(),
                                cx.listener(move |v, _, _, cx| {
                                    v.apply_audio_now(intent.clone(), cx)
                                }),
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
        col()
            .gap_3()
            .child(
                card()
                    .p_3()
                    .child(section_label("Default output"))
                    .child(a.default.name.clone())
                    .child(
                        row()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(bd_gui::scale_font(px(26.)))
                                    .child(format!("{}%", a.volume)),
                            )
                            .child(note(if a.muted { "Muted" } else { "Unmuted" })),
                    )
                    .child(progress_bar(f32::from(a.volume) / 100., Role::Accent))
                    .child(
                        row()
                            .gap_2()
                            .flex_wrap()
                            .child(div().w(px(110.)).child(self.volume.clone()))
                            .child("%")
                            .child(action_button(
                                "volume-apply",
                                "Set",
                                ButtonVariant::Primary,
                                if volume.is_some() {
                                    self.available()
                                } else {
                                    ActionAvailability::Disabled
                                },
                                cx.listener(move |v, _, _, cx| {
                                    if let Some(value) = volume {
                                        v.apply_audio_now(
                                            Intent::Volume {
                                                expected: expected.clone(),
                                                value,
                                            },
                                            cx,
                                        );
                                    }
                                }),
                            ))
                            .child(action_button(
                                "mute",
                                if a.muted { "Unmute" } else { "Mute" },
                                ButtonVariant::Secondary,
                                self.available(),
                                cx.listener(move |v, _, _, cx| v.apply_audio_now(mute.clone(), cx)),
                            )),
                    )
                    .child(note("Volume edits are capped at 100%.")),
            )
            .child(
                card()
                    .p_3()
                    .child(section_label("Output devices"))
                    .child(sinks)
                    .child(note(
                        "Currently playing streams may not follow a different default output.",
                    )),
            )
    }
    pub fn connectivity_page(&self, cx: &mut Context<Self>) -> Div {
        let mut network = card().p_3().child(section_label("Wi-Fi")).child(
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
            network = network
                .child(
                    row()
                        .justify_between()
                        .child(if wifi.enabled {
                            "Wi-Fi enabled"
                        } else {
                            "Wi-Fi disabled"
                        })
                        .child(action_button(
                            "wifi",
                            if wifi.enabled { "Turn off" } else { "Turn on" },
                            ButtonVariant::Secondary,
                            if wifi.hardware_enabled {
                                self.available()
                            } else {
                                ActionAvailability::Disabled
                            },
                            cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)),
                        )),
                )
                .child(note(if wifi.hardware_enabled {
                    "Changing Wi-Fi affects all sessions."
                } else {
                    "Hardware radio switch is blocked; cannot change Wi-Fi."
                }));
        } else {
            network = network.child(note(
                "NetworkManager state unavailable; no controls enabled.",
            ));
        }
        network = network.child(
            row()
                .justify_between()
                .items_center()
                .child(section_label("Nearby networks"))
                .child(action_button(
                    "wifi-scan",
                    if self.wifi_busy { "Working…" } else { "Scan" },
                    ButtonVariant::Secondary,
                    if self.fixture
                        || self.wifi_busy
                        || !self.sample.wifi.as_ref().is_some_and(|w| w.enabled)
                    {
                        ActionAvailability::Disabled
                    } else {
                        ActionAvailability::Ready
                    },
                    cx.listener(|v, _, _, cx| v.refresh_wifi(true, cx)),
                )),
        );
        match &self.networks {
            Ok(networks) if networks.is_empty() => {
                network = network.child(note("No nearby networks. Scan to refresh."));
            }
            Ok(networks) => {
                for (index, n) in networks.iter().enumerate() {
                    let target = n.clone();
                    network = network.child(
                        div().id(("wifi-network", index)).child(
                            row()
                                .items_center()
                                .gap_2()
                                .child(bd_gui::icon_view(bd_gui::Icon::Network, 18., Role::Muted))
                                .child(
                                    col()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .child(div().truncate().child(n.ssid.clone()))
                                        .child(note(&format!(
                                            "{}% · {}",
                                            n.signal,
                                            if n.protected() {
                                                n.security.as_str()
                                            } else {
                                                "Open"
                                            }
                                        ))),
                                )
                                .child(if n.active {
                                    div()
                                        .text_color(color(Role::Accent))
                                        .child("Connected")
                                        .into_any_element()
                                } else {
                                    action_button(
                                        "join",
                                        if n.protected() {
                                            "Connect…"
                                        } else {
                                            "Connect"
                                        },
                                        ButtonVariant::Secondary,
                                        if self.fixture
                                            || self.wifi_busy
                                            || !self.sample.wifi.as_ref().is_some_and(|w| w.enabled)
                                        {
                                            ActionAvailability::Disabled
                                        } else {
                                            ActionAvailability::Ready
                                        },
                                        cx.listener(move |v, _, _, cx| {
                                            v.join_wifi(target.clone(), cx)
                                        }),
                                    )
                                    .into_any_element()
                                }),
                        ),
                    );
                }
            }
            Err(e) => network = network.child(note(e)),
        }
        let mut bluetooth = card().p_3().child(section_label("Bluetooth"));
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
                            if b.powered { "Turn off" } else { "Turn on" },
                            ButtonVariant::Secondary,
                            self.available(),
                            cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)),
                        )),
                ),
            );
        }
        col().gap_3().child(network).child(bluetooth.child(note(
            "Pairing and device management are not implemented yet.",
        )))
    }
}
