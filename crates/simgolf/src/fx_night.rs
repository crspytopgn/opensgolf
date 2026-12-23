//! Enhanced graphics' evening lights (docs/ENHANCED.md, "Evening lights"), with the time of day: from sunset the windows of
//! the clubhouse and the other buildings glow warm (their own tick, *Lit windows*), lamps light up beside the buildings and along the paths with soft pools
//! of light on the ground, and on parkland and tropical courses fireflies drift over the rough and near the water at dusk.
//! The lights fade out again at dawn. Without the time of day there is no evening, and nothing here draws.
//!
//! The windows are found in the art itself: a building frame's upright darker panes with plain, lighter wall along all four
//! sides, and its bright blue or turquoise glass, make a mask, cached per frame, which is drawn warm over the building with
//! a soft halo (the bloom picks it up on the desktop). Which windows are lit, where the path lamps stand and where the
//! fireflies fly come from render-side hashes, the same each time.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::assets::Rgba;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::TILE_SIZE;
use std::collections::HashMap;

/// Transparent pixels round a window mask, room for its halo.
pub const GLOW_PAD: usize = 5;

/// The windows' glow per (sprite, frame index): the classic texture it was made from and the glow (None: no windows).
#[derive(Default)]
pub struct NightState {
    glow: HashMap<(usize, usize), (TextureId, Option<TextureId>)>,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn hash(w: &[u32]) -> u32 {
    crate::fx_light::hash_of(w)
}

/// Where a lamp at a building's `corner` (a little outside its walls, `walls` = x0, z0, x1, z1) can stand: there, or where
/// that is past the land's edge or in the water, round the corner beside one of its walls. None when neither side is `ground`.
fn lamp_by(corner: (f32, f32), walls: (f32, f32, f32, f32), ground: impl Fn(f32, f32) -> bool) -> Option<(f32, f32)> {
    let (x, z) = corner;
    let (x0, z0, x1, z1) = walls;
    let e = 0.1 * TILE_SIZE;
    [(x, z), (x.clamp(x0 + e, x1 - e), z), (x, z.clamp(z0 + e, z1 - e))].into_iter().find(|&(x, z)| ground(x, z))
}

/// The parts of a pool of light (`c` its centre, `rad` its half width) that lie on the land, as boxes x0, z0, x1, z1: the
/// whole of it, or cut along the tiles where it reaches past the edge, so no light hangs in the sky beyond.
fn pool_parts(t: &sg_core::terrain::Terrain, c: (f32, f32), rad: f32, land: impl Fn(i32, i32) -> bool) -> Vec<[f32; 4]> {
    let (x0, z0, x1, z1) = (c.0 - rad, c.1 - rad, c.0 + rad, c.1 + rad);
    let ((a0, b0), (a1, b1)) = (t.tile_of(x0, z0), t.tile_of(x1, z1));
    let tiles = || (b0..=b1).flat_map(move |b| (a0..=a1).map(move |a| (a, b)));
    if tiles().all(|(a, b)| land(a, b)) {
        return vec![[x0, z0, x1, z1]];
    }
    let h = TILE_SIZE * 0.5;
    tiles()
        .filter(|&(a, b)| land(a, b))
        .map(|(a, b)| {
            let (x, z) = t.tile_centre(a, b);
            [x0.max(x - h), z0.max(z - h), x1.min(x + h), z1.min(z + h)]
        })
        .collect()
}

/// The evening's lights at day phase `p` for `theme` (fireflies on parkland and tropical courses, more in summer when the
/// month is known).
pub fn evening(a: &mut Atmos, p: f32, theme: u8, month: Option<f32>) {
    a.night = night_at(p);
    if theme == 0 || theme == 2 {
        let dusk = if p > 0.5 { smoothstep(0.885, 0.95, p) } else { 1.0 - smoothstep(0.0, 0.015, p) };
        let summer = month.map(|m| 0.25 + 0.75 * smoothstep(3.8, 5.0, m) * (1.0 - smoothstep(9.3, 10.4, m))).unwrap_or(1.0);
        a.fireflies = dusk * summer * (1.0 - a.rain);
    }
}

/// How far into the night day phase `p` is (0 by day, 1 at night): from sunset to just after dawn.
pub fn night_at(p: f32) -> f32 {
    if p > 0.5 {
        smoothstep(0.84, 0.935, p)
    } else {
        1.0 - smoothstep(0.0, 0.06, p)
    }
}

/// A window found in a building frame: its left column's top pixel, its size, and how its top and bottom run (rows down
/// per two columns: the walls of the art run down to the right, down to the left, or straight across).
#[derive(Clone, Copy)]
struct Window {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    slope: i32,
    score: f32,
}

impl Window {
    /// Whether it is large enough for glazing bars, and not a slit or a gap between stones.
    fn large(&self) -> bool {
        self.w * self.h >= 20
    }

