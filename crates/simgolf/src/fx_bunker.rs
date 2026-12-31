//! Enhanced graphics' sunlit bunkers (docs/ENHANCED.md, "Sunlit bunkers"; the port's own): the sand lies in a bowl, whose
//! side towards the sun falls into the shade of its own lip while the far side catches the light, turning and lengthening
//! with the sun of the hour. Drawing only: the ball's lie, the roll and the ground's heights are not touched.
//!
//! The bowls' shape is read from the pictures the ground wears, so it follows the sand as it is drawn (the original art's
//! capes and kidneys, or the Curved ground extra's borders), and is kept in a map of its own: r and g how far the ground
//! leans (world x and z), b how deep it lies, a how far the ground is in a bunker. The terrain shader (fx_glsl.rs,
//! `bunker`) leans the light's normal by it and looks from each spot up towards the sun for the lip's shadow, so nothing is
//! made again as the sun moves.
use crate::app::App;
use crate::gfx::Gfx;
use miniquad::{TextureFormat, TextureId, TextureParams};
use sg_core::assets::Rgba;
use sg_core::curves::{Hood, Kind};
use sg_core::terrain::{build_tile_triangles, Terrain, TileTri, TILE_SIZE, TT_POT_SAND_BUNKER, TT_SAND};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A bowl's depth in world units (a tile is 100; the original's own mesh dips by 13, lit here a little deeper to read from
/// the overhead view).
pub(crate) const DEPTH: f32 = 20.0;
/// The lean kept in the map's r and g at their ends.
pub(crate) const LEAN: f32 = 1.5;
/// How soft the bowl's side is, in tiles (the blur of the sand's outline).
const SOFT: f32 = 0.14;
/// A picture's sand is looked at on a grid this fine.
const GRID: usize = 32;

/// Which part of a picture is sand, `GRID` x `GRID`.
type Shape = Arc<Vec<f32>>;

#[derive(Default)]
pub(crate) struct BunkerState {
    /// The bowls' map and what it was made from.
    map: Option<TextureId>,
    key: u64,
    /// The sand of each picture looked at, by file.
    shapes: HashMap<PathBuf, Option<Shape>>,
}

impl BunkerState {
    /// The pictures are other ones now (a pack, HD graphics, another theme).
    pub(crate) fn forget(&mut self) {
        self.shapes.clear();
        self.key = 0;
    }

    /// Whether the map kept is the one for `key` (0: no bunkers, so no map). One left over from another course, whose key
    /// `forget` cleared, is not: its bowls would lie as shadows on a new course's bare land until its first bunker.
    fn current(&self, key: u64) -> bool {
        key == self.key && (key == 0) == self.map.is_none()
    }
}

fn is_bunker(ty: i32) -> bool {
    ty == TT_SAND as i32 || ty == TT_POT_SAND_BUNKER as i32
}

