# Ownership and effects

- `model`: reviewed typed intent, expected identity/state and validation.
- `backend`: read-only observations, bounded literal-argv commands, and
  mutations available solely via a reviewed intent. Output nodes are identified
  by numeric PipeWire ID, serial and name; default and observed volume/mute are
  rechecked. NetworkManager/BlueZ calls target unique D-Bus service owners,
  and BlueZ additionally checks adapter path, address and power state.
  The D-Bus call never requests interactive authorization. State comparison is
  optimistic revalidation, not an OS transaction or a guarantee against a
  concurrent external service change between check and apply. No auto-retry.
- `shortcuts`: query the owning compositor's headless schema, check local
  drafts against advertised actions/keys, review changes, then feed a private
  temporary file to its authoritative validator. Require the normalized config
  to equal the reviewed set. Stale original bytes, contended lock, unsupported
  schema or malformed results refuse the save. Atomic replace only
  `baby-dragon/shortcuts.json`; no live keymap or compositor is started.
- `wallpaper`: explicit native picker or absolute path; verified
  descriptor identity/read bound in bd-theme, supported first-image decoder
  with dimension and allocation limits, small preview thumbnail. Refresh
  reads the preference only; no image file is accessed without Browse or
  Preview. Review freezes the old preference and exact file identity.
  Apply revalidates dimensions and the identity inside the shared settings
  lock; no file mutation, download, copy or host wallpaper APIs.
- `input_profile`: independent versioned profile draft, bounded text fields,
  authoritative headless XKB compiler check, reviewed absolute new JSON path.
  Directory inode is pinned through publication and existing destinations
  are refused even on collision. Native mouse acceleration remains optional.
  No settings or running input device is changed by the export.
- `default_apps`: what opens links, files and folders. `xdg-mime` reads and writes, the
  result is read back, and only apps declaring a type are offered. The terminal list
  belongs to `bd_desktop::default_terminal`. Plasma ignores that one.
- `display`: reuse bd-fetch connected displays; validate connector/device and
  advertised resolution, parse explicitly typed refresh; construct literal
  native-session argv. No live modeset, fake config or display persistence.
- `view`: separate GPUI sections. Shared palette and UI font scale selection uses the actual bd-gui broker
  and shared bd-theme store, only on explicit Apply. Scale drafts preview text
  without writing and only shared typography scales in watching apps. System
  status reads and reviewed writes happen off the GUI thread; refresh uses
  a read-only snapshot. Modal review rechecks stale target after confirmation.
  Synthetic fixtures never use live services or settings writes.

Service query output is bounded to 64 KiB per command with a fixed timeout,
no shell interpretation and no stderr logs. The displayed audio names are
local observations, never persisted. Bluetooth addresses are only retained
in memory to distinguish adapter identity, never shown. Wi-Fi/adapter
operations may affect other sessions and are clearly labeled system-wide.
The existing owner of a real setting must expose a real contract before
Control Center claims to edit it.

- Taskbar embeds the shell-owned layout editor from bd-desktop; Settings owns
  user-facing customization. Explicit Save checks the loaded bytes and writes
  only the bounded Baby Dragon panel document. The desktop watches it and
  reanchors without restarting its service workers.
