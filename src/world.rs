//! Flock motion, spawning, and depth.
//!
//! Sprites fly from the top-right toward the bottom-left. Far ones are slower
//! and dimmer. Nothing is scaled. A fixed seed reproduces the same paths.

use std::time::Duration;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::cli::Config;
use crate::framebuffer::Framebuffer;
use crate::sprite::{blit, blit_with_brightness, wing_frame, WING_PERIOD};
use crate::sprites::{PALETTE, TOAST, TOASTER};

/// Mid-layer velocity at speed 1. Pixels per second. x decreases, y increases.
///
/// Doubled from the half-block grid (`-10`, `+4`) so an 80-column terminal
/// (160 pixels wide) still takes about eight seconds to cross.
pub const BASE_VX: f32 = -20.0;
pub const BASE_VY: f32 = 8.0;

/// Maximum simulated step, in seconds (50 ms).
///
/// A hitch longer than this does not teleport sprites. This is the only
/// copy of that limit.
pub const DT_MAX: f32 = 0.05;

const SPAWN_MARGIN: f32 = 4.0;
const SEPARATION: f32 = 8.0;
const SPAWN_TRIES: usize = 8;

/// World knobs assembled from the CLI config. Defaults live in [`Config`].
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub seed: u64,
    pub count: usize,
    pub speed: f32,
    pub toast_ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toaster,
    Toast,
}

impl Kind {
    fn size(self) -> (f32, f32) {
        let sprite = match self {
            Self::Toaster => TOASTER[0],
            Self::Toast => &TOAST,
        };
        (f32::from(sprite.width), f32::from(sprite.height))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Far,
    Mid,
    Near,
}

impl Layer {
    fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Far,
            1 => Self::Mid,
            _ => Self::Near,
        }
    }

    pub fn speed(self) -> f32 {
        match self {
            Self::Far => 0.6,
            Self::Mid => 1.0,
            Self::Near => 1.5,
        }
    }

    /// Far sprites are dimmed. Mid and near stay at the canonical palette.
    pub fn brightness(self) -> f32 {
        match self {
            Self::Far => 0.65,
            Self::Mid | Self::Near => 1.0,
        }
    }

    /// `220 / layer_speed` milliseconds, clamped so far wings still flap and
    /// near wings do not buzz.
    pub fn wing_period(self) -> Duration {
        let base = WING_PERIOD.as_millis() as f32;
        let ms = (base / self.speed()).round() as u64;
        Duration::from_millis(ms.clamp(140, 360))
    }
}

#[derive(Clone, Copy, Debug)]
struct Entity {
    kind: Kind,
    layer: Layer,
    x: f32,
    y: f32,
    flap_offset_ms: u64,
}

/// One flock. Positions are subpixel `f32`.
pub struct World {
    rng: StdRng,
    pixel_w: f32,
    pixel_h: f32,
    speed: f32,
    entities: Vec<Entity>,
}

impl World {
    pub fn new(settings: Settings, pixel_width: u16, pixel_height: u16) -> Self {
        let mut world = Self {
            rng: StdRng::seed_from_u64(settings.seed),
            pixel_w: f32::from(pixel_width),
            pixel_h: f32::from(pixel_height),
            speed: settings.speed,
            entities: Vec::with_capacity(settings.count),
        };
        let toast = toast_count(settings.count, settings.toast_ratio);
        for index in 0..settings.count {
            let kind = if index < toast {
                Kind::Toast
            } else {
                Kind::Toaster
            };
            let layer = Layer::from_index(index);
            let offset = world.gen_f32(0.0, 220.0) as u64;
            let entity = world.spawn_entity(kind, layer, offset, None);
            world.entities.push(entity);
        }
        world
    }

    /// Build the flock from parsed command-line configuration.
    pub fn from_config(config: &Config, pixel_width: u16, pixel_height: u16) -> Self {
        Self::new(
            Settings {
                seed: config.resolved_seed(),
                count: config.toasters(),
                speed: config.speed(),
                toast_ratio: config.toast_ratio(),
            },
            pixel_width,
            pixel_height,
        )
    }

