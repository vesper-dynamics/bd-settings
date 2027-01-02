use super::{ControlCenter, section};
use bd_gui::{
    ActionAvailability, ButtonVariant, Icon, Role, TextField, action_button, col, icon_button,
    icon_view, list_row, note, row, slider, toggle_row,
};
use bd_gui::{
    prelude::*,
    ui::{App, Context, Div, Entity, Focusable, Window, div, px},
};
use bd_settings::{
    model::{Bluetooth, Outcome, Point, Request, State},
    services,
};
use bd_system::network::{AccessPoint, Password, Remember};

/// What a Wi-Fi network still needs from the person.
enum Need {
    Password,
    /// To forget the saved password, which was refused.
    Forgetting,
}
/// The one network of the list that is being joined.
pub struct WifiPanel {
    open: Option<(AccessPoint, Need)>,
    password: Entity<TextField>,
    visible: bool,
    remember: bool,
    /// Type into the form as soon as it is drawn.
    focus: bool,
}
impl WifiPanel {
    pub fn new(cx: &mut Context<ControlCenter>) -> Self {
        let password = cx.new(|cx| {
            let mut field =
                TextField::try_new("Wi-Fi password", "Password", "", 128, cx).expect("valid field");
            field.set_masked(true, cx);
            field
        });
        cx.observe(&password, |_, _, cx| cx.notify()).detach();
        Self {
            open: None,
            password,
            visible: false,
            remember: true,
            focus: false,
        }
    }
    pub fn focus_form(&mut self, w: &mut Window, cx: &mut App) {
        if std::mem::take(&mut self.focus) {
            let field = self.password.read(cx).focus_handle(cx);
            w.focus(&field, cx);
        }
    }
    pub fn edited(&self, cx: &App) -> bool {
        self.open.is_some() && !self.password.read(cx).text().is_empty()
    }
    /// Leave, and keep nothing of the password.
    pub fn close(&mut self, cx: &mut Context<ControlCenter>) {
        self.open = None;
        self.visible = false;
        self.remember = true;
        self.password.update(cx, |field, cx| {
            let _ = field.set_text("", cx);
            field.set_masked(true, cx);
        });
    }
    /// What `point` needs, if it is the open one.
    fn need(&self, point: &AccessPoint) -> Option<&Need> {
        let (open, need) = self.open.as_ref()?;
        (open.ssid == point.ssid && open.interface == point.interface).then_some(need)
    }
}

