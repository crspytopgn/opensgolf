//! The Curved ground extra's flower beds (`Extras::curves`). The original builds a bed of one picture a tile, so a bed laid
//! at a slant has an edge like a saw. Here tiles that join make one bed with a flowing edge (sg_core::curves): inside it lie
//! the flowers of the original's piece for a tile in the middle of a bed, and along its edge, whichever way that runs, the
//! original's straight edge, petals, hedge or wall, the one of the four that faces nearest. Nothing is stretched.
//!
//! The result is one picture lying on the ground for each bed and view, kept until the bed, the view or the art changes.

use crate::app::{App, GlSprite, Prop};
use sg_core::assets::Rgba;
use sg_core::curves::{Hood, Kind};
use sg_core::decor::Draw;
use sg_core::sprites::{Frame, Sprite};
use sg_core::terrain::{TILE_SIZE, TT_FAIRWAY, TT_WOODS};
use std::collections::HashMap;

/// Half a tile's width and height in a sprite's pixels, and how many of them a world unit of height takes.
const HALF_W: f32 = 32.0;
const HALF_H: f32 = 20.0;
const UP: f32 = 0.353;
/// How far into a bed, in tiles, its edge's picture reaches.
const EDGE: f32 = 0.50;
/// The bed's shape is worked out every this many pixels and goes evenly in between.
const STEP: usize = 2;
/// The largest picture made, in texels each way.
const LARGEST: f32 = 4096.0;

/// A bed tile: its tile, piece, and look (the beds of one look join).
#[derive(Clone, Debug)]
pub struct Bed {
    pub a: i32,
    pub b: i32,
    pub draw: Draw,
    pub look: (u8, i32),
}

/// The pictures in use.
#[derive(Default)]
pub struct Beds {
    made: Vec<Made>,
    /// The looks' pictures of the present view: by shape, palette and quarter.
    patches: HashMap<(u8, u8, i32), Patches>,
    /// Whether the objects were last added with the extra on.
    on: bool,
    /// Textures of pictures no longer in use.
    pub old: Vec<miniquad::TextureId>,
}

struct Made {
    key: u64,
    sprite: usize,
    used: bool,
}

impl Beds {
    /// The sprites are loaded again (another theme, other art).
    pub fn forget(&mut self) {
        self.made.clear();
        self.patches.clear();
        self.on = false;
    }
}

/// Beds that join side to side and look alike (those that touch by a corner stay two, as in the original).
fn groups(beds: &[Bed]) -> Vec<Vec<usize>> {
    let at: HashMap<(i32, i32), usize> = beds.iter().enumerate().map(|(i, b)| ((b.a, b.b), i)).collect();
    let mut seen = vec![false; beds.len()];
    let mut out = Vec::new();
    for i in 0..beds.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut g = vec![i];
        let mut k = 0;
        while k < g.len() {
            let t = &beds[g[k]];
            for (da, db) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(&j) = at.get(&(t.a + da, t.b + db)) {
                    if !seen[j] && beds[j].look == t.look {
                        seen[j] = true;
                        g.push(j);
                    }
                }
            }
            k += 1;
        }
        out.push(g);
    }
    out
}

/// The curves' ground round each tile of a bed and beside it; and for a tile in a straight row one tile wide, or at the end
/// of one, how far the row goes on from its middle (least and most along a, then along b): it keeps its width there and
/// gets a round end.
type Hoods = HashMap<(i32, i32), (Hood, Option<[f32; 4]>)>;

fn hoods(on: &impl Fn(i32, i32) -> bool, tiles: impl Iterator<Item = (i32, i32)>) -> Hoods {
    let at = |x, y| Some(if on(x, y) { TT_WOODS } else { TT_FAIRWAY });
    let mut out = HashMap::new();
    for (a, b) in tiles {
        for d in 0..9 {
            let (x, y) = (a + d % 3 - 1, b + d / 3 - 1);
            out.entry((x, y)).or_insert_with(|| {
                let go = |dx: i32, dy: i32| on(x + dx, y + dy) as u8 as f32 * 0.5;
                let row = [-go(-1, 0), go(1, 0), -go(0, -1), go(0, 1)];
                let (a, b) = (row[1] - row[0], row[3] - row[2]);
                (Hood::new(at, x, y), (on(x, y) && a * b == 0.0).then_some(row))
            });
        }
    }
    out
}

