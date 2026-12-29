//! Versioned, bounded appearance manifest + one sibling wallpaper asset.
//! No archive extraction, URL, executable, symlink or traversal is accepted.
use crate::wallpaper::{self, Preview};
use bd_theme::{
    Theme,
    settings::{AppearanceSnapshot, FontScale, ThemeStore, Wallpaper, read_bundle_manifest},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Component, Path},
};

const MANIFEST: &str = "appearance.json";
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    name: String,
    palette: String,
    font_scale: u16,
    font_family: String,
    icons: String,
    wallpaper: Option<String>,
}

fn validate(m: &Manifest) -> Result<(Theme, FontScale), String> {
    if m.version != 1
        || m.name.trim().is_empty()
        || m.name.len() > 100
        || m.name.chars().any(char::is_control)
    {
        return Err("Unsupported version or invalid bundle name.".into());
    }
    if m.font_family != "system" || !bd_theme::settings::valid_icon_theme(&m.icons) {
        return Err("This version supports the system font and a named XDG icon theme.".into());
    }
    let theme = m
        .palette
        .parse::<Theme>()
        .ok()
        .filter(|t| *t != Theme::Mono)
        .ok_or("Unknown shared palette.")?;
    let scale = FontScale::new(m.font_scale).ok_or("Font scale must be 80–150%.")?;
    if let Some(name) = &m.wallpaper {
        let mut components = Path::new(name).components();
        if name.len() > 120
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
            || !matches!(components.next(), Some(Component::Normal(_)))
            || components.next().is_some()
            || !matches!(
                Path::new(name).extension().and_then(|s| s.to_str()),
                Some("png" | "jpg" | "jpeg" | "webp")
            )
        {
            return Err(
                "Wallpaper must be a PNG/JPEG/WebP filename directly inside this bundle.".into(),
            );
        }
    }
    Ok((theme, scale))
}

fn manifest(path: &Path) -> Result<(Manifest, Vec<u8>), String> {
    if path.file_name().and_then(|f| f.to_str()) != Some(MANIFEST) {
        return Err("Select appearance.json inside the bundle directory.".into());
    }
    if path
        .parent()
        .is_none_or(|p| fs::canonicalize(p).ok().as_deref() != Some(p))
    {
        return Err("Bundle directory must be a direct absolute path, not a symlink.".into());
    }
    // Existing hardened local file reader: absolute path, regular file,
    // no final symlink, exact descriptor identity before/after reading.
    let bytes = read_bundle_manifest(path).map_err(|e| e.to_string())?;
    let m: Manifest = serde_json::from_slice(&bytes)
        .map_err(|_| "Invalid appearance manifest (unknown or missing fields).")?;
    let _ = validate(&m)?;
    Ok((m, bytes))
}
pub struct Review {
    pub name: String,
    pub theme: Theme,
    pub scale: FontScale,
    pub icons: String,
    pub preview: Option<Preview>,
    expected: AppearanceSnapshot,
    source: std::path::PathBuf,
    manifest_bytes: Vec<u8>,
}
impl Review {
    pub fn load(path: &Path, store: &ThemeStore) -> Result<Self, String> {
        let (m, bytes) = manifest(path)?;
        let (theme, scale) = validate(&m)?;
        let preview = m
            .wallpaper
            .map(|name| wallpaper::prepare(&path.parent().expect("absolute manifest").join(name)))
            .transpose()?;
        let expected = store.read_snapshot().map_err(|e| e.to_string())?;
        Ok(Self {
            name: m.name,
            theme,
            scale,
            icons: m.icons,
            preview,
            expected,
            source: path.into(),
            manifest_bytes: bytes,
        })
    }
    pub fn apply(&self, store: &ThemeStore) -> Result<(), String> {
        let (_, bytes) = manifest(&self.source)?;
        if bytes != self.manifest_bytes {
            return Err("Manifest changed after preview; import again.".into());
        }
        let choice = self
            .preview
            .as_ref()
            .map_or(Wallpaper::Default, |p| Wallpaper::Image(p.file.clone()));
        store
            .write_bundle(&self.expected, self.theme, self.scale, &choice, &self.icons)
            .map_err(|e| e.to_string())
    }
}
pub fn export(
    destination: &Path,
    name: &str,
    icons: Option<&str>,
    store: &ThemeStore,
    theme: Theme,
    scale: FontScale,
) -> Result<(), String> {
    if !destination.is_absolute()
        || destination.parent().is_none()
        || destination
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err("Enter a new absolute bundle directory.".into());
    }
    let snapshot = store.read_snapshot().map_err(|e| e.to_string())?;
    let theme = snapshot.appearance.theme.unwrap_or(theme);
    let scale = snapshot.appearance.font_scale.unwrap_or(scale);
    let mut data = None;
    if let Some(Wallpaper::Image(file)) = snapshot.wallpaper {
        let bytes = file.read_verified().map_err(|e| e.to_string())?;
        let extension = match image::guess_format(&bytes).map_err(|_| "Invalid wallpaper.")? {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpg",
            image::ImageFormat::WebP => "webp",
            _ => return Err("Unsupported wallpaper.".into()),
        };
        data = Some((format!("wallpaper.{extension}"), bytes));
    }
    let m = Manifest {
        version: 1,
        name: name.into(),
        palette: theme.name().into(),
        font_scale: scale.percent(),
        font_family: "system".into(),
        icons: icons
            .map(str::to_owned)
            .or(snapshot.icon_theme)
            .unwrap_or_else(|| "hicolor".into()),
        wallpaper: data.as_ref().map(|(f, _)| f.clone()),
    };
    let _ = validate(&m)?;
    if destination
        .parent()
        .is_none_or(|p| fs::canonicalize(p).ok().as_deref() != Some(p))
    {
        return Err("Choose a direct existing parent directory (not a symlink).".into());
    }
    export_files(destination, &m, data)
}

