//! The "Rock and snow on high ground" extra (extras.rs `high_ground`; the port's own): on a Giant map, whose hills may stand
//! up to +50 (sg_core::terrain::TALL_TOP), the ground above about +24 fades into bare rock, steep faces first, and above
//! about +40 into snow, so a mountain reads as one from above and from the walk camera. It is a look only: the tiles keep
//! their types, so play, prices and the golfers are unchanged. Each theme has its own mountains (`Look`): Parkland grey
//! rock and snow, Links the same with the snow a little higher, Desert sandstone-tinted rock from lower down and no
//! snow, Tropical dark volcanic rock on the upper slopes and no snow. The rock is the theme's own cliff picture (type
//! 31; the original Desert one is Parkland's grey), or Parkland's where the theme has none (Links and Tropical in the
//! original art), tinted per theme; the snow is drawn here, a pale
//! grain. Both are laid over the ground as blended overlays (like the paths), with the strength in each vertex's alpha,
//! broken up by a smooth noise so the edges wander. Fairways, greens, tees, bunkers, water and buildings keep their own
//! look.
use crate::app::{App, Batch};
use crate::gfx::{Gfx, Vert};
use miniquad::TextureId;
use sg_core::assets::Rgba;
use sg_core::terrain::{build_tile_triangles, exe_high_for, EXE_HIGH, HEIGHT_STEP, TT_CLIFF};
use std::collections::BTreeMap;

/// A theme's mountains: the levels where the rock starts and is full and where the snow does (none: no snow), before the
/// noise; how much of the rock shows at most; its tint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub rock: (f32, f32),
    pub snow: Option<(f32, f32)>,
    pub rock_alpha: f32,
    pub tint: [f32; 3],
}

