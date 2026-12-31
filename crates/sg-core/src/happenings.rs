//! World events: things that happen now and then on a course on a pack's property (docs/MODDING.md, "World packs"), such as
//! an eruption, a stampede across the fairways or a ghost night. The original has none, and a course on one of its own
//! sixteen properties never gets one: with no `[[property.event]]` in a pack nothing here runs and nothing is saved.
//!
//! The pack says what an event is (`HappeningDef`): its words, its season, what crosses the course (`Herd`), flies over it
//! (`Flight`), falls on it (`Fall`) or stands on it (`Stand`), and what it does to the golfers. At most one comes a year.
//! Which years have one, which of the property's it is and when it starts are hashes of the course and the year, and
//! everything in it follows from where it started and the ticks since, never from the game's random generator.

use crate::course::{idx, inside, n, t, Course};
use crate::golfer::{flag, game, Club, Column, Golfer, Hole, SLOTS};
use crate::weather::{hash, unit};
use serde::{Deserialize, Serialize};
use std::collections::BinaryHeap;

/// The golfers' thought about an event (past the exe's own ids): its argument is the event's number times `SAYINGS`, plus
/// the saying.
pub const THOUGHT: u32 = 0x60;
/// The most sayings of one event.
pub const SAYINGS: usize = 8;
/// The most events of one property.
pub const MOST: usize = 16;
/// How near (map units) one of a herd holds a golfer up, and how near a golfer notices it.
const STARTLE: i32 = 1100;
const NOTICE: i32 = 4 * 1024;
/// The longest way of a herd in tiles: an original map from side to side. On a larger one a herd comes out of the woods and
/// goes back into them instead of plodding across for half the year.
const LONGEST: usize = 44;
/// How far (map units) from a wall, a tree or the water the middle of a creature keeps, and over how much of its way it
/// comes into sight and out of it.
const ELBOW: i32 = 380;
const EMERGES: i32 = 1300;
/// How far in among the trees beside its way a herd spreads.
const AMONG: i32 = 1100;

fn yes() -> bool {
    true
}
fn whole_year() -> [u8; 2] {
    [3, 10]
}
fn often() -> u8 {
    60
}
fn hundred() -> u8 {
    100
}
fn usual_length() -> u32 {
    700
}
fn one() -> u32 {
    1
}
fn two() -> u32 {
    2
}
fn tile_apart() -> f32 {
    1.0
}
fn running() -> i32 {
    56
}
fn full_size() -> f32 {
    1.0
}

/// Creatures (or people, or floats) that cross the course from edge to edge along the ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Herd {
    /// The sheet under gfx/Flics, without its ending: 4 views as an animal's or 8 as a walker's.
    pub sprite: String,
    /// How many in a line, and how many lines, each along a way of its own.
    pub count: u32,
    #[serde(default = "one")]
    pub lines: u32,
    /// Tiles between one and the next, and how far to the sides they spread.
    #[serde(default = "tile_apart")]
    pub gap: f32,
    #[serde(default)]
    pub spread: f32,
    /// Map units (1024 a tile) a tick.
    #[serde(default = "running")]
    pub speed: i32,
    /// Ticks each frame shows.
    #[serde(default = "one")]
    pub anim: u32,
    /// How many frames on it is each time: 2 or more makes a run of a walk with many frames.
    #[serde(default = "one")]
    pub stride: u32,
    /// Ticks after the event's start.
    #[serde(default)]
    pub delay: u32,
    /// Takes the way of the herd before it, so that `delay` puts it behind that one (a band after a float).
    #[serde(default)]
    pub follows: bool,
    /// Goes straight on through water, trees and walls (a ghost).
    #[serde(default)]
    pub through: bool,
    #[serde(default = "full_size")]
    pub scale: f32,
    /// Golfers it comes near stop and wait until it has passed.
    #[serde(default = "yes")]
    pub startles: bool,
    /// Floats this many pixels over the ground.
    #[serde(default)]
    pub lift: f32,
}

/// Things that cross the sky.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    pub sprite: String,
    #[serde(default = "one")]
    pub count: u32,
    /// Pixels over the ground at the closest zoom.
    pub height: f32,
    #[serde(default = "running")]
    pub speed: i32,
    #[serde(default = "one")]
    pub anim: u32,
    /// Tiles between one and the next.
    #[serde(default = "tile_apart")]
    pub gap: f32,
    #[serde(default)]
    pub delay: u32,
    #[serde(default = "full_size")]
    pub scale: f32,
}

/// Things that come down (or, with a negative speed, rise) all over the course. A sheet's views are different things.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fall {
    pub sprite: String,
    /// How many are about at a time on every hundred tiles.
    pub amount: f32,
    /// Pixels up they start from (a rising one: go to).
    pub height: f32,
    /// Pixels a tick; 0: they stay at that height for one run of their frames (a firework).
    pub speed: f32,
    /// Tiles they are carried along the two axes on their way.
    #[serde(default)]
    pub drift: [f32; 2],
    /// Pixels they sway to the sides.
    #[serde(default)]
    pub sway: f32,
    #[serde(default = "one")]
    pub anim: u32,
    /// Ticks they lie where they fell.
    #[serde(default)]
    pub rest: u32,
    /// What plays once where each lands, and its sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lands: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    #[serde(default = "full_size")]
    pub scale: f32,
}

/// Something that stands (or burns, or smokes) at a landmark or the clubhouse while the event lasts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub sprite: String,
    /// A landmark's id (data::LANDMARK_IDS), or "clubhouse". Without one on the course nothing stands.
    pub at: String,
    #[serde(default)]
    pub lift: f32,
    #[serde(default = "two")]
    pub anim: u32,
    #[serde(default = "full_size")]
    pub scale: f32,
}

/// A `[[property.event]]` of data/properties.toml.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HappeningDef {
    pub id: String,
    /// The event's name, and what the ticker says as it starts and once it is over.
    pub name: String,
    pub start: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    /// What golfers say of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub say: Vec<String>,
    /// Whether it lifts the golfers' mood (or lowers it), and for how many in a hundred of those who see it.
    #[serde(default = "yes")]
    pub good: bool,
    #[serde(default = "often")]
    pub moved: u8,
    /// The first and the last month it may start in (3 March .. 10 October), and in how many years of a hundred it comes.
    #[serde(default = "whole_year")]
    pub months: [u8; 2],
    #[serde(default = "often")]
    pub chance: u8,
    /// Game ticks it lasts at least (a month has 1024); a herd still on the course makes it last until it has gone.
    #[serde(default = "usual_length")]
    pub ticks: u32,
    /// How many in a hundred of the usual golfers still come meanwhile, and the ticks all play waits at its start.
    #[serde(default = "hundred")]
    pub turnout: u8,
    #[serde(default)]
    pub hold: u32,
    /// Money taken from every golfer on the course at its start (snacks, souvenirs), and the bill for clearing up after it.
    #[serde(default)]
    pub takings: i32,
    #[serde(default)]
    pub bill: i32,
    /// The course's light: a colour laid over it at this strength in a hundred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<[u8; 3]>,
    #[serde(default)]
    pub tint_strength: u8,
    /// The ground shakes, by this many pixels.
    #[serde(default)]
    pub shake: f32,
    /// A sound (under sfx/Sounds) at the start and then every so many ticks (0: once).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    #[serde(default)]
    pub sound_every: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub herd: Vec<Herd>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flight: Vec<Flight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fall: Vec<Fall>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stand: Vec<Stand>,
}

