# bd-settings · handoff

Updated 2027-01-02.

## True now

- Ten pages in the quick settings look, built from `section` in `src/view/mod.rs`.
- Opens as a window, or with `--panel REQUEST` (shell only) as a panel growing
  out of quick settings. `ControlCenter::place` says which.
- Leaving with unsaved changes warns; clicking away moves them to a window.
- Default apps saves at once to the standard `mimeapps.list`, through `xdg-mime`, and the
  terminal to `xdg-terminals.list`. See `scripts/default-apps-smoke`.
- Sound, Wi-Fi and Bluetooth come from bd-system. Sound, joining and connecting act
  directly; the Wi-Fi and Bluetooth power switches open a review.
- A Wi-Fi password is typed in the page, goes only to NetworkManager and is saved only
  if chosen. Refused, denied and missing services are said in words.
- `scripts/sound-smoke` and `scripts/connectivity-smoke` use stand-in services.
- Shortcut, input and taskbar files are checked by their owner before saving.

## Broken or untested

- No Bluetooth pairing. Known devices can be connected and disconnected.
- No sound, Wi-Fi or Bluetooth action has been tried on real hardware. Hidden and
  enterprise networks are not supported.
- File pickers opened from the panel (`panel::uncover`) have no
  graphical test.
- Display and input changes take effect at the next session.
- Font scale misses fixed-size labels and terminal text.

## Next

- Bluetooth: look for, pair and forget devices through bd-system.
