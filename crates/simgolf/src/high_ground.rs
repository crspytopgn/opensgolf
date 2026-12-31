//! The "Rock and snow on high ground" extra (extras.rs `high_ground`; the port's own): on a Giant map, whose hills may stand
//! up to +50 (sg_core::terrain::TALL_TOP), the ground above about +24 fades into bare rock, steep faces first, and above
//! about +40 into snow, so a mountain reads as one from above and from the walk camera. It is a look only: the tiles keep
//! their types, so play, prices and the golfers are unchanged. Each theme has its own mountains (`Look`): Parkland grey
//! rock and snow, Links the same with the snow a little higher, Desert sandstone-tinted rock from lower down and no
//! snow, Tropical dark volcanic rock on the upper slopes and no snow. The rock is the theme's own cliff picture (type
//! 31; the original Desert one is Parkland's grey), or Parkland's where the theme has none (Links and Tropical in the
//! original art), tinted per theme; the snow is drawn here, a pale grain. Both lie on the ground as the original's own ground
//! types do: at full strength, in the size of picture the ground has, with a ragged edge cut texel by texel into the picture
//! (`cut`) and a thin dark line of shade along it, never a soft fade. So each half-tile square takes one of sixteen cuts of the
//! picture, by which of its four corners are rock (or snow). Fairways, greens, tees, bunkers, water and buildings keep their
//! own look.
use crate::app::{App, Batch};
use crate::gfx::{Gfx, Vert};
use miniquad::TextureId;
use sg_core::assets::Rgba;
use sg_core::terrain::{build_tile_triangles, exe_high_for, steep_repeat, Vertex, EXE_HIGH, HEIGHT_STEP, TILE_SIZE, TT_CLIFF};
use std::path::Path;

/// A theme's mountains: the levels where the rock starts and is full and where the snow does (none: no snow), before the
/// noise; the rock's tint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub rock: (f32, f32),
    pub snow: Option<(f32, f32)>,
    pub tint: [f32; 3],
}

