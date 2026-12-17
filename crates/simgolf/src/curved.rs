//! The Curved ground extra's drawing (`Extras::curves`; the shapes are sg_core::curves, which the ball's lie goes by too).
//! Every tile with a border in it gets a picture of its own, made from the theme's plain ground pictures: the mown ground
//! and the sand with the original art's low darker collar and its shade on the upper left, wild ground with a ragged edge,
//! water with the original's stony bank, and a ravine's creek as one flowing line. The pictures are kept in pages of some
//! tiles each way, and an edit makes only the tiles near it again. With HD graphics or a pack's high-resolution ground they
//! are made from those pictures, twice as fine; Enhanced graphics' water shader gets the water in them by itself.

use crate::app::App;
use crate::gfx::{Gfx, Vert};
use miniquad::TextureId;
use sg_core::assets::Rgba;
use sg_core::curves::{self, Field, Hit, Hood, Kind};
use sg_core::terrain::*;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

const PAGE: usize = 1024;

/// How fine the pictures are: texels across a tile, those round it that repeat its edge, so that a smaller mip level of the
/// page stays inside it too, and the tiles across a page.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Size {
    s: usize,
    pad: usize,
    block: usize,
}

const CLASSIC: Size = Size { s: curves::STEPS, pad: 4, block: 11 };
const MIDDLE: Size = Size { s: 120, pad: 6, block: 7 };
const FINE: Size = Size { s: 2 * curves::STEPS, pad: 8, block: 5 };

/// The finest pictures a map of `n` tiles gets: each is kept on the graphics card, so a Large or Huge map's are coarser and a Giant
/// one's the original art's size (a Giant map with the finest ones took several gigabytes).
fn finest(n: usize) -> Size {
    match n {
        0..=2500 => FINE,
        2501..=10000 => MIDDLE,
        _ => CLASSIC,
    }
}

/// Pictures made at a time: the memory they take before they are on the graphics card.
const BATCH: usize = 256;

impl Size {
    fn cell(self) -> usize {
        self.s + 2 * self.pad
    }
}

/// A picture in a page.
#[derive(Clone, Copy)]
pub struct Place {
    pub tex: TextureId,
    at: (f32, f32),
    s: f32,
}

impl Place {
    /// The texture coordinates of a point of the tile (0..1 each way).
    pub fn uv(&self, x: f32, y: f32) -> [f32; 2] {
        [(self.at.0 + x * self.s) / PAGE as f32, (self.at.1 + y * self.s) / PAGE as f32]
    }
}

/// Where a tile's pictures are.
#[derive(Clone, Copy)]
pub struct Cell {
    pub ground: Place,
    /// Its water alone, the strength in the alpha, for the water shader: none if the tile has no water in it.
    pub wet: Option<Place>,
}

/// Pages of pictures, all of one size: each tile takes the next free place. Only the graphics card keeps the pictures.
#[derive(Default)]
struct Pages {
    tex: Vec<TextureId>,
    /// Each tile's place.
    of: Vec<Option<u32>>,
    free: Vec<u32>,
    next: u32,
    /// The pages changed since their smaller versions were made.
    changed: BTreeSet<usize>,
}

impl Pages {
    fn forget(&mut self, g: &mut Gfx) {
        for t in std::mem::take(self).tex {
            g.delete_page(t);
        }
    }

    fn place(&self, tile: usize, size: Size) -> Option<Place> {
        let k = self.of[tile]? as usize;
        let (page, i) = (k / (size.block * size.block), k % (size.block * size.block));
        let at = |i: usize| (i * size.cell() + size.pad) as f32;
        Some(Place { tex: *self.tex.get(page)?, at: (at(i % size.block), at(i / size.block)), s: size.s as f32 })
    }

    /// Puts a tile's picture in its place.
    fn put(&mut self, g: &mut Gfx, tile: usize, size: Size, px: &[u8], blank: [u8; 4]) {
        let k = match self.of[tile] {
            Some(k) => k,
            None => self.free.pop().unwrap_or_else(|| {
                self.next += 1;
                self.next - 1
            }),
        };
        self.of[tile] = Some(k);
        let (page, i) = (k as usize / (size.block * size.block), k as usize % (size.block * size.block));
        while self.tex.len() <= page {
            self.tex.push(g.page(PAGE as u32, blank));
        }
        let cell = size.cell();
        g.page_part(self.tex[page], ((i % size.block * cell) as i32, (i / size.block * cell) as i32), cell as i32, px);
        self.changed.insert(page);
    }