impl HappeningDef {
    /// What is wrong with it, if anything.
    pub fn check(&self) -> Result<(), String> {
        let bad = |s: &str| Err(format!("event {}: {s}", self.id));
        if self.id.is_empty() || self.name.is_empty() || self.start.is_empty() {
            return bad("id, name and start must not be empty");
        }
        if self.say.len() > SAYINGS {
            return bad(&format!("at most {SAYINGS} sayings"));
        }
        let [a, b] = self.months;
        if !(3..=10).contains(&a) || !(a..=10).contains(&b) {
            return bad("months are 3 (March) to 10 (October), the first one first");
        }
        if self.moved > 100 || self.chance > 100 || self.turnout > 100 || self.tint_strength > 100 {
            return bad("moved, chance, turnout and tint_strength are percentages, 0 to 100");
        }
        if !(1..=4096).contains(&self.ticks) || self.hold > 1024 {
            return bad("ticks: 1 to 4096; hold: at most 1024");
        }
        if self.takings % 100 != 0 || self.bill % 100 != 0 || !(0..=10_000).contains(&self.takings) || !(0..=100_000).contains(&self.bill) {
            return bad("takings and bill are multiples of 100, and not negative");
        }
        if self.herd.iter().any(|h| !(1..=400).contains(&h.speed) || h.count * h.lines > 128 || h.count * h.lines == 0) {
            return bad("a herd has 1 to 128 creatures at a speed of 1 to 400");
        }
        if self.herd.windows(2).any(|h| h[1].follows && h[1].lines != h[0].lines) || self.herd.first().is_some_and(|h| h.follows) {
            return bad("a herd that follows another has as many lines as the one before it");
        }
        let in_range = |v: f32, lo: f32, hi: f32| (lo..=hi).contains(&v);
        if self.herd.iter().any(|h| !in_range(h.gap, 0.0, 50.0) || !in_range(h.spread, 0.0, 20.0)) {
            return bad("a herd's gap is 0 to 50 tiles and its spread 0 to 20");
        }
        if self.flight.iter().any(|f| !(1..=400).contains(&f.speed) || !(1..=32).contains(&f.count) || !in_range(f.gap, 0.0, 50.0)) {
            return bad("a flight has 1 to 32 things at a speed of 1 to 400, 0 to 50 tiles apart");
        }
        if self
            .fall
            .iter()
            .any(|f| !in_range(f.amount, 0.0, 200.0) || !in_range(f.speed, -100.0, 100.0) || !in_range(f.height, 0.0, 2000.0))
        {
            return bad("a fall's amount is 0 to 200, its speed -100 to 100 and its height 0 to 2000");
        }
        if let Some(s) = self.stand.iter().find(|s| s.at != "clubhouse" && !crate::data::LANDMARK_IDS.contains(&s.at.as_str())) {
            return bad(&format!("stand: no landmark \"{}\"", s.at));
        }
        Ok(())
    }
}

/// The event under way.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub id: String,
    /// The game tick it started at and how long it lasts.
    pub start: u32,
    pub ticks: u32,
    pub seed: u32,
    /// The ways of the herds' lines and then of the flights, as map points.
    pub ways: Vec<Vec<(i32, i32)>>,
    /// The room (map units) to the left and the right of each point of each way before the water, a wall or a tree.
    #[serde(default)]
    pub room: Vec<Vec<[i32; 2]>>,
    /// The golfers who have had their say.
    #[serde(default)]
    pub seen: Vec<u8>,
}

/// The events of a course: the one under way and the last year that had its turn. Saved only once there is something.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Happenings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Now>,
    /// The last year (counted from 1) whose event has come, or was found to have none.
    #[serde(default)]
    pub year: u32,
    /// Golfers held up by one of a herd this tick.
    #[serde(skip)]
    pub startled: Vec<bool>,
    /// Asked for by the player (the Cheats box) or a test hook: the next one starts at once.
    #[serde(skip)]
    pub asked: bool,
}

impl Happenings {
    pub fn is_empty(&self) -> bool {
        self.now.is_none() && self.year == 0
    }
}

/// Where one of a herd or a flight is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    /// The exe's heading, 0 north .. 7.
    pub heading: i32,
    /// How much of it is to be seen (0..1): less where it comes on and where it goes.
    pub shown: f32,
}

/// One of the things that fall, somewhere between the sky and the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub up: f32,
    /// Ticks since it started, and since it landed (None: still in the air).
    pub age: u32,
    pub landed: Option<u32>,
    /// Which of the sheet's views, and a number that is the same from tick to tick for the same one.
    pub kind: u32,
    pub track: u32,
}

const SALT: u32 = 0x6576_6e74;

/// The events of the property in slot `world`.
pub fn defs(world: Option<usize>) -> &'static [HappeningDef] {
    world.and_then(crate::data::world_at).map_or(&[], |w| &w.events)
}

