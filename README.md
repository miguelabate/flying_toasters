# flying-toasters

A small terminal screensaver in the spirit of Flying Toasters. The sprites are original pixel art, drawn with Unicode braille dots so each cell is a 2×4 grid (one foreground color, the average of the lit dots, on an explicit black background).

The binary takes over a terminal and draws original pixel-art toasters and plain toast flying toward the lower left. Far sprites are slower and dimmer; nothing is scaled. Wings flap on a wall clock. Any key or Ctrl-C restores the terminal.

## Usage

```
cargo run
cargo run -- --toasters 10 --speed 2.0 --fps 60 --toast-ratio 0.5
cargo run -- --color truecolor --seed 42
```

Any key (including Esc) or Ctrl-C quits and restores the terminal.

| Flag | Default | Range | Meaning |
| --- | --- | --- | --- |
| `-n, --toasters <N>` | 6 | 1..=64 | Total flying objects (toasters + toast) |
| `-s, --speed <FLOAT>` | 1.0 | 0.1..=10.0 | Multiplies every layer's velocity |
| `-f, --fps <N>` | 30 | 1..=60 | Target frame rate; does not change travel speed |
| `-t, --toast-ratio <FLOAT>` | 0.33 | 0.0..=1.0 | Fraction of objects that are toast (`round(n * ratio)`) |
| `-c, --color <MODE>` | auto | `auto`, `truecolor`, `ansi256` | Color encoding |
| `--seed <U64>` | entropy | any `u64` | Reproduces the same flock |
| `-h, --help` / `-V, --version` | — | — | clap defaults |

Out-of-range values are a clap error (exit code 2). `NO_COLOR` is ignored because the output is an image, not text.

`--color auto` falls back to 256 colors unless `COLORTERM` contains `truecolor` or `24bit`. `--color truecolor` forces truecolor; `--color ansi256` forces the fallback.

- [SPEC.md](SPEC.md) — product and technical spec
- [MILESTONES.md](MILESTONES.md) — ordered, shippable milestones

When the packaging milestone lands, the intended install is `cargo install flying-toasters` (package and binary `flying-toasters`; this repo stays `flying_toasters`). License: MIT, copyright Miguel Abate, 2026. See [LICENSE](LICENSE).