    /// Gives a tile's place back.
    fn drop(&mut self, tile: usize) {
        self.free.extend(self.of[tile].take());
    }

    fn done(&mut self, g: &mut Gfx) {
        for p in std::mem::take(&mut self.changed) {
            g.ctx.texture_generate_mipmaps(self.tex[p]);
        }
    }
}

/// The pictures made so far.
#[derive(Default)]
pub struct Curved {
    ground: Pages,
    /// The tiles with water in them, again for the water shader.
    wet: Pages,
    /// What each tile's picture was made from, by tile (0 none).
    keys: Vec<u64>,
    /// The look they were made with: their size, the mowing stripes' evened art, the water set apart.
    made: Option<(Size, bool, bool)>,
    art: HashMap<PathBuf, Option<Arc<Rgba>>>,
}

impl Curved {
    /// Drops everything (another theme, other art).
    pub fn forget(&mut self, g: &mut Gfx) {
        self.ground.forget(g);
        self.wet.forget(g);
        self.keys.clear();
        self.art.clear();
    }

    /// Whether a ground texture is one of the pages (which the mowing stripes' shader leaves as they are: `even`).
    pub fn is_page(&self, t: TextureId) -> bool {
        self.ground.tex.contains(&t)
    }
}

type Rgb = [f32; 3];

/// A picture at `s` texels across, each the mean of those it covers; smaller ones stay as they are.
fn shrunk(img: Rgba, s: usize) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    if w <= s || h <= s {
        return img;
    }
    let mut out = Rgba::new(s as u32, s as u32);
    for j in 0..s {
        let (y0, y1) = (j * h / s, ((j + 1) * h).div_ceil(s));
        for i in 0..s {
            let (x0, x1) = (i * w / s, ((i + 1) * w).div_ceil(s));
            let mut sum = [0u32; 4];
            for y in y0..y1 {
                for p in img.px[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact(4) {
                    (0..4).for_each(|k| sum[k] += p[k] as u32);
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            (0..4).for_each(|k| out.px[(j * s + i) * 4 + k] = ((sum[k] + n / 2) / n) as u8);
        }
    }
    out
}

/// Mown ground's picture with its own stripes evened out, as the mowing stripes' shader does to the whole tiles (fx_glsl.rs
/// `evened`): the mean of four points `off` of a tile apart.
fn even(img: &Rgba, off: f32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let (dx, dy) = ((off * w as f32).round() as usize, (off * h as f32).round() as usize);
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            for k in 0..3 {
                let p = |x: usize, y: usize| img.px[((y % h) * w + x % w) * 4 + k] as u32;
                out.px[(y * w + x) * 4 + k] = ((p(x, y) + p(x + dx, y) + p(x, y + dy) + p(x + dx, y + dy) + 2) / 4) as u8;
            }
        }
    }
    out
}

/// A triangle of the tile and the picture on it.
type Piece = ([[f32; 2]; 3], Option<Arc<Rgba>>);

/// A tile to draw and all it takes.
struct Job {
    tile: usize,
    size: Size,
    x: i32,
    y: i32,
    ty: u8,
    hood: Hood,
    /// How deep the water is at the 3 x 3 tiles' middles (0 shallow, 1, 2 deep): in between it deepens smoothly.
    depth: [[f32; 3]; 3],
    /// The water of each depth.
    water: [Option<Arc<Rgba>>; 3],
    creek: Vec<[[f32; 2]; 2]>,
    /// The plain picture of each kind of ground, by `Kind`.
    plain: [Option<Arc<Rgba>>; curves::KINDS],
    rough: Option<Arc<Rgba>>,
    shore: Option<Arc<Rgba>>,
    /// The ravine's own picture, for its colours.
    ravine: Option<Arc<Rgba>>,
    /// Rocks, marsh and buildings keep the picture the original picks for each of the tile's triangles: its corners in the
    /// tile and the picture.
    own: Vec<Piece>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Smooth noise over the map, -1..1.
fn noise(x: f32, y: f32) -> f32 {
    let h = |a: i32, b: i32| {
        let n = (a as u32).wrapping_mul(374761393).wrapping_add((b as u32).wrapping_mul(668265263));
        let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 32767.5 - 1.0
    };
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy, ix, iy) = (s(x - ix), s(y - iy), ix as i32, iy as i32);
    let a = h(ix, iy) * (1.0 - fx) + h(ix + 1, iy) * fx;
    let b = h(ix, iy + 1) * (1.0 - fx) + h(ix + 1, iy + 1) * fx;
    a * (1.0 - fy) + b * fy
}