impl Now {
    pub fn def(&self, world: Option<usize>) -> Option<&'static HappeningDef> {
        defs(world).iter().find(|d| d.id == self.id)
    }

    /// Ticks since it started.
    pub fn age(&self, tick: u32) -> u32 {
        tick.wrapping_sub(self.start)
    }

    /// How far it is under way (0..1): it comes on and passes off over a while.
    pub fn strength(&self, tick: u32) -> f32 {
        let (a, n) = (self.age(tick) as f32, self.ticks as f32);
        let edge = (n * 0.2).min(80.0);
        (a / edge).min((n - a) / edge).clamp(0.0, 1.0)
    }

    /// How often its sound comes: as many times as the pack means, also where a herd on its way makes it last longer.
    pub fn sound_every(&self, d: &HappeningDef) -> u32 {
        (d.sound_every as u64 * self.ticks.max(d.ticks) as u64 / d.ticks.max(1) as u64) as u32
    }

    /// The point `s` map units along way `w`, None past its end: `side` (-1..1) of `spread` map units to one side of it, or
    /// as much of the room there is where that is less, so that a herd draws together where the ground is narrow.
    fn along(&self, w: usize, s: i32, side: f32, spread: i32) -> Option<(i32, i32)> {
        let way = self.ways.get(w)?;
        let room = self.room.get(w).filter(|r| r.len() == way.len());
        let at = |i: usize| {
            let (x, y) = way[i];
            if side == 0.0 {
                return (x, y);
            }
            let (dx, dy) = across(way, i);
            let far = side * room.map_or(spread, |r| spread.min(r[i][(side > 0.0) as usize])) as f32;
            (x + (dx * far) as i32, y + (dy * far) as i32)
        };
        let mut left = s;
        for (i, p) in way.windows(2).enumerate() {
            let l = apart(p[1].0 - p[0].0, p[1].1 - p[0].1).max(1);
            if left <= l {
                let (a, b) = (at(i), at(i + 1));
                return Some((a.0 + (b.0 - a.0) * left / l, a.1 + (b.1 - a.1) * left / l));
            }
            left -= l;
        }
        None
    }

    /// Where on way `w` something is that has come `s` map units.
    fn spot(&self, w: usize, s: i32, side: f32, spread: i32) -> Option<Spot> {
        if s < 0 {
            return None;
        }
        let (x, y) = self.along(w, s, side, spread)?;
        let end = length(&self.ways[w]);
        // (it looks where the way goes over the next step or two, not at each small bend of it)
        let to = |s: i32| self.along(w, s.clamp(0, end), 0.0, 0);
        let mid = s / 1536 * 1536 + 768;
        let (a, b) = (to(mid - 1300)?, to(mid + 1300).or(self.ways[w].last().copied())?);
        let shown = (s.min(end - s) as f32 / EMERGES as f32).clamp(0.0, 1.0);
        Some(Spot { x, y, heading: crate::geom::cdir(b.0 - a.0, b.1 - a.1), shown })
    }

    /// Creature `k` of herd `h` (counted line after line) at `tick`: None before it comes on or once it has gone.
    pub fn creature(&self, d: &HappeningDef, h: usize, k: u32, tick: u32) -> Option<Spot> {
        let first: usize = d.herd[..h].iter().map(|h| h.lines as usize).sum();
        let herd = &d.herd[h];
        let (line, i) = (k / herd.count, k % herd.count);
        let r = |j: u32| unit(hash(&[self.seed, SALT, h as u32, k, j])) - 0.5;
        let back = ((i as f32 + if i > 0 { 0.7 * r(0) } else { 0.0 }) * herd.gap * 1024.0) as i32;
        let start = (herd.delay + line * 37) as i32;
        let s = (self.age(tick) as i32 - start) * herd.speed - back;
        self.spot(first + line as usize, s, 2.0 * r(1), (herd.spread * 1024.0) as i32)
    }

    /// Thing `k` of flight `f`.
    pub fn flyer(&self, d: &HappeningDef, f: usize, k: u32, tick: u32) -> Option<Spot> {
        let first: usize = d.herd.iter().map(|h| h.lines as usize).sum();
        let fl = &d.flight[f];
        let s = (self.age(tick) as i32 - fl.delay as i32) * fl.speed - (k as f32 * fl.gap * 1024.0) as i32;
        self.spot(first + f, s, 0.0, 0)
    }

    /// The things of fall `f` over tiles `x0..x1`, `y0..y1`, at `tick`; `run` the ticks one run of its frames takes (for
    /// those that hang in the sky), `lands` those of what plays where it lands.
    pub fn drops(&self, d: &HappeningDef, f: usize, tick: u32, run: u32, lands: u32, mut each: impl FnMut(Drop)) {
        let fl = &d.fall[f];
        let size = n();
        let slots = ((size * size) as f32 * fl.amount / 100.0).ceil() as u32;
        let air = if fl.speed == 0.0 { run.max(1) } else { (fl.height / fl.speed.abs()).ceil().max(1.0) as u32 };
        let after = if fl.speed > 0.0 { fl.rest.max(lands) } else { 0 };
        let period = air + after;
        let age = self.age(tick);
        for i in 0..slots {
            let r0 = hash(&[self.seed, SALT, 77, f as u32, i]);
            // (each slot's things follow one another a little apart, so that they do not all come down at once)
            let phase = r0 % period;
            if age < phase {
                continue;
            }
            let (cycle, at) = ((age - phase) / period, (age - phase) % period);
            // none starts that would not be down by the end
            if phase + (cycle + 1) * period > self.ticks {
                continue;
            }
            let h = |j: u32| unit(hash(&[r0, cycle, j]));
            let k = (at as f32 / air as f32).min(1.0);
            let left = 1.0 - k;
            let sway = fl.sway * (at as f32 * 0.13 + 6.28 * h(4)).sin();
            // the drift ends where it lands
            let (x, y) = (h(0) * size as f32 - left * fl.drift[0], h(1) * size as f32 - left * fl.drift[1]);
            let up = match fl.speed {
                s if s > 0.0 => left * fl.height,
                s if s < 0.0 => k * fl.height,
                _ => fl.height * (0.75 + 0.5 * h(5)),
            };
            let sway = if at < air { sway / 100.0 } else { 0.0 };
            each(Drop {
                x: x + sway,
                y: y - sway,
                up,
                age: at,
                landed: (at >= air).then(|| at - air),
                kind: hash(&[r0, cycle, 9]),
                track: i * 4 + cycle % 4,
            });
        }
    }
}

/// Whether nothing on foot goes on tile (a, b): water, buildings, homes and whatever else stands there, and past the land.
fn blocked(c: &Course, a: i32, b: i32) -> bool {
    use crate::course::f;
    c.oob(a, b)
        || matches!(c.ty[idx(a, b)], t::WATER | t::BUILDING | t::HOME)
        || c.flags[idx(a, b)] & (f::FOOTPRINT | f::OBSTACLE | f::SCENIC) != 0
}

fn wooded(c: &Course, a: i32, b: i32) -> bool {
    !c.oob(a, b) && crate::data::row(c.ty[idx(a, b)]).class == 13
}

/// Whether a herd can walk on tile (a, b), and how hard it goes there: it keeps out of the trees, the marsh and the flower
/// beds, off the steep banks and a little away from whatever stands about, where it can.
fn step_cost(c: &Course, a: i32, b: i32) -> Option<i32> {
    use crate::course::f;
    if blocked(c, a, b) {
        return None;
    }
    let i = idx(a, b);
    let mut cost = 10;
    if wooded(c, a, b) || c.ty[i] == t::MARSH {
        cost += 60;
    }
    if c.flags[i] & (f::FLOWERS | f::BENCH) != 0 {
        cost += 40;
    }
    if c.walls[i] != 0 {
        cost += 30;
    }
    let near = |k: usize| (a + crate::geom::DX[k], b + crate::geom::DY[k]);
    if (0..8).any(|k| blocked(c, near(k).0, near(k).1)) {
        cost += 12;
    }
    if (0..8).any(|k| wooded(c, near(k).0, near(k).1)) {
        cost += 6;
    }
    Some(cost)
}

/// A way of tile centres as something walks it: its corners rounded, still clear of what is in the way.
fn rounded(c: &Course, mut way: Vec<(i32, i32)>, through: bool) -> Vec<(i32, i32)> {
    let bad = |p: (i32, i32)| !through && blocked(c, p.0 >> 10, p.1 >> 10);
    let trees = |p: (i32, i32)| wooded(c, p.0 >> 10, p.1 >> 10);
    for _ in 0..5 {
        let was = way.clone();
        for i in 1..way.len().saturating_sub(1) {
            let k = i.min(way.len() - 1 - i).min(2);
            let (sum, m) = (was[i - k..=i + k].iter().fold((0, 0), |q, p| (q.0 + p.0, q.1 + p.1)), 2 * k as i32 + 1);
            let to = (sum.0 / m, sum.1 / m);
            // (nor over the corner of something on the way there)
            let cuts = |p: (i32, i32)| (1..8).any(|k| bad((p.0 + (to.0 - p.0) * k / 8, p.1 + (to.1 - p.1) * k / 8)));
            if !(bad(to) || cuts(way[i - 1]) || cuts(was[i + 1]) || !through && trees(to) && !trees(was[i])) {
                way[i] = to;
            }
        }
    }
    way
}

