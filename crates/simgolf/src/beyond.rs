//! "Outside your land" (a line on the Extras box's Looks page, interface extras `sky_beyond` and `land_beyond`; docs/PLAYING.md): what shows past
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
    /// The water past the property, its strength as alpha (fading into the haze), drawn over the veil by Enhanced
    /// graphics' water (fx.rs).
    pub(crate) water: Option<Mesh>,
    /// The middle depths' and the deep water's share of it, in their own pictures over the shallows' (as the course's water
    /// is by its depth), blurred where the depth changes.
    pub(crate) deeper: [Option<Mesh>; 2],
    /// The haze again, white with its strength as alpha, drawn over the veil in the sky's colour of the hour (Enhanced
    /// graphics' time of day and weather).
    pub(crate) sky: Option<Mesh>,
    /// The land further out, where the haze has softened the ground's picture away: the veil's colours made opaque.
    pub(crate) far: Option<Mesh>,
    /// The road to the club past the property (drawn over the veil, fading into the haze).
    pub(crate) road: Option<Mesh>,
    /// Homes along it: world point, how far each has faded, facing.
    pub(crate) homes: Vec<(f32, f32, f32, i32)>,
    /// The road's middle line (world x, z and how far it has faded at each point, every half tile), for the traffic on it
    /// (Enhanced graphics' life beyond your land, fx_beyond_life.rs).
    pub(crate) road_line: Vec<[f32; 3]>,
    /// A railway running past the land, 4 tiles out, on the side with the least water (world x, z, faded, every tile), for its trains.
    pub(crate) rail_line: Vec<[f32; 3]>,
    /// The land past the property in its own ground pictures, softened (`blurred`), one batch per picture.
    pub ground: Vec<crate::app::Batch>,
    /// The line round the owned land: segments in world units.
    pub edges: Vec<[[f32; 3]; 2]>,
    /// The haze the land fades into, also behind it.
    pub haze: [f32; 3],
    /// Whether the batches were built with the blurred land (a change rebuilds them).
    pub built: bool,
    /// The land's height at each tile corner of the grown grid (world units, `corners` across), for the trees on it.
    heights: Vec<f32>,
    corners: i32,
    /// The trees drawn past the property, softened (`App::beyond_trees`): tile, tree type and how far each has faded.
    trees: Vec<(i32, i32, u8, f32)>,
    /// The season the land was built in (Enhanced graphics' seasons, in eighths: snow lying, autumn), rebuilt when it
    /// changes.
    pub season: [u8; 2],
    /// The haze's colour drawn last frame, which the next frame is cleared to (main.rs draw_frame), and the colour this frame
    /// was cleared to (None when it was not): the haze then needs no layer of its own.
    pub clear: Option<[f32; 3]>,
    pub cleared: Option<[f32; 3]>,
    /// Softened copies of the trees' frames (sprite, frame index).
    soft: HashMap<(usize, usize), miniquad::TextureId>,
    /// `App::beyond_key` of the land built (0: build it again).
    key: u64,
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

/// What the land past an airless property fades into: the black of its sky (fx_stars.rs `airless_sky`).
const AIRLESS: [f32; 3] = [0.012, 0.012, 0.026];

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

/// The land past the map's edge for a theme (the exe's theme number), from two noises in 0..1: `n` picks the patch, `m` the
/// kind of tree from `kinds` (the map's own trees, by how many of each it has).
fn patch(theme: u8, n: f32, m: f32, kinds: &[(u8, f32)]) -> u8 {
    let tree = || {
        let total: f32 = kinds.iter().map(|k| k.1).sum();
        let mut at = m * total;
        for &(t, w) in kinds {
            if at < w {
                return t;
            }
            at -= w;
        }
        kinds.last().map_or(land::T_TREE, |k| k.0)
    };
    match theme {
        // Desert: sand with outcrops of rock and a few cacti and Joshua trees
        1 if n > 0.72 => tree(),
        1 if n < 0.24 => land::T_ROCKS,
        1 if n < 0.34 => land::T_DEEP_ROUGH,
        // Tropical: thick with palms and tropical trees
        2 if n > 0.55 => tree(),
        // Links: open dunes, gorse and a few stands of pines
        3 if n > 0.7 => tree(),
        3 if n > 0.58 => land::T_BRUSH,
        3 if n < 0.33 => land::T_DEEP_ROUGH,
        1 | 3 => land::T_ROUGH,
        // Parkland: woods and rough
        _ if n > 0.6 => tree(),
        _ if n < 0.3 => land::T_DEEP_ROUGH,
        _ => land::T_ROUGH,
    }
}

/// The steepest the land past the property is lit as (rise over run): where the ground drops sharply at its edge, the slope
/// away from the light came out as a black strip.
const STEEPEST: f32 = 0.2;

/// Tiles past the map's edge that get real (softened) trees; further out the woods are only their canopy's colour.
const TREE_REACH: f32 = 6.0;

/// Tiles past the map's edge drawn with the ground's picture under the veil; further out, the veil's colours alone.
/// Water stretches this long along the map's edge, or longer, open out past it as the sea (or a big lake); shorter ones flow
/// on as rivers.
const SEA_RUN: i32 = 6;

/// The water along one edge of the map: how long the stretch of water each edge tile is in is (0 for dry land) and where
/// that stretch's middle is, and how far along the edge the nearest tile of a sea-sized stretch is.
struct EdgeWater {
    run: Vec<i32>,
    mid: Vec<f32>,
    to_sea: Vec<i32>,
}

impl EdgeWater {
    fn new(wet: &[bool]) -> EdgeWater {
        let n = wet.len();
        let (mut run, mut mid) = (vec![0; n], vec![0.0; n]);
        let mut i = 0;
        while i < n {
            if !wet[i] {
                i += 1;
                continue;
            }
            let j = (i..n).find(|&j| !wet[j]).unwrap_or(n);
            run[i..j].fill((j - i) as i32);
            mid[i..j].fill((i + j - 1) as f32 * 0.5);
            i = j;
        }
        // the distance to the nearest sea tile along the edge (two sweeps)
        let far = i32::MAX / 2;
        let mut to_sea: Vec<i32> = run.iter().map(|&l| if l >= SEA_RUN { 0 } else { far }).collect();
        for i in 1..n {
            to_sea[i] = to_sea[i].min(to_sea[i - 1] + 1);
        }
        for i in (0..n.saturating_sub(1)).rev() {
            to_sea[i] = to_sea[i].min(to_sea[i + 1] + 1);
        }
        EdgeWater { run, mid, to_sea }
    }

    /// Whether the tile `d` tiles past edge `side` at `u` along it (map tile `x`, `y`) is water, and if so the edge tile
    /// along the edge it comes from. Rivers wind as they go (the edge read sideways by a slow wander that grows with the
    /// distance, so a river keeps its width) and go on into the haze. The sea is a wide bay with a ragged shore: it opens
    /// out sideways a little and reaches out about two thirds of its width along the edge (6 tiles more, give or take),
    /// rounding off there.
    fn wet(&self, side: usize, u: i32, d: f32, x: i32, y: i32) -> Option<i32> {
        let n = self.run.len() as i32;
        if n == 0 {
            return None;
        }
        let wander = 7.0 * (2.0 * fbm(d * 0.06 + side as f32 * 13.1, u as f32 * 0.02 + 5.0) - 1.0) * smoothstep(0.0, 12.0, d);
        let at = (u as f32 - wander).round() as i32;
        if (0..n).contains(&at) && (1..SEA_RUN).contains(&self.run[at as usize]) {
            return Some(at);
        }
        // the sea stretch nearest along the edge
        let uc = u.clamp(0, n - 1);
        let r = self.to_sea[uc as usize];
        let e = [uc - r, uc + r].into_iter().find(|&e| (0..n).contains(&e) && self.run[e as usize] >= SEA_RUN)?;
        let (len, mid) = (self.run[e as usize] as f32, self.mid[e as usize]);
        // water along most of the edge (an island's or a coast's): the open ocean, out to the horizon and round the corners
        if len >= 0.7 * n as f32 {
            return Some(e);
        }
        // (an uneven bay: its middle drifts to one side as it goes out, big headlands and small coves from two noises)
        let big = fbm(x as f32 * 0.045 + 11.0, y as f32 * 0.045 - 4.0);
        let small = fbm(x as f32 * 0.14 - 31.0, y as f32 * 0.14 + 7.0);
        let drift = (2.0 * fbm(d * 0.05 + side as f32 * 7.3, mid * 0.11 + 3.0) - 1.0) * len * 0.6 * smoothstep(0.0, 8.0, d);
        let reach = (6.0 + 0.65 * len) * (0.65 + 0.7 * big);
        let half = len * 0.5 * (0.8 + 0.5 * big) + d * 0.25 * big;
        let (a, b) = (d / reach, (u as f32 - mid - drift) / half);
        (a * a + b * b + 0.45 * (small - 0.5) <= 1.0).then_some(e)
    }
}

