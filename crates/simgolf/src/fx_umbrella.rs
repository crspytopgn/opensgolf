//! Enhanced graphics' umbrellas (docs/ENHANCED.md, "Umbrellas in the rain"; the port's own): golfers walking or waiting in
//! the rain hold an umbrella. Drawing only: which clip plays, moods and play stay as they are.
//!
//! No art is edited or shipped. The umbrella is worked out as a shape (a shallow dome of eight panels on a shaft) seen from
//! the original's camera, and painted at the art's own pixels into a copy of the walking clip's frames, in palette entries
//! the clips do not use. The copy is a sprite like any other, so its cast shadow, its reflection, the lamps' light, the
//! mist and the pixel-art scaler all follow without knowing about it.
//!
//! The golfers' right hand carries the club; the left one is free. In the art that arm hangs and swings, so in the copy it is
//! painted out ([`without_arm`]: the hand has palette entries of its own, the glove) and drawn bent, the hand round the
//! shaft in front of the left shoulder. Hand, shaft and canopy are one stiff piece in space ([`Carry`]), on
//! that side of the head: it rises and falls with the chest and sways with each step.
use crate::app::{App, GlSprite};
use sg_core::bodies::Outfit;
use sg_core::sprites::{Frame, Kind, Sprite};
use std::collections::HashMap;
use std::sync::Arc;

/// The clips an umbrella is held in (bases of `app::GOLFER_CLIPS`): walking, walking tired, and standing.
const HELD_IN: [i32; 3] = [0x00, 0xd2, 0x0a];
/// The clip a golfer who stands about plays every ten seconds or so, both arms moving. With an umbrella up they stand on
/// instead: put down for it, the umbrella was gone for a second and came back, again and again.
const FIDGET: i32 = 0x14;
/// How far open the umbrella is in each picture made of a clip: going up, half way and open.
const OPEN: [f32; 3] = [0.3, 0.7, 1.0];

/// The palette entries the umbrella is painted in: the two colours of its panels, light to dark, its shaft and its handle.
const PANEL: [u8; 2] = [0xe8, 0xee];
const SHADES: u8 = 6;
const SHAFT: u8 = 0xf4;
const HANDLE: u8 = 0xf5;
/// The key colour.
const CLEAR: u8 = 255;

/// The camera's height over the ground: how much of a height, and of a depth along the ground, shows up the screen.
const UP: f32 = 0.766;
const AWAY: f32 = 0.643;
/// The umbrella against the golfer, whose picture is one high: how wide it reaches from its middle, how high its dome
/// stands.
const REACH: f32 = 0.44;
const DOME: f32 = 0.18;

/// The panels' colours, two for each umbrella.
const COLOURS: [[[u8; 3]; 2]; 8] = [
    [[198, 44, 40], [240, 238, 230]],
    [[38, 66, 140], [240, 238, 230]],
    [[28, 110, 66], [240, 238, 230]],
    [[40, 56, 104], [206, 58, 48]],
    [[236, 186, 44], [44, 74, 138]],
    [[52, 134, 190], [240, 238, 230]],
    [[116, 40, 70], [226, 206, 166]],
    [[52, 56, 62], [214, 216, 218]],
];

/// How a golfer's umbrella stands: the picture of `OPEN` it shows (none: put away), as of a game tick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    shown: Option<usize>,
    tick: u32,
}

/// The umbrellas on the course (App::fx).
#[derive(Default)]
pub struct Umbrellas {
    /// By golfer slot. None while there is no rain.
    held: Option<HashMap<usize, Held>>,
    /// The copies made of a clip (its sprite) for each picture of `OPEN`: their sprites, None where none can be made.
    made: HashMap<(usize, usize), Option<usize>>,
    /// Those sprites, whose palettes take an umbrella's colours, and the clip each is a copy of.
    copies: HashMap<usize, usize>,
}

/// The umbrella's colours put into a golfer's palette. Each outfit goes with one umbrella, so a golfer keeps theirs.
fn paint(pal: &mut [u8; 768], o: &Outfit) {
    let words = [o.female as u32, o.shirt as u32, o.pants as u32, o.skin as u32, o.hat as u32, o.hair as u32];
    let pick = COLOURS[crate::fx_light::hash_of(&words) as usize % COLOURS.len()];
    let mut set = |i: u8, c: [f32; 3]| {
        let k = i as usize * 3;
        pal[k..k + 3].copy_from_slice(&c.map(|v| v.round().clamp(0.0, 255.0) as u8));
    };
    for (first, c) in PANEL.into_iter().zip(pick) {
        for s in 0..SHADES {
            let light = 1.16 - 0.62 * s as f32 / (SHADES - 1) as f32;
            set(first + s, c.map(|v| v as f32 * light));
        }
    }
    set(SHAFT, [96.0, 92.0, 88.0]);
    set(HANDLE, [58.0, 42.0, 30.0]);
}

