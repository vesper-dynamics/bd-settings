//! Exercise the actual compositor's headless contract only in a temporary
//! application-owned test configuration. No live compositor is launched.
use bd_settings::shortcuts;
use std::path::PathBuf;
fn main() {
    assert_eq!(
        std::env::var("BD_SETTINGS_SHORTCUT_CHECK").as_deref(),
        Ok("private")
    );
    let config = PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").expect("fixture config"));
    assert!(config.starts_with("/tmp"));
    assert!(
        config
            .to_string_lossy()
            .starts_with("/tmp/bd-settings-check.")
    );
    let file = config.join("baby-dragon/shortcuts.json");
    assert!(!file.exists());
    let original = shortcuts::load().expect("actual compositor schema");
    assert!(!original.persisted && !file.exists());
    let mut invalid = original.current.clone();
    invalid
        .bindings
        .insert("close".into(), "Super+Space".into());
    assert!(original.review(invalid).is_err() && !file.exists());
    let mut draft = original.current.clone();
    draft.bindings.insert("close".into(), "Alt+Q".into());
    let plan = original.review(draft.clone()).unwrap();
    assert!(!file.exists());
    plan.persist()
        .expect("actual compositor validation and private atomic save");
    let saved = shortcuts::load().unwrap();
    assert!(saved.persisted && saved.current == draft);
    assert!(plan.persist().is_err(), "stale original must refuse repeat");
    assert_eq!(shortcuts::load().unwrap().current, draft);
    assert_eq!(saved.current.bindings.len(), 9);
    println!(
        "PASS actual compositor schema, reviewed private save, canonical reload and stale refusal"
    );
}
