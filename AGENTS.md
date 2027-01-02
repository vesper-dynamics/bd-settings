# Working on bd-settings

Change desktop settings, as a window or as a panel grown from quick settings.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [src/view/mod.rs](src/view/mod.rs) and [src/view/panel.rs](src/view/panel.rs); [ownership](docs/architecture.md).

**Rules here**

- Keep the ten pages independent from OS adapters, state validation and display argv.
- Use bd-gui controls and the bd-theme settings broker.
- Never add implicit mutation. Switching a radio, disconnecting or forgetting a network opens a review;
  sound, default apps, joining and connecting act directly. bd-system checks the target.
- Add every new page draft to `ControlCenter::unsaved`.
- Tests never start services, elevate, install packages, open a physical seat or touch real settings.