fn texel(img: &Option<Arc<Rgba>>, u: f32, v: f32) -> Rgb {
    let Some(i) = img else { return [90.0, 135.0, 70.0] };
    let x = ((u * i.w as f32) as i32).clamp(0, i.w as i32 - 1) as usize;
    let y = ((v * i.h as f32) as i32).clamp(0, i.h as i32 - 1) as usize;
    let p = &i.px[(y * i.w as usize + x) * 4..];
    [p[0] as f32, p[1] as f32, p[2] as f32]
}

/// Mown ground and sand have a collar of low grass round them, but not one fairway against the other.
fn collar(a: Kind, b: Kind) -> bool {
    use Kind::*;
    !matches!((a, b), (Fair, Firm) | (Firm, Fair)) && (!a.wild() || !b.wild())
}

impl Job {
    /// The ground of kind `k` at a point.
    fn ground(&self, k: Kind, u: f32, v: f32) -> Rgb {
        if k == Kind::Base && !self.own.is_empty() {
            let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (v - a[1]) - (b[1] - a[1]) * (u - a[0]);
            for (t, img) in &self.own {
                let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
                if s.iter().all(|&c| c >= -1e-5) || s.iter().all(|&c| c <= 1e-5) {
                    return texel(img, u, v);
                }
            }
        }
        if k == Kind::Water {
            let d = self.deep(u, v);
            let i = (d as usize).min(1);
            return mix(texel(&self.water[i], u, v), texel(&self.water[i + 1], u, v), d - i as f32);
        }
        texel(&self.plain[k as usize], u, v)
    }

    fn deep(&self, u: f32, v: f32) -> f32 {
        let (i, j) = ((u >= 0.5) as usize, (v >= 0.5) as usize);
        let t = |x: f32, i: usize| smooth(0.0, 1.0, x + 0.5 - i as f32);
        let (a, b) = (t(u, i), t(v, j));
        let r = |j: usize| self.depth[j][i] * (1.0 - a) + self.depth[j][i + 1] * a;
        r(j) * (1.0 - b) + r(j + 1) * b
    }

    fn hit(&self, f: &Field, wx: f32, wy: f32) -> Hit {
        let h = f.hit();
        if !h.on.wild() || !h.across.wild() {
            return h;
        }
        // wild ground meets in a ragged line; what a ball lies on goes by the line without the rags
        let rag = 0.055 * noise(wx * 5.0, wy * 5.0) + 0.035 * noise(wx * 11.0 + 7.0, wy * 11.0);
        let mut f = f.clone();
        f.push(Kind::Woods, rag);
        f.push(Kind::Brush, rag);
        f.push(Kind::Water, rag * 0.5);
        let r = f.hit();
        if r.on.wild() && r.across.wild() {
            r
        } else {
            h
        }
    }

