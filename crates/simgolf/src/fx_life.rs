//! Enhanced graphics' life on the course (docs/ENHANCED.md, "Life on the course"): the theme's bird of prey (the original's
//! fly-over sprite) wheeling over the course now and then, butterflies over flower beds in the warm months, and leaves
//! dropping from broadleaf trees in autumn, the last two as a few crisp pixels at the art's own pixel size; and soft tufts
//! of grass in the colours of the theme's own rough. Drawing only:
//! nothing touches the simulation, and what varies comes from hashes of the course and the effects'
//! clock, never from the game's random generator.
use crate::app::App;
use crate::fx_nature::Kind;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::assets::Rgba;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::{TILE_SIZE, TT_DEEP_ROUGH, TT_FLOWER_BED, TT_ROUGH};

/// Seconds between the birds of prey wheeling over, and the share of that time they are up.
const SOAR_EVERY: f32 = 70.0;
const SOAR_SHARE: f32 = 0.55;
/// The most butterflies and leafy trees drawn.
const MAX_BUTTERFLIES: usize = 40;
const MAX_LEAF_TREES: usize = 80;

/// The grass tufts' picture ([`tuft_sheet`]): how many different tufts, the art pixels each covers, and its texels to one
/// (powers of two, which its smaller versions need in some browsers).
const TUFTS: usize = 8;
const TUFT_W: usize = 16;
const TUFT_H: usize = 16;
const TUFT_TEXELS: usize = 4;
/// Clear texels round each tuft, so its smaller versions do not run into the next one's.
const TUFT_GAP: f32 = 1.0;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Crisp squares facing the camera, in the art's pixels: a world point, then art pixels to the right and up (snapped to
/// whole art pixels, as the sprites are drawn).
pub(crate) struct Dots {
    pub(crate) v: Vec<Vert>,
    pub(crate) axes: [f32; 6],
    pub(crate) px: f32,
}

impl Dots {
    /// A block `w` x `h` art pixels whose bottom left is `side`, `up` art pixels from a world point; `z` art pixel size.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pixel(&mut self, c: [f32; 3], side: f32, up: f32, w: f32, h: f32, z: f32, col: [f32; 4]) {
        let [rx, ry, rz, ux, uy, uz] = self.axes;
        let px = self.px * z;
        let (x0, y0) = (side.round(), up.round());
        let p = |x: f32, y: f32| {
            let (x, y) = (x * px, y * px);
            Vert::new(c[0] + rx * x + ux * y, c[1] + ry * x + uy * y, c[2] + rz * x + uz * y, 0.0, 0.0).col(col)
        };
        let (a, b, cc, d) = (p(x0, y0 + h), p(x0 + w, y0 + h), p(x0 + w, y0), p(x0, y0));
        self.v.extend_from_slice(&[a, b, cc, a, cc, d]);
    }
}

