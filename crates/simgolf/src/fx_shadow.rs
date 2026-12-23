//! Enhanced graphics' cast shadows (docs/ENHANCED.md, "Cast shadows"): each sprite's own outline, softened more the higher it
//! is above the ground (a penumbra widening away from the base), laid on the ground along the sun: the part of the picture
//! above the sprite's ground point is sheared away from the sun, the part below it (a building's front, a tree's roots) stays
//! where it is on the ground. The art is not edited: the outline is read from the sprite's frame.
//!
//! A picture is flat, so laid down as it is its shadow would thin to a line whenever the sun stands to the left or right of the
//! screen. Each row of the outline is taken as a round slice instead (as wide as the picture's row, DEPTH times as deep), and
//! its shadow is as wide as that slice looks from the sun (`cast_point`). The shadows follow the ground tile by tile over
//! slopes, and are cut where the land ends (`drape`).
//!
//! The shadows go into a mask first (a render target at half the screen's size: white, darkened under each outline, so where
//! two shadows overlap the ground is not darkened twice), which is then multiplied into the frame over the ground and under
//! every sprite.
//!
//! The art already has shadow frames for most buildings, trees and people. While the sun stands where the art was lit
//! (the time of day off), those are kept and only sprites without one cast a shadow; with the time of day on the sun moves,
//! so every sprite casts along it and the art's shadow frames are not drawn (they would point the old way).
use crate::app::{App, Prop};
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::assets::Rgba;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::{Terrain, TILE_SIZE};
use std::collections::HashMap;

/// Transparent pixels round each outline, room for the blur.
const PAD: usize = 10;

/// How deep (away from the viewer) what a sprite shows is taken to be, as a share of its width.
const DEPTH: f32 = 0.8;

/// The bands an outline above the ground point is cast in, each edge round its own middle.
const BANDS: usize = 8;

/// A sprite frame's softened outline and the middle of its shape (in the frame's pixels) at the bands' edges, from the
/// padded picture's top down to the ground point.
#[derive(Clone, Copy)]
struct Outline {
    tex: TextureId,
    mids: [f32; BANDS + 1],
}

/// A corner of a shadow on the ground: world x and z, texture u and v.
type Corner = [f32; 4];

/// The mask target and the outlines made so far.
#[derive(Default)]
pub struct CastState {
    mask: Option<(TextureId, RenderPass, (u32, u32))>,
    /// (sprite, frame index) -> the softened outline.
    outlines: HashMap<(usize, usize), Outline>,
}

/// Whether the art's own shadow frames are hidden (the cast shadows replace them while the sun moves).
pub fn hide_art_shadows() -> bool {
    let s = crate::fx::settings();
    s.enabled && s.cast_shadows && s.time_of_day
}

