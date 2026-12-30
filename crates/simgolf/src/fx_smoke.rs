//! Enhanced graphics' chimney smoke (the port's own; docs/ENHANCED.md, "Chimney smoke"), with the time of day: when
//! an evening is cold, fires are lit round dusk and die down towards midnight, and some are lit again at dawn. A thin, faint
//! smoke rises from those chimneys, spreads, fades and drifts with the wind. Not every evening is cold, and not every
//! building has a fire in.
//!
//! Where the chimneys are is marked by hand for each building's picture (chimney_marks.txt: places only), as its windows
//! are: only a building whose picture has a chimney smokes. The smoke is drawn just after its building, so whatever stands
//! nearer covers it. The expansion's worlds have their own buildings, known by name (world_chimneys.txt).
//!
//! Drawing only, like the rest of the effects: the puffs come from hashes and the effects' clock. The game's rules are
//! untouched.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The puffs over one chimney at a time.
const PUFFS: u32 = 20;
/// How long a puff lasts (seconds).
const LIFE: f32 = 9.0;
/// How high it climbs in that time, in pixels of the art.
const RISE: f32 = 44.0;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(w: &[u32]) -> f32 {
    (crate::fx_light::hash_of(w) >> 8) as f32 / (1u32 << 24) as f32
}

/// How cold the nights are at calendar month `m` (3.0 the start of March .. 11.0 the end of October) for `theme` (the exe's
/// order: parkland, desert, tropical, links), 0 to 1: March and October, with a little of April and September. The links'
/// sea air is cool for longer, the desert's nights are cold only at the year's ends and never very, and the tropics' are
/// warm.
pub fn cold_at(m: f32, theme: u8) -> f32 {
    let (spring, autumn, most) = match theme {
        1 => (3.2, 9.9, 0.6),
        2 => return 0.0,
        3 => (3.8, 8.9, 1.0),
        _ => (3.4, 9.2, 1.0),
    };
    most * (1.0 - smoothstep(spring, spring + 1.1, m)).max(smoothstep(autumn, autumn + 1.1, m))
}

/// How cold this night is (0 no fires .. 1 bitter): the month's cold, milder on some nights than on others (`night`'s own
/// share, 0 to 1), and cold whatever the month while snow lies or falls (the atmosphere `a` as worked out so far).
pub fn chill_at(m: f32, theme: u8, night: f32, a: &Atmos) -> f32 {
    (cold_at(m, theme) * (0.3 + 0.7 * night)).max(0.85 * snowy(a))
}

/// A world's own climate over the month's (app.rs `frozen`, `foggy`, `frostless`): a fire is wanted on most nights where it
/// is always winter, on many where the fog lies, and seldom where it never freezes.
fn world_chill(chill: f32, night: f32, frozen: bool, foggy: bool, frostless: bool) -> f32 {
    if frozen {
        chill.max(0.5 + 0.5 * night)
    } else if foggy && !frostless {
        chill.max(0.25 + 0.5 * night)
    } else if frostless {
        chill * 0.6
    } else {
        chill
    }
}

fn snowy(a: &Atmos) -> f32 {
    smoothstep(0.02, 0.2, a.snow.max(a.snowfall))
}

/// How well the fire under chimney `i` of a building draws (0 out .. 1) at day phase `p` (0 dawn, 0.86 sunset) of a night
/// as cold as `chill`: `hs` is the chimney's own hash, `night` the night's. Some keep a fire on any cool evening, others
/// only on the coldest, and a second chimney less often than the first. Lit round dusk and out by the middle of the night;
/// in the morning fewer are lit, and they are out soon after the sun is up. In the snow (0 to 1) some burn all day.
pub fn fire_at(hs: u32, night: u32, i: usize, p: f32, chill: f32, snow: f32) -> f32 {
    let own = |n: u32| unit(&[hs, night, n]);
    let need = 0.2 + 0.6 * (0.7 * unit(&[hs, 9]) + 0.3 * own(10)) + if i > 0 { 0.2 } else { 0.0 };
    let lit = |more: f32| smoothstep(need + more, need + more + 0.12, chill);
    // the hours from the dawn: the evening before it is negative
    let q = if p > 0.5 { p - 1.0 } else { p };
    let burns = |from: f32, till: f32| smoothstep(from, from + 0.03, q) * (1.0 - smoothstep(till, till + 0.04, q));
    let evening = lit(0.0) * burns(-0.17 + 0.05 * own(11), -0.08 + 0.04 * own(12));
    let morning = lit(0.15) * burns(-0.02 + 0.03 * own(13), 0.05 + 0.05 * own(14));
    evening.max(morning).max(0.6 * snow * lit(0.1))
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

/// The chimneys of the worlds' own buildings by "world/picture" (in small letters), for each view, in pixels of the frame.
fn world_marks() -> &'static HashMap<String, Vec<Vec<(f32, f32)>>> {
    static MARKS: OnceLock<HashMap<String, Vec<Vec<(f32, f32)>>>> = OnceLock::new();
    MARKS.get_or_init(|| read_world_marks(include_str!("world_chimneys.txt")))
}

