//! Enhanced graphics' hills mirrored in the water (docs/ENHANCED.md, "Water reflections"): the land that rises behind water is
//! drawn mirrored into the reflections' target (fx_reflect.rs), under the trees and buildings, in the ground's own pictures.
//!
//! The camera looks down at about 40 degrees, and the game's hills rise far less steeply than that: a true mirror would
//! show none of them. So the land behind the water is drawn as somebody low by the shore sees it, as the buildings' walls
//! are: what rises is drawn nearer to the bank ([`pulled`]), more so the higher it rises, until its height counts and not how
//! far back it is. Level land is left where it is, so a course without hills looks as it did. What stands on a hill is moved
//! with it ([`App::fx_hill_spot`]).
use crate::app::App;
use crate::fx_reflect::Mirror;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use miniquad::TextureId;
use sg_core::terrain::{Terrain, HEIGHT_STEP, TILE_SIZE};
use std::cell::RefCell;
use std::collections::HashMap;

/// How far behind the bank (world units along the ground) land is still mirrored; it fades over the last third.
const REACH: f32 = 12.0 * TILE_SIZE;
/// How much of the distance behind the bank is left where the land is drawn nearer in full.
const LEFT: f32 = 0.02;
/// World units the land is drawn nearer for each it rises above the bank, at most.
const PER_RISE: f32 = 12.0;
/// How much higher than it is the land is mirrored, as a part of its rise: the bank's own rocks and sand lie over the first
/// of the water and would hide the lower hills.
const HIGHER: f32 = 0.6;
/// The rise above the bank from which land counts as a hill, and where it does in full.
const HILL: (f32, f32) = (0.9 * HEIGHT_STEP, 2.5 * HEIGHT_STEP);
/// How strongly the water shows the hills: less than what stands by the shore.
const STRENGTH: f32 = 0.78;
/// How much of that is left at a hill's top, where the ripples break its outline up.
const TOP: f32 = 0.65;

/// A piece of mirrored land.
struct Piece {
    v: [Vert; 3],
    /// Where its corners are on the ground itself, for the light there.
    from: [(f32, f32); 3],
    /// Which way round it lies on the ground (the sign of its area from above), 0 for the bank's own face.
    turn: f32,
}

/// The mirrored land of a tile.
struct Tile {
    /// How far away its row is (the farthest is drawn first), and its picture.
    row: i32,
    tex: TextureId,
    pieces: Vec<Piece>,
}

#[derive(Default)]
pub(crate) struct Hills {
    /// The direction towards the viewer along the ground; (0, 0) while no hills are wanted.
    towards: (f32, f32),
    tiles: Vec<Tile>,
    /// Which tiles stand behind water with a hill in the same place across the view.
    on: Vec<bool>,
    /// The highest rise behind each stretch of bank met so far, by the bank's place.
    peaks: RefCell<HashMap<(i32, i32), f32>>,
}

