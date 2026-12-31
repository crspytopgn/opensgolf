//! Enhanced graphics' cast shadows (docs/ENHANCED.md, "Cast shadows"): each sprite's own outline, softened more the higher it
//! is above the ground (a penumbra widening away from the base), laid on the ground along the sun: the part of the picture
//! above the sprite's ground point is sheared away from the sun, the part below it (a building's front, a tree's roots) stays
//! where it is on the ground. The art is not edited: the outline is read from the sprite's frame.
//!
//! A picture is flat, so laid down as it is its shadow would thin to a line whenever the sun stands to the left or right of the
//! screen. Each row of the outline is taken as a round slice instead (as wide as the picture's row, DEPTH times as deep), and
//! its shadow is as wide as that slice looks from the sun (`cast_point`). The shadows follow the ground tile by tile over
//! slopes, and are cut where the land ends (`drape`).
//!
//! The shadows go into a mask first (a render target at half the course's size: white, darkened under each outline, so where
//! two shadows overlap the ground is not darkened twice), which is then multiplied into the frame over the ground and under
//! every sprite.
//!
//! The art already has shadow frames for most buildings, trees and people. While the sun stands where the art was lit
//! (the time of day off), those are kept and only sprites without one cast a shadow; with the time of day on the sun moves,
//! so every sprite casts along it and the art's shadow frames are not drawn (they would point the old way).
//!
//! What sways in the wind (fx_nature.rs) takes its shadow with it, cast or painted: each point of the shadow moves as far
//! along the ground as the point of the tree it falls from does, so the foot stays and the crown's shadow moves most.
use crate::app::{App, Prop};
use crate::fx_light::{ART_SHADOW_LEN, ART_SHADOW_UP_DEG};
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::assets::Rgba;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::{Terrain, HEIGHT_STEP, TILE_SIZE};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Transparent pixels round each outline, room for the blur.
pub(crate) const PAD: usize = 10;

/// How deep (away from the viewer) what a sprite shows is taken to be, as a share of its width.
const DEPTH: f32 = 0.8;

/// The bands an outline above the ground point is cast in, each edge round its own middle.
const BANDS: usize = 8;

/// How tall a band is on the screen at least, in pixels: something small there (a tree with the view far out) is cast in
/// fewer, and nobody could tell (`band_step`).
const BAND_PIXELS: f32 = 6.0;

/// And how far, in pixels, the middle of a shape may be off the line between a band's ends for the band to be left whole.
const MIDDLE_PIXELS: f32 = 0.75;

/// The most the ground under a shadow may rise and fall, in pixels up the screen, for the shadow to lie on it in one piece
/// with only its corners at the ground's height: it is off by a pixel or so at the most, which its soft edge hides.
const LEVEL_PIXELS: f32 = 3.0;

/// A sprite frame's softened outline and the middle of its shape (in the frame's pixels) at the bands' edges, from the
/// padded picture's top down to the ground point.
#[derive(Clone, Copy)]
pub(crate) struct Outline {
    pub(crate) tex: TextureId,
    pub(crate) mids: [f32; BANDS + 1],
}

/// A corner of a shadow on the ground: world x and z, texture u and v.
pub(crate) type Corner = [f32; 4];

/// How high up its sprite (from the ground point, as the picture has it) a point of the art's painted shadow frame falls
/// from: `x` right of the ground point and `y` up the screen. `up` is the eye's up axis (world x, y, z).
pub(crate) fn painted_height(x: f32, y: f32, up: [f32; 3]) -> f32 {
    let (s, c) = ART_SHADOW_UP_DEG.to_radians().sin_cos();
    let along = x * c + y * s / up[0].hypot(up[2]).max(1e-3);
    along * up[1] / ART_SHADOW_LEN
}

/// The mask target and the outlines made so far.
#[derive(Default)]
pub struct CastState {
    /// The props have been moved on for this frame already (render.rs).
    pub(crate) moved: bool,
    /// Whether the mask holds this frame's shadows.
    laid: bool,
    /// With the time of day off: the props whose shadow reaches water. They cast one in place of the art's painted frame,
    /// which cannot lie on the water as a shadow does.
    pub(crate) by_water: HashSet<usize>,
    /// The shadows reaching water this frame, roughly: the line down the thick of each, from and to, and half its width.
    on_water: Vec<([f32; 2], [f32; 2], f32)>,
    mask: Option<(TextureId, RenderPass, (u32, u32))>,
    /// (sprite, frame index) -> the softened outline.
    outlines: HashMap<(usize, usize), Outline>,
    /// The land as the view sees it (`App::seen_land`), None when the ground has changed since.
    pub(crate) land: Option<Rc<SeenLand>>,
}

/// Whether the art's own shadow frames are hidden (the cast shadows replace them while the sun moves).
pub fn hide_art_shadows() -> bool {
    let s = crate::fx::settings();
    s.enabled && s.cast_shadows && s.time_of_day
}

