//! Enhanced graphics' umbrellas (docs/ENHANCED.md, "Umbrellas in the rain"; the port's own): golfers walking or waiting in
//! the rain hold an umbrella. Drawing only: which clip plays, moods and play stay as they are.
//!
//! No art is edited or shipped. The umbrella is worked out as a shape (a shallow dome of eight panels on a shaft) seen from
//! the original's camera, and painted at the art's own pixels into a copy of the walking clip's frames, in palette entries
//! the clips do not use. The copy is a sprite like any other, so its cast shadow, its reflection, the lamps' light, the
//! mist and the pixel-art scaler all follow without knowing about it.
//!
//! The golfers' right hand carries the club; the left one is free, and it has palette entries of its own (the glove), so
//! where it is in each frame is read from the picture ([`Hold`]). The shaft rises from that hand past the shoulder.
use crate::app::{App, GlSprite};
use sg_core::bodies::Outfit;
use sg_core::sprites::{Frame, Kind, Sprite};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The clips an umbrella is held in (bases of `app::GOLFER_CLIPS`): walking, walking tired, and standing.
const HELD_IN: [i32; 3] = [0x00, 0xd2, 0x0a];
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
/// stands, and how far its near edge hangs below the top of the head.
const REACH: f32 = 0.44;
const DOME: f32 = 0.18;
const OVER: f32 = 0.06;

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
    /// Those sprites, whose palettes take an umbrella's colours.
    sprites: HashSet<usize>,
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

/// Where the umbrella is held in one frame, in the picture's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    /// The top of the head and its middle.
    head: (f32, f32),
    /// The left hand, and whether the shaft is drawn over the body (else behind it).
    hand: (f32, f32),
    near: bool,
}

/// The middle of the pixels of `rows` whose entry is one of `which`, and how many there are.
fn middle(idx: &[u8], w: usize, rows: std::ops::Range<usize>, which: impl Fn(u8) -> bool) -> (f32, f32, usize) {
    let (mut x, mut y, mut n) = (0, 0, 0);
    for r in rows {
        for (c, _) in idx[r * w..(r + 1) * w].iter().enumerate().filter(|(_, &i)| which(i)) {
            (x, y, n) = (x + c, y + r, n + 1);
        }
    }
    let k = n.max(1) as f32;
    (x as f32 / k + 0.5, y as f32 / k + 0.5, n)
}

/// Where the umbrella is held in every frame of a clip, and how high the golfer's picture is.
fn holds(s: &Sprite, female: bool) -> Option<(Vec<Hold>, f32)> {
    let (w, h, per) = (s.w as usize, s.h as usize, s.frames_per_view.max(1) as usize);
    let frames: Vec<&[u8]> = (0..s.frames.len()).map(|i| s.indexed(i)).collect::<Option<_>>()?;
    if s.views != 8 || frames.len() < 8 * per || frames.iter().any(|f| f.len() != w * h) {
        return None;
    }
    // the glove's entries, and those of the club and the shoes after them (the club can be held higher than the head)
    let glove = if female { 90..97 } else { 80..87 };
    let body = |i: u8| i < glove.end;
    let glove = |i: u8| glove.contains(&i);
    let heads: Vec<(f32, f32)> = frames
        .iter()
        .map(|f| {
            let top = (0..h).find(|&r| f[r * w..(r + 1) * w].iter().any(|&i| body(i)))?;
            Some((middle(f, w, top..(top + 5).min(h), body).0, top as f32))
        })
        .collect::<Option<_>>()?;
    let tall = heads.iter().map(|p| s.anchor_y as f32 - p.1).sum::<f32>() / heads.len() as f32;
    if tall < 8.0 {
        return None;
    }
    // the glove where it shows
    let seen: Vec<Option<(f32, f32)>> =
        frames.iter().map(|f| Some(middle(f, w, 0..h, glove)).filter(|m| m.2 >= 2).map(|m| (m.0, m.1))).collect();
    // where the hand is on the body, from every frame that shows it: how far to the front, to the left and up
    // (least squares over what is seen across the screen: up it a height and a depth look the same)
    let (mut ff, mut fl, mut ll, mut f, mut l, mut up, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, p) in seen.iter().enumerate() {
        let Some(p) = p else { continue };
        let (fx, fy) = facing((i / per) as i32);
        let across = p.0 - heads[i].0;
        (ff, fl, ll) = (ff + fx * fx, fl - fx * fy, ll + fy * fy);
        (f, l) = (f + across * fx, l - across * fy);
        up += s.anchor_y as f32 - p.1;
        n += 1.0;
    }
    let det: f32 = ff * ll - fl * fl;
    let (front, left, up) = if n >= 8.0 && det > 0.02 * n * n {
        ((f * ll - l * fl) / det, (l * ff - f * fl) / det, up / n)
    } else {
        (0.08 * tall, 0.2 * tall, 0.45 * tall)
    };
    let (front, left) = (front.clamp(-0.1 * tall, 0.3 * tall), left.clamp(0.1 * tall, 0.35 * tall));
    let hold = |i: usize| {
        let v = i / per;
        let (fx, fy) = facing(v as i32);
        let away = front * fy + left * fx;
        let guess = (heads[i].0 + front * fx - left * fy, s.anchor_y as f32 - up - AWAY * away);
        // a view that mostly shows the hand takes it from the picture, and from the frames either side where it is hidden
        let shows = seen[v * per..(v + 1) * per].iter().flatten().count() * 2 > per;
        let near = (0..per).flat_map(|d| [(i % per + d) % per, (i % per + per - d) % per]).find_map(|f| seen[v * per + f]);
        let hand = near.filter(|_| shows).unwrap_or(guess);
        // (seen from behind, a hand swung in front of the body is out of sight)
        let before = fy > 0.5 && (hand.0 - heads[i].0).abs() < 0.15 * tall;
        Hold { head: heads[i], hand, near: away <= 0.05 * tall && !before }
    };
    Some(((0..frames.len()).map(hold).collect(), tall))
}

