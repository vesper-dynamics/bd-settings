# Handoff

Initial native Control Center milestone: shared theme cards, validated
native display launch argv, WirePlumber sink/volume/mute, NetworkManager
Wi-Fi state/toggle and BlueZ adapter power with deliberate review/recheck.
Shortcut editing uses the owning compositor schema and validator; review,
stale-file refusal and atomic save are restart-only.
Shared UI font scaling now uses an optional bounded field and explicit Apply
through bd-theme/bd-gui; fixed-pixel app labels and terminal font sizes are
not automatically scaled. No physical modeset or
actual user service mutations in verification.

Run `./scripts/check` and isolated `./scripts/visual-smoke`. Live service
controls remain subject to current service availability and system policy.

Verification: strict `./scripts/check` passed; four synthetic adapter/model
tests, all five headless GUI pages, build, docs and desktop entry. All five
pages also mapped and rendered in the private virtual Wayland compositor with
disposable home/config/runtime and no live-service fixture effects. Screenshots
are local development artifacts in target/visual-*.png, not committed.

Second pass: shared appearance broker supports bounded integer UI font scale
(80–150%; shared controls, shaped text and document line geometry). Independent
process repaint and actual text/IME geometry were verified at the framework
level. Settings' own rendered controls inspected at 125%. The shortcut
editor queries the actual compositor schema, validates the reviewed full
config using its headless CLI and refuses stale file replacement. Actual
compositor validation, private atomic save, canonical reload and stale
refusal passed in disposable configuration. Six core tests, all five
headless pages and second-pass private Wayland appearance/shortcut render
passed. User preferences, display and services were not changed.
