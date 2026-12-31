# Handoff

Input page added: layouts, variants, XKB options, repeat rate/delay and optional
native mouse profile. Explicit reviewed new-file JSON export uses actual
headless compositor validation, directory inode binding and no-clobber save.
Ten tests and all seven headless pages passed, with real compositor XKB
validation (including rejection of unknown layout), exact private export
and repeat refusal. Actual private nested Input page rendered and inspected. No live input, user config or device access. Select the
saved profile explicitly on session startup. Physical input remains untested.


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

Wallpaper page: explicit native Browse or typed absolute path and Preview,
bounded PNG/JPEG/WebP decoder, full-image thumbnail (actual desktop framing
may crop), reset draft, modal review and stale-aware atomic apply through
ThemeStore. No wallpaper file is read just to display its saved preference.
Strict check passed eight core tests including actual generated PNG/JPEG/WebP
fixtures, corrupt decoder input, stale reviewed file and explicit default
reset; all six synthetic headless pages and actual compositor shortcut
contract passed. The native wallpaper page opened/rendered in the isolated
virtual Wayland session; screenshot inspected at target/visual-wallpaper.png.
The physical native file chooser and real user wallpaper change were not
exercised. No actual user image, settings or Plasma wallpaper was changed.

Taskbar configuration is now a Settings page backed by the desktop-owned
layout editor. It includes placement, dock/panel, reservation, workspace
count, ordered items and pins, with explicit stale-aware Save and draft
revert. The running nested desktop applies the saved layout without
restarting its workers. The installed app is called Settings. Strict check
passed 12 tests and all nine headless pages, with actual private nested
pointer-driven Save and live panel reanchor verified in bd-desktop's
panel-layout-smoke. No host settings were accessed or changed by the test.

## Content-first Settings

One compact header owns refresh and window controls. The category list
shows clear names and scrolls at small heights; each selected page owns
its own explanation. Appearance has softer palette tiles, one ordinary
text-size preview and explicit Apply actions next to their controls.
Ordinary refresh no longer adds a startup banner or obscures a bundle
result. Keep important status, warnings, drafts and review/apply paths.
Strict 12 tests, all nine headless pages, actual private bundle/apply/export
flow and compositor shortcut/input validation passed. The native Appearance
fixture rendered at 100% and 125%; the Taskbar fixture retained its control
positions. No host service, display or preference was changed.

## First native daily-use controls
Audio volume, mute and selection of an output now execute from the deliberate
control directly and re-read the exact observed identity/state. The
Connectivity page shows NetworkManager's cached nearby access points and an
explicit scan action. Selecting an open network verifies exact BSSID/device
and resulting active state; protected networks use NetworkManager's own
interactive nmcli prompt in Ember (Foot fallback), with no credentials in
Settings, command arguments, or logs. The user can refresh after completing
the prompt. Native masked password entry, hidden/enterprise profiles,
Bluetooth pairing/device controls, and actual physical radio changes remain
follow-up work. Strict checks passed 14 tests, headless pages and private
bundle/input/shortcut integration. Actual private Connectivity screenshot
used only synthetic SSIDs; no host network joined, scanned, or disconnected
by the checks.

## 2026-12-31 · Quick settings look

Every page is built from `section` in `view/mod.rs`, a roomier `bd_gui` tile.
Volume is the shared slider; `wanted_volume` keeps only the newest value while
one change is applied. Wi-Fi and Bluetooth switches still open a review.
`scripts/sound-smoke` drags the real slider against a fake wpctl.
Next, once approved: grow quick settings into these pages, then detach.

## 2026-12-31 · Growing panel

`--panel REQUEST` (from the shell only) shows the same pages in a layer surface
growing out of quick settings: `src/view/panel.rs`. `ControlCenter::place` says
where the pages are. Unsaved changes warn on Back and move to a window on an
outside click; a new page draft must be added to `ControlCenter::unsaved`.
File pickers and Wi-Fi password prompts first call `panel::uncover`, because
the panel would cover them. That path has no graphical test yet.
Dragging the header opens the window, then hands the drag to the compositor.
The panel stays, unseen, until the button is released: a drag whose first
surface disappears is cancelled.