    /// Whether its score alone makes it a window: a small one has to be plainer.
    fn sure(&self) -> bool {
        self.score > if self.large() { 3.0 } else { 4.0 }
    }

    /// The top row of column `c` (0 is the left one; -1 and `w` are the columns beside the window).
    fn top(&self, c: i32) -> i32 {
        self.y + (c * self.slope).div_euclid(2)
    }
}

/// The least score (`window_score`) of a likely window.
const LIKELY: f32 = 2.4;

/// The windows of a building frame: upright panes of darker glass (glazing bars and all) with plain, lighter wall or frame
/// along each of their four sides. The wall has to stand out from the glass by much more than it varies itself, so the
/// joints and shadows of stonework, roof edges, battlements and railings do not pass for windows.
fn find_windows(img: &Rgba) -> Vec<Window> {
    let cols = Columns::new(img);
    let mut found: Vec<Window> = Vec::new();
    for y in 1..cols.h - 1 {
        for x in 1..cols.w - 1 {
            // the top left pane's corner: glass, with something lighter to its left
            let (Some([first, _]), Some([beside, _])) = (cols.run(x, y, 1), cols.run(x - 1, y, 1)) else { continue };
            if first >= 0.5 || beside < first + 0.05 {
                continue;
            }
            for slope in [-1, 0, 1] {
                for ww in 2..=10 {
                    for wh in 3..=12 {
                        if ww > wh + 2 || wh > 5 * ww {
                            continue;
                        }
                        let win = Window { x, y, w: ww, h: wh, slope, score: 0.0 };
                        if let Some(score) = window_score(&win, &cols) {
                            found.push(Window { score, ..win });
                        }
                    }
                }
            }
        }
    }
    // the best of those that overlap; one that is a little less plain only where a sure window of its size and wall is seen
    // too, as the windows of a building repeat
    found.sort_by(|a, b| b.score.total_cmp(&a.score).then((a.y, a.x, a.w, a.h, a.slope).cmp(&(b.y, b.x, b.w, b.h, b.slope))));
    let mut out: Vec<Window> = Vec::new();
    for f in found {
        let clear = |o: &Window| f.x > o.x + o.w || o.x > f.x + f.w || f.y > o.y + o.h || o.y > f.y + f.h;
        let alike = |o: &Window| f.large() && o.sure() && o.slope == f.slope && (o.w - f.w).abs() <= 1 && (o.h - f.h).abs() <= 1;
        if out.iter().all(clear) && (f.sure() || out.iter().any(alike)) {
            out.push(f);
        }
    }
    out
}

/// A building frame's lightness summed down its columns, so that a run of a column costs the same at any length. Clear
/// pixels, and those of a colour no wall or glass has (plants, flowers), are counted apart.
struct Columns {
    w: i32,
    h: i32,
    /// Per column, for each row and one past the last: the lightness, its square and the unfit pixels, of the rows above.
    sums: Vec<[f32; 3]>,
}

impl Columns {
    fn new(img: &Rgba) -> Columns {
        let (w, h) = (img.w as usize, img.h as usize);
        let mut sums = vec![[0.0; 3]; w * (h + 1)];
        for x in 0..w {
            let mut t = [0f32; 3];
            for y in 0..h {
                let p = &img.px[(y * w + x) * 4..(y * w + x) * 4 + 4];
                let [r, g, b, a] = [p[0], p[1], p[2], p[3]].map(|c| c as f32 / 255.0);
                let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
                if a < 0.5 || g > r.max(b) + 0.06 || (mx - mn > 0.7 * mx && mx > 0.25) {
                    t[2] += 1.0;
                } else {
                    let l = 0.299 * r + 0.587 * g + 0.114 * b;
                    t = [t[0] + l, t[1] + l * l, t[2]];
                }
                sums[x * (h + 1) + y + 1] = t;
            }
        }
        Columns { w: w as i32, h: h as i32, sums }
    }