/// The room to the left and the right of each point of a way: up to what a creature would walk into, narrowing and widening
/// again gradually. A ghost minds the land's edge only.
fn sides(c: &Course, way: &[(i32, i32)], through: bool) -> Vec<[i32; 2]> {
    let mut room: Vec<[i32; 2]> = (0..way.len())
        .map(|i| {
            let (p, (dx, dy)) = (way[i], across(way, i));
            let woods = wooded(c, p.0 >> 10, p.1 >> 10);
            [-1, 1].map(|side| {
                let free = |trees: bool| {
                    let far = (1..=48).take_while(|k| {
                        let far = (side * k * 128) as f32;
                        let (x, y) = ((p.0 + (dx * far) as i32) >> 10, (p.1 + (dy * far) as i32) >> 10);
                        if through {
                            !c.oob(x, y)
                        } else {
                            !blocked(c, x, y) && (trees || !wooded(c, x, y))
                        }
                    });
                    (far.count() as i32 * 128 - ELBOW).max(0)
                };
                // (the outer ones brush past the first trees rather than all go in single file)
                free(woods).max(free(true).min(AMONG))
            })
        })
        .collect();
    for k in 0..2 {
        let narrow: Vec<i32> = room.iter().map(|r| r[k]).collect();
        for (i, r) in room.iter_mut().enumerate() {
            r[k] = *narrow[i.saturating_sub(1)..(i + 2).min(narrow.len())].iter().min().unwrap_or(&0);
        }
        // at most half a step to the side for every step on
        for i in 1..room.len() {
            room[i][k] = room[i][k].min(room[i - 1][k] + 500);
        }
        for i in (1..room.len()).rev() {
            room[i - 1][k] = room[i - 1][k].min(room[i][k] + 500);
        }
        // nor over a corner between two points
        let at = |i: usize, far: i32| {
            let ((x, y), (dx, dy), far) = (way[i], across(way, i), ((2 * k as i32 - 1) * far) as f32);
            (x + (dx * far) as i32, y + (dy * far) as i32)
        };
        for i in 1..room.len() {
            while room[i][k].max(room[i - 1][k]) > 0 && !through {
                let (a, b) = (at(i - 1, room[i - 1][k]), at(i, room[i][k]));
                if (1..8).all(|j| !blocked(c, (a.0 + (b.0 - a.0) * j / 8) >> 10, (a.1 + (b.1 - a.1) * j / 8) >> 10)) {
                    break;
                }
                room[i - 1][k] = (room[i - 1][k] - 128).max(0);
                room[i][k] = (room[i][k] - 128).max(0);
            }
        }
    }
    room
}

/// The part of a long way that a herd takes, past `mid`: from the land's edge where that is near enough, else out of the
/// thickest wood along it and into another.
fn part(c: &Course, way: Vec<(i32, i32)>, mid: (i32, i32), most: usize) -> Vec<(i32, i32)> {
    if way.len() <= most {
        return way;
    }
    let far = |p: &(i32, i32)| apart(p.0 - mid.0 * 1024 - 512, p.1 - mid.1 * 1024 - 512);
    let m = (0..way.len()).min_by_key(|&i| far(&way[i])).unwrap_or(0);
    let woods = |i: usize| {
        let (a, b) = (way[i].0 >> 10, way[i].1 >> 10);
        (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))).filter(|&(x, y)| wooded(c, a + x, b + y)).count()
    };
    let (last, half) = (way.len() - 1, most / 2);
    let from = match m.saturating_sub(half) {
        f if f <= 6 => 0,
        f => (f..f + 12).max_by_key(|&i| (woods(i), last - i)).unwrap_or(f),
    };
    let to = match from + most {
        t if t + 6 >= last => last,
        t => (t - 12..=t).max_by_key(|&i| (woods(i), i)).unwrap_or(t),
    };
    way[from..=to].to_vec()
}

/// Every tile that can be walked to from one.
fn reach(c: &Course, from: (i32, i32)) -> Vec<(i32, i32)> {
    let mut seen = vec![false; (n() * n()) as usize];
    seen[idx(from.0, from.1)] = true;
    let mut out = vec![from];
    let mut i = 0;
    while i < out.len() {
        let (a, b) = out[i];
        i += 1;
        for (a, b) in [(a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)] {
            if step_cost(c, a, b).is_some() && !std::mem::replace(&mut seen[idx(a, b)], true) {
                out.push((a, b));
            }
        }
    }
    out
}

/// The cheapest way on foot between two tiles, as tile centres (round water, buildings and, where it can, trees).
fn walk(c: &Course, from: (i32, i32), to: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    let size = n();
    let mut best = vec![i32::MAX; (size * size) as usize];
    let mut came = vec![u32::MAX; best.len()];
    let mut heap = BinaryHeap::new();
    let far = |a: i32, b: i32| 10 * (a - to.0).abs().max((b - to.1).abs());
    best[idx(from.0, from.1)] = 0;
    heap.push(std::cmp::Reverse((far(from.0, from.1), 0, from.0, from.1)));
    while let Some(std::cmp::Reverse((_, cost, a, b))) = heap.pop() {
        if (a, b) == to {
            let mut out = vec![(a, b)];
            let mut at = idx(a, b);
            while came[at] != u32::MAX {
                at = came[at] as usize;
                out.push((at as i32 / size, at as i32 % size));
            }
            out.reverse();
            return Some(out.into_iter().map(|(a, b)| (a * 1024 + 512, b * 1024 + 512)).collect());
        }
        if cost > best[idx(a, b)] {
            continue;
        }
        for k in 0..8 {
            let (x, y) = (a + crate::geom::DX[k], b + crate::geom::DY[k]);
            let Some(s) = step_cost(c, x, y) else { continue };
            // (a slanting step is longer, and does not cut a corner of water)
            let s = if k & 1 == 1 {
                if step_cost(c, a, y).is_none() || step_cost(c, x, b).is_none() {
                    continue;
                }
                s * 14 / 10
            } else {
                s
            };
            let to = cost + s;
            if inside(x, y) && to < best[idx(x, y)] {
                best[idx(x, y)] = to;
                came[idx(x, y)] = idx(a, b) as u32;
                heap.push(std::cmp::Reverse((to + far(x, y), to, x, y)));
            }
        }
    }
    None
}