/// Where a point behind water lies in it: the water's level, how far it is drawn nearer to the bank, and how much it shows.
#[derive(Clone, Copy)]
struct Spot {
    level: f32,
    nearer: f32,
    /// How much higher it is mirrored than it is.
    higher: f32,
    shown: f32,
    /// How much fainter it is for its height on the hill.
    faint: f32,
    /// How far behind the bank the point is, and the bank's own height.
    back: f32,
    bank: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much nearer to the bank a point is drawn that lies `back` behind it and `rise` above it.
fn pulled(back: f32, rise: f32) -> f32 {
    (back * (1.0 - LEFT)).min(PER_RISE * rise.max(0.0))
}

fn is_water(t: &Terrain, (a, b): (i32, i32)) -> bool {
    t.type_at(a, b) == sg_core::course::t::WATER as i32
}

/// The first water from `p` in the direction `dir`: how far off it begins, and its tile. None when there is none within
/// `REACH` on the course.
fn first_water(t: &Terrain, p: (f32, f32), dir: (f32, f32)) -> Option<(f32, (i32, i32))> {
    let (mut a, mut b) = t.tile_of(p.0, p.1);
    let side = |n: i32| -(n as f32) * TILE_SIZE * 0.5;
    // the way to the next tile's edge, and from one to the next
    let next = |p: f32, side: f32, tile: i32, d: f32| {
        let edge = side + (tile + (d > 0.0) as i32) as f32 * TILE_SIZE;
        if d.abs() < 1e-4 {
            f32::MAX
        } else {
            (edge - p) / d
        }
    };
    let mut gone = 0.0;
    while gone <= REACH && t.inside(a, b) {
        if is_water(t, (a, b)) {
            return Some((gone, (a, b)));
        }
        let (x, z) = (next(p.0, side(t.w), a, dir.0), next(p.1, side(t.h), b, dir.1));
        if x < z {
            a += dir.0.signum() as i32;
        } else {
            b += dir.1.signum() as i32;
        }
        gone = x.min(z).max(0.0);
    }
    None
}

/// The highest the land rises above `bank` going away from the water at `p`, until the next water.
fn peak(t: &Terrain, p: (f32, f32), away: (f32, f32), bank: f32) -> f32 {
    let step = TILE_SIZE * 0.5;
    let mut high = 0.0f32;
    for k in 1..=(REACH / step) as i32 {
        let q = (p.0 + away.0 * step * k as f32, p.1 + away.1 * step * k as f32);
        let tile = t.tile_of(q.0, q.1);
        if !t.inside(tile.0, tile.1) || is_water(t, tile) {
            break;
        }
        // (far off it fades, and so must what it does to the land before it)
        high = high.max((t.height_at(q.0, q.1) - bank) * far(step * k as f32));
    }
    high
}

/// How much land `back` behind the bank shows.
fn far(back: f32) -> f32 {
    1.0 - smooth(REACH * 0.66, REACH, back)
}

/// A triangle cut in two along the line through its middle corner towards the viewer (`across`: a corner's place across the
/// view), so that neither part reaches over a corner of the shore, which lies on the tiles' own points.
fn split(v: [Vert; 3], across: impl Fn(&Vert) -> f32) -> Vec<[Vert; 3]> {
    let mut o = [0, 1, 2];
    o.sort_by(|&a, &b| across(&v[a]).total_cmp(&across(&v[b])));
    let (lo, mid, hi) = (across(&v[o[0]]), across(&v[o[1]]), across(&v[o[2]]));
    if mid - lo < 1.0 || hi - mid < 1.0 {
        return vec![v];
    }
    let k = (mid - lo) / (hi - lo);
    let (a, b) = (v[o[0]], v[o[2]]);
    let mix = |p: f32, q: f32| p + (q - p) * k;
    let mut cut = a;
    cut.pos = std::array::from_fn(|i| mix(a.pos[i], b.pos[i]));
    cut.uv = std::array::from_fn(|i| mix(a.uv[i], b.uv[i]));
    cut.normal = std::array::from_fn(|i| mix(a.normal[i], b.normal[i]));
    // (each half keeps the triangle's own way round)
    let with = |out: usize| std::array::from_fn(|i| if i == out { cut } else { v[i] });
    vec![with(o[0]), with(o[2])]
}

impl Hills {
    /// Where the point `p`, `y` high, lies in the water. `inside` is a point of the same piece of ground: at a corner of the
    /// shore the bank before `p` depends on which side of it is meant.
    fn spot(&self, t: &Terrain, mixed: &[bool], p: (f32, f32), y: f32, inside: (f32, f32)) -> Option<Spot> {
        let q = (p.0 + (inside.0 - p.0) * 0.01, p.1 + (inside.1 - p.1) * 0.01);
        let (back, tile) = first_water(t, q, self.towards)?;
        if mixed.get(t.tile_index(tile.0, tile.1)).copied().unwrap_or(false) {
            return None;
        }
        let away = (-self.towards.0, -self.towards.1);
        let edge = (q.0 - away.0 * (back - 1.0), q.1 - away.1 * (back - 1.0));
        let (cx, cz) = t.tile_centre(tile.0, tile.1);
        let level = t.height_at(cx, cz);
        let bank = t.height_at(edge.0, edge.1).max(level);
        let key = ((edge.0 * 0.5).round() as i32, (edge.1 * 0.5).round() as i32);
        let peak = *self.peaks.borrow_mut().entry(key).or_insert_with(|| peak(t, edge, away, bank));
        let shown = smooth(HILL.0, HILL.1, peak);
        let faint = 1.0 - (1.0 - TOP) * smooth(0.3, 1.0, (y - bank) / peak.max(1.0));
        Some(Spot {
            level,
            nearer: pulled(back, y - bank) * shown,
            higher: HIGHER * (y - bank).max(0.0) * shown,
            shown: shown * far(back),
            faint,
            back,
            bank,
        })
    }