    pub fn step(&mut self, dt: f32) {
        let dt = clamped_dt(dt);
        let speed = self.speed;
        for entity in &mut self.entities {
            let scale = entity.layer.speed();
            entity.x += BASE_VX * speed * scale * dt;
            entity.y += BASE_VY * speed * scale * dt;
        }
        for index in 0..self.entities.len() {
            if self.is_off(index) {
                self.respawn(index);
            }
        }
    }

    /// Far, then mid, then near. Brightness is applied at blit time.
    pub fn draw(&self, fb: &mut Framebuffer, elapsed: Duration) {
        for layer in [Layer::Far, Layer::Mid, Layer::Near] {
            for entity in &self.entities {
                if entity.layer != layer {
                    continue;
                }
                let sprite = match entity.kind {
                    Kind::Toast => &TOAST,
                    Kind::Toaster => {
                        let clock =
                            elapsed.saturating_add(Duration::from_millis(entity.flap_offset_ms));
                        TOASTER[wing_frame(clock, layer.wing_period())]
                    }
                };
                let brightness = layer.brightness();
                if brightness >= 1.0 {
                    blit(fb, sprite, entity.x, entity.y, &PALETTE);
                } else {
                    blit_with_brightness(fb, sprite, entity.x, entity.y, &PALETTE, brightness);
                }
            }
        }
    }

    /// Keep sprites that still intersect the new screen. The rest enter from
    /// the top or right edge of that screen, never the interior.
    ///
    /// Size is updated first so entry positions use the new edges.
    pub fn resize(&mut self, pixel_width: u16, pixel_height: u16) {
        self.pixel_w = f32::from(pixel_width);
        self.pixel_h = f32::from(pixel_height);
        for index in 0..self.entities.len() {
            let on_screen = sprite_on_screen(&self.entities[index], self.pixel_w, self.pixel_h);
            if !on_screen {
                self.respawn(index);
            }
        }
    }

    /// True when this flock was already laid out for `pixel_width` × `pixel_height`.
    pub fn screen_is(&self, pixel_width: u16, pixel_height: u16) -> bool {
        self.pixel_w == f32::from(pixel_width) && self.pixel_h == f32::from(pixel_height)
    }

    /// Place every entity on an entry edge. Used when the flock has not been
    /// shown yet, so a later grow cannot keep a sprite in the interior.
    pub fn respawn_all(&mut self, pixel_width: u16, pixel_height: u16) {
        self.pixel_w = f32::from(pixel_width);
        self.pixel_h = f32::from(pixel_height);
        for index in 0..self.entities.len() {
            self.respawn(index);
        }
    }

    fn is_off(&self, index: usize) -> bool {
        let entity = &self.entities[index];
        let (width, _) = entity.kind.size();
        entity.x + width < 0.0 || entity.y > self.pixel_h
    }

    fn respawn(&mut self, index: usize) {
        let kind = self.entities[index].kind;
        let layer = self.entities[index].layer;
        let offset = self.entities[index].flap_offset_ms;
        let entity = self.spawn_entity(kind, layer, offset, Some(index));
        self.entities[index] = entity;
    }

    fn spawn_entity(
        &mut self,
        kind: Kind,
        layer: Layer,
        flap_offset_ms: u64,
        skip: Option<usize>,
    ) -> Entity {
        let mut chosen = self.random_entry(kind, layer, flap_offset_ms);
        for _ in 1..SPAWN_TRIES {
            if !self.hits(skip, &chosen) {
                return chosen;
            }
            chosen = self.random_entry(kind, layer, flap_offset_ms);
        }
        chosen
    }

    fn random_entry(&mut self, kind: Kind, layer: Layer, flap_offset_ms: u64) -> Entity {
        let (_, height) = kind.size();
        let (x, y) = if self.rng.gen_bool(0.5) {
            let y = self.gen_f32(0.0, self.pixel_h * 0.7);
            (self.pixel_w + SPAWN_MARGIN, y)
        } else {
            let x = self.gen_f32(self.pixel_w * 0.3, self.pixel_w);
            (x, -height - SPAWN_MARGIN)
        };
        Entity {
            kind,
            layer,
            x,
            y,
            flap_offset_ms,
        }
    }

    fn gen_f32(&mut self, lo: f32, hi: f32) -> f32 {
        if hi <= lo {
            lo
        } else {
            self.rng.gen_range(lo..hi)
        }
    }