/// The owned land's extent in tiles: the first and last of each axis.
fn extent(c: &Course) -> Option<[i32; 4]> {
    let mut e = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for a in 0..n() {
        for b in 0..n() {
            if !c.oob(a, b) {
                e = [e[0].min(a), e[1].min(b), e[2].max(a), e[3].max(b)];
            }
        }
    }
    (e[0] <= e[2]).then_some(e)
}

/// A way across the course for one line of a herd, or a flight: from one side of the land to the other past one of the
/// holes, on foot round the water and the buildings unless it goes `through`. No longer than `LONGEST`, or half as long again in the `sky`.
fn way(c: &Course, holes: &[(i32, i32)], seed: u32, through: bool, sky: bool) -> Vec<(i32, i32)> {
    let Some([a0, b0, a1, b1]) = extent(c) else { return Vec::new() };
    let mut best: Option<(i32, Vec<(i32, i32)>, (i32, i32))> = None;
    for k in 0..12u32 {
        let r = |j: u32| hash(&[seed, SALT, 5, k, j]);
        // (the middle of a hole over water, or none open: anywhere will do)
        let mid = if holes.is_empty() || k >= 6 {
            (a0 + (r(4) % (a1 - a0 + 1) as u32) as i32, b0 + (r(5) % (b1 - b0 + 1) as u32) as i32)
        } else {
            holes[r(0) as usize % holes.len()]
        };
        let mid = (mid.0.clamp(a0, a1), mid.1.clamp(b0, b1));
        // from one side to the opposite one, a third of the land's width either way of the hole
        let side = r(1) % 4;
        let along = |j: u32, m: i32, lo: i32, hi: i32| {
            let w = (hi - lo) / 3 + 1;
            (m + (r(j) % (2 * w as u32 + 1)) as i32 - w).clamp(lo, hi)
        };
        let (from, to) = match side {
            0 => ((a0, along(2, mid.1, b0, b1)), (a1, along(3, mid.1, b0, b1))),
            1 => ((a1, along(2, mid.1, b0, b1)), (a0, along(3, mid.1, b0, b1))),
            2 => ((along(2, mid.0, a0, a1), b0), (along(3, mid.0, a0, a1), b1)),
            _ => ((along(2, mid.0, a0, a1), b1), (along(3, mid.0, a0, a1), b0)),
        };
        let p = |q: (i32, i32)| (q.0 * 1024 + 512, q.1 * 1024 + 512);
        if through {
            let mut w = vec![p(from)];
            for (a, b) in [(p(from), p(mid)), (p(mid), p(to))] {
                let steps = (apart(b.0 - a.0, b.1 - a.1) / 1024).max(1);
                w.extend((1..=steps).map(|i| (a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps)));
            }
            let w = rounded(c, w, true);
            return part(c, w, mid, if sky { LONGEST * 3 / 2 } else { LONGEST });
        }
        if step_cost(c, mid.0, mid.1).is_none() {
            continue;
        }
        // (where the land's edge is sea, or cut off from the hole by water: the nearest ground that is not)
        let ground = reach(c, mid);
        let near = |q: (i32, i32)| ground.iter().copied().min_by_key(|g| ((g.0 - q.0).pow(2) + (g.1 - q.1).pow(2), *g));
        let (Some(from), Some(to)) = (near(from), near(to)) else { continue };
        if let (Some(mut w), Some(rest)) = (walk(c, from, mid), walk(c, mid, to)) {
            w.extend(rest.into_iter().skip(1));
            // the easiest of them: not the one through the thick of a wood if there is another
            let hard = w.iter().filter_map(|p| step_cost(c, p.0 >> 10, p.1 >> 10)).sum();
            if best.as_ref().is_none_or(|b| hard < b.0) {
                best = Some((hard, w, mid));
            }
            // three ways that can be walked are enough to choose from
            if k >= 3 {
                break;
            }
        }
    }
    best.map(|(_, w, mid)| part(c, rounded(c, w, false), mid, LONGEST)).unwrap_or_default()
}

/// The tiles halfway along the holes in play.
fn middles(c: &Course, holes: &[Hole]) -> Vec<(i32, i32)> {
    let mid = |h: &Hole| ((h.back.0 + h.pin.0) / 2, (h.back.1 + h.pin.1) / 2);
    holes.iter().take(19).skip(1).filter(|h| h.par != 0).map(mid).filter(|&(a, b)| !c.oob(a, b)).collect()
}

/// The true length of a vector in map units. (The exe's own, `geom::len`, comes out up to eight times too long past 16 tiles,
/// and the straight ways of ghosts and flights are that long: they would cross at a crawl and the event go on for months.)
fn apart(dx: i32, dy: i32) -> i32 {
    ((dx as f64) * (dx as f64) + (dy as f64) * (dy as f64)).sqrt() as i32
}

