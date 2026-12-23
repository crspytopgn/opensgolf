//! Enhanced graphics' chimney smoke (the port's own; docs/ENHANCED.md, "Chimney smoke"), with the time of day: on cold
//! mornings and evenings, and through the nights between, a thin pale smoke rises from the chimneys of the clubhouse, the
//! pub, the hotels and the houses, spreads, fades and drifts with the wind.
//!
//! Where the chimneys are is marked by hand for each building's picture (chimney_marks.txt: places only), as its windows
//! are: only a building whose picture has a chimney smokes. The smoke is drawn just after its building, so whatever stands
//! nearer covers it.
//!
//! Drawing only, like the rest of the effects: the puffs come from hashes and the effects' clock. The game's rules are
//! untouched.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The puffs over one chimney at a time.
const PUFFS: u32 = 22;
/// How long a puff lasts (seconds).
const LIFE: f32 = 9.0;
/// How high it climbs in that time, in pixels of the art.
const RISE: f32 = 56.0;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(w: &[u32]) -> f32 {
    (crate::fx_light::hash_of(w) >> 8) as f32 / (1u32 << 24) as f32
}

/// How cold the evenings are at calendar month `m` (3.0 the start of March .. 11.0 the end of October) for `theme` (the
/// exe's order: parkland, desert, tropical, links), 0 to 1. The links' sea air is cool for longer, the desert's nights are
/// cold only at the year's ends, and the tropics never light a fire.
pub fn cold_at(m: f32, theme: u8) -> f32 {
    let (spring, autumn, most) = match theme {
        1 => (3.6, 9.6, 0.7),
        2 => return 0.0,
        3 => (4.9, 7.9, 1.0),
        _ => (4.4, 8.4, 1.0),
    };
    most * (1.0 - smoothstep(spring, spring + 1.0, m)).max(smoothstep(autumn, autumn + 1.0, m))
}

/// How strongly the chimneys smoke (0 none .. 1) at calendar month `m` and day phase `p` (0 dawn, 0.45 afternoon, 0.8
/// golden hour): from the golden hour through the night to mid-morning, all day while snow lies, and less in the rain (the
/// atmosphere `a` as worked out so far).
pub fn smoke_at(m: f32, theme: u8, p: f32, a: &Atmos) -> f32 {
    let hour = if p > 0.5 { smoothstep(0.74, 0.84, p) } else { 1.0 - smoothstep(0.16, 0.26, p) };
    let snowy = smoothstep(0.02, 0.2, a.snow.max(a.snowfall));
    let k = (cold_at(m, theme).max(snowy) * hour).max(0.7 * snowy);
    k * (1.0 - 0.45 * a.rain.clamp(0.0, 1.0))
}

/// The chimneys of the buildings' pictures by their shape (fx_night.rs, `shape`), in pixels from the top left corner of
/// what is drawn.
fn marks() -> &'static HashMap<u64, Vec<(f32, f32)>> {
    static MARKS: OnceLock<HashMap<u64, Vec<(f32, f32)>>> = OnceLock::new();
    MARKS.get_or_init(|| read_marks(include_str!("chimney_marks.txt")))
}

fn read_marks(text: &str) -> HashMap<u64, Vec<(f32, f32)>> {
    let line = |l: &str| {
        let mut parts = l.split('|').skip(1);
        let shape = u64::from_str_radix(parts.next()?.trim(), 16).ok()?;
        let spot = |s: &str| s.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        Some((shape, parts.next()?.split_whitespace().filter_map(spot).collect()))
    };
    text.lines().filter(|l| !l.starts_with('#')).filter_map(line).collect()
}

/// A puff of smoke: its place from the chimney's top (right and up) and its radius, in pixels of the art, and how thick it
/// is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub alpha: f32,
}