fn read_world_marks(text: &str) -> HashMap<String, Vec<Vec<(f32, f32)>>> {
    let spot = |s: &str| s.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    let line = |l: &str| {
        let (name, views) = l.split_once('|')?;
        Some((name.trim().to_ascii_lowercase(), views.split('|').map(|v| v.split_whitespace().filter_map(spot).collect()).collect()))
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
        let along = across.clamp(-1.0, 1.0) * 50.0 * age.powf(1.25);
        let r = 1.2 + 7.5 * age.powf(0.8) * (1.0 + 0.4 * own(3));
        Puff {
            x: along + sway(age) * 3.6 * age + own(4) * 4.0 * age,
            y: up,
            r,
            alpha: 0.24 * smoothstep(0.0, 0.08, age) * (1.0 - age).powf(1.3),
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
        if self.sprites[si].world {
            let found = self.world_chimneys(si, view);
            self.fx.chimneys.1.insert((si, view), found.clone());
            return found;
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

    /// The chimneys of a world's own building, by its picture's name: the outline of a high-resolution picture is another.
    fn world_chimneys(&self, si: usize, view: i32) -> Vec<(f32, f32)> {
        let world = self.land.as_ref().and_then(|l| sg_core::data::world_at(l.slot.property)).map_or("", |w| w.id.as_str());
        let Some(name) = self.sprite_index.iter().find(|(_, v)| **v == Some(si)).and_then(|(k, _)| k.split('|').next()) else {
            return Vec::new();
        };
        let name = format!("{world}/{name}").replace('\\', "/").to_ascii_lowercase();
        let marks = world_marks().get(name.strip_suffix(".flc").unwrap_or(&name));
        marks.and_then(|m| m.get(view.rem_euclid(4) as usize)).cloned().unwrap_or_default()
    }

    /// The chimneys that smoke now of building sprite `si` standing at (x, z): (right, down) in the picture's pixels, the
    /// chimney's own hash and how strongly it smokes.
    pub(crate) fn fx_smoking(&mut self, si: usize, view: i32, x: f32, z: f32) -> Vec<(f32, f32, u32, f32)> {
        let chill = self.fx.atmos.smoke;
        if chill <= 0.0 {
            return Vec::new();
        }
        let (seed, night, p) = (self.fx_seed(), self.fx_night_number(), self.fx_day().1);
        let snow = snowy(&self.fx.atmos);
        // (rain beats the smoke down)
        let thin = 1.0 - 0.35 * self.fx.atmos.rain.clamp(0.0, 1.0);
        self.fx_chimneys(si, view)
            .into_iter()
            .enumerate()
            .filter_map(|(i, (cx, cy))| {
                let hs = crate::fx_light::hash_of(&[seed, x as i32 as u32, z as i32 as u32, i as u32, 0x736d_6f6b]);
                let k = thin * fire_at(hs, night, i, p, chill, snow);
                (k > 0.0).then_some((cx, cy, hs, k))
            })
            .collect()
    }

    /// How cold this night is for the chimneys (`chill_at`). `SG_FX_SMOKE` sets it for stills.
    pub(crate) fn fx_chill(&self, a: &Atmos) -> f32 {
        if let Some(k) = std::env::var("SG_FX_SMOKE").ok().and_then(|v| v.parse::<f32>().ok()) {
            return k.clamp(0.0, 1.0);
        }
        let night = unit(&[self.fx_seed(), self.fx_night_number(), 0x6368_696c]);
        let chill = chill_at(self.fx_month(), self.exe_theme(), night, a);
        world_chill(chill, night, self.frozen, self.foggy, self.frostless)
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
    fn only_cold_nights_have_fires() {
        let a = Atmos::default();
        let (park, desert, tropics, links) = (0, 1, 2, 3);
        assert!(chill_at(3.1, park, 1.0, &a) > 0.9 && chill_at(10.7, park, 1.0, &a) > 0.9);
        // a mild night in a cold month, and from May to August none
        assert!(chill_at(3.1, park, 0.0, &a) < 0.35);
        for m in [5.0, 6.5, 8.8] {
            assert_eq!(chill_at(m, park, 1.0, &a), 0.0, "month {m}");
        }
        assert!(chill_at(4.3, links, 1.0, &a) > chill_at(4.3, park, 1.0, &a));
        assert!(chill_at(3.1, desert, 1.0, &a) < 0.65);
        assert_eq!(chill_at(3.1, tropics, 1.0, &a), 0.0);
        // but snow is always cold
        assert!(chill_at(4.8, park, 0.0, &Atmos { snow: 0.6, ..Atmos::default() }) > 0.8);
    }

    #[test]
    fn fires_are_lit_at_dusk_and_again_at_dawn() {
        // how many of 400 first chimneys smoke
        let lit = |p: f32, chill: f32, snow: f32| (0..400).filter(|&h| fire_at(h * 7919, 5, 0, p, chill, snow) > 0.2).count();
        assert_eq!((lit(0.45, 1.0, 0.0), lit(0.78, 1.0, 0.0), lit(0.2, 1.0, 0.0)), (0, 0, 0), "none in the daytime");
        assert!(lit(0.9, 1.0, 0.0) > 380, "a bitter evening");
        let (cool, dawn) = (lit(0.9, 0.55, 0.0), lit(0.04, 0.55, 0.0));
        assert!((100..300).contains(&cool), "about half on a cool one: {cool}");
        assert!(dawn > 20 && dawn < cool, "fewer in the morning: {dawn}");
        assert!(lit(0.97, 1.0, 0.0) < 200, "most are out in the small hours");
        assert_eq!(lit(0.9, 0.15, 0.0), 0, "a mild evening");
        assert!(lit(0.45, 0.85, 1.0) > 100, "some all day in the snow");
        // a second chimney less often
        let second = (0..400).filter(|&h| fire_at(h * 7919, 5, 1, 0.9, 0.55, 0.0) > 0.2).count();
        assert!(second < cool);
        // nothing jumps at the turn of the day
        for h in 0..400 {
            assert!((fire_at(h, 5, 0, 0.9999, 1.0, 0.0) - fire_at(h, 5, 0, 0.0, 1.0, 0.0)).abs() < 0.02);
        }
    }

    #[test]
    fn the_smoke_rises_spreads_and_leans_with_the_wind() {
        let far = |across: f32| {
            let p: Vec<Puff> = puffs(7, 100.0, across, across.abs()).collect();
            assert!(p.iter().all(|p| p.y >= 0.0 && p.r > 1.0 && (0.0..=0.24).contains(&p.alpha)));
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

    #[test]
    fn the_worlds_chimneys_lie_in_their_pictures() {
        let read = read_world_marks(include_str!("world_chimneys.txt"));
        let worlds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds");
        for (name, views) in &read {
            assert_eq!(views.len(), 4, "{name}");
            // (a chimney may just touch its frame's top)
            assert!(views.iter().flatten().all(|&(x, y)| x > 0.0 && y > -6.0), "{name}");
        }
        for name in ["alpine/bldgs/park/clubl1", "nordic/homes/sum_home", "haunted/bldgs/park/prosl1"] {
            assert!(read.contains_key(name), "{name}");
        }
        // every line names a picture of its world, whose frame holds the marks (where this checkout has the worlds)
        if !worlds.is_dir() {
            return;
        }
        for l in include_str!("world_chimneys.txt").lines().filter(|l| !l.starts_with('#')) {
            let (name, _) = l.split_once('|').unwrap();
            let (world, rel) = name.trim().split_once('/').unwrap();
            let text = std::fs::read_to_string(worlds.join(world).join("gfx/Flics").join(format!("{rel}.json"))).expect(name);
            let nums: Vec<f32> = text.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
            let views = &read[&name.trim().to_ascii_lowercase()];
            assert!(views.iter().flatten().all(|&(x, y)| x < nums[0] && y < nums[1]), "{name}");
        }
    }

    #[test]
    fn a_worlds_climate_lights_its_fires() {
        assert!(world_chill(0.0, 0.5, true, false, false) > 0.7 && world_chill(0.0, 0.5, false, true, false) > 0.4);
        assert!(world_chill(0.8, 0.5, false, false, true) < 0.8);
        assert_eq!(world_chill(0.4, 0.5, false, false, false), 0.4);
    }
}
