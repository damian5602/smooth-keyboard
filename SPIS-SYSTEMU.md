# Smooth Keyboard

- `keyboard.toml` defines the standalone add-on, settings, English and Polish descriptions. `src/bridge.rs` validates the manifest and follows the selected Smooth profile and its lifetime.
- `src/native.rs` manages two non-activating Windows surfaces, clock button registration, theme, animations, presses and gestures. `src/anchor.rs` handles island placement and docking with the local Smooth shell.
- `src/touch_kb.rs` contains the layouts, layers, accents and shift states. `src/ui.rs`, `src/view.rs` and `src/translations.tsv` draw localized controls.
- `src/main.rs` handles actions, `src/keys.rs` sends input to the focused control and `src/clips.rs` reads recent Smooth text items on demand.
- `package.ps1` builds the local ZIP and checksums. `test-package.ps1` exercises the installed layout in a temporary profile.
- `src/bridge.rs` publishes the listener state and PID in `data/keyboard.status.json` with SHA-256. The UI loop renews the report and clears the PID on exit.