impl App {
    /// The birds of prey wheeling over the course now (wild_ui.rs draws them with the original's fly-over sprite): their
    /// places in map units and their headings (0..7, the fly-overs' compass). None in the dark or the rain.
    /// `SG_FX_BIRDS=1` keeps two up over the middle of the view (stills).
    pub(crate) fn fx_soarers(&self) -> Vec<(i32, i32, usize)> {
        let a = self.fx.atmos;
        if a.night > 0.5 || a.rain > 0.4 {
            return Vec::new();
        }
        let t = self.fx.time;
        let test = std::env::var("SG_FX_BIRDS").is_ok_and(|v| v == "1");
        let k = (t / SOAR_EVERY).floor();
        let ks = k as u32 ^ self.fx_seed();
        if !test && ((t / SOAR_EVERY - k) > SOAR_SHARE || hash(ks, 1) > 0.6) {
            return Vec::new();
        }
        let n = sg_core::mapsize::n() as f32 * 1024.0;
        let centre = if test {
            // units_to_world's inverse
            let (x0, z0) = self.units_to_world(0, 0);
            let k = TILE_SIZE / sg_core::staff::UNIT as f32;
            // the fly-over sprite flies high above its ground point: SG_FX_BIRDS_AT=dx,dy (tiles) moves the circle
            let off: Vec<f32> = std::env::var("SG_FX_BIRDS_AT").unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
            let (ox, oy) = (off.first().copied().unwrap_or(0.0) * 1024.0, off.get(1).copied().unwrap_or(0.0) * 1024.0);
            ((self.cam_x - x0) / k + ox, (self.cam_z - z0) / k + oy)
        } else {
            (n * (0.25 + 0.5 * hash(ks, 2)), n * (0.25 + 0.5 * hash(ks, 3)))
        };
        let count = if test || hash(ks, 4) < 0.5 { 2 } else { 1 };
        (0..count)
            .map(|b| {
                let r = (3.0 + 2.0 * hash(ks, 5 + b)) * 1024.0;
                let dir = if hash(ks, 7) < 0.5 { 1.0 } else { -1.0 };
                let ang = dir * t * 0.22 + b as f32 * 2.4 + hash(ks, 8) * 6.3;
                let (x, y) = (centre.0 + r * ang.cos(), centre.1 + r * ang.sin());
                // the heading along the circle, to the nearest of the eight
                let (tx, ty) = (-ang.sin() * dir, ang.cos() * dir);
                const DX: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];
                const DY: [f32; 8] = [-1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0];
                let h = (0..8).max_by(|&i, &j| (DX[i] * tx + DY[i] * ty).total_cmp(&(DX[j] * tx + DY[j] * ty))).unwrap_or(0);
                (x as i32, y as i32, h)
            })
            .collect()
    }

    /// The butterflies and falling leaves, over the course.
    pub(crate) fn fx_life(&mut self, g: &mut Gfx, u: &Uniforms) {
        if !crate::fx::settings().life || self.land.is_none() {
            return;
        }
        let a = self.fx.atmos;
        let t = self.fx.time;
        let mv = self.mv;
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        // sizes below are in the art's pixels, which grow and shrink with the course
        let z = self.art_scale();
        let tint = self.fx_sprite_tint(0.0, 0.0, false).map(|t| [t[0], t[1], t[2]]).unwrap_or([1.0; 3]);
        let mut d = Dots { v: Vec::new(), axes: [mv[0], mv[4], mv[8], mv[1], mv[5], mv[9]], px: self.upp * vscale };
        let seed = self.fx_seed();
        let daylight = (1.0 - a.night * 1.5).clamp(0.0, 1.0);
        let dry = (1.0 - a.rain * 2.0).clamp(0.0, 1.0);
        let month = self.fx_month();
        let ground = |app: &App, x: f32, z: f32| [x, app.terrain.height_at(x, z), z];

        // butterflies: one over each of the first flower beds, May to September, in the day and the dry
        let warm = ((month - 4.5).min(9.7 - month) * 2.0).clamp(0.0, 1.0);
        if warm * daylight * dry > 0.05 {
            let al = warm * daylight * dry;
            const COLS: [[f32; 3]; 4] = [[1.0, 1.0, 0.95], [1.0, 0.9, 0.3], [1.0, 0.6, 0.2], [0.65, 0.8, 1.0]];
            let mut n = 0;
            'tiles: for ty in 0..self.terrain.h {
                for tx in 0..self.terrain.w {
                    if self.terrain.ty[self.terrain.tile_index(tx, ty)] != TT_FLOWER_BED {
                        continue;
                    }
                    let h = |k: u32| hash((tx as u32) << 16 | ty as u32, k ^ seed);
                    if h(1) > 0.6 {
                        continue;
                    }
                    let ph = h(2) * 50.0;
                    let (cx, cz) = self.terrain.tile_centre(tx, ty);
                    let x = cx + (t * 0.45 + ph).sin() * 0.45 * TILE_SIZE + (t * 1.3 + ph).sin() * 0.1 * TILE_SIZE;
                    let zz = cz + (t * 0.37 + ph * 1.3).cos() * 0.45 * TILE_SIZE;
                    let c = ground(self, x, zz);
                    let up = (4.0 + 2.0 * (t * 1.9 + ph).sin()) * 1.0;
                    let open = (t * 9.0 + ph).sin() > 0.0;
                    let cl = COLS[(h(3) * 4.0) as usize % 4];
                    let col = [cl[0] * tint[0], cl[1] * tint[1], cl[2] * tint[2], al];
                    let dark = [0.15 * tint[0], 0.12 * tint[1], 0.1 * tint[2], al];
                    // a dark body pixel with a wing pixel either side when open, both wings up when closed
                    d.pixel(c, 0.0, up, 1.0, 1.0, z, dark);
                    if open {
                        d.pixel(c, -1.0, up, 1.0, 1.0, z, col);
                        d.pixel(c, 1.0, up, 1.0, 1.0, z, col);
                    } else {
                        d.pixel(c, 0.0, up + 1.0, 1.0, 1.0, z, col);
                    }
                    n += 1;
                    if n >= MAX_BUTTERFLIES {
                        break 'tiles;
                    }
                }
            }
        }

        // falling leaves: September and October, from broadleaf trees, drifting with the wind
        let autumn = a.season.autumn;
        if autumn > 0.05 {
            let w = a.wind;
            let mut n = 0;
            for i in 0..self.props.len() {
                let p = &self.props[i];
                let Some(si) = p.body.filter(|_| p.golfer.is_none() && p.employee.is_none()) else { continue };
                let (px, pz) = (p.x, p.z);
                if !matches!(self.fx_kind(si), Kind::Deciduous | Kind::Blossom) {
                    continue;
                }
                let hs = px.to_bits() ^ pz.to_bits().rotate_left(13) ^ seed;
                if hash(hs, 1) > 0.5 * autumn + 0.1 {
                    continue;
                }
                let c = ground(self, px, pz);
                for l in 0..2u32 {
                    let period = 5.0 + 3.0 * hash(hs, 2 + l);
                    let ph = (t / period + hash(hs, 4 + l)).fract();
                    let top = 18.0 + 10.0 * hash(hs, 6 + l);
                    let up = top * (1.0 - ph);
                    let drift = (w.screen_x * 8.0 * w.k + 2.5 * (t * 2.1 + l as f32 * 3.0).sin()) * ph;
                    let start = (hash(hs, 8 + l) - 0.5) * 16.0;
                    let shade = hash(hs, 10 + l);
                    let al = (1.0 - ph * ph) * autumn;
                    let cl = [(0.85 + 0.15 * shade) * tint[0], (0.35 + 0.4 * shade) * tint[1], 0.1 * tint[2], al];
                    // tumbling: two pixels wide, then one
                    let wide = (t * 5.0 + l as f32 * 2.0 + shade * 6.0).sin() > 0.0;
                    d.pixel(c, start + drift, up, if wide { 2.0 } else { 1.0 }, 1.0, z, cl);
                }
                n += 1;
                if n >= MAX_LEAF_TREES {
                    break;
                }
            }
        }

        if !d.v.is_empty() {
            g.tris(Mode::Flat, None, u, &d.v);
        }
    }

    /// The average colour of a picture of the ground, kept by file: the tufts are drawn in shades of the rough they grow
    /// from, whatever the theme or the art set.
    fn ground_colour(&mut self, ty: u8, set: i32) -> Option<[f32; 3]> {
        let path = self.catalog.pick(ty as i32, set, 0)?.clone();
        if let Some(c) = self.fx.grass_colours.get(&path) {
            return Some(*c);
        }
        let img = sg_core::fsutil::read_file(&path).and_then(|d| {
            if sg_core::fsutil::ext_lower(&path) == ".tga" {
                sg_core::assets::decode_tga(&d).ok()
            } else {
                sg_core::assets::decode_bmp(&d).ok()
            }
        });
        // a picture that cannot be read: a plain green, asked for once
        let c = img.and_then(|i| mean_colour(&i)).unwrap_or([0.28, 0.45, 0.17]);
        self.fx.grass_colours.insert(path, c);
        Some(c)
    }

    /// Grass tufts: small clumps of soft blades standing up from the rough round the view, in the rough's own colours, the
    /// tips swaying with the wind. They are sized with the sprites, so they keep their place in the scene at every zoom, and
    /// fade away as the view goes out to the original's middle level, where they would be specks.
    pub(crate) fn fx_grass(&mut self, g: &mut Gfx, u: &Uniforms) {
        let fade = smoothstep(0.5, 0.75, self.art_scale());
        if !crate::fx::settings().grass || self.land.is_none() || fade <= 0.0 {
            return;
        }
        let (Some(rough), Some(deep)) = (self.ground_colour(TT_ROUGH, 0), self.ground_colour(TT_DEEP_ROUGH, 0)) else { return };
        let a = self.fx.atmos;
        // the year's colours, as the ground's shader gives them to the grass (fx_glsl.rs seasonal), and snow on the blades
        let year = |c: [f32; 3]| {
            let (fresh, gold) = (a.season.fresh * 0.8, a.season.autumn.max(a.parched) * 0.32);
            let green = ((c[1] - c[0].max(c[2])) * 8.0).clamp(0.0, 1.0);
            let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
            let (spring, straw, white) = ([1.04, 1.09, 0.90], [1.22, 1.10, 0.60], [0.9, 0.92, 0.95]);
            std::array::from_fn(|i| {
                let s = c[i] * (1.0 + (spring[i] - 1.0) * fresh);
                let s = s + (l * straw[i] - s) * gold;
                let s = c[i] + (s - c[i]) * green;
                // a little richer than the ground's average, as the green blades in the pictures are
                let s = (s + (s - l) * 0.3).max(0.0);
                s + (white[i] - s) * a.snow.clamp(0.0, 1.0) * 0.5
            })
        };
        let (rough, deep): ([f32; 3], [f32; 3]) = (year(rough), year(deep));
        let t = self.fx.time;
        let mv = self.mv;
        let [rx, ry, rz, ux, uy, uz] = [mv[0], mv[4], mv[8], mv[1], mv[5], mv[9]];
        let px = SPRITE_UNITS_PER_PIXEL;
        let tall = self.sprite_warp().height;
        let seed = self.fx_seed();
        // the tiles round the view
        let (cx, cy) = self.terrain.tile_of(self.cam_x, self.cam_z);
        let reach = ((self.draw_w.max(self.draw_h) * self.upp / TILE_SIZE) * 0.75).ceil() as i32 + 1;
        // only the tufts on screen: the square of tiles round the view reaches well past the screen's corners (the screen's
        // edges in clip space, widened by more than a tuft reaches from its root)
        let m = u.mvp;
        let margin = 1.5 * TUFT_W as f32 * px;
        let (edge_x, edge_y) = (1.0 + 2.0 * margin / (self.draw_w * self.upp), 1.0 + 2.0 * margin / (self.draw_h * self.upp));
        let mut v: Vec<Vert> = Vec::new();
        for ty in (cy - reach).max(0)..(cy + reach).min(self.terrain.h) {
            for tx in (cx - reach).max(0)..(cx + reach).min(self.terrain.w) {
                let (n, base) = match self.terrain.ty[self.terrain.tile_index(tx, ty)] {
                    TT_ROUGH => (3, rough),
                    TT_DEEP_ROUGH => (6, deep),
                    _ => continue,
                };
                if self.behind_land(tx, ty) > sg_core::terrain::HEIGHT_STEP {
                    continue;
                }
                let (mx, mz) = self.terrain.tile_centre(tx, ty);
                let hs = ((tx as u32) << 16 | ty as u32) ^ seed;
                for k in 0..n {
                    let (ox, oz) = (hash(hs, 1 + k) - 0.5, hash(hs, 20 + k) - 0.5);
                    let (x, z) = (mx + ox * TILE_SIZE * 0.9, mz + oz * TILE_SIZE * 0.9);
                    let c = [x, self.terrain.height_at(x, z), z];
                    let cw = m[3] * c[0] + m[7] * c[1] + m[11] * c[2] + m[15];
                    let (sx, sy) =
                        ((m[0] * c[0] + m[4] * c[1] + m[8] * c[2] + m[12]) / cw, (m[1] * c[0] + m[5] * c[1] + m[9] * c[2] + m[13]) / cw);
                    if sx.abs() > edge_x || sy.abs() > edge_y {
                        continue;
                    }
                    let size = 0.75 + 0.45 * hash(hs, 80 + k);
                    let sway = (a.wind.screen_x * 1.6 + 0.6 * (t * 2.3 + hash(hs, 40 + k) * 6.3).sin()) * a.wind.k * size;
                    let shade = 0.92 + 0.16 * hash(hs, 60 + k);
                    let tint = self.fx_sprite_tint(x, z, false).unwrap_or([1.0; 4]);
                    let b = shade * TUFT_BRIGHT;
                    let col = [base[0] * b * tint[0], base[1] * b * tint[1], base[2] * b * tint[2], fade];
                    // one of the tufts, as it is or mirrored; the root stays put and the tips lean
                    let pick = (hash(hs, 100 + k) * TUFTS as f32 * 2.0) as usize;
                    let (u0, u1) = tuft_uv(pick / 2 % TUFTS);
                    let (u0, u1) = if pick.is_multiple_of(2) { (u0, u1) } else { (u1, u0) };
                    let (hw, h, foot) = (TUFT_W as f32 * 0.5 * size, TUFT_H as f32 * size, TUFT_FOOT * size);
                    let p = |sx: f32, sy: f32, tu: f32, tv: f32| {
                        let (sx, sy) = (sx * px, sy * tall * px);
                        Vert::new(c[0] + rx * sx + ux * sy, c[1] + ry * sx + uy * sy, c[2] + rz * sx + uz * sy, tu, tv).col(col)
                    };
                    let (a0, a1) = (p(sway - hw, h - foot, u0, 0.0), p(sway + hw, h - foot, u1, 0.0));
                    let (b0, b1) = (p(-hw, -foot, u0, 1.0), p(hw, -foot, u1, 1.0));
                    v.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
                }
            }
        }
        if !v.is_empty() {
            let tufts = crate::fx::gpu(g).tufts;
            g.tris(Mode::Flat, Some(tufts), u, &v);
        }
    }
}