    /// The colour at a point, and how much of it is water.
    fn colour(&self, u: f32, v: f32) -> (Rgb, f32) {
        const AA: f32 = 0.016;
        let (wx, wy) = (self.x as f32 + u, self.y as f32 + v);
        if self.ty == TT_TEE {
            // a tee's pad is mown round its corners: the ground round it there
            let d = sg_core::steps::tee_pad(u, v);
            let ground = texel(&self.rough, u, v);
            return (mix(ground, self.ground(Kind::Base, u, v), smooth(-0.012, 0.02, d)), 0.0);
        }
        let mut wet = 0.0;
        let mut c = if self.hood.mixed {
            let h = self.hit(&self.hood.field_fine(u, v), wx, wy);
            let (a, b) = (self.ground(h.on, u, v), self.ground(h.across, u, v));
            if h.dist > 0.4 {
                wet = (h.on == Kind::Water) as u8 as f32;
                a
            } else if collar(h.on, h.across) {
                let play = !h.on.wild();
                let both = play && !h.across.wild();
                let d = if play { h.dist } else { -h.dist };
                let (half, low) = if both { (0.035, -0.035) } else { (0.075, -0.085) };
                const TINT: Rgb = [0.80, 0.93, 0.86];
                let r = texel(&self.rough, u, v);
                let strip: Rgb = std::array::from_fn(|i| r[i] * TINT[i]);
                let (surface, wild) = if play { (a, b) } else { (b, a) };
                let kind = if play { h.on } else { h.across };
                let s = if play { 1.0 } else { -1.0 };
                // the art's light comes from the lower right of the tile
                let up = -(h.nx + h.ny) * s * std::f32::consts::FRAC_1_SQRT_2;
                let (deep, dark) = if kind.sunk() { (0.085, 0.62) } else { (0.045, 0.42) };
                let facing = if up > 0.0 { 0.35 + 0.65 * up } else { 0.35 * (1.0 + up) };
                let shade = if d > half { (1.0 - smooth(half, half + deep, d)) * dark * facing } else { 0.0 };
                let rim = if d <= half { (1.0 - smooth(0.0, 0.035, half - d)) * 0.30 * up.max(0.0) } else { 0.0 };
                let in_strip = if both { 1.0 } else { smooth(low - 0.02, low + 0.02, d) };
                if !both && (if play { h.across } else { h.on }) == Kind::Water {
                    wet = 1.0 - in_strip;
                }
                let g = mix(wild, strip, in_strip).map(|c| c * (1.0 - rim));
                mix(g, surface.map(|c| c * (1.0 - shade)), smooth(half - AA, half + AA, d))
            } else if h.on == Kind::Water || h.across == Kind::Water {
                // the bank from the original's round pond, by the way it faces
                let in_it = h.on == Kind::Water;
                let (d, s) = if in_it { (h.dist, 1.0) } else { (-h.dist, -1.0) };
                let (pond, land) = if in_it { (a, b) } else { (b, a) };
                let r = (0.47 - (d + 0.06) * 1.05).clamp(0.0, 0.49);
                let bank = texel(&self.shore, 0.5 + h.nx * s * r, 0.5 + h.ny * s * r);
                wet = smooth(0.16, 0.24, d);
                mix(mix(land, bank, smooth(-0.10, -0.05, d)), pond, wet)
            } else {
                mix(b, a, 0.5 + 0.5 * smooth(0.0, AA, h.dist))
            }
        } else {
            wet = (self.hood.own() == Kind::Water) as u8 as f32;
            self.ground(self.hood.own(), u, v)
        };
        if !self.creek.is_empty() {
            let (on, creek) = self.water_line(c, u, v, wx, wy);
            c = on;
            wet = wet.max(creek);
        }
        (c, wet)
    }

    /// The creek over the ground: its water and stony banks, in the colours of the ravine's own picture.
    fn water_line(&self, land: Rgb, u: f32, v: f32, wx: f32, wy: f32) -> (Rgb, f32) {
        let (d, n) = curves::away(&self.creek, u, v);
        let wide = curves::CREEK * (1.0 + 0.16 * noise(wx * 4.0, wy * 4.0 + 9.0)) + 0.012 * noise(wx * 17.0, wy * 17.0);
        if d > wide + 0.12 {
            return (land, 0.0);
        }
        // the plain ravine picture has water in its middle
        let mid: Rgb = {
            let mut s = [0.0; 3];
            for i in 0..9 {
                let t = texel(&self.ravine, 0.49 + (i % 3) as f32 * 0.015, 0.49 + (i / 3) as f32 * 0.015);
                s = std::array::from_fn(|k| s[k] + t[k] / 9.0);
            }
            if s[1] > s[0] && s[1] > s[2] {
                // a ravine drawn without water in the middle (the free art's): the theme's shallow water
                texel(&self.plain[Kind::Water as usize], u, v)
            } else {
                s
            }
        };
        let ripple = 1.0 + 0.10 * noise(wx * 9.0 + 3.0, wy * 22.0);
        let water = mid.map(|c| c * ripple);
        let stone = {
            let g = 78.0 + 46.0 * noise(wx * 19.0, wy * 19.0 + 5.0) + 14.0 * noise(wx * 41.0, wy * 37.0);
            // the bank away from the light is dark
            let lit = 1.0 + 0.45 * (n[0] + n[1]) * std::f32::consts::FRAC_1_SQRT_2;
            [g * 1.04 * lit, g * lit, g * 0.90 * lit]
        };
        let bank = wide + 0.045 + 0.012 * noise(wx * 13.0 + 1.0, wy * 13.0);
        // a soft shade on the grass beside it
        let grass = land.map(|c| c * (1.0 - 0.28 * (1.0 - smooth(bank, bank + 0.07, d))));
        let dry = smooth(wide - 0.015, wide + 0.015, d);
        (mix(mix(water, stone, dry), grass, smooth(bank - 0.012, bank + 0.012, d)), 1.0 - dry)
    }