/// A frame's outline (black, its density in alpha), padded and blurred by a radius growing with the height above the
/// sprite's ground point `ay` (rows below it stay sharp-ish).
fn outline(img: &Rgba, ay: i32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
    let mut a = vec![0f32; pw * ph];
    for y in 0..h {
        for x in 0..w {
            a[(y + PAD) * pw + x + PAD] = img.px[(y * w + x) * 4 + 3] as f32 / 255.0;
        }
    }
    let radius = |y: usize| -> usize {
        let up = (ay + PAD as i32 - y as i32).max(0) as f32;
        (0.8 + up * 0.035).min(5.0) as usize
    };
    let mut tmp = vec![0f32; pw * ph];
    for _ in 0..2 {
        // along the rows, then down the columns, each a box of the row's radius (twice: close to a Gaussian)
        for y in 0..ph {
            let r = radius(y);
            let row = &a[y * pw..(y + 1) * pw];
            let mut acc = 0.0;
            let n = (2 * r + 1) as f32;
            for x in 0..=r.min(pw - 1) {
                acc += row[x];
            }
            for x in 0..pw {
                tmp[y * pw + x] = acc / n;
                if x + r + 1 < pw {
                    acc += row[x + r + 1];
                }
                if x >= r {
                    acc -= row[x - r];
                }
            }
        }
        for x in 0..pw {
            for y in 0..ph {
                let r = radius(y) as i32;
                let (y0, y1) = ((y as i32 - r).max(0) as usize, (y as i32 + r).min(ph as i32 - 1) as usize);
                let s: f32 = (y0..=y1).map(|yy| tmp[yy * pw + x]).sum();
                a[y * pw + x] = s / (2 * r + 1) as f32;
            }
        }
    }
    let mut out = Rgba::new(pw as u32, ph as u32);
    for (k, v) in a.iter().enumerate() {
        out.px[k * 4 + 3] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// The row of a padded outline its ground point is on.
fn base_row(ay: f32, h: f32) -> f32 {
    (ay + PAD as f32).clamp(0.0, h + 2.0 * PAD as f32)
}

/// The middle of a padded outline's shape at each band's edge between its top row and `base`, in the frame's own pixels: the
/// centre of what is within half a band of the edge; an empty stretch takes the next edge's below.
fn middles(o: &Rgba, base: f32) -> [f32; BANDS + 1] {
    let (w, h) = (o.w as usize, o.h as usize);
    let band = (base / BANDS as f32).max(1.0);
    let mut out = [w as f32 * 0.5 - PAD as f32; BANDS + 1];
    let mut below = None;
    for k in (0..=BANDS).rev() {
        let y = k as f32 * band;
        let (y0, y1) = ((y - band * 0.5).max(0.0) as usize, ((y + band * 0.5).ceil() as usize).min(h));
        let (mut sum, mut at) = (0f32, 0f32);
        for yy in y0..y1 {
            for x in 0..w {
                let a = o.px[(yy * w + x) * 4 + 3] as f32;
                sum += a;
                at += a * (x as f32 + 0.5);
            }
        }
        if sum > 0.0 {
            below = Some(at / sum - PAD as f32);
        }
        if let Some(m) = below {
            out[k] = m;
        }
    }
    out
}

/// Where a point of an outline `c` right of the ground point falls, before its height carries it along the shadow (world x and
/// z from the ground point): its row is a round slice about `mid`, seen from the sun, so the row lies across the shadow
/// (`dir`, a unit direction) and keeps at least DEPTH of its width whichever way the sun stands. With the sun behind or in
/// front of the viewer that is the picture's own row along the screen's `right`.
pub(crate) fn cast_point(right: (f32, f32), dir: [f32; 2], mid: f32, c: f32) -> (f32, f32) {
    let l = right.0.hypot(right.1).max(1e-6);
    let mut across = (-dir[1], dir[0]);
    let mut cos = (across.0 * right.0 + across.1 * right.1) / l;
    if cos < 0.0 {
        across = (-across.0, -across.1);
        cos = -cos;
    }
    let half = l * (cos * cos + DEPTH * DEPTH * (1.0 - cos * cos).max(0.0)).sqrt();
    (right.0 * mid + across.0 * half * (c - mid), right.1 * mid + across.1 * half * (c - mid))
}

/// How many of an outline's bands go together as one: with what is above its ground point `tall` pixels high on the screen, or
/// its middles (`mids`, a picture's pixel `scale` of the screen's) as good as on a line there. Two are left at the least, for
/// what sways.
fn band_step(mids: &[f32; BANDS + 1], tall: f32, scale: f32) -> usize {
    let straight = |step: usize| {
        (0..=BANDS).all(|n| {
            let (a, f) = (n / step * step, (n % step) as f32 / step as f32);
            let line = mids[a] + (mids[(a + step).min(BANDS)] - mids[a]) * f;
            (mids[n] - line).abs() * scale < MIDDLE_PIXELS
        })
    };
    let small = |step: usize| tall * step as f32 / (BANDS as f32) < 2.0 * BAND_PIXELS;
    [4, 2].into_iter().find(|&step| small(step) || straight(step)).unwrap_or(1)
}

/// A padded outline `w` x `h` with its ground point on row `ay`, parted into its bands above that (`step` of them together, a
/// divisor of BANDS) and what is below it: `at` says where a point of the picture falls (its column and row, and the middle of
/// the shape on that row, `mids`).
pub(crate) fn picture_shapes(
    mids: &[f32; BANDS + 1],
    step: usize,
    w: f32,
    h: f32,
    ay: f32,
    at: impl Fn(f32, f32, f32) -> Corner,
) -> Vec<[Corner; 4]> {
    let pad = PAD as f32;
    let (l0, r0, b0) = (-pad, w + pad, h + pad);
    let base = base_row(ay, h);
    let mut shapes: Vec<[Corner; 4]> = Vec::with_capacity(BANDS + 1);
    for n in (0..BANDS).step_by(step) {
        let y = |n: usize| base * n as f32 / BANDS as f32 - pad;
        let (y0, y1) = (y(n), y(n + step).min(ay));
        let (m0, m1) = (mids[n], mids[n + step]);
        shapes.push([at(l0, y0, m0), at(r0, y0, m0), at(r0, y1, m1), at(l0, y1, m1)]);
    }
    // (a hair under the ground point: what is below it lies on the ground as the picture has it)
    let foot = base - pad + 1e-3;
    if foot < b0 {
        shapes.push([at(l0, foot, 0.0), at(r0, foot, 0.0), at(r0, b0, 0.0), at(l0, b0, 0.0)]);
    }
    shapes
}

/// The part of a convex shape on one side of a line across world axis `axis` (0 x, 1 z): where `sign` * (position - `at`) >= 0.
fn cut(shape: &[Corner], axis: usize, at: f32, sign: f32) -> Vec<Corner> {
    let side = |c: &Corner| (c[axis] - at) * sign;
    let mut out = Vec::with_capacity(shape.len() + 1);
    for (i, a) in shape.iter().enumerate() {
        let b = &shape[(i + 1) % shape.len()];
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// The tiles some corners span: the first and the last each way.
fn tiles_of<'a>(t: &Terrain, corners: impl Iterator<Item = &'a Corner> + Clone) -> ((i32, i32), (i32, i32)) {
    let range = |k: usize| corners.clone().fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c[k]), hi.max(c[k])));
    let ((x0, x1), (z0, z1)) = (range(0), range(1));
    (t.tile_of(x0, z0), t.tile_of(x1, z1))
}

/// The height of the ground under some corners when it is all land and level, else None.
pub(crate) fn level_ground<'a>(
    t: &Terrain,
    corners: impl Iterator<Item = &'a Corner> + Clone,
    land: impl Fn(i32, i32) -> bool,
) -> Option<f32> {
    let ((a0, b0), (a1, b1)) = tiles_of(t, corners);
    if !t.inside(a0, b0) || !t.inside(a1, b1) {
        return None;
    }
    let first = t.tile_levels(a0, b0)[0];
    let level = |a: i32, b: i32| {
        t.tile_levels(a, b).iter().all(|&l| l == first) && (t.steps.is_empty() || !t.steps.contains_key(&t.tile_index(a, b)))
    };
    let all = (b0..=b1).all(|b| (a0..=a1).all(|a| land(a, b) && level(a, b)));
    all.then_some(first as f32 * HEIGHT_STEP)
}

