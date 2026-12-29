//! Draft and export the compositor's versioned input profile. It never changes a live seat.
use crate::shortcuts::{compositor, run};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    version: u32,
    pub keyboard: Keyboard,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<Mouse>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyboard {
    pub layouts: Vec<String>,
    pub variants: Vec<String>,
    pub options: Vec<String>,
    pub repeat_rate: i32,
    pub repeat_delay_ms: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mouse {
    pub acceleration: Acceleration,
    pub speed: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Acceleration {
    Flat,
    Adaptive,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            version: 1,
            keyboard: Keyboard {
                layouts: vec!["us".into()],
                variants: vec![],
                options: vec![],
                repeat_rate: 25,
                repeat_delay_ms: 200,
            },
            mouse: None,
        }
    }
}
fn token(value: &str, option: bool) -> bool {
    value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-') || (option && b == b':'))
}
impl Profile {
    pub fn from_fields(
        layouts: &str,
        variants: &str,
        options: &str,
        rate: &str,
        delay: &str,
        mouse: Option<(Acceleration, &str)>,
    ) -> Result<Self, String> {
        fn split(value: &str) -> Vec<String> {
            if value.trim().is_empty() {
                vec![]
            } else {
                value.split(',').map(|v| v.trim().to_owned()).collect()
            }
        }
        let profile = Self {
            version: 1,
            keyboard: Keyboard {
                layouts: split(layouts),
                variants: split(variants),
                options: split(options),
                repeat_rate: rate.trim().parse().map_err(|_| "Invalid repeat rate")?,
                repeat_delay_ms: delay.trim().parse().map_err(|_| "Invalid repeat delay")?,
            },
            mouse: mouse
                .map(|(acceleration, speed)| {
                    Ok::<_, &str>(Mouse {
                        acceleration,
                        speed: speed.trim().parse().map_err(|_| "Invalid mouse speed")?,
                    })
                })
                .transpose()?,
        };
        profile.validate()?;
        Ok(profile)
    }
    pub fn validate(&self) -> Result<(), String> {
        let k = &self.keyboard;
        if self.version != 1
            || !(1..=4).contains(&k.layouts.len())
            || k.layouts.iter().any(|v| v.is_empty() || !token(v, false))
            || (!k.variants.is_empty() && k.variants.len() != k.layouts.len())
            || k.variants.iter().any(|v| !token(v, false))
            || k.options.len() > 16
            || k.options.iter().any(|v| v.is_empty() || !token(v, true))
            || !(0..=100).contains(&k.repeat_rate)
            || !(100..=2000).contains(&k.repeat_delay_ms)
            || self
                .mouse
                .as_ref()
                .is_some_and(|m| !(-1.0..=1.0).contains(&m.speed))
        {
            return Err("Use 1–4 XKB layouts, matching variants, up to 16 options, repeat 0–100 Hz / 100–2000 ms and mouse speed −1 to 1.".into());
        }
        Ok(())
    }
    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("validated profile is serializable")
    }
    pub fn check_with_compositor(&self) -> Result<(), String> {
        self.validate()?;
        let binary = compositor().ok_or("No profile-aware bd-compositor binary is available.")?;
        let mut temp =
            tempfile::NamedTempFile::new().map_err(|_| "Cannot stage validation input.")?;
        temp.write_all(self.json().as_bytes())
            .and_then(|_| temp.flush())
            .map_err(|_| "Cannot write temporary validation input.")?;
        let path = temp
            .path()
            .to_str()
            .ok_or("Invalid validator input path.")?;
        let raw = run(&binary, &["--validate-input-profile", path])
            .ok_or("Compositor rejected the input profile (check XKB layouts and options).")?;
        let canonical: Self =
            serde_json::from_slice(&raw).map_err(|_| "Invalid compositor validation output.")?;
        if canonical != *self {
            return Err("Compositor validation differed from the reviewed draft.".into());
        }
        Ok(())
    }
}
/// Review exact profile and an unused new path. Existing files are never replaced.
#[derive(Clone)]
pub struct Export {
    profile: Profile,
    path: PathBuf,
    parent_identity: (u64, u64),
}
fn parent_identity(path: &Path) -> Result<(u64, u64), String> {
    let parent = path.parent().ok_or("Choose an absolute file path.")?;
    if parent
        .canonicalize()
        .map_err(|_| "Choose an existing parent directory.")?
        != parent
    {
        return Err("Choose a canonical parent directory without symlink components.".into());
    }
    let m = fs::symlink_metadata(parent).map_err(|_| "Cannot inspect parent directory.")?;
    if !m.is_dir() {
        return Err("Profile parent is not a directory.".into());
    }
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((m.dev(), m.ino())),
        _ => Err("Choose a new profile path; existing files are never replaced.".into()),
    }
}
impl Export {
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn review(profile: Profile, path: PathBuf) -> Result<Self, String> {
        profile.validate()?;
        if !path.is_absolute()
            || path.file_name().is_none()
            || path.extension().is_none_or(|e| e != "json")
        {
            return Err("Enter an absolute path ending in .json for a new profile.".into());
        }
        let parent_identity = parent_identity(&path)?;
        Ok(Self {
            profile,
            path,
            parent_identity,
        })
    }
    pub fn persist(&self) -> Result<(), String> {
        self.persist_checked(|| self.profile.check_with_compositor())
    }
    fn persist_checked(&self, validate: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        if parent_identity(&self.path)? != self.parent_identity {
            return Err("Parent changed. Review again.".into());
        }
        validate()?;
        let parent = self.path.parent().ok_or("Missing parent directory.")?;
        // Pin the reviewed directory inode. A later rename or symlink swap
        // cannot redirect the no-clobber publication to a different directory.
        let dir = fs::File::open(parent).map_err(|_| "Cannot open reviewed directory.")?;
        let metadata = dir
            .metadata()
            .map_err(|_| "Cannot inspect reviewed directory.")?;
        if !metadata.is_dir() || (metadata.dev(), metadata.ino()) != self.parent_identity {
            return Err("Parent changed. Review again.".into());
        }
        let anchored_dir = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        let anchored_path =
            anchored_dir.join(self.path.file_name().ok_or("Missing profile name.")?);
        let mut temp = tempfile::NamedTempFile::new_in(&anchored_dir)
            .map_err(|_| "Cannot stage the new profile.")?;
        temp.write_all(self.profile.json().as_bytes())
            .and_then(|_| temp.write_all(b"\n"))
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|_| "Cannot synchronize the new profile.")?;
        if parent_identity(&self.path)? != self.parent_identity {
            return Err("Parent changed. Review again.".into());
        }
        temp.persist_noclobber(&anchored_path)
            .map_err(|_| "New profile not saved; choose an unused path.")?;
        let _ = dir.sync_all();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_bounded_drafts() {
        assert!(
            Profile::from_fields(
                "us,de",
                "dvorak,",
                "grp:alt_shift_toggle",
                "25",
                "200",
                Some((Acceleration::Adaptive, "0.25"))
            )
            .is_ok()
        );
        for layouts in ["", "../../evil", "us,de,fr,ca,gb"] {
            assert!(Profile::from_fields(layouts, "", "", "25", "200", None).is_err());
        }
        assert!(Profile::from_fields("us,de", "dvorak", "", "25", "200", None).is_err());
        assert!(
            Profile::from_fields("us", "", "", "25", "200", Some((Acceleration::Flat, "NaN")))
                .is_err()
        );
    }
    #[test]
    fn export_refuses_stale_and_existing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.json");
        let review = Export::review(Profile::default(), path.clone()).unwrap();
        assert!(review.persist_checked(|| Err("refuse".into())).is_err());
        assert!(!path.exists());
        fs::write(&path, "keep").unwrap();
        assert!(
            review
                .persist_checked(|| panic!("stale file must refuse before validator"))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
        let path = dir.path().join("another.json");
        let review = Export::review(Profile::default(), path.clone()).unwrap();
        review.persist_checked(|| Ok(())).unwrap();
        assert_eq!(
            serde_json::from_slice::<Profile>(&fs::read(&path).unwrap()).unwrap(),
            Profile::default()
        );
        let link = dir.path().join("alias.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(Export::review(Profile::default(), link).is_err());
    }
}
