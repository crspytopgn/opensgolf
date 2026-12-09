//! Enhanced graphics mowing stripes (docs/ENHANCED.md, "Mowing stripes"; the port's own): the fairways and tees mown in
//! light and dark bands running the length of each hole (along the tile grid's axis nearest its line from tee to pin), and the greens cut in a fine
//! checkerboard. They lie over the art's own colours (the original's fairway textures have a faint stripe on the tile
//! grid; these follow the holes instead), a little stronger when the view looks along them, as grass laid by a mower
//! catches the light. Drawing only.
//!
//! The terrain shader (fx_glsl.rs, `mown`) reads the mowing map made here, one texel a tile: r and g the stripes'
//! direction (world x and z, 0.5 none), b the fairway and tee ground, a the green.
use crate::app::App;
use crate::gfx::Gfx;
use miniquad::{TextureFormat, TextureParams};
use sg_core::assets::Rgba;
use sg_core::golfer::Hole;
use sg_core::terrain::{Terrain, TILE_SIZE, TT_TRICKY_GREEN};

/// The stripes' strength: how much lighter and darker the bands are than the art (0..1 of its brightness).
pub const STRENGTH: f32 = 0.13;

/// A hole's line from its back tee (or its forward tee) to its pin, in tile units, or None for an unbuilt hole.
fn hole_line(h: &Hole) -> Option<((f32, f32), (f32, f32))> {
    if h.par == 0 {
        return None;
    }
    let tee = if h.back != (0, 0) { h.back } else { h.fwd };
    let a = (tee.0 as f32 + 0.5, tee.1 as f32 + 0.5);
    let b = (h.pin.0 as f32 + 0.5, h.pin.1 as f32 + 0.5);
    if (b.0 - a.0).hypot(b.1 - a.1) < 1.0 {
        return None;
    }
    Some((a, b))
}

/// How far a point is from a segment.
fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = (dx * dx + dy * dy).max(1e-6);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// The mowing map: one texel a tile (see the module's notes). Each patch of mown ground (fairway, tee and green tiles
/// joined edge to edge) is mown one way: along the tile grid's axis nearest the line of the hole most of its tiles lie
/// nearest (the art's own stripes run on the grid, so the angle stays the original's), and the bands do not turn from
/// tile to tile where two holes' fairways meet. With no hole built they run along the map's x.
pub fn build_mow_map(t: &Terrain, holes: &[Hole]) -> Rgba {
    let (w, h) = (t.w.max(1) as usize, t.h.max(1) as usize);
    let mut img = Rgba::new(w as u32, h as u32);
    let lines: Vec<_> = holes.iter().skip(1).take(18).filter_map(hole_line).collect();
    let kind = |x: usize, y: usize| -> (bool, bool) {
        let ty = t.type_at(x as i32, y as i32);
        match ty {
            0 | 2 | 3 => (true, false),
            1 => (false, true),
            _ if ty == TT_TRICKY_GREEN as i32 => (false, true),
            _ => (false, false),
        }
    };
    let nearest = |x: usize, y: usize| -> Option<usize> {
        let p = (x as f32 + 0.5, y as f32 + 0.5);
        (0..lines.len()).min_by(|&i, &j| seg_dist(p, lines[i].0, lines[i].1).total_cmp(&seg_dist(p, lines[j].0, lines[j].1)))
    };
    let mut dir = vec![(1.0f32, 0.0f32); w * h];
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    let mut patch = Vec::new();
    for start in 0..w * h {
        let (sx, sy) = (start % w, start / w);
        let (f, g) = kind(sx, sy);
        if seen[start] || !(f || g) {
            continue;
        }
        patch.clear();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            patch.push(i);
            let (x, y) = (i % w, i / w);
            let mut go = |nx: usize, ny: usize| {
                let j = ny * w + nx;
                let (f, g) = kind(nx, ny);
                if !seen[j] && (f || g) {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                go(x - 1, y);
            }
            if x + 1 < w {
                go(x + 1, y);
            }
            if y > 0 {
                go(x, y - 1);
            }
            if y + 1 < h {
                go(x, y + 1);
            }
        }
        let mut votes = vec![0usize; lines.len()];
        for &i in &patch {
            if let Some(k) = nearest(i % w, i / w) {
                votes[k] += 1;
            }
        }
        let d = (0..lines.len())
            .max_by_key(|&k| (votes[k], usize::MAX - k))
            .map(|k| {
                let (a, b) = lines[k];
                // along the tile grid, as the art's own stripes run, on the axis the hole mostly runs along
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                if dx.abs() >= dy.abs() {
                    (1.0, 0.0)
                } else {
                    (0.0, 1.0)
                }
            })
            .unwrap_or((1.0, 0.0));
        for &i in &patch {
            dir[i] = d;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (fair, green) = kind(x, y);
            let d = dir[y * w + x];
            let o = (y * w + x) * 4;
            let q = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            img.px[o] = q(d.0);
            img.px[o + 1] = q(d.1);
            img.px[o + 2] = if fair { 255 } else { 0 };
            img.px[o + 3] = if green { 255 } else { 0 };
        }
    }
    img
}

