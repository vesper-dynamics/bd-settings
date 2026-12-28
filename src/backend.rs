//! Bounded OS adapters; read-only collection and deliberately reviewed mutations.
use crate::model::{Audio, Bluetooth, Intent, Sink, Snapshot, Wifi};
use std::{
    io::Read,
    process::{Command, Stdio},
};

const MAX_OUTPUT: u64 = 64 * 1024;
const WP: &str = "/usr/bin/wpctl";
const BUS: &str = "/usr/bin/busctl";
const NM: &str = "org.freedesktop.NetworkManager";
const NM_PATH: &str = "/org/freedesktop/NetworkManager";
const BLUEZ: &str = "org.bluez";

trait Runner {
    fn run(&self, program: &str, args: &[&str]) -> Option<String>;
}
struct System;
impl Runner for System {
    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        // Fixed executable paths and argv, no shell, no sudo. Drop oversized
        // outputs while timeout bounds potentially hung service calls.
        let mut child = Command::new("/usr/bin/timeout")
            .args(["--kill-after=1s", "1s", program])
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut output = Vec::new();
        let read = child
            .stdout
            .take()?
            .take(MAX_OUTPUT + 1)
            .read_to_end(&mut output);
        let status = child.wait().ok()?;
        if !status.success() || read.is_err() || output.len() as u64 > MAX_OUTPUT {
            return None;
        }
        String::from_utf8(output).ok()
    }
}
fn bus(r: &impl Runner, args: &[&str]) -> Option<String> {
    let mut fixed = vec![
        "--system",
        "--auto-start=no",
        "--allow-interactive-authorization=no",
        "--timeout=1",
        "--no-pager",
    ];
    fixed.extend_from_slice(args);
    r.run(BUS, &fixed)
}
fn quoted(s: &str) -> Option<String> {
    let val = s.trim().strip_prefix("s \"")?.strip_suffix('"')?;
    (!val.is_empty() && !val.contains(['"', '\\', '\n', '\r']) && val.len() <= 255)
        .then(|| val.to_owned())
}
fn owner(r: &impl Runner, name: &str) -> Option<String> {
    let result = bus(
        r,
        &[
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetNameOwner",
            "s",
            name,
        ],
    )?;
    let value = quoted(&result)?;
    (value.starts_with(':') && value[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        .then_some(value)
}
fn property(r: &impl Runner, owner: &str, path: &str, iface: &str, key: &str) -> Option<String> {
    bus(r, &["get-property", owner, path, iface, key])
}
fn bool_value(s: &str) -> Option<bool> {
    match s.trim() {
        "b true" => Some(true),
        "b false" => Some(false),
        _ => None,
    }
}
fn uint_value(s: &str) -> Option<u32> {
    s.trim().strip_prefix("u ")?.parse().ok()
}
fn volume(s: &str) -> Option<(u16, bool)> {
    let mut f = s.split_whitespace();
    if f.next()? != "Volume:" {
        return None;
    }
    let v = f.next()?.parse::<f64>().ok()?;
    if !v.is_finite() || !(0.0..=4.0).contains(&v) {
        return None;
    }
    let muted = match f.next() {
        None => false,
        Some("[MUTED]") => true,
        _ => return None,
    };
    if f.next().is_some() {
        return None;
    }
    Some(((v * 100.).round() as u16, muted))
}
fn serial(text: &str, expected_name: &str) -> Option<u64> {
    fn prop<'a>(text: &'a str, key: &str) -> Option<&'a str> {
        text.lines().find_map(|line| {
            let (k, v) = line
                .trim()
                .trim_start_matches('*')
                .trim()
                .split_once(" = ")?;
            if k != key {
                return None;
            }
            v.strip_prefix('"')?.strip_suffix('"')
        })
    }
    if prop(text, "node.name")? != expected_name {
        return None;
    }
    if prop(text, "media.class")? != "Audio/Sink" {
        return None;
    }
    prop(text, "object.serial")?.parse().ok()
}
fn rows(text: &str) -> Option<Vec<(u32, String, bool)>> {
    let mut rows = vec![];
    for line in text.lines().filter(|s| !s.trim().is_empty()) {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 4 || fields[2] != "audio/sink" {
            return None;
        }
        let id = fields[0].parse::<u32>().ok()?;
        let name = fields[1].trim();
        if id == 0
            || name.is_empty()
            || name.len() > 255
            || name.chars().any(char::is_control)
            || rows.iter().any(|(i, _, _)| *i == id)
        {
            return None;
        }
        let marked = match fields[3].trim() {
            "*" => true,
            "" => false,
            _ => return None,
        };
        rows.push((id, name.into(), marked));
        if rows.len() > 32 {
            return None;
        }
    }
    (rows.iter().filter(|(_, _, m)| *m).count() == 1).then_some(rows)
}
fn audio(r: &impl Runner) -> Option<Audio> {
    let entries = rows(&r.run(WP, &["list", "audio", "sinks"])?)?;
    let mut sinks = vec![];
    let mut default = None;
    for (id, name, marked) in entries {
        // Exact identity, not a magic current-default alias at mutation time.
        let Some(info) = r.run(WP, &["inspect", &id.to_string()]) else {
            continue;
        };
        let Some(serial) = serial(&info, &name) else {
            continue;
        };
        let sink = Sink { id, serial, name };
        if marked {
            default = Some(sink.clone());
        }
        sinks.push(sink);
    }
    let default = default?;
    let (volume, muted) = volume(&r.run(WP, &["get-volume", &default.id.to_string()])?)?;
    Some(Audio {
        default,
        volume,
        muted,
        sinks,
    })
}
fn wifi(r: &impl Runner) -> (Option<Wifi>, Option<String>) {
    let Some(owner) = owner(r, NM) else {
        return (None, None);
    };
    let status = property(r, &owner, NM_PATH, NM, "Connectivity")
        .and_then(|v| uint_value(&v))
        .map(|v| {
            match v {
                1 => "No internet",
                2 => "Portal",
                3 => "Limited",
                4 => "Online",
                _ => "Unknown",
            }
            .into()
        });
    let state = (|| {
        Some(Wifi {
            enabled: bool_value(&property(r, &owner, NM_PATH, NM, "WirelessEnabled")?)?,
            hardware_enabled: bool_value(&property(
                r,
                &owner,
                NM_PATH,
                NM,
                "WirelessHardwareEnabled",
            )?)?,
            owner,
        })
    })();
    (state, status)
}
fn bluetooth(r: &impl Runner) -> Vec<Bluetooth> {
    let Some(owner) = owner(r, BLUEZ) else {
        return vec![];
    };
    let Some(tree) = bus(r, &["--list", "tree", &owner]) else {
        return vec![];
    };
    tree.lines()
        .filter_map(|line| {
            let path = line.trim();
            let suffix = path.strip_prefix("/org/bluez/hci")?;
            if suffix.is_empty() || suffix.len() > 4 || !suffix.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            Some(path)
        })
        .take(8)
        .filter_map(|path| {
            let iface = "org.bluez.Adapter1";
            Some(Bluetooth {
                owner: owner.clone(),
                path: path.into(),
                powered: bool_value(&property(r, &owner, path, iface, "Powered")?)?,
                address: quoted(&property(r, &owner, path, iface, "Address")?)?,
            })
        })
        .collect()
}
fn collect(r: &impl Runner) -> Snapshot {
    let (wifi, connectivity) = wifi(r);
    Snapshot {
        audio: audio(r),
        wifi,
        connectivity,
        bluetooth: bluetooth(r),
    }
}
pub fn read() -> Snapshot {
    collect(&System)
}

