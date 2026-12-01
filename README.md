# flying-toasters

A terminal screensaver: original pixel-art toasters with flapping wings, and plain slices of toast, flying from the top-right toward the bottom-left on a black screen. Each cell is a Unicode half-block (`▀`), so one character shows two pixels.

![Toasters and toast flying across a black terminal](demo.gif)

Inspired by the classic screensaver of that name. The sprites are original. This project is not affiliated with Berkeley Systems or the After Dark trademark.

This is a terminal program you start by hand. It does not register with the operating system. There is no xscreensaver module, macOS `.saver`, GNOME or KDE screensaver hook, or idle detection.

## Install

Rust 1.74 or newer. From a clone of this repository:

```sh
cargo install --path .
```

That installs a `flying-toasters` binary. The package name uses a hyphen; this repository is `flying_toasters`.

From the git repository, without a local clone:

```sh
cargo install --git https://github.com/miguelabate/flying_toasters
```

The crate is not published on crates.io, so `cargo install flying-toasters` (with no `--path` or `--git`) will not work.

## Run

```sh
flying-toasters
```

The animation starts immediately. There is no menu.

```sh
flying-toasters --toasters 10 --speed 1.5 --fps 30 --toast-ratio 0.5
flying-toasters --color truecolor --seed 42
```

From a source checkout, without installing:

```sh
cargo run --release -- --seed 42
```

Any key (including Esc) or Ctrl-C quits. The program leaves the alternate screen, shows the cursor, and resets SGR, so the shell does not keep a black background. Scrollback is left intact.

If stdout is not a terminal, the program prints one line to stderr and exits with code 1. It does not change the terminal.

## Flags

These are the flags the binary actually accepts. Defaults match `flying-toasters --help`.

| Flag | Default | Range | Meaning |
| --- | --- | --- | --- |
| `-n, --toasters <N>` | 6 | 1..=64 | Total flying objects (toasters plus toast) |
| `-s, --speed <FLOAT>` | 1.0 | 0.1..=10.0 | Multiplies every layer's velocity |
| `-f, --fps <N>` | 30 | 1..=60 | Target frame rate. Does not change travel speed |
| `-t, --toast-ratio <FLOAT>` | 0.33 | 0.0..=1.0 | Fraction of objects that are toast |
| `-c, --color <MODE>` | `auto` | `auto`, `truecolor`, `ansi256` | Color encoding |
| `--seed <U64>` | entropy | any `u64` | RNG seed. Omit to draw entropy |
| `-h, --help` | | | Print help (see a summary with `-h`) |
| `-V, --version` | | | Print version |

Toast count is `round(n * ratio)`; the rest are toasters. Ratio `0` is all toasters, ratio `1` is all toast. A value outside a range above is a clap error and the process exits 2.

`--color auto` uses truecolor when `COLORTERM` contains `truecolor` or `24bit`. Otherwise it uses 256 colors, including over SSH when `COLORTERM` is unset. `TERM` is not consulted. `--color truecolor` forces truecolor. `--color ansi256` forces the 256-color fallback.

`NO_COLOR` is ignored. The screen is an image, and there is no monochrome mode.

## Terminal

- stdout must be a tty. Piping or redirecting the program is an error.
- Truecolor looks closest to the palette: kitty, WezTerm, Alacritty, ghostty, foot, GNOME Terminal / VTE, iTerm2, Windows Terminal. Over SSH, `--color auto` falls back to 256 colors unless `COLORTERM` is forwarded; pass `--color truecolor` when the local emulator supports it.
- Classic `cmd.exe` without virtual terminal processing is not supported. Windows Terminal is the supported Windows host.
- Below 40 columns or 12 rows the simulation pauses and the screen shows `terminal too small`. Enlarge the window and it resumes. The program does not exit.
- Quit with any key or Ctrl-C. Restore runs on a normal exit, on Ctrl-C, and on panic.

## Demo

The GIF above was recorded with [vhs](https://github.com/charmbracelet/vhs) from [`demo.tape`](demo.tape), after `cargo build --release`. The tape runs:

```sh
./target/release/flying-toasters --seed 42 --color truecolor --speed 1.5 --fps 30
```

Regenerate it with a local `vhs`, or with the official container:

```sh
cargo build --release
vhs demo.tape
# or:
docker run --rm -v "$PWD:/vhs" ghcr.io/charmbracelet/vhs demo.tape
```

The container has to be able to execute the release binary (same architecture and a compatible glibc).

## Docs

- [SPEC.md](SPEC.md) — product and technical spec
- [MILESTONES.md](MILESTONES.md) — ordered build milestones
- [LICENSE](LICENSE) — MIT, copyright Miguel Abate, 2026
