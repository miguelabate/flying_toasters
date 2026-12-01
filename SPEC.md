# Flying Toasters — spec

A Rust terminal screensaver: original pixel-art toasters with flapping wings, plus pieces of toast, flying diagonally on a black screen. Rendering uses Unicode braille dots (U+2800–U+28FF): each cell is a 2×4 subpixel grid, one foreground color per cell.

Inspired by the classic screensaver of that name. All sprites are original. This project is not affiliated with Berkeley Systems or the After Dark trademark, and it must not ship those assets.

## Goals

- Full-screen terminal takeover that always restores the terminal, including on panic and Ctrl-C.
- Readable toaster and toast at a typical 80×24 cell terminal.
- Smooth-looking motion: subpixel positions, diff redraws, no per-frame full-screen clear.
- A short CLI so density, speed, frame rate, toast mix, color mode, and seed are tunable.
- `cargo test` covers the framebuffer, blit, motion, and deterministic seed without a real tty.

## Non-goals

- Sound or music.
- Copying or tracing copyrighted sprites, palettes sampled from those sprites, or branded logos.
- Menus, HUD, settings UI, mouse interaction, config files, network.
- OS screensaver integration of any kind. No xscreensaver module, macOS `.saver`, GNOME or KDE screensaver hooks, idle detection, or install-as-screensaver behavior. This is a terminal program the user starts by hand.
- An in-app GIF recorder. The demo GIF is produced externally (see milestones).
- Honoring `NO_COLOR`. Output is an image; there is no meaningful monochrome mode. Document this in `--help`.

## User experience

Launch `flying-toasters` and the animation starts immediately. No menu. Nothing registers the process with the OS; the user starts and stops it themselves.

On start, if stdout is not a tty, print one line to stderr and exit with code 1. Do not enter raw mode.

When stdout is a tty:

1. Enter the alternate screen (`1049`), enable raw mode, hide the cursor.
2. Paint an explicit black frame (do not assume the theme background is black).
3. Run until quit.

Quit on any key press (including Esc and Ctrl-C as `0x03` or Ctrl+C). Ignore key releases. Do not enable mouse capture; a click does not quit and does not end the session. Bracketed paste quits on the first byte, which is fine.

Exit path (normal return, Ctrl-C handler, and panic) is one idempotent `restore()`:

- disable raw mode
- leave the alternate screen
- show the cursor
- reset SGR (`CSI 0 m`) so the shell does not keep a black background
- flush

Implement `restore` as a `Drop` guard held for the whole session, and call the same function from a panic hook and a Ctrl-C handler. `Drop` during unwind is the main path; the hook and handler cover abort-free panics that happen outside the guard and Windows console-control Ctrl-C, which may not arrive as a key. Restore must tolerate being called twice.

Resize (`SIGWINCH` / crossterm resize): read the new size, allocate new buffers, full-paint the next frame. Keep entities whose sprite still intersects the new screen. Respawn the rest using the normal entry rules. Do not panic.

If either dimension is below 40 columns or 12 rows, pause the simulation and draw a single centered message: `terminal too small`. When the terminal grows past the minimum, resume. Do not exit.

## Visuals

Black background is `#000000`, written explicitly on every painted cell.

Motion is diagonal from top-right to bottom-left: negative x, positive y (y grows downward). At `--speed 1.0` the mid layer moves at `vx = -20` px/s, `vy = +8` px/s. A toaster crosses a typical 80-column terminal (160 pixels wide) in about eight seconds.

Depth is three layers, chosen at spawn:

| Layer | Speed scale | RGB scale |
| --- | ---: | ---: |
| Far | 0.60 | 0.65 |
| Mid | 1.00 | 1.00 |
| Near | 1.50 | 1.00 |