/// The sand in a blend picture: what is nearer to the plain sand's colour than to that of the ground round it.
fn sand_in(img: &Rgba, sand: [f32; 3], ground: [f32; 3]) -> Vec<f32> {
    let axis: [f32; 3] = std::array::from_fn(|k| sand[k] - ground[k]);
    let l2: f32 = axis.iter().map(|v| v * v).sum::<f32>().max(1.0);
    let (w, h) = (img.w as usize, img.h as usize);
    let mut out = Vec::with_capacity(GRID * GRID);
    for j in 0..GRID {
        for i in 0..GRID {
            let (x0, x1) = (i * w / GRID, ((i + 1) * w).div_ceil(GRID));
            let (y0, y1) = (j * h / GRID, ((j + 1) * h).div_ceil(GRID));
            let (mut s, mut n) = (0.0f32, 0.0f32);
            for y in y0..y1 {
                for p in img.px[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact(4) {
                    let along: f32 = (0..3).map(|k| (p[k] as f32 - ground[k]) * axis[k]).sum::<f32>() / l2;
                    s += (along > 0.5) as u8 as f32;
                    n += 1.0;
                }
            }
            out.push(s / n.max(1.0));
        }
    }
    out
}

/// The mean colour of a part of a picture (in shares of its sides).
fn mean(img: &Rgba, x: std::ops::Range<f32>, y: std::ops::Range<f32>) -> [f32; 3] {
    let at = |v: f32, n: u32| ((v * n as f32) as usize).min(n as usize);
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for j in at(y.start, img.h)..at(y.end, img.h) {
        for i in at(x.start, img.w)..at(x.end, img.w) {
            let p = &img.px[(j * img.w as usize + i) * 4..];
            (0..3).for_each(|k| s[k] += p[k] as f32);
            n += 1.0;
        }
    }
    s.map(|v| v / n.max(1.0))
}

/// A pot bunker's pit: the rounded square its picture always shows, walls and all.
fn pit() -> Vec<f32> {
    let cell = |k: usize| (k as f32 + 0.5) / GRID as f32 - 0.5;
    (0..GRID * GRID)
        .map(|i| {
            let (x, y) = (cell(i % GRID).abs(), cell(i / GRID).abs());
            const R: f32 = 0.30;
            let (dx, dy) = ((x - (0.44 - R)).max(0.0), (y - (0.44 - R)).max(0.0));
            (dx.hypot(dy) < R) as u8 as f32
        })
        .collect()
}

fn at(shape: &[f32], u: f32, v: f32) -> f32 {
    let c = |x: f32| ((x * GRID as f32) as usize).min(GRID - 1);
    shape[c(v) * GRID + c(u)]
}

fn holds(t: &TileTri, x: f32, z: f32) -> bool {
    let side = |a: usize, b: usize| (t.v[b].x - t.v[a].x) * (z - t.v[a].z) - (t.v[b].z - t.v[a].z) * (x - t.v[a].x);
    let s = [side(0, 1), side(1, 2), side(2, 0)];
    s.iter().all(|&c| c >= -0.01) || s.iter().all(|&c| c <= 0.01)
}

/// Texels a tile: fine enough for the art's own outlines, fewer on a larger course size (the map has at most 1200 a side).
fn per_tile(t: &Terrain) -> usize {
    (1200 / t.w.max(t.h).max(1) as usize).clamp(4, 16)
}

/// The bowls' map from how much of each texel is sand (`w` x `h` tiles of `n` texels). `near`: the tiles in reach of sand,
/// the only ones looked at.
fn bowls(sand: &[f32], near: &[bool], w: usize, h: usize, n: usize) -> Rgba {
    let (pw, ph) = (w * n, h * n);
    // the outline blurred, along x and then along z
    let r = (3.0 * SOFT * n as f32).ceil() as i32;
    let kernel: Vec<f32> = (-r..=r).map(|d| (-0.5 * (d as f32 / (SOFT * n as f32)).powi(2)).exp()).collect();
    let total: f32 = kernel.iter().sum();
    let live = |i: usize, j: usize| near[j / n * w + i / n];
    let blur = |src: &[f32], along_x: bool| {
        let mut out = vec![0f32; pw * ph];
        for j in 0..ph {
            for i in (0..pw).filter(|&i| live(i, j)) {
                let mut s = 0.0;
                for (k, d) in kernel.iter().zip(-r..) {
                    let (x, y) = if along_x { (i as i32 + d, j as i32) } else { (i as i32, j as i32 + d) };
                    if x >= 0 && y >= 0 && x < pw as i32 && y < ph as i32 {
                        s += k * src[y as usize * pw + x as usize];
                    }
                }
                out[j * pw + i] = s / total;
            }
        }
        out
    };
    let soft = blur(&blur(sand, true), false);
    // steep under the lip, easing out to a level floor
    let deep = |i: usize, j: usize| {
        let t = ((soft[j * pw + i] - 0.42) / 0.56).clamp(0.0, 1.0);
        1.0 - (1.0 - t) * (1.0 - t)
    };
    let mut img = Rgba::new(pw as u32, ph as u32);
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    for (k, p) in img.px.chunks_exact_mut(4).enumerate() {
        let (i, j) = (k % pw, k / pw);
        (p[0], p[1]) = (128, 128);
        if !live(i, j) {
            continue;
        }
        let texel = 2.0 * TILE_SIZE / n as f32;
        let dx = (deep((i + 1).min(pw - 1), j) - deep(i.saturating_sub(1), j)) * DEPTH / texel;
        let dz = (deep(i, (j + 1).min(ph - 1)) - deep(i, j.saturating_sub(1))) * DEPTH / texel;
        // the ground falls towards the middle, so the normal leans that way
        (p[0], p[1]) = (byte(dx / LEAN * 0.5 + 128.0 / 255.0), byte(dz / LEAN * 0.5 + 128.0 / 255.0));
        p[2] = byte(deep(i, j));
        p[3] = byte((soft[j * pw + i] * 4.0).min(1.0));
    }
    img
}

impl App {
    /// Which part of the ground picture for (texture type, set, variation) is sand, None without one.
    fn fx_sand_shape(&mut self, ty: i32, set: i32, variation: i32) -> Option<Shape> {
        let p = self.catalog.pick(ty, set, variation).cloned()?;
        if let Some(s) = self.fx.bunkers.shapes.get(&p) {
            return s.clone();
        }
        let read = |p: &PathBuf| {
            let own = crate::packart::terrain_picture(p);
            own.or_else(|| sg_core::fsutil::read_file(p).and_then(|d| sg_core::assets::decode_bmp(&d).ok()))
        };
        let plain = self.catalog.pick(ty, set, 0).cloned().and_then(|p| read(&p));
        let round = self.catalog.pick(ty, set, 3).cloned().and_then(|p| read(&p));
        let shape = match (read(&p), plain, round) {
            (Some(img), Some(plain), Some(round)) if variation != 0 => {
                // the round piece's corners are always the ground beside the sand
                let c = [(0.0, 0.0), (0.92, 0.0), (0.0, 0.92), (0.92, 0.92)].map(|(x, y)| mean(&round, x..x + 0.08, y..y + 0.08));
                let ground = std::array::from_fn(|k| c.iter().map(|c| c[k]).sum::<f32>() / 4.0);
                Some(Arc::new(sand_in(&img, mean(&plain, 0.0..1.0, 0.0..1.0), ground)))
            }
            _ => Some(Arc::new(vec![1.0; GRID * GRID])),
        };
        self.fx.bunkers.shapes.insert(p, shape.clone());
        shape
    }

    /// What the bowls' map is made from: the bunkers, their pictures and the ground within two tiles of them. 0 with none.
    fn fx_bunker_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let t = &self.terrain;
        let mut k = std::collections::hash_map::DefaultHasher::new();
        let mut any = false;
        for (i, _) in t.ty.iter().enumerate().filter(|(_, &ty)| is_bunker(ty as i32)) {
            any = true;
            (i, t.variation[i], t.set[i]).hash(&mut k);
            let (x, y) = (i as i32 % t.w, i as i32 / t.w);
            for d in 0..25 {
                t.type_at(x + d % 5 - 2, y + d / 5 - 2).hash(&mut k);
            }
        }
        (t.w, t.h, t.curved, if t.curved { 0 } else { t.sand_phase }, self.theme).hash(&mut k);
        if any {
            k.finish().max(1)
        } else {
            0
        }
    }

    /// Makes the bowls' map when a bunker, its picture or the ground round it changed (with the terrain's meshes).
    pub(crate) fn fx_bunker_map(&mut self, g: &mut Gfx) {
        let s = crate::fx::settings();
        let key = if s.bunkers && s.lighting { self.fx_bunker_key() } else { 0 };
        if self.fx.bunkers.current(key) {
            return;
        }
        self.fx.bunkers.key = key;
        if let Some(old) = self.fx.bunkers.map.take() {
            g.ctx.delete_texture(old);
        }
        if key == 0 {
            return;
        }
        let t0 = crate::app::now();
        let img = self.fx_bunker_bowls();
        if std::env::var_os("SG_FX_LOG").is_some() {
            println!("fx: bunkers' bowls {}x{} in {:.0} ms", img.w, img.h, (crate::app::now() - t0) * 1000.0);
        }
        self.fx.bunkers.map = Some(g.ctx.new_texture_from_data_and_format(
            &img.px,
            TextureParams { width: img.w, height: img.h, format: TextureFormat::RGBA8, ..Default::default() },
        ));
    }

    fn fx_bunker_bowls(&mut self) -> Rgba {
        let n = per_tile(&self.terrain);
        let (w, h) = (self.terrain.w.max(1) as usize, self.terrain.h.max(1) as usize);
        let mut sand = vec![0f32; w * n * h * n];
        let mut near = vec![false; w * h];
        let pit = pit();
        let mut tris = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let ty = self.terrain.type_at(x as i32, y as i32);
                if !is_bunker(ty) {
                    continue;
                }
                for b in y.saturating_sub(1)..(y + 2).min(h) {
                    near[b * w + x.saturating_sub(1)..b * w + (x + 2).min(w)].fill(true);
                }
                if self.terrain.curved && ty == TT_SAND as i32 {
                    continue;
                }
                tris.clear();
                build_tile_triangles(&self.terrain, x as i32, y as i32, &mut tris);
                let shapes: Vec<Option<Shape>> = if ty == TT_SAND as i32 {
                    tris.iter().map(|t| self.fx_sand_shape(t.tex_type, t.set, t.variation)).collect()
                } else {
                    Vec::new()
                };
                let (ox, oz) = (x as f32 - w as f32 * 0.5, y as f32 - h as f32 * 0.5);
                for j in 0..n {
                    for i in 0..n {
                        let (u, v) = ((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32);
                        let o = &mut sand[(y * n + j) * w * n + x * n + i];
                        if ty == TT_POT_SAND_BUNKER as i32 {
                            *o = at(&pit, u, v);
                            continue;
                        }
                        let (px, pz) = ((ox + u) * TILE_SIZE, (oz + v) * TILE_SIZE);
                        if let Some(k) = tris.iter().position(|t| holds(t, px, pz)) {
                            *o = shapes[k].as_ref().map_or(1.0, |s| at(s, u, v));
                        }
                    }
                }
            }
        }
        if self.terrain.curved {
            // the Curved ground extra's sand, inside the collar its pictures draw round it (curved.rs `colour`)
            let t = &self.terrain;
            let of = |x: i32, y: i32| t.inside(x, y).then(|| t.ty[t.tile_index(x, y)]);
            for (k, _) in near.iter().enumerate().filter(|(_, &near)| near) {
                let (x, y) = (k % w, k / w);
                let own = t.ty[k];
                if own == TT_POT_SAND_BUNKER || own != TT_SAND && sg_core::curves::whole(own) {
                    continue;
                }
                let hood = Hood::new(of, x as i32, y as i32);
                for (j, i) in (0..n * n).map(|p| (p / n, p % n)) {
                    let deep = if hood.mixed {
                        let hit = hood.hit((i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32);
                        let half = if hit.across.wild() { 0.075 } else { 0.035 };
                        ((hit.dist - half) / 0.06 + 0.5).clamp(0.0, 1.0) * (hit.on == Kind::Sand) as u8 as f32
                    } else {
                        (own == TT_SAND) as u8 as f32
                    };
                    sand[(y * n + j) * w * n + x * n + i] = deep;
                }
            }
        }
        bowls(&sand, &near, w, h, n)
    }

    /// The bowls' map and the terrain shader's uniform for it: (towards the light along the ground, world x and z; 1 / the
    /// map's width and depth in world units); None with no bunkers or the option off.
    pub(crate) fn fx_bunker_uniform(&self) -> Option<(TextureId, [f32; 4])> {
        let map = self.fx.bunkers.map?;
        let (w, h) = (self.terrain.w.max(1) as f32 * TILE_SIZE, self.terrain.h.max(1) as f32 * TILE_SIZE);
        let l = from_behind(self.fx.atmos.shadow_dir, &crate::fx::view_rotation(self));
        Some((map, [l[0], l[1], 1.0 / w, 1.0 / h]))
    }
}