fn mow_key(t: &Terrain, holes: &[Hole]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (t.w, t.h).hash(&mut h);
    t.ty.hash(&mut h);
    for hole in holes.iter().skip(1).take(18) {
        (hole.par, hole.back, hole.fwd, hole.pin).hash(&mut h);
    }
    h.finish()
}

impl App {
    /// The mowing map's texture, made again when the ground's kinds or the holes changed; None while the option is off.
    pub(crate) fn fx_mow_map(&mut self, g: &mut Gfx) -> Option<miniquad::TextureId> {
        let key = mow_key(&self.terrain, &self.club.holes);
        if self.fx.mow.is_none() || self.fx.mow_key != key {
            let img = build_mow_map(&self.terrain, &self.club.holes);
            if let Some(old) = self.fx.mow.take() {
                g.ctx.delete_texture(old);
            }
            let tex = g.ctx.new_texture_from_data_and_format(
                &img.px,
                TextureParams { width: img.w, height: img.h, format: TextureFormat::RGBA8, ..Default::default() },
            );
            self.fx.mow = Some(tex);
            self.fx.mow_key = key;
        }
        self.fx.mow
    }

    /// The terrain shader's mowing uniforms: (strength, 1 / the map's width and depth in world units, world units a pixel).
    pub(crate) fn fx_mow_uniform(&self, upp: f32) -> [f32; 4] {
        let (w, h) = (self.terrain.w.max(1) as f32 * TILE_SIZE, self.terrain.h.max(1) as f32 * TILE_SIZE);
        [STRENGTH, 1.0 / w, 1.0 / h, upp]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distance() {
        assert!((seg_dist((0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)) - 1.0).abs() < 1e-5);
        assert!((seg_dist((3.0, 0.0), (-1.0, 0.0), (1.0, 0.0)) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn stripes_follow_the_nearest_hole() {
        let mut t = Terrain::demo_course(10, 10, 1);
        for v in t.ty.iter_mut() {
            *v = 2;
        }
        t.ty[0] = 4;
        // a row of rough parts the two holes' fairways
        for x in 0..10 {
            t.ty[8 * 10 + x] = 4;
        }
        let mut holes = vec![Hole::default(); 20];
        // hole 1 runs along z on the left, hole 2 along x at the far side
        holes[1].par = 4;
        holes[1].back = (1, 0);
        holes[1].pin = (1, 6);
        holes[2].par = 3;
        holes[2].back = (3, 9);
        holes[2].pin = (9, 9);
        let img = build_mow_map(&t, &holes);
        let px = |x: usize, y: usize| &img.px[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4];
        // near hole 1: along z
        assert_eq!(px(1, 3)[0], 128);
        assert_eq!(px(1, 3)[1], 255);
        // near hole 2: along x
        assert_eq!(px(7, 9)[0], 255);
        assert_eq!(px(7, 9)[1], 128);
        // rough: no stripes
        assert_eq!(px(0, 0)[2], 0);
        assert_eq!(px(1, 3)[2], 255);
    }

    #[test]
    fn greens_are_checkered_and_unbuilt_holes_ignored() {
        let mut t = Terrain::demo_course(4, 4, 1);
        for v in t.ty.iter_mut() {
            *v = 4;
        }
        t.ty[5] = 1;
        let mut holes = vec![Hole::default(); 20];
        holes[1].back = (0, 0);
        holes[1].pin = (3, 3);
        let img = build_mow_map(&t, &holes);
        assert_eq!(img.px[5 * 4 + 3], 255);
        // the unbuilt hole (par 0) leaves the default line along x
        assert_eq!(img.px[5 * 4], 255);
    }
}