    fn hits(&self, skip: Option<usize>, candidate: &Entity) -> bool {
        self.entities
            .iter()
            .enumerate()
            .any(|(index, other)| skip != Some(index) && expanded_overlap(candidate, other))
    }
}

/// Overlap with the half-open screen `[0, width) × [0, height)`. A point on
/// the far edge does not intersect, matching a blit that would clip it away.
fn sprite_on_screen(entity: &Entity, pixel_w: f32, pixel_h: f32) -> bool {
    if pixel_w <= 0.0 || pixel_h <= 0.0 {
        return false;
    }
    let (width, height) = entity.kind.size();
    entity.x < pixel_w && entity.x + width > 0.0 && entity.y < pixel_h && entity.y + height > 0.0
}

fn clamped_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, DT_MAX)
    } else {
        DT_MAX
    }
}

fn expanded_overlap(a: &Entity, b: &Entity) -> bool {
    let (aw, ah) = a.kind.size();
    let (bw, bh) = b.kind.size();
    inflate(a.x, a.y, aw, ah).intersects(inflate(b.x, b.y, bw, bh))
}

struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn intersects(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

fn inflate(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        x: x - SEPARATION,
        y: y - SEPARATION,
        w: w + SEPARATION * 2.0,
        h: h + SEPARATION * 2.0,
    }
}