/// How far above its picture's lower edge a tuft's root stands (art pixels), and the brightest shade on the sheet: the
/// blades' tips are lighter than the ground they are coloured from.
const TUFT_FOOT: f32 = 2.0;
const TUFT_BRIGHT: f32 = 1.6;

/// Where tuft `i` lies across the sheet.
fn tuft_uv(i: usize) -> (f32, f32) {
    (i as f32 / TUFTS as f32, (i + 1) as f32 / TUFTS as f32)
}

/// The average colour of a picture's opaque texels (0..1).
fn mean_colour(img: &Rgba) -> Option<[f32; 3]> {
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for p in img.px.chunks_exact(4).filter(|p| p[3] > 0) {
        (0..3).for_each(|i| sum[i] += p[i] as u64);
        n += 1;
    }
    (n > 0).then(|| sum.map(|s| s as f32 / n as f32 / 255.0))
}

/// The tufts, side by side: in each six or seven curved blades fanning out of one root, dark at the foot, where they melt
/// into the ground over a soft patch of shade, and lighter towards the tips. In greys, coloured as they are drawn.
fn tuft_sheet() -> Rgba {
    let (cw, h) = (TUFT_W * TUFT_TEXELS, TUFT_H * TUFT_TEXELS);
    let w = cw * TUFTS;
    let mut px = vec![0u8; w * h * 4];
    let edge = 0.3 / TUFT_TEXELS as f32;
    for i in 0..TUFTS {
        // a blade: its root, how far its tip leans, its height, its shade and half its width at the root, in art pixels;
        // the farther ones first, lighter and taller, the nearer ones over them
        let r = |j: u32| hash(0x7475_6674 ^ i as u32, j);
        let n = 6 + (r(0) * 2.0) as u32;
        let blades: Vec<[f32; 5]> = (0..n)
            .map(|b| {
                let q = |j: u32| r(10 + b * 8 + j);
                // spread evenly over the fan, so each blade can be told from the next
                let lean = ((b as f32 + 0.3 + 0.4 * q(0)) / n as f32 - 0.5) * 2.0;
                let root = lean * 1.9 + (q(1) - 0.5) * 0.6;
                let height = (5.0 + 2.6 * q(2)) * (1.0 - 0.4 * lean.abs());
                [root, lean * 3.0, height, 0.78 + 0.34 * q(3), 0.44 + 0.14 * q(4)]
            })
            .collect();
        for y in 0..h {
            for x in 0..cw {
                // art pixels right of the root and up from it
                let fx = (x as f32 + 0.5) / TUFT_TEXELS as f32 - TUFT_W as f32 * 0.5;
                let fy = (h as f32 - y as f32 - 0.5) / TUFT_TEXELS as f32 - TUFT_FOOT;
                // the shade on the ground under it
                let d = ((fx / 4.2).powi(2) + (fy / 1.6).powi(2)).sqrt();
                let (mut grey, mut alpha) = (0.35f32, 0.30 * (1.0 - smoothstep(0.2, 1.0, d)));
                for &[root, lean, height, shade, half] in &blades {
                    let s = fy / height;
                    if !(0.0..1.0).contains(&s) {
                        continue;
                    }
                    // bending over towards the tip, and thinner; measured square to the blade
                    let slope = 2.0 * lean * s / height;
                    let off = (fx - root - lean * s * s).abs() / (1.0 + slope * slope).sqrt();
                    let wide = half * (1.0 - s * s).max(0.0) + 0.08;
                    let cover = (1.0 - smoothstep(wide - edge, wide + edge * 1.5, off)) * smoothstep(0.0, 0.1, s);
                    let g = shade * (0.44 + 0.62 * s);
                    let a = cover + alpha * (1.0 - cover);
                    if a > 0.0 {
                        grey = (g * cover + grey * alpha * (1.0 - cover)) / a;
                    }
                    alpha = a;
                }
                // clear at the cell's edges
                let e = (x.min(cw - 1 - x).min(y).min(h - 1 - y)) as f32 / TUFT_TEXELS as f32;
                let alpha = alpha * smoothstep(0.0, TUFT_GAP, e);
                let k = (y * w + i * cw + x) * 4;
                let c = ((grey / TUFT_BRIGHT).clamp(0.0, 1.0) * 255.0) as u8;
                px[k..k + 4].copy_from_slice(&[c, c, c, (alpha.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
    }
    Rgba { w: w as u32, h: h as u32, px }
}

/// The tufts as a texture with smaller versions, smooth at any size. The scaler leaves it alone: it is not pixel art.
pub(crate) fn tuft_texture(ctx: &mut dyn RenderingBackend) -> TextureId {
    let img = tuft_sheet();
    let params = TextureParams {
        kind: TextureKind::Texture2D,
        width: img.w,
        height: img.h,
        format: TextureFormat::RGBA8,
        wrap: TextureWrap::Clamp,
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        allocate_mipmaps: true,
        sample_count: 1,
    };
    let t = ctx.new_texture(TextureAccess::Static, TextureSource::Bytes(&img.px), params);
    ctx.texture_generate_mipmaps(t);
    crate::fx::plain_texture(t);
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tufts_are_soft_and_apart() {
        let img = tuft_sheet();
        let (w, h) = (img.w as usize, img.h as usize);
        assert!(w.is_power_of_two() && h.is_power_of_two());
        let cw = w / TUFTS;
        let alpha = |x: usize, y: usize| img.px[(y * w + x) * 4 + 3];
        for i in 0..TUFTS {
            let cell: Vec<u8> = (0..h).flat_map(|y| (0..cw).map(move |x| (x, y))).map(|(x, y)| alpha(i * cw + x, y)).collect();
            assert!(cell.iter().any(|&a| a > 200), "tuft {i} has blades");
            assert!(cell.iter().filter(|&&a| a > 0 && a < 200).count() > 100, "tuft {i} has soft edges");
            // nothing at its cell's edges
            assert!((0..h).all(|y| alpha(i * cw, y) == 0 && alpha(i * cw + cw - 1, y) == 0), "tuft {i} sides");
            assert!((0..cw).all(|x| alpha(i * cw + x, 0) == 0 && alpha(i * cw + x, h - 1) == 0), "tuft {i} ends");
        }
    }

    #[test]
    fn the_mean_leaves_clear_texels_out() {
        let img = Rgba { w: 3, h: 1, px: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 0] };
        assert_eq!(mean_colour(&img), Some([0.5, 0.5, 0.0]));
        assert_eq!(mean_colour(&Rgba { w: 1, h: 1, px: vec![9, 9, 9, 0] }), None);
    }
}
