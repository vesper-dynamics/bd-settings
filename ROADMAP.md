# Development roadmap

- Shared 80–150% UI typography scaling implemented; migrate outstanding app-owned fixed-pixel layouts and labels to the shared tokens where safe.
- Compositor-supported output mode query and transactional display settings
  with safe fallback and multi-output; no host compositor configuration.
- Restart-only compositor-owned keybinding editing is implemented. Physical
  keymap/keyboard validation, accessibility and conflict feedback remain.
- Device profile/input selection, Wi-Fi selection and Bluetooth pairing only
  with explicit validated operations and normal system authorization.
- Physical display/driver and accessibility testing; native session not
  assumed ready for daily use.
