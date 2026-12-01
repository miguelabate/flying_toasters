# Milestones

Ordered, shippable steps. Each one ends with `cargo test` passing and a binary you can run. Sizes are scope (how much new code), not calendar time. Spec details live in [SPEC.md](SPEC.md).

## 1. Skeleton and terminal lifecycle

**Size:** small

**Goal:** A Rust binary takes over the terminal and always gives it back.

**Scope:** `Cargo.toml` (edition 2021, `name = "flying-toasters"`, `license = "MIT"`, clap + crossterm), committed `Cargo.lock`, `main.rs`, `cli.rs` with `--help` / `--version` only, `terminal.rs` with `TerminalGuard` and idempotent `restore()`. Wire the panic hook. No sprites yet. `.gitignore` already excludes `/target` and `.env`. `LICENSE` (MIT, copyright Miguel Abate, 2026) is already in the repo.

**Acceptance:**

- On a tty, `cargo run` enters the alternate screen, hides the cursor, and shows a black screen.
- Any key, and Ctrl-C, leave the alternate screen, show the cursor, reset SGR, and return to the prompt with scrollback intact.
- `restore()` is safe to call twice (unit test). A forced panic still restores (manual check).
- Stdout not a tty: one line on stderr, exit code 1, terminal unchanged.
- `cargo test` passes.

## 2. Half-block framebuffer

Rendering later switched from half-blocks (`▀`) to braille dots (U+2800–U+28FF). This milestone is the historical record of the first framebuffer; the living description is in [SPEC.md](SPEC.md).

**Size:** medium

**Goal:** Pixels show up as `▀` cells, and a quiet frame does not redraw the screen.

**Scope:** `color.rs` and `framebuffer.rs`. Pixel buffer, cell encode, double-buffered cell diff, truecolor and ansi256 writers, synchronized-update wrap. Reused output `String`. A temporary moving pixel (deleted in milestone 3) proves the path on a real terminal.

**Acceptance:**

- Two stacked pixels encode to one `▀` with fg = top and bg = bottom. Black pixels use explicit black, not `CSI 0 m`.
- Diff of an unchanged cell buffer is empty. One changed cell does not rewrite an unchanged run.
- Ansi256 mapping tests: `(0,0,0) → 16`, `(255,255,255) → 255`, `(255,0,0) → 196`, `(128,128,128) → 244`.
- Manual: the test pixel moves on a truecolor terminal without a full-screen flash. `--color` is not wired yet; auto-detect is enough here.

## 3. Sprites and wing animation

**Size:** medium

**Goal:** An original toaster flaps, and a piece of toast is recognizable beside it.

**Scope:** `sprite.rs`, `sprites.rs`. Toaster within 20×14 px, three wing frames, ping-pong on a 220 ms clock. Toast within 10×8 px, plain slice with no wings, palette from the spec. Blit with transparent index 0 and clipping. Remove the milestone 2 test pixel. One stationary toaster plus one toast is enough on screen. Sprites are 1× only.

**Acceptance:**

- Sprite bytes live in source. No third-party image assets.
- Blit test: a transparent hole does not overwrite the destination; a clipped sprite draws only the visible part.
- Wing frame index follows wall-clock phase, including ping-pong (unit test with a fake clock).
- Manual: the wing silhouette actually changes, and toast is distinguishable from the toaster on an 80×24 terminal.

## 4. Motion, spawn, depth

**Size:** medium

**Goal:** A small flock flies top-right to bottom-left, wraps cleanly, and reads as layered.

**Scope:** `world.rs`. Subpixel `f32` positions, `dt` clamped to 50 ms, three layers (0.6× / 1.0× / 1.5× speed, far dimmed to 0.65). All sprites stay 1×; layers do not scale the art. Entry from the top or right edge only, spawn-time AABB rejection (4 px margin, 8 retries), painter's order. Default population 6 with toast ratio 0.33, hardcoded until milestone 5.

**Acceptance:**

- `step` moves by `v * dt` (unit test).
- An entity that walks off the left or bottom respawns off the top or right, never in the interior.
- Same seed, size, and tick count produce the same positions.
- On a sparse screen, initial boxes expanded by 4 px do not intersect.
- Manual: several toasters and some plain toast cross the screen on straight diagonals at the same pixel size; far ones are dimmer and slower; nothing pops in at center.

## 5. CLI configuration

**Size:** small

**Goal:** The flags in the spec control the world.

**Scope:** clap flags `--toasters`, `--speed`, `--fps`, `--toast-ratio`, `--color`, `--seed`, with the spec's defaults and ranges. `World::from_config`. `--help` mentions quit, `NO_COLOR`, and that `--color auto` falls back to 256 colors unless `COLORTERM` indicates truecolor (`--color truecolor` forces it).

**Acceptance:**

- Defaults: 6 objects, speed 1.0, 30 fps, toast ratio 0.33, color auto.
- `n = 6` and ratio `0.33` yield 2 toast and 4 toasters (unit test). Ratio `0` and `1` yield the obvious extremes.
- `--seed` matches the milestone 4 determinism test via the public config.
- Out-of-range values exit 2 with a clap error.
- `--color truecolor` and `--color ansi256` both produce a picture (manual). `--fps` does not change travel speed (same seed, same elapsed simulated time → same positions).

## 6. Resize, pacing, and restore polish

**Size:** medium

**Goal:** The session survives a real terminal: resize, a too-small window, and any exit path.

**Scope:** Resize rebuilds buffers and full-paints. Entities that miss the new screen respawn. Below 40×12, pause and show `terminal too small`; resume when large enough. Frame pacing stays on `poll`'s timeout. Audit the draw path for per-frame allocation. Confirm the Ctrl-C handler calls the same `restore()` as `Drop`.

**Acceptance:**

- Unit test: given a list of entities and a new size, the keep-or-respawn decision matches the spec.
- Unit test: a 50 ms clamp limits a stalled tick.
- Manual: dragging the window does not panic or tear into a cleared-and-stuck frame. A very small window shows the message and recovers when enlarged. Idle CPU is a sleeping process, not a spin. Panic and Ctrl-C both restore the shell.
- Linux plus one of Windows Terminal or macOS, if that host is available for the PR.

## 7. Packaging and demo

**Size:** small

**Goal:** Someone else can install it, read how to run it, and see a GIF.

**Scope:** Package metadata (`description`, `license = "MIT"`, `repository`, `readme`, `rust-version`). `LICENSE` is already the MIT text, copyright Miguel Abate, 2026; do not swap it. README rewritten for users: a terminal app you start by hand (no OS screensaver integration), install, run, flags, terminal requirements, original-art note, and links back to these docs. A short demo GIF (external recorder such as [vhs](https://github.com/charmbracelet/vhs)), with the command that produced it checked in (`demo.tape` or equivalent). Optional: a `cargo test` GitHub Actions workflow on ubuntu-latest.

**Acceptance:**

- `cargo install --path .` installs a `flying-toasters` binary.
- README matches the real flags (no aspirational options).
- GIF shows flapping wings, toast, diagonal motion, and a black background.
- `.gitignore` still excludes `/target`, `.env`, and `.env.*`. No secrets in the tree.
