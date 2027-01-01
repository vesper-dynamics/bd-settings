use super::{ControlCenter, section};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, action_button, col, icon_button, icon_view,
    list_row, note, row, slider, toggle_row,
};
use bd_gui::{
    prelude::*,
    ui::{Context, Div, div, px},
};
use bd_settings::model::Intent;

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
    fn ready(&self) -> bool {
        self.available() == ActionAvailability::Ready
    }
    pub fn audio_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(a) = &self.sample.audio else {
            return section(Icon::Speaker, "Sound").child(note(
                "Unavailable. WirePlumber must be running; refresh to try again.",
            ));
        };
        let volume = self
            .wanted_volume
            .as_ref()
            .map_or(a.volume, |(_, value)| u16::from(*value));
        let mute = Intent::Mute {
            expected: a.clone(),
        };
        let speaker = if a.muted {
            Icon::SpeakerMuted
        } else {
            Icon::Speaker
        };
        let mut outputs = section(Icon::Music, "Play sound through");
        for sink in &a.sinks {
            let chosen = sink == &a.default;
            let intent = Intent::DefaultSink {
                expected: a.clone(),
                target: sink.clone(),
            };
            outputs = outputs.child(
                list_row(("sink", sink.id), chosen)
                    .aria_label(sink.name.clone())
                    .py_2()
                    .child(
                        row()
                            .child(div().flex_1().truncate().child(sink.name.clone()))
                            .when(chosen, |d| {
                                d.child(icon_view(Icon::Check, 18., Role::Accent))
                            }),
                    )
                    .when(!chosen, |d| {
                        d.on_click(
                            cx.listener(move |v, _, _, cx| v.apply_audio_now(intent.clone(), cx)),
                        )
                    }),
            );
        }
        col()
            .gap_3()
            .child(
                section(Icon::Speaker, "Sound")
                    .child(note(a.default.name.clone()))
                    .child(
                        row()
                            .child(
                                icon_button(
                                    "mute",
                                    speaker,
                                    if a.muted { "Unmute" } else { "Mute" },
                                    a.muted,
                                )
                                .on_click(cx.listener(
                                    move |v, _, _, cx| v.apply_audio_now(mute.clone(), cx),
                                )),
                            )
                            .child(
                                slider(
                                    ("volume", a.default.serial),
                                    "Volume",
                                    volume.min(100) as u8,
                                    0..=100,
                                )
                                .ink(if a.muted { Role::Muted } else { Role::Accent })
                                .on_change(cx.processor(
                                    |v: &mut Self, value, _, cx| v.set_volume(value, cx),
                                )),
                            )
                            .child(
                                div()
                                    .w(px(44.))
                                    .text_right()
                                    .text_size(bd_gui::TypeScale::sm())
                                    .child(format!("{volume}%")),
                            ),
                    ),
            )
            .child(outputs.child(note(
                "Something already playing may stay on its current output.",
            )))
    }
    pub fn connectivity_page(&self, cx: &mut Context<Self>) -> Div {
        let mut wifi_tile = section(Icon::Network, "Wi-Fi").child(note(format!(
            "Internet: {}",
            self.sample.connectivity.as_deref().unwrap_or("Unknown")
        )));
        match &self.sample.wifi {
            Some(wifi) if wifi.hardware_enabled => {
                let intent = Intent::Wifi {
                    expected: wifi.clone(),
                };
                wifi_tile = wifi_tile.child(
                    toggle_row("wifi", "Wi-Fi", wifi.enabled).when(self.ready(), |d| {
                        d.on_click(cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)))
                    }),
                );
            }
            Some(_) => {
                wifi_tile = wifi_tile.child(note("Wi-Fi is off at the hardware switch."));
            }
            None => wifi_tile = wifi_tile.child(note("NetworkManager is unavailable.")),
        }
        let radio_on = self.sample.wifi.as_ref().is_some_and(|w| w.enabled);
        let usable = if self.fixture || self.wifi_busy || !radio_on {
            ActionAvailability::Disabled
        } else {
            ActionAvailability::Ready
        };
        let mut nearby = section(Icon::Search, "Nearby networks");
        match &self.networks {
            Ok(networks) if networks.is_empty() => {
                nearby = nearby.child(note("No nearby networks. Scan to look again."));
            }
            Ok(networks) => {
                for (index, n) in networks.iter().enumerate() {
                    let target = n.clone();
                    nearby = nearby.child(
                        row()
                            .id(("wifi-network", index))
                            .px_2()
                            .child(icon_view(
                                Icon::Network,
                                18.,
                                if n.active { Role::Accent } else { Role::Muted },
                            ))
                            .child(
                                col()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap_0()
                                    .child(div().truncate().child(n.ssid.clone()))
                                    .child(note(format!(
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
                                icon_view(Icon::Check, 18., Role::Accent).into_any_element()
                            } else {
                                action_button(
                                    "join",
                                    if n.protected() {
                                        "Connect…"
                                    } else {
                                        "Connect"
                                    },
                                    ButtonVariant::Secondary,
                                    usable,
                                    cx.listener(move |v, _, _, cx| v.join_wifi(target.clone(), cx)),
                                )
                                .into_any_element()
                            }),
                    );
                }
            }
            Err(e) => nearby = nearby.child(note(*e)),
        }
        nearby = nearby.child(row().child(action_button(
            "wifi-scan",
            if self.wifi_busy { "Working…" } else { "Scan" },
            ButtonVariant::Secondary,
            usable,
            cx.listener(|v, _, _, cx| v.refresh_wifi(true, cx)),
        )));
        let mut bluetooth = section(Icon::Bluetooth, "Bluetooth");
        if self.sample.bluetooth.is_empty() {
            bluetooth = bluetooth.child(note("No Bluetooth adapter is available."));
        }
        for (i, b) in self.sample.bluetooth.iter().enumerate() {
            let intent = Intent::Bluetooth {
                expected: b.clone(),
            };
            // The kernel's name only helps to tell several adapters apart.
            let name = match b.path.rsplit('/').next() {
                Some(id) if self.sample.bluetooth.len() > 1 => format!("Bluetooth · {id}"),
                _ => "Bluetooth".into(),
            };
            bluetooth = bluetooth.child(div().id(("bluetooth", i)).child(
                toggle_row("power", name, b.powered).when(self.ready(), |d| {
                    d.on_click(cx.listener(move |v, _, w, cx| v.review(intent.clone(), w, cx)))
                }),
            ));
        }
        col()
            .gap_3()
            .child(
                row()
                    .items_stretch()
                    .gap_3()
                    .child(wifi_tile.flex_1())
                    .child(
                        bluetooth
                            .flex_1()
                            .child(note("Pairing is not available yet.")),
                    ),
            )
            .child(nearby)
    }
}