/// Whether some tiles (the first and the last each way) are all land that rises and falls by no more than `most`.
fn nearly_level(t: &Terrain, ((a0, b0), (a1, b1)): ((i32, i32), (i32, i32)), land: impl Fn(i32, i32) -> bool, most: f32) -> bool {
    if !t.inside(a0, b0) || !t.inside(a1, b1) {
        return false;
    }
    let (mut lo, mut hi) = (i32::MAX, i32::MIN);
    for (a, b) in (b0..=b1).flat_map(|b| (a0..=a1).map(move |a| (a, b))) {
        if !land(a, b) {
            return false;
        }
        for l in t.tile_levels(a, b) {
            (lo, hi) = (lo.min(l), hi.max(l));
        }
        if (hi - lo) as f32 * HEIGHT_STEP > most {
            return false;
        }
    }
    true
}

/// Lays a convex shape on the ground: cut along the tiles, each piece at its tile's own height, and nothing where there is no
/// `land`. `emit` gets each piece and its corners' heights; on level land the shape stays whole.
pub(crate) fn drape(t: &Terrain, shape: &[Corner], land: impl Fn(i32, i32) -> bool, mut emit: impl FnMut(&[Corner], &[f32])) {
    if let Some(y) = level_ground(t, shape.iter(), &land) {
        emit(shape, &vec![y; shape.len()]);
        return;
    }
    let ((a0, b0), (a1, b1)) = tiles_of(t, shape.iter());
    // a tile's height at a point of it (a hair inside, so an edge shared with a step takes this tile's side)
    let height = |a: i32, b: i32, c: &Corner| {
        let (x, z) = t.tile_centre(a, b);
        let h = TILE_SIZE * 0.499;
        t.height_at(c[0].clamp(x - h, x + h), c[1].clamp(z - h, z + h))
    };
    let h = TILE_SIZE * 0.5;
    for b in b0..=b1 {
        let z = t.tile_centre(a0, b).1;
        let row = cut(&cut(shape, 1, z - h, 1.0), 1, z + h, -1.0);
        if row.len() < 3 {
            continue;
        }
        for a in (a0..=a1).filter(|&a| land(a, b)) {
            let x = t.tile_centre(a, b).0;
            let piece = cut(&cut(&row, 0, x - h, 1.0), 0, x + h, -1.0);
            if piece.len() >= 3 {
                let ys: Vec<f32> = piece.iter().map(|c| height(a, b, c)).collect();
                emit(&piece, &ys);
            }
        }
    }
}

/// As `drape`, but in as few pieces as leave each on ground that rises and falls by no more than `most`: a shape is halved
/// between two tiles until its parts are.
pub(crate) fn drape_about(
    t: &Terrain,
    shape: &[Corner],
    land: &impl Fn(i32, i32) -> bool,
    most: f32,
    emit: &mut impl FnMut(&[Corner], &[f32]),
) {
    drape_on(t, shape, tiles_of(t, shape.iter()), land, most, emit);
}

/// `drape_about` for a shape within some tiles.
fn drape_on(
    t: &Terrain,
    shape: &[Corner],
    tiles: ((i32, i32), (i32, i32)),
    land: &impl Fn(i32, i32) -> bool,
    most: f32,
    emit: &mut impl FnMut(&[Corner], &[f32]),
) {
    if nearly_level(t, tiles, land, most) {
        let ys: Vec<f32> = shape.iter().map(|c| t.height_at(c[0], c[1])).collect();
        return emit(shape, &ys);
    }
    let ((a0, b0), (a1, b1)) = tiles;
    if a0 >= a1 && b0 >= b1 {
        return drape(t, shape, land, emit);
    }
    let (am, bm) = ((a0 + a1).div_euclid(2), (b0 + b1).div_euclid(2));
    let (axis, at, halves) = if a1 - a0 >= b1 - b0 {
        (0, t.tile_centre(am, b0).0 + TILE_SIZE * 0.5, [((a0, b0), (am, b1)), ((am + 1, b0), (a1, b1))])
    } else {
        (1, t.tile_centre(a0, bm).1 + TILE_SIZE * 0.5, [((a0, b0), (a1, bm)), ((a0, bm + 1), (a1, b1))])
    };
    for (sign, half) in [-1.0, 1.0].into_iter().zip(halves) {
        let part = cut(shape, axis, at, sign);
        if part.len() >= 3 {
            drape_on(t, &part, half, land, most, emit);
        }
    }
}

/// A corner of a picture facing the viewer: where it is on the screen (world units right and up) and the corner itself.
type Seen = ([f32; 2], Vert);

/// A picture's corners: where they are and their texture coordinates, as bits.
type CutKey = [u32; 20];

/// The cut pictures kept (all go when there are more: people walking leave one behind at every step).
const MAX_CUTS: usize = 8000;

/// The size of the squares the screen is parted in to find the land in a place (world units).
const CELL: f32 = TILE_SIZE;

/// The club's land as it is seen on the screen: triangles facing the viewer (their corners counter-clockwise), listed by the
/// square of the screen they are in. Kept while the view's turn and tilt and the ground stay the same.
pub(crate) struct SeenLand {
    right: [f32; 3],
    up: [f32; 3],
    tris: Vec<[[f32; 2]; 3]>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// The squares looked at so far: whether land fills the whole of each.
    full: RefCell<HashMap<(i32, i32), bool>>,
    /// The pictures cut so far (`cut`): most stand where they stood in the last frame.
    cuts: RefCell<HashMap<CutKey, Option<Vec<Vert>>>>,
}

/// Parts a convex shape by the line from `a` to `b`: what is to its left and what is to its right.
fn part(shape: &[Seen], a: [f32; 2], b: [f32; 2]) -> (Vec<Seen>, Vec<Seen>) {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
    // (a hair's breadth counts as on the line, so no slivers are cut along shared edges)
    let side = |p: &[f32; 2]| {
        let d = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / len;
        if d.abs() < 1e-3 {
            0.0
        } else {
            d
        }
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, p) in shape.iter().enumerate() {
        let q = &shape[(i + 1) % shape.len()];
        let (dp, dq) = (side(&p.0), side(&q.0));
        if dp >= 0.0 {
            left.push(*p);
        }
        if dp <= 0.0 {
            right.push(*p);
        }
        if dp * dq < 0.0 {
            let t = dp / (dp - dq);
            let m = |a: f32, b: f32| a + (b - a) * t;
            let v = Vert {
                pos: std::array::from_fn(|k| m(p.1.pos[k], q.1.pos[k])),
                uv: std::array::from_fn(|k| m(p.1.uv[k], q.1.uv[k])),
                normal: p.1.normal,
                color: std::array::from_fn(|k| m(p.1.color[k], q.1.color[k])),
            };
            let c = ([m(p.0[0], q.0[0]), m(p.0[1], q.0[1])], v);
            left.push(c);
            right.push(c);
        }
    }
    (left, right)
}