    fn picture(&self) -> Vec<u8> {
        let (s, pad, cell) = (self.size.s, self.size.pad, self.size.cell());
        let mut out = vec![0u8; cell * cell * 4];
        for j in 0..s {
            for i in 0..s {
                let (c, wet) = self.colour((i as f32 + 0.5) / s as f32, (j as f32 + 0.5) / s as f32);
                let o = ((j + pad) * cell + i + pad) * 4;
                for k in 0..3 {
                    out[o + k] = c[k].clamp(0.0, 255.0).round() as u8;
                }
                out[o + 3] = (wet.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        // the border repeats the edge
        for j in 0..cell {
            for i in 0..cell {
                let (ci, cj) = (i.clamp(pad, pad + s - 1), j.clamp(pad, pad + s - 1));
                if (ci, cj) != (i, j) {
                    let (a, b) = ((cj * cell + ci) * 4, (j * cell + i) * 4);
                    out.copy_within(a..a + 4, b);
                }
            }
        }
        out
    }
}

/// Every job's picture, on as many threads as there are.
fn draw_all(jobs: &[Job]) -> Vec<Vec<u8>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
        if jobs.len() > 32 && n > 1 {
            let next = std::sync::atomic::AtomicUsize::new(0);
            let mut out = vec![Vec::new(); jobs.len()];
            std::thread::scope(|s| {
                let hands: Vec<_> = (0..n)
                    .map(|_| {
                        s.spawn(|| {
                            let mut mine = Vec::new();
                            loop {
                                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(j) = jobs.get(i) else { return mine };
                                mine.push((i, j.picture()));
                            }
                        })
                    })
                    .collect();
                for h in hands {
                    for (i, p) in h.join().unwrap_or_default() {
                        out[i] = p;
                    }
                }
            });
            return out;
        }
    }
    jobs.iter().map(|j| j.picture()).collect()
}

impl App {
    /// A ground picture as the game shows it: a pack's or the HD graphics' at the pictures' size, else the original's.
    fn curved_art(&mut self, ty: u8, set: i32, variation: i32) -> Option<Arc<Rgba>> {
        let p = self.catalog.pick(ty as i32, set, variation).cloned()?;
        if let Some(a) = self.curved.art.get(&p) {
            return a.clone();
        }
        let fine = crate::packart::terrain_picture(&p).or_else(|| crate::hd::picture(&p)).map(|i| shrunk(i, FINE.s));
        let a = fine.or_else(|| sg_core::fsutil::read_file(&p).and_then(|d| sg_core::assets::decode_bmp(&d).ok()));
        let a = match ty {
            TT_FAIRWAY | TT_FIRM_FAIRWAY if crate::fx::mowing_on() => a.map(|i| even(&i, 1.0 / 6.0)),
            TT_PUTTING_GREEN | TT_TRICKY_GREEN if crate::fx::mowing_on() => a.map(|i| even(&i, 0.125)),
            _ => a,
        };
        let a = a.map(Arc::new);
        self.curved.art.insert(p, a.clone());
        a
    }

