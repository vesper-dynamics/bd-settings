# bd-settings

<img align="right" src="assets/repo-mark.svg" width="96" height="96" alt="Baby Dragon Control Center mark">

**Baby Dragon Control Center** is the native GPUI settings hub for the
[Baby Dragon desktop suite](https://github.com/vesper-dynamics/baby-dragon).

```sh
cargo build --locked
./target/debug/bd-settings
```

- **Appearance** — all twelve shared bd-theme color palettes. Inspect swatches,
  stage a draft, then explicitly Apply the palette or the UI font scale
  (80–150%). Other bd-gui applications observe the same shared settings store.
  Shared controls, title text, text fields and document line geometry scale
  live; app-defined fixed pixels and terminal fonts do not implicitly change.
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
desktop metadata, and each of the seven headless synthetic settings pages.
`./scripts/visual-smoke` renders an isolated private Wayland fixture.
No actual host control is exercised. Read-only fixtures are also available
with `bd-settings --fixture appearance` (or wallpaper, display, input, audio, connectivity,
shortcuts).

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md)