/// The area of a shape on the screen, positive with its corners counter-clockwise.
fn area(p: impl ExactSizeIterator<Item = [f32; 2]> + Clone) -> f32 {
    p.clone().zip(p.cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>() * 0.5
}

/// The parts of convex shapes (`rest`) inside triangles, each part once however the triangles overlap.
fn inside<'a>(mut rest: Vec<Vec<Seen>>, tris: impl Iterator<Item = &'a [[f32; 2]; 3]>) -> Vec<Vec<Seen>> {
    let size = |s: &[Seen]| area(s.iter().map(|p| p.0)).abs();
    let mut out = Vec::new();
    for t in tris {
        let mut next = Vec::with_capacity(rest.len());
        for shape in rest {
            let apart = (0..2).any(|k| {
                let (lo, hi) = shape.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.0[k]), h.max(p.0[k])));
                let (tl, th) = t.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[k]), h.max(p[k])));
                hi <= tl || lo >= th
            });
            // (or all of it past one of the triangle's sides)
            let past = |i: usize| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                shape.iter().all(|(p, _)| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 0.0)
            };
            if apart || (0..3).any(past) {
                next.push(shape);
                continue;
            }
            let (whole, mut within, mut outside) = (shape.clone(), shape, Vec::new());
            for i in 0..3 {
                let (l, r) = part(&within, t[i], t[(i + 1) % 3]);
                if r.len() >= 3 && size(&r) > 1e-3 {
                    outside.push(r);
                }
                within = l;
                if within.len() < 3 {
                    break;
                }
            }
            if within.len() < 3 || size(&within) <= 1e-3 {
                next.push(whole);
                continue;
            }
            out.push(within);
            next.extend(outside);
        }
        rest = next;
        if rest.is_empty() {
            break;
        }
    }
    out
}

impl SeenLand {
    fn new(right: [f32; 3], up: [f32; 3]) -> SeenLand {
        SeenLand { right, up, tris: Vec::new(), cells: HashMap::new(), full: Default::default(), cuts: Default::default() }
    }

    fn seen(&self, p: [f32; 3]) -> [f32; 2] {
        let dot = |a: &[f32; 3]| a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
        [dot(&self.right), dot(&self.up)]
    }

    /// The squares of the screen some points span.
    fn span(points: impl Iterator<Item = [f32; 2]> + Clone) -> impl Iterator<Item = (i32, i32)> + Clone {
        let range = |k: usize| {
            let (lo, hi) = points.clone().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[k]), h.max(p[k])));
            (lo / CELL).floor() as i32..=(hi / CELL).floor() as i32
        };
        let (xs, ys) = (range(0), range(1));
        ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))
    }

    fn add(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
        let t = [self.seen(a), self.seen(b), self.seen(c)];
        if area(t.iter().copied()) > 1e-2 {
            for cell in Self::span(t.iter().copied()) {
                self.cells.entry(cell).or_default().push(self.tris.len() as u32);
            }
            self.tris.push(t);
        }
    }

    fn cell(&self, cell: (i32, i32)) -> &[u32] {
        self.cells.get(&cell).map_or(&[], |v| v)
    }

    /// Whether land fills a whole square of the screen.
    fn full(&self, cell: (i32, i32)) -> bool {
        *self.full.borrow_mut().entry(cell).or_insert_with(|| {
            let (x, y) = (cell.0 as f32 * CELL, cell.1 as f32 * CELL);
            let square = [[x, y], [x + CELL, y], [x + CELL, y + CELL], [x, y + CELL]].map(|p| (p, Vert::default()));
            let parts = inside(vec![square.to_vec()], self.cell(cell).iter().map(|&i| &self.tris[i as usize]));
            parts.iter().map(|s| area(s.iter().map(|p| p.0)).abs()).sum::<f32>() > CELL * CELL * 0.9999
        })
    }

    /// The parts of a picture (four corners facing the viewer, as `Gfx::quad` takes them) with land behind them, as
    /// triangles; None when that is the whole of it.
    pub(crate) fn cut(&self, q: &[Vert; 4]) -> Option<Vec<Vert>> {
        // (a picture of one colour, as every shadow is: kept without it, as the clouds passing over change it)
        let col = q[0].color;
        if q.iter().any(|v| v.color != col) {
            return self.cut_now(q);
        }
        let key: CutKey = std::array::from_fn(|i| {
            let v = &q[i / 5];
            if i % 5 < 3 { v.pos[i % 5] } else { v.uv[i % 5 - 3] }.to_bits()
        });
        let mut cuts = self.cuts.borrow_mut();
        if cuts.len() >= MAX_CUTS {
            cuts.clear();
        }
        let cut = cuts.entry(key).or_insert_with(|| self.cut_now(q));
        cut.as_ref().map(|c| c.iter().map(|v| Vert { color: col, ..*v }).collect())
    }

    /// The same, not kept: for a picture that moves with every frame.
    pub(crate) fn cut_now(&self, q: &[Vert; 4]) -> Option<Vec<Vert>> {
        let c = q.map(|v| (self.seen(v.pos), v));
        let cells = Self::span(c.iter().map(|c| c.0));
        if cells.clone().all(|cell| self.full(cell)) {
            return None;
        }
        let mut near: Vec<u32> = cells.flat_map(|cell| self.cell(cell).iter().copied()).collect();
        near.sort_unstable();
        near.dedup();
        let parts = inside(vec![vec![c[0], c[1], c[2]], vec![c[0], c[2], c[3]]], near.iter().map(|&i| &self.tris[i as usize]));
        let mut out = Vec::new();
        for s in parts {
            for i in 1..s.len() - 1 {
                out.extend_from_slice(&[s[0].1, s[i].1, s[i + 1].1]);
            }
        }
        Some(out)
    }
}

impl App {
    /// Whether the shadows end where the land does: with Enhanced graphics, or the Outside your land line's sky, and no
    /// blurred land past the property to fall on. (The original paints them over the black, where they cannot be seen.)
    pub(crate) fn shadows_end(&self) -> bool {
        (crate::fx::active() || crate::extras::sky_beyond()) && !crate::extras::land_beyond()
    }

    /// Whether a world point is over the club's land.
    pub(crate) fn fx_on_land_at(&self, x: f32, z: f32) -> bool {
        let (a, b) = self.terrain.tile_of(x, z);
        self.fx_on_land(a, b)
    }