/// Why there is nothing to control, if so.
fn absence<T>(state: &State<T>) -> Option<String> {
    match state {
        None => Some("Checking…".into()),
        Some(Err(reason)) => Some(services::sentence(reason)),
        Some(Ok(_)) => None,
    }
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
    fn ready(&self) -> bool {
        self.available() == ActionAvailability::Ready
    }
    pub fn audio_page(&self, cx: &mut Context<Self>) -> Div {
        let sound = section(Icon::Speaker, "Sound");
        let outputs = match &self.sample.outputs {
            Some(Ok(outputs)) => outputs,
            state => return sound.child(note(absence(state).unwrap_or_default())),
        };
        let Some(now) = self.output() else {
            return sound.child(note("There is no sound output."));
        };
        let id = now.device.as_ref().map(|device| device.id);
        let volume = match self.wanted_volume {
            Some((wanted, value)) if Some(wanted) == id => u16::from(value),
            _ => now.volume,
        };
        let is_muted = now.is_muted;
        let speaker = if is_muted {
            Icon::SpeakerMuted
        } else {
            Icon::Speaker
        };
        let mut list = section(Icon::Music, "Play sound through");
        for (index, output) in outputs.iter().enumerate() {
            let device = output.device.clone().filter(|_| !output.is_default);
            list = list.child(
                list_row(("output", index), output.is_default)
                    .aria_label(output.name.clone())
                    .py_2()
                    .child(
                        row()
                            .child(div().flex_1().truncate().child(output.name.clone()))
                            .when(output.is_default, |d| {
                                d.child(icon_view(Icon::Check, 18., Role::Accent))
                            }),
                    )
                    .when_some(device, |d, device| {
                        d.on_click(cx.listener(move |v, _, _, cx| {
                            v.act(Request::DefaultOutput(device.clone()), cx)
                        }))
                    }),
            );
        }
        col()
            .gap_3()
            .child(
                sound.child(note(now.name.clone())).child(
                    row()
                        .child(
                            icon_button(
                                "mute",
                                speaker,
                                if is_muted { "Unmute" } else { "Mute" },
                                is_muted,
                            )
                            .when_some(id, |d, id| {
                                d.on_click(cx.listener(move |v, _, _, cx| {
                                    v.act(Request::Mute(id, !is_muted), cx)
                                }))
                            }),
                        )
                        .child(
                            slider("volume", "Volume", volume.min(100) as u8, 0..=100)
                                .ink(if is_muted { Role::Muted } else { Role::Accent })
                                .on_change(cx.processor(|v: &mut Self, value, _, cx| {
                                    v.set_volume(value, cx)
                                })),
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
            .child(list.child(note(
                "Something already playing may stay on its current output.",
            )))
    }

    /// Do something with a Wi-Fi network, which may ask for its password next.
    fn join(
        &mut self,
        point: AccessPoint,
        secret: Option<(Password, Remember)>,
        cx: &mut Context<Self>,
    ) {
        if self.wifi_busy {
            return;
        }
        self.wifi_busy = true;
        self.status = format!("Connecting to {}…", point.ssid);
        let request = Request::Join(point.clone(), secret);
        let success = request.done();
        let done = move |view: &mut Self, result, cx: &mut Context<Self>| {
            view.wifi_busy = false;
            view.status = match result {
                Ok(Outcome::Done) => {
                    view.wifi.close(cx);
                    success
                }
                Ok(Outcome::NeedsPassword) => {
                    view.wifi.close(cx);
                    view.wifi.open = Some((point, Need::Password));
                    view.wifi.focus = true;
                    String::new()
                }
                Ok(Outcome::SavedPasswordRefused) => {
                    view.wifi.close(cx);
                    view.wifi.open = Some((point, Need::Forgetting));
                    "The saved password was not accepted.".into()
                }
                // The form stays, to correct the password.
                Err(error) => services::explain(&error),
            };
        };
        self.ask(request, done, cx);
    }
    fn submit_password(&mut self, cx: &mut Context<Self>) {
        let Some((point, Need::Password)) = &self.wifi.open else {
            return;
        };
        let password = self.wifi.password.read(cx).text();
        if password.is_empty() {
            return;
        }
        let remember = if self.wifi.remember {
            Remember::OnThisComputer
        } else {
            Remember::UntilDisconnected
        };
        let (point, secret) = (point.clone(), Some((Password::new(password), remember)));
        self.join(point, secret, cx);
    }
    fn scan(&mut self, cx: &mut Context<Self>) {
        if self.wifi_busy {
            return;
        }
        self.wifi_busy = true;
        let done = |view: &mut Self, result: Result<Outcome, _>, _: &mut Context<Self>| {
            view.wifi_busy = false;
            view.status = match result {
                Ok(_) => String::new(),
                Err(error) => services::explain(&error),
            };
        };
        self.ask(Request::Scan, done, cx);
    }
    fn password_form(&self, usable: ActionAvailability, cx: &mut Context<Self>) -> Div {
        let (visible, remember) = (self.wifi.visible, self.wifi.remember);
        let empty = self.wifi.password.read(cx).text().is_empty();
        col()
            .p_2()
            .gap_2()
            .on_key_down(cx.listener(|v, event: &bd_gui::ui::KeyDownEvent, w, cx| {
                let field = v.wifi.password.read(cx);
                let typing = field.focus_handle(cx).is_focused(w) && !field.is_composing();
                match event.keystroke.key.as_str() {
                    "enter" if typing => v.submit_password(cx),
                    "escape" => v.wifi.close(cx),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                row().child(self.wifi.password.clone()).child(
                    action_button(
                        "show-password",
                        if visible { "Hide" } else { "Show" },
                        ButtonVariant::Ghost,
                        ActionAvailability::Ready,
                        cx.listener(|v, _, _, cx| {
                            v.wifi.visible = !v.wifi.visible;
                            let masked = !v.wifi.visible;
                            let field = v.wifi.password.clone();
                            field.update(cx, |field, cx| field.set_masked(masked, cx));
                        }),
                    )
                    .aria_label(if visible {
                        "Hide password"
                    } else {
                        "Show password"
                    }),
                ),
            )
            .child(
                toggle_row(
                    "remember-network",
                    "Save on this computer, for everyone who uses it",
                    remember,
                )
                .on_click(cx.listener(|v, _, _, cx| {
                    v.wifi.remember = !v.wifi.remember;
                    cx.notify();
                })),
            )
            .child(
                row()
                    .justify_end()
                    .child(action_button(
                        "cancel-join",
                        "Cancel",
                        ButtonVariant::Secondary,
                        ActionAvailability::Ready,
                        cx.listener(|v, _, _, cx| {
                            v.wifi.close(cx);
                            cx.notify();
                        }),
                    ))
                    .child(action_button(
                        "submit-join",
                        if self.wifi_busy {
                            "Connecting…"
                        } else {
                            "Connect"
                        },
                        ButtonVariant::Primary,
                        if empty {
                            ActionAvailability::Disabled
                        } else {
                            usable
                        },
                        cx.listener(|v, _, _, cx| v.submit_password(cx)),
                    )),
            )
    }
    fn wifi_row(
        &self,
        index: usize,
        point: &Point,
        usable: ActionAvailability,
        cx: &mut Context<Self>,
    ) -> Div {
        let target = point.access_point.clone();
        let need = target.as_ref().and_then(|target| self.wifi.need(target));
        let details = col()
            .flex_1()
            .min_w(px(0.))
            .gap_0()
            .child(div().truncate().child(point.name.clone()))
            .child(note(format!(
                "{}% · {}",
                point.strength,
                point.protection()
            )));
        let ink = if point.is_active {
            Role::Accent
        } else {
            Role::Muted
        };
        let line = row()
            .id(("wifi-network", index))
            .px_2()
            .child(icon_view(Icon::Network, 18., ink))
            .child(details)
            .map(|d| {
                if point.is_active {
                    return d.child(icon_view(Icon::Check, 18., Role::Accent));
                }
                if need.is_some() {
                    return d;
                }
                let usable = if point.can_join() {
                    usable
                } else {
                    ActionAvailability::Disabled
                };
                let target = target.clone();
                let join = cx.listener(move |v: &mut Self, _, _, cx| {
                    if let Some(target) = target.clone() {
                        v.join(target, None, cx);
                    }
                });
                let label = format!("Connect to {}", point.name);
                d.child(
                    action_button("join", "Connect", ButtonVariant::Secondary, usable, join)
                        .aria_label(label),
                )
            });
        col().gap_0().child(line).map(|d| match (need, target) {
            (Some(Need::Password), _) => d.child(self.password_form(usable, cx)),
            (Some(Need::Forgetting), Some(target)) => d.child(
                row()
                    .p_2()
                    .child(
                        div()
                            .flex_1()
                            .child(note("Forget the saved password to enter a new one.")),
                    )
                    .child(action_button(
                        "forget-network",
                        "Forget…",
                        ButtonVariant::Secondary,
                        usable,
                        cx.listener(move |v, _, w, cx| {
                            v.wifi.close(cx);
                            v.review(Request::Forget(target.clone()), w, cx);
                        }),
                    )),
            ),
            _ => d,
        })
    }
    fn bluetooth_tile(&self, now: &Bluetooth, cx: &mut Context<Self>) -> Div {
        let mut tile = section(Icon::Bluetooth, "Bluetooth");
        if now.adapters.is_empty() {
            return tile.child(note("No Bluetooth adapter is available."));
        }
        for (index, adapter) in now.adapters.iter().enumerate() {
            // The address only helps to tell several adapters apart.
            let name = match &adapter.adapter {
                Some(it) if now.adapters.len() > 1 => format!("{} · {}", it.name, it.address),
                _ => "Bluetooth".into(),
            };
            let on = !adapter.is_powered;
            let target = adapter.adapter.clone().filter(|_| self.ready());
            tile = tile.child(div().id(("bluetooth", index)).child(
                toggle_row("power", name, adapter.is_powered).when_some(target, |d, target| {
                    d.on_click(cx.listener(move |v, _, w, cx| {
                        v.review(Request::Bluetooth(target.clone(), on), w, cx)
                    }))
                }),
            ));
        }
        if !now.adapters.iter().any(|adapter| adapter.is_powered) {
            return tile;
        }
        for (index, device) in now.devices.iter().enumerate() {
            let state = match (device.is_connected, device.battery) {
                (true, Some(charge)) => format!("Connected · {charge}%"),
                (true, None) => "Connected".into(),
                (false, _) => "Not connected".into(),
            };
            let (is_connected, target) = (device.is_connected, device.device.clone());
            let act = cx.listener(move |v: &mut Self, _, w: &mut Window, cx| {
                let Some(target) = target.clone() else {
                    return;
                };
                if is_connected {
                    v.review(Request::Disconnect(target), w, cx);
                } else {
                    v.status = format!("Connecting to {}…", target.name);
                    v.act(Request::Connect(target), cx);
                }
            });
            let label = if is_connected {
                "Disconnect…"
            } else {
                "Connect"
            };
            tile = tile.child(
                row()
                    .id(("bluetooth-device", index))
                    .child(
                        col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_0()
                            .child(div().truncate().child(device.name.clone()))
                            .child(note(state)),
                    )
                    .child(
                        action_button(
                            "act",
                            label,
                            ButtonVariant::Secondary,
                            self.available(),
                            act,
                        )
                        .aria_label(format!("{label} {}", device.name)),
                    ),
            );
        }
        tile.child(note("Pairing new devices is not available yet."))
    }
    pub fn connectivity_page(&self, cx: &mut Context<Self>) -> Div {
        let mut wifi_tile = section(Icon::Network, "Wi-Fi");
        let mut nearby = section(Icon::Search, "Nearby networks");
        match &self.sample.wifi {
            Some(Ok(wifi)) => {
                wifi_tile = wifi_tile.child(note(format!("Internet: {}", wifi.reach)));
                let on = !wifi.is_enabled;
                wifi_tile = if wifi.is_switch_on {
                    wifi_tile.child(toggle_row("wifi", "Wi-Fi", wifi.is_enabled).when(
                        self.ready(),
                        |d| {
                            d.on_click(
                                cx.listener(move |v, _, w, cx| v.review(Request::Wifi(on), w, cx)),
                            )
                        },
                    ))
                } else {
                    wifi_tile.child(note("Wi-Fi is off at a switch on the computer."))
                };
                let usable = if self.fixture || !wifi.is_enabled {
                    ActionAvailability::Disabled
                } else if self.wifi_busy {
                    ActionAvailability::Busy
                } else {
                    ActionAvailability::Ready
                };
                if wifi.points.is_empty() {
                    nearby = nearby.child(note("No nearby networks. Scan to look again."));
                }
                for (index, point) in wifi.points.iter().enumerate() {
                    nearby = nearby.child(self.wifi_row(index, point, usable, cx));
                }
                nearby = nearby.child(row().child(action_button(
                    "wifi-scan",
                    if self.wifi_busy { "Working…" } else { "Scan" },
                    ButtonVariant::Secondary,
                    usable,
                    cx.listener(|v, _, _, cx| v.scan(cx)),
                )));
            }
            state => {
                wifi_tile = wifi_tile.child(note(absence(state).unwrap_or_default()));
                nearby = nearby.child(note("Needs NetworkManager."));
            }
        }
        let bluetooth = match &self.sample.bluetooth {
            Some(Ok(now)) => self.bluetooth_tile(now, cx),
            state => section(Icon::Bluetooth, "Bluetooth")
                .child(note(absence(state).unwrap_or_default())),
        };
        col()
            .gap_3()
            .child(
                row()
                    .items_stretch()
                    .gap_3()
                    .child(wifi_tile.flex_1())
                    .child(bluetooth.flex_1()),
            )
            .child(nearby)
    }
}
