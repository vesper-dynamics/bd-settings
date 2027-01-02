//! Config editing for the compositor's explicit, restart-only shortcut schema.
//! Reading never creates a config. Apply runs the owning compositor's validator
//! before replacing only the reviewed file; no compositor/session is started.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LIMIT: u64 = 64 * 1024;
pub const ACTIONS: [&str; 9] = [
    "close",
    "launcher",
    "terminal",
    "fullscreen",
    "cycle",
    "snap_left",
    "snap_right",
    "maximize",
    "minimize",
];
pub fn label(action: &str) -> &str {
    match action {
        "close" => "Close focused window",
        "launcher" => "Open launcher",
        "terminal" => "Launch terminal",
        "fullscreen" => "Toggle fullscreen",
        "cycle" => "Cycle windows",
        "snap_left" => "Snap left",
        "snap_right" => "Snap right",
        "maximize" => "Maximize window",
        "minimize" => "Minimize window",
        other => other,
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u8,
    pub bindings: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub version: u8,
    pub defaults: Config,
    pub actions: Vec<String>,
    pub modifiers: Vec<String>,
    pub keys: Vec<String>,
    pub reserved: Vec<String>,
    pub activation: String,
}
impl Schema {
    fn supported(&self) -> bool {
        if self.version != 1
            || self.activation != "restart"
            || self.actions.len() != ACTIONS.len()
            || !ACTIONS.iter().all(|a| self.actions.iter().any(|x| x == a))
        {
            return false;
        }
        // An older installed compositor has no Ctrl+Alt.
        (2..=3).contains(&self.modifiers.len())
            && self
                .modifiers
                .iter()
                .all(|m| matches!(m.as_str(), "Super" | "Alt" | "Ctrl+Alt"))
            && self.keys.len() <= 40
            && self.keys.iter().all(|key| allowed_key(key))
            && self.reserved.len() <= 16
            && self
                .reserved
                .iter()
                .all(|r| r.len() <= 64 && !r.chars().any(char::is_control))
            && self.validate(&self.defaults).is_ok()
    }
    /// Reject unsupported keys, missing actions and conflicts before offering Apply.
    pub fn validate(&self, config: &Config) -> Result<(), String> {
        if config.version != self.version || config.bindings.len() != self.actions.len() {
            return Err("Shortcut config must contain all declared bindings at version 1.".into());
        }
        let mut used = BTreeSet::new();
        for action in &self.actions {
            let chord = config
                .bindings
                .get(action)
                .ok_or("Missing declared shortcut")?;
            let (modifier, key) = chord
                .rsplit_once('+')
                .ok_or_else(|| format!("{}: enter Modifier+Key.", label(action)))?;
            if !self.modifiers.iter().any(|m| m == modifier)
                || !self.keys.iter().any(|k| k == key)
                || self.reserved.contains(chord)
            {
                return Err(format!(
                    "{}: use an advertised modifier and key (exact capitalization).",
                    label(action)
                ));
            }
            if !used.insert(chord) {
                return Err(format!("Conflicting shortcut: {chord}"));
            }
        }
        Ok(())
    }
}
fn allowed_key(k: &str) -> bool {
    (k.len() == 1 && k.bytes().all(|b| b.is_ascii_uppercase()))
        || matches!(
            k,
            "Space" | "Enter" | "Tab" | "Left" | "Right" | "Up" | "Down"
        )
}
pub fn fixture() -> Schema {
    let values = [
        "Super+Q",
        "Super+Space",
        "Ctrl+Alt+T",
        "Super+F",
        "Alt+Tab",
        "Super+Left",
        "Super+Right",
        "Super+Up",
        "Super+Down",
    ];
    Schema {
        version: 1,
        defaults: Config {
            version: 1,
            bindings: ACTIONS
                .into_iter()
                .zip(values)
                .map(|(a, b)| (a.into(), b.into()))
                .collect(),
        },
        actions: ACTIONS.into_iter().map(str::to_owned).collect(),
        modifiers: vec!["Super".into(), "Alt".into(), "Ctrl+Alt".into()],
        keys: ('A'..='Z')
            .map(|c| c.to_string())
            .chain(
                ["Space", "Enter", "Tab", "Left", "Right", "Up", "Down"]
                    .into_iter()
                    .map(str::to_owned),
            )
            .collect(),
        reserved: [
            "Super+1..4",
            "Super+Shift+1..4",
            "Super+Shift+W",
            "Super+Shift+T",
            "Media keys",
            "Ctrl+Alt+Esc",
            "Ctrl+Alt+F1..F12",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        activation: "restart".into(),
    }
}

#[derive(Clone)]
pub struct Loaded {
    pub schema: Schema,
    pub current: Config,
    pub persisted: bool,
    before: Option<Vec<u8>>,
    store: Option<Store>,
    compositor: Option<PathBuf>,
}
impl Loaded {
    pub fn synthetic() -> Self {
        let schema = fixture();
        Self {
            current: schema.defaults.clone(),
            schema,
            persisted: false,
            before: None,
            store: None,
            compositor: None,
        }
    }
    pub fn review(&self, draft: Config) -> Result<Plan, String> {
        self.schema.validate(&draft)?;
        if draft == self.current {
            return Err("No shortcut changes.".into());
        }
        Ok(Plan {
            before: self.before.clone(),
            store: self.store.clone(),
            compositor: self.compositor.clone(),
            previous: self.current.clone(),
            draft,
        })
    }
}
#[derive(Clone)]
pub struct Plan {
    before: Option<Vec<u8>>,
    store: Option<Store>,
    compositor: Option<PathBuf>,
    pub previous: Config,
    pub draft: Config,
}
impl Plan {
    pub fn changes(&self) -> Vec<String> {
        ACTIONS
            .into_iter()
            .filter_map(|a| {
                let old = self.previous.bindings.get(a)?;
                let new = self.draft.bindings.get(a)?;
                (old != new).then(|| format!("{} · {} → {}", label(a), old, new))
            })
            .collect()
    }
    pub fn persist(&self) -> Result<(), String> {
        let store = self
            .store
            .as_ref()
            .ok_or("Synthetic shortcut preview cannot write.")?;
        let program = self.compositor.as_ref().ok_or("Compositor unavailable.")?;
        store.apply(self.before.as_deref(), &self.draft, |draft| {
            // Temporary validator input is removed even when validation fails.
            let mut temp = tempfile::NamedTempFile::new()
                .map_err(|_| "Cannot stage reviewed validator input.")?;
            serde_json::to_writer(&mut temp, draft)
                .map_err(|_| "Cannot encode reviewed shortcut draft.")?;
            temp.flush()
                .map_err(|_| "Cannot flush reviewed shortcut draft.")?;
            let path = temp.path().to_str().ok_or("Unsupported validation path.")?;
            let out = run(program, &["--validate-shortcuts", path])
                .ok_or("Compositor rejected the reviewed shortcut config.")?;
            serde_json::from_slice::<Config>(&out)
                .map_err(|_| "Compositor returned invalid normalization.")
        })
    }
}
#[derive(Clone)]
struct Store(PathBuf);
impl Store {
    fn user() -> Option<Self> {
        let theme = bd_theme::settings::ThemeStore::user()?;
        Some(Self(theme.path().parent()?.join("shortcuts.json")))
    }
    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        match fs::symlink_metadata(&self.0) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Shortcut configuration is unavailable.".into()),
            Ok(m) if !m.is_file() || m.len() > LIMIT => {
                return Err("Shortcut configuration is not a bounded regular file.".into());
            }
            _ => {}
        }
        let mut bytes = Vec::new();
        File::open(&self.0)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|_| "Cannot read shortcut configuration.")?;
        if bytes.len() as u64 > LIMIT {
            return Err("Shortcut configuration exceeds size limit.".into());
        }
        Ok(Some(bytes))
    }
    fn apply(
        &self,
        expected: Option<&[u8]>,
        draft: &Config,
        validate: impl FnOnce(&Config) -> Result<Config, &'static str>,
    ) -> Result<(), String> {
        if self.read()?.as_deref() != expected {
            return Err("Shortcut file changed. Refresh and review again.".into());
        }
        let canonical = validate(draft)?;
        if canonical != *draft {
            return Err(
                "Compositor normalization changed the reviewed bindings. Nothing saved.".into(),
            );
        }
        let parent = self.0.parent().ok_or("Missing settings directory.")?;
        fs::create_dir_all(parent).map_err(|_| "Cannot create Baby Dragon settings directory.")?;
        let lock_path = parent.join("shortcuts.lock");
        match fs::symlink_metadata(&lock_path) {
            Ok(m) if !m.is_file() => return Err("Invalid shortcut lock.".into()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err("Cannot inspect shortcut lock.".into());
            }
            _ => {}
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(lock_path)
            .map_err(|_| "Cannot open shortcut lock.")?;
        lock.try_lock()
            .map_err(|_| "Shortcut configuration is busy.")?;
        let _lock = Locked(lock);
        if self.read()?.as_deref() != expected {
            return Err("Shortcut file changed. Refresh and review again.".into());
        }
        let mut tmp =
            tempfile::NamedTempFile::new_in(parent).map_err(|_| "Cannot stage shortcut file.")?;
        serde_json::to_writer_pretty(&mut tmp, &canonical)
            .map_err(|_| "Cannot encode shortcut file.")?;
        tmp.write_all(b"\n")
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| "Cannot synchronize shortcut file.")?;
        if self.read()?.as_deref() != expected {
            return Err("Shortcut file changed during review. Nothing saved.".into());
        }
        tmp.persist(&self.0)
            .map_err(|_| "Cannot replace shortcut file.")?;
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

/// Unlocks when dropped. Closing the file is not enough: a helper that is being
/// started at that moment holds a copy of it, and with it the lock.
struct Locked(File);
impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub(crate) fn compositor() -> Option<PathBuf> {
    // Explicit absolute override for a known staged binary. Normal development
    // app entry point finds the sibling checkout; installed app uses /usr/bin.
    if let Some(path) = std::env::var_os("BD_COMPOSITOR_BIN").map(PathBuf::from) {
        return (path.is_absolute() && path.is_file()).then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    // Installed or live, the two belong together.
    let beside = exe.with_file_name("bd-compositor");
    if beside.is_file() {
        return Some(beside);
    }
    if let Some(dir) = exe.parent().and_then(Path::parent).and_then(Path::parent)
        && dir.file_name().is_some_and(|n| n == "bd-settings")
        && let Some(suite) = dir.parent()
    {
        let path = suite.join("bd-compositor/target/debug/bd-compositor");
        if path.is_file() {
            return Some(path);
        }
    }
    let path = PathBuf::from("/usr/bin/bd-compositor");
    path.is_file().then_some(path)
}
pub(crate) fn run(program: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut child = Command::new("/usr/bin/timeout")
        .args(["--kill-after=1s", "2s"])
        .arg(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut bytes = Vec::new();
    let read = child.stdout.take()?.take(LIMIT + 1).read_to_end(&mut bytes);
    let status = child.wait().ok()?;
    (status.success() && read.is_ok() && bytes.len() as u64 <= LIMIT).then_some(bytes)
}
pub fn load() -> Result<Loaded, String> {
    let program = compositor().ok_or("A shortcut-aware bd-compositor binary is not available.")?;
    let schema: Schema = serde_json::from_slice(
        &run(&program, &["--describe-shortcuts"])
            .ok_or("Compositor does not expose shortcut configuration.")?,
    )
    .map_err(|_| "Compositor returned invalid shortcut schema.")?;
    if !schema.supported() {
        return Err("Unsupported compositor shortcut schema.".into());
    }
    let store = Store::user().ok_or("No absolute Baby Dragon configuration directory.")?;
    let before = store.read()?;
    let current = match &before {
        Some(bytes) => serde_json::from_slice(bytes)
            .map_err(|_| "Invalid saved shortcut config. No changes allowed.")?,
        None => schema.defaults.clone(),
    };
    schema.validate(&current)?;
    Ok(Loaded {
        current,
        schema,
        persisted: before.is_some(),
        before,
        store: Some(store),
        compositor: Some(program),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflict_and_reserved_bindings_refused() {
        let s = fixture();
        assert!(s.supported());
        let mut c = s.defaults.clone();
        c.bindings.insert("close".into(), "Super+Space".into());
        assert!(s.validate(&c).is_err());
        c.bindings.insert("close".into(), "Ctrl+Q".into());
        assert!(s.validate(&c).is_err());
        c.bindings.insert("close".into(), "Ctrl+Alt+Q".into());
        assert!(s.validate(&c).is_ok());
        c.bindings.insert("close".into(), "Super+1".into());
        assert!(s.validate(&c).is_err());
        c.bindings.insert("close".into(), "Alt+Q".into());
        assert!(s.validate(&c).is_ok());
        // New fixed workspace chords have Shift and cannot invalidate a
        // user's existing editable Super+W or Super+T binding.
        assert!(s.reserved.contains(&"Super+Shift+W".to_owned()));
        assert!(s.reserved.contains(&"Super+Shift+T".to_owned()));
        c.bindings.insert("close".into(), "Super+W".into());
        assert!(s.validate(&c).is_ok());
        c.bindings.insert("close".into(), "Super+T".into());
        assert!(s.validate(&c).is_ok());
    }
    #[test]
    fn private_save_requires_validation_and_unchanged_reviewed_file() {
        let base = tempfile::tempdir().unwrap();
        let store = Store(base.path().join("baby-dragon/shortcuts.json"));
        let s = fixture();
        let mut changed = s.defaults.clone();
        changed.bindings.insert("close".into(), "Alt+Q".into());
        assert!(!store.0.exists());
        assert!(store.apply(None, &changed, |_| Err("invalid")).is_err());
        assert!(!store.0.parent().unwrap().exists());
        store.apply(None, &changed, |c| Ok(c.clone())).unwrap();
        let bytes = store.read().unwrap().unwrap();
        assert_eq!(serde_json::from_slice::<Config>(&bytes).unwrap(), changed);
        assert!(
            store
                .apply(None, &s.defaults, |_| panic!(
                    "stale file should reject before validation"
                ))
                .is_err()
        );
        assert_eq!(store.read().unwrap().unwrap(), bytes);
        assert!(
            store
                .apply(Some(&bytes), &s.defaults, |_| Ok(changed.clone()))
                .is_err()
        );
        assert_eq!(store.read().unwrap().unwrap(), bytes);
        store
            .apply(Some(&bytes), &s.defaults, |c| Ok(c.clone()))
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Config>(&store.read().unwrap().unwrap()).unwrap(),
            s.defaults
        );
    }
}
