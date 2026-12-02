//! Beyond your land (the Extras box's Play page line, interface extras `sky_beyond` and `land_beyond`; docs/PLAYING.md): what shows past
//! the land the club owns. The original leaves it black: Terrain.dll does not draw out-of-bounds tiles (type 20), and the
//! frame is cleared to black before the course is drawn. With Sky, the sky Enhanced graphics draws behind the course shows
//! there with Classic graphics too. With Blurred land, the land the property does not own yet is drawn as a soft, blurred
//! picture of what it really is (the map the land generator made before it marked the border out of bounds, which is what
//! buying a tract gives back, sg_core::tracts), land goes on past the map's edge for `REACH` tiles and fades into a haze,
//! and a clear line runs round the owned land, so it stays plain what is the club's.
//!
//! The blurred land is one mesh with a colour per tile corner (each tile type's average texture colour, blurred over the
//! neighbours), lit as the ground is, built with the course's batches. Nothing here changes the game: the land past the
//! property is only drawn, and the land screen sells what it always did.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::app::App;
use crate::gfx::{Gfx, Mesh, Mode, Uniforms, Vert};
use sg_core::land;
use sg_core::terrain::{HEIGHT_STEP, TILE_SIZE};

/// Tiles of land drawn past each edge of the map.
pub const REACH: i32 = 64;