    /// The lightness and its square summed over `len` pixels down from (x, y); None when one of them is unfit or outside.
    fn run(&self, x: i32, y: i32, len: i32) -> Option<[f32; 2]> {
        if x < 0 || y < 0 || x >= self.w || y + len > self.h {
            return None;
        }
        let k = (x * (self.h + 1) + y) as usize;
        let (a, b) = (self.sums[k], self.sums[k + len as usize]);
        (b[2] - a[2] < 0.5).then_some([b[0] - a[0], b[1] - a[1]])
    }
}

/// How well a place in a building frame passes for a window (None: it does not).
fn window_score(win: &Window, cols: &Columns) -> Option<f32> {
    let (ww, wh) = (win.w, win.h);
    // the four sides, each its lightness and its square summed
    let left = cols.run(win.x - 1, win.top(-1), wh)?;
    let right = cols.run(win.x + ww, win.top(ww), wh)?;
    let (mut above, mut below, mut inside) = ([0.0; 2], [0.0; 2], 0.0);
    for c in 0..ww {
        let (x, y) = (win.x + c, win.top(c));
        inside += cols.run(x, y, wh)?[0];
        let (a, b) = (cols.run(x, y - 1, 1)?, cols.run(x, y + wh, 1)?);
        above = [above[0] + a[0], above[1] + a[1]];
        below = [below[0] + b[0], below[1] + b[1]];
    }
    let inside = inside / (ww * wh) as f32;
    let least = (left[0].min(right[0]) / wh as f32).min(above[0].min(below[0]) / ww as f32);
    let contrast = least - inside;
    // (a dark wall is as often a roof, with a vent or a chimney's top in it)
    if inside >= 0.5 || contrast <= 0.08 || least < 0.34 {
        return None;
    }
    // a small one has no glazing bars: glass all over
    let glass = |k: i32| cols.run(win.x + k % ww, win.top(k % ww) + k / ww, 1).is_some_and(|[l, _]| l < inside + 0.5 * contrast);
    if !win.large() && !(0..ww * wh).all(glass) {
        return None;
    }
    // how much the sides vary, all together
    let n = 2.0 * (ww + wh) as f32;
    let sum = |k: usize| (left[k] + right[k] + above[k] + below[k]) / n;
    let spread = (sum(1) - sum(0) * sum(0)).max(0.0).sqrt();
    let score = contrast / (spread + 0.03) * ((ww * wh) as f32).powf(0.25);
    (score > LIKELY).then_some(score)
}

/// The pixels of a building frame's bright blue panes: the original's turquoise stained glass and the free set's windows,
/// small solid patches (a blue roof's lighter tiles are single dots or larger).
fn blue_panes(img: &Rgba) -> Vec<Vec<usize>> {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut blue: Vec<bool> = img.px.chunks_exact(4).map(|p| p[3] >= 128 && p[2] > 140 && p[1] > 127 && p[0] < 115).collect();
    let mut out = Vec::new();
    for start in 0..w * h {
        if !std::mem::take(&mut blue[start]) {
            continue;
        }
        let mut pts = vec![start];
        let mut i = 0;
        while i < pts.len() {
            let k = pts[i];
            i += 1;
            let (x, y) = (k % w, k / w);
            for (near, n) in [(x > 0, k.wrapping_sub(1)), (x + 1 < w, k + 1), (y > 0, k.wrapping_sub(w)), (y + 1 < h, k + w)] {
                if near && std::mem::take(&mut blue[n]) {
                    pts.push(n);
                }
            }
        }
        let span = |v: &dyn Fn(usize) -> usize| pts.iter().map(|&k| v(k)).fold((usize::MAX, 0), |(a, b), c| (a.min(c), b.max(c)));
        let ((x0, x1), (y0, y1)) = (span(&|k| k % w), span(&|k| k / w));
        let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
        if pts.len() >= 4 && pw <= 17 && ph <= 17 && pts.len() * 5 >= pw * ph * 2 {
            out.push(pts);
        }
    }
    out
}

/// The windows of a building frame as a warm glow (padded by GLOW_PAD), or None when it has none. `salt` picks which
/// windows are lit (about four in five).
pub fn window_glow(img: &Rgba, salt: u32) -> Option<Rgba> {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut core = vec![0f32; w * h];
    let mut any = false;
    for win in find_windows(img) {
        let (x0, y0) = (win.x as u32, win.y as u32);
        if unit(hash(&[salt, x0, y0])) >= 0.82 {
            continue;
        }
        // a warmer or a paler light per window
        let v = 0.8 + 0.2 * unit(hash(&[salt, y0, x0, 1]));
        let px = || (0..win.w).flat_map(|c| (0..win.h).map(move |r| (win.top(c) + r) as usize * w + (win.x + c) as usize));
        let lum = |k: usize| 0.299 * img.px[k * 4] as f32 + 0.587 * img.px[k * 4 + 1] as f32 + 0.114 * img.px[k * 4 + 2] as f32;
        // the glazing bars, lighter than the glass by day, stay a little darker than it
        let mean = px().map(lum).sum::<f32>() / (win.w * win.h) as f32;
        for k in px() {
            core[k] = if lum(k) > mean + 15.0 { 0.65 * v } else { v };
        }
        any = true;
    }
    for pts in blue_panes(img) {
        let (x0, y0) = ((pts[0] % w) as u32, (pts[0] / w) as u32);
        if unit(hash(&[salt, x0, y0])) < 0.82 {
            let v = 0.8 + 0.2 * unit(hash(&[salt, y0, x0, 1]));
            pts.iter().for_each(|&k| core[k] = v);
            any = true;
        }
    }
    if !any {
        return None;
    }
    let (pw, ph) = (w + 2 * GLOW_PAD, h + 2 * GLOW_PAD);
    let mut a = vec![0f32; pw * ph];
    for y in 0..h {
        for x in 0..w {
            a[(y + GLOW_PAD) * pw + x + GLOW_PAD] = core[y * w + x];
        }
    }
    // the halo: the panes blurred (two box passes each way, radius 2)
    let mut halo = a.clone();
    let mut tmp = vec![0f32; pw * ph];
    for _ in 0..2 {
        for y in 0..ph {
            for x in 0..pw {
                let (lo, hi) = (x.saturating_sub(2), (x + 2).min(pw - 1));
                tmp[y * pw + x] = (lo..=hi).map(|xx| halo[y * pw + xx]).sum::<f32>() / 5.0;
            }
        }
        for y in 0..ph {
            for x in 0..pw {
                let (lo, hi) = (y.saturating_sub(2), (y + 2).min(ph - 1));
                halo[y * pw + x] = (lo..=hi).map(|yy| tmp[yy * pw + x]).sum::<f32>() / 5.0;
            }
        }
    }
    let mut out = Rgba::new(pw as u32, ph as u32);
    for k in 0..pw * ph {
        let c = a[k];
        let h = (halo[k] * 1.6).min(0.55);
        let al = c.max(h);
        if al <= 0.0 {
            continue;
        }
        // the panes a pale warm yellow, the halo deeper orange
        let m = if al > 0.0 { c / al } else { 0.0 };
        let col = [255.0, 186.0 + 46.0 * m, 96.0 + 70.0 * m];
        let p = &mut out.px[k * 4..k * 4 + 4];
        p[0] = col[0] as u8;
        p[1] = col[1] as u8;
        p[2] = col[2] as u8;
        p[3] = (al.min(1.0) * 255.0).round() as u8;
    }
    Some(out)
}

impl App {
    /// The glow of a building frame's lit windows, cached (None when it has none, or it is not a building). The texture is
    /// padded by GLOW_PAD pixels each way.
    pub(crate) fn fx_window_glow(&mut self, g: &mut Gfx, si: usize, frame_index: usize, classic: TextureId) -> Option<TextureId> {
        if self.fx.atmos.night <= 0.0 || crate::hd::active() || self.pack_hires(si) || self.fx_kind(si) != crate::fx_nature::Kind::Building
        {
            return None;
        }
        if let Some(&(src, t)) = self.fx.night.glow.get(&(si, frame_index)) {
            if src == classic {
                return t;
            }
            if let Some(t) = t {
                g.ctx.delete_texture(t);
            }
        }
        let img = window_glow(&self.sprites[si].s.frame(frame_index), si as u32 * 7919 + frame_index as u32);
        let t = img.map(|i| {
            let t = g.texture(&i, false);
            crate::fx::plain_texture(t);
            t
        });
        self.fx.night.glow.insert((si, frame_index), (classic, t));
        t
    }