/// The light on a bowl, along the ground (world x and z): on the screen's left or right as the cast shadows (`shadow_dir`)
/// have the sun, but always from behind. So the original's art has it: its relief (a bunker's lip, a pot bunker's walls) is
/// painted lit from the upper left and its shadows fall to the upper right. Lit from the front, a hollow reads as a mound.
fn from_behind(shadow_dir: [f32; 2], rot: &[f32; 16]) -> [f32; 2] {
    let unit = |v: [f32; 2]| {
        let l = v[0].hypot(v[1]).max(1e-4);
        [v[0] / l, v[1] / l]
    };
    let (right, up) = (unit([rot[0], rot[8]]), unit([rot[1], rot[9]]));
    let x = -(shadow_dir[0] * right[0] + shadow_dir[1] * right[1]);
    let y = shadow_dir[0] * up[0] + shadow_dir[1] * up[1];
    // (a little up the screen at the least, and no jump as the sun goes round)
    let y = (y * y + 0.05).sqrt();
    unit([right[0] * x + up[0] * y, right[1] * x + up[1] * y])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bowl_leans_to_its_middle_and_ends_at_its_edge() {
        // one tile of sand in the middle of three by three
        let (w, h, n) = (3, 3, 16);
        let mut sand = vec![0f32; w * n * h * n];
        for j in n..2 * n {
            sand[j * w * n + n..j * w * n + 2 * n].fill(1.0);
        }
        let img = bowls(&sand, &[true; 9], w, h, n);
        let px = |i: usize, j: usize| &img.px[(j * w * n + i) * 4..(j * w * n + i) * 4 + 4];
        let mid = n + n / 2;
        assert!(px(mid, mid)[2] > 240, "the floor lies deep");
        assert!(px(n + 1, mid)[0] > 150 && px(2 * n - 2, mid)[0] < 106, "the sides lean inwards");
        assert!((px(n + 1, mid)[1] as i32 - 128).abs() <= 2);
        assert_eq!(px(3, mid), &[128, 128, 0, 0], "the ground away from it is as it was");
    }

    #[test]
    fn a_map_from_another_course_is_not_kept_on_land_without_bunkers() {
        let mut b = BunkerState::default();
        assert!(b.current(0) && !b.current(5));
        b.map = Some(TextureId::from_raw_id(miniquad::RawId::OpenGl(1)));
        b.key = 5;
        assert!(b.current(5) && !b.current(0));
        // a new game loads its pictures anew, and its land has no bunkers yet
        b.forget();
        assert!(!b.current(0) && !b.current(5));
    }

    #[test]
    fn sand_is_told_from_the_ground_beside_it() {
        let mut img = Rgba::new(64, 64);
        for (k, p) in img.px.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(if k % 64 < 32 { &[70, 120, 60, 255] } else { &[240, 238, 210, 255] });
        }
        let s = sand_in(&img, [242.0, 240.0, 212.0], [72.0, 118.0, 62.0]);
        assert_eq!((at(&s, 0.2, 0.5), at(&s, 0.8, 0.5)), (0.0, 1.0));
    }
}