/// How far a point is inside the curved bed, or outside it.
fn curved(hoods: &Hoods, x: f32, y: f32) -> f32 {
    let t = (x.floor() as i32, y.floor() as i32);
    let Some((h, _)) = hoods.get(&t) else { return -2.0 };
    if !h.mixed {
        return if h.own() == Kind::Woods { 2.0 } else { -2.0 };
    }
    let f = h.field_fine(x - t.0 as f32, y - t.1 as f32).hit();
    let mut c = if f.on == Kind::Woods { f.dist.min(2.0) } else { -f.dist.min(2.0) };
    for d in 0..9 {
        let e = (t.0 + d % 3 - 1, t.1 + d / 3 - 1);
        if let Some((_, Some(row))) = hoods.get(&e) {
            let (dx, dy) = (x - e.0 as f32 - 0.5, y - e.1 as f32 - 0.5);
            let (dx, dy) = (dx - dx.clamp(row[0], row[1]), dy - dy.clamp(row[2], row[3]));
            let round = 0.47 - (dx * dx + dy * dy).sqrt();
            // run together where they meet
            let k = (0.14 - (c - round).abs()).max(0.0) / 0.14;
            c = c.max(round) + k * k * 0.035;
        }
    }
    c
}

/// Colour over colour, each its own alpha.
fn over(to: &mut [f32; 4], c: [f32; 4]) {
    let a = c[3] + to[3] * (1.0 - c[3]);
    if a > 0.0 {
        for k in 0..3 {
            to[k] = (c[k] * c[3] + to[k] * to[3] * (1.0 - c[3])) / a;
        }
    }
    to[3] = a;
}

fn px(img: &Rgba, x: i32, y: i32) -> [f32; 4] {
    if x < 0 || y < 0 || x >= img.w as i32 || y >= img.h as i32 {
        return [0.0; 4];
    }
    let o = ((y * img.w as i32 + x) * 4) as usize;
    let p = &img.px[o..o + 4];
    [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32 / 255.0]
}

/// A picture's colour at a point in texels, smooth between them.
fn between(img: &Rgba, x: f32, y: f32) -> [f32; 4] {
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (u, v) = (fx - x0, fy - y0);
    let mut s = [0.0f32; 4];
    for (dx, dy, w) in [(0, 0, (1.0 - u) * (1.0 - v)), (1, 0, u * (1.0 - v)), (0, 1, (1.0 - u) * v), (1, 1, u * v)] {
        let p = px(img, x0 as i32 + dx, y0 as i32 + dy);
        for k in 0..3 {
            s[k] += p[k] * p[3] * w;
        }
        s[3] += p[3] * w;
    }
    if s[3] > 0.0 {
        (0..3).for_each(|k| s[k] /= s[3]);
    }
    s
}

/// A piece's picture on a canvas: its top left corner there in pixels, and texels a pixel.
struct Piece {
    img: Rgba,
    x: f32,
    y: f32,
    scale: f32,
    shadow: bool,
}

