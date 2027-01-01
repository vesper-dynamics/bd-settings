# bd-settings · handoff

Updated 2026-12-31.

## True now

- Ten pages in the quick settings look, built from `section` in `src/view/mod.rs`.
- Opens as a window, or with `--panel REQUEST` (shell only) as a panel growing
  out of quick settings. `ControlCenter::place` says which.
- Leaving with unsaved changes warns; clicking away moves them to a window.
- Default apps saves at once to the standard `mimeapps.list`, through `xdg-mime`, and the
  terminal to `xdg-terminals.list`. See `scripts/default-apps-smoke`.
- Sound acts directly. Wi-Fi and Bluetooth power switches open a review.
- Wi-Fi scanning lists every network. Password networks use NetworkManager's own
  prompt in a terminal, so Settings never sees the password.
- Shortcut, input and taskbar files are checked by their owner before saving.

## Broken or untested

- No Bluetooth pairing or device list, only adapter power.
- Joining a network is untested on real hardware, as are hidden and enterprise networks.
- The Wi-Fi password prompt still opens in Ember or Foot, not the chosen terminal.
- File pickers and Wi-Fi prompts opened from the panel (`panel::uncover`) have no
  graphical test.
- Display and input changes take effect at the next session.
- Font scale misses fixed-size labels and terminal text.

## Next

- Bluetooth: scan, pair, connect and forget through BlueZ, with a synthetic service in tests.
- A native password field for Wi-Fi.