/// The umbrella's panel and shade where it is seen at (x, y up), measured from the middle of its rim, None beside it.
/// `r` is its reach, `dome` its height and `turn` which way it is turned.
fn canopy(x: f32, y: f32, r: f32, dome: f32, turn: f32) -> Option<u8> {
    // the dome is z = dome * (1 - (d / r)^2) over the rim; the line of sight through (x, y) meets it where
    // y = AWAY * away + UP * z, the root nearer the viewer
    let (a, b) = (-UP * dome / (r * r), AWAY);
    let c = UP * dome * (1.0 - (x / r).powi(2)) - y;
    let root = b * b - 4.0 * a * c;
    if root < 0.0 {
        return None;
    }
    let away = (-b + root.sqrt()) / (2.0 * a);
    let d = x.hypot(away);
    let round = away.atan2(x) + turn;
    // the rim is drawn in between the ribs' tips
    let panel = round / std::f32::consts::FRAC_PI_4;
    let mid = (panel - panel.floor() - 0.5).abs() * 2.0;
    if d > r * (0.92 + 0.08 * mid * mid) {
        return None;
    }
    // lit from the left front and above, as the art is
    let slope = 2.0 * dome / (r * r);
    let n = [slope * x, slope * away, 1.0];
    let long = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
    let light = (-0.55 * n[0] - 0.35 * n[1] + 0.76 * n[2]) / long;
    // the ribs and the rim a shade darker
    let seam = if mid > 0.84 && d > 0.25 * r { 0.12 } else { 0.0 };
    let shade = ((1.02 - light) * 1.35 + seam).clamp(0.0, 0.999) * SHADES as f32;
    Some(PANEL[(panel.floor() as i32).rem_euclid(2) as usize] + shade as u8)
}

