# Working on bd-settings

Read architecture and HANDOFF first. Keep the five GPUI views independent from
OS adapters, state validation and display argv construction. Use the existing
bd-gui controls and bd-theme shared settings broker. Never add implicit
mutation; service operations require review and explicit Apply. Revalidate
identity and observed state after review. Do not start services, elevate,
install packages, open a physical seat, or touch actual user settings in tests.
Only use synthetic fixtures and fresh private Wayland/mount/net namespaces
for smoke checks. Run scripts/check and record exactly verified scope. Commit
as system with Agent and Requested-by trailers.