    /// Whether anything of land tile `at` is mirrored as a hill. Water and land lie on the same tiles, so some of the lines
    /// from its middle and from its corners to either side meet whatever water is before it.
    fn stands_behind(&self, t: &Terrain, mixed: &[bool], at: (i32, i32)) -> bool {
        if is_water(t, at) {
            return false;
        }
        let c = t.tile_centre(at.0, at.1);
        let h = 0.49 * TILE_SIZE;
        [(0.0, 0.0), (-h, -h), (h, -h), (-h, h), (h, h)].iter().any(|d| {
            let p = (c.0 + d.0, c.1 + d.1);
            self.spot(t, mixed, p, 0.0, c).is_some_and(|s| s.shown > 0.0)
        })
    }

    /// Keeps the mirrored land of tile (x, y), whose ground is `verts` (triangles) in the picture `tex`.
    fn keep(&mut self, t: &Terrain, mixed: &[bool], (x, y): (i32, i32), tex: TextureId, verts: &[Vert]) {
        let towards = self.towards;
        let mut pieces = Vec::new();
        for tri in verts.chunks_exact(3) {
            for v in split([tri[0], tri[1], tri[2]], |v| v.pos[0] * towards.1 - v.pos[2] * towards.0) {
                let middle = ((v[0].pos[0] + v[1].pos[0] + v[2].pos[0]) / 3.0, (v[0].pos[2] + v[1].pos[2] + v[2].pos[2]) / 3.0);
                let spots = v.map(|v| self.spot(t, mixed, (v.pos[0], v.pos[2]), v.pos[1], middle));
                let [Some(a), Some(b), Some(c)] = spots else { continue };
                let spots = [a, b, c];
                if spots.iter().all(|s| s.shown <= 0.0) {
                    continue;
                }
                let laid = |i: usize, y: f32| {
                    let (mut o, s) = (v[i], spots[i]);
                    o.pos = [o.pos[0] + towards.0 * s.nearer, 2.0 * s.level - y, o.pos[2] + towards.1 * s.nearer];
                    o.color = [1.0, 1.0, 1.0, s.shown * s.faint];
                    o
                };
                let area =
                    (v[1].pos[0] - v[0].pos[0]) * (v[2].pos[2] - v[0].pos[2]) - (v[2].pos[0] - v[0].pos[0]) * (v[1].pos[2] - v[0].pos[2]);
                let from = v.map(|v| (v.pos[0], v.pos[2]));
                pieces.push(Piece { v: std::array::from_fn(|i| laid(i, v[i].pos[1] + spots[i].higher)), from, turn: area.signum() });
                // the bank's own face, from its edge down to the water
                let edge: Vec<usize> = (0..3).filter(|&i| spots[i].back < 2.0).collect();
                if let [i, j] = edge[..] {
                    if spots[i].bank.max(spots[j].bank) > spots[i].level + 0.5 {
                        let dark = |mut v: Vert| {
                            v.color = [0.7, 0.66, 0.6, v.color[3]];
                            v
                        };
                        let (top, foot) =
                            ([i, j].map(|i| dark(laid(i, v[i].pos[1] + spots[i].higher))), [i, j].map(|i| dark(laid(i, spots[i].level))));
                        pieces.push(Piece { v: [top[0], top[1], foot[1]], from: [from[i], from[j], from[j]], turn: 0.0 });
                        pieces.push(Piece { v: [top[0], foot[1], foot[0]], from: [from[i], from[j], from[i]], turn: 0.0 });
                    }
                }
            }
        }
        if !pieces.is_empty() {
            let row = -(x as f32 * towards.0.signum() + y as f32 * towards.1.signum()) as i32;
            self.tiles.push(Tile { row, tex, pieces });
        }
    }
}

impl App {
    /// Before the ground is built again (rebuild_batches): the hills are found anew.
    pub(crate) fn fx_hills_begin(&mut self) {
        self.fx.hills = Hills::default();
        if !crate::fx::active() || !crate::fx::settings().reflections {
            return;
        }
        self.fx_water_near();
        // (SG_FX_NO_HILLS=1: without them, for comparisons)
        if std::env::var_os("SG_FX_NO_HILLS").is_some() {
            return;
        }
        let rot = crate::fx::view_rotation(self);
        let l = rot[2].hypot(rot[10]).max(1e-6);
        self.fx.hills.towards = (rot[2] / l, rot[10] / l);
        let t = &self.terrain;
        // (level land has none, and most courses' water has level land behind it)
        if t.corner.iter().all(|c| *c == t.corner[0]) || !t.ty.contains(&sg_core::course::t::WATER) {
            self.fx.hills.on = vec![false; t.ty.len()];
            return;
        }
        let on = (0..t.ty.len() as i32).map(|k| self.fx.hills.stands_behind(t, &self.fx.water_mixed, (k % t.w, k / t.w))).collect();
        self.fx.hills.on = on;
    }