/// A golfer's clip with an umbrella `open` this far in the left hand, or None for a clip it cannot be read from.
fn with_umbrella(s: &Sprite, female: bool, open: f32) -> Option<Sprite> {
    let (holds, tall) = holds(s, female)?;
    // folded, it is narrower and stands taller
    let r = REACH * tall * open;
    let dome = DOME * tall * (1.0 + 1.6 * (1.0 - open));
    let near_edge = AWAY * REACH * tall;
    let (w, h, per) = (s.w as usize, s.h as usize, s.frames_per_view.max(1) as usize);
    // the middle of each frame's rim, on a whole pixel so that it does not shimmer: it keeps its place over a view's steps
    // but for the head's rise and fall
    let rims: Vec<(f32, f32)> = holds
        .iter()
        .enumerate()
        .map(|(i, hold)| {
            let view = &holds[i / per * per..((i / per + 1) * per).min(holds.len())];
            let across = view.iter().map(|h| h.head.0 * 0.75 + h.hand.0 * 0.25).sum::<f32>() / view.len() as f32;
            (across.floor() + 0.5, (hold.head.1 + OVER * tall - near_edge).floor() + 0.5)
        })
        .collect();
    // the pictures grow by what reaches out of them
    let out_by = |f: &dyn Fn(&(f32, f32)) -> f32| rims.iter().map(f).fold(0.0, f32::max).ceil() as usize + 1;
    let before = out_by(&|p| r - p.0);
    let after = out_by(&|p| p.0 + r - w as f32);
    let over = out_by(&|p| near_edge.max(UP * dome) + 2.0 - p.1);
    let (nw, nh) = (w + before + after, h + over);
    let mut out =
        Sprite { w: nw as u32, h: nh as u32, anchor_x: s.anchor_x + before as i32, anchor_y: s.anchor_y + over as i32, ..s.clone() };
    for (i, f) in out.frames.iter_mut().enumerate() {
        let Frame::Indexed { idx, pal, kind: Kind::Person, .. } = f else { return None };
        let hold = holds[i];
        let v = i / per;
        let rim = (rims[i].0 + before as f32, rims[i].1 + over as f32);
        let hand = (hold.hand.0 + before as f32, hold.hand.1 + over as f32);
        let mut to = vec![CLEAR; nw * nh];
        for y in 0..h {
            to[(y + over) * nw + before..(y + over) * nw + before + w].copy_from_slice(&idx[y * w..(y + 1) * w]);
        }
        let mut put = |x: f32, y: f32, c: u8, under: bool| {
            if x >= 0.0 && y >= 0.0 && (x as usize) < nw && (y as usize) < nh {
                let at = &mut to[y as usize * nw + x as usize];
                if !under || *at == CLEAR {
                    *at = c;
                }
            }
        };
        // the shaft from the hand to under the dome, and a little of the handle below it
        let from = (hand.1 + 2.0).floor();
        let to_y = rim.1.floor();
        let rows = (from - to_y).max(1.0) as usize;
        for k in 0..=rows {
            let y = from - k as f32;
            let t = ((hand.1 - y) / (hand.1 - rim.1).max(1.0)).clamp(-0.2, 1.0);
            let below = y > hand.1 - 1.0;
            put(hand.0 + (rim.0 - hand.0) * t, y, if below { HANDLE } else { SHAFT }, !hold.near);
        }
        let turn = -(v as f32) * std::f32::consts::FRAC_PI_4 + 0.3;
        for y in 0..nh {
            for x in 0..nw {
                let (dx, dy) = (x as f32 + 0.5 - rim.0, rim.1 - (y as f32 + 0.5));
                if let Some(c) = canopy(dx, dy, r, dome, turn) {
                    put(x as f32, y as f32, c, false);
                }
            }
        }
        // its point
        put(rim.0, rim.1 - UP * dome - 1.0, SHAFT, false);
        let mut p = **pal;
        paint(&mut p, &Outfit::default());
        *f = Frame::Indexed { w: nw as u32, h: nh as u32, idx: to, pal: Arc::new(p), kind: Kind::Person };
    }
    Some(out)
}

/// The next picture of an umbrella going up or being put away, a step for each tick gone by.
fn step(from: Option<usize>, up: bool, ticks: u32) -> Option<usize> {
    let now = from.map_or(0, |k| k + 1) as i64;
    let next = if up { now + ticks as i64 } else { now - ticks as i64 }.clamp(0, OPEN.len() as i64);
    (next > 0).then(|| next as usize - 1)
}

impl App {
    /// The colours of an umbrella for sprite `si`, when it holds one.
    pub(crate) fn fx_umbrella_colours(&self, si: usize, pal: [u8; 768], o: &Outfit) -> [u8; 768] {
        let mut pal = pal;
        if self.fx.umbrellas.sprites.contains(&si) {
            paint(&mut pal, o);
        }
        pal
    }

