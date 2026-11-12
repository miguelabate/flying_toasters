# flying-toasters

A small terminal screensaver in the spirit of Flying Toasters. The sprites are original pixel art, drawn with Unicode half-block characters so each cell shows two pixels (foreground = top, background = bottom).

The binary takes over a terminal and draws original pixel-art toasters (32 by 24, with feathered wings) and a plain slice of toast (16 by 12) with Unicode half-blocks (`▀`). Wings flap on a 220 ms clock. Any key or Ctrl-C restores the terminal. Density, speed, and the other tuning flags are still ahead.

```
cargo run
cargo run -- --color truecolor
cargo run -- --color ansi256
```

`--color auto` (the default) uses truecolor when `COLORTERM` contains `truecolor` or `24bit`, and 256 colors otherwise.

- [SPEC.md](SPEC.md) — product and technical spec
- [MILESTONES.md](MILESTONES.md) — ordered, shippable milestones

When the packaging milestone lands, the intended install is `cargo install flying-toasters` (package and binary `flying-toasters`; this repo stays `flying_toasters`). License: MIT, copyright Miguel Abate, 2026. See [LICENSE](LICENSE).