/// A frame's outline (black, its density in alpha), padded and blurred by a radius growing with the height above the
/// sprite's ground point `ay` (rows below it stay sharp-ish).
fn outline(img: &Rgba, ay: i32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
    let mut a = vec![0f32; pw * ph];
    for y in 0..h {
        for x in 0..w {
            a[(y + PAD) * pw + x + PAD] = img.px[(y * w + x) * 4 + 3] as f32 / 255.0;
        }
    }
    let radius = |y: usize| -> usize {
        let up = (ay + PAD as i32 - y as i32).max(0) as f32;
        (0.8 + up * 0.035).min(5.0) as usize
    };
    let mut tmp = vec![0f32; pw * ph];
    for _ in 0..2 {
        // along the rows, then down the columns, each a box of the row's radius (twice: close to a Gaussian)
        for y in 0..ph {
            let r = radius(y);
            let row = &a[y * pw..(y + 1) * pw];
            let mut acc = 0.0;
            let n = (2 * r + 1) as f32;
            for x in 0..=r.min(pw - 1) {
                acc += row[x];
            }
            for x in 0..pw {
                tmp[y * pw + x] = acc / n;
                if x + r + 1 < pw {
                    acc += row[x + r + 1];
                }
                if x >= r {
                    acc -= row[x - r];
                }
            }
        }
        for x in 0..pw {
            for y in 0..ph {
                let r = radius(y) as i32;
                let (y0, y1) = ((y as i32 - r).max(0) as usize, (y as i32 + r).min(ph as i32 - 1) as usize);
                let s: f32 = (y0..=y1).map(|yy| tmp[yy * pw + x]).sum();
                a[y * pw + x] = s / (2 * r + 1) as f32;
            }
        }
    }
    let mut out = Rgba::new(pw as u32, ph as u32);
    for (k, v) in a.iter().enumerate() {
        out.px[k * 4 + 3] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// The row of a padded outline its ground point is on.
fn base_row(ay: f32, h: f32) -> f32 {
    (ay + PAD as f32).clamp(0.0, h + 2.0 * PAD as f32)
}

/// The middle of a padded outline's shape at each band's edge between its top row and `base`, in the frame's own pixels: the
/// centre of what is within half a band of the edge; an empty stretch takes the next edge's below.
fn middles(o: &Rgba, base: f32) -> [f32; BANDS + 1] {
    let (w, h) = (o.w as usize, o.h as usize);
    let band = (base / BANDS as f32).max(1.0);
    let mut out = [w as f32 * 0.5 - PAD as f32; BANDS + 1];
    let mut below = None;
    for k in (0..=BANDS).rev() {
        let y = k as f32 * band;
        let (y0, y1) = ((y - band * 0.5).max(0.0) as usize, ((y + band * 0.5).ceil() as usize).min(h));
        let (mut sum, mut at) = (0f32, 0f32);
        for yy in y0..y1 {
            for x in 0..w {
                let a = o.px[(yy * w + x) * 4 + 3] as f32;
                sum += a;
                at += a * (x as f32 + 0.5);
            }
        }
        if sum > 0.0 {
            below = Some(at / sum - PAD as f32);
        }
        if let Some(m) = below {
            out[k] = m;
        }
    }
    out
}

/// Where a point of an outline `c` right of the ground point falls, before its height carries it along the shadow (world x and
/// z from the ground point): its row is a round slice about `mid`, seen from the sun, so the row lies across the shadow
/// (`dir`, a unit direction) and keeps at least DEPTH of its width whichever way the sun stands. With the sun behind or in
/// front of the viewer that is the picture's own row along the screen's `right`.
fn cast_point(right: (f32, f32), dir: [f32; 2], mid: f32, c: f32) -> (f32, f32) {
    let l = right.0.hypot(right.1).max(1e-6);
    let mut across = (-dir[1], dir[0]);
    let mut cos = (across.0 * right.0 + across.1 * right.1) / l;
    if cos < 0.0 {
        across = (-across.0, -across.1);
        cos = -cos;
    }
    let half = l * (cos * cos + DEPTH * DEPTH * (1.0 - cos * cos).max(0.0)).sqrt();
    (right.0 * mid + across.0 * half * (c - mid), right.1 * mid + across.1 * half * (c - mid))
}

/// The part of a convex shape on one side of a line across world axis `axis` (0 x, 1 z): where `sign` * (position - `at`) >= 0.
fn cut(shape: &[Corner], axis: usize, at: f32, sign: f32) -> Vec<Corner> {
    let side = |c: &Corner| (c[axis] - at) * sign;
    let mut out = Vec::with_capacity(shape.len() + 1);
    for (i, a) in shape.iter().enumerate() {
        let b = &shape[(i + 1) % shape.len()];
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// Lays a convex shape on the ground: cut along the tiles, each piece at its tile's own height, and nothing where there is no
/// `land`. `emit` gets each piece and its corners' heights; on level land the shape stays whole.
fn drape(t: &Terrain, shape: &[Corner], land: impl Fn(i32, i32) -> bool, mut emit: impl FnMut(&[Corner], &[f32])) {
    let range = |k: usize| shape.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c[k]), hi.max(c[k])));
    let ((x0, x1), (z0, z1)) = (range(0), range(1));
    let ((a0, b0), (a1, b1)) = (t.tile_of(x0, z0), t.tile_of(x1, z1));
    let tiles = || (b0..=b1).flat_map(move |b| (a0..=a1).map(move |a| (a, b)));
    // a tile's height at a point of it (a hair inside, so an edge shared with a step takes this tile's side)
    let height = |a: i32, b: i32, c: &Corner| {
        let (x, z) = t.tile_centre(a, b);
        let h = TILE_SIZE * 0.499;
        t.height_at(c[0].clamp(x - h, x + h), c[1].clamp(z - h, z + h))
    };
    let first = {
        let (x, z) = t.tile_centre(a0, b0);
        t.height_at(x, z)
    };
    let level = |a: i32, b: i32| {
        let (x, z) = t.tile_centre(a, b);
        let h = TILE_SIZE * 0.5;
        [(-h, -h), (h, -h), (-h, h), (h, h)].iter().all(|d| (height(a, b, &[x + d.0, z + d.1, 0.0, 0.0]) - first).abs() < 0.01)
    };
    if tiles().all(|(a, b)| land(a, b) && level(a, b)) {
        emit(shape, &vec![first; shape.len()]);
        return;
    }
    let h = TILE_SIZE * 0.5;
    for b in b0..=b1 {
        let z = t.tile_centre(a0, b).1;
        let row = cut(&cut(shape, 1, z - h, 1.0), 1, z + h, -1.0);
        if row.len() < 3 {
            continue;
        }
        for a in (a0..=a1).filter(|&a| land(a, b)) {
            let x = t.tile_centre(a, b).0;
            let piece = cut(&cut(&row, 0, x - h, 1.0), 0, x + h, -1.0);
            if piece.len() >= 3 {
                let ys: Vec<f32> = piece.iter().map(|c| height(a, b, c)).collect();
                emit(&piece, &ys);
            }
        }
    }
}

impl App {
    /// The softened outline of a sprite's frame.
    fn fx_outline(&mut self, g: &mut Gfx, si: usize, frame_index: usize) -> Outline {
        if let Some(&t) = self.fx.cast.outlines.get(&(si, frame_index)) {
            return t;
        }
        if self.fx.cast.outlines.len() > 4000 {
            for (_, o) in self.fx.cast.outlines.drain() {
                g.ctx.delete_texture(o.tex);
            }
        }
        let sp = &self.sprites[si].s;
        let img = outline(&sp.frame(frame_index), sp.anchor_y);
        let t = g.texture(&img, false);
        crate::fx::plain_texture(t); // a soft shadow: the pixel-art scaler leaves it alone
        let o = Outline { tex: t, mids: middles(&img, base_row(sp.anchor_y as f32, sp.h as f32)) };
        self.fx.cast.outlines.insert((si, frame_index), o);
        o
    }

    /// Draws the cast shadows of the props (`items` in drawing order, `shown` where each is drawn with smooth motion) into
    /// the mask and multiplies it into the frame: called after the ground and the ground overlays, before the sprites.
    pub(crate) fn fx_cast_shadows(&mut self, g: &mut Gfx, u: &Uniforms, items: &[(f32, usize)], shown: &[(f32, f32, f32)]) {
        let s = crate::fx::settings();
        let atm = self.fx.atmos;
        if !s.cast_shadows || atm.shadow < 0.02 || atm.sun_w[1] <= 0.0 {
            return;
        }
        let all = s.time_of_day;
        let mv = self.mv;
        let (rx, rz) = (mv[0], mv[8]); // the screen's right along the ground
        let (ux, uz) = (mv[1], mv[9]);
        // the ground's direction up the screen, scaled so a step of 1 moves 1 up the screen
        let fl = ux.hypot(uz).max(1e-4);
        let (fx, fz) = (ux / fl, uz / fl);
        let fe = (mv[1] * fx + mv[9] * fz).max(1e-3);
        let (gx, gz) = (fx / fe, fz / fe);
        // a point `c` up a sprite stands c / mv[5] above the ground; its shadow falls shadow_len times that height along
        // shadow_dir (fx_light.rs: the art's own shadows at midday, turning and stretching with the sun)
        let reach = atm.shadow_len / mv[5].max(0.1);
        let (sx, sz) = (atm.shadow_dir[0] * reach, atm.shadow_dir[1] * reach);
        let lift_k = atm.shadow_len;
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let px = self.upp * crate::ui::view_scale(self.draw_w, self.draw_h);
        // what to cast: on screen (with a margin for the shadow's length), standing (not ground overlays), not in water
        let beyond = crate::extras::land_beyond();
        let mut quads: Vec<(TextureId, Vec<Vert>)> = Vec::new();
        for &(_, i) in items {
            let p: Prop = self.props[i].clone();
            let Some(si) = p.body else { continue };
            if p.flat || p.hidden || p.beyond > 0.0 || p.bed.is_some() || p.weed || (!all && p.shadow.is_some()) || self.scenery_hidden(&p)
            {
                continue;
            }
            let (x, z, lift) = shown.get(i).copied().unwrap_or((p.x, p.z, p.lift));
            let (tx, ty) = self.terrain.tile_of(x, z);
            if self.terrain.type_at(tx, ty) == sg_core::course::t::WATER as i32 {
                continue;
            }
            let gy = self.terrain.height_at(x, z);
            let m = &u.mvp;
            let cw = m[3] * x + m[7] * gy + m[11] * z + m[15];
            let (cx, cy) = ((m[0] * x + m[4] * gy + m[8] * z + m[12]) / cw, (m[1] * x + m[5] * gy + m[9] * z + m[13]) / cw);
            if cx.abs() > 2.2 || cy.abs() > 2.2 {
                continue;
            }
            let view = self.prop_view(&p, si, quarter);
            let fi = self.sprites[si].s.frame_index(view, p.frame);
            let Outline { tex, mids } = self.fx_outline(g, si, fi);
            let sp = &self.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let pad = PAD as f32;
            // the ground point, with the exe's screen offset (right along the ground, up as ground further back) and a
            // flier's height carried away from the sun
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
            let bx = x + rx * ox + gx * oy + atm.shadow_dir[0] * lift_k * lift;
            let bz = z + rz * ox + gz * oy + atm.shadow_dir[1] * lift_k * lift;
            let alpha = if atm.cloud > 0.0 { self.fx_cloud_sun(x, z) } else { 1.0 };
            let col = [1.0, 1.0, 1.0, alpha];
            let (tw, th) = (w + 2.0 * pad, h + 2.0 * pad);
            // a mirrored prop (a left-handed golfer's swing) casts its shadow mirrored too, and so does a flag the wind
            // blows the other way (fx_nature.rs)
            let flag = self.fx_flag_flipped(si, fi, x, z);
            let flip = if p.mirror != flag { -1.0 } else { 1.0 };
            // a point of the picture on the ground, its row's middle at `m`
            let at = |px_x: f32, px_y: f32, m: f32| -> Corner {
                let c = (px_x - ax) * k * flip;
                let up = (ay - px_y) * k;
                let (dx, dz) = if up >= 0.0 {
                    let (ex, ez) = cast_point((rx, rz), atm.shadow_dir, (m - ax) * k * flip, c);
                    (ex + sx * up, ez + sz * up)
                } else {
                    (rx * c + gx * up, rz * c + gz * up)
                };
                [bx + dx, bz + dz, (px_x + pad) / tw, (px_y + pad) / th]
            };
            let (l0, r0, b0) = (-pad, w + pad, h + pad);
            let base = base_row(ay, h);
            let mut v: Vec<Vert> = Vec::with_capacity(6 * (BANDS + 1));
            let mut lay = |shape: [Corner; 4]| {
                drape(
                    &self.terrain,
                    &shape,
                    |a, b| beyond || self.fx_on_land(a, b),
                    |c, ys| {
                        let p = |i: usize| Vert::new(c[i][0], ys[i] + 0.5, c[i][1], c[i][2], c[i][3]).col(col);
                        for i in 1..c.len() - 1 {
                            v.extend_from_slice(&[p(0), p(i), p(i + 1)]);
                        }
                    },
                )
            };
            for (n, m) in mids.windows(2).enumerate() {
                let y = |n: usize| base * n as f32 / BANDS as f32 - pad;
                let (y0, y1) = (y(n), y(n + 1).min(ay));
                lay([at(l0, y0, m[0]), at(r0, y0, m[0]), at(r0, y1, m[1]), at(l0, y1, m[1])]);
            }
            // (a hair under the ground point: what is below it lies on the ground as the picture has it)
            let foot = base - pad + 1e-3;
            if foot < b0 {
                lay([at(l0, foot, 0.0), at(r0, foot, 0.0), at(r0, b0, 0.0), at(l0, b0, 0.0)]);
            }
            if !v.is_empty() {
                quads.push((tex, v));
            }
        }
        if quads.is_empty() {
            return;
        }
        // into the mask
        g.flush();
        let back = self.fx.pass_now;
        g.ctx.end_render_pass();
        let div = if s.quality >= 2 { 1.0 } else { 2.0 };
        let size = ((self.draw_w / div).ceil().max(1.0) as u32, (self.draw_h / div).ceil().max(1.0) as u32);
        if self.fx.cast.mask.is_some_and(|m| m.2 != size) {
            if let Some((t, p, _)) = self.fx.cast.mask.take() {
                g.ctx.delete_render_pass(p);
                g.ctx.delete_texture(t);
            }
        }
        let (mask, pass) = match self.fx.cast.mask {
            Some((t, p, _)) => (t, p),
            None => {
                let t = g.ctx.new_render_texture(TextureParams {
                    width: size.0,
                    height: size.1,
                    format: TextureFormat::RGBA8,
                    ..Default::default()
                });
                let p = g.ctx.new_render_pass(t, None);
                self.fx.cast.mask = Some((t, p, size));
                (t, p)
            }
        };
        g.ctx.begin_pass(Some(pass), PassAction::clear_color(1.0, 1.0, 1.0, 1.0));
        for (tex, v) in &quads {
            g.tris(Mode::Flat, Some(*tex), u, v);
        }
        g.flush();
        g.ctx.end_render_pass();
        // multiplied into the course: a cool shade, as strong as the sun is
        g.ctx.begin_pass(back, PassAction::Nothing);
        let f = *crate::fx::gpu(g);
        let k = 0.5 * atm.shadow;
        let tint = [1.0 - k * 0.98, 1.0 - k * 0.92, 1.0 - k * 0.78, 1.0];
        g.ctx.apply_pipeline(&f.shade);
        g.ctx.apply_bindings(&Bindings { vertex_buffers: vec![f.quad_vb], index_buffer: f.quad_ib, images: vec![mask] });
        g.ctx.apply_uniforms(UniformsSource::table(&tint));
        g.ctx.draw(0, 6, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_are_padded_and_soft() {
        let mut img = Rgba::new(4, 20);
        for p in img.px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        let o = outline(&img, 19);
        assert_eq!((o.w, o.h), (4 + 2 * PAD as u32, 20 + 2 * PAD as u32));
        // inside the base it stays dense, beside the top it spreads further than beside the base
        let a = |x: usize, y: usize| o.px[(y * o.w as usize + x) * 4 + 3];
        assert!(a(PAD + 2, PAD + 18) > 200);
        assert!(a(PAD - 1, PAD + 1) > a(PAD - 1, PAD + 18));
    }
    #[test]
    fn a_shadow_is_never_thinner_than_its_depth() {
        let right = (0.6, 0.8);
        for deg in (0..360).step_by(5) {
            let (sn, cs) = (deg as f32).to_radians().sin_cos();
            let dir = [cs, sn];
            let (a, b) = (cast_point(right, dir, 3.0, -7.0), cast_point(right, dir, 3.0, 13.0));
            // the width measured across the shadow
            let wide = ((b.0 - a.0) * -sn + (b.1 - a.1) * cs).abs();
            assert!((20.0 * DEPTH - 0.01..=20.01).contains(&wide), "{deg}: {wide}");
        }
        // with the sun straight behind the viewer it is the picture's own row
        let p = cast_point(right, [-0.8, 0.6], 3.0, 13.0);
        assert!((p.0 - 0.6 * 13.0).abs() < 1e-3 && (p.1 - 0.8 * 13.0).abs() < 1e-3);
    }

    #[test]
    fn a_shadow_follows_the_shape_as_it_leans() {
        // a shape leaning right as it rises: the middles follow it, and the empty rows above take the top's
        let mut img = Rgba::new(60, 80);
        for y in 40..80usize {
            for x in 0..10usize {
                img.px[(y * 60 + x + (80 - y)) * 4 + 3] = 255;
            }
        }
        let m = middles(&outline(&img, 79), base_row(79.0, 80.0));
        assert!((m[BANDS] - 6.0).abs() < 4.0, "{m:?}");
        assert!(m[5] > m[7] + 10.0 && (m[0] - m[2]).abs() < 8.0, "{m:?}");
    }

    #[test]
    fn a_shadow_is_cut_where_the_land_ends_and_lies_on_the_slopes() {
        let mut t = Terrain { w: 8, h: 8, corner: vec![0; 81], ty: vec![0; 64], ..Default::default() };
        let (cx, cz) = t.tile_centre(3, 3);
        let r = TILE_SIZE;
        let shape = [[cx - r, cz - r, 0.0, 0.0], [cx + r, cz - r, 1.0, 0.0], [cx + r, cz + r, 1.0, 1.0], [cx - r, cz + r, 0.0, 1.0]];
        let area = |c: &[Corner]| {
            (0..c.len()).map(|i| (c[i], c[(i + 1) % c.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>().abs() * 0.5
        };
        let run = |t: &Terrain, edge: i32| {
            let (mut n, mut sum, mut right, mut top) = (0, 0.0, f32::MIN, f32::MIN);
            drape(
                t,
                &shape,
                |a, _| a <= edge,
                |c, ys| {
                    n += 1;
                    sum += area(c);
                    right = c.iter().fold(right, |m, c| m.max(c[0]));
                    top = ys.iter().fold(top, |m, &y| m.max(y));
                },
            );
            (n, sum / (r * r), right, top)
        };
        // whole on level land, cut at the edge, and in pieces with their own heights over a raised corner
        let (n, sum, ..) = run(&t, 7);
        assert!(n == 1 && (sum - 4.0).abs() < 0.01);
        let (_, sum, right, _) = run(&t, 3);
        assert!((sum - 3.0).abs() < 0.01 && right <= cx + r * 0.5 + 0.01, "{sum} {right}");
        t.corner[4 * 9 + 4] = 2;
        let (n, sum, _, top) = run(&t, 7);
        assert!(n > 1 && (sum - 4.0).abs() < 0.01 && top > 1.0, "{n} {sum} {top}");
    }
}