const NEAR: f32 = 10.0;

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

    /// The colour of a wood of one of a pack's own worlds from above: the average of its trees' own pictures, over the
    /// darkened ground `under` (snow lies on Lapland's, blossom colours Kyoto's). None when no picture could be read.
    fn beyond_canopy(&mut self, ty: u8, under: [f32; 3]) -> Option<[f32; 3]> {
        let n = land::mn();
        let wood = vec![ty; (n * n) as usize];
        let theme = self.exe_theme();
        let mut draws = Vec::new();
        for k in 0..12 {
            let (x, y) = (n / 2 + k % 4, n / 2 + k / 4);
            draws.extend(sg_core::decor::trees(&wood, 0, false, x, y, theme, true, &|x, y| self.noise.field(x, y)));
        }
        let (mut sum, mut all) = ([0f32; 3], 0f32);
        let mut seen: HashMap<(usize, usize), ([f32; 3], f32)> = HashMap::new();
        for d in draws {
            let Some(si) = self.decor_sprite(d.sprite, d.pal).0 else { continue };
            let s = &self.sprites[si].s;
            let i = s.frame_index(d.view.rem_euclid(s.views.max(1)), s.frames_per_view - 1);
            let (c, a) = *seen.entry((si, i)).or_insert_with(|| {
                let (mut c, mut a) = ([0f32; 3], 0f32);
                for px in s.frame(i).px.chunks_exact(4).filter(|px| px[3] > 128) {
                    for k in 0..3 {
                        c[k] += px[k] as f32 / 255.0;
                    }
                    a += 1.0;
                }
                (c, a)
            });
            for k in 0..3 {
                sum[k] += c[k];
            }
            all += a;
        }
        (all > 0.0).then(|| mix(under.map(|c| c * 0.7), sum.map(|c| c / all), 0.65))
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
    /// What the blurred land is made from, hashed: the land the property does not own and the course round it (types,
    /// texture sets, corner heights), the map's edges, its water's lowest level and its mix of trees, the theme and the
    /// season. An edit that changes none of it leaves the land as it is.
    fn beyond_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut k = std::collections::hash_map::DefaultHasher::new();
        let t = &self.terrain;
        (t.w, t.h, self.theme, self.exe_theme(), self.beyond.season, t.desert).hash(&mut k);
        let out = |x: i32, y: i32| !t.inside(x, y) || t.type_at(x, y) == land::T_OUT as i32;
        let (mut sea, mut trees) = (i32::MAX, [0u32; 4]);
        for y in 0..t.h {
            for x in 0..t.w {
                let (ty, _) = self.beyond_real(x, y);
                if is_water(ty) {
                    sea = sea.min(t.tile_levels(x, y).into_iter().min().unwrap_or(3));
                }
                if is_trees(ty) {
                    trees[(ty - land::T_TREE).min(3) as usize] += 1;
                }
                let near = (-1..=1).any(|dy| (-1..=1).any(|dx| out(x + dx, y + dy)));
                if near || x == 0 || y == 0 || x == t.w - 1 || y == t.h - 1 {
                    let i = t.tile_index(x, y);
                    (x, y, t.ty[i], t.variation[i], t.set[i], t.tile_levels(x, y)).hash(&mut k);
                }
            }
        }
        // (the mix of trees in twentieths, so a tree planted on the course does not build the land again)
        let all = trees.iter().sum::<u32>().max(1);
        (sea, trees.map(|n| n * 20 / all)).hash(&mut k);
        k.finish()
    }

    /// Drops what was made from the loaded theme's art (a theme loaded again): the softened trees and ground pictures.
    pub(crate) fn forget_beyond(&mut self, g: &mut Gfx) {
        for (_, t) in self.beyond.soft.drain() {
            g.ctx.delete_texture(t);
        }
        for t in self.beyond.blurred.drain().filter_map(|(_, t)| t) {
            g.ctx.delete_texture(t);
        }
        self.beyond.colours.clear();
        self.beyond.key = 0;
    }

    pub(crate) fn build_beyond(&mut self, g: &mut Gfx) {
        // nothing it is made from has changed (an edit on the course): kept
        if crate::extras::land_beyond() {
            let key = self.beyond_key();
            if self.beyond.mesh.is_some() && key == self.beyond.key {
                return;
            }
            self.beyond.key = key;
        }
        for m in
            [self.beyond.mesh.take(), self.beyond.sky.take(), self.beyond.far.take(), self.beyond.water.take(), self.beyond.road.take()]
                .into_iter()
                .chain(std::mem::take(&mut self.beyond.deeper))
                .flatten()
        {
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
        // the colours and pictures looked up once each (a tile type, its depth, the texture set)
        let mut colour_of: HashMap<(u8, u8, u8), [f32; 3]> = HashMap::new();
        let mut colour =
            |app: &mut App, ty: u8, var: u8, set: u8| *colour_of.entry((ty, var, set)).or_insert_with(|| app.beyond_colour(ty, var, set));
        let look = crate::fx::theme_look(self.exe_theme());
        let mut haze = mix(desaturate(rough, 0.15), look.sky_low, 0.45);
        // how much of the edge round an edge tile is water (the sea, when most of it is)
        // (the map's outermost ring often holds no water of its own, the generator having made it border: the ring and the
        // row inside it count together)
        let wet_tile = |x: i32, y: i32| is_water(self.beyond_real(x, y).0);
        let edge_water: Vec<bool> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let inner = |v: i32, n: i32| {
                    if v == 0 {
                        1.min(n - 1)
                    } else if v == n - 1 {
                        (n - 2).max(0)
                    } else {
                        v
                    }
                };
                wet_tile(x, y) || wet_tile(inner(x, w), y) || wet_tile(x, inner(y, h))
            })
            .collect();
        // The water along each edge of the map (top, bottom, left, right, as `side_of` numbers them), for the water that goes
        // on past it: a wide stretch of it (SEA_RUN tiles or more along the edge) is the sea or a big lake and opens out past
        // the edge; a narrower one is a river or creek and flows on outward, winding, at its own width.
        let edge_line = |k: usize| -> Vec<bool> {
            match k {
                0 => (0..w).map(|x| edge_water[x as usize]).collect(),
                1 => (0..w).map(|x| edge_water[((h - 1) * w + x) as usize]).collect(),
                2 => (0..h).map(|y| edge_water[(y * w) as usize]).collect(),
                _ => (0..h).map(|y| edge_water[(y * w + w - 1) as usize]).collect(),
            }
        };
        let edges: [EdgeWater; 4] = [0, 1, 2, 3].map(|k| EdgeWater::new(&edge_line(k)));
        // the map's own kinds of tree, for the woods past its edge (the theme's own when it has none)
        let theme = self.exe_theme();
        let mut kinds: Vec<(u8, f32)> = [land::T_TREE, land::T_PINE, land::T_PALM].iter().map(|&t| (t, 0.0)).collect();
        for y in 0..h {
            for x in 0..w {
                let t = self.beyond_real(x, y).0;
                if let Some(k) = kinds.iter_mut().find(|k| k.0 == t) {
                    k.1 += 1.0;
                }
            }
        }
        kinds.retain(|k| k.1 > 0.0);
        if kinds.is_empty() {
            kinds = match theme {
                2 => vec![(land::T_PALM, 2.0), (land::T_PINE, 1.0)],
                3 => vec![(land::T_PINE, 2.0), (land::T_PALM, 1.0)],
                _ => vec![(land::T_TREE, 2.0), (land::T_PINE, 1.0)],
            };
        }
        // Enhanced graphics' season (fx_nature.rs, fx_winter.rs): snow lying, autumn's colours
        let [snow, autumn] = self.beyond.season.map(|q| q as f32 / 8.0);
        // the far land under snow too
        haze = mix(haze, [0.88, 0.9, 0.94], 0.7 * snow);
        // no air, no haze: the land goes off into the dark (app.rs `airless`)
        if self.airless {
            haze = AIRLESS;
        }
        self.beyond.haze = haze;
        self.beyond.trees.clear();
        // shapes on the horizon, well past the map (0..1 where they stand): low mountains behind parkland and tropical courses,
        // flat-topped mesas behind a desert; a links course looks out to the open sea on its seaward side instead
        let band = |d: f32| smoothstep(14.0, 24.0, d) * (1.0 - smoothstep(r as f32 - 30.0, r as f32 - 18.0, d));
        let feature = |x: i32, y: i32| -> f32 {
            let b = band(out(x, y));
            if b <= 0.0 {
                return 0.0;
            }
            b * match theme {
                1 => smoothstep(0.6, 0.63, fbm(x as f32 * 0.045 + 3.0, y as f32 * 0.045 + 11.0)),
                3 => 0.0,
                _ => smoothstep(0.5, 0.85, noise(x as f32 * 0.025 + 7.0, y as f32 * 0.025 - 3.0)),
            }
        };
        // the seaward side: the map's edge with the most water along it (the top without any)
        let sides = [
            (0..w).filter(|&x| edge_water[x as usize]).count(),
            (0..w).filter(|&x| edge_water[((h - 1) * w + x) as usize]).count(),
            (0..h).filter(|&y| edge_water[(y * w) as usize]).count(),
            (0..h).filter(|&y| edge_water[(y * w + w - 1) as usize]).count(),
        ];
        let seaward = (0..4).max_by_key(|&k| (sides[k], 3 - k)).unwrap_or(0);
        let side_of = |x: i32, y: i32| {
            let o = [-y, y - (h - 1), -x, x - (w - 1)];
            (0..4).max_by_key(|&k| o[k]).unwrap_or(0)
        };
        // a pack's own world (they all go by the Parkland's rules) takes the colours of its woods and its horizon from its own
        // pictures: its trees, and its rock
        let own = self.land.as_ref().is_some_and(|l| sg_core::data::world_at(l.slot.property).is_some());
        let mid_set = set_at(&self.terrain, w / 2, h / 2);
        let mut canopy: HashMap<u8, [f32; 3]> = HashMap::new();
        let mut horizon = if theme == 1 { [0.66, 0.42, 0.28] } else { [0.26, 0.34, 0.30] };
        if own {
            for ty in [land::T_TREE, land::T_PINE, land::T_PALM] {
                if let Some(c) = self.beyond_canopy(ty, rough) {
                    canopy.insert(ty, c);
                }
            }
            horizon = self.beyond_colour(land::T_ROCKS, 0, mid_set).map(|c| c * 0.9);
        }
        // how deep the sea is that goes on past the map (0 shallow, 1, 2 deep): as the water along the map's edge is on
        // the whole, where it is wide
        let depth_of = |v: u8| v.min(2) as usize;
        let mut depths = [0usize; 3];
        for (k, e) in edges.iter().enumerate() {
            for (u, _) in e.run.iter().enumerate().filter(|(_, &l)| l >= SEA_RUN) {
                let u = u as i32;
                // (the deepest of the four tiles in from the edge: the map's outermost water is often marked shallow)
                let deep = (0..4)
                    .map(|i| match k {
                        0 => (u, i),
                        1 => (u, h - 1 - i),
                        2 => (i, u),
                        _ => (w - 1 - i, u),
                    })
                    .map(|(x, y)| self.beyond_real(x.clamp(0, w - 1), y.clamp(0, h - 1)))
                    .filter(|t| is_water(t.0))
                    .map(|t| depth_of(t.1))
                    .max();
                depths[deep.unwrap_or(0)] += 1;
            }
        }
        let sea_depth = ((depths[1] + 2 * depths[2]) as f32 / depths.iter().sum::<usize>().max(1) as f32).round() as u8;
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
                // (the map's outer ring, made border by the generator, carries on the water just inside it)
                let ring = cx == 0 || cy == 0 || cx == w - 1 || cy == h - 1;
                if ring && !is_water(ty) {
                    let inner = self.beyond_real(cx.clamp(1.min(w - 1), (w - 2).max(0)), cy.clamp(1.min(h - 1), (h - 2).max(0)));
                    if is_water(inner.0) {
                        (ty, var) = inner;
                    }
                }
                let d = out(x, y);
                if d > 0.0 {
                    // past the map's edge: water goes on where the edge's water leads (`EdgeWater::wet`); the edge's land
                    // elsewhere
                    // (past a corner of the map, from either edge)
                    let offs = [-y, y - (h - 1), -x, x - (w - 1)];
                    let from = (0..4)
                        .filter(|&k| offs[k] > 0)
                        .find_map(|k| edges[k].wet(k, if k < 2 { x } else { y }, offs[k] as f32, x, y).map(|e| (k, e)));
                    match from {
                        Some((k, e)) => {
                            let (ex, ey) = match k {
                                0 => (e, 0),
                                1 => (e, h - 1),
                                2 => (0, e),
                                _ => (w - 1, e),
                            };
                            // (the ring's own type, or the water just inside it)
                            let (ix, iy) = (ex.clamp(1.min(w - 1), (w - 2).max(0)), ey.clamp(1.min(h - 1), (h - 2).max(0)));
                            (ty, var) =
                                Some(self.beyond_real(ex, ey)).filter(|t| is_water(t.0)).unwrap_or_else(|| self.beyond_real(ix, iy));
                            if !is_water(ty) {
                                (ty, var) = (land::T_WATER, 0);
                            }
                            // (the sea keeps one depth out there, whatever the edge's tile here has)
                            if edges[k].run[e as usize] >= SEA_RUN {
                                var = sea_depth;
                            }
                        }
                        None if is_water(ty) => (ty, var) = (land::T_ROUGH, 0),
                        None => {}
                    }
                }
                if d > 0.0 && !is_water(ty) {
                    // past the map's edge: the edge's land for a couple of tiles, then a patchwork of rough and woods
                    let n = fbm(x as f32 * 0.11, y as f32 * 0.11);
                    if d > 2.0 || !matches!(ty, land::T_ROUGH | land::T_DEEP_ROUGH | land::T_BRUSH | 13..=16 | land::T_ROCKS) {
                        ty = patch(theme, n, noise(x as f32 * 0.21 + 50.0, y as f32 * 0.21 + 3.0), &kinds);
                        var = 0;
                    }
                }
                if ty == land::T_ELM {
                    ty = land::T_TREE;
                }
                if theme == 3 && d > 22.0 + 8.0 * fbm(x as f32 * 0.05 + 5.0, y as f32 * 0.05 - 8.0) && side_of(x, y) == seaward {
                    ty = land::T_WATER;
                    var = 3;
                }
                // real trees on the land the property does not own, and for a few tiles past the map's edge
                let off_course = !self.terrain.inside(x, y) || self.terrain.type_at(x, y) == land::T_OUT as i32;
                // (thinning out with the distance, so the woods' trees do not end in a line)
                let thin = noise(x as f32 * 0.9 + 0.5, y as f32 * 0.9 + 0.5) < 1.0 - d / (TREE_REACH + 1.0);
                if is_trees(ty) && off_course && d <= TREE_REACH && thin {
                    let fade = if d > 0.0 { 0.15 + 0.75 * smoothstep(0.0, TREE_REACH + 1.0, d) } else { 0.15 };
                    self.beyond.trees.push((x, y, ty, fade));
                }
                let i = (gy * gw + gx) as usize;
                types[i] = (ty, var);
                let set = set_at(&self.terrain, x, y);
                cols[i] = colour(self, ty, var, set);
                let m = feature(x, y);
                if m > 0.0 {
                    // a mountain's darker, bluer green; a mesa's red rock
                    cols[i] = mix(cols[i], horizon, m * if theme == 1 { 0.8 } else { 0.55 });
                }
                cover[i] = match ty {
                    land::T_ROUGH => 0.0,
                    land::T_DEEP_ROUGH | land::T_BRUSH => 0.55,
                    // a desert's trees stand apart on the sand
                    t if is_trees(t) && theme == 1 => 0.35,
                    t if is_trees(t) => 0.9,
                    t if is_water(t) => 0.95,
                    _ => 0.8,
                };
                if is_trees(ty) && theme != 1 {
                    // a wood from above is its canopy: the trees' green, darker than the rough, turning in the autumn
                    let c = colour(self, land::T_ROUGH, 0, set);
                    cols[i] = match canopy.get(&ty) {
                        Some(&own) => mix(own, [0.50, 0.33, 0.14], 0.4 * autumn),
                        None => mix([c[0] * 0.55, c[1] * 0.72, c[2] * 0.5], [0.50, 0.33, 0.14], 0.65 * autumn),
                    };
                }
                if snow > 0.0 && !is_water(ty) {
                    // snow lying hides the ground's picture (the woods' canopy less)
                    let k = (snow * if is_trees(ty) { 0.9 } else { 1.4 }).min(0.95);
                    cols[i] = mix(cols[i], [0.92, 0.94, 0.98], k);
                    cover[i] = cover[i].max(k);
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
        let mut fade = vec![0f32; (gw * gh) as usize];
        // land the tracts can sell (sg_core::tracts: the map but its one-tile edge ring) shows clearer than land that can
        // never be bought
        let side = sg_core::tracts::side();
        let buyable = |x: i32, y: i32| (1..1 + 3 * side).contains(&x) && (1..1 + 3 * side).contains(&y) && x < w && y < h;
        let owned = |x: i32, y: i32| self.terrain.inside(x, y) && self.terrain.type_at(x, y) != land::T_OUT as i32;
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                let d = out(x, y);
                let i = (gy * gw + gx) as usize;
                // a round, wobbly fade (not the square of the map's distance), so the haze shows no corners
                let (ox, oy) = ((-x).max(x - (w - 1)).max(0) as f32, (-y).max(y - (h - 1)).max(0) as f32);
                let round = (ox * ox + oy * oy).sqrt() * (0.85 + 0.3 * fbm(x as f32 * 0.07 + 31.0, y as f32 * 0.07 - 17.0));
                // (the horizon's shapes show through the haze more)
                let f = if d > 0.0 { smoothstep(0.0, r as f32 * 0.66, round) * (1.0 - 0.45 * feature(x, y)) } else { 0.0 };
                // (all haze before the grid's outer ring, whatever the wobble)
                let f = f.max(smoothstep(r as f32 - 14.0, r as f32 - 10.0, d));
                cols[i] = mix(desaturate(cols[i], 0.08), haze, f);
                fade[i] = f;
                // a light veil even over the rough (softer and paler than the owned land), more past the map's edge
                let near = if d > 0.0 {
                    0.25 + 0.2 * smoothstep(0.0, 8.0, d)
                } else if buyable(x, y) {
                    0.08
                } else {
                    0.22
                };
                let mut a = (near + (1.0 - near) * cover[i]).max(f).min(1.0);
                // a soft shadow just outside the owned land, so it stands out without a stronger line
                let mut gap = f32::MAX;
                for dy in if owned(x, y) || d > 3.0 { 0..0 } else { -3..4 } {
                    for dx in -3..4 {
                        if owned(x + dx, y + dy) {
                            gap = gap.min(((dx * dx + dy * dy) as f32).sqrt());
                        }
                    }
                }
                // (lighter over water, where it read as a dark halo round the property)
                let shade = (1.0 - smoothstep(1.0, 3.2, gap)) * if is_water(types[i].0) { 0.35 } else { 1.0 };
                if shade > 0.0 {
                    cols[i] = cols[i].map(|c| c * (1.0 - 0.3 * shade));
                    a = a.max(0.4 * shade);
                }
                // the grid's outer ring dissolves into the haze behind it (drawn without its ground picture)
                alpha[i] = a * (1.0 - smoothstep(r as f32 - 8.0, r as f32, d));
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
        // water tiles summed over the grid (a summed-area table), for the share of water in a 14 x 14 window round a corner
        // (the window's tiles past the grid count as the edge tile's, as when clamped)
        let (sw, sh) = (gw + 14, gh + 14);
        let mut sat = vec![0i32; ((sw + 1) * (sh + 1)) as usize];
        for sy in 0..sh {
            for sx in 0..sw {
                let t = types[((sy - 7).clamp(0, gh - 1) * gw + (sx - 7).clamp(0, gw - 1)) as usize].0;
                let k = ((sy + 1) * (sw + 1) + sx + 1) as usize;
                sat[k] = is_water(t) as i32 + sat[k - 1] + sat[k - (sw + 1) as usize] - sat[k - (sw + 2) as usize];
            }
        }
        let wet_in = |gx: i32, gy: i32| {
            // tiles gx - 7 .. gx + 6 (grid), i.e. gx .. gx + 13 in the padded table
            let at = |x: i32, y: i32| sat[(y * (sw + 1) + x) as usize];
            let (x0, y0, x1, y1) = (gx, gy, gx + 14, gy + 14);
            (at(x1, y1) - at(x0, y1) - at(x1, y0) + at(x0, y0)) as f32 / 196.0
        };
        // how far each tile of the grid is from water past the map's edge (in tiles, two chamfer sweeps), so the land past the
        // edge comes down gently to the sea and rivers that go on past it, and its mountains stand back from them
        let mut dry = vec![f32::MAX / 4.0; (gw * gh) as usize];
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                if out(x, y) > 0.0 && is_water(types[(gy * gw + gx) as usize].0) {
                    dry[(gy * gw + gx) as usize] = 0.0;
                }
            }
        }
        for pass in 0..2 {
            let (ys, xs): (Vec<i32>, Vec<i32>) =
                if pass == 0 { ((0..gh).collect(), (0..gw).collect()) } else { ((0..gh).rev().collect(), (0..gw).rev().collect()) };
            let s = if pass == 0 { -1 } else { 1 };
            for &gy in &ys {
                for &gx in &xs {
                    let i = (gy * gw + gx) as usize;
                    for (dx, dy, c) in [(s, 0, 1.0), (0, s, 1.0), (s, s, 1.41), (-s, s, 1.41)] {
                        let (ax, ay) = (gx + dx, gy + dy);
                        if (0..gw).contains(&ax) && (0..gh).contains(&ay) {
                            dry[i] = dry[i].min(dry[(ay * gw + ax) as usize] + c);
                        }
                    }
                }
            }
        }
        // a corner's: the least of the four tiles round it
        let dry_at = |gx: i32, gy: i32| {
            [(-1, -1), (0, -1), (-1, 0), (0, 0)]
                .iter()
                .map(|(dx, dy)| dry[((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize])
                .fold(f32::MAX, f32::min)
        };
        let (cw, ch) = (gw + 1, gh + 1);
        let mut hgt = vec![0f32; (cw * ch) as usize];
        for gy in 0..ch {
            for gx in 0..cw {
                let (x, y) = (gx - r, gy - r);
                let (cx, cy) = (x.clamp(0, w), y.clamp(0, h));
                let edge = self.edge_level(cx, cy);
                let d = (-x).max(x - w).max(-y).max(y - h).max(0) as f32;
                // the share of water in the tiles round the corner: the land flattens towards the water, so a shore past
                // the map is a soft beach, not a step
                let wet = if d == 0.0 { 0.0 } else { wet_in(gx, gy) };
                let level = if d == 0.0 {
                    edge
                } else {
                    // low hills; dunes on a links course, smaller and closer together
                    let hills = if theme == 3 {
                        3.0 + 3.0 * fbm(x as f32 * 0.16 + 40.0, y as f32 * 0.16 - 9.0)
                    } else {
                        3.0 + 2.5 * fbm(x as f32 * 0.07 + 40.0, y as f32 * 0.07 - 9.0)
                    };
                    let away = edge + (hills - edge) * smoothstep(0.0, 10.0, d);
                    // down to the sea's level by the water
                    let by_water = edge + (sea - edge) * smoothstep(0.0, 4.0, d);
                    // (and the sea or a river past the edge lies at the water's level, the land rising gently from it)
                    let shore = dry_at(gx, gy);
                    let wet = wet.max(1.0 - smoothstep(0.0, 6.0, shore));
                    let near = away + (by_water - away) * smoothstep(0.0, 0.9, wet);
                    // the horizon's mountains and mesas (on dry land, standing back from the water)
                    let rise = if theme == 1 { 8.0 } else { 10.0 };
                    let near = near + rise * feature(x, y) * (1.0 - smoothstep(0.0, 0.5, wet)) * smoothstep(4.0, 16.0, shore);
                    // level by the grid's far edge, so it meets the flat haze behind it unseen (the light on a slope differs)
                    near + (4.0 - near) * smoothstep(r as f32 - 26.0, r as f32 - 11.0, d)
                };
                hgt[(gy * cw + gx) as usize] = level * HEIGHT_STEP;
            }
        }
        let (ox, oz) = (-(w as f32) * TILE_SIZE * 0.5, -(h as f32) * TILE_SIZE * 0.5);
        self.beyond.heights = hgt.clone();
        self.beyond.corners = cw;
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
        // each corner's veil vertex, made once
        let mut at_corner = Vec::with_capacity((cw * ch) as usize);
        for gy in 0..ch {
            for gx in 0..cw {
                let (x, z) = (ox + (gx - r) as f32 * TILE_SIZE, oz + (gy - r) as f32 * TILE_SIZE);
                let (dx, dz) = (hc(gx + 1, gy) - hc(gx - 1, gy), hc(gx, gy + 1) - hc(gx, gy - 1));
                // (level where the haze has hidden the land: lit as the flat haze behind it is)
                let mut hz = 0.0;
                for (ddx, ddy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                    hz += fade[((gy + ddy).clamp(0, gh - 1) * gw + (gx + ddx).clamp(0, gw - 1)) as usize] * 0.25;
                }
                let k = 1.0 - smoothstep(0.6, 1.0, hz);
                let (sx, sz) = (dx / (2.0 * TILE_SIZE) * k, dz / (2.0 * TILE_SIZE) * k);
                let ease = STEEPEST / sx.hypot(sz).max(STEEPEST);
                let n = [-sx * ease, 1.0, -sz * ease];
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let mut q = Vert::new(x, hc(gx, gy) + 4.0, z, 0.0, 0.0).col(cc(gx, gy));
                q.normal = n.map(|k| k / l);
                at_corner.push(q);
            }
        }
        let vert = |gx: i32, gy: i32, u: f32, v: f32, veil: bool| {
            let q = at_corner[(gy * cw + gx) as usize];
            if veil {
                q
            } else {
                Vert { pos: [q.pos[0], q.pos[1] - 4.0, q.pos[2]], uv: [u, v], color: [1.0; 4], ..q }
            }
        };
        let mut picture: HashMap<u8, Option<miniquad::TextureId>> = HashMap::new();
        let mut veil = Vec::new();
        let mut far = Vec::new();
        let mut sky = Vec::new();
        let fc = |gx: i32, gy: i32| {
            let mut s = 0.0;
            for (dx, dy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                s += fade[((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize] * 0.25;
            }
            s
        };
        let mut ground: std::collections::BTreeMap<u32, (miniquad::TextureId, Vec<Vert>)> = Default::default();
        let mut keys: HashMap<miniquad::TextureId, u32> = HashMap::new();
        let off: Vec<bool> = (0..gw * gh)
            .map(|i| {
                let (x, y) = (i % gw - r, i / gw - r);
                !self.terrain.inside(x, y) || self.terrain.type_at(x, y) == land::T_OUT as i32
            })
            .collect();
        let off_course = |x: i32, y: i32| off[((y + r) * gw + x + r) as usize];
        // the veil and the haze in blocks of tiles: one tile, and 4 x 4 only where nothing is left to see
        // (blocks left cracks where they met single tiles) (the haze has smoothed the colours by then; far fewer triangles to draw)
        let block_from = |bx: i32, by: i32, n: i32, from: f32| {
            bx + n <= gw && by + n <= gh && (0..n * n).all(|k| out(bx + k % n - r, by + k / n - r) >= from)
        };
        let mut quad_at = |gx0: i32, gy0: i32, n: i32| {
            let (a, b, c, d) = (
                vert(gx0, gy0, 0.0, 0.0, true),
                vert(gx0 + n, gy0, 0.0, 0.0, true),
                vert(gx0, gy0 + n, 0.0, 0.0, true),
                vert(gx0 + n, gy0 + n, 0.0, 0.0, true),
            );
            // near the property the veil over the ground's picture; further out (where the haze has softened the picture
            // away) the same colours made opaque over the picture's average, one layer only
            // (and the grid's outer ring, which fades into the haze behind it)
            if n == 1 && out(gx0 - r, gy0 - r) <= NEAR || out(gx0 - r, gy0 - r).max(out(gx0 + n - 1 - r, gy0 + n - 1 - r)) >= r as f32 - 9.0
            {
                veil.extend_from_slice(&[a, c, d, a, d, b]);
            } else {
                // (under the veil the picture's average, itself hazed as far out as the veil is, so a corner the outer ring
                // fades is the haze, not the bare ground)
                let solid = |q: Vert, f: f32| {
                    let k = q.color;
                    let m = mix(mix(rough, haze, f), [k[0], k[1], k[2]], k[3]);
                    q.col([m[0], m[1], m[2], 1.0])
                };
                let (fa, fb, fcc, fd) = (fc(gx0, gy0), fc(gx0 + n, gy0), fc(gx0, gy0 + n), fc(gx0 + n, gy0 + n));
                let (a, b, c, d) = (solid(a, fa), solid(b, fb), solid(c, fcc), solid(d, fd));
                far.extend_from_slice(&[a, c, d, a, d, b]);
            }
            let hz = |q: Vert, gx: i32, gy: i32| {
                let up = Vert { pos: [q.pos[0], q.pos[1] + 4.0, q.pos[2]], ..q };
                up.col([1.0, 1.0, 1.0, fc(gx, gy)])
            };
            sky.extend_from_slice(&[
                hz(a, gx0, gy0),
                hz(c, gx0, gy0 + n),
                hz(d, gx0 + n, gy0 + n),
                hz(a, gx0, gy0),
                hz(d, gx0 + n, gy0 + n),
                hz(b, gx0 + n, gy0),
            ]);
        };
        for by in (0..gh).step_by(4) {
            for bx in (0..gw).step_by(4) {
                if block_from(bx, by, 4, f32::MAX) {
                    quad_at(bx, by, 4);
                    continue;
                }
                // (one tile each: blocks of 2 x 2 left a dotted crack where they met the single tiles, the land's height
                // at the block's middle edge not being halfway between its corners)
                for k in 0..16 {
                    let (gx, gy) = (bx + k % 4, by + k / 4);
                    if gx < gw && gy < gh && off_course(gx - r, gy - r) {
                        quad_at(gx, gy, 1);
                    }
                }
            }
        }
        for gy in 0..gh {
            for gx in 0..gw {
                let (x, y) = (gx - r, gy - r);
                // (and one ring further, solid, under the far land's edge: where the veil and the far land meet, a
                // hairline between them showed the sky through)
                if !off_course(x, y) || out(x, y) > NEAR + 1.0 {
                    continue;
                }
                let ring = out(x, y) > NEAR;
                // the rough's picture under every tile the veil does not hide (woods, water and the rest come from the veil,
                // which blends them softly); none where the haze already covers the land
                let corners = [
                    vert(gx, gy, 0.0, 0.0, true),
                    vert(gx + 1, gy, 0.0, 0.0, true),
                    vert(gx, gy + 1, 0.0, 0.0, true),
                    vert(gx + 1, gy + 1, 0.0, 0.0, true),
                ];
                if !ring && corners.iter().all(|q| q.color[3] >= 0.985) {
                    continue;
                }
                let [a, b, c, d] = corners;
                let set = set_at(&self.terrain, x, y);
                let tex = *picture.entry(set).or_insert_with(|| self.beyond_texture(g, land::T_ROUGH, 0, set));
                let opaque = |q: Vert| Vert { color: [q.color[0], q.color[1], q.color[2], 1.0], ..q };
                let (tex, quad) = match tex.filter(|_| !ring) {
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
        // the water past the property: its share of each tile, blurred as the colours are, fading into the haze
        let mut wet: Vec<f32> = types.iter().map(|t| is_water(t.0) as i32 as f32).collect();
        for _ in 0..1 {
            let src = wet.clone();
            for gy in 0..gh {
                for gx in 0..gw {
                    let mut sum = 0.0;
                    for k in 0..9 {
                        sum += src[((gy + k / 3 - 1).clamp(0, gh - 1) * gw + (gx + k % 3 - 1).clamp(0, gw - 1)) as usize];
                    }
                    wet[(gy * gw + gx) as usize] = sum / 9.0;
                }
            }
        }
        let wc = |gx: i32, gy: i32| {
            let mut s = 0.0;
            for (dx, dy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                let i = ((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize;
                s += smoothstep(0.25, 0.75, wet[i]) * (1.0 - fade[i]) * 0.25;
            }
            s
        };
        // the share of the water at a corner that is at least this deep, blurred over the tiles round it
        let mut deep = [1u8, 2].map(|k| types.iter().map(|t| (is_water(t.0) && t.1.min(2) >= k) as i32 as f32).collect::<Vec<f32>>());
        for d in &mut deep {
            let src = d.clone();
            for gy in 0..gh {
                for gx in 0..gw {
                    let (mut sum, mut all) = (0.0, 0.0);
                    for k in 0..9 {
                        let j = ((gy + k / 3 - 1).clamp(0, gh - 1) * gw + (gx + k % 3 - 1).clamp(0, gw - 1)) as usize;
                        if is_water(types[j].0) {
                            sum += src[j];
                            all += 1.0;
                        }
                    }
                    d[(gy * gw + gx) as usize] = if all > 0.0 { sum / all } else { 0.0 };
                }
            }
        }
        let share = |d: &[f32], gx: i32, gy: i32| {
            let mut s = 0.0;
            for (dx, dy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                s += d[((gy + dy).clamp(0, gh - 1) * gw + (gx + dx).clamp(0, gw - 1)) as usize] * 0.25;
            }
            s
        };
        // (each depth lies a hair over the one before, and hides it where it is all there is)
        let mut water: [Vec<Vert>; 3] = Default::default();
        for gy in 0..gh {
            for gx in 0..gw {
                if !off_course(gx - r, gy - r) {
                    continue;
                }
                let k = [(gx, gy, 0.0, 0.0), (gx + 1, gy, 1.0, 0.0), (gx, gy + 1, 0.0, 1.0), (gx + 1, gy + 1, 1.0, 1.0)];
                let a = k.map(|(x, y, _, _)| wc(x, y));
                if a.iter().all(|&v| v < 0.02) {
                    continue;
                }
                let shares = [[1.0; 4], k.map(|(x, y, _, _)| share(&deep[0], x, y)), k.map(|(x, y, _, _)| share(&deep[1], x, y))];
                let whole = |i: usize| shares.get(i).is_some_and(|s| s.iter().all(|&v| v > 0.99));
                for (layer, out) in water.iter_mut().enumerate() {
                    if shares[layer].iter().all(|&v| v < 0.02) || whole(layer + 1) || whole(layer + 2) {
                        continue;
                    }
                    let q = [0, 1, 2, 3].map(|i| {
                        let (x, y, u, v) = k[i];
                        let c = at_corner[(y * cw + x) as usize];
                        let up = 2.0 + 0.5 * layer as f32;
                        let mut w =
                            Vert::new(c.pos[0], c.pos[1] + up, c.pos[2], u, v).col([1.0, 1.0, 1.0, (a[i] * shares[layer][i]).min(1.0)]);
                        w.normal = [0.0, 1.0, 0.0];
                        w
                    });
                    out.extend_from_slice(&[q[0], q[2], q[3], q[0], q[3], q[1]]);
                }
            }
        }
        let [water, middle, depths] = water;
        self.beyond.deeper = [middle, depths].map(|v| (!v.is_empty()).then(|| g.mesh(&v)));
        self.beyond.water = Some(g.mesh(&water));
        // no trees standing in that water: the blur spreads it a little past the water's own tiles, over the trees there
        self.beyond.trees.retain(|&(x, y, _, _)| {
            let (gx, gy) = (x + r, y + r);
            (wc(gx, gy) + wc(gx + 1, gy) + wc(gx, gy + 1) + wc(gx + 1, gy + 1)) * 0.25 < 0.2
        });
        self.beyond.mesh = Some(g.mesh(&veil));
        self.beyond.far = Some(g.mesh(&far));
        self.beyond.sky = Some(g.mesh(&sky));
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
        // a road from past the map's edge to the club, on the side nearest the clubhouse that has the least water, with a
        // few homes along it
        self.beyond.homes.clear();
        self.beyond.road_line.clear();
        self.beyond.rail_line.clear();
        let mut road = Vec::new();
        let fade_at = |x: i32, y: i32| fade[((y + r).clamp(0, gh - 1) * gw + (x + r).clamp(0, gw - 1)) as usize];
        let mut road_dir = (0, 0);
        let (hx, hy) = (self.terrain.clubhouse_x + 1, self.terrain.clubhouse_y + 1);
        if self.terrain.inside(hx, hy) {
            let ty_at = |x: i32, y: i32| types[((y + r).clamp(0, gh - 1) * gw + (x + r).clamp(0, gw - 1)) as usize].0;
            let mut best: Option<(i32, (i32, i32), i32)> = None;
            for dir in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                // the first tile the club does not own on the way out
                let mut k0 = 0;
                while k0 < w.max(h) && !off_course(hx + dir.0 * k0, hy + dir.1 * k0) {
                    k0 += 1;
                }
                let wet = (k0..k0 + 30).filter(|&k| is_water(ty_at(hx + dir.0 * k, hy + dir.1 * k))).count() as i32;
                let score = wet * 10 + k0;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, dir, k0));
                }
            }
            if let Some((_, dir, k0)) = best.filter(|b| b.0 < 100) {
                let colour = match theme {
                    1 => [0.62, 0.52, 0.40],
                    3 => [0.50, 0.48, 0.44],
                    // (a pack's own world has its own ground's dust or snow on it)
                    _ if own => mix([0.44, 0.42, 0.39], rough, 0.35),
                    _ => [0.44, 0.42, 0.39],
                };
                let (px, py) = (-dir.1 as f32, dir.0 as f32);
                // the road's middle k tiles out from the clubhouse: winding a little once it leaves the club's land
                let at = |k: f32| {
                    let away = smoothstep(k0 as f32, k0 as f32 + 8.0, k);
                    let side = 3.0 * (fbm(k * 0.05 + 13.0, 0.5 * (hx + hy) as f32) - 0.5) * away;
                    (hx as f32 + 0.5 + dir.0 as f32 * k + px * side, hy as f32 + 0.5 + dir.1 as f32 * k + py * side)
                };
                let world = |p: (f32, f32)| (ox + p.0 * TILE_SIZE, oz + p.1 * TILE_SIZE);
                road_dir = dir;
                let mut k = k0 as f32 - 0.5;
                let end = (k0 + r - 10) as f32;
                while k < end {
                    let c = at(k);
                    let wc = world(c);
                    self.beyond.road_line.push([wc.0, wc.1, fade_at(c.0.floor() as i32, c.1.floor() as i32)]);
                    let (a, b) = (at(k), at(k + 0.5));
                    let tile = |p: (f32, f32)| (p.0.floor() as i32, p.1.floor() as i32);
                    let (ta, tb) = (tile(a), tile(b));
                    if off_course(ta.0, ta.1) && off_course(tb.0, tb.1) {
                        let fa = fade[((ta.1 + r).clamp(0, gh - 1) * gw + (ta.0 + r).clamp(0, gw - 1)) as usize];
                        let fb = fade[((tb.1 + r).clamp(0, gh - 1) * gw + (tb.0 + r).clamp(0, gw - 1)) as usize];
                        let (wa, wb) = (world(a), world(b));
                        let (dx, dz) = (wb.0 - wa.0, wb.1 - wa.1);
                        let l = (dx * dx + dz * dz).sqrt().max(1e-3);
                        let half = 0.17 * TILE_SIZE;
                        let (nx, nz) = (-dz / l * half, dx / l * half);
                        let v = |x: f32, z: f32, f: f32| {
                            let mut q = Vert::new(x, self.beyond_height(x, z) + 6.0, z, 0.0, 0.0).col([
                                colour[0],
                                colour[1],
                                colour[2],
                                0.9 * (1.0 - f),
                            ]);
                            q.normal = [0.0, 1.0, 0.0];
                            q
                        };
                        let q = [
                            v(wa.0 - nx, wa.1 - nz, fa),
                            v(wa.0 + nx, wa.1 + nz, fa),
                            v(wb.0 - nx, wb.1 - nz, fb),
                            v(wb.0 + nx, wb.1 + nz, fb),
                        ];
                        road.extend_from_slice(&[q[0], q[2], q[3], q[0], q[3], q[1]]);
                    }
                    k += 0.5;
                }
                // homes along the road, either side, where the land is dry and open
                for (n, k) in [3.0, 6.0, 10.0, 13.0, 17.0, 22.0].iter().enumerate() {
                    let c = at(k0 as f32 + k);
                    let s = if n % 2 == 0 { 2.0 } else { -2.0 };
                    let p = (c.0 + px * s, c.1 + py * s);
                    let t = (p.0.floor() as i32, p.1.floor() as i32);
                    if !off_course(t.0, t.1) || is_water(ty_at(t.0, t.1)) {
                        continue;
                    }
                    let f = fade[((t.1 + r).clamp(0, gh - 1) * gw + (t.0 + r).clamp(0, gw - 1)) as usize];
                    let (x, z) = world(p);
                    // (facing the road)
                    let facing = match (dir, s > 0.0) {
                        ((_, 0), true) => 0,
                        ((_, 0), false) => 2,
                        (_, true) => 1,
                        _ => 3,
                    };
                    self.beyond.homes.push((x, z, (0.15 + 0.85 * f).min(0.9), facing));
                }
                // no trees on the road or the homes' plots
                let clear: Vec<(f32, f32)> = (0..((end - k0 as f32) as i32)).map(|i| at(k0 as f32 + i as f32)).collect();
                let homes = self.beyond.homes.clone();
                self.beyond.trees.retain(|&(x, y, _, _)| {
                    let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let near_road = clear.iter().any(|p| (p.0 - cx).abs() < 1.2 && (p.1 - cy).abs() < 1.2);
                    let near_home =
                        homes.iter().any(|h| ((h.0 - ox) / TILE_SIZE - cx).abs() < 1.6 && ((h.1 - oz) / TILE_SIZE - cy).abs() < 1.6);
                    !near_road && !near_home
                });
            }
        }
        // a railway past the land: straight along one side of the map 4 tiles out, on the side (not the road's) with the
        // least water there (none where there is no air)
        if !self.airless {
            let ty_at = |x: i32, y: i32| types[((y + r).clamp(0, gh - 1) * gw + (x + r).clamp(0, gw - 1)) as usize].0;
            let lines = [((-1, 0), -5), ((1, 0), w + 4), ((0, -1), -5), ((0, 1), h + 4)];
            let span = |d: (i32, i32)| if d.0 != 0 { (-r + 8, h + r - 8) } else { (-r + 8, w + r - 8) };
            let point = |d: (i32, i32), at: i32, k: i32| if d.0 != 0 { (at, k) } else { (k, at) };
            let best = lines
                .iter()
                .filter(|l| l.0 != road_dir)
                .map(|&(d, at)| {
                    let (a, b) = span(d);
                    let wet = (a..b).filter(|&k| {
                        let p = point(d, at, k);
                        is_water(ty_at(p.0, p.1))
                    });
                    (wet.count(), d, at)
                })
                .min_by_key(|l| l.0);
            if let Some((wet, d, at)) = best {
                let (a, b) = span(d);
                if wet * 4 < (b - a) as usize {
                    for k in a..=b {
                        let p = point(d, at, k);
                        let (x, z) = (ox + (p.0 as f32 + 0.5) * TILE_SIZE, oz + (p.1 as f32 + 0.5) * TILE_SIZE);
                        self.beyond.rail_line.push([x, z, fade_at(p.0, p.1)]);
                    }
                }
            }
        }
        self.beyond.road = Some(g.mesh(&road));
    }

    /// A softened copy of a tree's frame (a box blur weighted by the pixels' alpha). In HD too: soft as it is, the
    /// classic frame will do.
    pub(crate) fn beyond_soft_tree(&mut self, g: &mut Gfx, si: usize, view: i32, frame: i32) -> Option<miniquad::TextureId> {
        let i = self.sprites[si].s.frame_index(view, frame);
        if let Some(&t) = self.beyond.soft.get(&(si, i)) {
            return Some(t);
        }
        let mut img = self.sprites[si].s.frame(i).into_owned();
        let (w, h) = (img.w as i32, img.h as i32);
        let rad = (h / 40).clamp(1, 4);
        for horizontal in [true, false] {
            let src = img.px.clone();
            for y in 0..h {
                for x in 0..w {
                    let (mut sum, mut a) = ([0f32; 3], 0f32);
                    for k in -rad..=rad {
                        let (sx, sy) = if horizontal { (x + k, y) } else { (x, y + k) };
                        if (0..w).contains(&sx) && (0..h).contains(&sy) {
                            let j = ((sy * w + sx) * 4) as usize;
                            let al = src[j + 3] as f32;
                            for c in 0..3 {
                                sum[c] += src[j + c] as f32 * al;
                            }
                            a += al;
                        }
                    }
                    let j = ((y * w + x) * 4) as usize;
                    if a > 0.0 {
                        for c in 0..3 {
                            img.px[j + c] = (sum[c] / a) as u8;
                        }
                    }
                    img.px[j + 3] = (a / (2 * rad + 1) as f32) as u8;
                }
            }
        }
        let t = g.texture(&img, false);
        self.beyond.soft.insert((si, i), t);
        Some(t)
    }

    /// The blurred land's height at a world point (the course's own where there is none).
    pub(crate) fn beyond_height(&self, x: f32, z: f32) -> f32 {
        let cw = self.beyond.corners;
        if self.beyond.heights.is_empty() || cw < 2 {
            return self.terrain.height_at(x, z);
        }
        let ch = self.beyond.heights.len() as i32 / cw;
        let gx = x / TILE_SIZE + self.terrain.w as f32 * 0.5 + REACH as f32;
        let gz = z / TILE_SIZE + self.terrain.h as f32 * 0.5 + REACH as f32;
        let (ix, iz) = (gx.floor() as i32, gz.floor() as i32);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let at = |a: i32, b: i32| self.beyond.heights[(b.clamp(0, ch - 1) * cw + a.clamp(0, cw - 1)) as usize];
        let top = at(ix, iz) + (at(ix + 1, iz) - at(ix, iz)) * fx;
        let bottom = at(ix, iz + 1) + (at(ix + 1, iz + 1) - at(ix, iz + 1)) * fx;
        top + (bottom - top) * fz
    }

    /// The trees on the land past the property, chosen as the exe's tile loop chooses the course's (sg_core::decor): on the
    /// map, from the land as it really is; past its edge, as in the middle of a wood of that kind.
    pub(crate) fn beyond_trees(&mut self) -> Vec<crate::app::Prop> {
        let Some(l) = self.land.as_ref() else { return Vec::new() };
        if self.beyond.trees.is_empty() || l.n != self.terrain.w {
            return Vec::new();
        }
        let n = land::mn();
        let mut real = l.ty.clone();
        if l.original.len() == real.len() {
            for (k, t) in real.iter_mut().enumerate() {
                if *t == land::T_OUT && is_trees(l.original[k]) {
                    *t = l.original[k];
                }
            }
        }
        let woods: Vec<Vec<u8>> = (0..3).map(|k| vec![land::T_TREE + k as u8; (n * n) as usize]).collect();
        let theme = self.exe_theme();
        let noise = &self.noise;
        let field = |x: i32, y: i32| noise.field(x, y);
        let mut draws = Vec::new();
        for &(x, y, ty, fade) in &self.beyond.trees {
            let ds = if self.terrain.inside(x, y) {
                let var = l.var.get((x * n + y) as usize).copied().unwrap_or(0);
                sg_core::decor::trees(&real, var, false, x, y, theme, true, &field)
            } else {
                let wood = &woods[(ty - land::T_TREE).min(2) as usize];
                sg_core::decor::trees(wood, 0, false, x.rem_euclid(n), y.rem_euclid(n), theme, true, &field)
            };
            draws.extend(ds.into_iter().map(|d| (x, y, fade, d)));
        }
        let mut out = Vec::new();
        // the homes along the road (the theme's regular house, sg_core::objects; none when the game has no such file)
        if let Some(f) =
            sg_core::objects::sprite(0x1ca, self.exe_theme()).filter(|f| sg_core::fsutil::exists(self.game_path(&format!("Flics/{f}.flc"))))
        {
            let pal = sg_core::decor::palette_file(0x60, self.exe_theme());
            let body = self.sprite_for(&format!("{f}.flc"), false, pal);
            let shadow = self.sprite_for(&format!("{f}Shadow.flc"), true, None);
            if let Some(bi) = body {
                let frames = self.sprites[bi].s.frames_per_view;
                for &(x, z, fade, facing) in &self.beyond.homes {
                    out.push(crate::app::Prop {
                        tree: true,
                        beyond: fade,
                        x,
                        z,
                        body,
                        shadow,
                        frame: frames - 1,
                        facing,
                        foot: 2.0,
                        ..Default::default()
                    });
                }
            }
        }
        for (x, y, fade, d) in draws {
            let (body, shadow) = self.decor_sprite(d.sprite, d.pal);
            let Some(bi) = body else { continue };
            let (cx, cz) = self.terrain.tile_centre(x, y);
            let frames = self.sprites[bi].s.frames_per_view;
            out.push(crate::app::Prop {
                tree: true,
                beyond: fade,
                x: cx + d.da * TILE_SIZE,
                z: cz + d.db * TILE_SIZE,
                body,
                shadow,
                frame: d.frame.unwrap_or(frames - 1).min(frames - 1),
                facing: d.view,
                ..Default::default()
            });
        }
        out
    }

    /// The background past the land: the haze behind the blurred land, or with Sky (and Classic graphics) the sky's colours
    /// from the top of the screen down. Nothing with both off (the original's black).
    /// The haze as the ground's light leaves it on flat ground (the shader's light in gfx.rs), so the land's far edge meets it
    /// unseen; with the sky's colour of the hour `sky` (Enhanced graphics' time of day), half way to it.
    fn beyond_haze(&self, lit: &Uniforms, sky: Option<[f32; 3]>) -> [f32; 3] {
        if self.airless {
            return self.beyond.haze;
        }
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
        match sky {
            Some(s) => mix(c, s, 0.5),
            None => c,
        }
    }

    pub(crate) fn draw_beyond_background(&mut self, g: &mut Gfx, enhanced_sky: bool, lit: &Uniforms, sky: Option<[f32; 3]>) {
        self.beyond.clear = None;
        let u = Uniforms::flat(&crate::gfx::Mat4::identity(), &crate::gfx::Mat4::identity());
        let v = |x: f32, y: f32, c: [f32; 3]| Vert::new(x, y, 0.0, 0.0, 0.0).col([c[0], c[1], c[2], 1.0]);
        if crate::extras::land_beyond() {
            let c = self.beyond_haze(lit, sky);
            self.beyond.clear = Some(c);
            // (the frame was cleared to it already)
            if self.beyond.cleared.is_some_and(|k| (0..3).all(|i| (k[i] - c[i]).abs() < 0.002)) {
                return;
            }
            g.quad(Mode::Flat, None, &u, [v(-1.0, 1.0, c), v(1.0, 1.0, c), v(1.0, -1.0, c), v(-1.0, -1.0, c)]);
        } else if crate::extras::sky_beyond() && !enhanced_sky {
            let look = crate::fx::theme_look(self.exe_theme());
            let (top, mid, low) = if self.airless { (AIRLESS, AIRLESS, AIRLESS) } else { (look.sky_top, look.sky_low, look.below) };
            g.quad(Mode::Flat, None, &u, [v(-1.0, 1.0, top), v(1.0, 1.0, top), v(1.0, 0.1, mid), v(-1.0, 0.1, mid)]);
            g.quad(Mode::Flat, None, &u, [v(-1.0, 0.1, mid), v(1.0, 0.1, mid), v(1.0, -1.0, low), v(-1.0, -1.0, low)]);
        }
    }

    /// The blurred land, lit as the ground is (Classic graphics; Enhanced draws it with its own light, fx.rs): the land
    /// further out, the softened ground pictures, then the veil over them.
    pub(crate) fn draw_beyond_land(&self, g: &mut Gfx, lit: &Uniforms) {
        let Some(m) = &self.beyond.mesh else { return };
        let white = g.white;
        if let Some(f) = &self.beyond.far {
            g.draw_mesh(Mode::Solid, f, white, lit);
        }
        for b in &self.beyond.ground {
            g.draw_mesh(Mode::Solid, &b.mesh, b.tex, lit);
        }
        g.draw_mesh(Mode::Overlay, m, white, lit);
        if let Some(r) = &self.beyond.road {
            g.draw_mesh(Mode::Overlay, r, white, lit);
        }
    }

    /// The haze over the land past the property in the sky's colour of the hour `sky` (Enhanced graphics' time of day).
    pub(crate) fn draw_beyond_haze_tint(&self, g: &mut Gfx, lit: &Uniforms, sky: Option<[f32; 3]>) {
        let white = g.white;
        // the haze in the hour's colour: lit by ambient light alone, set so that white comes out as that colour
        if let (Some(s), Some(hz)) = (sky, &self.beyond.sky) {
            let c = self.beyond_haze(lit, Some(s));
            let mut u = *lit;
            u.light_dif = [0.0; 3];
            u.light_spec = [0.0; 3];
            u.light_amb = c.map(|k| ((k - 0.04) / 0.2).max(0.0));
            g.draw_mesh(Mode::Overlay, hz, white, &u);
        }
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

#[cfg(test)]
mod edge_water_tests {
    use super::*;

    #[test]
    fn wide_water_opens_out_and_narrow_water_flows_on() {
        // a 2-wide river at 5..7 and the sea from 20 on
        let wet: Vec<bool> = (0..30).map(|i| (5..7).contains(&i) || i >= 20).collect();
        let e = EdgeWater::new(&wet);
        assert_eq!(e.run[5], 2);
        assert_eq!(e.run[25], 10);
        assert_eq!(e.to_sea[17], 3);
        // the river goes on right by the edge, and far out (somewhere near where it left, as it winds)
        assert!(e.wet(0, 5, 1.0, 5, -1).is_some());
        let far = (0..30).filter(|&u| e.wet(0, u, 40.0, u, -40).is_some_and(|s| s < 7)).count();
        assert!((1..=4).contains(&far), "a river stays a river's width: {far}");
        // the sea goes on out a way, then rounds off well before the haze
        let sea_at = |d: f32| (0..30).filter(|&u| e.wet(0, u, d, u, -(d as i32)).is_some_and(|s| s >= 20)).count();
        assert!(sea_at(1.0) >= 6 && sea_at(4.0) >= 4, "the sea goes on: {} then {}", sea_at(1.0), sea_at(4.0));
        assert_eq!(sea_at(30.0), 0, "the sea ends");
        // and dry land stays dry close to the edge
        assert!(e.wet(0, 12, 1.0, 12, -1).is_none());
    }
}