    /// The tiles with pictures of their own, by tile index, made where they are missing or out of date. Empty with the
    /// extra off.
    pub(crate) fn curved_tiles(&mut self, g: &mut Gfx) -> Vec<Option<Cell>> {
        if !self.club.extras.curves {
            self.curved.forget(g);
            return Vec::new();
        }
        let (w, h) = (self.terrain.w, self.terrain.h);
        let n = (w * h) as usize;
        let water_apart = crate::fx::water_on();
        let size = if crate::hd::active() || crate::packart::active() { finest(n) } else { CLASSIC };
        let look = (size, crate::fx::mowing_on(), water_apart);
        if self.curved.keys.len() != n || self.curved.made != Some(look) {
            self.curved.forget(g);
            self.curved.keys = vec![0; n];
            self.curved.ground.of = vec![None; n];
            self.curved.wet.of = vec![None; n];
            self.curved.made = Some(look);
        }
        let cell = size.cell();
        let mut out = vec![None; n];
        let mut jobs: Vec<Job> = Vec::new();
        let mut tris = Vec::new();
        let mut drawn = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let i = self.terrain.tile_index(x, y);
                let ty = self.terrain.ty[i];
                let tee = ty == TT_TEE;
                if curves::whole(ty) && !tee {
                    continue;
                }
                let t = &self.terrain;
                let at = |a: i32, b: i32| t.inside(a, b).then(|| t.ty[t.tile_index(a, b)]);
                // in the middle of one kind of ground there is nothing to draw
                let plain = !tee
                    && !matches!(ty, TT_OVERGROWTH | 13..=16 | TT_WATER_SHALLOW)
                    && (0..25).all(|k| at(x + k % 5 - 2, y + k / 5 - 2).is_none_or(|t| t == ty));
                if plain {
                    continue;
                }
                let hood = Hood::new(at, x, y);
                tris.clear();
                // ground beside a building or a ravine has a square collar of its own in the art
                let keeps = matches!(ty, TT_ROCK | TT_MARSH | TT_OVERGROWTH2 | TT_TEE);
                let lone = matches!(ty, 13..=16);
                build_tile_triangles(t, x, y, &mut tris);
                let square = !hood.mixed && tris.iter().any(|t| t.variation != 0) && !keeps;
                let depth: [[f32; 3]; 3] = std::array::from_fn(|j| {
                    std::array::from_fn(|i| {
                        let (a, b) = (x + i as i32 - 1, y + j as i32 - 1);
                        let wet = t.inside(a, b) && Kind::of(t.ty[t.tile_index(a, b)]) == Kind::Water;
                        if wet {
                            (t.variation[t.tile_index(a, b)].min(2)) as f32
                        } else {
                            0.0
                        }
                    })
                });
                let slopes = hood.own() == Kind::Water && depth.iter().flatten().any(|&d| d != depth[1][1]);
                if !tee && !hood.mixed && ty != TT_OVERGROWTH && !square && !lone && !slopes {
                    continue;
                }
                // all the picture is made from: the types two tiles round it, and its own sets and pictures
                let mut key = 1469598103934665603u64;
                let mut put = |v: u64| key = (key ^ v).wrapping_mul(1099511628211);
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        put(at(x + dx, y + dy).map_or(255, |t| t as u64));
                    }
                }
                put(t.variation[i] as u64 | (t.set[i] as u64) << 8 | (self.theme as u64) << 16 | 1 << 24);
                depth.iter().flatten().for_each(|&d| put(d as u64));
                if keeps {
                    tris.iter().for_each(|t| put(t.variation as u64));
                }
                drawn.push(i);
                if self.curved.keys[i] == key {
                    continue;
                }
                self.curved.keys[i] = key;
                let creek = curves::creek(&at, x, y);
                let (set, vb) = (t.set[i] as i32, t.variation[i] as i32);
                let own = hood.own();
                let plain_ty = |k: Kind, vb: i32| match k {
                    Kind::Base if matches!(ty, 22) && !(0x40..0x48).contains(&vb) => TT_BUILDING,
                    Kind::Base => TT_ROUGH,
                    Kind::Green if vb & 0x80 != 0 => TT_TRICKY_GREEN,
                    Kind::Green => TT_PUTTING_GREEN,
                    Kind::Fair => TT_FAIRWAY,
                    Kind::Firm => TT_FIRM_FAIRWAY,
                    Kind::Sand => TT_SAND_BUNKER1,
                    Kind::Waste => TT_GRASSY_SAND,
                    Kind::Water if vb == 1 => TT_WATER_MIDDLE,
                    Kind::Water if vb == 2 => TT_WATER_DEEP,
                    Kind::Water => TT_WATER_SHALLOW,
                    Kind::Woods => TT_WOODS,
                    Kind::Deep => TT_DEEP_ROUGH,
                    Kind::Brush => TT_BRUSH,
                };
                const ORDER: [Kind; curves::KINDS] = [
                    Kind::Base,
                    Kind::Green,
                    Kind::Fair,
                    Kind::Firm,
                    Kind::Sand,
                    Kind::Waste,
                    Kind::Water,
                    Kind::Woods,
                    Kind::Deep,
                    Kind::Brush,
                ];
                let plain = ORDER.map(|k| if k == own { (plain_ty(k, vb), set) } else { (plain_ty(k, 0), 0) });
                let pieces: Vec<_> = if keeps {
                    let (ox, oz) = (x as f32 * TILE_SIZE - w as f32 * TILE_SIZE * 0.5, y as f32 * TILE_SIZE - h as f32 * TILE_SIZE * 0.5);
                    tris.iter()
                        .map(|t| {
                            (t.v.each_ref().map(|v| [(v.x - ox) / TILE_SIZE, (v.z - oz) / TILE_SIZE]), (t.tex_type, t.set, t.variation))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let plain = plain.map(|(ty, set)| self.curved_art(ty, set, 0));
                let own = pieces.into_iter().map(|(v, (ty, set, var))| (v, self.curved_art(ty as u8, set, var))).collect();
                let water = [TT_WATER_SHALLOW, TT_WATER_MIDDLE, TT_WATER_DEEP].map(|ty| self.curved_art(ty, 0, 0));
                let rough = self.curved_art(TT_ROUGH, 0, 0);
                let shore = self.curved_art(TT_WATER_SHALLOW, 0, 3);
                let ravine = self.curved_art(TT_OVERGROWTH, 0, 0);
                jobs.push(Job { tile: i, size, x, y, ty, hood, depth, water, creek, plain, rough, shore, ravine, own });
            }
        }
        // the tiles that need no picture of their own any more
        let mut keeps = vec![false; n];
        drawn.iter().for_each(|&i| keeps[i] = true);
        for (i, _) in keeps.iter().enumerate().filter(|(_, &k)| !k) {
            self.curved.keys[i] = 0;
            self.curved.ground.drop(i);
            self.curved.wet.drop(i);
        }
        for jobs in jobs.chunks(BATCH) {
            for (j, mut px) in jobs.iter().zip(draw_all(jobs)) {
                if px.len() != cell * cell * 4 {
                    self.curved.keys[j.tile] = 0;
                    continue;
                }
                if water_apart && px.chunks_exact(4).any(|p| p[3] != 0) {
                    self.curved.wet.put(g, j.tile, size, &px, [90, 135, 70, 0]);
                } else {
                    self.curved.wet.drop(j.tile);
                }
                px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                self.curved.ground.put(g, j.tile, size, &px, [90, 135, 70, 255]);
            }
        }
        self.curved.ground.done(g);
        self.curved.wet.done(g);
        for i in drawn {
            out[i] = self.curved.ground.place(i, size).map(|ground| Cell { ground, wet: self.curved.wet.place(i, size) });
        }
        out
    }
}

