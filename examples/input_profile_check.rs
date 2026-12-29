//! Actual headless compositor validation against an explicitly private fixture.
use bd_settings::input_profile::{Acceleration, Export, Profile};
use std::path::PathBuf;
fn main() {
    assert_eq!(
        std::env::var("BD_SETTINGS_INPUT_CHECK").as_deref(),
        Ok("private")
    );
    let dir = PathBuf::from(std::env::var_os("XDG_CONFIG_HOME").expect("fixture config"));
    assert!(dir.to_string_lossy().starts_with("/tmp/bd-settings-check."));
    let target = dir.join("input-profile.json");
    let profile = Profile::from_fields(
        "us,de",
        "dvorak,",
        "grp:alt_shift_toggle",
        "37",
        "450",
        Some((Acceleration::Flat, "0.25")),
    )
    .unwrap();
    let bad = Profile::from_fields("nonexistent_xkb_layout", "", "", "25", "200", None).unwrap();
    assert!(
        Export::review(bad, target.clone())
            .unwrap()
            .persist()
            .is_err()
    );
    assert!(!target.exists());
    let reviewed = Export::review(profile.clone(), target.clone()).unwrap();
    reviewed
        .persist()
        .expect("actual XKB validator and exact new-file export");
    assert_eq!(
        serde_json::from_slice::<Profile>(&std::fs::read(&target).unwrap()).unwrap(),
        profile
    );
    assert!(reviewed.persist().is_err());
    println!("PASS validated input profile publication and no-clobber repeat refusal");
}