    /// The copy of golfer clip `body` with an umbrella opened as picture `k` of `OPEN`, made on first use.
    fn umbrella_clip(&mut self, body: usize, female: bool, k: usize) -> Option<usize> {
        if let Some(&made) = self.fx.umbrellas.made.get(&(body, k)) {
            return made;
        }
        // (golfers drawn from a content pack's sheet keep the sheet's pictures)
        let made = if self.pack_art.contains_key(&body) { None } else { with_umbrella(&self.sprites[body].s, female, OPEN[k]) };
        let si = made.map(|s| {
            let n = s.frames.len();
            self.sprites.push(GlSprite { s, tex: vec![None; n] });
            self.sprites.len() - 1
        });
        self.fx.umbrellas.sprites.extend(si);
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
            let look = HELD_IN.into_iter().map(|b| id - b).find(|l| (0..9).contains(l));
            let (Some(body), Some(look), false) = (self.props[pi].body, look, self.props[pi].hidden) else {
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
            if let Some(si) = shown.and_then(|k| self.umbrella_clip(body, look >= WOMEN_FROM, k)) {
                self.props[pi].body = Some(si);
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

    /// A walking clip of 8 views of two frames: a plain figure 24 high whose gloved hand is at its left side.
    fn walker() -> Sprite {
        let (w, h, foot) = (24usize, 28usize, 26usize);
        let frames = (0..16)
            .map(|i| {
                let (fx, fy) = facing(i / 2);
                let mut idx = vec![CLEAR; w * h];
                for y in 2..foot {
                    idx[y * w + 10..y * w + 14].fill(if y < 6 { 65 } else { 5 });
                }
                // on the far side of the body the hand is out of sight
                if fx < 0.5 {
                    let x = (12.0 - 5.0 * fy).round() as usize;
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

    #[test]
    fn the_hand_is_found_where_it_shows_and_worked_out_where_it_does_not() {
        let (holds, tall) = holds(&walker(), false).unwrap();
        assert_eq!(tall, 24.0);
        // towards the viewer the left hand is on the screen's right, and away on its left
        assert!((holds[2].hand.0 - 17.0).abs() < 0.6, "{:?}", holds[2]);
        assert!((holds[10].hand.0 - 7.0).abs() < 0.6, "{:?}", holds[10]);
        // walking to the right, it is behind the body
        assert!(!holds[6].near && holds[14].near);
        assert!((holds[6].hand.0 - 12.0).abs() < 1.5, "{:?}", holds[6]);
    }

    #[test]
    fn an_umbrella_covers_the_head_and_leaves_the_golfer() {
        let s = walker();
        for open in OPEN {
            let u = with_umbrella(&s, false, open).unwrap();
            assert_eq!((u.views, u.frames_per_view, u.frames.len()), (8, 2, 16));
            let (dx, dy) = ((u.anchor_x - s.anchor_x) as usize, (u.anchor_y - s.anchor_y) as usize);
            for i in 0..16 {
                let (a, b) = (s.indexed(i).unwrap(), u.indexed(i).unwrap());
                let (w, nw) = (s.w as usize, u.w as usize);
                assert_eq!(b.len(), nw * u.h as usize);
                // from the shoulders down everything is as it was but for the shaft
                for y in 9..s.h as usize {
                    for x in 0..w {
                        let (was, now) = (a[y * w + x], b[(y + dy) * nw + x + dx]);
                        assert!(now == was || now == SHAFT || now == HANDLE, "open {open} frame {i} at {x}, {y}: {was} {now}");
                    }
                }
                // and nothing of it is cut off at the picture's edges
                let panel = |c: u8| (PANEL[0]..SHAFT).contains(&c);
                assert!(b.iter().any(|&c| panel(c)));
                assert!(!b[..nw].iter().any(|&c| panel(c)));
                assert!(b.chunks(nw).all(|r| !panel(r[0]) && !panel(r[nw - 1])));
            }
        }
    }

    #[test]
    fn other_pictures_are_left_alone() {
        // a sheet without palette entries, a clip of four views, and one with nobody in it
        let plain = Frame::Rgba(sg_core::assets::Rgba::new(24, 28));
        assert!(with_umbrella(&Sprite { frames: vec![plain; 16], ..walker() }, false, 1.0).is_none());
        assert!(with_umbrella(&Sprite { views: 4, ..walker() }, false, 1.0).is_none());
        let mut s = walker();
        for f in &mut s.frames {
            if let Frame::Indexed { idx, .. } = f {
                idx.fill(CLEAR);
            }
        }
        assert!(with_umbrella(&s, false, 1.0).is_none());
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
        let kinds: HashSet<[u8; 768]> = (0..10).map(pal).collect();
        assert!(kinds.len() > 3);
    }
}
