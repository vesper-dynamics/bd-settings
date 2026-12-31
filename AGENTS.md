# Working on bd-settings

Change desktop settings, as a window or as a panel grown from quick settings.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [src/view/mod.rs](src/view/mod.rs) and [src/view/panel.rs](src/view/panel.rs); [ownership](docs/architecture.md).

**Rules here**

- Keep the nine pages independent from OS adapters, state validation and display argv.
- Use bd-gui controls and the bd-theme settings broker.
- Never add implicit mutation. Service operations need review and explicit Apply; sound is the one
  exception and acts directly. Revalidate identity and observed state after review.
- Add every new page draft to `ControlCenter::unsaved`.
- Tests never start services, elevate, install packages, open a physical seat or touch real settings.