fn apply_with(r: &impl Runner, intent: &Intent) -> Result<(), &'static str> {
    // Refresh only the relevant adapter before any mutating call.
    let state = match intent {
        Intent::Volume { .. } | Intent::Mute { .. } | Intent::DefaultSink { .. } => Snapshot {
            audio: audio(r),
            ..Snapshot::default()
        },
        Intent::Wifi { .. } => Snapshot {
            wifi: wifi(r).0,
            ..Snapshot::default()
        },
        Intent::Bluetooth { .. } => Snapshot {
            bluetooth: bluetooth(r),
            ..Snapshot::default()
        },
    };
    if !intent.validate(&state) {
        return Err("Target changed or is unavailable. Refresh and review again.");
    }
    let result = match intent {
        Intent::Volume { expected, value } => r.run(
            WP,
            &[
                "set-volume",
                "-l",
                "1.0",
                &expected.default.id.to_string(),
                &format!("{:.2}", f64::from(*value) / 100.0),
            ],
        ),
        Intent::Mute { expected } => r.run(
            WP,
            &[
                "set-mute",
                &expected.default.id.to_string(),
                if expected.muted { "0" } else { "1" },
            ],
        ),
        Intent::DefaultSink { target, .. } => r.run(WP, &["set-default", &target.id.to_string()]),
        Intent::Wifi { expected } => bus(
            r,
            &[
                "set-property",
                &expected.owner,
                NM_PATH,
                NM,
                "WirelessEnabled",
                "b",
                if expected.enabled { "false" } else { "true" },
            ],
        ),
        Intent::Bluetooth { expected } => bus(
            r,
            &[
                "set-property",
                &expected.owner,
                &expected.path,
                "org.bluez.Adapter1",
                "Powered",
                "b",
                if expected.powered { "false" } else { "true" },
            ],
        ),
    };
    result
        .map(|_| ())
        .ok_or("Service denied or timed out. Refresh to check actual state; no automatic retry.")
}
pub fn apply(intent: &Intent) -> Result<(), &'static str> {
    apply_with(&System, intent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Fake {
        calls: RefCell<Vec<Vec<String>>>,
        changed: bool,
    }
    impl Runner for Fake {
        fn run(&self, _: &str, args: &[&str]) -> Option<String> {
            self.calls
                .borrow_mut()
                .push(args.iter().map(|s| s.to_string()).collect());
            match args {
                ["list", "audio", "sinks"] => Some("50\tSpeakers · Studio\taudio/sink\t*\n70\tHeadphones · USB\taudio/sink\t \n".into()),
                ["inspect","50"] => Some(format!("  * object.serial = \"{}\"\n  * media.class = \"Audio/Sink\"\n  * node.name = \"Speakers · Studio\"\n", if self.changed { 999 } else { 111 })),
                ["inspect","70"] => Some("  * object.serial = \"222\"\n  * media.class = \"Audio/Sink\"\n  * node.name = \"Headphones · USB\"\n".into()),
                ["get-volume", "50"] => Some("Volume: 0.65".into()),
                ["set-volume", "-l", "1.0", "50", "0.70"] => Some(String::new()),
                _ => None,
            }
        }
    }
    #[test]
    fn parse_fails_closed_and_only_exact_reviewed_device_is_written() {
        let expected = crate::model::fixture().audio.unwrap();
        let intent = Intent::Volume {
            expected,
            value: 70,
        };
        let stale = Fake {
            calls: RefCell::default(),
            changed: true,
        };
        assert!(apply_with(&stale, &intent).is_err());
        assert!(
            !stale
                .calls
                .borrow()
                .iter()
                .any(|a| a[0].starts_with("set-"))
        );
        let valid = Fake {
            calls: RefCell::default(),
            changed: false,
        };
        assert_eq!(apply_with(&valid, &intent), Ok(()));
        assert_eq!(
            valid.calls.borrow().last().unwrap(),
            &["set-volume", "-l", "1.0", "50", "0.70"]
        );
        assert!(rows("50\tx\taudio/sink\t*\n50\ty\taudio/sink\t ").is_none());
        assert!(volume("Volume: NaN").is_none());
        assert_eq!(volume("Volume: 0.65 [MUTED]"), Some((65, true)));
    }
}

