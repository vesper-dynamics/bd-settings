//! Pure reviewed intents, identity checks and a disposable synthetic fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sink {
    pub id: u32,
    pub serial: u64,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    pub default: Sink,
    pub volume: u16,
    pub muted: bool,
    pub sinks: Vec<Sink>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wifi {
    pub owner: String,
    pub enabled: bool,
    pub hardware_enabled: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bluetooth {
    pub owner: String,
    pub path: String,
    /// Retained only in memory for stale-target refusal. Never shown or logged.
    pub address: String,
    pub powered: bool,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub audio: Option<Audio>,
    pub wifi: Option<Wifi>,
    pub connectivity: Option<String>,
    pub bluetooth: Vec<Bluetooth>,
}
#[derive(Clone)]
pub enum Intent {
    Volume { expected: Audio, value: u8 },
    Mute { expected: Audio },
    DefaultSink { expected: Audio, target: Sink },
    Wifi { expected: Wifi },
    Bluetooth { expected: Bluetooth },
}
impl Intent {
    pub fn description(&self) -> String {
        match self {
            Self::Volume { expected, value } => format!(
                "Change {} from {}% to {value}%.",
                expected.default.name, expected.volume
            ),
            Self::Mute { expected } => format!(
                "{} {}.",
                if expected.muted { "Unmute" } else { "Mute" },
                expected.default.name
            ),
            Self::DefaultSink { target, .. } => format!(
                "Make {} the default output device. Current streams may not follow.",
                target.name
            ),
            Self::Wifi { expected } => format!(
                "Turn Wi-Fi {} system-wide. {}.",
                if expected.enabled { "off" } else { "on" },
                if expected.enabled {
                    "Wireless connections may be disconnected"
                } else {
                    "NetworkManager may reconnect configured networks"
                }
            ),
            Self::Bluetooth { expected } => format!(
                "Turn Bluetooth {} for {}. {}.",
                if expected.powered { "off" } else { "on" },
                expected.path.rsplit('/').next().unwrap_or("adapter"),
                if expected.powered {
                    "Connected devices may disconnect"
                } else {
                    "Devices may reconnect"
                }
            ),
        }
    }
    /// Confirm the requested post-state against a fresh read, never just exit status.
    pub fn applied(&self, current: &Snapshot) -> bool {
        match self {
            Self::Volume { expected, value } => current
                .audio
                .as_ref()
                .is_some_and(|a| a.default == expected.default && a.volume == u16::from(*value)),
            Self::Mute { expected } => current
                .audio
                .as_ref()
                .is_some_and(|a| a.default == expected.default && a.muted != expected.muted),
            Self::DefaultSink { target, .. } => {
                current.audio.as_ref().is_some_and(|a| &a.default == target)
            }
            Self::Wifi { expected } => current
                .wifi
                .as_ref()
                .is_some_and(|w| w.owner == expected.owner && w.enabled != expected.enabled),
            Self::Bluetooth { expected } => current.bluetooth.iter().any(|b| {
                b.owner == expected.owner
                    && b.path == expected.path
                    && b.address == expected.address
                    && b.powered != expected.powered
            }),
        }
    }
    /// Never apply against an unavailable, replaced or stale target.
    pub fn validate(&self, current: &Snapshot) -> bool {
        match self {
            Self::Volume { expected, value } => {
                *value <= 100
                    && current.audio.as_ref().is_some_and(|a| {
                        a.default == expected.default
                            && a.volume == expected.volume
                            && a.muted == expected.muted
                    })
            }
            Self::Mute { expected } => current.audio.as_ref().is_some_and(|a| {
                a.default == expected.default
                    && a.volume == expected.volume
                    && a.muted == expected.muted
            }),
            Self::DefaultSink { expected, target } => {
                target != &expected.default
                    && expected.sinks.contains(target)
                    && current
                        .audio
                        .as_ref()
                        .is_some_and(|a| a.default == expected.default && a.sinks.contains(target))
            }
            Self::Wifi { expected } => {
                expected.hardware_enabled && current.wifi.as_ref() == Some(expected)
            }
            Self::Bluetooth { expected } => current.bluetooth.contains(expected),
        }
    }
}

pub fn fixture() -> Snapshot {
    let output = Sink {
        id: 50,
        serial: 111,
        name: "Speakers · Studio".into(),
    };
    Snapshot {
        audio: Some(Audio {
            default: output.clone(),
            volume: 65,
            muted: false,
            sinks: vec![
                output,
                Sink {
                    id: 70,
                    serial: 222,
                    name: "Headphones · USB".into(),
                },
            ],
        }),
        wifi: Some(Wifi {
            owner: ":1.12".into(),
            enabled: true,
            hardware_enabled: true,
        }),
        connectivity: Some("Online".into()),
        bluetooth: vec![Bluetooth {
            owner: ":1.13".into(),
            path: "/org/bluez/hci0".into(),
            address: "00:00:00:00:00:00".into(),
            powered: true,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_effect_rejects_changes_in_identity_or_observed_value() {
        let original = fixture();
        let audio = original.audio.clone().unwrap();
        let v = Intent::Volume {
            expected: audio.clone(),
            value: 80,
        };
        assert!(v.validate(&original));
        assert!(
            !Intent::Volume {
                expected: audio.clone(),
                value: 101
            }
            .validate(&original)
        );
        let mut other = original.clone();
        other.audio.as_mut().unwrap().default.serial += 1;
        assert!(!v.validate(&other));
        other = original.clone();
        other.audio.as_mut().unwrap().volume += 1;
        assert!(!v.validate(&other));
        let default = Intent::DefaultSink {
            expected: audio.clone(),
            target: audio.sinks[1].clone(),
        };
        assert!(default.validate(&original));
        other.audio.as_mut().unwrap().sinks[1].serial += 1;
        assert!(!default.validate(&other));
        let wifi = Intent::Wifi {
            expected: original.wifi.clone().unwrap(),
        };
        assert!(wifi.validate(&original));
        other.wifi.as_mut().unwrap().owner = ":1.55".into();
        assert!(!wifi.validate(&other));
        let bt = Intent::Bluetooth {
            expected: original.bluetooth[0].clone(),
        };
        assert!(bt.validate(&original));
        other.bluetooth[0].address = "11:22:33:44:55:66".into();
        assert!(!bt.validate(&other));
    }
}