Draw far, then mid, then near (painter's algorithm). Brightness is applied at blit time; sprite bytes stay canonical. Every sprite is drawn at 1×. Layers differ by speed and brightness only. No pixel-doubling and no other sprite scaling.

Respawn when the sprite is fully past the left edge (`x + width < 0`) or fully past the bottom (`y > pixel_height`). New entities enter from off-screen, never pop in mid-frame:

- right edge: `x = pixel_width + margin`, `y` random in the top 70% of the screen, or
- top edge: `y = -height - margin`, `x` random in the right 70%.

Pick the edge at random. `margin` is 4 pixels.

Overlap: on spawn, reject a candidate whose axis-aligned box, expanded by 8 pixels, intersects an existing entity. Retry up to 8 times, then spawn anyway so a crowded screen cannot stall. Do not steer during flight. Later overlap is allowed and reads as depth because of draw order. Hard separation in flight would bend the straight diagonals that sell the effect.

### Sprites

Original art only, stored as Rust byte arrays. No image files of third-party art.

Format:

```rust
struct Sprite {
    width: u8,
    height: u8,
    /// Row-major. 0 = transparent. Other values index the family palette.
    pixels: &'static [u8],
}
```

Toaster, 3/4 view, facing the direction of travel (lower-left). Wings trail to the right:

- Authored for the braille grid. On an 80×24 terminal the framebuffer is 160×96. The toaster stays well under half of either dimension so several can pass. The current art is 56×40.
- Body: glossy chrome, lighter on the top and front, darker olive/grey on the lower body and the leading side, two red-brown slot stripes on the top, a small lever.
- Wings: a matching feathered pair on the trailing side, three frames (up, level, down), ping-pong `0-1-2-1`. Body pixels are identical in every pose; only the wings change, and the silhouette must change, not just a pixel or two, or flapping disappears at 1×.
- Wing period 220 ms at speed 1.0. Scale the period by `1 / layer_speed` but clamp to 140–360 ms so far toasters still flap and near ones do not buzz.
- Animation advances on wall-clock time, not on frame count, so `--fps` changes smoothness only.

Toast:

- Plain slices only. No wings.
- An isometric rounded rhombus: lighter golden center, darker brown crust. The current art is 30×26. Distinct from the toaster at a glance.

### Palette

Original colors, not sampled from existing screensaver assets.

| Index | Role | Hex |
| ---: | --- | --- |
| 0 | transparent | — |
| 1 | outline | `#1C1E24` |
| 2 | highlight | `#F0F4F8` |
| 3 | light silver | `#C4CCD4` |
| 4 | mid silver | `#969C9E` |
| 5 | dark silver | `#4E545C` |
| 6 | olive | `#6A6234` |
| 7 | olive deep | `#3A3214` |
| 8 | slot | `#14110E` |
| 9 | slot stripe | `#9C3C1C` |
| 10 | slot glow | `#FF8C28` |
| 11 | lever | `#3A3E42` |
| 12 | feet | `#4A4030` |
| 13 | wing | `#FFF8F0` |
| 14 | wing shade | `#C8C0B0` |
| 15 | feather line | `#8A8274` |
| 16 | wing deep | `#6E6858` |
| 17 | crust dark | `#6A3010` |
| 18 | crust | `#C47830` |
| 19 | toast | `#CE8A3A` |
| 20 | toast light | `#F0C878` |
| 21 | crumb | `#F4E0A8` |
| 22 | thickness | `#8B4E1C` |

Toaster uses 1–16. Toast uses 17–22. Shades stay apart in the 256-color fallback. Apply the layer RGB scale after palette lookup.

## Rendering

Coordinate system: pixel `(0, 0)` is the top-left of the terminal. Cell `(col, row)` covers pixels `(col * 2 + dx, row * 4 + dy)` for `dx` in `0..2` and `dy` in `0..4`. A terminal of `cols × rows` is a framebuffer of `(cols * 2) × (rows * 4)` pixels.

Each dirty cell is one braille character in U+2800–U+28FF. Dot bits:

```
(0,0)=dot1 0x01    (1,0)=dot4 0x08
(0,1)=dot2 0x02    (1,1)=dot5 0x10
(0,2)=dot3 0x04    (1,2)=dot6 0x20
(0,3)=dot7 0x40    (1,3)=dot8 0x80
```

A dot is lit when its pixel is not `#000000`. The cell's single foreground is the integer average of the lit dots (`sum / count` per channel, truncating; unlit dots are excluded). Background stays explicit `#000000`. The braille pattern is part of the diff key, so a same-color cell with a different dot pattern is rewritten.

A fully black cell still paints explicit `#000000` foreground and background (U+2800 is fine). Do not emit `CSI 0 m` mid-frame; a reset would reveal the theme background. Reset only inside `restore()`.

Pipeline each tick:

1. Clear the pixel buffer to black (`fill`, no allocation).
2. Blit sprites far-to-near. Skip index 0. Truncate subpixel `f32` positions toward zero for the blit origin. Clip to the framebuffer; no wrap-draw.
3. Encode pixels into a cell buffer.
4. Diff against the previous cell buffer. Emit only changed cells.
5. Flush once. Swap cell buffers (`std::mem::swap`).

The presented frame is double-buffered (previous cells vs next cells). The pixel buffer is single-buffered and rebuilt every tick. That is enough: the grid is tiny, and the flicker source is terminal I/O, not pixel fill.

Diff writer:

- Track current cursor column and last SGR.
- A dirty cell at the cursor just continues the run.
- A gap emits `CUP` once, then the run.
- SGR is written only when fg or bg differs from the last SGR in this frame.
- Never emit `CSI 2 J` per frame. The first frame treats the previous buffer as "all unset" and paints every cell.
- Wrap each frame in synchronized update (`CSI ? 2026 h` … `CSI ? 2026 l`) so supporting terminals (kitty, wezterm, foot, ghostty, iTerm2, recent VTE) apply the diff atomically. Terminals that ignore the private mode still get a correct diff.

Truecolor SGR: `38;2;r;g;b` and `48;2;r;g;b`.

256-color fallback: xterm cube plus gray ramp. Integer math:

- Let `spread = max(r,g,b) - min(r,g,b)` and `avg = (r + g + b) / 3` (u16 sum, then divide).
- If `spread < 10`: when `avg <= 3`, return cube black `16` (gray-ramp 232 is `#080808`, a tinted background). Otherwise return `232 + clamp((avg - 8) / 10, 0, 23)`.
- Else return `16 + 36*q(r) + 6*q(g) + q(b)` where `q(c) = c * 5 / 255`.
- Locked test vectors: `(0,0,0) → 16`, `(255,255,255) → 255`, `(255,0,0) → 196`, `(128,128,128) → 244`.
- Ansi256 black follows the terminal palette and may not be pure `#000000`. Truecolor is the path that matches the spec palette.

`--color auto`: use truecolor when `COLORTERM` contains `truecolor` or `24bit`. Otherwise ansi256, including over SSH when `COLORTERM` is unset. `TERM` is ignored. `--color truecolor` forces truecolor; `--color ansi256` forces the fallback.

Target frame rate is 30 fps (`--fps`, clamped to 1..=60).

Timing: one loop. `event::poll` waits for the remainder of the frame, so input does not need a second thread and we do not busy-spin. Simulation uses wall-clock `dt` clamped to 50 ms so a hitch does not teleport sprites, and so `--fps` does not change travel speed. `--speed` and the layer scale are the only speed controls. Wing phase uses the same clock.

## CLI

Parser: clap derive. Invalid values are clap's error (exit 2). Defaults match this table and `--help`.

| Flag | Meaning | Default | Range |
| --- | --- | --- | --- |
| `-n, --toasters <N>` | Total flying objects (toasters + toast) | 6 | 1..=64 |
| `-s, --speed <FLOAT>` | Multiplies every layer velocity | 1.0 | 0.1..=10.0 |
| `-f, --fps <N>` | Target frame rate | 30 | 1..=60 |
| `-t, --toast-ratio <FLOAT>` | Fraction of objects that are toast | 0.33 | 0.0..=1.0 |
| `-c, --color <MODE>` | `auto`, `truecolor`, or `ansi256` | `auto` | — |
| `--seed <U64>` | RNG seed | entropy | any `u64` |
| `-h, --help` / `-V, --version` | clap defaults | — | — |

Toast count is `round(n * ratio)`; the rest are toasters. Ratio `0` is all toasters, `1` is all toast.

`--help` notes: any key quits; `NO_COLOR` is ignored; `--color auto` uses 256 colors unless `COLORTERM` indicates truecolor, and `--color truecolor` forces truecolor.

## Crates

| Crate | Why |
| --- | --- |
| `crossterm` 0.28 | Raw mode, alternate screen, cursor, resize events, key polling, Windows VT enablement. One dependency covers the platform split. |
| `clap` 4, `derive` feature | The flags above, ranges, and `--help` / `--version` without hand-rolled parsing. |
| `rand` 0.8, `StdRng` + `SeedableRng` | Seedable worlds for `--seed` and tests. Stay on 0.8 unless we deliberately raise MSRV. |

No `anyhow` / `color-eyre`. The app has a handful of I/O errors; `std::io::Result` plus a one-line stderr message is enough.

No `ctrlc` crate unless the Windows handler proves awkward with crossterm alone. Prefer a small OS handler next to `restore()` over an extra dependency.

**Ratatui: do not use it.** The screen is a pixel framebuffer, not widgets or layout. Ratatui's cell `Buffer` and diff overlap what we need, but we would still write the braille blitter and then translate into Ratatui's buffer and `CrosstermBackend`. Diff quality is the flicker strategy, and it should live in our code where we can test it. Ratatui is worth revisiting only if we add a real text UI.

Rust edition 2021. Planning MSRV: 1.74 (confirm when `Cargo.toml` is written). Commit `Cargo.lock`; this is a binary, not a library.

Planned `[package]` metadata:

- `name = "flying-toasters"` (binary name matches; the GitHub repo stays `flying_toasters`)
- `license = "MIT"`
- `repository` pointing at `flying_toasters`

`LICENSE` in the repo is the MIT text, copyright Miguel Abate, 2026.

## Architecture

```
src/
  main.rs          # CLI, panic hook, loop: poll → step → draw
  cli.rs           # clap Config, validation ranges
  terminal.rs      # TerminalGuard, restore(), event poll
  color.rs         # Rgb, palette scale, truecolor and ansi256 SGR
  framebuffer.rs   # pixel buffer, cell encode, diff writer
  sprite.rs        # Sprite, blit, FrameAnim
  sprites.rs       # toaster frames and toast bytes
  world.rs         # Entity, spawn, step, overlap, respawn
```

`main` owns the reused allocations: pixel buffer, two cell buffers, output `String`, and `World`. Render functions take those buffers by mutable reference and do not allocate after the first frame.

Loop sketch:

```
guard = TerminalGuard::enter()?;
hook  = panic hook that calls restore()
loop {
  poll(time_until_next_frame)
  if key press or ctrl-c → break
  if resize → rebuild buffers; if too small → message and continue
  world.step(dt)
  framebuffer.clear()
  world.blit_into(&mut framebuffer)
  diff_write(&mut out, &cells, &mut prev)
  stdout.write_all(&out)?; stdout.flush()?
}
drop(guard)
```

Suggested build order is [MILESTONES.md](MILESTONES.md). Each milestone leaves `cargo test` green and the binary runnable.

## Performance targets

These are engineering budgets, not CI gates. A laptop at 160×50 cells with 16 entities should spend well under 1 ms on clear + blit + diff, so the terminal write dominates. 30 fps is the default; 60 must be sustainable when `--fps 60` is set, because the grid is only a few tens of thousands of pixels.

Hard requirements:

- No per-frame heap allocation after startup (reuse the buffers above).
- No per-frame full-screen clear sequence.
- Bytes written scale with dirty cells. A second encode of an identical cell buffer writes nothing.
- Sleep via `poll`'s timeout, not a spin.

## Testing

In-module unit tests. No tty required. No snapshot images of third-party art.

- **Color.** Truecolor SGR for a known RGB. Ansi256 matches the locked vectors in Rendering: `(0,0,0) → 16`, `(255,255,255) → 255`, `(255,0,0) → 196`, `(128,128,128) → 244`.
- **Encode.** Eight subpixels become one braille character. Lit dots follow the bit table above. Foreground is the integer average of the lit dots; background is explicit black. A black cell carries explicit black, not a reset. A same-color, different-pattern cell is dirty.
- **Diff.** Encoding the same cells twice yields an empty write. Changing one cell yields a write that mentions that cell and does not rewrite an unchanged run elsewhere. Builder test can compare the output string.
- **Blit.** A sprite with a transparent hole leaves the destination pixel untouched. Clipping draws the on-screen part only.
- **World.** `step` with a fixed `dt` moves by `v * dt`. An entity placed one pixel from the left edge respawns with `x` at the right entry or `y` above the top, never in the interior. Two worlds with the same seed, size, config, and tick count have equal positions (compare after N steps). Spawn on a sparse screen produces no expanded-AABB intersections.
- **CLI.** `Config` defaults and toast/toaster split (`n = 6`, ratio `0.33` → 2 toast and 4 toasters). Out-of-range values are left to a clap parse test where cheap.

Manual checks once a milestone has visuals (record in the PR, not as a unit test): no flicker on a truecolor terminal, quit restores the prompt, resize does not panic, Windows Terminal and a Linux VTE terminal both show black plus sprites.

## Cross-platform

crossterm is the only platform layer. Do not call `termios` or Win32 directly unless the Ctrl-C handler forces a tiny `cfg` block.

- **Linux.** Primary target. Truecolor in kitty, wezterm, alacritty, ghostty, gnome-terminal / VTE, foot. Alternate screen and `SIGWINCH` go through crossterm.
- **macOS.** iTerm2, kitty, WezTerm, Alacritty behave like Linux. Apple Terminal.app truecolor support depends on the macOS version; if auto-detect falls back to ansi256, `--color truecolor` is the override. Confirm alternate-screen restore against Terminal.app when a Mac is available.
- **Windows.** Windows Terminal is the supported host. crossterm turns on `ENABLE_VIRTUAL_TERMINAL_PROCESSING`. Classic `cmd.exe` without VT is unsupported. Ctrl-C must hit `restore()` even when it arrives as a console control event rather than a key.
- **SSH.** The remote program only emits bytes; color quality is the local emulator's. `COLORTERM` is often not forwarded, so `--color auto` selects ansi256. Pass `--color truecolor` when the local emulator supports it.

## Decisions

1. **Toast.** Plain slices. No winged toast.
2. **Depth.** Speed and brightness only. All sprites are 1×. No pixel-doubling or other scaling.
3. **License.** MIT. Copyright Miguel Abate, 2026. `Cargo.toml` will set `license = "MIT"`.
4. **Names.** Package and binary are `flying-toasters`. The repo stays `flying_toasters`.
5. **OS integration.** None. No xscreensaver, `.saver`, idle detection, or system hooks. The user starts the terminal app manually.
6. **Color.** `--color auto` uses 256 colors when `COLORTERM` does not indicate truecolor. `--color truecolor` forces truecolor.