#[cfg(target_os = "linux")]
fn export_files(
    destination: &Path,
    m: &Manifest,
    data: Option<(String, Vec<u8>)>,
) -> Result<(), String> {
    use std::os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    };
    const O_DIRECTORY: i32 = 0o200000;
    const O_NOFOLLOW: i32 = 0o400000;
    let open_dir = |p: &Path| {
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_DIRECTORY | O_NOFOLLOW)
            .open(p)
            .map_err(|e| e.to_string())
    };
    let inspect = |p: &Path| {
        fs::symlink_metadata(p)
            .map(|m| (m.dev(), m.ino(), m.is_dir()))
            .map_err(|e| e.to_string())
    };
    let parent = destination.parent().ok_or("Missing parent directory")?;
    let parent_fd = open_dir(parent)?;
    let parent_meta = parent_fd.metadata().map_err(|e| e.to_string())?;
    let parent_stamp = (parent_meta.dev(), parent_meta.ino(), true);
    if inspect(parent)? != parent_stamp {
        return Err("Export parent changed before creation.".into());
    }
    let fd_parent = std::path::PathBuf::from(format!("/proc/self/fd/{}", parent_fd.as_raw_fd()));
    let name = destination
        .file_name()
        .ok_or("Missing export directory name")?;
    let pinned_destination = fd_parent.join(name);
    // Create-new private directory; only a previously absent child is accepted.
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&pinned_destination)
        .map_err(|e| e.to_string())?;
    let created = inspect(&pinned_destination)?;
    let dir_fd = open_dir(&pinned_destination)?;
    let dir_meta = dir_fd.metadata().map_err(|e| e.to_string())?;
    let directory_stamp = (dir_meta.dev(), dir_meta.ino(), true);
    if created != directory_stamp || inspect(destination)? != directory_stamp {
        return Err("New export directory changed; refusing writes.".into());
    }
    let fd_dir = std::path::PathBuf::from(format!("/proc/self/fd/{}", dir_fd.as_raw_fd()));
    let write_new = |name: &str, bytes: &[u8]| -> Result<(), String> {
        if inspect(parent)? != parent_stamp || inspect(destination)? != directory_stamp {
            return Err("Export directory changed; refusing writes.".into());
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(O_NOFOLLOW)
            .open(fd_dir.join(name))
            .map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())
    };
    if let Some((filename, bytes)) = data {
        write_new(&filename, &bytes)?;
    }
    write_new(
        MANIFEST,
        &serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?,
    )?;
    let _ = dir_fd.sync_all();
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn export_files(
    _destination: &Path,
    _m: &Manifest,
    _data: Option<(String, Vec<u8>)>,
) -> Result<(), String> {
    Err("Bundle export requires Linux directory identity checks.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundle_roundtrip_stale_and_malformed() {
        let t = tempfile::tempdir().unwrap();
        let store = ThemeStore::at(t.path().join("settings.json"));
        let img = t.path().join("source.png");
        wallpaper::fixture_pixels().save(&img).unwrap();
        let preview = wallpaper::prepare(&img).unwrap();
        store
            .write_wallpaper(None, &Wallpaper::Image(preview.file))
            .unwrap();
        let dir = t.path().join("bundle");
        export(
            &dir,
            "Fixture",
            Some("Breeze"),
            &store,
            Theme::Vesper,
            FontScale::DEFAULT,
        )
        .unwrap();
        assert!(
            export(
                &dir,
                "Fixture",
                Some("Breeze"),
                &store,
                Theme::Vesper,
                FontScale::DEFAULT
            )
            .is_err()
        );
        let path = dir.join(MANIFEST);
        let review = Review::load(&path, &store).unwrap();
        store
            .write_font_scale(FontScale::new(125).unwrap())
            .unwrap();
        assert!(review.apply(&store).is_err());
        let review = Review::load(&path, &store).unwrap();
        review.apply(&store).unwrap();
        assert_eq!(
            store.read_appearance().unwrap().font_scale,
            Some(FontScale::DEFAULT)
        );
        assert_eq!(store.read_icon_theme().unwrap().as_deref(), Some("Breeze"));
        let review = Review::load(&path, &store).unwrap();
        fs::write(dir.join("wallpaper.png"), b"changed").unwrap();
        assert!(review.apply(&store).is_err());
        let (mut m, _) = manifest(&path).unwrap();
        m.wallpaper = Some("../source.png".into());
        fs::write(&path, serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(Review::load(&path, &store).is_err());
    }
    #[test]
    fn changed_manifest_symlink_and_unknown_fields_refused() {
        let t = tempfile::tempdir().unwrap();
        let store = ThemeStore::at(t.path().join("settings.json"));
        let dir = t.path().join("test-bundle");
        export(
            &dir,
            "Test",
            None,
            &store,
            Theme::Vesper,
            FontScale::DEFAULT,
        )
        .unwrap();
        let path = dir.join(MANIFEST);
        let review = Review::load(&path, &store).unwrap();
        let (mut m, _) = manifest(&path).unwrap();
        m.name = "Changed".into();
        let valid = serde_json::to_vec(&m).unwrap();
        fs::write(&path, &valid).unwrap();
        assert!(review.apply(&store).is_err());
        assert!(!store.path().exists());
        let mut v = serde_json::to_value(m).unwrap();
        v["command"] = serde_json::Value::String("anything".into());
        fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(Review::load(&path, &store).is_err());
        #[cfg(unix)]
        {
            fs::write(&path, &valid).unwrap();
            let alias = t.path().join("alias");
            std::os::unix::fs::symlink(&dir, &alias).unwrap();
            assert!(Review::load(&alias.join(MANIFEST), &store).is_err());
        }
        assert!(!store.path().exists());
    }
}