    /// Whether a tile is part of the course's land: on the map and not past the property.
    fn fx_on_land(&self, a: i32, b: i32) -> bool {
        self.terrain.inside(a, b) && self.terrain.type_at(a, b) != sg_core::land::T_OUT as i32
    }

    /// Where the lamps stand (world x, z): at the two outer corners (on the screen) of each building and the clubhouse, and
    /// every few tiles along the paths.
    fn fx_lamp_spots(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        let t = &self.terrain;
        let m = self.mv;
        if let Some(l) = &self.land {
            for o in l.objects.iter().filter(|o| o.kind >= 6) {
                let s = l.footprint_size(o) as f32;
                let (x0, z0) = t.tile_centre(o.a, o.b);
                let (x0, z0) = (x0 - TILE_SIZE * 0.5, z0 - TILE_SIZE * 0.5);
                let e = 0.3 * TILE_SIZE;
                let corners = [
                    (x0 - e, z0 - e),
                    (x0 + s * TILE_SIZE + e, z0 - e),
                    (x0 - e, z0 + s * TILE_SIZE + e),
                    (x0 + s * TILE_SIZE + e, z0 + s * TILE_SIZE + e),
                ];
                let sx = |c: &(f32, f32)| m[0] * c.0 + m[8] * c.1;
                let left = corners.iter().min_by(|a, b| sx(a).total_cmp(&sx(b)));
                let right = corners.iter().max_by(|a, b| sx(a).total_cmp(&sx(b)));
                let (x1, z1) = (x0 + s * TILE_SIZE, z0 + s * TILE_SIZE);
                let dry = |x: f32, z: f32| {
                    let (a, b) = t.tile_of(x, z);
                    self.fx_on_land(a, b) && !matches!(t.type_at(a, b), 17..=19)
                };
                out.extend(left.into_iter().chain(right).filter_map(|&c| lamp_by(c, (x0, z0, x1, z1), dry)));
            }
        }
        let seed = self.fx_seed();
        let mut last: HashMap<(i32, i32), ()> = HashMap::new();
        for y in 0..t.h {
            for x in 0..t.w {
                if t.path_at(x, y) == 0 || unit(hash(&[seed, x as u32, y as u32, 0x6c61])) > 0.3 {
                    continue;
                }
                if (-2..=2).any(|dy| (-2..=2).any(|dx| last.contains_key(&(x + dx, y + dy)))) {
                    continue;
                }
                last.insert((x, y), ());
                let (cx, cz) = t.tile_centre(x, y);
                let a = unit(hash(&[seed, x as u32, y as u32, 0x6c62])) * std::f32::consts::TAU;
                out.push((cx + a.cos() * 0.38 * TILE_SIZE, cz + a.sin() * 0.38 * TILE_SIZE));
            }
        }
        out
    }

