//! Enhanced graphics' Sunlit trees, buildings and people (docs/ENHANCED.md; the port's own): the pictures of trees and buildings are
//! drawn lit from the left, whatever the hour. Here each picture is read once for the way its parts face (left, right or
//! at the viewer), and with the time of day its light is moved: the side turned to the sun brightens and warms, the
//! side turned away dims and cools, following the same sun as the cast shadows. At midday the picture is the art's own.
//! Golfers, staff and animals take the same light in fx_figure.rs.
use crate::app::App;
use crate::fx_nature::Kind;
use crate::gfx::Gfx;
use miniquad::TextureId;
use sg_core::assets::Rgba;
use std::collections::HashMap;
use std::rc::Rc;

/// Which way a pixel's surface faces along the ground: to the screen's right (-1 left .. 1 right) and at the viewer (0..1).
pub type Facing = [f32; 2];

/// Where the art's own light comes from along the ground (right, at the viewer): opposite its painted shadows
/// (fx_light.rs ART_SHADOW_UP_DEG).
pub const ART_SUN: [f32; 2] = [-0.643, 0.766];
/// How much of the light from the front or behind counts: less than from the sides, so a sun behind a tree does not turn
/// it into a dark cut-out.
const FRONT: f32 = 0.2;
/// How much brighter than the art the sunny side gets at most, as a share.
const MOST_LIGHT: f32 = 0.35;

pub fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    // three box blurs, near enough a Gaussian
    let mut a = v.to_vec();
    let mut b = vec![0.0; a.len()];
    let line = |src: &[f32], dst: &mut [f32], n: usize, at: &dyn Fn(usize) -> usize| {
        let k = 1.0 / (2 * r + 1) as f32;
        let mut sum: f32 = (0..=r.min(n - 1)).map(|i| src[at(i)]).sum();
        for i in 0..n {
            dst[at(i)] = sum * k;
            if i + r + 1 < n {
                sum += src[at(i + r + 1)];
            }
            if i >= r {
                sum -= src[at(i - r)];
            }
        }
    };
    for _ in 0..3 {
        for y in 0..h {
            line(&a, &mut b, w, &|i| y * w + i);
        }
        for x in 0..w {
            line(&b, &mut a, h, &|i| i * w + x);
        }
    }
    a
}

struct Pic {
    w: usize,
    h: usize,
    solid: Vec<bool>,
    rgb: Vec<[f32; 3]>,
    lum: Vec<f32>,
}

impl Pic {
    fn of(img: &Rgba) -> Pic {
        let px = |c: &[u8]| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0];
        let rgb: Vec<[f32; 3]> = img.px.chunks_exact(4).map(px).collect();
        Pic {
            w: img.w as usize,
            h: img.h as usize,
            solid: img.px.chunks_exact(4).map(|c| c[3] >= 128).collect(),
            lum: rgb.iter().map(|c| c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15).collect(),
            rgb,
        }
    }

    /// The brightness against that around it within `r` pixels, in shares of how much it varies there (-1..1).
    fn relief(&self, r: usize) -> Vec<f32> {
        let s: Vec<f32> = self.solid.iter().map(|&s| s as u8 as f32).collect();
        let v: Vec<f32> = self.lum.iter().zip(&s).map(|(l, s)| l * s).collect();
        let v2: Vec<f32> = self.lum.iter().zip(&s).map(|(l, s)| l * l * s).collect();
        let (s, v, v2) = (blur(&s, self.w, self.h, r), blur(&v, self.w, self.h, r), blur(&v2, self.w, self.h, r));
        (0..self.lum.len())
            .map(|i| {
                if !self.solid[i] {
                    return 0.0;
                }
                let n = s[i].max(1e-3);
                let (m, m2) = (v[i] / n, v2[i] / n);
                ((self.lum[i] - m) / ((m2 - m * m).max(0.0).sqrt() + 0.04) * 0.6).clamp(-1.0, 1.0)
            })
            .collect()
    }
}