/// `round(count * ratio)`, clamped to `0..=count`.
pub fn toast_count(count: usize, ratio: f32) -> usize {
    if count == 0 || !ratio.is_finite() || ratio <= 0.0 {
        return 0;
    }
    let rounded = (count as f32 * ratio).round();
    if rounded >= count as f32 {
        count
    } else {
        rounded as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{scale_rgb, ColorMode};
    use crate::framebuffer::Framebuffer;
    use crate::sprites::PALETTE;
    use clap::Parser;

    fn config(args: &[&str]) -> Config {
        let mut argv = vec!["flying-toasters"];
        argv.extend_from_slice(args);
        Config::try_parse_from(argv).expect("test args should parse")
    }

    fn world(seed: u64, count: usize, width: u16, height: u16) -> World {
        let seed = seed.to_string();
        let count = count.to_string();
        World::from_config(
            &config(&["--seed", &seed, "--toasters", &count]),
            width,
            height,
        )
    }

    fn kind_counts(world: &World) -> (usize, usize) {
        let toast = world
            .entities
            .iter()
            .filter(|entity| entity.kind == Kind::Toast)
            .count();
        (toast, world.entities.len() - toast)
    }

    fn mid_at(x: f32, y: f32) -> Entity {
        Entity {
            kind: Kind::Toaster,
            layer: Layer::Mid,
            x,
            y,
            flap_offset_ms: 0,
        }
    }

    fn toast_at(x: f32, y: f32) -> Entity {
        Entity {
            kind: Kind::Toast,
            layer: Layer::Far,
            x,
            y,
            flap_offset_ms: 0,
        }
    }

    fn is_entry(entity: &Entity, pixel_w: f32, pixel_h: f32) -> bool {
        let (_, height) = entity.kind.size();
        let from_right = (entity.x - (pixel_w + SPAWN_MARGIN)).abs() < 0.02
            && (0.0..pixel_h * 0.7).contains(&entity.y);
        let from_top = (entity.y - (-height - SPAWN_MARGIN)).abs() < 0.02
            && entity.x >= pixel_w * 0.3 - 0.02
            && entity.x < pixel_w + 0.02;
        from_right || from_top
    }

    fn is_interior(entity: &Entity, pixel_w: f32, pixel_h: f32) -> bool {
        entity.x >= 0.0 && entity.x < pixel_w && entity.y >= 0.0 && entity.y < pixel_h
    }

    /// Spec geometry, written out so the test does not call the production predicate.
    fn intersects_screen(entity: &Entity, pixel_w: f32, pixel_h: f32) -> bool {
        let (width, height) = entity.kind.size();
        entity.x < pixel_w
            && entity.x + width > 0.0
            && entity.y < pixel_h
            && entity.y + height > 0.0
    }

    #[test]
    fn step_moves_by_velocity_times_dt_and_clamps() {
        let mut world = world(1, 1, 800, 600);
        world.entities[0] = mid_at(100.0, 50.0);
        world.step(0.01);
        assert!((world.entities[0].x - 99.8).abs() < 1e-3);
        assert!((world.entities[0].y - 50.08).abs() < 1e-3);

        world.entities[0].layer = Layer::Far;
        let x = world.entities[0].x;
        let y = world.entities[0].y;
        world.step(1.0);
        let dt = DT_MAX;
        assert!((world.entities[0].x - (x + BASE_VX * 0.6 * dt)).abs() < 1e-3);
        assert!((world.entities[0].y - (y + BASE_VY * 0.6 * dt)).abs() < 1e-3);
    }

    #[test]
    fn a_stalled_tick_does_not_teleport() {
        for stall in [1.0_f32, 100.0, f32::INFINITY, f32::NAN] {
            let mut stalled = world(3, 1, 800, 600);
            let mut capped = world(3, 1, 800, 600);
            stalled.entities[0] = mid_at(200.0, 80.0);
            capped.entities[0] = mid_at(200.0, 80.0);
            stalled.step(stall);
            capped.step(DT_MAX);
            assert_eq!(
                stalled.entities[0].x.to_bits(),
                capped.entities[0].x.to_bits(),
                "stall {stall}"
            );
            assert_eq!(
                stalled.entities[0].y.to_bits(),
                capped.entities[0].y.to_bits(),
                "stall {stall}"
            );
        }

        let mut world = world(3, 1, 800, 600);
        world.entities[0] = mid_at(200.0, 80.0);
        world.step(1.0);
        let teleported_x = 200.0 + BASE_VX * 1.0;
        assert!(
            (world.entities[0].x - teleported_x).abs() > 1.0,
            "a one-second hitch must not apply the full dt"
        );
        assert!((world.entities[0].x - (200.0 + BASE_VX * DT_MAX)).abs() < 1e-3);
        assert!((world.entities[0].y - (80.0 + BASE_VY * DT_MAX)).abs() < 1e-3);
        assert_eq!(clamped_dt(1.0).to_bits(), DT_MAX.to_bits());
    }

    #[test]
    fn resize_keeps_intersecting_sprites_and_respawns_the_rest() {
        let new_w = 200u16;
        let new_h = 120u16;
        let pw = f32::from(new_w);
        let ph = f32::from(new_h);
        let (tw, th) = Kind::Toaster.size();
        let (sw, sh) = Kind::Toast.size();

        // Larger than the resize target, so a sprite can be on the old screen
        // and still miss the new one.
        let mut flock = world(11, 10, 400, 300);
        let cases = [
            (mid_at(12.0, 8.0), true),
            (mid_at(1.0 - tw, 8.0), true),
            (mid_at(pw - 1.0, 8.0), true),
            (mid_at(12.0, ph - 1.0), true),
            (toast_at(4.0, 1.0 - sh), true),
            (mid_at(-tw, 8.0), false),
            (mid_at(pw, 8.0), false),
            (mid_at(12.0, ph), false),
            (mid_at(30.0, -th - 1.0), false),
            // Same origin as the hanging toaster above. Toast is narrower, so
            // this one is fully past the left edge.
            (toast_at(1.0 - tw, 8.0), false),
        ];
        assert!(
            1.0 - tw + sw <= 0.0,
            "toast at the toaster's left hang must miss"
        );
        assert_eq!(flock.entities.len(), cases.len());

        for (index, (entity, _)) in cases.iter().enumerate() {
            flock.entities[index] = *entity;
            flock.entities[index].flap_offset_ms = index as u64;
            flock.entities[index].layer = match index % 3 {
                0 => Layer::Far,
                1 => Layer::Mid,
                _ => Layer::Near,
            };
        }
        let before = flock.entities.clone();
        flock.resize(new_w, new_h);
        assert_eq!(flock.entities.len(), before.len());
        assert!(flock.screen_is(new_w, new_h));

        for (index, (_, keep)) in cases.iter().enumerate() {
            let entity = &flock.entities[index];
            let prior = &before[index];
            assert_eq!(entity.kind, prior.kind, "{index}");
            assert_eq!(entity.layer, prior.layer, "{index}");
            assert_eq!(entity.flap_offset_ms, prior.flap_offset_ms, "{index}");
            if *keep {
                assert!(
                    intersects_screen(prior, pw, ph),
                    "fixture {index} should intersect the new screen"
                );
                assert_eq!(entity.x.to_bits(), prior.x.to_bits(), "kept {index}");
                assert_eq!(entity.y.to_bits(), prior.y.to_bits(), "kept {index}");
            } else {
                assert!(
                    !intersects_screen(prior, pw, ph),
                    "fixture {index} should miss the new screen"
                );
                assert!(
                    is_entry(entity, pw, ph),
                    "respawn {index} must use the new entry edges: {entity:?}"
                );
                assert!(
                    !is_interior(entity, pw, ph),
                    "respawn {index} landed in the interior: {entity:?}"
                );
                assert_ne!(
                    (entity.x.to_bits(), entity.y.to_bits()),
                    (prior.x.to_bits(), prior.y.to_bits()),
                    "respawn {index} kept the old position"
                );
            }
        }
    }

    #[test]
    fn respawn_all_uses_the_new_entry_edges() {
        let mut flock = world(4, 4, 40, 20);
        for entity in &mut flock.entities {
            entity.x = 10.0;
            entity.y = 10.0;
        }
        flock.respawn_all(180, 90);
        assert!(flock.screen_is(180, 90));
        for entity in &flock.entities {
            assert!(is_entry(entity, 180.0, 90.0), "{entity:?}");
            assert!(!is_interior(entity, 180.0, 90.0), "{entity:?}");
        }
    }

    #[test]
    fn resize_to_an_empty_screen_does_not_panic() {
        let mut flock = world(2, 3, 80, 40);
        let count = flock.entities.len();
        flock.resize(0, 0);
        flock.step(1.0);
        flock.resize(80, 40);
        assert_eq!(flock.entities.len(), count);
    }

    #[test]
    fn leaving_respawns_off_the_top_or_right() {
        for (x, y) in [(-1_000.0, 10.0), (20.0, 10_000.0)] {
            let mut world = world(5, 1, 400, 300);
            world.entities[0].x = x;
            world.entities[0].y = y;
            world.step(0.0);
            let entity = world.entities[0];
            let (_, height) = entity.kind.size();
            let from_right = (entity.x - (400.0 + SPAWN_MARGIN)).abs() < 0.02
                && (0.0..400.0 * 0.7).contains(&entity.y);
            let from_top = (entity.y - (-height - SPAWN_MARGIN)).abs() < 0.02
                && entity.x >= 400.0 * 0.3 - 0.02
                && entity.x <= 400.0 + 0.02;
            assert!(from_right || from_top, "{entity:?}");
            let interior =
                entity.x >= 0.0 && entity.x < 400.0 && entity.y >= 0.0 && entity.y < 300.0;
            assert!(!interior, "{entity:?}");
        }
    }

    #[test]
    fn same_seed_matches_and_a_sparse_flock_is_separated() {
        let mut first = world(42, 6, 2400, 1800);
        let mut second = world(42, 6, 2400, 1800);
        assert_eq!(toast_count(6, 0.33), 2);
        assert_eq!(
            first
                .entities
                .iter()
                .filter(|e| e.kind == Kind::Toast)
                .count(),
            2
        );
        for _ in 0..30 {
            first.step(0.016);
            second.step(0.016);
        }
        for (a, b) in first.entities.iter().zip(&second.entities) {
            assert_eq!(a.x.to_bits(), b.x.to_bits());
            assert_eq!(a.y.to_bits(), b.y.to_bits());
            assert_eq!(a.layer, b.layer);
            assert_eq!(a.kind, b.kind);
        }
        for i in 0..first.entities.len() {
            for j in (i + 1)..first.entities.len() {
                assert!(
                    !expanded_overlap(&first.entities[i], &first.entities[j]),
                    "spawn overlap {i} {j}"
                );
            }
        }
    }

    #[test]
    fn config_seed_reproduces_the_flock() {
        let config = config(&["--seed", "42"]);
        let mut first = World::from_config(&config, 2400, 1800);
        let mut second = World::from_config(&config, 2400, 1800);
        for _ in 0..30 {
            first.step(0.016);
            second.step(0.016);
        }
        for (a, b) in first.entities.iter().zip(&second.entities) {
            assert_eq!(a.x.to_bits(), b.x.to_bits());
            assert_eq!(a.y.to_bits(), b.y.to_bits());
            assert_eq!(a.layer, b.layer);
            assert_eq!(a.kind, b.kind);
        }
    }

    #[test]
    fn toast_ratio_splits_the_default_flock() {
        assert_eq!(
            kind_counts(&World::from_config(&config(&[]), 800, 600)),
            (2, 4)
        );
        assert_eq!(
            kind_counts(&World::from_config(
                &config(&["--toast-ratio", "0"]),
                800,
                600
            )),
            (0, 6)
        );
        assert_eq!(
            kind_counts(&World::from_config(
                &config(&["--toast-ratio", "1"]),
                800,
                600
            )),
            (6, 0)
        );
    }

    #[test]
    fn fps_changes_the_frame_budget_not_travel_speed() {
        let slow = config(&["--seed", "7", "--fps", "30"]);
        let fast = config(&["--seed", "7", "--fps", "60"]);
        assert_ne!(slow.frame_budget(), fast.frame_budget());

        let mut slow_world = World::from_config(&slow, 800, 600);
        let mut fast_world = World::from_config(&fast, 800, 600);
        // One second of simulated time, sampled at each frame rate.
        for _ in 0..30 {
            slow_world.step(1.0 / 30.0);
        }
        for _ in 0..60 {
            fast_world.step(1.0 / 60.0);
        }
        for (a, b) in slow_world.entities.iter().zip(&fast_world.entities) {
            assert!((a.x - b.x).abs() < 0.05, "x: {} vs {}", a.x, b.x);
            assert!((a.y - b.y).abs() < 0.05, "y: {} vs {}", a.y, b.y);
        }
    }

    #[test]
    fn overlap_rejects_a_candidate_then_allows_flight() {
        let mut world = world(1, 1, 400, 300);
        world.entities[0] = mid_at(100.0, 40.0);
        let blocked = mid_at(100.0, 40.0);
        assert!(expanded_overlap(&world.entities[0], &blocked));
        let clear = mid_at(300.0, 200.0);
        assert!(!expanded_overlap(&world.entities[0], &clear));
        // After they spawn apart, stepping them into each other is allowed.
        world.entities.push(clear);
        world.entities[1].x = 100.0;
        world.entities[1].y = 40.0;
        world.step(0.01);
        assert!(
            expanded_overlap(&world.entities[0], &world.entities[1]),
            "flight may overlap; spawn is the only rejection"
        );
    }

    #[test]
    fn draw_order_is_far_then_near_and_far_is_dimmer() {
        let mut world = world(1, 1, 200, 80);
        world.entities.clear();
        world.entities.push(Entity {
            kind: Kind::Toaster,
            layer: Layer::Far,
            x: 4.0,
            y: 4.0,
            flap_offset_ms: 0,
        });
        world.entities.push(Entity {
            kind: Kind::Toaster,
            layer: Layer::Near,
            x: 4.0,
            y: 4.0,
            flap_offset_ms: 0,
        });
        let (sx, sy, index) = first_opaque(TOASTER[0]);
        let mut fb = Framebuffer::new(200, 40);
        world.draw(&mut fb, Duration::ZERO);
        let on_top = fb.pixel(4 + sx, 4 + sy);
        assert_eq!(on_top, PALETTE[usize::from(index)]);

        world.entities.pop();
        fb.clear();
        world.draw(&mut fb, Duration::ZERO);
        let dim = fb.pixel(4 + sx, 4 + sy);
        assert_eq!(dim, scale_rgb(PALETTE[usize::from(index)], 0.65));
        assert_ne!(dim, on_top);

        fb.clear();
        world.draw(&mut fb, Duration::ZERO);
        // Mid silver is a solid block. Far encoding is that color scaled,
        // never the canonical RGB. Ansi256 can collide after averaging, so
        // the absence check is truecolor.
        let body = PALETTE[4];
        let scaled = scale_rgb(body, 0.65);
        let full = crate::color::ansi256(body);
        let dimmed = crate::color::ansi256(scaled);
        assert_ne!(full, dimmed);
        let truecolor = fb.present(ColorMode::Truecolor).to_string();
        let scaled_sgr = format!("2;{};{};{}", scaled.r, scaled.g, scaled.b);
        let full_sgr = format!("2;{};{};{}", body.r, body.g, body.b);
        assert!(
            truecolor.contains(&scaled_sgr),
            "dimmed chrome missing from {truecolor}"
        );
        assert!(
            !truecolor.contains(&full_sgr),
            "unscaled chrome in a far-only frame"
        );
        fb.resize(fb.cols(), fb.rows());
        let indexed = fb.present(ColorMode::Ansi256).to_string();
        assert!(
            indexed.contains(&format!("5;{dimmed}")),
            "dimmed ansi missing from {indexed}"
        );
        assert!(!indexed.contains("38;2;"), "{indexed}");
    }

    #[test]
    fn wing_period_tracks_layer_speed() {
        assert_eq!(Layer::Mid.wing_period(), Duration::from_millis(220));
        assert_eq!(Layer::Far.wing_period(), Duration::from_millis(360));
        assert!(Layer::Near.wing_period() < Layer::Mid.wing_period());
        assert!(Layer::Near.wing_period() >= Duration::from_millis(140));
    }

    #[test]
    fn a_tiny_screen_does_not_panic() {
        let mut world = world(2, 6, 0, 0);
        world.step(0.016);
        world.step(f32::NAN);
        let mut fb = Framebuffer::new(1, 1);
        world.draw(&mut fb, Duration::from_millis(10));
    }

    /// Writes braille text and a PPM of a few frames. Not part of CI.
    ///
    /// `cargo test --bin flying-toasters -- --ignored preview_frames`
    #[test]
    #[ignore]
    fn preview_frames() {
        let dir = std::env::temp_dir().join("flying-toasters-preview");
        std::fs::create_dir_all(&dir).expect("preview dir");
        let cols = 80u16;
        let rows = 24u16;
        let mut fb = Framebuffer::new(cols, rows);
        let mut world = world(7, 6, fb.pixel_cols(), fb.pixel_rows());
        for (index, steps) in [(0, 40), (1, 20), (2, 20), (3, 30)] {
            for _ in 0..steps {
                world.step(0.05);
            }
            fb.clear();
            world.draw(&mut fb, Duration::from_millis(index * 180));
            let text = fb.plain_braille();
            let text_path = dir.join(format!("frame-{index}.txt"));
            std::fs::write(&text_path, &text).expect("braille text");
            let width = fb.pixel_cols() as usize;
            let height = fb.pixel_rows() as usize;
            let mut bytes = Vec::with_capacity(width * height * 3);
            for y in 0..height {
                for x in 0..width {
                    let color = fb.pixel(x as u16, y as u16);
                    bytes.extend_from_slice(&[color.r, color.g, color.b]);
                }
            }
            let path = dir.join(format!("frame-{index}.ppm"));
            let mut file = std::fs::File::create(&path).expect("ppm");
            use std::io::Write;
            write!(file, "P6\n{width} {height}\n255\n").expect("header");
            file.write_all(&bytes).expect("pixels");
        }
        // One stationary pose of each sprite, so the art can be inspected
        // without waiting for a spawn.
        let poses = [
            ("toaster-up", crate::sprites::TOASTER[0]),
            ("toaster-level", crate::sprites::TOASTER[1]),
            ("toaster-down", crate::sprites::TOASTER[2]),
            ("toast", &crate::sprites::TOAST),
        ];
        for (name, sprite) in poses {
            let cols = u16::from(sprite.width).div_ceil(2);
            let rows = u16::from(sprite.height).div_ceil(4);
            let mut sheet = Framebuffer::new(cols, rows);
            crate::sprite::blit(&mut sheet, sprite, 0.0, 0.0, &PALETTE);
            std::fs::write(dir.join(format!("{name}.txt")), sheet.plain_braille()).expect("pose");
        }
    }

    fn first_opaque(sprite: &crate::sprite::Sprite) -> (u16, u16, u8) {
        let stride = sprite.width as usize;
        for (index, pixel) in sprite.pixels.iter().copied().enumerate() {
            if pixel != 0 {
                return ((index % stride) as u16, (index / stride) as u16, pixel);
            }
        }
        panic!("sprite has no opaque pixel");
    }
}