    /// The lamps' soft pools of light on the ground and the windows' light spilling round the buildings: called after the
    /// ground and the cast shadows, before the sprites.
    pub(crate) fn fx_light_pools(&mut self, g: &mut Gfx, u: &Uniforms) {
        let k = self.fx.atmos.night;
        if k <= 0.0 {
            return;
        }
        let s = crate::fx::settings();
        let dot = crate::fx::gpu(g).dot;
        let mut v: Vec<Vert> = Vec::new();
        let beyond = self.beyond.mesh.is_some();
        let pool = |v: &mut Vec<Vert>, x: f32, z: f32, y: f32, rad: f32, a: f32| {
            let c = [1.0, 0.78, 0.45, a];
            let p = |px: f32, pz: f32| Vert::new(px, y, pz, (px - x + rad) / (2.0 * rad), (pz - z + rad) / (2.0 * rad)).col(c);
            // the land drawn past the property (beyond.rs) takes the light too
            for [x0, z0, x1, z1] in pool_parts(&self.terrain, (x, z), rad, |a, b| beyond || self.fx_on_land(a, b)) {
                v.extend_from_slice(&[p(x0, z0), p(x1, z0), p(x1, z1), p(x0, z0), p(x1, z1), p(x0, z1)]);
            }
        };
        let lamps = if s.evening_lights { self.fx_lamp_spots() } else { Vec::new() };
        for (x, z) in lamps {
            let y = self.terrain.height_at(x, z) + 0.5;
            pool(&mut v, x, z, y, 1.2 * TILE_SIZE, 0.42 * k);
            pool(&mut v, x, z, y, 0.45 * TILE_SIZE, 0.22 * k);
        }
        // the Path styles and lamps extra's lamp posts (paths_lamps.rs): a wider, warmer pool each, in this same pass
        for (x, z) in self.lamp_spots() {
            let y = self.terrain.height_at(x, z) + 0.5;
            pool(&mut v, x, z, y, 1.6 * TILE_SIZE, 0.5 * k);
            pool(&mut v, x, z, y, 0.6 * TILE_SIZE, 0.28 * k);
        }
        // the windows' light spilling round the buildings (with the lit windows)
        if let Some(l) = self.land.as_ref().filter(|_| s.window_lights) {
            for o in l.objects.iter().filter(|o| o.kind >= 6) {
                let s = l.footprint_size(o) as f32;
                let (x0, z0) = self.terrain.tile_centre(o.a, o.b);
                let (x, z) = (x0 + (s - 1.0) * 0.5 * TILE_SIZE, z0 + (s - 1.0) * 0.5 * TILE_SIZE);
                let y = self.terrain.height_at(x, z) + 0.5;
                pool(&mut v, x, z, y, (s * 0.5 + 1.3) * TILE_SIZE, 0.24 * k);
            }
        }
        g.tris(Mode::Flat, Some(dot), u, &v);
        g.flush();
    }