/// Pieces laid on a `w` x `h` canvas, `scale` texels a pixel: far to near, their shadows over them, as the course draws what
/// lies flat.
fn lay(pieces: &[Piece], w: usize, h: usize, scale: f32) -> Rgba {
    let (w, h) = ((w as f32 * scale) as usize, (h as f32 * scale) as usize);
    let mut flat = vec![[0.0f32; 4]; w * h];
    for shadow in [false, true] {
        for p in pieces.iter().filter(|p| p.shadow == shadow) {
            let (x0, y0) = ((p.x * scale).floor().max(0.0) as usize, (p.y * scale).floor().max(0.0) as usize);
            let (pw, ph) = (p.img.w as f32 / p.scale * scale, p.img.h as f32 / p.scale * scale);
            let (x1, y1) = (((p.x * scale + pw).ceil().max(0.0) as usize).min(w), ((p.y * scale + ph).ceil().max(0.0) as usize).min(h));
            for y in y0..y1 {
                for x in x0..x1 {
                    let u = ((x as f32 + 0.5) / scale - p.x) * p.scale;
                    let v = ((y as f32 + 0.5) / scale - p.y) * p.scale;
                    let q = if scale > 1.0 { between(&p.img, u, v) } else { px(&p.img, u.floor() as i32, v.floor() as i32) };
                    if q[3] > 0.0 {
                        over(&mut flat[y * w + x], q);
                    }
                }
            }
        }
    }
    Rgba {
        w: w as u32,
        h: h as u32,
        px: flat.iter().flat_map(|p| [p[0].round() as u8, p[1].round() as u8, p[2].round() as u8, (p[3] * 255.0).round() as u8]).collect(),
    }
}

/// A look's pictures (shape and colour, one view): a middle stretch of bed and the four straight edges, the bed lying
/// towards +a, -a, +b and -b of them. Each is `PATCH` tiles across, its middle tile's corner of least a and b at the point
/// `mid` in pixels; all repeat every tile along themselves.
pub struct Patches {
    pics: [Rgba; 5],
    mid: [f32; 2],
    scale: f32,
    /// The look has openings of its own (the sinuous one): else what shows through between two pieces is filled.
    open: bool,
}

const PATCH: i32 = 5;
const INWARD: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// What lies at a node of the canvas: the point of the course in tiles, how far inside the bed it is, and the way in.
#[derive(Clone, Copy)]
struct Node {
    at: [f32; 2],
    deep: f32,
    way: [f32; 2],
}

/// The canvas: its corner in pixels from the tile grid's corner and its size, and the view.
struct Canvas<'a> {
    quarter: i32,
    x: f32,
    y: f32,
    w: usize,
    h: usize,
    ground: &'a dyn Fn(f32, f32) -> f32,
}

/// A point of the course in tiles on the flat screen, in pixels, by the view's quarter turns.
fn to_screen(quarter: i32, a: f32, b: f32) -> [f32; 2] {
    let (a, b) = match quarter.rem_euclid(4) {
        0 => (a, b),
        1 => (b, -a),
        2 => (-a, -b),
        _ => (-b, a),
    };
    [HALF_W * (a + b), HALF_H * (b - a)]
}

fn from_screen(quarter: i32, x: f32, y: f32) -> [f32; 2] {
    let (u, v) = (x / HALF_W, y / HALF_H);
    let (a, b) = ((u - v) * 0.5, (u + v) * 0.5);
    match quarter.rem_euclid(4) {
        0 => [a, b],
        1 => [-b, a],
        2 => [-a, -b],
        _ => [b, -a],
    }
}

/// Smooth noise, -1..1.
fn noise(x: f32, y: f32) -> f32 {
    let h = |a: f32, b: f32| {
        let n = (a as i32 as u32).wrapping_mul(374761393).wrapping_add((b as i32 as u32).wrapping_mul(668265263));
        let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 32767.5 - 1.0
    };
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - ix), s(y - iy));
    let r = |y: f32| h(ix, y) * (1.0 - u) + h(ix + 1.0, y) * u;
    r(iy) * (1.0 - v) + r(iy + 1.0) * v
}

