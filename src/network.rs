//! NetworkManager's native connection workflow via its supported CLI.
//! No secrets in our process, arguments, logs, or storage. A protected
//! network's explicit password/authentication step is delegated to nmcli
//! in a terminal until the shared secret-input/authentication UI is ready.
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

const NMCLI: &str = "/usr/bin/nmcli";
const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    pub bssid: String,
    pub interface: String,
    pub signal: u8,
    pub security: String,
    pub active: bool,
}
impl Network {
    pub fn protected(&self) -> bool {
        !self.security.is_empty() && self.security != "--"
    }
    fn same_identity(&self, other: &Self) -> bool {
        self.ssid == other.ssid
            && self.bssid == other.bssid
            && self.interface == other.interface
            && self.security == other.security
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Connected,
    PromptOpened,
}
fn run(args: &[&str], timeout: &str) -> Result<String, &'static str> {
    let mut child = Command::new("/usr/bin/timeout")
        .args(["--kill-after=1s", timeout, NMCLI])
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "NetworkManager tools unavailable")?;
    let mut output = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or("NetworkManager returned no data")?
        .take(LIMIT + 1)
        .read_to_end(&mut output);
    let status = child.wait().map_err(|_| "NetworkManager did not respond")?;
    if !status.success() || read.is_err() || output.len() as u64 > LIMIT {
        return Err("NetworkManager denied or timed out. Check the connection and try again.");
    }
    String::from_utf8(output).map_err(|_| "NetworkManager returned invalid data")
}
fn fields(line: &str) -> Option<Vec<String>> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ':' => out.push(String::new()),
            '\\' => {
                let escaped = chars.next()?;
                if !matches!(escaped, ':' | '\\') {
                    return None;
                }
                out.last_mut()?.push(escaped);
            }
            c if c.is_control() => return None,
            c => out.last_mut()?.push(c),
        }
    }
    Some(out)
}
fn valid_bssid(value: &str) -> bool {
    value.len() == 17
        && value.split(':').count() == 6
        && value
            .split(':')
            .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn valid_interface(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 15
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}
fn parse(text: &str) -> Vec<Network> {
    let mut result: Vec<Network> = vec![];
    for raw in text.lines().take(512) {
        let Some(fields) = fields(raw) else { continue };
        let [active, ssid, bssid, interface, signal, security] = fields.as_slice() else {
            continue;
        };
        // nmcli marks every other network with a space.
        if !matches!(active.as_str(), "*" | " " | "")
            || ssid.is_empty()
            || ssid.len() > 256
            || !valid_bssid(bssid)
            || !valid_interface(interface)
            || security.len() > 64
        {
            continue;
        }
        let Ok(signal) = signal.parse::<u8>() else {
            continue;
        };
        if signal > 100 {
            continue;
        }
        let n = Network {
            ssid: ssid.clone(),
            bssid: bssid.to_ascii_uppercase(),
            interface: interface.clone(),
            signal,
            security: security.clone(),
            active: active == "*",
        };
        if !result
            .iter()
            .any(|o| o.bssid == n.bssid && o.interface == n.interface)
        {
            result.push(n);
        }
    }
    result.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| a.ssid.cmp(&b.ssid))
    });
    result.truncate(128);
    result
}
/// Cached list on entry; only a deliberate Scan button requests a rescan.
pub fn list(scan: bool) -> Result<Vec<Network>, &'static str> {
    let data = run(
        &[
            "--wait",
            "12",
            "--colors",
            "no",
            "--terse",
            "--escape",
            "yes",
            "--fields",
            "IN-USE,SSID,BSSID,DEVICE,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            if scan { "yes" } else { "no" },
        ],
        "15s",
    )?;
    Ok(parse(&data))
}
fn connect_argv(network: &Network, ask: bool) -> Vec<String> {
    let mut result = Vec::new();
    if ask {
        result.push("--ask".into());
    }
    result.extend(
        [
            "--wait",
            if ask { "45" } else { "20" },
            "device",
            "wifi",
            "connect",
        ]
        .map(str::to_owned),
    );
    result.extend([
        network.bssid.clone(),
        "ifname".into(),
        network.interface.clone(),
    ]);
    result
}
/// Deliberate user-selected access point only. Refresh the identity before
/// connecting; never guess a different SSID or accept a raw command/password.
pub fn join(network: &Network) -> Result<Join, &'static str> {
    let current = list(false)?;
    let target = current
        .iter()
        .find(|n| n.same_identity(network))
        .ok_or("Network changed or is no longer nearby. Scan again.")?;
    if target.active {
        return Ok(Join::Connected);
    }
    if target.protected() {
        let (terminal, prefix): (&str, &[&str]) = if Path::new("/usr/bin/bd-ember").is_file() {
            ("/usr/bin/bd-ember", &["--title", "Connect Wi-Fi", "--"])
        } else if Path::new("/usr/bin/foot").is_file() {
            ("/usr/bin/foot", &["--title", "Connect Wi-Fi"])
        } else {
            return Err("Install Ember or Foot for the secure NetworkManager prompt.");
        };
        let mut child = Command::new(terminal)
            .args(prefix)
            .arg(NMCLI)
            .args(connect_argv(target, true))
            .env_remove("BD_CONTROL_TOKEN")
            .env_remove("BD_CONTROL_SOCKET")
            .spawn()
            .map_err(|_| "Could not open the NetworkManager authentication prompt")?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(Join::PromptOpened)
    } else {
        let args = connect_argv(target, false);
        run(&args.iter().map(String::as_str).collect::<Vec<_>>(), "24s")?;
        // A successful command isn't sufficient if the access point changed.
        if list(false)?
            .iter()
            .any(|n| n.same_identity(target) && n.active)
        {
            Ok(Join::Connected)
        } else {
            Err("Connection was requested but not confirmed. Refresh to check.")
        }
    }
}
/// Synthetic fixture: never draw real SSIDs in checks or gallery captures.
pub fn fixture() -> Vec<Network> {
    parse(
        "*:Studio Wi-Fi:00\\:11\\:22\\:33\\:44\\:55:wlan0:91:WPA2\n :Guest:00\\:11\\:22\\:33\\:44\\:66:wlan0:62:--\n :Workshop:00\\:11\\:22\\:33\\:44\\:77:wlan0:44:WPA3",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_fields_exact_identity_and_no_untrusted_argv() {
        let rows = parse(
            " :Room\\: west\\\\desk:00\\:11\\:22\\:33\\:44\\:55:wlan0:75:WPA2\n:bad:malicious:wlan0:80:--\n:bad:00\\:11\\:22\\:33\\:44\\:66:--bad:80:--",
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].ssid, "Room: west\\desk");
        assert_eq!(
            connect_argv(&rows[0], true),
            [
                "--ask",
                "--wait",
                "45",
                "device",
                "wifi",
                "connect",
                "00:11:22:33:44:55",
                "ifname",
                "wlan0"
            ]
        );
        let mut same = rows[0].clone();
        same.signal = 12;
        assert!(same.same_identity(&rows[0]));
        same.security = "--".into();
        assert!(!same.same_identity(&rows[0]));
        assert_eq!(fixture().len(), 3);
        assert!(fixture()[0].active);
    }
    #[test]
    fn bounds_and_duplicates() {
        let duplicate = "*:Studio:00\\:11\\:22\\:33\\:44\\:55:wlan0:91:WPA2";
        assert_eq!(parse(&format!("{duplicate}\n{duplicate}")).len(), 1);
        assert!(parse(":hidden::wlan0:50:--").is_empty());
    }
}