    /// The land the painted shadows can lie on, as this view sees it, or None when they do not end at an edge
    /// (`shadows_end`).
    pub(crate) fn seen_land(&mut self) -> Option<Rc<SeenLand>> {
        if !self.shadows_end() {
            return None;
        }
        let mv = self.mv;
        let (right, up) = ([mv[0], mv[4], mv[8]], [mv[1], mv[5], mv[9]]);
        if let Some(l) = self.fx.cast.land.as_ref().filter(|l| l.right == right && l.up == up) {
            return Some(l.clone());
        }
        let t = &self.terrain;
        let mut land = SeenLand::new(right, up);
        let h = TILE_SIZE * 0.5;
        // the corners of a tile (north-west, north-east, south-west, south-east)
        let corners = |a: i32, b: i32| {
            let (x, z) = t.tile_centre(a, b);
            let l = t.tile_levels(a, b).map(|v| v as f32 * HEIGHT_STEP);
            [[x - h, l[0], z - h], [x + h, l[1], z - h], [x - h, l[2], z + h], [x + h, l[3], z + h]]
        };
        for (a, b) in (0..t.h).flat_map(|b| (0..t.w).map(move |a| (a, b))).filter(|&(a, b)| self.fx_on_land(a, b)) {
            let c = corners(a, b);
            land.add(c[0], c[2], c[3]);
            land.add(c[0], c[3], c[1]);
            // and the faces of the steps down to the tiles beside it
            for (da, db, i, j, k, m) in [(1, 0, 1, 3, 0, 2), (0, 1, 2, 3, 0, 1), (-1, 0, 0, 2, 1, 3), (0, -1, 0, 1, 2, 3)] {
                if !self.fx_on_land(a + da, b + db) {
                    continue;
                }
                let o = corners(a + da, b + db);
                let (p0, p1, q0, q1) = (c[i], c[j], o[k], o[m]);
                if p0[1] > q0[1] || p1[1] > q1[1] {
                    // (both ways round: the one facing the viewer is kept)
                    land.add(p0, q0, q1);
                    land.add(p0, q1, p1);
                    land.add(p0, q1, q0);
                    land.add(p0, p1, q1);
                }
            }
        }
        let land = Rc::new(land);
        self.fx.cast.land = Some(land.clone());
        Some(land)
    }

    /// Forgets what the effects worked out by the sprites' numbers: another course's sprites take them (App::load_theme), and
    /// a golfer cast the shadow of whatever had their number before.
    pub(crate) fn fx_forget_sprites(&mut self, g: &mut Gfx) {
        for (_, o) in self.fx.cast.outlines.drain() {
            g.ctx.delete_texture(o.tex);
        }
        self.fx.nature.forget();
        self.fx.relight.forget();
        self.fx.mirror_feet.clear();
        self.fx.chimneys = Default::default();
        self.enh.base_edges.clear();
        self.fx.umbrellas = Default::default();
    }

    /// The softened outline of a sprite's frame.
    pub(crate) fn fx_outline(&mut self, g: &mut Gfx, si: usize, frame_index: usize) -> Outline {
        if let Some(&t) = self.fx.cast.outlines.get(&(si, frame_index)) {
            return t;
        }
        if self.fx.cast.outlines.len() > 4000 {
            for (_, o) in self.fx.cast.outlines.drain() {
                g.ctx.delete_texture(o.tex);
            }
        }
        let sp = &self.sprites[si].s;
        let img = outline(&sp.frame(frame_index), sp.anchor_y);
        let t = g.texture(&img, false);
        crate::fx::plain_texture(t); // a soft shadow: the pixel-art scaler leaves it alone
        let o = Outline { tex: t, mids: middles(&img, base_row(sp.anchor_y as f32, sp.h as f32)) };
        self.fx.cast.outlines.insert((si, frame_index), o);
        o
    }

    /// The light left in full shadow: a cool shade, as strong as the sun is.
    fn fx_shade_tint(&self) -> [f32; 3] {
        let k = 0.5 * self.fx.atmos.shadow;
        [1.0 - k * 0.98, 1.0 - k * 0.92, 1.0 - k * 0.78]
    }

    /// The mask of this frame's cast shadows, when there is one.
    pub(crate) fn fx_cast_mask(&self) -> Option<TextureId> {
        self.fx.cast.mask.filter(|_| self.fx.cast.laid).map(|m| m.0)
    }

    /// The water shader's uniform for the shadows on it (fx_glsl.rs `water_fs`): the light left in full shadow, and how many
    /// of the target's pixels (`width` across) a world unit is; all 0 with none cast.
    pub(crate) fn fx_water_shade(&self, width: f32) -> [f32; 4] {
        if !self.fx.cast.laid {
            return [0.0; 4];
        }
        let t = self.fx_shade_tint();
        [t[0], t[1], t[2], width / (self.draw_w * self.upp).max(1e-6)]
    }

    /// Whether the shadow of something `tall` standing at (x, z) reaches water: looked for along its middle and both sides.
    fn fx_shadow_wet(&self, x: f32, z: f32, tall: f32, half: f32) -> bool {
        let atm = &self.fx.atmos;
        let d = atm.shadow_dir;
        let len = tall * atm.shadow_len;
        let steps = (len / (TILE_SIZE * 0.5)).ceil().max(1.0) as i32;
        (0..=steps).any(|k| {
            let along = len * k as f32 / steps as f32;
            [-half, 0.0, half].iter().any(|side| {
                let (a, b) = self.terrain.tile_of(x + d[0] * along - d[1] * side, z + d[1] * along + d[0] * side);
                self.terrain.inside(a, b) && self.terrain.type_at(a, b) == sg_core::course::t::WATER as i32
            })
        })
    }