impl Canvas<'_> {
    fn nodes(&self, hoods: &Hoods) -> Vec<Option<Node>> {
        let (nw, nh) = (self.w / STEP + 2, self.h / STEP + 2);
        let mut out = vec![None; nw * nh];
        for j in 0..nh {
            for i in 0..nw {
                let (x, y) = (self.x + (i * STEP) as f32, self.y + (j * STEP) as f32);
                // the ground under the pixel: it stands higher on the screen the higher it lies
                let mut p = from_screen(self.quarter, x, y);
                for _ in 0..3 {
                    p = from_screen(self.quarter, x, y + (self.ground)(p[0], p[1]) * UP);
                }
                let deep = curved(hoods, p[0], p[1]);
                if deep < -0.6 {
                    continue;
                }
                const E: f32 = 0.06;
                let way = if deep < EDGE + 0.3 {
                    [
                        curved(hoods, p[0] + E, p[1]) - curved(hoods, p[0] - E, p[1]),
                        curved(hoods, p[0], p[1] + E) - curved(hoods, p[0], p[1] - E),
                    ]
                } else {
                    [0.0, 0.0]
                };
                out[j * nw + i] = Some(Node { at: p, deep, way });
            }
        }
        out
    }
}

/// A bed's picture, `scale` texels a pixel. `colour` gives the pictures for a point of the bed.
fn draw<'p>(c: &Canvas, nodes: &[Option<Node>], scale: f32, colour: &(dyn Fn(f32, f32) -> Option<&'p Patches> + Sync)) -> Rgba {
    let (w, h) = ((c.w as f32 * scale) as usize, (c.h as f32 * scale) as usize);
    let (nw, quarter) = (c.w / STEP + 2, c.quarter);
    let row = |y: usize, out: &mut [u8]| {
        let gy = (y as f32 + 0.5) / scale / STEP as f32;
        let (j, v) = (gy as usize, gy.fract());
        for x in 0..w {
            let gx = (x as f32 + 0.5) / scale / STEP as f32;
            let (i, u) = (gx as usize, gx.fract());
            let n = [nodes[j * nw + i], nodes[j * nw + i + 1], nodes[(j + 1) * nw + i], nodes[(j + 1) * nw + i + 1]];
            let [Some(n0), Some(n1), Some(n2), Some(n3)] = n else { continue };
            let m = |f: &dyn Fn(&Node) -> f32| (f(&n0) * (1.0 - u) + f(&n1) * u) * (1.0 - v) + (f(&n2) * (1.0 - u) + f(&n3) * u) * v;
            let (a, b, deep) = (m(&|n| n.at[0]), m(&|n| n.at[1]), m(&|n| n.deep));
            let Some(p) = colour(a, b) else { continue };
            // the point of the patch's middle tile that shows here
            let (k, s) = if deep > EDGE + 0.10 * noise(a * 7.0, b * 7.0) {
                (4, [a.rem_euclid(1.0), b.rem_euclid(1.0)])
            } else {
                let (wa, wb) = (m(&|n| n.way[0]), m(&|n| n.way[1]));
                // a slanting edge keeps to one of the two straight ones it lies between
                if wa.abs() * 1.3 > wb.abs() {
                    if wa > 0.0 {
                        (0, [deep, b.rem_euclid(1.0)])
                    } else {
                        (1, [1.0 - deep, b.rem_euclid(1.0)])
                    }
                } else if wb > 0.0 {
                    (2, [a.rem_euclid(1.0), deep])
                } else {
                    (3, [a.rem_euclid(1.0), 1.0 - deep])
                }
            };
            let pick = |k: usize, s: [f32; 2]| {
                let q = to_screen(quarter, s[0], s[1]);
                let (sx, sy) = ((q[0] + p.mid[0]) * p.scale, (q[1] + p.mid[1]) * p.scale);
                if p.scale > 1.0 {
                    between(&p.pics[k], sx, sy)
                } else {
                    px(&p.pics[k], sx.floor() as i32, sy.floor() as i32)
                }
            };
            let mut q = pick(k, s);
            if q[3] < 0.99 && deep > 0.3 && !p.open {
                let mut under = pick(4, [(a + 0.5).rem_euclid(1.0), (b + 0.5).rem_euclid(1.0)]);
                over(&mut under, q);
                q = under;
            }
            let o = x * 4;
            for k in 0..3 {
                out[o + k] = q[k].round().clamp(0.0, 255.0) as u8;
            }
            out[o + 3] = (q[3] * 255.0).round() as u8;
        }
    };
    let mut out = Rgba::new(w as u32, h as u32);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16);
        let rows = h.div_ceil(hands).max(1);
        std::thread::scope(|sc| {
            for (k, part) in out.px.chunks_mut(rows * w * 4).enumerate() {
                let row = &row;
                sc.spawn(move || part.chunks_mut(w * 4).enumerate().for_each(|(r, o)| row(k * rows + r, o)));
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    out.px.chunks_mut(w * 4).enumerate().for_each(|(y, o)| row(y, o));
    out
}

impl App {
    /// After the ground is drawn again: the beds follow it, and come or go with the extra.
    pub(crate) fn beds_again(&mut self, g: &mut crate::gfx::Gfx) {
        for t in self.beds.old.drain(..) {
            g.ctx.delete_texture(t);
        }
        let on = self.club.extras.curves;
        if self.land.is_none() || self.beds.on == on && self.beds.made.is_empty() {
            return;
        }
        self.beds.on = on;
        if !on {
            self.beds.made.clear();
        }
        self.props.retain(|p| !p.object);
        self.add_land_objects();
    }

    /// Adds the course's flower beds as bent pictures.
    pub(crate) fn add_curved_beds(&mut self, beds: &[Bed]) {
        let quarter = ((self.rot / 90.0).round() as i32).rem_euclid(4);
        self.beds.made.iter_mut().for_each(|m| m.used = false);
        let mut todo = Vec::new();
        for g in groups(beds) {
            let mut key = 1469598103934665603u64;
            let mut put = |v: u64| key = (key ^ v).wrapping_mul(1099511628211);
            put(quarter as u64 | (self.theme as u64) << 8 | (crate::hd::active() as u64) << 16);
            for &i in &g {
                let t = &beds[i];
                let pal = self.bed_colour(&t.draw);
                put(t.a as u64 | (t.b as u64) << 16 | (t.draw.sprite as u64) << 32 | (t.draw.view as u64) << 48 | (pal as u64) << 52);
                let (x, z) = self.terrain.tile_centre(t.a, t.b);
                for (dx, dz) in [(0.0, 0.0), (-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
                    put(self.terrain.height_at(x + dx * TILE_SIZE, z + dz * TILE_SIZE).to_bits() as u64);
                }
            }
            let found = self.beds.made.iter_mut().find(|m| m.key == key).map(|m| {
                m.used = true;
                m.sprite
            });
            match found {
                Some(si) => self.put_bed(&beds[g[0]], si),
                None => todo.push((key, g)),
            }
        }
        for (key, g) in todo {
            // a bed of one tile has a round picture already
            let made = if g.len() > 1 { self.bent_bed(beds, &g, quarter) } else { None };
            let Some((s, hd)) = made else {
                for &i in &g {
                    let (t, n) = (&beds[i], self.props.len());
                    self.push_decor(t.a, t.b, t.draw, true, false);
                    if self.props.len() > n {
                        self.props[n].flat = true;
                        self.props[n].bed = Some((t.draw.sprite, t.draw.pal, t.a, t.b));
                    }
                }
                continue;
            };
            let free = self.beds.made.iter().position(|m| !m.used);
            let si = match free {
                Some(k) => {
                    let si = self.beds.made[k].sprite;
                    self.beds.made.swap_remove(k);
                    self.sprite_atlas.retain(|k, _| k.0 != si);
                    self.beds.old.extend(self.sprites[si].tex.drain(..).flatten());
                    self.sprites[si] = GlSprite { s, tex: vec![None], world: false };
                    si
                }
                None => {
                    self.sprites.push(GlSprite { s, tex: vec![None], world: false });
                    self.sprites.len() - 1
                }
            };
            self.hd.changed(si);
            match hd {
                Some(h) => _ = self.hd.sprites.insert(si, h),
                None => _ = self.hd.sprites.remove(&si),
            }
            self.beds.made.push(Made { key, sprite: si, used: true });
            self.put_bed(&beds[g[0]], si);
        }
    }

    /// The palette a piece is drawn in: a weedy one keeps the one it was drawn in last (`App::bed_palette`).
    fn bed_colour(&self, d: &Draw) -> u8 {
        match self.bed_palette.get((d.sprite as usize).wrapping_sub(0x1a2)) {
            Some(&kept) if d.pal == sg_core::decor::WEEDY_BED && kept != 0 => kept,
            _ => d.pal,
        }
    }

    fn put_bed(&mut self, first: &Bed, si: usize) {
        let (x, z) = self.terrain.tile_centre(first.a, first.b);
        self.props.push(Prop { x, z, body: Some(si), flat: true, object: true, ..Default::default() });
    }

    /// A look's pictures in the view `quarter`, from the original's pieces: none if their files are missing.
    fn bed_patches(&mut self, shape: u8, pal: u8, quarter: i32) -> Option<Patches> {
        // the middle tile's corner of least a and b, in the middle of the canvas
        let (w, h) = ((PATCH as f32 * 2.0 * HALF_W) as usize + 40, (PATCH as f32 * 2.0 * HALF_H) as usize + 60);
        let mid = to_screen(quarter, 0.5, 0.5);
        let mid = [(w / 2) as f32 - mid[0], (h / 2) as f32 - mid[1]];
        let mut made = Vec::new();
        for k in 0..5 {
            // a bed over half the land, or all of it
            let bed = |a: i32, b: i32| match INWARD.get(k) {
                Some(&(da, db)) => (a * da + b * db >= 0).then_some((shape * 5, 0)),
                None => Some((shape * 5, 0)),
            };
            let mut tiles: Vec<(i32, i32)> = (0..PATCH * PATCH).map(|i| (i % PATCH - PATCH / 2, i / PATCH - PATCH / 2)).collect();
            tiles.sort_by(|p, q| {
                let y = |t: &(i32, i32)| to_screen(quarter, t.0 as f32, t.1 as f32)[1];
                y(p).total_cmp(&y(q))
            });
            let mut pieces = Vec::new();
            for (a, b) in tiles {
                let draws = sg_core::decor::flower_bed(a, b, &bed, false, None, &|_, _| 0, quarter);
                let Some(d) = draws.into_iter().find(|d| (0x1a2..=0x1b3).contains(&d.sprite)) else { continue };
                let (body, shadow) = self.decor_sprite(d.sprite, pal);
                let c = to_screen(quarter, a as f32 + 0.5, b as f32 + 0.5);
                for (si, shadow) in [(body, false), (shadow, true)] {
                    let Some(si) = si else { continue };
                    let s = &self.sprites[si].s;
                    if s.frames.is_empty() {
                        continue;
                    }
                    let i = s.frame_index(quarter + d.view, s.frames_per_view - 1);
                    let img = self.hd.sprites.get(&si).filter(|_| crate::hd::active()).and_then(|h| h.frame(i));
                    let img = img.unwrap_or_else(|| s.frame(i).into_owned());
                    let (x, y) = (c[0] + mid[0] - s.anchor_x as f32, c[1] + mid[1] - s.anchor_y as f32);
                    pieces.push(Piece { scale: img.w as f32 / s.w.max(1) as f32, img, x, y, shadow });
                }
            }
            made.push(pieces);
        }
        if made.iter().any(|p| !p.iter().any(|p| !p.shadow)) {
            return None;
        }
        let scale = made.iter().flatten().filter(|p| !p.shadow).fold(1.0f32, |m, p| m.max(p.scale));
        let pics: Vec<Rgba> = made.iter().map(|p| lay(p, w, h, scale)).collect();
        Some(Patches { pics: pics.try_into().ok()?, mid, scale, open: shape == 1 })
    }

    /// One bed's picture: at the sprites' size, and finer with HD graphics.
    fn bent_bed(&mut self, beds: &[Bed], g: &[usize], quarter: i32) -> Option<(Sprite, Option<crate::hd::HdSprite>)> {
        let first = &beds[g[0]];
        let shape = first.look.0;
        let mut colours: HashMap<(i32, i32), u8> = HashMap::new();
        // the sinuous beds' pattern takes two tiles across to show: narrower parts of one are plain
        let tiles: std::collections::HashSet<(i32, i32)> = g.iter().map(|&i| (beds[i].a, beds[i].b)).collect();
        let wide = |a: i32, b: i32| {
            let all = |x: i32, y: i32| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|d| tiles.contains(&(x + d.0, y + d.1)));
            all(a, b) || all(a - 1, b) || all(a, b - 1) || all(a - 1, b - 1)
        };
        let shape_at = |a: i32, b: i32| if shape == 1 && !wide(a, b) { 0 } else { shape };
        for &i in g {
            let pal = self.bed_colour(&beds[i].draw);
            colours.insert((beds[i].a, beds[i].b), pal);
            let key = (shape_at(beds[i].a, beds[i].b), pal, quarter);
            if !self.beds.patches.contains_key(&key) {
                let p = self.bed_patches(key.0, pal, quarter)?;
                // (a turned view needs the others no more)
                self.beds.patches.retain(|k, _| k.2 == quarter);
                self.beds.patches.insert(key, p);
            }
        }
        let on = |a: i32, b: i32| colours.contains_key(&(a, b));
        let hoods = hoods(&on, colours.keys().copied());
        // the canvas: round every tile, with room for the flowers' height and where the bed grows past its tiles
        let terrain = &self.terrain;
        let spot = |a: i32, b: i32| {
            let c = to_screen(quarter, a as f32 + 0.5, b as f32 + 0.5);
            let (x, z) = terrain.tile_centre(a, b);
            [c[0], c[1] - terrain.height_at(x, z) * UP]
        };
        let mid = spot(first.a, first.b);
        let (mut x0, mut y0, mut x1, mut y1) = (mid[0], mid[1], mid[0], mid[1]);
        for &(a, b) in colours.keys() {
            let c = spot(a, b);
            (x0, y0, x1, y1) = (x0.min(c[0]), y0.min(c[1]), x1.max(c[0]), y1.max(c[1]));
        }
        let (ax, ay) = ((mid[0] - x0).ceil() + 46.0, (mid[1] - y0).ceil() + 44.0);
        let (w, h) = ((x1 - mid[0]).ceil() + ax + 46.0, (y1 - mid[1]).ceil() + ay + 44.0);
        let (ox, oz) = (terrain.w as f32 * TILE_SIZE * 0.5, terrain.h as f32 * TILE_SIZE * 0.5);
        let canvas = Canvas {
            quarter,
            x: mid[0] - ax,
            y: mid[1] - ay,
            w: w as usize,
            h: h as usize,
            ground: &|a, b| terrain.height_at(a * TILE_SIZE - ox, b * TILE_SIZE - oz),
        };
        let nodes = canvas.nodes(&hoods);
        let patches = &self.beds.patches;
        let one = {
            let mut c = colours.values();
            let a = *c.next()?;
            c.all(|&b| b == a).then_some(a)
        };
        // two colours meet along a curve too: the one with most of the ground round the point
        let colour = |a: f32, b: f32| {
            let pal = one.or_else(|| {
                let (ta, tb) = (a.floor() as i32, b.floor() as i32);
                let mut sums: [(u8, f32); 9] = [(0, 0.0); 9];
                for d in 0..9 {
                    let t = (ta + d % 3 - 1, tb + d / 3 - 1);
                    let Some(&c) = colours.get(&t) else { continue };
                    let (dx, dy) = (a - t.0 as f32 - 0.5, b - t.1 as f32 - 0.5);
                    let k = (-(dx * dx + dy * dy) * 2.6).exp();
                    if let Some(s) = sums.iter_mut().find(|s| s.0 == c || s.0 == 0) {
                        *s = (c, s.1 + k);
                    }
                }
                sums.iter().filter(|s| s.0 != 0).max_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0)
            })?;
            // off the bed's own tiles, as the nearest of them
            let (ta, tb) = (a.floor() as i32, b.floor() as i32);
            let off = |t: (i32, i32)| (a - t.0 as f32 - 0.5).powi(2) + (b - t.1 as f32 - 0.5).powi(2);
            let near = (0..9).map(|d| (ta + d % 3 - 1, tb + d / 3 - 1)).filter(|t| tiles.contains(t));
            let t = if shape != 1 || tiles.contains(&(ta, tb)) { (ta, tb) } else { near.min_by(|p, q| off(*p).total_cmp(&off(*q)))? };
            let s = shape_at(t.0, t.1);
            patches.get(&(s, pal, quarter)).or_else(|| patches.get(&(shape, pal, quarter))).or_else(|| patches.get(&(0, pal, quarter)))
        };
        let img = draw(&canvas, &nodes, 1.0, &colour);
        let fine = patches.values().fold(1.0f32, |m, p| m.max(p.scale)).min((LARGEST / w.max(h)).floor());
        let hd = (fine > 1.0).then(|| crate::hd::HdSprite::of(draw(&canvas, &nodes, fine, &colour), img.w, img.h));
        let s = Sprite {
            views: 1,
            frames_per_view: 1,
            anchor_x: ax as i32,
            anchor_y: ay as i32,
            w: img.w,
            h: img.h,
            frames: vec![Frame::Rgba(img)],
            ..Default::default()
        };
        Some((s, hd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bed(tiles: &[(i32, i32)]) -> Hoods {
        hoods(&|a, b| tiles.contains(&(a, b)), tiles.iter().copied())
    }

    #[test]
    fn a_row_keeps_its_width_to_the_end() {
        let h = bed(&[(5, 5), (6, 5), (7, 5)]);
        for (x, y) in [(5.1, 5.5), (5.5, 5.1), (6.5, 5.08), (7.5, 5.9), (7.9, 5.5)] {
            assert!(curved(&h, x, y) > 0.0, "{x},{y}");
        }
        for (x, y) in [(5.03, 5.03), (7.97, 5.97), (6.5, 4.9), (4.9, 5.5)] {
            assert!(curved(&h, x, y) < 0.0, "{x},{y}");
        }
    }

    #[test]
    fn screen_and_back() {
        for q in 0..4 {
            let p = to_screen(q, 3.25, -7.5);
            let b = from_screen(q, p[0], p[1]);
            assert!((b[0] - 3.25).abs() < 1e-4 && (b[1] + 7.5).abs() < 1e-4, "{q} {b:?}");
        }
    }

    #[test]
    fn a_slanting_bed_is_a_strip() {
        // stairs: the inner corners fill and the outer ones go, and every tile's middle stays bed
        let tiles: Vec<(i32, i32)> = (4..12).flat_map(|i| [(i, i), (i + 1, i)]).collect();
        let h = bed(&tiles);
        for &(a, b) in &tiles {
            assert!(curved(&h, a as f32 + 0.5, b as f32 + 0.5) > 0.0, "{a},{b}");
        }
        let (mut gone, mut grown) = (0, 0);
        for i in 0..400 {
            let (x, y) = (7.0 + (i % 20) as f32 * 0.1 + 0.05, 7.0 + (i / 20) as f32 * 0.1 + 0.05);
            let (sq, cv) = (tiles.contains(&(x as i32, y as i32)), curved(&h, x, y) > 0.0);
            gone += (sq && !cv) as i32;
            grown += (!sq && cv) as i32;
        }
        assert!(gone > 5 && grown > 5, "{gone} {grown}");
    }

    #[test]
    fn beds_join_by_look() {
        let d = Draw { sprite: 0x1a2, frame: None, view: 0, pal: 0x2d, da: 0.0, db: 0.0 };
        let b = |a, b, s| Bed { a, b, draw: d.clone(), look: (s, 0) };
        let g = groups(&[b(1, 1, 0), b(2, 1, 0), b(3, 1, 1), b(3, 2, 0)]);
        assert_eq!(g, [vec![0, 1], vec![2], vec![3]]);
    }
}
