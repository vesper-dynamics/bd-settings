# Security

Control Center queries only bounded local service observations and connected
display resolutions. It performs no automatic mutations. Explicitly reviewed
audio, Wi-Fi and Bluetooth requests use a fresh target/state check; failures
are not automatically replayed. No shell, elevation, credential retrieval,
host display changes, or service-manager commands. Audio node identifiers and
Bluetooth addresses are retained in memory only; no raw service output is
persisted. Report issues privately without personal device information.