/// A round thing (a tree, a bush): it faces outwards from its middle, its clumps by their own outline and shading.
pub fn round(img: &Rgba) -> Vec<Facing> {
    let p = Pic::of(img);
    let (w, h) = (p.w, p.h);
    let (mut n, mut mx, mut mxx) = (0f32, 0f32, 0f32);
    for i in (0..w * h).filter(|&i| p.solid[i]) {
        let x = (i % w) as f32;
        n += 1.0;
        mx += x;
        mxx += x * x;
    }
    if n < 1.0 {
        return vec![[0.0, 1.0]; w * h];
    }
    mx /= n;
    let half = ((mxx / n - mx * mx).max(0.0).sqrt() * 1.9).max(2.0);
    let r = ((half * 0.22) as usize).max(1);
    let cover = blur(&p.solid.iter().map(|&s| s as u8 as f32).collect::<Vec<_>>(), w, h, r);
    let relief = p.relief(r + 1);
    (0..w * h)
        .map(|i| {
            if !p.solid[i] {
                return [0.0, 1.0];
            }
            let (x, y) = (i % w, i / w);
            let at = |x: isize| if x < 0 || x >= w as isize { 0.0 } else { cover[y * w + x as usize] };
            let edge = (at(x as isize - 1) - at(x as isize + 1)) * r as f32 * 1.6;
            let big = ((x as f32 - mx) / half).clamp(-1.0, 1.0);
            // (what the art lights faces left)
            let q = (0.85 * big + 0.15 * edge - 0.3 * relief[i]).clamp(-1.0, 1.0);
            [q, (1.0 - q * q).sqrt()]
        })
        .collect()
}

/// Something with flat walls and roofs: the level lines of a face (its eaves, sills and courses) run down to the right of the
/// picture on one turned left and up to the right on one turned right, and the art paints the first light and the second dark.
/// Both are read, then spread within each face, stopping where its colour does.
pub fn flat(img: &Rgba) -> Vec<Facing> {
    let p = Pic::of(img);
    let (w, h) = (p.w, p.h);
    let len = w * h;
    let (mut num, mut den) = (vec![0f32; len], vec![0f32; len]);
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let i = y * w + x;
            if ![i, i - 1, i + 1, i - w, i + w, i - w - 1, i - w + 1, i + w - 1, i + w + 1].iter().all(|&j| p.solid[j]) {
                continue;
            }
            let l = |dx: isize, dy: isize| p.lum[(i as isize + dx + dy * w as isize) as usize];
            let gx = l(1, -1) + 2.0 * l(1, 0) + l(1, 1) - l(-1, -1) - 2.0 * l(-1, 0) - l(-1, 1);
            let gy = l(-1, 1) + 2.0 * l(0, 1) + l(1, 1) - l(-1, -1) - 2.0 * l(0, -1) - l(1, -1);
            let m = gx.hypot(gy);
            if m < 0.06 || gy.abs() < 0.75 * gx.abs() {
                continue;
            }
            // the slope of the line here, down to the right positive
            let s = -gx / gy;
            let side = -(s / 0.45).clamp(-1.0, 1.0);
            let k = m.min(0.8);
            num[i] = side * k;
            den[i] = k;
        }
    }
    let relief = p.relief(9);
    for i in 0..len {
        if p.solid[i] {
            // bluish greys are the art's shade, warm whites its sun
            let c = p.rgb[i];
            let warm = ((c[0] - c[2]) / (p.lum[i] + 0.1) - 0.02).clamp(-0.3, 0.3);
            let pale = (1.0 - (c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])) / (p.lum[i] + 0.1) * 2.0).clamp(0.0, 1.0);
            let s = -(relief[i] * 0.8 + warm * 2.0 * pale).clamp(-1.0, 1.0);
            num[i] += s * 0.16;
            den[i] += 0.16;
        }
    }
    // spread within a face: neighbours of its colour count, further apart each time
    for step in [1isize, 2, 3, 5, 2, 1] {
        let (a, b) = (num.clone(), den.clone());
        for y in 0..h as isize {
            for x in 0..w as isize {
                let i = (y * w as isize + x) as usize;
                if !p.solid[i] {
                    continue;
                }
                let c = p.rgb[i];
                let (mut n, mut d) = (a[i], b[i]);
                for dy in -2..=2isize {
                    for dx in -2..=2isize {
                        let (u, v) = (x + dx * step, y + dy * step);
                        if (dx, dy) == (0, 0) || u < 0 || v < 0 || u >= w as isize || v >= h as isize {
                            continue;
                        }
                        let j = (v * w as isize + u) as usize;
                        if !p.solid[j] {
                            continue;
                        }
                        let e = p.rgb[j];
                        let dd = (c[0] - e[0]).powi(2) + (c[1] - e[1]).powi(2) + (c[2] - e[2]).powi(2);
                        let k = 1.0 / (1.0 + dd * 90.0).powi(2) / (1.0 + 0.3 * (dx * dx + dy * dy) as f32);
                        n += a[j] * k;
                        d += b[j] * k;
                    }
                }
                num[i] = n / 6.0;
                den[i] = d / 6.0;
            }
        }
    }
    let side: Vec<f32> = (0..len).map(|i| if den[i] > 1e-6 { (num[i] / den[i] * 2.4).clamp(-1.0, 1.0) } else { 0.0 }).collect();
    let mut near = Vec::with_capacity(49);
    (0..len)
        .map(|i| {
            if !p.solid[i] {
                return [0.0, 1.0];
            }
            // the middle value round about: a pane or a baluster faces as its wall does, and the walls' corners stay sharp
            let (x, y) = (i % w, i / w);
            near.clear();
            for v in y.saturating_sub(3)..(y + 4).min(h) {
                let row = v * w;
                near.extend((x.saturating_sub(3)..(x + 4).min(w)).filter(|u| p.solid[row + u]).map(|u| side[row + u]));
            }
            let mid = near.len() / 2;
            let s = *near.select_nth_unstable_by(mid, f32::total_cmp).1;
            // (the bushes and flowers round a building are small round things: they turn less)
            let c = p.rgb[i];
            let leaf = c[1] > c[0] * 1.02 && c[1] > c[2] * 1.25;
            let s = s * if leaf { 0.35 } else { 0.85 };
            [s, (1.0 - s * s).sqrt()]
        })
        .collect()
}