/// By the port's theme (0 Parkland, 1 Links, 2 Desert, 3 Tropical).
pub fn look(theme: usize) -> Look {
    match theme {
        1 => Look { rock: (22.0, 32.0), snow: Some((44.0, 47.0)), tint: [1.06, 1.07, 1.08] },
        2 => Look { rock: (16.0, 28.0), snow: None, tint: [1.08, 0.8, 0.6] },
        3 => Look { rock: (26.0, 38.0), snow: None, tint: [0.62, 0.6, 0.58] },
        _ => Look { rock: (24.0, 34.0), snow: Some((41.0, 44.0)), tint: [1.1, 1.07, 1.02] },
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
    let r = level + (noise(x, z, 300.0) - 0.5) * 6.0 + (noise(x - 5000.0, z, 120.0) - 0.5) * 7.0;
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

/// The snow's picture: a pale grain, a little blue, texel by texel as the original's ground has it.
fn snow_picture() -> Rgba {
    const N: u32 = 64;
    let mut img = Rgba::new(N, N);
    let at = |x: u32, y: u32, k: i32| hash((x % N) as i32 + k, (y % N) as i32);
    for y in 0..N {
        for x in 0..N {
            // (soft drifts lying aslant, as the grass's strokes do, under the grain of single texels)
            let drift = (0..5).map(|i| at(x + i, y + N - i, 300)).sum::<f32>() / 5.0;
            let l = 0.72 + 0.20 * drift + 0.17 * at(x, y, 0);
            let p = ((y * N + x) * 4) as usize;
            for (c, tint) in [0.94, 0.975, 1.02].into_iter().enumerate() {
                img.px[p + c] = (l * tint * 255.0).min(255.0) as u8;
            }
            img.px[p + 3] = 255;
        }
    }
    img
}

/// Noise that repeats with the picture: 0..1 at (u, v) of it, `cells` blobs across.
fn wrapped(u: f32, v: f32, cells: i32) -> f32 {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (smooth(0.0, 1.0, x - ix as f32), smooth(0.0, 1.0, y - iy as f32));
    let h = |i: i32, j: i32| hash(i.rem_euclid(cells) + 31 * cells, j.rem_euclid(cells));
    let a = h(ix, iy) * (1.0 - fx) + h(ix + 1, iy) * fx;
    let b = h(ix, iy + 1) * (1.0 - fx) + h(ix + 1, iy + 1) * fx;
    a * (1.0 - fy) + b * fy
}

/// A picture cut to where it lies, the same for each quarter of it: `mask` has a bit for each corner of a quarter that is
/// covered (1 north-west, 2 north-east, 4 south-west, 8 south-east). The ragged line between runs on from one quarter, and one
/// tile, to the next, as it depends on the two corners of an edge and the place along it alone.
fn cut(img: &Rgba, mask: usize) -> Rgba {
    let mut out = img.clone();
    let bit = |k: usize| (mask >> k & 1) as f32;
    let (w, h) = (img.w as usize, img.h as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let (fu, fv) = (u * 2.0 % 1.0, v * 2.0 % 1.0);
            let b = (bit(0) * (1.0 - fu) + bit(1) * fu) * (1.0 - fv) + (bit(2) * (1.0 - fu) + bit(3) * fu) * fv;
            let b = b + 0.62 * (wrapped(u, v, 11) - 0.5) + 0.22 * (wrapped(u, v, 29) - 0.5);
            let q = &mut out.px[(y * w + x) * 4..][..4];
            if b < 0.5 {
                q[3] = 0;
            }
            // the shade along its edge
            if b < 0.57 {
                q[..3].iter_mut().for_each(|c| *c = (*c as f32 * 0.75) as u8);
            }
        }
    }
    out
}

/// The rock's and the snow's sixteen cuts as textures (none for the first, which shows nothing), and the picture of the rock
/// they were made from: remade when that one is.
pub struct Art {
    from: Option<TextureId>,
    rock: Vec<TextureId>,
    snow: Vec<TextureId>,
}

/// The picture of a ground file as `App::texture_for` draws it.
fn ground_picture(path: &Path) -> Option<Rgba> {
    let pack = crate::packart::active().then(|| crate::packart::terrain_picture(path)).flatten();
    let hd = || crate::hd::active().then(|| crate::hd::picture(path)).flatten();
    pack.or_else(hd).or_else(|| sg_core::assets::decode_bmp(&sg_core::fsutil::read_file(path)?).ok())
}

impl App {
    /// Rebuilds the rock and snow overlays (`high_batches`); none unless the extra is ticked and the map can stand taller
    /// than the original's +10.
    pub(crate) fn build_high_ground(&mut self, g: &mut Gfx) {
        self.high_ground_on = crate::extras::high_ground();
        if !crate::extras::high_ground() || exe_high_for(self.terrain.w) <= EXE_HIGH {
            return;
        }
        let mut lk = look(self.theme);
        // (a property a pack adds may say that no snow lies there, whatever theme it borrows)
        if self.bare_peaks {
            lk.snow = None;
        }
        // nothing stands high enough: no overlay at all
        let low = (lk.rock.0 - 12.0) as i8;
        if !self.terrain.corner.iter().any(|&c| c >= low) {
            return;
        }
        // the cliff picture's first set only: a pack may give set A alone (the original art does), and mixing it with
        // another set's pictures from the base art patches the hill tile by tile; a theme with no cliff picture of its own
        // borrows Parkland's
        let own = self.catalog.pick(TT_CLIFF as i32, 0, 0).cloned();
        let borrowed = self.game_path(&format!("Data/Textures/{}/CliffA0001.bmp", crate::app::THEMES[0]));
        let rock = own.into_iter().chain([borrowed]).find_map(|p| Some((self.texture_for(g, &p)?, p)));
        self.high_ground_art(g, rock, lk.snow.is_some());
        let Some(art) = &self.high_art else { return };
        // for each cut, the ground that shows it
        let mut layers: [Vec<Vec<Vert>>; 2] = std::array::from_fn(|_| vec![Vec::new(); 16]);
        let mut tris = Vec::new();
        for y in 0..self.terrain.h {
            for x in 0..self.terrain.w {
                if keeps_own(self.terrain.type_at(x, y)) {
                    continue;
                }
                let l = self.terrain.tile_levels(x, y);
                if (*l.iter().max().unwrap_or(&0) as f32) < low as f32 {
                    continue;
                }
                tris.clear();
                build_tile_triangles(&self.terrain, x, y, &mut tris);
                if tris.iter().any(|t| t.shore != 0) {
                    continue;
                }
                // the tile's half-picture squares (more of them on a steep face, whose picture repeats) and their corners
                let (nx, ny) = steep_repeat(&self.terrain, x, y);
                let plain = tris.len() > 8;
                let (nx, ny) = if plain { (nx * 2, ny * 2) } else { (2, 2) };
                let ox = (x as f32 - self.terrain.w as f32 * 0.5) * TILE_SIZE;
                let oz = (y as f32 - self.terrain.h as f32 * 0.5) * TILE_SIZE;
                let place = |v: &Vertex| ((v.x - ox) / TILE_SIZE * nx as f32, (v.z - oz) / TILE_SIZE * ny as f32);
                let mut covered = vec![[false; 2]; ((nx + 1) * (ny + 1)) as usize];
                for v in tris.iter().flat_map(|t| &t.v) {
                    let (i, j) = place(v);
                    let (rock, snow) = cover(&lk, v.y, 1.0 - v.ny, v.x, v.z);
                    covered[(j.round() as i32 * (nx + 1) + i.round() as i32) as usize] = [rock > 0.5, snow > 0.5];
                }
                for t in &tris {
                    let at = t.v.each_ref().map(place);
                    let i = (at.iter().map(|p| p.0).sum::<f32>() / 3.0) as i32;
                    let j = (at.iter().map(|p| p.1).sum::<f32>() / 3.0) as i32;
                    let c = j * (nx + 1) + i;
                    let masks: [usize; 2] = std::array::from_fn(|k| {
                        [c, c + 1, c + nx + 1, c + nx + 2].iter().enumerate().map(|(b, &p)| (covered[p as usize][k] as usize) << b).sum()
                    });
                    for (k, tint) in [lk.tint, [1.0; 3]].into_iter().enumerate() {
                        // (rock under snow that hides it all is left out)
                        if masks[k] == 0 || (k == 0 && masks[1] == 15) {
                            continue;
                        }
                        // a hair above the ground, so the overlay wins the depth test without floating
                        let up = 0.3 + 0.2 * k as f32;
                        layers[k][masks[k]].extend(t.v.iter().zip(&at).map(|(v, p)| Vert {
                            pos: [v.x, v.y + up, v.z],
                            uv: [((i % 2) as f32 + p.0 - i as f32) * 0.5, ((j % 2) as f32 + p.1 - j as f32) * 0.5],
                            normal: [v.nx, v.ny, v.nz],
                            color: [tint[0], tint[1], tint[2], 1.0],
                        }));
                    }
                }
            }
        }
        // the snow after all the rock
        let mut batches = Vec::new();
        for (texs, layer) in [&art.rock, &art.snow].into_iter().zip(layers) {
            for (mask, v) in layer.into_iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                if let Some(&tex) = texs.get(mask - 1) {
                    batches.push(Batch { tex, mesh: g.mesh(&v) });
                }
            }
        }
        self.high_batches = batches;
    }

    /// Lets go of the cuts, when the textures they were made beside go.
    pub(crate) fn forget_high_art(&mut self, g: &mut Gfx) {
        if let Some(old) = self.high_art.take() {
            // (Compare with the original keeps the textures it has made)
            if !crate::gfx::keeping_textures() {
                old.rock.into_iter().chain(old.snow).for_each(|t| g.ctx.delete_texture(t));
            }
        }
    }

    /// Makes the cuts of the rock's picture (its texture and file; none: no rock) and of the snow's, unless they are there.
    fn high_ground_art(&mut self, g: &mut Gfx, rock: Option<(TextureId, std::path::PathBuf)>, snowy: bool) {
        let from = rock.as_ref().map(|r| r.0);
        if self.high_art.as_ref().is_some_and(|a| a.from == from) {
            return;
        }
        self.forget_high_art(g);
        let mut cuts = |img: Rgba| -> Vec<TextureId> { (1..16).map(|m| g.texture(&cut(&img, m), true)).collect() };
        let rock = rock.and_then(|r| ground_picture(&r.1)).map(|mut img| {
            // a world's rock may be nearly as pale as the snow on it: then a shade darker, or the snow would not show
            let mean = img.px.chunks_exact(4).map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 765.0).sum::<f32>();
            let mean = mean / (img.px.len() / 4).max(1) as f32;
            if snowy && mean > 0.42 {
                let k = 0.42 / mean;
                img.px.chunks_exact_mut(4).flat_map(|p| &mut p[..3]).for_each(|c| *c = (*c as f32 * k) as u8);
            }
            cuts(img)
        });
        let rock = rock.unwrap_or_default();
        self.high_art = Some(Art { from, rock, snow: cuts(snow_picture()) });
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
    fn the_cuts_join_along_every_edge() {
        let mut img = Rgba::new(64, 64);
        img.px.fill(200);
        let shown = |mask: usize, x: usize, y: usize| cut(&img, mask).px[(y * 64 + x) * 4 + 3] != 0;
        assert!((0..64).all(|i| shown(15, i, i) && !shown(0, i, i)));
        // the east edge of one with its north-east corner covered against the west edge of one with its north-west corner:
        // the line, ragged by texels, crosses at about the same place
        let ends = |mask: usize, x: usize| (0..32).filter(|&y| shown(mask, x, y)).count() as i32;
        assert!((ends(2, 63) - ends(1, 0)).abs() <= 6, "{} {}", ends(2, 63), ends(1, 0));
        assert!((ends(2, 31) - ends(1, 32)).abs() <= 6, "{} {}", ends(2, 31), ends(1, 32));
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