/// A path along a curve across a tile, a third of the tile wide: its triangles, with the path picture's arms along it
/// (`q` makes a vertex from a point of the tile and its place in the picture).
pub fn ribbon(c: &[[f32; 2]], q: impl Fn(f32, f32, f32, f32) -> Vert) -> Vec<Vert> {
    let n = c.len() - 1;
    // the side of the path at each point, square to the curve
    let side: Vec<[f32; 2]> = (0..=n)
        .map(|i| {
            let (a, b) = (c[i.saturating_sub(1)], c[(i + 1).min(n)]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt().max(1e-5) * 6.0;
            [dy / l, -dx / l]
        })
        .collect();
    // the path picture has its light on one side: its low side is the west or north one, as on the original's straight arms,
    // so the light stays on one side from tile to tile
    let (dx, dy) = (c[n][0] - c[0][0], c[n][1] - c[0][1]);
    let low = if dy * 1.01 - dx > 0.0 { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    for i in 0..n {
        // the near half takes the picture's first third, the far half its last
        let v = |k: usize| {
            let s = k as f32 / n as f32;
            if 2 * i < n {
                s * 2.0 / 3.0
            } else {
                1.0 / 3.0 + s * 2.0 / 3.0
            }
        };
        for (o0, o1) in [(-1.0f32, 0.0f32), (0.0, 1.0)] {
            let p = |k: usize, o: f32| q(c[k][0] + side[k][0] * o, c[k][1] + side[k][1] * o, 0.5 + low * o / 6.0, v(k));
            let (a, b, d, e) = (p(i, o0), p(i, o1), p(i + 1, o1), p(i + 1, o0));
            out.extend_from_slice(&[a, b, d, a, d, e]);
        }
    }
    out
}