    /// Whether the hills are looked for (and so are to be found again when the view turns).
    pub(crate) fn fx_hills_wanted(&self) -> bool {
        !self.fx.hills.on.is_empty() && self.fx.has_water()
    }

    /// A tile of the ground as it is built, in one picture: its mirrored land is kept when it stands behind water.
    pub(crate) fn fx_hills_tile(&mut self, x: i32, y: i32, tex: TextureId, verts: &[Vert]) {
        if !self.fx.hills.on.get(self.terrain.tile_index(x, y)).copied().unwrap_or(false) {
            return;
        }
        self.fx.hills.keep(&self.terrain, &self.fx.water_mixed, (x, y), tex, verts);
    }

    /// The hills are all found: from the farthest row to the nearest, those of a row by picture.
    pub(crate) fn fx_hills_end(&mut self) {
        let mut seen: Vec<TextureId> = Vec::new();
        let mut order = |tex: TextureId| {
            seen.iter().position(|&s| s == tex).unwrap_or_else(|| {
                seen.push(tex);
                seen.len() - 1
            })
        };
        self.fx.hills.tiles.sort_by_cached_key(|t| (std::cmp::Reverse(t.row), order(t.tex)));
    }

    /// How much of the hills shows: none while the smooth camera turns to another side, for which they are laid out.
    fn fx_hills_settled(&self) -> f32 {
        1.0 - smooth(2.0, 20.0, (self.view_rot() - self.rot).abs())
    }

    /// Whether any hills are mirrored now.
    pub(crate) fn fx_hills_on(&self) -> bool {
        !self.fx.hills.tiles.is_empty() && self.fx_hills_settled() > 0.0
    }

    /// Something standing at (x, z), `y` high, on a mirrored hill: how it is mirrored (`shown` fades it with its hill).
    pub(crate) fn fx_hill_spot(&self, x: f32, y: f32, z: f32) -> Option<Mirror> {
        let (a, b) = self.terrain.tile_of(x, z);
        if !self.terrain.inside(a, b) || !self.fx.hills.on.get(self.terrain.tile_index(a, b)).copied().unwrap_or(false) {
            return None;
        }
        let k = self.fx_hills_settled();
        let s = self.fx.hills.spot(&self.terrain, &self.fx.water_mixed, (x, z), y, (x, z))?;
        let (n, d) = (s.nearer * k, self.fx.hills.towards);
        Some(Mirror { level: s.level, moved: (d.0 * n, d.1 * n), higher: s.higher * k, shown: s.shown * k })
    }