/// The way a golfer in `view` faces on the ground: across the screen to the right, and away from the viewer.
fn facing(view: i32) -> (f32, f32) {
    let (s, c) = ((view - 3) as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
    (c, s)
}

/// A place round the golfer: across the screen to the right, away from the viewer along the ground, and up.
type Place = [f32; 3];

fn dot(a: Place, b: Place) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Place, b: Place) -> Place {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` and `k` times `b`.
fn along(a: Place, b: Place, k: f32) -> Place {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

fn unit(a: Place) -> Place {
    along([0.0; 3], a, 1.0 / dot(a, a).sqrt().max(1e-6))
}

/// Where a place is in the picture: across, and up.
fn seen(p: Place) -> (f32, f32) {
    (p[0], UP * p[2] + AWAY * p[1])
}

/// How an umbrella is carried in a clip. The lean is to the front and the sway is what each step adds, in degrees: to and
/// fro with every step, and from side to side with every other as the weight goes from foot to foot.
#[derive(Clone, Copy)]
struct Carry {
    lean: f32,
    to_and_fro: f32,
    side: f32,
}

/// Walking, walking tired and standing, in the order of `HELD_IN`.
const CARRY: [Carry; 3] = [
    Carry { lean: -4.0, to_and_fro: 3.0, side: 4.0 },
    Carry { lean: 3.0, to_and_fro: 4.0, side: 6.0 },
    Carry { lean: -7.0, to_and_fro: 0.0, side: 1.5 },
];

/// The arm that holds it, from the middle of the chest, by the golfer's height: to the front, to the left and up.
const SHOULDER: Place = [0.0, 0.13, 0.08];
const ELBOW: Place = [-0.02, 0.19, -0.1];
const HAND: Place = [0.11, 0.17, 0.01];
/// The shaft from the hand to the middle of the rim, and the handle below the hand.
const SHAFT_LONG: f32 = 0.75;
const HANDLE_LONG: f32 = 0.07;

/// The entries of a golfer's shirt and skin, light to dark.
const SHIRT: std::ops::Range<u8> = 0..20;
const SKIN: std::ops::Range<u8> = 40..60;

/// A golfer's clip as the umbrella needs it: the middle of the chest in every frame (the picture's pixels) and how high
/// the golfer is.
struct Figure {
    chests: Vec<(f32, f32)>,
    tall: f32,
}

fn figure(s: &Sprite, club_from: u8) -> Option<Figure> {
    let (w, h, per) = (s.w as usize, s.h as usize, s.frames_per_view.max(1) as usize);
    let frames: Vec<&[u8]> = (0..s.frames.len()).map(|i| s.indexed(i)).collect::<Option<_>>()?;
    if s.views != 8 || frames.len() != 8 * per || frames.iter().any(|f| f.len() != w * h) {
        return None;
    }
    // (the club can be held higher than the head)
    let top = |f: &&[u8]| (0..h).find(|&r| f[r * w..(r + 1) * w].iter().any(|&i| i < club_from));
    let tops: Vec<usize> = frames.iter().map(top).collect::<Option<_>>()?;
    let tall = s.anchor_y as f32 - tops.iter().sum::<usize>() as f32 / tops.len() as f32;
    if tall < 8.0 {
        return None;
    }
    let shirt = |f: &&[u8]| {
        let (mut x, mut y, mut n) = (0, 0, 0);
        for (k, _) in f.iter().enumerate().filter(|(_, i)| SHIRT.contains(i)) {
            (x, y, n) = (x + k % w, y + k / w, n + 1);
        }
        (n > 3).then(|| (x as f32 / n as f32 + 0.5, y as f32 / n as f32 + 0.5))
    };
    let shirts: Vec<(f32, f32)> = frames.iter().map(shirt).collect::<Option<_>>()?;
    // evened out over the steps either side: a sleeve swinging into sight is not the chest moving
    let even = |i: usize| {
        let at = |d: usize| shirts[i / per * per + (i % per + d) % per];
        let near = [(0, 3.0), (1, 2.0), (2, 1.0), (per - 1, 2.0), (2 * per - 2, 1.0)].map(|(d, k)| (at(d), k / 9.0));
        near.iter().fold((0.0, 0.0), |a, (p, k)| (a.0 + p.0 * k, a.1 + p.1 * k))
    };
    Some(Figure { chests: (0..frames.len()).map(even).collect(), tall })
}

/// Takes the hanging left arm out of a frame: the glove and the bare arm above it. Where the body is behind it, its own
/// colours either side close over the place.
fn without_arm(idx: &mut [u8], w: usize, tall: f32, glove: std::ops::Range<u8>, chest: (f32, f32)) {
    let mut arm: Vec<usize> = (0..idx.len()).filter(|&k| glove.contains(&idx[k])).collect();
    let Some(&low) = arm.last() else { return };
    // (upwards only: the skin below or level with the hand is a leg's, and above the shoulder the neck's)
    let top = (chest.1 - 0.06 * tall).max(0.0) as usize;
    let mut k = 0;
    while k < arm.len() {
        let (x, y) = (arm[k] % w, arm[k] / w);
        k += 1;
        for (nx, ny) in
            [(x, y.wrapping_sub(1)), (x.wrapping_sub(1), y.wrapping_sub(1)), (x + 1, y.wrapping_sub(1)), (x.wrapping_sub(1), y), (x + 1, y)]
        {
            let n = ny.wrapping_mul(w).wrapping_add(nx);
            if nx < w && ny < low / w && ny >= top && n < idx.len() && SKIN.contains(&idx[n]) && !arm.contains(&n) {
                arm.push(n);
            }
        }
    }
    let was = idx.to_vec();
    for &k in &arm {
        let row = k / w * w;
        // (the shirt's and the trousers' entries, with no gap on the way to them)
        let body = |n: &usize| was[*n] < SKIN.start;
        let left = (row..k).rev().take_while(|&n| was[n] != CLEAR).find(body);
        let right = (k + 1..row + w).take_while(|&n| was[n] != CLEAR).find(body);
        idx[k] = match (left, right) {
            (Some(l), Some(r)) => was[if k - l <= r - k { l } else { r }],
            _ => CLEAR,
        };
    }
    // a pixel of the arm left by itself goes too
    let was = idx.to_vec();
    for k in (0..was.len()).filter(|&k| was[k] < glove.end) {
        let (x, y) = (k % w, k / w);
        let near =
            (y.saturating_sub(1)..(y + 2).min(was.len() / w)).flat_map(|b| (x.saturating_sub(1)..(x + 2).min(w)).map(move |a| b * w + a));
        if near.filter(|&n| was[n] != CLEAR).count() < 2 {
            idx[k] = CLEAR;
        }
    }
}

/// An open umbrella about its axis: which way it points, which way it is turned, its reach and its dome's height.
struct Canopy {
    axis: Place,
    turned: [Place; 2],
    reach: f32,
    dome: f32,
}

impl Canopy {
    fn new(axis: Place, front: Place, reach: f32, dome: f32) -> Canopy {
        let e = unit(along(front, axis, -dot(front, axis)));
        Canopy { axis, turned: [e, cross(axis, e)], reach, dome }
    }

    /// The panel and shade seen at (x, y up) from the middle of the rim, None beside it.
    fn at(&self, x: f32, y: f32) -> Option<u8> {
        // the line of sight through (x, y): from = the point on the screen's plane, on towards the viewer
        let from = [x, AWAY * y, UP * y];
        let on = [0.0, -UP, AWAY];
        let line = |e: Place| (dot(from, e), dot(on, e));
        let (h, (u, v)) = (line(self.axis), (line(self.turned[0]), line(self.turned[1])));
        // it meets the dome, height = dome * (1 - (d / reach)^2) over the rim, at two places at most
        let bow = self.dome / (self.reach * self.reach);
        let a = bow * (u.1 * u.1 + v.1 * v.1);
        let b = h.1 + 2.0 * bow * (u.0 * u.1 + v.0 * v.1);
        let c = h.0 - self.dome + bow * (u.0 * u.0 + v.0 * v.0);
        let root = b * b - 4.0 * a * c;
        if root < 0.0 {
            return None;
        }
        let meets = if a < 1e-6 { [-c / b, -c / b] } else { [(-b + root.sqrt()) / (2.0 * a), (-b - root.sqrt()) / (2.0 * a)] };
        // the nearer one is its top; past the rim there, the other is its inside
        meets.into_iter().enumerate().find_map(|(inside, t)| {
            let (u, v) = (u.0 + u.1 * t, v.0 + v.1 * t);
            let d = u.hypot(v);
            let panel = v.atan2(u) / std::f32::consts::FRAC_PI_4 + 0.5;
            // the rim is drawn in between the ribs' tips
            let mid = (panel - panel.floor() - 0.5).abs() * 2.0;
            if d > self.reach * (0.92 + 0.08 * mid * mid) {
                return None;
            }
            // lit from the left front and above, as the art is
            let slope = 2.0 * bow;
            let n = unit(along(along(self.axis, self.turned[0], slope * u), self.turned[1], slope * v));
            let light = dot(n, [-0.55, -0.35, 0.76]);
            // the ribs a shade darker, and the inside in shadow
            let seam = if mid > 0.84 && d > 0.25 * self.reach { 0.12 } else { 0.0 };
            let shade = ((1.02 - light) * 1.35 + seam + 0.5 * inside as f32).clamp(0.0, 0.999) * SHADES as f32;
            Some(PANEL[(panel.floor() as i32).rem_euclid(2) as usize] + shade as u8)
        })
    }
}

/// A golfer's clip with an umbrella `open` this far in the left hand, or None for a clip it cannot be read from.
fn with_umbrella(s: &Sprite, female: bool, carry: Carry, open: f32) -> Option<Sprite> {
    // the left hand's entries, and those of the club and the shoes after them
    let glove = if female { 90..97 } else { 80..87 };
    let Figure { chests, tall } = figure(s, glove.end)?;
    // folded, it is narrower and stands taller
    let reach = REACH * tall * open;
    let dome = DOME * tall * (1.0 + 1.6 * (1.0 - open));
    let (w, h, per) = (s.w as usize, s.h as usize, s.frames_per_view.max(1) as usize);
    // each frame's umbrella: its hand and the middle of its rim from the chest, and the canopy on its axis. It is one stiff
    // piece: the canopy goes where the hand and the lean of the shaft put it
    let place = |v: usize, p: Place| {
        let (fx, fy) = facing(v as i32);
        [tall * (p[0] * fx - p[1] * fy), tall * (p[0] * fy + p[1] * fx), tall * p[2]]
    };
    let held: Vec<(Place, Place, Canopy)> = (0..s.frames.len())
        .map(|i| {
            let v = i / per;
            let step = (i % per) as f32 / per as f32 * std::f32::consts::TAU;
            let front = (carry.lean + carry.to_and_fro * (2.0 * step).sin()).to_radians().tan();
            // (a little to the right too: it is up beside the head, and its near half is over it)
            let left = (-2.0 + carry.side * step.sin()).to_radians().tan();
            let axis = unit(place(v, [front, left, 1.0]));
            let hand = place(v, HAND);
            let ahead = place(v, [1.0, 0.0, 0.0]);
            (hand, along(hand, axis, SHAFT_LONG * tall), Canopy::new(axis, ahead, reach, dome))
        })
        .collect();
    // the pictures grow by what reaches out of them
    let rim = |i: usize| {
        let (x, up) = seen(held[i].1);
        (chests[i].0 + x, chests[i].1 - up)
    };
    let out_by = |f: &dyn Fn((f32, f32)) -> f32| (0..held.len()).map(|i| f(rim(i))).fold(0.0, f32::max).ceil() as usize + 1;
    let before = out_by(&|p| reach - p.0);
    let after = out_by(&|p| p.0 + reach - w as f32);
    let over = out_by(&|p| (reach.max(dome) + 2.0) - p.1);
    let (nw, nh) = (w + before + after, h + over);
    let mut out =
        Sprite { w: nw as u32, h: nh as u32, anchor_x: s.anchor_x + before as i32, anchor_y: s.anchor_y + over as i32, ..s.clone() };
    for (i, f) in out.frames.iter_mut().enumerate() {
        let Frame::Indexed { idx, pal, kind: Kind::Person, .. } = f else { return None };
        let v = i / per;
        without_arm(idx, w, tall, glove.clone(), chests[i]);
        let mut to = vec![CLEAR; nw * nh];
        for y in 0..h {
            to[(y + over) * nw + before..(y + over) * nw + before + w].copy_from_slice(&idx[y * w..(y + 1) * w]);
        }
        let chest = (chests[i].0 + before as f32, chests[i].1 + over as f32);
        let (hand, rim, canopy) = &held[i];
        let mut put = |x: f32, y: f32, c: u8, under: bool| {
            if x >= 0.0 && y >= 0.0 && (x as usize) < nw && (y as usize) < nh {
                let at = &mut to[y as usize * nw + x as usize];
                if !under || *at == CLEAR {
                    *at = c;
                }
            }
        };
        // a line between two places, `wide` pixels across
        let mut line = |a: Place, b: Place, wide: usize, c: u8, under: bool| {
            let (a, b) = (seen(a), seen(b));
            let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * 1.5).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let (x, y) = (chest.0 + a.0 + (b.0 - a.0) * t, chest.1 - a.1 - (b.1 - a.1) * t);
                for d in 0..wide {
                    put(x + d as f32 - 0.5 * (wide - 1) as f32, y, c, under);
                }
            }
        };
        // what is further away than the middle of the body goes behind it
        let far = |a: Place, b: Place| a[1] + b[1] > 0.0;
        let (shoulder, elbow) = (place(v, SHOULDER), place(v, ELBOW));
        // the side of the arm turned to the light is the lighter
        let shade = |range: std::ops::Range<u8>, lit: bool| range.start + (range.len() * if lit { 7 } else { 13 } / 20) as u8;
        let lit = shoulder[0] < 0.0;
        let thick = if tall > 26.0 { 2 } else { 1 };
        let tip = along(*rim, canopy.axis, dome + 1.0);
        let shaft = |line: &mut dyn FnMut(Place, Place, usize, u8, bool)| {
            line(*hand, tip, 1, SHAFT, far(*hand, *hand));
            line(along(*hand, canopy.axis, -HANDLE_LONG * tall), *hand, 1, HANDLE, far(*hand, *hand));
        };
        let arm = |line: &mut dyn FnMut(Place, Place, usize, u8, bool)| {
            line(shoulder, elbow, thick, shade(SHIRT, lit), far(shoulder, elbow));
            line(elbow, *hand, thick, shade(SKIN, lit), far(elbow, *hand));
            line(*hand, *hand, 2, glove.start + 3, far(*hand, *hand));
        };
        // (behind the body only what is still clear is painted, so there the nearer comes first)
        if far(*hand, *hand) {
            arm(&mut line);
            shaft(&mut line);
        } else {
            shaft(&mut line);
            arm(&mut line);
        }
        let middle = seen(*rim);
        // (nothing of it is further from the middle than this)
        let far = reach.max(dome) + 1.0;
        let span = |mid: f32, n: usize| (mid - far).max(0.0) as usize..((mid + far).max(0.0) as usize + 1).min(n);
        for y in span(chest.1 - middle.1, nh) {
            for x in span(chest.0 + middle.0, nw) {
                let (dx, dy) = (x as f32 + 0.5 - chest.0 - middle.0, chest.1 - middle.1 - (y as f32 + 0.5));
                if let Some(c) = canopy.at(dx, dy) {
                    put(x as f32, y as f32, c, false);
                }
            }
        }
        let point = seen(tip);
        put(chest.0 + point.0, chest.1 - point.1, SHAFT, false);
        let mut p = **pal;
        paint(&mut p, &Outfit::default());
        *f = Frame::Indexed { w: nw as u32, h: nh as u32, idx: to, pal: Arc::new(p), kind: Kind::Person };
    }
    Some(out)
}

/// For golfer clip `id`: the clip an umbrella is held in, the golfer's body and how it is carried; None for the clips it is
/// put down for.
fn held_in(id: i32) -> Option<(i32, i32, Carry)> {
    let id = if (0..9).contains(&(id - FIDGET)) { id - FIDGET + HELD_IN[2] } else { id };
    HELD_IN.into_iter().zip(CARRY).map(|(b, c)| (id, id - b, c)).find(|(_, look, _)| (0..9).contains(look))
}

/// The next picture of an umbrella going up or being put away, a step for each tick gone by.
fn step(from: Option<usize>, up: bool, ticks: u32) -> Option<usize> {
    let now = from.map_or(0, |k| k + 1) as i64;
    let next = if up { now + ticks as i64 } else { now - ticks as i64 }.clamp(0, OPEN.len() as i64);
    (next > 0).then(|| next as usize - 1)
}

impl Umbrellas {
    /// The copies made, each with the clip it was made from (their sprites).
    pub(crate) fn copies(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.copies.iter().map(|(&copy, &body)| (copy, body))
    }
}

impl App {
    /// The colours of an umbrella for sprite `si`, when it holds one.
    pub(crate) fn fx_umbrella_colours(&self, si: usize, pal: [u8; 768], o: &Outfit) -> [u8; 768] {
        let mut pal = pal;
        if self.fx.umbrellas.copies.contains_key(&si) {
            paint(&mut pal, o);
        }
        pal
    }

    /// The copy of golfer clip `body` with an umbrella opened as picture `k` of `OPEN`, made on first use.
    fn umbrella_clip(&mut self, body: usize, female: bool, carry: Carry, k: usize) -> Option<usize> {
        if let Some(&made) = self.fx.umbrellas.made.get(&(body, k)) {
            return made;
        }
        // (golfers drawn from a content pack's sheet keep the sheet's pictures)
        let made = if self.pack_art.contains_key(&body) { None } else { with_umbrella(&self.sprites[body].s, female, carry, OPEN[k]) };
        let si = made.map(|s| {
            let n = s.frames.len();
            self.sprites.push(GlSprite { s, tex: vec![None; n], world: false });
            self.sprites.len() - 1
        });
        self.fx.umbrellas.copies.extend(si.map(|si| (si, body)));
        self.fx.umbrellas.made.insert((body, k), si);
        si
    }

    /// Puts umbrellas in the hands of the golfers walking and waiting in the rain (after `update_props` has placed them).
    pub(crate) fn fx_umbrellas_up(&mut self) {
        // (the walk camera has golfers of its own)
        if !crate::fx::active() || !crate::fx::settings().umbrellas || self.ear.is_some() {
            self.fx.umbrellas.held = None;
            return;
        }
        let rain = self.fx.atmos.rain;
        // a rainy course just loaded finds them up (rain that starts comes on slowly, from less than anyone minds)
        let first = self.fx.umbrellas.held.is_none();
        let mut held = self.fx.umbrellas.held.take().unwrap_or_default();
        if rain <= 0.0 && held.is_empty() {
            return;
        }
        let tick = self.game_tick;
        for pi in 0..self.props.len() {
            let Some(gi) = self.props[pi].golfer else { continue };
            let (id, _) = self.club.drawn[gi];
            let hold = held_in(id).filter(|_| !self.props[pi].hidden);
            let (body, shadow) = match hold {
                Some((clip, ..)) if clip != id => self.golfer_clip(clip),
                _ => (self.props[pi].body, self.props[pi].shadow),
            };
            let (Some(body), Some((_, look, carry))) = (body, hold) else {
                // both hands on the club, or off the course: it is put down
                held.remove(&gi);
                continue;
            };
            let was = held.get(&gi).copied().unwrap_or(Held { shown: None, tick });
            // each has their own idea of when it rains enough, and keeps it up a little longer than that
            let patience = 0.06 + 0.2 * (crate::fx_light::hash_of(&[self.club.g[gi].roster as u32, 0x756d_6272]) % 100) as f32 / 100.0;
            let up = rain > if was.shown.is_some() { 0.6 * patience } else { patience };
            let shown = if first && up { Some(OPEN.len() - 1) } else { step(was.shown, up, tick.wrapping_sub(was.tick).min(8)) };
            held.insert(gi, Held { shown, tick });
            if shown.is_none() && !up {
                held.remove(&gi);
            }
            if let Some(si) = shown.and_then(|k| self.umbrella_clip(body, look >= WOMEN_FROM, carry, k)) {
                let frames = self.sprites[si].s.frames_per_view.max(1);
                let p = &mut self.props[pi];
                (p.body, p.shadow, p.frame) = (Some(si), shadow, p.frame % frames);
            }
        }
        self.fx.umbrellas.held = Some(held);
    }
}

/// The first of the women among `app::GOLFER_BODIES`.
const WOMEN_FROM: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    /// A walking clip of 8 views of two frames: a plain figure 24 high whose bare left arm hangs at its side, the hand in a glove.
    fn walker() -> Sprite {
        let (w, h, foot) = (24usize, 28usize, 26usize);
        let frames = (0..16)
            .map(|i| {
                let (fx, fy) = facing(i / 2);
                let mut idx = vec![CLEAR; w * h];
                for y in 2..foot {
                    idx[y * w + 10..y * w + 14].fill(match y {
                        0..6 => 65,
                        6..16 => 5,
                        _ => 25,
                    });
                }
                // on the far side of the body the hand is out of sight
                if fx < 0.5 {
                    let x = (12.0 - 5.0 * fy).round() as usize;
                    for y in 11..14 {
                        idx[y * w + x - 1..y * w + x + 1].fill(45);
                    }
                    idx[14 * w + x - 1..14 * w + x + 1].fill(83);
                }
                Frame::Indexed { w: w as u32, h: h as u32, idx, pal: Arc::new([0; 768]), kind: Kind::Person }
            })
            .collect();
        Sprite { views: 8, frames_per_view: 2, anchor_x: 12, anchor_y: foot as i32, w: w as u32, h: h as u32, frames, ..Default::default() }
    }

    #[test]
    fn a_golfer_faces_as_the_art_does() {
        // view 3 walks to the screen's right, 5 up it and away, 7 to its left, 1 down it
        for (view, to) in [(3, (1.0, 0.0)), (5, (0.0, 1.0)), (7, (-1.0, 0.0)), (1, (0.0, -1.0))] {
            let f = facing(view);
            assert!((f.0 - to.0 as f32).abs() < 1e-5 && (f.1 - to.1 as f32).abs() < 1e-5, "view {view}: {f:?}");
        }
    }

    /// Where the pixels of `entries` are in frame `i` of the umbrella's picture, from the golfer's feet (across, up).
    fn middle_of(u: &Sprite, i: usize, entries: std::ops::Range<u8>) -> Option<(f32, f32)> {
        let w = u.w as usize;
        let at: Vec<usize> = (0..u.indexed(i)?.len()).filter(|&k| entries.contains(&u.indexed(i).unwrap()[k])).collect();
        let mean = |f: &dyn Fn(usize) -> usize| at.iter().map(|&k| f(k) as f32).sum::<f32>() / at.len() as f32 + 0.5;
        (!at.is_empty()).then(|| (mean(&|k| k % w) - u.anchor_x as f32, u.anchor_y as f32 - mean(&|k| k / w)))
    }

    #[test]
    fn the_hand_is_at_the_shoulder_and_the_umbrella_over_the_head() {
        let u = with_umbrella(&walker(), false, CARRY[0], 1.0).unwrap();
        for i in 0..16 {
            let (view, (fx, fy)) = (i / 2, facing(i as i32 / 2));
            let (x, up) = middle_of(&u, i, PANEL[0]..SHAFT).unwrap();
            assert!(x.abs() < 5.0 && up > 20.0, "view {view}: {x} {up}");
            // facing the viewer the hand shows, held chest high (never low, where it hung); facing away the body hides it
            let hand = middle_of(&u, i, 80..87);
            if fy < -0.5 {
                let (x, up) = hand.unwrap();
                assert!((8.0..18.0).contains(&up) && x * fx >= -1.0 && x.abs() < 6.0, "view {view}: {x} {up}");
            }
            if fy > 0.9 {
                assert!(hand.is_none(), "view {view}: {hand:?}");
            }
        }
    }

    #[test]
    fn the_hanging_arm_is_painted_out() {
        let (w, s) = (24, walker());
        for i in 0..16 {
            let was = s.indexed(i).unwrap();
            let mut idx = was.to_vec();
            without_arm(&mut idx, w, 24.0, 80..87, (12.0, 10.0));
            for (k, (&a, &b)) in was.iter().zip(&idx).enumerate() {
                // over the body its own colour closes the place, beside it nothing is left; all else is as it was
                let want = match a {
                    80..87 | 40..60 if (10..14).contains(&(k % w)) => 5,
                    80..87 | 40..60 => CLEAR,
                    _ => a,
                };
                assert_eq!(b, want, "frame {i} at {}, {}", k % w, k / w);
            }
        }
    }

    #[test]
    fn no_umbrella_is_cut_off_at_the_edges() {
        for (carry, open) in CARRY.into_iter().flat_map(|c| OPEN.map(|o| (c, o))) {
            let u = with_umbrella(&walker(), false, carry, open).unwrap();
            assert_eq!((u.views, u.frames_per_view, u.frames.len()), (8, 2, 16));
            let w = u.w as usize;
            for i in 0..16 {
                let b = u.indexed(i).unwrap();
                assert_eq!(b.len(), w * u.h as usize);
                let panel = |c: u8| (PANEL[0]..SHAFT).contains(&c);
                assert!(b.iter().any(|&c| panel(c)));
                assert!(!b[..w].iter().any(|&c| panel(c)));
                assert!(b.chunks(w).all(|r| !panel(r[0]) && !panel(r[w - 1])));
            }
        }
    }

    #[test]
    fn a_tilted_canopy_shows_its_side() {
        let seen_of = |lean: f32| {
            let axis = unit([0.0, lean, 1.0]);
            let c = Canopy::new(axis, [1.0, 0.0, 0.0], 10.0, 4.0);
            (-15..15).flat_map(|y| (-15..15).map(move |x| (x, y))).filter(|&(x, y)| c.at(x as f32, y as f32).is_some()).count()
        };
        // tipped towards the viewer more of its top shows, tipped away less
        assert!(seen_of(-0.3) > seen_of(0.0) && seen_of(0.0) > seen_of(0.3));
    }

    #[test]
    fn the_arm_is_drawn_in_its_own_shades() {
        let u = with_umbrella(&walker(), false, CARRY[0], 1.0).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..16 {
            seen.extend(u.indexed(i).unwrap().iter().copied().filter(|c| !(PANEL[0]..=HANDLE).contains(c)));
        }
        // the figure's own (shirt 5, trousers 25, head 65), and the arm's: sleeve, skin and glove, lit and not
        assert!(seen.iter().all(|c| [5, 25, 65, CLEAR, 7, 13, 47, 53, 83].contains(c)), "{seen:?}");
        assert!(seen.contains(&47) && seen.contains(&53), "{seen:?}");
    }

    #[test]
    fn it_stays_up_for_a_fidget_and_goes_down_for_a_shot() {
        // a fidget (0x14) is stood through (0x0a), by the same golfer
        assert!(held_in(0x14 + 6).is_some_and(|(clip, look, _)| clip == 0x0a + 6 && look == 6));
        assert!([0x00, 0xd2, 0x0a].into_iter().all(|b| held_in(b + 3).is_some_and(|(clip, look, _)| clip == b + 3 && look == 3)));
        // a swing, a putt, sitting, the address and the buggy
        assert!([0x28, 0x5a, 0x3c, 0x78, 0xe6].into_iter().all(|b| held_in(b + 3).is_none()));
    }

    #[test]
    fn other_pictures_are_left_alone() {
        // a sheet without palette entries, a clip of four views, and one with nobody in it
        let plain = Frame::Rgba(sg_core::assets::Rgba::new(24, 28));
        assert!(with_umbrella(&Sprite { frames: vec![plain; 16], ..walker() }, false, CARRY[0], 1.0).is_none());
        assert!(with_umbrella(&Sprite { views: 4, ..walker() }, false, CARRY[0], 1.0).is_none());
        let mut s = walker();
        for f in &mut s.frames {
            if let Frame::Indexed { idx, .. } = f {
                idx.fill(CLEAR);
            }
        }
        assert!(with_umbrella(&s, false, CARRY[0], 1.0).is_none());
    }

    #[test]
    fn it_goes_up_and_down_a_picture_a_tick() {
        assert_eq!(step(None, true, 0), None);
        assert_eq!(step(None, true, 1), Some(0));
        assert_eq!(step(Some(0), true, 1), Some(1));
        assert_eq!(step(Some(1), true, 5), Some(2));
        assert_eq!(step(Some(2), false, 1), Some(1));
        assert_eq!(step(Some(0), false, 1), None);
    }

    #[test]
    fn a_golfer_keeps_their_umbrella() {
        let pal = |shirt| {
            let mut p = [7u8; 768];
            paint(&mut p, &Outfit { shirt, ..Default::default() });
            p
        };
        assert_eq!(pal(3), pal(3));
        // (only the umbrella's own entries are touched)
        assert!(pal(3)[..PANEL[0] as usize * 3].iter().all(|&v| v == 7) && pal(3)[(HANDLE as usize + 1) * 3..].iter().all(|&v| v == 7));
        let kinds: std::collections::HashSet<[u8; 768]> = (0..10).map(pal).collect();
        assert!(kinds.len() > 3);
    }
}
