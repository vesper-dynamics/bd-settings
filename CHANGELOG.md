# Changes

## 0.7.0
- Sound, Wi-Fi and Bluetooth come from bd-system and follow changes as they happen.
- Wi-Fi passwords are typed in Settings, hidden unless shown, and go only to
  NetworkManager. The terminal prompt and `nmcli` are gone.
- Bluetooth lists known devices, to connect and disconnect.
- Default apps uses `bd_desktop::file_associations`.
- Fix a program started while settings were being saved keeping them locked.

## 0.5.0
- Native Control Center, shared palette selection, display startup preview,
  reviewed audio, Wi-Fi and Bluetooth controls, and read-only keybindings.

- Live shared UI typography scaling (80–150%) with explicit preview and Apply.
- Restart-only shortcut editor against the compositor-owned schema, with reviewed validation and atomic save.
- Explicit local wallpaper selection, bounded preview, default reset and reviewed shared background preference.