    /// How a shadow lying over the water at (x, z) dims what is in the water there, or None out of every shadow.
    pub(crate) fn fx_water_dim(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        let mut most = 0.0f32;
        for &(a, b, half) in &self.fx.cast.on_water {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let t = (((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz).max(1e-3)).clamp(0.0, 1.0);
            let off = (x - a[0] - dx * t).hypot(z - a[1] - dz * t);
            // fading over half a tile round the shadow's edge, about as much of a rock as is out of it
            most = most.max(((half - off) / (TILE_SIZE * 0.5) + 0.5).clamp(0.0, 1.0));
        }
        (most > 0.0).then(|| self.fx_shade_tint().map(|c| 1.0 - (1.0 - c) * 0.35 * most))
    }

    /// Draws the props' cast shadows into the mask: before the ground, whose water draws the shadows on it itself (`water_fs`).
    /// `fx_cast_shade` multiplies the mask into the frame later.
    pub(crate) fn fx_cast_shadows(&mut self, g: &mut Gfx, u: &Uniforms) {
        self.fx.cast.laid = false;
        self.fx.cast.by_water.clear();
        self.fx.cast.on_water.clear();
        let s = crate::fx::settings();
        let atm = self.fx.atmos;
        if !self.show_props || !s.cast_shadows || atm.shadow < 0.02 || atm.sun_w[1] <= 0.0 {
            return;
        }
        let smooth = crate::enhanced::smooth_motion();
        let ponds = self.fx.has_water();
        let all = s.time_of_day;
        let mv = self.mv;
        let (rx, rz) = (mv[0], mv[8]); // the screen's right along the ground
        let (ux, uz) = (mv[1], mv[9]);
        // the ground's direction up the screen, scaled so a step of 1 moves 1 up the screen
        let fl = ux.hypot(uz).max(1e-4);
        let (fx, fz) = (ux / fl, uz / fl);
        let fe = (mv[1] * fx + mv[9] * fz).max(1e-3);
        let (gx, gz) = (fx / fe, fz / fe);
        // a point `c` up a sprite stands c / mv[5] above the ground; its shadow falls shadow_len times that height along
        // shadow_dir (fx_light.rs: the art's own shadows at midday, turning and stretching with the sun)
        let reach = atm.shadow_len / mv[5].max(0.1);
        let (sx, sz) = (atm.shadow_dir[0] * reach, atm.shadow_dir[1] * reach);
        let lift_k = atm.shadow_len;
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let px = self.upp * crate::ui::view_scale(self.draw_w, self.draw_h);
        // what to cast: on screen (with a margin for the shadow's length), standing (not ground overlays), not in water
        let beyond = crate::extras::land_beyond();
        let mut quads: Vec<(TextureId, Vec<Vert>)> = Vec::new();
        for i in 0..self.props.len() {
            let p = &self.props[i];
            let Some(si) = p.body else { continue };
            let painted = !all && p.shadow.is_some();
            if p.flat || p.hidden || p.beyond > 0.0 || p.bed.is_some() || p.weed || (painted && !ponds) || self.scenery_hidden(p) {
                continue;
            }
            let (x, z, lift) = if smooth { self.shown_at(p) } else { (p.x, p.z, p.lift) };
            let (tx, ty) = self.terrain.tile_of(x, z);
            if self.terrain.type_at(tx, ty) == sg_core::course::t::WATER as i32 {
                continue;
            }
            let gy = self.terrain.height_at(x, z);
            let m = &u.mvp;
            let cw = m[3] * x + m[7] * gy + m[11] * z + m[15];
            let (cx, cy) = ((m[0] * x + m[4] * gy + m[8] * z + m[12]) / cw, (m[1] * x + m[5] * gy + m[9] * z + m[13]) / cw);
            // (how far off the ground point its shadow may reach, whichever way: its length, and its picture's size)
            let sp = &self.sprites[si].s;
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let round = (sp.w.max(sp.h) as f32 + 2.0 * PAD as f32) * k + (p.shift.0.abs() + p.shift.1.abs()) * px;
            let far = 2.0 * (2.0 * round + (sp.anchor_y as f32 * k / mv[5].max(0.1) + lift) * lift_k) / self.upp;
            if cx.abs() > 1.0 + far / self.draw_w || cy.abs() > 1.0 + far / self.draw_h || self.behind_cliff(p, x, z) {
                continue;
            }
            if ponds {
                let (tall, half) = (sp.anchor_y as f32 * k / mv[5].max(0.1), sp.w as f32 * k * 0.4);
                let wet = self.fx_shadow_wet(x, z, tall, half);
                if painted && !wet {
                    continue;
                }
                if painted {
                    self.fx.cast.by_water.insert(i);
                }
                if wet {
                    let on = |f: f32| [x + atm.shadow_dir[0] * lift_k * tall * f, z + atm.shadow_dir[1] * lift_k * tall * f];
                    self.fx.cast.on_water.push((on(0.4), on(0.85), half));
                }
            }
            let p: Prop = self.props[i].clone();
            let view = self.prop_view(&p, si, quarter);
            let fi = self.sprites[si].s.frame_index(view, p.frame);
            let Outline { tex, mids } = self.fx_outline(g, si, fi);
            let sp = &self.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let pad = PAD as f32;
            // the ground point, with the exe's screen offset (right along the ground, up as ground further back) and a
            // flier's height carried away from the sun
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
            let bx = x + rx * ox + gx * oy + atm.shadow_dir[0] * lift_k * lift;
            let bz = z + rz * ox + gz * oy + atm.shadow_dir[1] * lift_k * lift;
            let alpha = if atm.cloud > 0.0 { self.fx_cloud_sun(x, z) } else { 1.0 };
            let col = [1.0, 1.0, 1.0, alpha];
            let (tw, th) = (w + 2.0 * pad, h + 2.0 * pad);
            // a mirrored prop (a left-handed golfer's swing) casts its shadow mirrored too, and so does a flag the wind
            // blows the other way (fx_nature.rs)
            let flag = self.fx_flag_flipped(si, fi, x, z);
            let flip = if p.mirror != flag { -1.0 } else { 1.0 };
            // and what sways takes its shadow along
            let bend = self.fx_shadow_sway(si, fi, p.x, p.z);
            // a point of the picture on the ground, its row's middle at `m`
            let at = |px_x: f32, px_y: f32, m: f32| -> Corner {
                let c = (px_x - ax) * k * flip;
                let up = (ay - px_y) * k;
                let (dx, dz) = if up >= 0.0 {
                    let (ex, ez) = cast_point((rx, rz), atm.shadow_dir, (m - ax) * k * flip, c);
                    let sway = bend.map_or(0.0, |b| b.shift(up, ay * k));
                    (ex + sx * up + rx * sway, ez + sz * up + rz * sway)
                } else {
                    (rx * c + gx * up, rz * c + gz * up)
                };
                [bx + dx, bz + dz, (px_x + pad) / tw, (px_y + pad) / th]
            };
            let shapes = picture_shapes(&mids, band_step(&mids, ay * k / self.upp, k / self.upp), w, h, ay, at);
            let mut v: Vec<Vert> = Vec::with_capacity(6 * (BANDS + 1));
            let mut lay = |c: &[Corner], ys: &[f32]| {
                let p = |i: usize| Vert::new(c[i][0], ys[i] + 0.5, c[i][1], c[i][2], c[i][3]).col(col);
                for i in 1..c.len() - 1 {
                    v.extend_from_slice(&[p(0), p(i), p(i + 1)]);
                }
            };
            // where there is land in sight (none shows through a hill in front)
            let land = |a: i32, b: i32| (beyond || self.fx_on_land(a, b)) && self.behind_land(a, b) <= HEIGHT_STEP;
            match level_ground(&self.terrain, shapes.iter().flatten(), land) {
                Some(y) => shapes.iter().for_each(|s| lay(s, &[y; 4])),
                None => {
                    shapes.iter().for_each(|s| drape_about(&self.terrain, s, &land, LEVEL_PIXELS * self.upp / mv[5].max(0.1), &mut lay))
                }
            }
            if !v.is_empty() {
                quads.push((tex, v));
            }
        }
        if quads.is_empty() {
            return;
        }
        // the shadows of one picture together, for one draw each (they darken the mask alike in any order)
        let mut by_tex: HashMap<TextureId, usize> = HashMap::new();
        let mut draws: Vec<(TextureId, Vec<Vert>)> = Vec::new();
        for (tex, v) in quads {
            let k = *by_tex.entry(tex).or_insert(draws.len());
            match draws.get_mut(k) {
                Some(d) => d.1.extend_from_slice(&v),
                None => draws.push((tex, v)),
            }
        }
        // into the mask
        g.flush();
        let back = self.fx.pass_now;
        g.ctx.pause_render_pass();
        let div = if s.quality >= 2 { 1.0 } else { 2.0 };
        let (cw, ch) = crate::fx::course_size(self.draw_w, self.draw_h);
        let size = ((cw / div).ceil().max(1.0) as u32, (ch / div).ceil().max(1.0) as u32);
        if self.fx.cast.mask.is_some_and(|m| m.2 != size) {
            if let Some((t, p, _)) = self.fx.cast.mask.take() {
                g.ctx.delete_render_pass(p);
                g.ctx.delete_texture(t);
            }
        }
        let pass = match self.fx.cast.mask {
            Some((_, p, _)) => p,
            None => {
                let t = g.ctx.new_render_texture(TextureParams {
                    width: size.0,
                    height: size.1,
                    format: TextureFormat::RGBA8,
                    ..Default::default()
                });
                let p = g.ctx.new_render_pass(t, None);
                self.fx.cast.mask = Some((t, p, size));
                p
            }
        };
        g.ctx.begin_pass(Some(pass), PassAction::clear_color(1.0, 1.0, 1.0, 1.0));
        for (tex, v) in &draws {
            g.tris(Mode::Flat, Some(*tex), u, v);
        }
        g.flush();
        g.ctx.end_render_pass();
        g.ctx.begin_pass(back, PassAction::Nothing);
        self.fx.cast.laid = true;
    }

    /// Multiplies the cast shadows into the course: after the ground and the ground overlays, before the sprites.
    pub(crate) fn fx_cast_shade(&mut self, g: &mut Gfx) {
        let Some(mask) = self.fx_cast_mask() else { return };
        g.flush();
        let f = *crate::fx::gpu(g);
        let t = self.fx_shade_tint();
        let tint = [t[0], t[1], t[2], 1.0];
        g.ctx.apply_pipeline(&f.shade);
        g.ctx.apply_bindings(&Bindings { vertex_buffers: vec![f.quad_vb], index_buffer: f.quad_ib, images: vec![mask] });
        g.ctx.apply_uniforms(UniformsSource::table(&tint));
        g.ctx.draw(0, 6, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_are_padded_and_soft() {
        let mut img = Rgba::new(4, 20);
        for p in img.px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        let o = outline(&img, 19);
        assert_eq!((o.w, o.h), (4 + 2 * PAD as u32, 20 + 2 * PAD as u32));
        // inside the base it stays dense, beside the top it spreads further than beside the base
        let a = |x: usize, y: usize| o.px[(y * o.w as usize + x) * 4 + 3];
        assert!(a(PAD + 2, PAD + 18) > 200);
        assert!(a(PAD - 1, PAD + 1) > a(PAD - 1, PAD + 18));
    }
    #[test]
    fn a_shadow_is_never_thinner_than_its_depth() {
        let right = (0.6, 0.8);
        for deg in (0..360).step_by(5) {
            let (sn, cs) = (deg as f32).to_radians().sin_cos();
            let dir = [cs, sn];
            let (a, b) = (cast_point(right, dir, 3.0, -7.0), cast_point(right, dir, 3.0, 13.0));
            // the width measured across the shadow
            let wide = ((b.0 - a.0) * -sn + (b.1 - a.1) * cs).abs();
            assert!((20.0 * DEPTH - 0.01..=20.01).contains(&wide), "{deg}: {wide}");
        }
        // with the sun straight behind the viewer it is the picture's own row
        let p = cast_point(right, [-0.8, 0.6], 3.0, 13.0);
        assert!((p.0 - 0.6 * 13.0).abs() < 1e-3 && (p.1 - 0.8 * 13.0).abs() < 1e-3);
    }

    #[test]
    fn a_painted_shadow_is_as_high_up_as_what_casts_it() {
        // a point 40 up the picture of something standing on the ground, seen 30 degrees from above
        let (sn, cs) = 30f32.to_radians().sin_cos();
        let up = [0.0, cs, -sn];
        // its shadow falls ART_SHADOW_LEN times its height away, turned ART_SHADOW_UP_DEG from the screen's right
        let far = 40.0 / cs * ART_SHADOW_LEN;
        let (s, c) = ART_SHADOW_UP_DEG.to_radians().sin_cos();
        assert!((painted_height(far * c, far * s * sn, up) - 40.0).abs() < 1e-3);
        assert_eq!(painted_height(0.0, 0.0, up), 0.0);
    }

    #[test]
    fn a_small_shadow_is_cast_in_fewer_bands_of_the_same_outline() {
        let mids: [f32; BANDS + 1] = std::array::from_fn(|i| i as f32);
        let bent: [f32; BANDS + 1] = std::array::from_fn(|i| if i % 2 == 0 { 0.0 } else { 9.0 });
        assert_eq!([8.0, 30.0, 200.0].map(|tall| band_step(&bent, tall, 1.0)), [4, 2, 1]);
        assert_eq!(band_step(&bent, 200.0, 0.05), 4, "bent by less than can be seen");
        assert_eq!(band_step(&mids, 200.0, 1.0), 4, "a straight lean");
        let shapes = |step| picture_shapes(&mids, step, 20.0, 40.0, 35.0, |x, y, m| [x, y, m, 0.0]);
        let (all, few) = (shapes(1), shapes(4));
        assert_eq!((all.len(), few.len()), (BANDS + 1, 3));
        assert_eq!((few[0][0], few[1][2], few[2]), (all[0][0], all[BANDS - 1][2], all[BANDS]), "the same ends and foot");
        assert_eq!(few[0][2], all[3][2], "and the same middles where they part");
    }

    #[test]
    fn a_shadow_lies_in_one_piece_only_on_nearly_level_land() {
        let mut t = Terrain { w: 8, h: 8, corner: vec![0; 81], ty: vec![0; 64], ..Default::default() };
        t.corner[4 * 9 + 4] = 2;
        let (x, z) = t.tile_centre(3, 3);
        let corners = [[x - 10.0, z, 0.0, 0.0], [x + 10.0, z, 0.0, 0.0]];
        let level = |most: f32, edge: i32| nearly_level(&t, tiles_of(&t, corners.iter()), |a, _| a <= edge, most);
        assert!(level(2.0 * HEIGHT_STEP, 7) && !level(1.9 * HEIGHT_STEP, 7));
        assert!(!level(2.0 * HEIGHT_STEP, 2), "not past the land's end");
        // in one piece over ground flat enough, else in no more than the tiles, and the same area whole either way
        let r = TILE_SIZE * 1.9;
        let shape = [[x - r, z - r, 0.0, 0.0], [x + r, z - r, 1.0, 0.0], [x + r, z + r, 1.0, 1.0], [x - r, z + r, 0.0, 1.0]];
        let lay = |most: f32| {
            let (mut n, mut sum) = (0, 0.0);
            drape_about(&t, &shape, &|_, _| true, most, &mut |c: &[Corner], _: &[f32]| {
                n += 1;
                sum += area(c.iter().map(|c| [c[0], c[1]])).abs();
            });
            (n, sum / (4.0 * r * r))
        };
        let (whole, parts) = (lay(2.0 * HEIGHT_STEP), lay(0.0));
        assert!(whole.0 == 1 && (2..25).contains(&parts.0), "{parts:?}");
        assert!((whole.1 - 1.0).abs() < 0.01 && (parts.1 - 1.0).abs() < 0.01, "{parts:?}");
        let out = [[x - 10.0 * TILE_SIZE, z, 0.0, 0.0]];
        assert!(!nearly_level(&t, tiles_of(&t, out.iter()), |_, _| true, 1e9), "nor off the map");
    }

    #[test]
    fn a_shadow_follows_the_shape_as_it_leans() {
        // a shape leaning right as it rises: the middles follow it, and the empty rows above take the top's
        let mut img = Rgba::new(60, 80);
        for y in 40..80usize {
            for x in 0..10usize {
                img.px[(y * 60 + x + (80 - y)) * 4 + 3] = 255;
            }
        }
        let m = middles(&outline(&img, 79), base_row(79.0, 80.0));
        assert!((m[BANDS] - 6.0).abs() < 4.0, "{m:?}");
        assert!(m[5] > m[7] + 10.0 && (m[0] - m[2]).abs() < 8.0, "{m:?}");
    }

    #[test]
    fn a_shadow_is_cut_where_the_land_ends_and_lies_on_the_slopes() {
        let mut t = Terrain { w: 8, h: 8, corner: vec![0; 81], ty: vec![0; 64], ..Default::default() };
        let (cx, cz) = t.tile_centre(3, 3);
        let r = TILE_SIZE;
        let shape = [[cx - r, cz - r, 0.0, 0.0], [cx + r, cz - r, 1.0, 0.0], [cx + r, cz + r, 1.0, 1.0], [cx - r, cz + r, 0.0, 1.0]];
        let area = |c: &[Corner]| area(c.iter().map(|c| [c[0], c[1]])).abs();
        let run = |t: &Terrain, edge: i32| {
            let (mut n, mut sum, mut right, mut top) = (0, 0.0, f32::MIN, f32::MIN);
            drape(
                t,
                &shape,
                |a, _| a <= edge,
                |c, ys| {
                    n += 1;
                    sum += area(c);
                    right = c.iter().fold(right, |m, c| m.max(c[0]));
                    top = ys.iter().fold(top, |m, &y| m.max(y));
                },
            );
            (n, sum / (r * r), right, top)
        };
        // whole on level land, cut at the edge, and in pieces with their own heights over a raised corner
        let (n, sum, ..) = run(&t, 7);
        assert!(n == 1 && (sum - 4.0).abs() < 0.01);
        let (_, sum, right, _) = run(&t, 3);
        assert!((sum - 3.0).abs() < 0.01 && right <= cx + r * 0.5 + 0.01, "{sum} {right}");
        // and at the map's own border nothing past it is looked at
        let out: Vec<Corner> = shape.iter().map(|c| [c[0] - 3.5 * r, c[1] - 3.5 * r, c[2], c[3]]).collect();
        let mut sum_out = 0.0;
        drape(&t, &out, |a, b| t.inside(a, b), |c, _| sum_out += area(c));
        assert!((sum_out / (r * r) - 1.0).abs() < 0.01, "{sum_out}");
        t.corner[4 * 9 + 4] = 2;
        let (n, sum, _, top) = run(&t, 7);
        assert!(n > 1 && (sum - 4.0).abs() < 0.01 && top > 1.0, "{n} {sum} {top}");
    }
    #[test]
    fn a_painted_shadow_keeps_only_what_has_land_behind_it() {
        let mut land = SeenLand::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let p = |x: f32, y: f32| [x, y, 0.0];
        // land from x 0 to 10, and a hill over part of it (seen twice there); a face turned away is left out
        land.add(p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0));
        land.add(p(0.0, 0.0), p(10.0, 10.0), p(0.0, 10.0));
        land.add(p(4.0, 2.0), p(8.0, 2.0), p(6.0, 6.0));
        land.add(p(10.0, 0.0), p(20.0, 10.0), p(20.0, 0.0));
        assert_eq!(land.tris.len(), 3);
        let v = |x: f32, y: f32| Vert::new(x, y, 0.0, x / 20.0, y / 20.0);
        let out = land.cut(&[v(2.0, 8.0), v(14.0, 8.0), v(14.0, 1.0), v(2.0, 1.0)]).unwrap();
        let sum: f32 = out.chunks(3).map(|t| area(t.iter().map(|v| [v.pos[0], v.pos[1]])).abs()).sum();
        assert!((sum - 8.0 * 7.0).abs() < 0.05, "{sum}");
        assert!(out.iter().all(|v| v.pos[0] <= 10.01 && (v.uv[0] - v.pos[0] / 20.0).abs() < 1e-4));
        // and a picture on land that fills the screen round it is left whole
        let p = |x: f32, y: f32| [x * CELL, y * CELL, 0.0];
        land.add(p(3.0, 3.0), p(9.0, 3.0), p(9.0, 9.0));
        land.add(p(3.0, 3.0), p(9.0, 9.0), p(3.0, 9.0));
        let v = |x: f32, y: f32| Vert::new(x * CELL, y * CELL, 0.0, 0.0, 0.0);
        assert!(land.cut(&[v(4.5, 6.5), v(6.5, 6.5), v(6.5, 4.5), v(4.5, 4.5)]).is_none());
        let v = |x: f32, y: f32| Vert::new(x, y, 0.0, 0.0, 0.0);
        // off the land altogether nothing is left
        assert!(land.cut(&[v(12.0, 8.0), v(14.0, 8.0), v(14.0, 1.0), v(12.0, 1.0)]).unwrap().is_empty());
    }
}
