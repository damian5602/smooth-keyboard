# Credits and license

[@Battataa](https://github.com/Battataa) wrote the original [touch keyboard in Smooth PR #2004](https://github.com/fursonek/smooth/pull/2004), revision [600f8df](https://github.com/Battataa/smooth/tree/600f8df14fb7b6c19fe98222160dd50e15849670). [@damian5602](https://github.com/damian5602) adapted it as a standalone add-on on 2026-12-31.

- `src/touch_kb.rs` contains the original keyboard model and tests. `src/view.rs` adapts the Direct2D keyboard view, including the key geometry and hand-drawn glyphs. `src/translations.tsv` contains the keyboard strings from the original Smooth catalogs, with English fallback.
- `src/keys.rs`, `src/main.rs` and `src/native.rs` adapt input, gestures and actions from Smooth's platform and shell crates.
- `src/clips.rs` and the system contrast reader use the Smooth platform vault and color helpers.
- The standalone window, island tracking, listener and package scripts derive from [Smooth VPN](https://github.com/damian5602/smooth-vpn). The compositor, animation and geometry crates use [the same pinned Smooth revision](https://github.com/Battataa/smooth/tree/b6e65ca11fe2271163e748e6abfb129d8865e0c9/crates).

See [LICENSE](LICENSE) for GPL-3.0-only terms. Dependencies retain their original licenses. This local adaptation is independent of the upstream project.