    /// The ground's shadows and hollows at (x, z) as the light map has them: how much sun it gets, and its shade.
    fn fx_ground_shade(&self, x: f32, z: f32) -> (f32, f32) {
        let s = crate::fx::settings();
        let Some(img) = &self.fx.lm_picture else { return (1.0, 1.0) };
        let [x0, z0, w, h] = self.fx.lm_rect;
        let to = |p: f32, n: u32| (p * n as f32 - 0.5).clamp(0.0, n as f32 - 1.0);
        let (u, v) = (to((x - x0) * w, img.w), to((z - z0) * h, img.h));
        let at = |c: usize| {
            let px = |i: f32, j: f32| {
                let (i, j) = ((i as usize).min(img.w as usize - 1), (j as usize).min(img.h as usize - 1));
                img.px[(j * img.w as usize + i) * 4 + c] as f32 / 255.0
            };
            let (i, j) = (u.floor(), v.floor());
            let (a, b) = (u - i, v - j);
            let row = |j: f32| px(i, j) * (1.0 - a) + px(i + 1.0, j) * a;
            row(j) * (1.0 - b) + row(j + 1.0) * b
        };
        let sun = if s.shadows { 1.0 - 0.62 * self.fx.atmos.shadow * (1.0 - at(0)) } else { 1.0 };
        (sun * self.fx_cloud_sun(x, z), if s.occlusion { at(1) } else { 1.0 })
    }