    /// The lamps themselves, as (depth key, triangles) to be drawn in the sprites' order: a slim dark post and a bright
    /// head with a halo, in the sprites' pixels, so they keep their size beside the trees and buildings at every zoom. `px`
    /// is world units per 800 x 600 pixel: far out the post stays wide enough to be seen.
    pub(crate) fn fx_lamp_quads(&self, px: f32) -> Vec<(f32, Vec<Vert>)> {
        let k = self.fx.atmos.night;
        if k <= 0.0 || !crate::fx::settings().evening_lights {
            return Vec::new();
        }
        let m = self.mv;
        let (rx, ry, rz) = (m[0], m[4], m[8]);
        let (ux, uy, uz) = (m[1], m[5], m[9]);
        let s = SPRITE_UNITS_PER_PIXEL;
        let mut out = Vec::new();
        for (x, z) in self.fx_lamp_spots() {
            let y = self.terrain.height_at(x, z);
            let key = m[2] * x + m[6] * y + m[10] * z;
            let at = |cx: f32, cy: f32, tu: f32, tv: f32, c: [f32; 4]| {
                let (cx, cy) = (cx * s, cy * s);
                Vert::new(x + rx * cx + ux * cy, y + ry * cx + uy * cy, z + rz * cx + uz * cy, tu, tv).col(c)
            };
            let post = [0.16, 0.15, 0.17, k];
            let (w, hgt) = (0.7f32.max(0.35 * px / s), 15.0);
            let mut v = vec![
                at(-w, hgt, 0.5, 0.5, post),
                at(w, hgt, 0.5, 0.5, post),
                at(w, 0.0, 0.5, 0.5, post),
                at(-w, hgt, 0.5, 0.5, post),
                at(w, 0.0, 0.5, 0.5, post),
                at(-w, 0.0, 0.5, 0.5, post),
            ];
            let mut blob = |r: f32, c: [f32; 4]| {
                let (a, b, cc, d) = (
                    at(-r, hgt + 1.0 + r, 0.0, 0.0, c),
                    at(r, hgt + 1.0 + r, 1.0, 0.0, c),
                    at(r, hgt + 1.0 - r, 1.0, 1.0, c),
                    at(-r, hgt + 1.0 - r, 0.0, 1.0, c),
                );
                v.extend_from_slice(&[a, b, cc, a, cc, d]);
            };
            blob(9.0, [1.0, 0.75, 0.40, 0.40 * k]);
            blob(2.6, [1.0, 0.95, 0.80, k]);
            out.push((key, v));
        }
        out
    }