/// A moment's light on the pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Where the sun stands along the ground on the screen (right, at the viewer; a unit vector) times its strength.
    pub now: [f32; 2],
    /// Its strength (0 none, at night or in heavy rain .. 1) and its gold (0 midday .. 1 sunset).
    pub sun: f32,
    pub gold: f32,
}

/// A change of light smaller than this leaves a picture as it was made.
const STEP: f32 = 0.035;
/// Pixels made again in one frame at most as the sun moves on (the others keep their last light for some frames: the whole
/// view takes less than half a second, in which the light has hardly moved).
const PIXELS_PER_FRAME: usize = 12_000;
/// Pixels made in one frame after which a building not seen before waits for the next.
const FIRST_READ: usize = 40_000;
/// Pictures kept at most.
const MOST: usize = 3000;

impl Light {
    /// How far the light has moved between two moments.
    fn from(&self, o: &Light) -> f32 {
        let d = |a: f32, b: f32| (a - b).abs();
        (d(self.now[0], o.now[0]) + d(self.now[1], o.now[1]) * FRONT).max(d(self.sun, o.sun)).max(d(self.gold, o.gold) * 0.5)
    }

    /// Whether it is the art's own light, near enough.
    fn is_the_arts(&self) -> bool {
        let s = self.sun;
        self.from(&Light { now: [ART_SUN[0] * s, ART_SUN[1] * s], sun: s, gold: 0.0 }) < 0.02
    }
}

/// What the light `l` changes on a surface facing `n` that the art painted lit from `art`: how much brighter it is, the tint of
/// that light and what it adds; `hard` is the contrast between the sunny side and the other.
pub fn change(n: Facing, l: Light, art: [f32; 2], hard: f32) -> (f32, [f32; 3], [f32; 3]) {
    let lit = n[0] * l.now[0] + FRONT * n[1] * l.now[1];
    let was = (n[0] * art[0] + FRONT * n[1] * art[1]) * l.sun;
    let d = (lit - was) * hard;
    // (the brightening levels off: the outline, turned to the sun the most, must not end up as a glowing rim)
    let k = if d > 0.0 { 1.0 + MOST_LIGHT * (1.0 - (-1.15 * d / MOST_LIGHT).exp()) } else { 1.0 / (1.0 - 0.5 * d) };
    // the sunny side's gold and the other's blue, from the sky
    let g = l.gold * lit.clamp(-1.0, 1.0) * (0.4 + 0.6 * hard);
    if g > 0.0 {
        (k, [1.0 + 0.22 * g, 1.0 + 0.05 * g, 1.0 - 0.28 * g], [0.03 * g, 0.015 * g, 0.0])
    } else {
        (k, [1.0 + 0.16 * g, 1.0 + 0.07 * g, 1.0 - 0.16 * g], [0.0; 3])
    }
}