/// The blurred land's state, made with the course's batches (`App::rebuild_batches`).
#[derive(Default)]
pub struct Beyond {
    /// The veil over the land past the property: its blurred colours, the woods' canopy and the haze, alpha blended over
    /// `ground` (None while the extra is off).
    pub mesh: Option<Mesh>,
    /// The land past the property in its own ground pictures, softened (`blurred`), one batch per picture.
    pub ground: Vec<crate::app::Batch>,
    /// The line round the owned land: segments in world units.
    pub edges: Vec<[[f32; 3]; 2]>,
    /// The haze the land fades into, also behind it.
    pub haze: [f32; 3],
    /// Whether the batches were built with the blurred land (a change rebuilds them).
    pub built: bool,
    /// Average colour of each texture file (None when it could not be read).
    colours: HashMap<PathBuf, Option<[f32; 3]>>,
    /// A softened copy of each texture file on the GPU (None when it could not be read).
    blurred: HashMap<PathBuf, Option<miniquad::TextureId>>,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Less colourful by `t` (0 as it is, 1 grey).
fn desaturate(c: [f32; 3], t: f32) -> [f32; 3] {
    let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    mix(c, [l, l, l], t)
}

/// Smooth value noise in 0..1 (a hash on the integer lattice, interpolated): the patchwork of woods and rough past the map.
fn noise(x: f32, y: f32) -> f32 {
    let h = |i: i32, j: i32| {
        let mut n = (i.wrapping_mul(374_761_393) ^ j.wrapping_mul(668_265_263)) as u32;
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (smoothstep(0.0, 1.0, x - i as f32), smoothstep(0.0, 1.0, y - j as f32));
    let a = h(i, j) + (h(i + 1, j) - h(i, j)) * fx;
    let b = h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * fx;
    a + (b - a) * fy
}

fn fbm(x: f32, y: f32) -> f32 {
    noise(x, y) * 0.6 + noise(x * 2.3 + 17.0, y * 2.3 - 5.0) * 0.4
}

/// A colour for a tile type when its texture cannot be read.
fn fallback(ty: u8) -> [f32; 3] {
    match ty {
        land::T_WATER | land::T_WETLANDS | land::T_MARSH => [0.25, 0.42, 0.55],
        land::T_WASTE | 7 => [0.78, 0.70, 0.52],
        land::T_ROCKS | land::T_RAVINE => [0.52, 0.50, 0.46],
        _ => [0.36, 0.52, 0.25],
    }
}

fn is_water(ty: u8) -> bool {
    ty == land::T_WATER
}

fn is_trees(ty: u8) -> bool {
    (land::T_TREE..=land::T_ELM).contains(&ty)
}

impl App {
    /// A tile's real type: its own, or for out-of-bounds land the type the land generator gave it before it marked the border
    /// (rough when that is not known), with the variation byte (water's depth).
    fn beyond_real(&self, x: i32, y: i32) -> (u8, u8) {
        let i = self.terrain.tile_index(x, y);
        let t = self.terrain.ty[i];
        if t != land::T_OUT {
            return (t, self.terrain.variation[i]);
        }
        if let Some(l) = self.land.as_ref() {
            let k = (x * l.n + y) as usize;
            if l.n == self.terrain.w && l.original.len() == self.terrain.ty.len() && l.original[k] != land::T_OUT {
                let o = l.original[k];
                let v = if o == land::T_WATER { l.var.get(k).copied().unwrap_or(0) } else { 0 };
                return (o, v);
            }
        }
        (land::T_ROUGH, 0)
    }

    /// The average colour of a tile type's plain picture in a texture set (the ground's own lighting adds the rest).
    fn beyond_colour(&mut self, ty: u8, var: u8, set: u8) -> [f32; 3] {
        let ty = match ty {
            land::T_OUT | land::T_HOME_SITE | land::T_BUILDING => land::T_ROUGH,
            t => t,
        };
        let tex = sg_core::terrain::plain_texture_type(&self.terrain, ty as i32, var as i32);
        let path = self.catalog.pick(tex, set as i32, 0).cloned();
        let avg = path.and_then(|p| {
            *self.beyond.colours.entry(p.clone()).or_insert_with(|| {
                let d = sg_core::fsutil::read_file(&p)?;
                let img = if sg_core::fsutil::ext_lower(&p) == ".tga" {
                    sg_core::assets::decode_tga(&d).ok()?
                } else {
                    sg_core::assets::decode_bmp(&d).ok()?
                };
                let mut sum = [0f64; 4];
                for px in img.px.chunks_exact(4) {
                    let a = px[3] as f64 / 255.0;
                    for c in 0..3 {
                        sum[c] += px[c] as f64 * a;
                    }
                    sum[3] += a;
                }
                (sum[3] > 0.0).then(|| [0, 1, 2].map(|c| (sum[c] / sum[3] / 255.0) as f32))
            })
        });
        let c = avg.unwrap_or_else(|| fallback(ty));
        if is_trees(ty) {
            // the trees themselves are sprites, not drawn out here: a wood reads as darker, greener ground
            [c[0] * 0.68, c[1] * 0.80, c[2] * 0.62]
        } else {
            c
        }
    }

    /// A tile type's plain ground picture, softened: a box blur that wraps round the picture's edges, so tiles still meet
    /// without seams.
    fn beyond_texture(&mut self, g: &mut Gfx, ty: u8, var: u8, set: u8) -> Option<miniquad::TextureId> {
        let ty = match ty {
            land::T_OUT | land::T_HOME_SITE | land::T_BUILDING => land::T_ROUGH,
            t => t,
        };
        let tex = sg_core::terrain::plain_texture_type(&self.terrain, ty as i32, var as i32);
        let path = self.catalog.pick(tex, set as i32, 0).cloned()?;
        if let Some(t) = self.beyond.blurred.get(&path) {
            return *t;
        }
        let img = sg_core::fsutil::read_file(&path).and_then(|d| {
            if sg_core::fsutil::ext_lower(&path) == ".tga" {
                sg_core::assets::decode_tga(&d).ok()
            } else {
                sg_core::assets::decode_bmp(&d).ok()
            }
        });
        let id = img.map(|mut img| {
            let (w, h) = (img.w as i32, img.h as i32);
            let rad = (w.min(h) / 12).max(1);
            for _ in 0..2 {
                for horizontal in [true, false] {
                    let src = img.px.clone();
                    for y in 0..h {
                        for x in 0..w {
                            let mut sum = [0u32; 4];
                            for k in -rad..=rad {
                                let (sx, sy) = if horizontal { ((x + k).rem_euclid(w), y) } else { (x, (y + k).rem_euclid(h)) };
                                let i = ((sy * w + sx) * 4) as usize;
                                for c in 0..4 {
                                    sum[c] += src[i + c] as u32;
                                }
                            }
                            let i = ((y * w + x) * 4) as usize;
                            for c in 0..4 {
                                img.px[i + c] = (sum[c] / (2 * rad as u32 + 1)) as u8;
                            }
                        }
                    }
                }
            }
            g.texture(&img, true)
        });
        self.beyond.blurred.insert(path, id);
        id
    }

    /// Builds the blurred land past the property and the line round the owned land (with the course's batches), or drops
    /// them when the extra is off.
    pub(crate) fn build_beyond(&mut self, g: &mut Gfx) {
        if let Some(m) = self.beyond.mesh.take() {
            g.delete_mesh(m);
        }
        for b in self.beyond.ground.drain(..) {
            g.delete_mesh(b.mesh);
        }
        self.beyond.edges.clear();
        self.beyond.built = crate::extras::land_beyond();
        if !self.beyond.built {
            return;
        }
        let (w, h) = (self.terrain.w, self.terrain.h);
        let r = REACH;
        let (gw, gh) = (w + 2 * r, h + 2 * r);
        let set_at = |t: &sg_core::terrain::Terrain, x: i32, y: i32| t.set[t.tile_index(x.clamp(0, w - 1), y.clamp(0, h - 1))];
        // how far a tile is past the map's edge (0 on the map)
        let out = |x: i32, y: i32| (-x).max(x - (w - 1)).max(-y).max(y - (h - 1)).max(0) as f32;
        // the haze: the theme's rough, paled towards the sky low down
        let rough = self.beyond_colour(land::T_ROUGH, 0, set_at(&self.terrain, w / 2, h / 2));
        let look = crate::fx::theme_look(self.exe_theme());
        let haze = mix(desaturate(rough, 0.15), look.sky_low, 0.45);
        self.beyond.haze = haze;
        // how much of the edge round an edge tile is water (the sea, when most of it is)
        let edge_water: Vec<bool> = (0..w * h).map(|i| is_water(self.beyond_real(i % w, i / w).0)).collect();
        let sea_at = |cx: i32, cy: i32| {
            let (mut n, mut wet) = (0, 0);
            for k in -8..=8 {
                // along the edge the tile is on (a corner counts both edges)
                for (ex, ey, on_edge) in [(cx + k, cy, cy == 0 || cy == h - 1), (cx, cy + k, cx == 0 || cx == w - 1)] {
                    if on_edge && (0..w).contains(&ex) && (0..h).contains(&ey) {
                        n += 1;
                        wet += edge_water[(ey * w + ex) as usize] as i32;
                    }
                }
            }
            if n > 0 {
                wet as f32 / n as f32
            } else {
                0.0
            }
        };
        // each tile's type and colour on the grown grid
        let mut types = vec![(land::T_ROUGH, 0u8); (gw * gh) as usize];
        let mut cols = vec![[0f32; 3]; (gw * gh) as usize];
        // how much of the veil over the ground picture each tile wants: the rough shows through, woods and water mostly
        // veiled in their colour (blurred with the colours, so edges between them are soft)
        let mut cover = vec![0f32; (gw * gh) as usize];
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                let (cx, cy) = (x.clamp(0, w - 1), y.clamp(0, h - 1));
                let (mut ty, mut var) = self.beyond_real(cx, cy);
                let d = out(x, y);
                // the sea goes on where most of the edge round it is water, its shore wandering with the noise
                if d > 3.0 && is_water(ty) && sea_at(cx, cy) + 0.7 * (fbm(x as f32 * 0.08 - 31.0, y as f32 * 0.08 + 7.0) - 0.5) < 0.62 {
                    // a creek or pond at the edge ends a few tiles past it; only the sea goes on
                    ty = land::T_ROUGH;
                }
                if d > 0.0 && !is_water(ty) {
                    // past the map's edge: the edge's land for a couple of tiles, then a patchwork of rough and woods
                    let n = fbm(x as f32 * 0.11, y as f32 * 0.11);
                    if d > 2.0 || !matches!(ty, land::T_ROUGH | land::T_DEEP_ROUGH | land::T_BRUSH | 13..=16 | land::T_ROCKS) {
                        ty = if n > 0.6 {
                            land::T_TREE
                        } else if n < 0.3 {
                            land::T_DEEP_ROUGH
                        } else {
                            land::T_ROUGH
                        };
                        var = 0;
                    }
                }
                if self.terrain.desert && is_trees(ty) {
                    ty = land::T_BRUSH;
                }
                let i = (gy * gw + gx) as usize;
                types[i] = (ty, var);
                cols[i] = self.beyond_colour(ty, var, set_at(&self.terrain, x, y));
                cover[i] = match ty {
                    land::T_ROUGH => 0.0,
                    land::T_DEEP_ROUGH | land::T_BRUSH => 0.55,
                    t if is_trees(t) => 0.9,
                    t if is_water(t) => 0.95,
                    _ => 0.8,
                };
                if is_trees(ty) {
                    // a wood from above is its canopy: the trees' green, darker than the rough
                    let c = self.beyond_colour(land::T_ROUGH, 0, set_at(&self.terrain, x, y));
                    cols[i] = [c[0] * 0.55, c[1] * 0.72, c[2] * 0.5];
                }
            }
        }
        // blurred: two passes of a 3 x 3 box
        for _ in 0..2 {
            let src = cols.clone();
            let src_cover = cover.clone();
            for gy in 0..gh {
                for gx in 0..gw {
                    let mut s = [0f32; 3];
                    let (mut n, mut a) = (0.0, 0.0);
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let (ax, ay) = (gx + dx, gy + dy);
                            if (0..gw).contains(&ax) && (0..gh).contains(&ay) {
                                let j = (ay * gw + ax) as usize;
                                // colours weighted by how much they show, so the rough's own colour does not grey the woods
                                let wgt = 0.15 + src_cover[j];
                                for k in 0..3 {
                                    s[k] += src[j][k] * wgt;
                                }
                                a += src_cover[j];
                                n += wgt;
                            }
                        }
                    }
                    let cnt = (0..9).filter(|q| (0..gw).contains(&(gx + q % 3 - 1)) && (0..gh).contains(&(gy + q / 3 - 1))).count() as f32;
                    cols[(gy * gw + gx) as usize] = s.map(|v| v / n);
                    cover[(gy * gw + gx) as usize] = a / cnt;
                }
            }
        }
        // the veil over the ground pictures: the blurred colours (so the pictures' detail softens further away), the woods'
        // canopy, and the haze past the map's edge
        let mut alpha = vec![0f32; (gw * gh) as usize];
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                let d = out(x, y);
                let i = (gy * gw + gx) as usize;
                // a round, wobbly fade (not the square of the map's distance), so the haze shows no corners
                let (ox, oy) = ((-x).max(x - (w - 1)).max(0) as f32, (-y).max(y - (h - 1)).max(0) as f32);
                let round = (ox * ox + oy * oy).sqrt() * (0.85 + 0.3 * fbm(x as f32 * 0.07 + 31.0, y as f32 * 0.07 - 17.0));
                let f = if d > 0.0 { smoothstep(0.0, r as f32 * 0.8, round) } else { 0.0 };
                cols[i] = mix(desaturate(cols[i], 0.08), haze, f);
                // a light veil even over the rough (softer and paler than the owned land), more past the map's edge
                let near = if d > 0.0 { 0.25 + 0.2 * smoothstep(0.0, 8.0, d) } else { 0.15 };
                alpha[i] = (near + (1.0 - near) * cover[i]).max(f).min(1.0);
            }
        }
        // corner heights on the grown grid: the map's own, and past the edge the edge's height easing into low hills (the
        // sea stays at the edge's level)
        // the sea's level: the lowest corner of the map's water (sea level 3 without any)
        let mut sea = f32::MAX;
        for y in 0..h {
            for x in 0..w {
                if is_water(self.beyond_real(x, y).0) {
                    sea = sea.min(self.terrain.tile_levels(x, y).into_iter().min().unwrap_or(3) as f32);
                }
            }
        }
        if sea == f32::MAX {
            sea = 3.0;
        }
        let (cw, ch) = (gw + 1, gh + 1);
        let mut hgt = vec![0f32; (cw * ch) as usize];
        for gy in 0..ch {
            for gx in 0..cw {
                let (x, y) = (gx - r, gy - r);
                let (cx, cy) = (x.clamp(0, w), y.clamp(0, h));
                let edge = self.terrain.corner_at(cx, cy) as f32;
                let d = (-x).max(x - w).max(-y).max(y - h).max(0) as f32;
                // the share of water in the tiles round the corner: the land flattens towards the water, so a shore past
                // the map is a soft beach, not a step
                let mut wet = 0.0;
                for dy in -7..7 {
                    for dx in -7..7 {
                        let t = types[((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize].0;
                        wet += is_water(t) as i32 as f32 / 196.0;
                    }
                }
                let level = if d == 0.0 {
                    edge
                } else {
                    let hills = 3.0 + 2.5 * fbm(x as f32 * 0.07 + 40.0, y as f32 * 0.07 - 9.0);
                    let away = edge + (hills - edge) * smoothstep(0.0, 10.0, d);
                    // down to the sea's level by the water
                    let by_water = edge + (sea - edge) * smoothstep(0.0, 4.0, d);
                    away + (by_water - away) * smoothstep(0.0, 0.9, wet)
                };
                hgt[(gy * cw + gx) as usize] = level * HEIGHT_STEP;
            }
        }
        let (ox, oz) = (-(w as f32) * TILE_SIZE * 0.5, -(h as f32) * TILE_SIZE * 0.5);
        let hc = |gx: i32, gy: i32| hgt[(gy.clamp(0, ch - 1) * cw + gx.clamp(0, cw - 1)) as usize];
        // a corner's colour: the four tiles round it
        let cc = |gx: i32, gy: i32| {
            let mut s = [0f32; 4];
            for (dx, dy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                let i = ((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize;
                for k in 0..3 {
                    s[k] += cols[i][k] * 0.25;
                }
                s[3] += alpha[i] * 0.25;
            }
            s
        };
        // the veil sits a hair above the ground pictures (the overlay's depth test passes only nearer)
        let vert = |gx: i32, gy: i32, u: f32, v: f32, veil: bool| {
            let (x, z) = (ox + (gx - r) as f32 * TILE_SIZE, oz + (gy - r) as f32 * TILE_SIZE);
            let (dx, dz) = (hc(gx + 1, gy) - hc(gx - 1, gy), hc(gx, gy + 1) - hc(gx, gy - 1));
            let n = [-dx / (2.0 * TILE_SIZE), 1.0, -dz / (2.0 * TILE_SIZE)];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let c = if veil { cc(gx, gy) } else { [1.0; 4] };
            let mut q = Vert::new(x, hc(gx, gy) + if veil { 4.0 } else { 0.0 }, z, u, v).col(c);
            q.normal = n.map(|k| k / l);
            q
        };
        let mut veil = Vec::new();
        let mut ground: std::collections::BTreeMap<u32, (miniquad::TextureId, Vec<Vert>)> = Default::default();
        let mut keys: HashMap<miniquad::TextureId, u32> = HashMap::new();
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                if self.terrain.inside(x, y) && self.terrain.type_at(x, y) != land::T_OUT as i32 {
                    continue;
                }
                let (a, b, c, d) = (
                    vert(gx, gy, 0.0, 0.0, true),
                    vert(gx + 1, gy, 0.0, 0.0, true),
                    vert(gx, gy + 1, 0.0, 0.0, true),
                    vert(gx + 1, gy + 1, 0.0, 0.0, true),
                );
                veil.extend_from_slice(&[a, c, d, a, d, b]);
                // the ground picture, once a tile as the course's own, where the haze has not yet hidden it; further out the
                // veil's own colours, opaque
                let (ty, var) = types[(gy * gw + gx) as usize];
                // the rough's picture under every tile: woods, water and the rest come from the veil, which blends them softly
                let _ = (ty, var);
                let tex = self.beyond_texture(g, land::T_ROUGH, 0, set_at(&self.terrain, x, y));
                let opaque = |q: Vert| Vert { color: [q.color[0], q.color[1], q.color[2], 1.0], ..q };
                let (tex, quad) = match tex {
                    Some(t) => (
                        t,
                        [
                            vert(gx, gy, 0.0, 0.0, false),
                            vert(gx + 1, gy, 1.0, 0.0, false),
                            vert(gx, gy + 1, 0.0, 1.0, false),
                            vert(gx + 1, gy + 1, 1.0, 1.0, false),
                        ],
                    ),
                    None => (g.white, [a, b, c, d].map(|q| opaque(Vert { pos: [q.pos[0], q.pos[1] - 4.0, q.pos[2]], ..q }))),
                };
                let next = keys.len() as u32;
                let k = *keys.entry(tex).or_insert(next);
                let [a, b, c, d] = quad;
                ground.entry(k).or_insert_with(|| (tex, Vec::new())).1.extend_from_slice(&[a, c, d, a, d, b]);
            }
        }
        self.beyond.mesh = Some(g.mesh(&veil));
        self.beyond.ground = ground.into_values().map(|(tex, v)| crate::app::Batch { tex, mesh: g.mesh(&v) }).collect();
        // the line round the owned land: every side of an owned tile whose neighbour is out of bounds or off the map
        let lift = 2.0;
        let t = &self.terrain;
        for y in 0..h {
            for x in 0..w {
                if t.type_at(x, y) == land::T_OUT as i32 {
                    continue;
                }
                let l = t.tile_levels(x, y).map(|v| v as f32 * HEIGHT_STEP + lift);
                let (x0, z0) = (ox + x as f32 * TILE_SIZE, oz + y as f32 * TILE_SIZE);
                let (x1, z1) = (x0 + TILE_SIZE, z0 + TILE_SIZE);
                let open = |nx: i32, ny: i32| !t.inside(nx, ny) || t.type_at(nx, ny) == land::T_OUT as i32;
                if open(x, y - 1) {
                    self.beyond.edges.push([[x0, l[0], z0], [x1, l[1], z0]]);
                }
                if open(x, y + 1) {
                    self.beyond.edges.push([[x0, l[2], z1], [x1, l[3], z1]]);
                }
                if open(x - 1, y) {
                    self.beyond.edges.push([[x0, l[0], z0], [x0, l[2], z1]]);
                }
                if open(x + 1, y) {
                    self.beyond.edges.push([[x1, l[1], z0], [x1, l[3], z1]]);
                }
            }
        }
    }

    /// The background past the land: the haze behind the blurred land, or with Sky (and Classic graphics) the sky's colours
    /// from the top of the screen down. Nothing with both off (the original's black).
    pub(crate) fn draw_beyond_background(&self, g: &mut Gfx, enhanced_sky: bool, lit: &Uniforms) {
        let u = Uniforms::flat(&crate::gfx::Mat4::identity(), &crate::gfx::Mat4::identity());
        let v = |x: f32, y: f32, c: [f32; 3]| Vert::new(x, y, 0.0, 0.0, 0.0).col([c[0], c[1], c[2], 1.0]);
        if crate::extras::land_beyond() {
            // the haze as the ground's light leaves it on flat ground (the shader's light in gfx.rs), so the land's far edge
            // meets it unseen
            let m = &lit.mv;
            let n = [m[4], m[5], m[6]];
            let d = n[0] * lit.light_dir[0] + n[1] * lit.light_dir[1] + n[2] * lit.light_dir[2];
            let mut l = [0f32; 3];
            for k in 0..3 {
                l[k] = 0.04 + 0.2 * lit.light_amb[k];
            }
            if d > 0.0 {
                let hv = [lit.light_dir[0], lit.light_dir[1], lit.light_dir[2] + 1.0];
                let hl = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt().max(1e-6);
                let spec = ((n[0] * hv[0] + n[1] * hv[1] + n[2] * hv[2]) / hl).max(0.0).powf(13.0);
                for k in 0..3 {
                    l[k] += 0.8 * lit.light_dif[k] * d + lit.light_spec[k] * spec;
                }
            }
            let c = [0, 1, 2].map(|k| self.beyond.haze[k] * l[k].min(1.0));
            g.quad(Mode::Flat, None, &u, [v(-1.0, 1.0, c), v(1.0, 1.0, c), v(1.0, -1.0, c), v(-1.0, -1.0, c)]);
        } else if crate::extras::sky_beyond() && !enhanced_sky {
            let look = crate::fx::theme_look(self.exe_theme());
            let (top, mid, low) = (look.sky_top, look.sky_low, look.below);
            g.quad(Mode::Flat, None, &u, [v(-1.0, 1.0, top), v(1.0, 1.0, top), v(1.0, 0.1, mid), v(-1.0, 0.1, mid)]);
            g.quad(Mode::Flat, None, &u, [v(-1.0, 0.1, mid), v(1.0, 0.1, mid), v(1.0, -1.0, low), v(-1.0, -1.0, low)]);
        }
    }

    /// The blurred land, lit as the ground is: the softened ground pictures, then the veil over them.
    pub(crate) fn draw_beyond_land(&self, g: &mut Gfx, lit: &Uniforms) {
        let Some(m) = &self.beyond.mesh else { return };
        let white = g.white;
        for b in &self.beyond.ground {
            g.draw_mesh(Mode::Solid, &b.mesh, b.tex, lit);
        }
        g.draw_mesh(Mode::Overlay, m, white, lit);
    }

    /// The line round the owned land: a faint light line over a fainter dark one, about a pixel wide at any zoom.
    pub(crate) fn draw_beyond_line(&self, g: &mut Gfx, u: &Uniforms) {
        if self.beyond.mesh.is_none() || self.beyond.edges.is_empty() {
            return;
        }
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        for (px, col) in [(1.2 * vscale, [0.0, 0.0, 0.0, 0.14]), (0.6 * vscale, [1.0, 1.0, 0.92, 0.38])] {
            for e in &self.beyond.edges {
                self.draw_lines(g, u, e, false, px, col);
            }
        }
    }
}