    /// Fireflies: small green-gold lights drifting and blinking over the rough, the woods and near the water, a few per
    /// tile where they live (drawn over the course; `k` how many are out).
    pub(crate) fn fx_fireflies_draw(&mut self, g: &mut Gfx, k: f32) {
        let t = &self.terrain;
        let (w, h) = (self.draw_w, self.draw_h);
        let m = self.mv;
        let upp = self.upp.max(1e-6);
        let vscale = crate::ui::view_scale(w, h);
        let seed = self.fx_seed();
        let time = self.fx.time;
        // their height over the ground and their size go with the course; far out a spark stays about a pixel wide
        let art = self.art_scale();
        let tw = t.w.max(0) as usize;
        let mut v: Vec<Vert> = Vec::new();
        let (sx, sy) = (2.0 / w, 2.0 / h);
        for y in 0..t.h {
            for x in 0..t.w {
                let ty = t.type_at(x, y);
                let near_water = self.fx.water_near.get(y as usize * tw + x as usize).copied().flatten().is_some();
                let home = matches!(ty, 4 | 5 | 11 | 13..=16 | 18 | 19) || (near_water && ty != 17 && ty != 20);
                if !home {
                    continue;
                }
                let h0 = hash(&[seed, x as u32, y as u32, 0x6666]);
                let n = if unit(h0) < 0.16 * k { 1 + (h0 & 1) } else { 0 };
                let (cx, cz) = t.tile_centre(x, y);
                for i in 0..n {
                    let r = |j: u32| unit(hash(&[h0, i, j]));
                    let (f1, f2) = (0.18 + 0.2 * r(1), 0.15 + 0.2 * r(2));
                    let wx = cx + ((time * f1 + r(3) * 6.3).sin() * 0.45 + (time * f2 * 2.3 + r(4) * 6.3).sin() * 0.15) * TILE_SIZE;
                    let wz = cz + ((time * f2 + r(5) * 6.3).cos() * 0.45 + (time * f1 * 1.7 + r(6) * 6.3).cos() * 0.15) * TILE_SIZE;
                    let gy = t.height_at(wx, wz);
                    let ex = m[0] * wx + m[4] * gy + m[8] * wz + m[12];
                    let ey = m[1] * wx + m[5] * gy + m[9] * wz + m[13];
                    let lift = (8.0 + 10.0 * r(7) + 3.0 * (time * 0.7 + r(8) * 6.3).sin()) * art * vscale;
                    let (px, py) = (ex / upp + w * 0.5, h * 0.5 - ey / upp - lift);
                    if px < -20.0 || py < -20.0 || px > w + 20.0 || py > h + 20.0 {
                        continue;
                    }
                    // a slow glow up and down, dark most of the time
                    let blink = smoothstep(0.35, 1.0, (time * (0.7 + 0.6 * r(9)) + r(10) * 6.3).sin());
                    if blink <= 0.01 {
                        continue;
                    }
                    let mut put = |rad: f32, c: [f32; 4]| {
                        let p =
                            |dx: f32, dy: f32, tu: f32, tv: f32| Vert::new((px + dx) * sx - 1.0, 1.0 - (py + dy) * sy, 0.0, tu, tv).col(c);
                        v.extend_from_slice(&[
                            p(-rad, -rad, 0.0, 0.0),
                            p(rad, -rad, 1.0, 0.0),
                            p(rad, rad, 1.0, 1.0),
                            p(-rad, -rad, 0.0, 0.0),
                            p(rad, rad, 1.0, 1.0),
                            p(-rad, rad, 0.0, 1.0),
                        ]);
                    };
                    put((6.5 * art).max(2.0) * vscale, [0.70, 1.0, 0.30, 0.45 * blink * k]);
                    put((1.6 * art).max(0.8) * vscale, [0.95, 1.0, 0.65, blink * k]);
                }
            }
        }
        if v.is_empty() {
            return;
        }
        let dot = crate::fx::gpu(g).dot;
        let u = Uniforms::flat(&crate::gfx::Mat4::identity(), &crate::gfx::Mat4::identity());
        g.tris(Mode::Flat, Some(dot), &u, &v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_keep_to_the_land() {
        let walls = (0.0, 0.0, 2.0 * TILE_SIZE, 2.0 * TILE_SIZE);
        let e = 0.3 * TILE_SIZE;
        let c = (-e, -e);
        assert_eq!(lamp_by(c, walls, |_, _| true), Some(c), "open ground: at the corner");
        // the map's edge along the building's left wall: along its back wall instead
        let (x, z) = lamp_by(c, walls, |x, _| x >= 0.0).expect("a place");
        assert!(x > 0.0 && z == -e);
        let (x, z) = lamp_by(c, walls, |_, z| z >= 0.0).expect("a place");
        assert!(z > 0.0 && x == -e);
        assert_eq!(lamp_by(c, walls, |x, z| x >= 0.0 && z >= 0.0), None, "in the map's corner: none");
    }

    #[test]
    fn a_framed_pane_glows() {
        // a light wall with a dark 3 x 4 pane in it
        let mut img = Rgba::new(10, 10);
        for (k, p) in img.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (k % 10, k / 10);
            let pane = (4..7).contains(&x) && (3..7).contains(&y);
            p.copy_from_slice(&if pane { [30, 34, 44, 255] } else { [230, 215, 170, 255] });
        }
        // some salt lights it (four windows in five are lit)
        let lit = (0..20).filter_map(|s| window_glow(&img, s)).next().expect("a lit window");
        let a = |x: usize, y: usize| lit.px[((y + GLOW_PAD) * lit.w as usize + x + GLOW_PAD) * 4 + 3];
        assert!(a(4, 3) > 180 && a(6, 6) > 180);
        assert!(a(0, 0) < 40);
        assert_eq!(lit.px[3], 0);
        // a plain wall has no windows
        let mut wall = Rgba::new(6, 6);
        for p in wall.px.chunks_exact_mut(4) {
            p.copy_from_slice(&[230, 215, 170, 255]);
        }
        assert!(window_glow(&wall, 1).is_none());
    }

    #[test]
    fn stonework_and_railings_do_not_glow() {
        // rough stone: blocks of many shades with dark joints a pixel or two long among them
        let mut stone = Rgba::new(60, 60);
        for (k, p) in stone.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((k % 60) as u32, (k / 60) as u32);
            let v = if (x * 3 + y * 5) % 17 < 2 { 45 } else { 120 + hash(&[x, y]) % 80 } as u8;
            p.copy_from_slice(&[v, v, v - 5, 255]);
        }
        // white posts with dark gaps, open at the bottom
        let mut rail = Rgba::new(40, 12);
        for (k, p) in rail.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (k % 40, k / 40);
            p.copy_from_slice(&if y < 3 || x.is_multiple_of(4) { [235, 235, 230, 255] } else { [35, 38, 45, 255] });
        }
        for salt in 0..20 {
            assert!(window_glow(&stone, salt).is_none());
            assert!(window_glow(&rail, salt).is_none());
        }
    }
}