/// The picture with its light moved from the art's to `l`, `hard` the contrast between the sunny side and the other.
pub fn relight(img: &Rgba, facing: &[Facing], l: Light, hard: f32) -> Rgba {
    let mut out = img.clone();
    for (c, n) in out.px.chunks_exact_mut(4).zip(facing) {
        if c[3] == 0 {
            continue;
        }
        let (k, t, add) = change(*n, l, ART_SUN, hard);
        for i in 0..3 {
            let v = c[i] as f32 / 255.0;
            let new = v * k * t[i] + add[i];
            // brightened past the near-white, it eases off instead of clipping
            let new = if new > v.max(0.8) { v.max(0.8) + (1.0 - v.max(0.8)) * (1.0 - (-(new - v.max(0.8)) / 0.25).exp()) } else { new };
            c[i] = (new.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    out
}

/// Which way each pixel of a picture `scale` times the size of the classic one faces. The thin edge the classic picture has
/// no pixel for faces as what it belongs to.
fn finer(facing: &[Facing], w: usize, scale: usize) -> Vec<Facing> {
    const NOTHING: Facing = [0.0, 1.0];
    let h = facing.len() / w.max(1);
    let near = |i: usize| {
        let (x, y) = (i % w, i / w);
        let around = [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)];
        around.into_iter().flatten().map(|j| facing[j]).find(|&f| f != NOTHING).unwrap_or(NOTHING)
    };
    let filled: Vec<Facing> = facing.iter().enumerate().map(|(i, &f)| if f == NOTHING { near(i) } else { f }).collect();
    (0..h * scale).flat_map(|y| filled[y / scale * w..][..w].iter().flat_map(move |&f| std::iter::repeat_n(f, scale))).collect()
}

/// A picture as lit now.
struct Lit {
    /// The picture it was made from.
    from: TextureId,
    /// The light it shows.
    light: Light,
    tex: TextureId,
    /// Asked to be made again: the light has moved on.
    asked: bool,
}

/// The pictures as lit now, and which way their parts face.
#[derive(Default)]
pub struct RelightState {
    /// (sprite, frame index) -> how each pixel faces. A building's animated frames share their view's first one: only its
    /// flags move.
    facing: HashMap<(usize, usize), Rc<Vec<Facing>>>,
    /// (sprite, frame index) -> its lit picture.
    lit: HashMap<(usize, usize), Lit>,
    /// The ones drawn in the last frame whose light has moved on.
    wanted: Vec<(usize, usize)>,
    /// The pixels made so far in this frame.
    spent: usize,
}

impl RelightState {
    /// Forgets how the sprites' pictures face: other sprites take their numbers (App::load_theme). The lit pictures go with
    /// the textures they were made from.
    pub(crate) fn forget(&mut self) {
        self.facing.clear();
    }
}

/// How a kind of thing is lit: round (true) or with flat faces, and how hard its light and shade are; None: not at all.
fn way(kind: Kind) -> Option<(bool, f32)> {
    match kind {
        Kind::Deciduous | Kind::Blossom | Kind::Conifer | Kind::Palm | Kind::Cactus | Kind::Bush => Some((true, 0.75)),
        Kind::Building => Some((false, 1.0)),
        // (a figure's light is laid on as it is drawn: fx_figure.rs)
        Kind::Figure | Kind::Grass | Kind::Flag | Kind::Other => None,
    }
}

impl App {
    /// This moment's light as the pictures take it, or None when it is the art's own (midday, no time of day, night).
    pub(crate) fn fx_picture_light(&self) -> Option<Light> {
        let s = crate::fx::settings();
        if !s.sunlit || !s.time_of_day {
            return None;
        }
        let a = &self.fx.atmos;
        // the sun of the cast shadows, on the screen: opposite the way they fall
        let rot = crate::fx::view_rotation(self);
        let (r, u) = ([rot[0], rot[8]], [rot[1], rot[9]]);
        let ul = u[0].hypot(u[1]).max(1e-4);
        let d = a.shadow_dir;
        // (a low sun still lights what stands up, though its shadows are fainter)
        let sun = (a.shadow * 1.35).clamp(0.0, 1.0);
        let now = [-(d[0] * r[0] + d[1] * r[1]) * sun, (d[0] * u[0] + d[1] * u[1]) / ul * sun];
        let l = Light { now, sun, gold: a.golden * sun };
        (!l.is_the_arts()).then_some(l)
    }

    /// The picture of a tree or a building lit by the sun of the moment (cached), or None when it stays as it is. `from` is
    /// the picture drawn without it: the classic one or the season's.
    pub(crate) fn fx_sunlit(&mut self, g: &mut Gfx, si: usize, frame_index: usize, from: TextureId) -> Option<TextureId> {
        let now = self.fx_picture_light()?;
        way(self.fx_kind(si))?;
        let key = (si, frame_index);
        let state = &mut self.fx.relight;
        if let Some(lit) = state.lit.get_mut(&key).filter(|l| l.from == from) {
            if !lit.asked && now.from(&lit.light) >= STEP {
                lit.asked = true;
                state.wanted.push(key);
            }
            return Some(lit.tex);
        }
        self.fx_light_picture(g, key, from, now)
    }

    /// At the start of a frame, before its first render pass (a texture made within one breaks the drawing in two): makes the
    /// pictures whose light has moved on again, the ones furthest behind first, as many as the frame's share allows.
    pub(crate) fn fx_light_wanted(&mut self, g: &mut Gfx) {
        self.fx.relight.spent = 0;
        let wanted = std::mem::take(&mut self.fx.relight.wanted);
        if wanted.is_empty() {
            return;
        }
        let now = self.fx_picture_light();
        let lit = &mut self.fx.relight.lit;
        let mut behind: Vec<(f32, (usize, usize), TextureId)> = Vec::new();
        for key in wanted {
            if let Some(l) = lit.get_mut(&key) {
                // (the ones there is no time for are asked for again when drawn)
                l.asked = false;
                behind.extend(now.map(|n| (n.from(&l.light), key, l.from)));
            }
        }
        behind.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, key, from) in behind {
            if self.fx.relight.spent >= PIXELS_PER_FRAME {
                break;
            }
            if let Some(now) = now {
                self.fx_light_picture(g, key, from, now);
            }
        }
    }

    /// Makes the lit picture of `key` (sprite, frame index), in place of the one before.
    fn fx_light_picture(&mut self, g: &mut Gfx, key: (usize, usize), from: TextureId, now: Light) -> Option<TextureId> {
        let (si, frame_index) = key;
        let (is_round, hard) = way(self.fx_kind(si))?;
        let (w, h) = self.sprites[si].s.frame_size(frame_index);
        let size = (w * h) as usize;
        let state = &mut self.fx.relight;
        if let Some(old) = state.lit.remove(&key) {
            g.ctx.delete_texture(old.tex);
        }
        if state.lit.len() > MOST {
            for (_, old) in state.lit.drain() {
                g.ctx.delete_texture(old.tex);
            }
        }
        let sp = &self.sprites[si].s;
        let per = sp.frames_per_view.max(1) as usize;
        let first = frame_index / per * per;
        let first = if is_round || sp.frame_size(first) != (w, h) { frame_index } else { first };
        let facing = match state.facing.get(&(si, first)) {
            Some(f) if f.len() == size => f.clone(),
            _ => {
                // (reading a big building takes some milliseconds: the ones there is no time for keep the art's light
                // until the next frames)
                if !is_round && state.spent > FIRST_READ {
                    return None;
                }
                let img = sp.frame(first);
                let f = Rc::new(if is_round { round(&img) } else { flat(&img) });
                state.facing.insert((si, first), f.clone());
                f
            }
        };
        // (a high-resolution picture faces as the classic one it stands for)
        let (img, scale) = match self.fx_season_picture(si, frame_index) {
            Some((img, scale)) => (std::borrow::Cow::Owned(img), scale),
            None => self.drawn_frame(si, frame_index),
        };
        let img = if scale > 1 {
            relight(&img, &finer(&facing, w as usize, scale as usize), now, hard)
        } else {
            relight(&img, &facing, now, hard)
        };
        self.fx.relight.spent += size * (scale * scale) as usize;
        let tex = if scale > 1 { g.texture_hd_passing(&crate::gfx::bleed_alpha(&img)) } else { g.texture_passing(&img) };
        self.fx.relight.lit.insert(key, Lit { from, light: now, tex, asked: false });
        Some(tex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now: [f32; 2]) -> Light {
        Light { now, sun: 1.0, gold: 0.0 }
    }

    fn mean(img: &Rgba, xs: std::ops::Range<usize>) -> f32 {
        let w = img.w as usize;
        let (mut n, mut s) = (0.0, 0.0);
        for (i, c) in img.px.chunks_exact(4).enumerate() {
            if c[3] > 0 && xs.contains(&(i % w)) {
                n += 1.0;
                s += c[1] as f32;
            }
        }
        s / n
    }

    /// A ball of one colour.
    fn ball() -> Rgba {
        let mut img = Rgba::new(40, 40);
        for (i, c) in img.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % 40) as f32 - 19.5, (i / 40) as f32 - 19.5);
            if x.hypot(y) < 18.0 {
                c.copy_from_slice(&[60, 110, 50, 255]);
            }
        }
        img
    }

    /// The corner of a white house: a sunlit wall turned left, its sills running down to the right, and a shaded one turned
    /// right, its sills running up.
    fn corner() -> Rgba {
        let mut img = Rgba::new(60, 60);
        for (i, c) in img.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as i32 % 60, i as i32 / 60);
            let level = y - if x < 30 { x / 2 } else { (60 - x) / 2 };
            if (4..44).contains(&level) {
                let sill = level % 10 < 2;
                let wall: [u8; 3] = if x < 30 { [235, 235, 225] } else { [140, 145, 155] };
                let v = if sill { [60, 60, 60] } else { wall };
                c.copy_from_slice(&[v[0], v[1], v[2], 255]);
            }
        }
        img
    }

    #[test]
    fn the_arts_own_sun_changes_nothing() {
        for img in [ball(), corner()] {
            for f in [round(&img), flat(&img)] {
                assert_eq!(relight(&img, &f, at(ART_SUN), 1.0).px, img.px);
                // nor does no sun at all
                assert_eq!(relight(&img, &f, Light { now: [0.0; 2], sun: 0.0, gold: 0.0 }, 1.0).px, img.px);
            }
        }
        assert!(at(ART_SUN).is_the_arts() && !at([1.0, 0.0]).is_the_arts());
    }

    #[test]
    fn a_trees_sunny_side_is_the_suns() {
        let img = ball();
        let out = relight(&img, &round(&img), at([1.0, 0.0]), 0.75);
        assert!(mean(&out, 26..40) > mean(&img, 26..40) * 1.15);
        // but its edge does not glow, not even at sunset
        let sunset = relight(&img, &round(&img), Light { now: [1.0, 0.0], sun: 1.0, gold: 1.0 }, 0.75);
        assert!(mean(&sunset, 34..40) < mean(&img, 34..40) * 1.5);
        assert!(mean(&out, 0..14) < mean(&img, 0..14) * 0.8);
        // the outline is untouched
        assert!(out.px.chunks_exact(4).zip(img.px.chunks_exact(4)).all(|(a, b)| a[3] == b[3]));
    }

    #[test]
    fn a_houses_walls_are_told_apart() {
        let img = corner();
        let f = flat(&img);
        let side = |x: usize| f[30 * 60 + x][0];
        assert!(side(12) < -0.4 && side(48) > 0.4, "{} {}", side(12), side(48));
        let out = relight(&img, &f, at([1.0, 0.0]), 1.0);
        assert!(mean(&out, 0..28) < mean(&out, 32..60));
    }
}