    /// Draws the hills into the reflections' target, `lit` being the ground's light and `light_w` where it comes from.
    pub(crate) fn fx_hills_draw(&self, g: &mut Gfx, u: &Uniforms, lit: &Uniforms, light_w: [f32; 3], eye_w: [f32; 3]) {
        let a = &self.fx.atmos;
        let strength = STRENGTH * self.fx_hills_settled();
        let autumn = 0.32 * a.season.autumn.max(a.parched);
        let snow = 0.85 * smooth(0.1, 0.7, a.snow);
        let m = &u.mvp;
        let at = |p: [f32; 3]| {
            let row = |k: usize| m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k];
            (row(0), row(1))
        };
        // which way round the ground itself lies on the screen
        let (o, x, z) = (at([0.0; 3]), at([1.0, 0.0, 0.0]), at([0.0, 0.0, 1.0]));
        let ground = ((x.0 - o.0) * (z.1 - o.1) - (z.0 - o.0) * (x.1 - o.1)).signum();
        let half: [f32; 3] = std::array::from_fn(|c| light_w[c] + eye_w[c]);
        let len = half.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
        let half = half.map(|c| c / len);
        let (mut out, mut white) = (Vec::new(), Vec::new());
        for t in &self.fx.hills.tiles {
            out.clear();
            white.clear();
            for p in &t.pieces {
                let s = p.v.map(|v| at(v.pos));
                if s.iter().all(|s| s.0 < -1.05)
                    || s.iter().all(|s| s.0 > 1.05)
                    || s.iter().all(|s| s.1 < -1.2)
                    || s.iter().all(|s| s.1 > 1.05)
                {
                    continue;
                }
                // land that rises going back faces the viewer in the water; the rest is hidden behind it
                let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
                if p.turn != 0.0 && area * p.turn * ground >= 0.0 {
                    continue;
                }
                for (mut v, from) in p.v.into_iter().zip(p.from) {
                    let (sun, shade) = self.fx_ground_shade(from.0, from.1);
                    let n = v.normal;
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let dot = |w: [f32; 3]| ((n[0] * w[0] + n[1] * w[1] + n[2] * w[2]) / l).max(0.0);
                    let (d, h) = (dot(light_w), dot(half).powf(13.0));
                    let alpha = v.color[3] * strength;
                    // (the ground's own light, fx_glsl.rs `light`)
                    let light: [f32; 3] = std::array::from_fn(|c| {
                        let dir = 0.8 * lit.light_dif[c] * d + lit.light_spec[c] * h;
                        ((0.04 + 0.2 * lit.light_amb[c] + dir * sun) * shade).min(1.0)
                    });
                    let year = [1.0 + 0.1 * autumn, 1.0, 1.0 - 0.4 * autumn];
                    v.color = std::array::from_fn(|c| if c < 3 { (v.color[c] * light[c] * year[c] * 0.95).min(1.0) } else { alpha });
                    out.push(v);
                    if snow > 0.0 {
                        v.color = [0.92 * light[0], 0.95 * light[1], light[2], snow * alpha];
                        white.push(v);
                    }
                }
            }
            if !out.is_empty() {
                g.tris(Mode::Flat, Some(t.tex), u, &out);
            }
            if !white.is_empty() {
                g.tris(Mode::Flat, None, u, &white);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level grass with a pond in its middle, and a hill of `levels` behind it as seen from the south east.
    fn course(levels: i8) -> Terrain {
        let mut t = Terrain::demo_course(30, 30, 1);
        t.ty.fill(6);
        t.corner.fill(0);
        t.tile_corner.clear();
        t.steps.clear();
        for y in 14..18 {
            for x in 14..18 {
                let i = t.tile_index(x, y);
                t.ty[i] = sg_core::course::t::WATER;
            }
        }
        for y in 6..13i32 {
            for x in 6..13i32 {
                let far = (x - 9).abs().max((y - 9).abs()) as i8;
                t.corner[(y * 31 + x) as usize] = (levels - far).max(0);
            }
        }
        t
    }

    fn hills(t: &Terrain) -> Hills {
        let k = std::f32::consts::FRAC_1_SQRT_2;
        Hills { towards: (k, k), on: vec![false; t.ty.len()], ..Default::default() }
    }

    #[test]
    fn the_bank_is_found_before_a_point() {
        let t = course(0);
        let k = std::f32::consts::FRAC_1_SQRT_2;
        let (x, z) = t.tile_centre(12, 13);
        let (d, tile) = first_water(&t, (x, z), (k, k)).unwrap();
        // over the edge of 13, 14 and on into the pond's first column
        assert_eq!(tile, (14, 15));
        assert!((d - 1.5 * TILE_SIZE / k).abs() < 0.1, "{d}");
        assert!(first_water(&t, (x, z), (-k, -k)).is_none());
    }

    #[test]
    fn a_hill_is_drawn_nearer_and_level_land_is_not() {
        let t = course(4);
        let h = hills(&t);
        let top = t.tile_centre(9, 9);
        let y = t.height_at(top.0, top.1);
        let s = h.spot(&t, &[], top, y, top).unwrap();
        assert!(s.shown > 0.9 && s.nearer > 0.5 * s.back, "{} of {}", s.nearer, s.back);
        // level land before the hill stays, and so does all of a level course
        let foot = t.tile_centre(13, 13);
        assert_eq!(h.spot(&t, &[], foot, 0.0, foot).unwrap().nearer, 0.0);
        let level = course(0);
        let s = hills(&level).spot(&level, &[], top, 0.0, top).unwrap();
        assert_eq!((s.nearer, s.shown), (0.0, 0.0));
    }

    #[test]
    fn a_cut_triangle_keeps_its_place_and_its_way_round() {
        let v = [Vert::new(0.0, 0.0, 0.0, 0.0, 0.0), Vert::new(50.0, 0.0, 50.0, 0.0, 0.0), Vert::new(100.0, 9.0, 0.0, 1.0, 0.0)];
        let area = |v: &[Vert; 3]| {
            (v[1].pos[0] - v[0].pos[0]) * (v[2].pos[2] - v[0].pos[2]) - (v[2].pos[0] - v[0].pos[0]) * (v[1].pos[2] - v[0].pos[2])
        };
        let parts = split(v, |v| v.pos[0]);
        assert_eq!(parts.len(), 2);
        assert!((parts.iter().map(area).sum::<f32>() - area(&v)).abs() < 1e-2);
        assert!(parts.iter().all(|p| area(p).signum() == area(&v).signum()));
        assert_eq!(split(v, |v| v.pos[2]).len(), 1);
    }
}
