# Baby Dragon Control Center

<img align="right" src="assets/icons/hicolor/256x256/apps/org.babydragon.settings.png" width="112" alt="Baby Dragon Control Center application icon">

**Make the desktop yours, with changes you explicitly choose.**

Preview shared color palettes, wallpaper, icon themes and font scale;
bring them together in reusable appearance bundles. Review input and
display profiles, audio devices, connectivity and global shortcuts in one
native settings interface.

Part of [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon) for Vesper
Linux. **Development preview** — shared appearance updates live; hardware
display changes remain startup configuration previews and physical desktop
verification is ongoing.

![Baby Dragon Control Center showing twelve shared color palettes and font scale controls](assets/screenshots/main.png)

*Real GPUI Control Center running in an isolated nested Wayland fixture. Controls are read-only in this capture.*

## Quick start

Use the pinned Rust compiler and Linux GPUI build/runtime dependencies.
Keep the required [Baby Dragon sibling checkouts](https://github.com/vesper-dynamics/baby-dragon#run-something)
side by side; from the integration repository run `./scripts/guide --deps bd-settings`
for the exact list. From this checkout:

```sh
cargo build --locked
./target/debug/bd-settings
```

## Features

- **Appearance** — all twelve shared bd-theme color palettes. Inspect swatches,
  stage a draft, then explicitly Apply the palette or the UI font scale
  (80–150%). Other bd-gui applications observe the same shared settings store.
  Shared controls, title text, text fields and document line geometry scale
  live; app-defined fixed pixels and terminal fonts do not implicitly change.
- **Bundles** — import a local version 1 `appearance.json` manifest with an
  optional bundled wallpaper, preview its palette, font scale, image and named
  installed XDG icon theme, then explicitly Apply all four preferences together.
  Export a new directory containing the current palette, scale, and wallpaper,
  with an optional icon theme override. Exports never overwrite existing paths.
- **Wallpaper** — choose a local PNG/JPEG/WebP with Browse or type an
  absolute path, preview bounded image pixels, or stage the built-in default.
  Review explicitly, then Apply. Only the shared Baby Dragon background
  preference changes; the original image never changes. The desktop
  revalidates the exact reviewed identity when rendering.
- **Display** — connected DRM connectors and advertised resolutions via
  bd-fetch, reviewed native-session startup argv including requested refresh
  rate and optional VRR. Copy a command without launching it or opening a seat.
- **Input** — draft XKB layouts, comma-separated variants/options, key repeat
  and optional native-only libinput mouse acceleration, then review and
  explicitly save a **new** JSON profile after actual compositor validation.
  Start a session with `--input-profile /absolute/file.json` to use it.
  Existing files are never overwritten; nested sessions leave native-only
  mouse options off. No current seat or Plasma settings change.
- **Audio** — list PipeWire/WirePlumber output devices, show the active default
  sink's volume and mute state, review a change to its volume, mute or default
  output. Explicit Apply verifies the reviewed device identity again.
- **Connectivity** — NetworkManager connectivity and hardware/software Wi-Fi
  radio state, BlueZ adapter power. Review then apply deliberate radio
  changes through normal system policy; no pairing or silent elevation.
- **Shortcuts** — inspect the actual compositor-defined action/key schema,
  edit a draft, reject conflicts, review the changed bindings, and Apply
  only after bd-compositor validates and normalizes that set. Saves
  `$XDG_CONFIG_HOME/baby-dragon/shortcuts.json` (or the normal HOME fallback)
  for an explicitly restarted Baby Dragon session. Workspace, media and
  VT/recovery keys remain immutable. The fixed workspace overview and tiling
  chords use Super+Shift+W/T, preserving existing editable Super+W/T bindings.

Hot display mode changes remain preview-only until the compositor exposes
a real live output configuration contract. The shortcut editor requires a
shortcut-aware sibling or installed bd-compositor binary; no inferred schema
is substituted when it is unavailable. Current scanout/refresh is not inferred
from advertised sysfs modes. The typed startup rate and VRR are checked later
by the native compositor before use; no display effect is applied by Settings.
Do not use a display launch command in a running graphical session.

The application uses `wpctl list`, inspect and get-volume where available,
and the system bus via `busctl` with activation and interactive authorization
disabled. No service manager is invoked, package installed, or host settings changed
on startup. Audio/network actions affect the relevant live service across
sessions, including Plasma; every effect requires a deliberate review and
Apply. Read-only status can be refreshed independently. An unavailable or
changed target is refused, and a timed-out write is not replayed. The app
does not store device identities, addresses or service responses.

## Verify

`./scripts/check` checks formatting, strict Clippy, tests, documentation,
desktop metadata, and each of the eight headless synthetic settings pages.
`./scripts/visual-smoke` renders an isolated private Wayland fixture.
No actual host control is exercised. Read-only fixtures are also available
with `bd-settings --fixture appearance` (or bundles, wallpaper, display, input, audio, connectivity,
shortcuts).

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md)


## Appearance bundles

![Control Center previewing the approved Vesper Dusk wallpaper, Vesper palette, system font scale, and icon theme](assets/screenshots/vesper-dusk.png)

*Real Vesper Dusk bundle preview in a disposable native Wayland session. The sample was copied to a temporary directory, and no settings were applied.*


A bundle is a normal local directory, not an executable installer:

```json
{
  "version": 1,
  "name": "Vesper Dusk",
  "palette": "vesper",
  "font_scale": 100,
  "font_family": "system",
  "icons": "hicolor",
  "wallpaper": "wallpaper.png"
}
```

The manifest must be called `appearance.json` (16 KiB maximum). Wallpaper is
`null` for the built-in background or a single sibling PNG/JPEG/WebP filename.
An imported image remains in the bundle directory; moving/deleting the bundle
later falls back to the desktop default. Preview is read-only and an Apply
refuses a changed manifest, image or shared appearance snapshot. The shared
settings are written once, under the existing appearance lock, preserving
other settings. No scripts, URLs, nested paths, extraction, font installation,
or icon installation are supported. Font family remains system-default; the
actual font scale is live. Named installed XDG icons affect supported desktop
icon lookups only, with fallback if the selected theme is missing. Existing
data directories and Plasma preferences are not modified.

Exports copy the reviewed current wallpaper and write the manifest last into
a new directory; they never change the active settings. An interrupted export
may leave a partial new directory, but never overwrites old files. Remove or
choose another empty destination yourself before retrying.

Try the approved [Vesper Dusk sample](assets/bundles/vesper-dusk/) by entering
its absolute `appearance.json` path in the Bundles page and choosing Preview.
The sample button looks in a stable executable-relative development checkout,
`BD_SETTINGS_BUNDLE_DIR` (an explicit absolute stable bundle root), and installed
XDG data directories; it never searches the current working directory. Keep
external bundles and their reviewed wallpaper images in a persistent directory.
Exports pin a newly created private directory and its parent using directory
file descriptors on Linux before writing create-new files; an adversarial
concurrent filesystem rename can still cause an interrupted export rather than
a successfully published path. No existing output file is overwritten.

[Baby Dragon family mark](assets/repo-mark.svg)

### Taskbar

Open Settings → Taskbar to choose panel or dock, edge, reservation, one to four workspace slots, visible items and pinned apps. The taskbar uses the shell-owned versioned contract; only Save taskbar writes the reviewed draft. The running Baby Dragon desktop watches the saved file. Appearance and wallpaper remain separate pages. Launch directly with `bd-settings --page taskbar`.