#[cfg(test)]
mod bus_tests {
    use super::*;
    use crate::model::fixture;
    use std::cell::RefCell;
    struct FakeBus {
        calls: RefCell<Vec<Vec<String>>>,
        wifi_enabled: bool,
        bluetooth_address: &'static str,
    }
    impl Runner for FakeBus {
        fn run(&self, program: &str, args: &[&str]) -> Option<String> {
            assert_eq!(program, BUS);
            assert_eq!(
                &args[..5],
                &[
                    "--system",
                    "--auto-start=no",
                    "--allow-interactive-authorization=no",
                    "--timeout=1",
                    "--no-pager"
                ]
            );
            let action = &args[5..];
            self.calls
                .borrow_mut()
                .push(action.iter().map(|s| s.to_string()).collect());
            match action {
                [
                    "call",
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "GetNameOwner",
                    "s",
                    NM,
                ] => Some("s \":1.12\"".into()),
                [
                    "call",
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "GetNameOwner",
                    "s",
                    BLUEZ,
                ] => Some("s \":1.13\"".into()),
                ["get-property", ":1.12", NM_PATH, NM, "Connectivity"] => Some("u 4".into()),
                ["get-property", ":1.12", NM_PATH, NM, "WirelessEnabled"] => {
                    Some(format!("b {}", self.wifi_enabled))
                }
                [
                    "get-property",
                    ":1.12",
                    NM_PATH,
                    NM,
                    "WirelessHardwareEnabled",
                ] => Some("b true".into()),
                ["--list", "tree", ":1.13"] => {
                    Some("/org/bluez\n/org/bluez/hci0\n/org/bluez/hci0/dev_hidden\n".into())
                }
                [
                    "get-property",
                    ":1.13",
                    "/org/bluez/hci0",
                    "org.bluez.Adapter1",
                    "Powered",
                ] => Some("b true".into()),
                [
                    "get-property",
                    ":1.13",
                    "/org/bluez/hci0",
                    "org.bluez.Adapter1",
                    "Address",
                ] => Some(format!("s \"{}\"", self.bluetooth_address)),
                [
                    "set-property",
                    ":1.12",
                    NM_PATH,
                    NM,
                    "WirelessEnabled",
                    "b",
                    "false",
                ] => Some(String::new()),
                [
                    "set-property",
                    ":1.13",
                    "/org/bluez/hci0",
                    "org.bluez.Adapter1",
                    "Powered",
                    "b",
                    "false",
                ] => Some(String::new()),
                _ => None,
            }
        }
    }
    #[test]
    fn system_bus_changes_have_exact_reviewed_owner_and_adapter() {
        let wifi = Intent::Wifi {
            expected: fixture().wifi.unwrap(),
        };
        let bt = Intent::Bluetooth {
            expected: fixture().bluetooth.remove(0),
        };
        let stale = FakeBus {
            calls: RefCell::default(),
            wifi_enabled: false,
            bluetooth_address: "22:33:44:55:66:77",
        };
        assert!(apply_with(&stale, &wifi).is_err());
        assert!(apply_with(&stale, &bt).is_err());
        assert!(
            stale
                .calls
                .borrow()
                .iter()
                .all(|args| args[0] != "set-property")
        );
        let fresh = FakeBus {
            calls: RefCell::default(),
            wifi_enabled: true,
            bluetooth_address: "00:00:00:00:00:00",
        };
        assert!(apply_with(&fresh, &wifi).is_ok());
        assert!(apply_with(&fresh, &bt).is_ok());
        assert_eq!(
            fresh
                .calls
                .borrow()
                .iter()
                .filter(|args| args[0] == "set-property")
                .count(),
            2
        );
    }
}