/// The puffs over the chimney with hash `seed` at time `t` (seconds), in a wind of `across` (-1 a strong one to the
/// screen's left .. 1 to its right) and strength `wind` (0 calm .. 1).
pub fn puffs(seed: u32, t: f32, across: f32, wind: f32) -> impl Iterator<Item = Puff> {
    let start = unit(&[seed, 1]);
    // slow turns of the whole plume, so it is never a straight rod in still air
    let sway = move |age: f32| (t * 0.45 + start * 40.0 - age * 3.2).sin() + 0.5 * (t * 0.21 + start * 90.0 - age * 5.1).sin();
    (0..PUFFS).map(move |i| {
        let turn = t / LIFE + start + i as f32 / PUFFS as f32;
        let age = turn.fract();
        // each puff that leaves is another one
        let own = |n: u32| unit(&[seed, i, turn as u32, n]) - 0.5;
        // quick from the chimney, slowing as it cools; a strong wind lays it over
        let up = RISE * age.powf(0.8) * (1.0 + 0.2 * own(2)) * (1.0 - 0.45 * wind.clamp(0.0, 1.0));
        let along = across.clamp(-1.0, 1.0) * 64.0 * age.powf(1.25);
        let r = 1.6 + 9.0 * age.powf(0.8) * (1.0 + 0.4 * own(3));
        Puff {
            x: along + sway(age) * 3.6 * age + own(4) * 4.0 * age,
            y: up,
            r,
            alpha: 0.45 * smoothstep(0.0, 0.06, age) * (1.0 - age).powf(1.3),
        }
    })
}

impl App {
    /// The chimneys of building sprite `si` in `view`: each (right, down) of the picture's top left corner, in its pixels.
    /// Empty for a building without one, and for what is no building.
    fn fx_chimneys(&mut self, si: usize, view: i32) -> Vec<(f32, f32)> {
        if self.fx_kind(si) != crate::fx_nature::Kind::Building {
            return Vec::new();
        }
        let made_for = (self.sprites.len(), self.sprite_index.len());
        if self.fx.chimneys.0 != made_for {
            self.fx.chimneys = (made_for, HashMap::new());
        }
        if let Some(c) = self.fx.chimneys.1.get(&(si, view)) {
            return c.clone();
        }
        // (the view's first frame: a mill's wheel turns, its chimney stays)
        let s = &self.sprites[si].s;
        let found = match crate::fx_night::shape(&s.frame(s.frame_index(view, 0))) {
            Some((key, x0, y0)) => {
                let list = marks().get(&key).map(Vec::as_slice).unwrap_or_default();
                list.iter().map(|&(x, y)| (x + x0 as f32, y + y0 as f32)).collect()
            }
            None => Vec::new(),
        };
        self.fx.chimneys.1.insert((si, view), found.clone());
        found
    }

    /// The chimneys that smoke now of building sprite `si` standing at (x, z): (right, down) in the picture's pixels, the
    /// chimney's own hash and how strongly it smokes. The fires are not all lit at the same minute.
    pub(crate) fn fx_smoking(&mut self, si: usize, view: i32, x: f32, z: f32) -> Vec<(f32, f32, u32, f32)> {
        let k = self.fx.atmos.smoke;
        if k <= 0.0 {
            return Vec::new();
        }
        let seed = self.fx_seed();
        self.fx_chimneys(si, view)
            .into_iter()
            .enumerate()
            .filter_map(|(i, (cx, cy))| {
                let hs = crate::fx_light::hash_of(&[seed, x as i32 as u32, z as i32 as u32, i as u32, 0x736d_6f6b]);
                let late = 0.45 * unit(&[hs, 9]);
                let own = smoothstep(late, late + 0.55, k);
                (own > 0.0).then_some((cx, cy, hs, own))
            })
            .collect()
    }

