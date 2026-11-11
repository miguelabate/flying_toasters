# flying-toasters

A small terminal screensaver in the spirit of Flying Toasters: winged toasters and pieces of toast drift diagonally across a black screen. Sprites are original pixel art, drawn with Unicode half-block characters so each cell shows two pixels (foreground = top, background = bottom).

The binary takes over a terminal, draws with Unicode half-blocks (`▀`, two pixels per cell), and restores the terminal on any key, Ctrl-C, or panic. Sprites and the rest of the tuning flags are still ahead; see the milestones.

- [SPEC.md](SPEC.md) — product and technical spec
- [MILESTONES.md](MILESTONES.md) — ordered, shippable milestones

When the packaging milestone lands, the intended install is `cargo install flying-toasters` (package and binary `flying-toasters`; this repo stays `flying_toasters`). License: MIT, copyright Miguel Abate, 2026. See [LICENSE](LICENSE).
