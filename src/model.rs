//! What the service pages show, and what a person can ask for there.
//!
//! Everything shown keeps the exact bd-system object it came from. An action
//! names that object, so one that was replaced meanwhile is left alone. A
//! fixture has none, and can therefore change nothing.
use bd_system::{
    audio::{self, Direction},
    bluetooth,
    network::{self, Connectivity, Password, Remember, Security},
};

/// `None` until the service has answered, and why it cannot be used.
pub type State<T> = Option<Result<T, String>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub outputs: State<Vec<Output>>,
    pub wifi: State<Wifi>,
    pub bluetooth: State<Bluetooth>,
}
/// A sound output.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: String,
    pub volume: u16,
    pub is_muted: bool,
    pub is_default: bool,
    pub device: Option<audio::Device>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wifi {
    pub is_enabled: bool,
    pub is_switch_on: bool,
    /// How far the connection reaches.
    pub reach: &'static str,
    pub points: Vec<Point>,
}
/// A Wi-Fi network in reach, by its best access point.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub name: String,
    pub strength: u8,
    pub security: Security,
    pub is_active: bool,
    pub access_point: Option<network::AccessPoint>,
}
impl Point {
    pub fn protection(&self) -> &'static str {
        match self.security {
            Security::Open => "Open",
            Security::EnhancedOpen => "Open, encrypted",
            Security::Wep => "WEP, not supported",
            Security::Personal => "WPA2",
            Security::Wpa3Personal => "WPA3",
            Security::Enterprise => "Needs an account, not supported",
        }
    }
    pub fn can_join(&self) -> bool {
        !matches!(self.security, Security::Wep | Security::Enterprise)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Bluetooth {
    pub adapters: Vec<Adapter>,
    /// Paired devices only.
    pub devices: Vec<Device>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub is_powered: bool,
    pub adapter: Option<bluetooth::Adapter>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub is_connected: bool,
    pub battery: Option<u8>,
    pub device: Option<bluetooth::Device>,
}

impl From<audio::Snapshot> for Snapshot {
    fn from(now: audio::Snapshot) -> Self {
        let outputs = now.devices.into_iter();
        let outputs = outputs.filter(|device| device.direction == Direction::Output);
        let outputs = outputs.map(|device| Output {
            name: device.description.clone(),
            volume: device.volume.map_or(0, |v| v.percent().round() as u16),
            is_muted: device.is_muted.unwrap_or(false),
            is_default: device.is_default,
            device: Some(device),
        });
        Self {
            outputs: Some(Ok(outputs.collect())),
            ..Self::default()
        }
    }
}
impl From<network::Snapshot> for Wifi {
    fn from(now: network::Snapshot) -> Self {
        let mut points: Vec<Point> = Vec::new();
        // Strongest first, so the first of a network is its best.
        for found in now.access_points {
            let is_known = points.iter().any(|known| {
                known.access_point.as_ref().is_some_and(|known| {
                    known.ssid == found.ssid
                        && known.interface == found.interface
                        && known.security == found.security
                })
            });
            if is_known || found.ssid.as_bytes().is_empty() {
                continue;
            }
            points.push(Point {
                name: found.ssid.to_string(),
                strength: found.strength_percent,
                security: found.security,
                is_active: found.is_active,
                access_point: Some(found),
            });
        }
        Self {
            is_enabled: now.is_wifi_enabled,
            is_switch_on: now.is_wifi_switch_on,
            reach: match now.connectivity {
                Connectivity::Full => "Online",
                Connectivity::Limited => "Limited",
                Connectivity::Portal => "Sign-in needed",
                Connectivity::None => "No internet",
                Connectivity::Unknown => "Unknown",
            },
            points,
        }
    }
}
impl From<bluetooth::Snapshot> for Bluetooth {
    fn from(now: bluetooth::Snapshot) -> Self {
        let adapters = now.adapters.into_iter().map(|adapter| Adapter {
            is_powered: adapter.is_powered,
            adapter: Some(adapter),
        });
        let paired = now.devices.into_iter().filter(|device| device.is_paired);
        Self {
            adapters: adapters.collect(),
            devices: paired
                .map(|device| Device {
                    name: device.name.clone(),
                    is_connected: device.is_connected,
                    battery: device.battery_percent,
                    device: Some(device),
                })
                .collect(),
        }
    }
}

/// One change a person asked for.
#[derive(Clone, Debug)]
pub enum Request {
    Volume(audio::Id, u8),
    Mute(audio::Id, bool),
    DefaultOutput(audio::Device),
    Wifi(bool),
    Scan,
    /// Use the saved network, or join a new one. Without a needed password the
    /// answer is [`Outcome::NeedsPassword`].
    Join(network::AccessPoint, Option<(Password, Remember)>),
    /// Delete what is saved about this network.
    Forget(network::AccessPoint),
    Bluetooth(bluetooth::Adapter, bool),
    Connect(bluetooth::Device),
    Disconnect(bluetooth::Device),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Nothing was done: the network is new and protected.
    NeedsPassword,
    /// The network is saved with a password that is not accepted now.
    SavedPasswordRefused,
}
impl Request {
    /// What to review before it happens.
    pub fn description(&self) -> String {
        match self {
            Self::Wifi(true) => "Turn Wi-Fi on for the whole computer. \
                NetworkManager may reconnect saved networks."
                .into(),
            Self::Wifi(false) => "Turn Wi-Fi off for the whole computer. \
                Wireless connections end."
                .into(),
            Self::Bluetooth(_, true) => "Turn Bluetooth on. Known devices may reconnect.".into(),
            Self::Bluetooth(_, false) => {
                "Turn Bluetooth off. Connected devices, also a mouse or keyboard, disconnect."
                    .into()
            }
            Self::Disconnect(device) => format!(
                "Disconnect {}. Make sure you can still control the computer.",
                device.name
            ),
            Self::Forget(point) => format!(
                "Forget {} and its saved password. Connecting again asks for it.",
                point.ssid
            ),
            request => request.done(),
        }
    }
    /// What to say when it worked.
    pub fn done(&self) -> String {
        match self {
            // The controls themselves show these.
            Self::Volume(..) | Self::Mute(..) => String::new(),
            Self::DefaultOutput(device) => format!("Sound plays through {}.", device.description),
            Self::Wifi(on) => format!("Wi-Fi is {}.", if *on { "on" } else { "off" }),
            Self::Scan => "Looked for networks.".into(),
            Self::Join(point, _) => format!("Connected to {}.", point.ssid),
            Self::Forget(point) => format!("{} is no longer saved.", point.ssid),
            Self::Bluetooth(_, on) => {
                format!("Bluetooth is {}.", if *on { "on" } else { "off" })
            }
            Self::Connect(device) => format!("{} is connected.", device.name),
            Self::Disconnect(device) => format!("{} is disconnected.", device.name),
        }
    }
}

/// Synthetic state for pictures and tests: never real names.
pub fn fixture() -> Snapshot {
    let output = |name: &str, volume, is_default| Output {
        name: name.into(),
        volume,
        is_muted: false,
        is_default,
        device: None,
    };
    let point = |name: &str, strength, security, is_active| Point {
        name: name.into(),
        strength,
        security,
        is_active,
        access_point: None,
    };
    let device = |name: &str, is_connected, battery| Device {
        name: name.into(),
        is_connected,
        battery,
        device: None,
    };
    Snapshot {
        outputs: Some(Ok(vec![
            output("Speakers · Studio", 65, true),
            output("Headphones · USB", 40, false),
        ])),
        wifi: Some(Ok(Wifi {
            is_enabled: true,
            is_switch_on: true,
            reach: "Online",
            points: vec![
                point("Studio Wi-Fi", 91, Security::Personal, true),
                point("Guest", 62, Security::Open, false),
                point("Workshop", 44, Security::Wpa3Personal, false),
            ],
        })),
        bluetooth: Some(Ok(Bluetooth {
            adapters: vec![Adapter {
                is_powered: true,
                adapter: None,
            }],
            devices: vec![
                device("Headphones", true, Some(80)),
                device("Keyboard", false, None),
            ],
        })),
    }
}