/// Straight across a way at its point `i`, to the right.
fn across(way: &[(i32, i32)], i: usize) -> (f32, f32) {
    let (a, b) = (way[i.saturating_sub(1)], way[(i + 1).min(way.len() - 1)]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = apart(dx, dy).max(1) as f32;
    (-dy as f32 / l, dx as f32 / l)
}

/// Length of a way in map units.
fn length(way: &[(i32, i32)]) -> i32 {
    way.windows(2).map(|p| apart(p[1].0 - p[0].0, p[1].1 - p[0].1)).sum()
}

impl Club {
    /// Whether year `y` (from 1) has an event on this course, which of the property's it is and the month and tick of the
    /// year it starts at. The first year always has one.
    fn happening_of_year(&self, y: u32) -> Option<(usize, u32)> {
        let list = defs(self.world);
        let r = |j: u32| hash(&[self.place.seed, SALT, y, j]);
        if list.is_empty() {
            return None;
        }
        // each in turn, from one the course picks: a second event comes before the first does again
        let i = (hash(&[self.place.seed, SALT]) as usize % list.len() + y as usize) % list.len();
        let d = &list[i];
        if y > 1 && unit(r(1)) * 100.0 >= d.chance as f32 {
            return None;
        }
        let [a, b] = d.months;
        let span = (b - a + 1) as u32 * 1024;
        Some((i, (a - 3) as u32 * 1024 + 100 + r(2) % (span - 200)))
    }

    /// Starts event `i` of the course's property now.
    pub fn happen(&mut self, c: &Course, i: usize) -> bool {
        let Some(d) = defs(self.world).get(i) else { return false };
        let seed = hash(&[self.place.seed, SALT, self.tick, i as u32]);
        let holes = middles(c, &self.holes);
        let mut ways: Vec<Vec<(i32, i32)>> = Vec::new();
        let mut room: Vec<Vec<[i32; 2]>> = Vec::new();
        let mut ticks = d.ticks;
        for (k, h) in d.herd.iter().enumerate() {
            for l in 0..h.lines {
                let same = (h.follows && k > 0).then(|| d.herd[k - 1].lines as usize).and_then(|n| ways.len().checked_sub(n));
                let w = match same.and_then(|i| ways.get(i)) {
                    Some(w) => w.clone(),
                    None => way(c, &holes, hash(&[seed, ways.len() as u32]), h.through, false),
                };
                let on = (length(&w) + (h.count as f32 * h.gap * 1024.0) as i32) / h.speed;
                ticks = ticks.max(h.delay + l * 37 + on as u32 + 8);
                room.push(sides(c, &w, h.through));
                ways.push(w);
            }
        }
        for f in &d.flight {
            let w = way(c, &holes, hash(&[seed, ways.len() as u32]), true, true);
            ticks = ticks.max(f.delay + ((length(&w) + (f.count as f32 * f.gap * 1024.0) as i32) / f.speed) as u32 + 8);
            ways.push(w);
        }
        self.happenings.now = Some(Now { id: d.id.clone(), start: self.tick, ticks, seed, ways, room, seen: Vec::new() });
        self.message_by(d.start.clone(), -4, 1);
        if d.takings > 0 {
            let on = self.g.iter().take(SLOTS).filter(|g| (1..19).contains(&g.hole)).count() as i32;
            if on > 0 {
                let at = (c.door.0 * 1024 + 512, c.door.1 * 1024 + 512);
                self.earn(on * d.takings / 100, Column::FoodDrink, at);
            }
        }
        true
    }

    /// One tick of the events, before the golfers'. Nothing to do on a course whose property has none.
    pub(crate) fn happenings_tick(&mut self, c: &mut Course, rng: &mut crate::land::ExeRng) {
        if defs(self.world).is_empty() {
            // (a game whose pack is missing: whatever was under way is over)
            if self.happenings.now.is_some() {
                self.happenings.now = None;
                self.happenings.startled.clear();
            }
            return;
        }
        let date = self.date();
        let (year, day) = (date / 8192 + 1, date % 8192);
        let playing = self.game & (game::TOURNAMENT | game::EDITOR) == 0 && self.holes[1].par != 0;
        if self.happenings.now.is_none() {
            if self.happenings.asked && playing {
                self.happenings.asked = false;
                let i = self.happening_of_year(year).map_or(0, |h| h.0);
                self.happen(c, i);
                self.happenings.year = year;
            } else if year > self.happenings.year && !self.extras.no_events {
                match self.happening_of_year(year) {
                    // (after a tournament, or once the first hole is open, it may still come within its months)
                    Some((i, at)) if day >= at => {
                        let last = (defs(self.world)[i].months[1] as u32 - 2) * 1024;
                        if day >= last {
                            // too late: a game bought into this year, or a season spent on one tournament
                            self.happenings.year = year;
                        } else if playing {
                            self.happenings.year = year;
                            self.happen(c, i);
                        }
                    }
                    Some(_) => {}
                    None => self.happenings.year = year,
                }
            }
        }
        let Some(now) = self.happenings.now.take() else { return };
        let Some(d) = now.def(self.world) else { return };
        let mut now = now;
        if now.age(self.tick) >= now.ticks || self.game & game::TOURNAMENT != 0 {
            self.happenings.startled.clear();
            // one that ran on into the new year past the time of that year's own: not two in a row
            if year > self.happenings.year && self.happening_of_year(year).is_some_and(|(_, at)| day + 1024 >= at) {
                self.happenings.year = year;
            }
            if let Some(end) = &d.end {
                self.message_by(end.clone(), -4, 1);
            }
            if d.bill > 0 {
                let at = (c.door.0 * 1024 + 512, c.door.1 * 1024 + 512);
                self.earn(-d.bill / 100, Column::Other, at);
            }
            return;
        }
        let mut herd = Vec::new();
        for (h, def) in d.herd.iter().enumerate() {
            for k in 0..def.count * def.lines {
                if let Some(s) = now.creature(d, h, k, self.tick) {
                    herd.push((s.x, s.y, def.startles));
                }
            }
        }
        let event = defs(self.world).iter().position(|e| e.id == d.id).unwrap_or(0);
        let held = now.age(self.tick) < d.hold;
        let mut startled = vec![false; SLOTS];
        now.seen.resize(SLOTS, 0);
        for g in 0..SLOTS {
            let gg = &self.g[g];
            if !(1..19).contains(&gg.hole) {
                // whoever takes the slot next has seen nothing yet
                now.seen[g] = 0;
                continue;
            }
            let near = |far: i32, all: bool| {
                herd.iter().any(|&(x, y, s)| {
                    (all || s) && (x - gg.x).abs() < far && (y - gg.y).abs() < far && crate::geom::len(x - gg.x, y - gg.y) < far
                })
            };
            startled[g] = held || near(STARTLE, false);
            if now.seen[g] != 0 || gg.timer != 0 || gg.flags & flag::BALL_MOVING != 0 {
                continue;
            }
            // each sees a herd as it comes by, and anything else in their own time
            let r = hash(&[now.seed, SALT, g as u32, 3]);
            let sees = if d.herd.is_empty() { now.age(self.tick) > 20 + r % (now.ticks / 2).max(1) } else { near(NOTICE, true) };
            if sees {
                now.seen[g] = 1;
                self.marvel(c, rng, g, d, event, r);
            }
        }
        self.happenings.startled = startled;
        self.happenings.now = Some(now);
    }

    /// Golfer `g` sees the event: says so, and is a little happier or less happy for it.
    fn marvel(&mut self, c: &mut Course, rng: &mut crate::land::ExeRng, g: usize, d: &HappeningDef, event: usize, r: u32) {
        // most of them have something to say
        let moved = (r >> 8) % 100 < d.moved as u32;
        if !d.say.is_empty() && (r >> 4) % 100 < 70 {
            self.event(c, rng, g, THOUGHT, (event * SAYINGS + r as usize % d.say.len()) as i32);
            if moved {
                self.g[g].args[0] |= if d.good { 0x4000 } else { 0xc000 };
            }
        }
        if moved && (d.good || !self.extras.freeze_moods) {
            // nobody quits over it
            let gg: &mut Golfer = &mut self.g[g];
            gg.mood = if d.good {
                (gg.mood + 1).min(10)
            } else if gg.mood > 0 {
                gg.mood - 1
            } else {
                gg.mood
            };
        }
    }

    /// What a golfer says of an event (`THOUGHT`'s argument).
    pub fn happening_saying(&self, arg: i32) -> Option<(&'static str, bool)> {
        let arg = arg.max(0) as usize;
        let d = defs(self.world).get(arg / SAYINGS)?;
        Some((d.say.get(arg % SAYINGS)?.as_str(), d.good))
    }

    /// Whether new golfers come this tick, with fewer about while an event keeps them away.
    pub(crate) fn happening_turnout(&self) -> bool {
        let Some(d) = self.happenings.now.as_ref().and_then(|n| n.def(self.world)) else { return true };
        d.turnout >= 100 || unit(hash(&[self.place.seed, self.tick / 64, SALT])) * 100.0 < d.turnout as f32
    }

    /// Whether golfer `g` waits this tick for one of a herd to pass, or for the event to let play go on.
    pub(crate) fn startled(&self, g: usize) -> bool {
        self.happenings.startled.get(g).copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(text: &str) -> HappeningDef {
        let d: HappeningDef = toml::from_str(text).unwrap();
        d.check().unwrap();
        d
    }

    fn field() -> Course {
        let mut c = Course::default();
        for a in 5..45 {
            for b in 5..45 {
                c.ty[idx(a, b)] = t::ROUGH;
            }
        }
        // a lake across the middle with a way round it at one end
        for a in 5..38 {
            for b in 22..26 {
                c.ty[idx(a, b)] = t::WATER;
            }
        }
        c
    }

    #[test]
    fn a_herd_goes_round_the_water_and_a_ghost_over_it() {
        let c = field();
        for seed in 0..40 {
            let w = way(&c, &[(20, 10), (20, 35)], seed, false, false);
            assert!(w.len() > 20, "seed {seed}");
            assert!(w.iter().all(|&(x, y)| c.ty[idx(x >> 10, y >> 10)] == t::ROUGH));
            assert!(w.windows(2).all(|p| (p[0].0 - p[1].0).abs() <= 1024 && (p[0].1 - p[1].1).abs() <= 1024));
            // (a ghost's is as good as straight)
            let g = way(&c, &[(20, 10)], seed, true, true);
            assert!(length(&g) <= 80 * 1024 && g.iter().all(|&(x, y)| !c.oob(x >> 10, y >> 10)));
        }
    }

    #[test]
    fn a_herd_comes_ashore_on_an_island() {
        let mut c = field();
        // the sea all round, inside the land's edge, as on an island property
        for a in 5..45 {
            for b in 5..45 {
                if !(12..38).contains(&a) || !(12..38).contains(&b) {
                    c.ty[idx(a, b)] = t::WATER;
                } else if a > 30 {
                    c.ty[idx(a, b)] = t::ROUGH;
                }
            }
        }
        for seed in 0..40 {
            let w = way(&c, &[(20, 16)], seed, false, false);
            assert!(w.len() > 15, "seed {seed}: {}", w.len());
            assert!(w.iter().all(|&(x, y)| c.ty[idx(x >> 10, y >> 10)] == t::ROUGH));
        }
    }

    #[test]
    fn a_long_way_is_as_long_as_it_is() {
        // 20 tiles by 20: the exe's own length says eight times that
        assert_eq!(length(&[(0, 0), (20 * 1024, 20 * 1024)]) / 1024, 28);
        let d = def("id='x'\nname='X'\nstart='X!'\n[[flight]]\nsprite='Events/x'\nheight=100\nspeed=64");
        let now = Now {
            id: "x".into(),
            start: 0,
            ticks: 900,
            seed: 1,
            ways: vec![vec![(0, 0), (30 * 1024, 30 * 1024)]],
            room: vec![],
            seen: vec![],
        };
        let (a, b) = (now.flyer(&d, 0, 0, 100).unwrap(), now.flyer(&d, 0, 0, 110).unwrap());
        assert!((apart(b.x - a.x, b.y - a.y) - 640).abs() < 4);
    }

    #[test]
    fn a_way_goes_past_a_hole_or_where_it_can() {
        let c = field();
        let hole = Hole { par: 4, back: (10, 8), pin: (30, 18), ..Default::default() };
        let mid = middles(&c, &[Hole::default(), hole]);
        assert_eq!(mid, [(20, 13)]);
        let w = way(&c, &mid, 3, false, false);
        assert!(w.iter().any(|p| apart(p.0 - 20 * 1024 - 512, p.1 - 13 * 1024 - 512) < 1500));
        // a hole over the lake
        assert!((0..20).all(|seed| !way(&c, &[(20, 24)], seed, false, false).is_empty()));
    }

    #[test]
    fn a_creature_comes_on_crosses_and_goes() {
        let c = field();
        let d = def("id='x'\nname='X'\nstart='X!'\n[[herd]]\nsprite='Events/x'\ncount=5\nlines=2\nspread=1.0");
        let ways = vec![way(&c, &[(20, 10)], 1, false, false), way(&c, &[(20, 10)], 2, false, false)];
        let now = Now { id: "x".into(), start: 100, ticks: 3000, seed: 9, ways, room: vec![], seen: vec![] };
        assert!(now.creature(&d, 0, 4, 101).is_none(), "the last one is still off the course");
        let on = (100..3100).filter(|&t| now.creature(&d, 0, 0, t).is_some()).count();
        assert!(on > 500 && on < 2000, "{on}");
        let (a, b) = (now.creature(&d, 0, 7, 500).unwrap(), now.creature(&d, 0, 7, 501).unwrap());
        assert!(crate::geom::len(a.x - b.x, a.y - b.y) < 200, "no jumps");
    }

    #[test]
    fn a_wide_herd_draws_together_past_the_water() {
        let mut c = field();
        // a wood and a house by the lake's end
        for a in 34..38 {
            for b in 14..20 {
                c.ty[idx(a, b)] = if b < 17 { t::BUILDING } else { 13 };
            }
        }
        let d = def("id='x'\nname='X'\nstart='X!'\n[[herd]]\nsprite='Events/x'\ncount=20\nlines=2\ngap=0.5\nspread=2.5");
        for seed in 0..30 {
            let ways: Vec<_> = (0..2).map(|k| way(&c, &[(20, 12), (20, 35)], seed * 2 + k, false, false)).collect();
            let room = ways.iter().map(|w| sides(&c, w, false)).collect();
            let now = Now { id: "x".into(), start: 0, ticks: 3000, seed, ways, room, seen: vec![] };
            for tick in (0..3000).step_by(3) {
                for s in (0..40).filter_map(|k| now.creature(&d, 0, k, tick)) {
                    assert!(!blocked(&c, s.x >> 10, s.y >> 10), "seed {seed} tick {tick}: {s:?}");
                }
            }
        }
    }

    #[test]
    fn a_herd_does_not_cross_a_giant_map_for_half_a_year() {
        let _g = crate::mapsize::scoped(crate::mapsize::GIANT);
        let mut c = Course::default();
        for a in 5..120 {
            for b in 5..120 {
                c.ty[idx(a, b)] = t::ROUGH;
            }
        }
        for seed in 0..20 {
            let w = way(&c, &[(60, 60), (20, 100)], seed, false, false);
            assert!((25..=60).contains(&(length(&w) / 1024)), "{}", length(&w) / 1024);
        }
    }

    #[test]
    fn what_falls_lands_and_stays_a_while() {
        let d = def("id='x'\nname='X'\nstart='X!'\nticks=600\n[[fall]]\nsprite='Events/x'\namount=4\nheight=200\nspeed=4\nrest=30");
        let now = Now { id: "x".into(), start: 0, ticks: 600, seed: 9, ways: vec![], room: vec![], seen: vec![] };
        let count = |t: u32| {
            let (mut air, mut down) = (0, 0);
            now.drops(&d, 0, t, 1, 0, |p| if p.landed.is_some() { down += 1 } else { air += 1 });
            (air, down)
        };
        assert!(count(300).0 > 40 && count(300).1 > 10, "{:?}", count(300));
        assert_eq!(count(599), (0, 0), "all gone by the end");
    }

    #[test]
    fn wrong_events_are_refused() {
        let bad = |t: &str| toml::from_str::<HappeningDef>(t).map_err(|e| e.to_string()).and_then(|d| d.check()).is_err();
        assert!(bad("id='x'\nname='X'\nstart='!'\nmonths=[1,3]"));
        assert!(bad("id='x'\nname='X'\nstart='!'\nbill=250"));
        assert!(bad("id='x'\nname='X'\nstart='!'\n[[stand]]\nsprite='a'\nat='moon'"));
        assert!(bad("id='x'\nname='X'\nstart='!'\nwarp=9"));
    }

    /// A year on a course of a property with an event, among golfers: it comes in its month, they say something of it, it goes
    /// by itself, and a course elsewhere has none and saves nothing of it.
    #[test]
    fn a_years_event_comes_and_goes() {
        let _lock = crate::vfs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let year = |world: Option<usize>, off: bool| {
            let (mut c, mut club) = crate::golfer::tests::test_course();
            let mut rng = crate::land::ExeRng { state: 12345 };
            club.new_game(&mut rng);
            club.world = world;
            club.extras.no_events = off;
            let (mut said, mut text) = (Vec::new(), Vec::new());
            for tick in 1..8000u32 {
                club.tick(&mut c, &mut rng, tick);
                for e in club.out.drain(..) {
                    if let crate::golfer::Event::Message { text: t, .. } = e {
                        text.push((tick, t));
                    }
                }
                for g in 0..SLOTS {
                    if club.g[g].thought as u32 == THOUGHT && said.len() < 100 {
                        said.push(club.thought(&c, THOUGHT, club.g[g].args[0] as i32 & 0xff, g).text);
                    }
                }
            }
            (text.into_iter().filter(|t| t.1.contains("moose")).collect::<Vec<_>>(), said, club)
        };
        let moose =
            "id='moose'\nname='M'\nstart='The moose are here'\nend='The moose have left'\nsay=['What a hat']\nmonths=[5,6]\nticks=600\n\
                     moved=100\n[[herd]]\nsprite='Events/x'\ncount=8\nlines=6\nspread=2.0\nspeed=30";
        let mut d = crate::data::Data::from_tables(&crate::data::Tables::builtin()).0;
        d.worlds.push(crate::data::World {
            slot: 31,
            id: "moose".into(),
            climate: None,
            landmarks: vec![],
            building: None,
            ponds: 0,
            wetlands: 0,
            molten: false,
            foggy: false,
            frozen: false,
            airless: false,
            scattered: Vec::new(),
            shore: Vec::new(),
            spots: 0,
            good_times: false,
            scenery: false,
            ground: Default::default(),
            bare_peaks: false,
            facilities: false,
            americas: false,
            events: vec![def(moose)],
        });
        crate::data::install(d);
        let there = year(Some(31), false);
        let (elsewhere, off) = (year(None, false), year(Some(31), true));
        // a game saved in the middle of it and loaded again goes on just as the one that was not (so do two friends' in a club)
        let same = {
            let (mut c, mut club) = crate::golfer::tests::test_course();
            let mut rng = crate::land::ExeRng { state: 12345 };
            club.new_game(&mut rng);
            club.world = Some(31);
            let mut tick = 0;
            while club.happenings.now.as_ref().is_none_or(|n| n.age(tick) < 300) {
                tick += 1;
                club.tick(&mut c, &mut rng, tick);
            }
            let copy = |v: &Club| serde_json::from_str::<Club>(&serde_json::to_string(v).unwrap()).unwrap();
            let (mut c2, mut club2, mut rng2) = (c.clone(), copy(&club), crate::land::ExeRng { state: rng.state });
            (club2.roster, club2.world) = (club.roster.clone(), club.world);
            for t in tick + 1..tick + 3000 {
                club.tick(&mut c, &mut rng, t);
                club2.tick(&mut c2, &mut rng2, t);
            }
            (
                club.happenings.now.is_none(),
                rng.state == rng2.state,
                serde_json::to_string(&club.g).unwrap() == serde_json::to_string(&club2.g).unwrap(),
            )
        };
        // one that runs on into the next year until after that year's own would start: the two do not come in a row
        let late = {
            let (mut c, mut club) = crate::golfer::tests::test_course();
            let mut rng = crate::land::ExeRng { state: 12345 };
            club.new_game(&mut rng);
            club.world = Some(31);
            let at = club.happening_of_year(2).unwrap().1;
            club.tick = 8192 - 200;
            assert!(club.happen(&c, 0));
            club.happenings.year = 1;
            let over = 8192 + at + 50;
            club.happenings.now.as_mut().unwrap().ticks = over - club.tick;
            club.tick = over;
            club.happenings_tick(&mut c, &mut rng);
            let ended = club.happenings.now.is_none();
            club.tick += 1;
            club.happenings_tick(&mut c, &mut rng);
            (ended, club.happenings.now.is_none(), club.happenings.year)
        };
        crate::data::reset();
        assert_eq!(same, (true, true, true));
        assert_eq!(late, (true, true, 2));
        assert_eq!(there.0.len(), 2, "{:?}", there.0);
        assert!((2 * 1024..4 * 1024).contains(&there.0[0].0) && there.0[1].0 >= there.0[0].0 + 600, "{:?}", there.0);
        assert!(there.1.iter().any(|s| s.contains("What a hat")), "{:?}", there.1.first());
        assert!(elsewhere.0.is_empty() && elsewhere.1.is_empty() && off.0.is_empty());
        assert!(!serde_json::to_string(&elsewhere.2).unwrap().contains("happenings"));
        assert!(serde_json::to_string(&there.2).unwrap().contains("happenings"));
    }

    /// The worlds, where they are beside the source: every event is a good one, with its pictures and sounds there.
    #[test]
    fn the_worlds_events_are_whole() {
        let worlds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds");
        let Ok(dirs) = std::fs::read_dir(&worlds) else { return };
        #[derive(Deserialize)]
        struct File {
            property: Vec<crate::data::PropertyDef>,
        }
        for dir in dirs.flatten().map(|d| d.path()).filter(|d| d.is_dir()) {
            let file: File = toml::from_str(&std::fs::read_to_string(dir.join("data/properties.toml")).unwrap()).unwrap();
            for d in file.property.iter().flat_map(|p| &p.event) {
                d.check().unwrap();
                let art =
                    d.herd.iter().map(|h| &h.sprite).chain(d.flight.iter().map(|f| &f.sprite)).chain(d.stand.iter().map(|s| &s.sprite));
                for s in art.chain(d.fall.iter().flat_map(|f| [Some(&f.sprite), f.lands.as_ref()].into_iter().flatten())) {
                    assert!(dir.join(format!("gfx/Flics/{s}.json")).exists(), "{}: {s}", dir.display());
                }
                for s in d.sound.iter().chain(d.fall.iter().filter_map(|f| f.sound.as_ref())) {
                    assert!(dir.join(format!("sfx/Sounds/{}.ogg", s.trim_end_matches(".wav"))).exists(), "{}: {s}", dir.display());
                }
            }
        }
    }
}