/// By the port's theme (0 Parkland, 1 Links, 2 Desert, 3 Tropical).
pub fn look(theme: usize) -> Look {
    match theme {
        1 => Look { rock: (22.0, 32.0), snow: Some((44.0, 47.0)), rock_alpha: 0.75, tint: [0.92, 0.93, 0.94] },
        2 => Look { rock: (16.0, 28.0), snow: None, rock_alpha: 0.95, tint: [1.08, 0.8, 0.6] },
        3 => Look { rock: (26.0, 38.0), snow: None, rock_alpha: 0.8, tint: [0.62, 0.6, 0.58] },
        _ => Look { rock: (24.0, 34.0), snow: Some((41.0, 44.0)), rock_alpha: 0.7, tint: [0.96, 0.93, 0.88] },
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth value noise over the world, 0..1, `size` world units across a blob; the same at a point every tile shares.
fn noise(x: f32, z: f32, size: f32) -> f32 {
    let (fx, fz) = (x / size, z / size);
    let (ix, iz) = (fx.floor(), fz.floor());
    let (u, v) = (fx - ix, fz - iz);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let (ix, iz) = (ix as i32, iz as i32);
    let a = hash(ix, iz) + (hash(ix + 1, iz) - hash(ix, iz)) * u;
    let b = hash(ix, iz + 1) + (hash(ix + 1, iz + 1) - hash(ix, iz + 1)) * u;
    a + (b - a) * v
}

/// How much rock and how much snow a ground point shows in a theme's `Look`: its height (world units), slope (1 - the
/// normal's up part) and place.
pub fn cover(lk: &Look, y: f32, steep: f32, x: f32, z: f32) -> (f32, f32) {
    let level = y / HEIGHT_STEP;
    // a steep face goes to rock sooner, and holds less snow; the snow's edge wanders in finer patches than the rock's
    let steep = smooth(0.02, 0.12, steep);
    let r = level + (noise(x, z, 300.0) - 0.5) * 6.0;
    let s = level + (noise(x, z, 140.0) - 0.5) * 5.0 + (noise(x + 7000.0, z, 60.0) - 0.5) * 3.0;
    let rock = smooth(lk.rock.0 - 6.0 * steep, lk.rock.1 - 6.0 * steep, r);
    let snow = lk.snow.map_or(0.0, |(a, b)| smooth(a + 3.0 * steep, b + 3.0 * steep, s));
    (rock, snow)
}

/// Tiles that keep their own look under the rock and snow: tees, greens, fairways, bunkers, water, buildings and the land
/// outside the property.
fn keeps_own(ty: i32) -> bool {
    matches!(ty, 0 | 1 | 2 | 3 | 7 | 9 | 17 | 20 | 21 | 22 | 23 | 24 | 25 | 26 | 27)
}

/// The snow's picture: a pale grain, a little blue, opaque (the overlay's strength is in the vertices).
fn snow_picture() -> Rgba {
    const N: u32 = 64;
    let mut img = Rgba::new(N, N);
    for y in 0..N {
        for x in 0..N {
            let g = hash(x as i32, y as i32);
            let s = 0.5 * hash(x as i32 / 4 + 100, y as i32 / 4) + 0.5 * hash(x as i32 / 2 + 200, y as i32 / 2);
            let l = 0.86 + 0.08 * s + 0.05 * g;
            let p = ((y * N + x) * 4) as usize;
            img.px[p] = (l * 0.95 * 255.0).min(255.0) as u8;
            img.px[p + 1] = (l * 0.97 * 255.0).min(255.0) as u8;
            img.px[p + 2] = (l * 255.0).min(255.0) as u8;
            img.px[p + 3] = 255;
        }
    }
    img
}

impl App {
    /// Rebuilds the rock and snow overlays (`high_batches`); none unless the extra is ticked and the map can stand taller
    /// than the original's +10.
    pub(crate) fn build_high_ground(&mut self, g: &mut Gfx) {
        self.high_ground_on = crate::extras::high_ground();
        if !crate::extras::high_ground() || exe_high_for(self.terrain.w) <= EXE_HIGH {
            return;
        }
        let lk = look(self.theme);
        // nothing stands high enough: no overlay at all
        let low = (lk.rock.0 - 12.0) as i8;
        if !self.terrain.corner.iter().any(|&c| c >= low) {
            return;
        }
        // the cliff picture's first set only: a pack may give set A alone (the original art does), and mixing it with
        // another set's pictures from the base art patches the hill tile by tile
        let mut rock_texs = Vec::new();
        if let Some(t) = self.catalog.pick(TT_CLIFF as i32, 0, 0).cloned().and_then(|p| self.texture_for(g, &p)) {
            rock_texs.push(t);
        }
        // a theme with no cliff picture of its own borrows Parkland's
        if rock_texs.is_empty() {
            let p = self.game_path(&format!("Data/Textures/{}/CliffA0001.bmp", crate::app::THEMES[0]));
            if let Some(t) = self.texture_for(g, &p) {
                rock_texs.push(t);
            }
        }
        let snow_tex = match self.high_snow {
            Some(t) => t,
            None => {
                let t = g.texture(&snow_picture(), true);
                self.high_snow = Some(t);
                t
            }
        };
        let mut rock: Vec<Vec<Vert>> = vec![Vec::new(); rock_texs.len()];
        let mut snow: Vec<Vert> = Vec::new();
        let mut tris = Vec::new();
        for y in 0..self.terrain.h {
            for x in 0..self.terrain.w {
                if keeps_own(self.terrain.type_at(x, y)) {
                    continue;
                }
                let l = self.terrain.tile_levels(x, y);
                if (*l.iter().max().unwrap_or(&0) as f32) < lk.rock.0 - 12.0 {
                    continue;
                }
                tris.clear();
                build_tile_triangles(&self.terrain, x, y, &mut tris);
                for t in &tris {
                    if t.shore != 0 {
                        continue;
                    }
                    let c: Vec<(f32, f32)> = t.v.iter().map(|v| cover(&lk, v.y, 1.0 - v.ny, v.x, v.z)).collect();
                    // a hair above the ground, so the overlay wins the depth test without floating
                    let vert = |v: &sg_core::terrain::Vertex, a: f32, tint: [f32; 3]| Vert {
                        pos: [v.x, v.y + 0.3, v.z],
                        uv: [v.u, v.v],
                        normal: [v.nx, v.ny, v.nz],
                        color: [tint[0], tint[1], tint[2], a],
                    };
                    // the rock in the theme's tint and never quite opaque, so the ground's own grain shows through it
                    if c.iter().any(|q| q.0 > 0.01) && !rock_texs.is_empty() {
                        let k = (hash(x + 911, y - 377) * rock_texs.len() as f32) as usize % rock_texs.len();
                        let a = lk.rock_alpha;
                        rock[k].extend(t.v.iter().zip(&c).map(|(v, q)| vert(v, a * q.0 * (1.0 - 0.8 * q.1), lk.tint)));
                    }
                    if c.iter().any(|q| q.1 > 0.01) {
                        snow.extend(t.v.iter().zip(&c).map(|(v, q)| vert(v, q.1, [1.0; 3])));
                    }
                }
            }
        }
        let mut map: BTreeMap<usize, (TextureId, Vec<Vert>)> = BTreeMap::new();
        for (k, (t, v)) in rock_texs.into_iter().zip(rock).enumerate() {
            if !v.is_empty() {
                map.insert(k, (t, v));
            }
        }
        if !snow.is_empty() {
            map.insert(9, (snow_tex, snow));
        }
        self.high_batches = map.into_values().map(|(tex, v)| Batch { tex, mesh: g.mesh(&v) }).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_ground_shows_neither_and_the_top_is_snow() {
        let lk = look(0);
        for (x, z) in [(0.0, 0.0), (1234.0, -800.0), (-4000.0, 3100.0)] {
            assert_eq!(cover(&lk, 15.0 * HEIGHT_STEP, 0.0, x, z), (0.0, 0.0));
            let (r, s) = cover(&lk, 50.0 * HEIGHT_STEP, 0.0, x, z);
            assert!(r > 0.99 && s > 0.99, "{r} {s}");
        }
        // a steep face at +27 is already rock where level ground is still grass
        let (flat, _) = cover(&lk, 27.0 * HEIGHT_STEP, 0.0, 0.0, 0.0);
        let (steep, _) = cover(&lk, 27.0 * HEIGHT_STEP, 0.2, 0.0, 0.0);
        assert!(steep > flat + 0.2);
    }

    #[test]
    fn no_snow_in_the_desert_or_the_tropics() {
        for theme in [2, 3] {
            let (r, s) = cover(&look(theme), 50.0 * HEIGHT_STEP, 0.0, 0.0, 0.0);
            assert!(r > 0.99 && s == 0.0, "theme {theme}");
        }
        // the desert's bare rock starts lower than the parkland's
        let at = 22.0 * HEIGHT_STEP;
        assert!(cover(&look(2), at, 0.0, 0.0, 0.0).0 > cover(&look(0), at, 0.0, 0.0, 0.0).0);
        assert!(cover(&look(1), 50.0 * HEIGHT_STEP, 0.0, 0.0, 0.0).1 > 0.99, "links keeps its snow");
    }
}
