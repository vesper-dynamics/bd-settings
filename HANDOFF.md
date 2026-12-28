# Handoff

Initial native Control Center milestone: shared theme cards, validated
native display launch argv, WirePlumber sink/volume/mute, NetworkManager
Wi-Fi state/toggle and BlueZ adapter power with deliberate review/recheck.
Built-in shortcut viewer is read-only; font-scale and shortcut editing need
shared framework/compositor configuration hooks. No physical modeset or
actual user service mutations in verification.

Run `./scripts/check` and isolated `./scripts/visual-smoke`. Live service
controls remain subject to current service availability and system policy.

Verification: strict `./scripts/check` passed; four synthetic adapter/model
tests, all five headless GUI pages, build, docs and desktop entry. All five
pages also mapped and rendered in the private virtual Wayland compositor with
disposable home/config/runtime and no live-service fixture effects. Screenshots
are local development artifacts in target/visual-*.png, not committed.