    /// The smoke over a chimney whose top is at `at` in the world: `right` and `up` are the screen's axes there, a pixel of
    /// the art long, and `tint` the light on the building.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fx_smoke(
        &self,
        g: &mut Gfx,
        u: &Uniforms,
        (seed, k): (u32, f32),
        at: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        tint: [f32; 4],
    ) {
        let dot = crate::fx::gpu(g).dot;
        let w = self.fx.atmos.wind;
        let mut v: Vec<Vert> = Vec::with_capacity(PUFFS as usize * 6);
        for p in puffs(seed, self.fx.time, w.k * w.screen_x, w.k) {
            // pale by day, a little of the light left in it by night
            let c = |i: usize| ([0.90, 0.91, 0.94][i] * (0.12 + 0.88 * tint[i])).min(1.0);
            let col = [c(0), c(1), c(2), p.alpha * k];
            let corner = |sx: f32, sy: f32| {
                let (x, y) = (p.x + sx * p.r, p.y + sy * p.r);
                let pos = |i: usize| at[i] + right[i] * x + up[i] * y;
                Vert::new(pos(0), pos(1), pos(2), 0.5 + 0.5 * sx, 0.5 - 0.5 * sy).col(col)
            };
            let q = [corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0)];
            v.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
        g.tris(Mode::Flat, Some(dot), u, &v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_on_cold_mornings_and_evenings() {
        let a = Atmos::default();
        let (park, desert, tropics, links) = (0, 1, 2, 3);
        // March and October: at dawn, in the evening and at night, not in the afternoon
        for m in [3.2, 10.6] {
            for p in [0.0, 0.1, 0.86, 0.96] {
                assert!(smoke_at(m, park, p, &a) > 0.9, "month {m}, phase {p}");
                assert!(smoke_at(m, links, p, &a) > 0.9);
                assert!(smoke_at(m, desert, p, &a) > 0.3);
                assert_eq!(smoke_at(m, tropics, p, &a), 0.0);
            }
            assert_eq!(smoke_at(m, park, 0.45, &a), 0.0);
        }
        // none in the summer
        assert_eq!(smoke_at(7.0, park, 0.05, &a), 0.0);
        assert_eq!(smoke_at(7.0, links, 0.9, &a), 0.0);
        // all day while the snow lies; the rain thins it
        let snow = Atmos { snow: 0.6, ..Atmos::default() };
        assert!(smoke_at(3.05, park, 0.45, &snow) > 0.5);
        let rain = Atmos { rain: 1.0, ..Atmos::default() };
        let k = smoke_at(3.2, park, 0.9, &rain);
        assert!(k > 0.4 && k < 0.7);
    }

    #[test]
    fn the_smoke_rises_spreads_and_leans_with_the_wind() {
        let far = |across: f32| {
            let p: Vec<Puff> = puffs(7, 100.0, across, across.abs()).collect();
            assert!(p.iter().all(|p| p.y >= 0.0 && p.r > 1.0 && (0.0..=0.45).contains(&p.alpha)));
            let top = p.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
            assert!(top.r > 4.0 && top.alpha < 0.1, "wide and thin at the top: {top:?}");
            (top.x, top.y)
        };
        let (still, left, right) = (far(0.0), far(-0.8), far(0.8));
        assert!(still.0.abs() < 8.0 && left.0 < -15.0 && right.0 > 15.0);
        assert!(left.1 < still.1, "a strong wind lays the smoke over");
        // from one frame to the next nothing jumps but a puff that starts again, unseen at both ends
        let (a, b): (Vec<_>, Vec<_>) = (puffs(7, 50.0, 0.5, 0.5).collect(), puffs(7, 50.016, 0.5, 0.5).collect());
        for (a, b) in a.iter().zip(&b) {
            assert!((a.x - b.x).hypot(a.y - b.y) < 1.0 || a.alpha.max(b.alpha) < 0.03, "{a:?} {b:?}");
        }
    }

    #[test]
    fn every_marked_building_has_its_chimneys_in_all_four_views() {
        let text = include_str!("chimney_marks.txt");
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        let read = read_marks(text);
        for l in &lines {
            let parts: Vec<&str> = l.split('|').map(str::trim).collect();
            let list = &read[&u64::from_str_radix(parts[1], 16).unwrap()];
            assert_eq!(list.len(), parts[2].split_whitespace().count(), "{l}");
            assert!(!list.is_empty() && list.iter().all(|&(x, y)| x > 0.0 && y > 0.0), "{l}");
        }
        for name in ["Links clubL1", "Links clubL2", "Links PubL1", "Links HotelL1", "Home ParkHouseA", "Home LinksHouseB"] {
            assert_eq!(lines.iter().filter(|l| l.starts_with(&format!("{name}."))).count(), 4, "{name}");
        }
    }
}
