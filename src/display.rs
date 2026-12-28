//! Read advertised resolutions through bd-fetch; never open a DRM seat.
use bd_fetch::graphics::Display;

pub fn discover() -> Vec<Display> {
    bd_fetch::snapshot(&[bd_fetch::Section::Display])
        .display
        .unwrap_or_default()
}
pub fn fixture() -> Vec<Display> {
    vec![
        Display {
            connector: "card0-DP-1".into(),
            advertised_modes: vec!["3440x1440".into(), "2560x1440".into(), "1920x1080".into()],
        },
        Display {
            connector: "card0-HDMI-A-1".into(),
            advertised_modes: vec!["1920x1080".into(), "1280x720".into()],
        },
    ]
}

fn valid_resolution(mode: &str) -> bool {
    mode.split_once('x').is_some_and(|(a, b)| {
        [a, b].iter().all(|n| {
            !n.is_empty()
                && n.bytes().all(|c| c.is_ascii_digit())
                && n.parse::<u16>().is_ok_and(|d| (1..=32768).contains(&d))
        })
    })
}
fn valid_refresh(hz: &str) -> bool {
    let (whole, frac) = hz.split_once('.').unwrap_or((hz, ""));
    if whole.is_empty() || whole.len() > 4 || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if hz.contains('.')
        && (frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    hz.parse::<f64>().is_ok_and(|v| v > 0.0 && v <= 1000.0)
}
/// Construct literal argv, validated for the observed connector and advertised
/// resolution. DRM alone can confirm an exact timing and supported VRR on boot.
pub fn launcher_args(
    display: &Display,
    resolution: &str,
    hz: &str,
    vrr: bool,
) -> Result<Vec<String>, &'static str> {
    let (card, connector) = display
        .connector
        .split_once('-')
        .ok_or("Invalid connector name")?;
    fn safe_identifier(x: &str) -> bool {
        !x.is_empty() && x.len() <= 80 && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }
    if !card
        .strip_prefix("card")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        || !safe_identifier(connector)
    {
        return Err("Invalid connector name");
    }
    if !valid_resolution(resolution) || !display.advertised_modes.iter().any(|m| m == resolution) {
        return Err("Choose an advertised resolution");
    }
    if !valid_refresh(hz) {
        return Err("Enter a refresh rate (Hz), up to three decimal places");
    }
    let mut args = vec![
        "baby-dragon-session".into(),
        "--device".into(),
        format!("/dev/dri/{card}"),
        "--connector".into(),
        connector.into(),
        "--mode".into(),
        format!("{resolution}@{hz}"),
    ];
    if vrr {
        args.extend(["--vrr".into(), "on".into()]);
    }
    Ok(args)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_preview_is_safe_and_requires_advertised_resolution() {
        let d = &fixture()[0];
        assert_eq!(
            launcher_args(d, "3440x1440", "143.970", true)
                .unwrap()
                .join(" "),
            "baby-dragon-session --device /dev/dri/card0 --connector DP-1 --mode 3440x1440@143.970 --vrr on"
        );
        for r in ["0", "144;touch", "0.000", "143.0000", "NaN", "1e2", "144."] {
            assert!(launcher_args(d, "3440x1440", r, false).is_err());
        }
        assert!(launcher_args(d, "640x480", "60", false).is_err());
        assert!(launcher_args(d, "3440x1440", "60", false).is_ok());
    }
}
