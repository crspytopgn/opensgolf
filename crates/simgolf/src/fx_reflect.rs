//! Enhanced graphics' water reflections (docs/ENHANCED.md, "Water reflections"): trees, buildings, golfers and whatever else
//! stands within a few tiles of water are drawn mirrored (flipped about the water's surface, swaying with the wind,
//! fading towards their tops) into a render target before the ground; the water shader samples it at its own pixel,
//! moved by the waves' slope, so the reflections ripple and only show on the water (not on the bank art). The sky is
//! mirrored by the water shader itself (fx_glsl.rs). The same option makes the sun's glitter stronger and warmer at golden
//! hour and draws the water lapping at the shore.
//!
//! The mirror image of an upright object is the same picture flipped on the screen about the reflection of its ground
//! point in the water's plane, so each sprite is drawn as it is, flipped, at that point (no art is edited). A building
//! stands on a whole lot, its front walls nearer the viewer than its middle, so its picture is flipped about the foot of
//! its walls instead ([`Flipped`]).
use crate::app::{App, Prop};
use crate::fx_nature::{strips, Bend};
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::TILE_SIZE;

/// How far from water (tiles) a sprite may stand and still be mirrored in it.
const REACH: i32 = 4;

/// Where something at (x, y, z) mirrored in water at `level` is on the screen (clip space), None behind the viewer.
pub(crate) fn mirrored_at(mvp: &[f32; 16], x: f32, y: f32, z: f32, level: f32) -> Option<(f32, f32)> {
    let my = 2.0 * level - y;
    let row = |k: usize| mvp[k] * x + mvp[4 + k] * my + mvp[8 + k] * z + mvp[12 + k];
    let w = row(3);
    (y >= level - 1.0 && w > 0.0).then(|| (row(0) / w, row(1) / w))
}

/// The render target in `slot`, made, or made again when its size changes.
pub(crate) fn target(g: &mut Gfx, slot: &mut Option<(TextureId, RenderPass, (u32, u32))>, size: (u32, u32)) -> (TextureId, RenderPass) {
    if slot.is_some_and(|r| r.2 != size) {
        if let Some((t, p, _)) = slot.take() {
            g.ctx.delete_render_pass(p);
            g.ctx.delete_texture(t);
        }
    }
    let &mut (t, p, _) = slot.get_or_insert_with(|| {
        let params = TextureParams { width: size.0, height: size.1, format: TextureFormat::RGBA8, ..Default::default() };
        let t = g.ctx.new_render_texture(params);
        (t, g.ctx.new_render_pass(t, None), size)
    });
    (t, p)
}

/// How a sprite's picture lies in the water, up the screen from its mirrored ground point.
///
/// Anything standing on a point is flipped about that point. A building is flipped about the foot of its front walls, so
/// that the walls and their windows lie in the water in front of them. The roof slopes away from the viewer and is hidden
/// behind the walls when seen from lower down, as it is in the water: the picture fades out above them.
///
/// The picture is flipped whole about one level. Following the walls' own foot along the ground instead bends whatever
/// stands before or behind it (a hotel's wing behind its garden leans over), and a flat picture does not say which is which.
/// Beds and lawns beside the walls, seen from above in the picture, are left out ([`stands`]).
#[derive(Default)]
pub(crate) struct Flipped {
    /// How a building is flipped; none for the rest.
    walls: Option<Walls>,
}

struct Walls {
    /// The level it is flipped about ([`foot`]), up from its anchor.
    foot: f32,
    /// How high above that it starts to fade and is gone ([`walls`]).
    fade: (f32, f32),
    /// Across the picture, evenly from its left to its right edge: how much of each column shows ([`stands`]).
    shown: Vec<f32>,
}

/// What is read from a building's picture for its mirror image, kept in `FxWorld::mirror_feet`.
#[derive(Clone)]
pub(crate) struct Outline {
    foot: f32,
    shown: Vec<f32>,
}

/// A corner of a mirrored picture: its place (x, y up from the mirrored ground point), its texture's u, v and how much of it
/// the water shows.
pub(crate) type Corner = (f32, f32, f32, f32, f32);

/// Where a building `w` wide and `h` high (sprite pixels) starts to fade in the water and where it is gone, above its foot.
/// How high its walls are is not known: about a third of a picture as wide as it is high, more of a tower, which stands on
/// less ground (whose depth is drawn as about two thirds of its width).
fn walls(w: f32, h: f32) -> (f32, f32) {
    let full = (0.28 * h).max(h - 0.64 * w);
    (full, full + 0.24 * h)
}

/// The foot of a building's front walls, from the lowest pixel of each column of its picture (up from its anchor): the
/// middle one or a little above it, so that a garden or steps before the walls and the eaves beside them count little.
fn foot(mut lows: Vec<f32>) -> f32 {
    lows.sort_by(f32::total_cmp);
    lows.get(lows.len() * 6 / 10).copied().unwrap_or(0.0)
}

/// How much of each column of a building's picture shows in the water, from how tall the columns are: none of one much lower
/// than the middle one, which holds a bed or a piece of lawn beside the walls.
fn stands(tall: &[f32]) -> Vec<f32> {
    let mut sorted: Vec<f32> = tall.iter().copied().filter(|&t| t > 0.0).collect();
    sorted.sort_by(f32::total_cmp);
    let middle = sorted.get(sorted.len() / 2).copied().unwrap_or(1.0).max(1.0);
    tall.iter().map(|t| ((t / middle - 0.45) / 0.2).clamp(0.0, 1.0)).collect()
}

impl Flipped {
    /// The quads of a picture spanning l..r and b..t; one standing on a point bends as `bend` says (fx_nature.rs `strips`).
    pub(crate) fn quads(&self, l: f32, r: f32, t: f32, b: f32, bend: Bend) -> Vec<[Corner; 4]> {
        let Some(Walls { foot, fade: (full, gone), shown }) = &self.walls else {
            // fainter towards the top
            let faint = |y: f32| 1.0 - 0.3 * (y / t.max(1e-3)).clamp(0.0, 1.0);
            return strips(l, r, t, b, bend).into_iter().map(|q| q.map(|(x, y, u, v)| (x, -y, u, v, faint(y)))).collect();
        };
        let columns = (shown.len() - 1).max(1);
        // a column's points: where it is gone, where it starts to fade, and its lowest
        let points = |c: usize| {
            let u = c as f32 / columns as f32;
            [(foot + gone, 0.0), (foot + full, shown[c]), (b, shown[c])].map(|(y, a)| {
                let y = y.clamp(b, t);
                (l + (r - l) * u, 2.0 * foot - y, u, (t - y) / (t - b), a)
            })
        };
        let columns: Vec<_> = (0..=columns).map(points).collect();
        columns.windows(2).flat_map(|w| [0, 1].map(|k| [w[0][k], w[1][k], w[1][k + 1], w[0][k + 1]])).collect()
    }
}

impl App {
    /// How prop `p`'s picture (sprite `si` in `view`, drawn `k` world units to a pixel) lies in the water.
    pub(crate) fn fx_flipped(&mut self, p: &Prop, si: usize, view: i32, k: f32) -> Flipped {
        // (a waving flag or a lit sign goes with the building it is on)
        let si = p.shape_of.unwrap_or(si);
        if p.foot <= 0.0 || p.level || !self.fx_walled(si) {
            return Flipped::default();
        }
        let sp = &self.sprites[si].s;
        // (the same in every frame of a view, or it would jump as a mill's wheel turns)
        let fi = sp.frame_index(view, 0);
        let Outline { foot, shown } = self
            .fx
            .mirror_feet
            .entry((si, fi))
            .or_insert_with(|| {
                let img = sp.frame(fi);
                let rows = crate::views::outline_rows(img.w as usize, img.h as usize, &img.px);
                Outline {
                    foot: foot(rows.iter().flatten().map(|r| sp.anchor_y as f32 - r.0).collect()),
                    shown: stands(&rows.iter().map(|r| r.map_or(0.0, |r| r.0 - r.1)).collect::<Vec<_>>()),
                }
            })
            .clone();
        let (full, gone) = walls(sp.w as f32, sp.h as f32);
        Flipped { walls: Some(Walls { foot: foot * k, fade: (full * k, gone * k), shown }) }
    }

    /// Whether any of the course's water is on the screen (or just off it), `mvp` the view's.
    pub(crate) fn fx_water_in_sight(&self, mvp: &[f32; 16]) -> bool {
        let t = &self.terrain;
        (0..t.h).any(|b| {
            (0..t.w).any(|a| {
                if t.type_at(a, b) != sg_core::course::t::WATER as i32 {
                    return false;
                }
                let (x, z) = t.tile_centre(a, b);
                crate::render::on_screen(mvp, [x, t.height_at(x, z), z], 1.5 * TILE_SIZE)
            })
        })
    }

    /// For every tile, the height of the water within REACH tiles of it (the nearest water tile's), or None.
    pub(crate) fn fx_water_near(&mut self) {
        let t = &self.terrain;
        let (w, h) = (t.w.max(0) as usize, t.h.max(0) as usize);
        let water = sg_core::course::t::WATER as i32;
        let mut near: Vec<Option<(i32, f32)>> = vec![None; w * h];
        let mut queue = std::collections::VecDeque::new();
        for y in 0..h {
            for x in 0..w {
                if t.type_at(x as i32, y as i32) == water {
                    let (cx, cz) = t.tile_centre(x as i32, y as i32);
                    near[y * w + x] = Some((0, t.height_at(cx, cz)));
                    queue.push_back((x, y));
                }
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            let Some((d, lvl)) = near[y * w + x] else { continue };
            if d >= REACH {
                continue;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let k = ny as usize * w + nx as usize;
                if near[k].is_none() {
                    near[k] = Some((d + 1, lvl));
                    queue.push_back((nx as usize, ny as usize));
                }
            }
        }
        // a tile with water of two levels within reach: a stream stepping down a hill since "Fix original bugs" gives water its
        // level (docs/FIXES.md 1). The reflections go into one screen-space picture that every water pixel samples, so a
        // sprite mirrored about the upper water's surface showed as a dark wedge on the water below, over the waterfall's
        // spray; such tiles mirror nothing
        let mut mixed = vec![false; w * h];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let Some((_, lvl)) = near[y as usize * w + x as usize] else { continue };
                'scan: for dy in -REACH..=REACH {
                    for dx in -REACH..=REACH {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 || t.type_at(nx, ny) != water {
                            continue;
                        }
                        if let Some((0, l)) = near[ny as usize * w + nx as usize] {
                            if (l - lvl).abs() > 1.0 {
                                mixed[y as usize * w + x as usize] = true;
                                break 'scan;
                            }
                        }
                    }
                }
            }
        }
        self.fx.water_mixed = mixed;
        self.fx.water_near = near.into_iter().map(|n| n.map(|v| v.1)).collect();
        self.fx.water_near_key = (w * 1000 + h) as u64;
    }

    /// Makes `fx_water_near`'s map when the course has none yet.
    pub(crate) fn fx_water_near_ready(&mut self) {
        if self.fx.water_near.len() != (self.terrain.w.max(0) * self.terrain.h.max(0)) as usize {
            self.fx_water_near();
        }
    }

    /// The level of the water something standing at (x, z) is mirrored in: None away from water, and where water of more than
    /// one level is near.
    pub(crate) fn fx_mirror_level(&self, x: f32, z: f32) -> Option<f32> {
        let (a, b) = self.terrain.tile_of(x, z);
        if !self.terrain.inside(a, b) {
            return None;
        }
        let k = b as usize * self.terrain.w.max(0) as usize + a as usize;
        let mixed = self.fx.water_mixed.get(k).copied().unwrap_or(false);
        self.fx.water_near.get(k).copied().flatten().filter(|_| !mixed)
    }

    /// Draws the reflections into their target (made or resized as needed) and returns it; the frame's own pass is
    /// resumed afterwards. None when nothing stands near the water on the screen.
    ///
    /// With `puddles` (Reflections in the puddles, the port's own) it draws the puddles' target instead: everything standing
    /// on the screen, each mirrored about the ground at its own feet, which the terrain shader shows only in the puddles
    /// (fx_glsl.rs `wetted`). A puddle is a level patch of water lying on the ground, so the ground's height under a thing
    /// is the puddle's surface where its reflection falls.
    pub(crate) fn fx_reflections(&mut self, g: &mut Gfx, proj: &Mat4, mv: &Mat4, puddles: bool) -> Option<TextureId> {
        if !self.show_props || self.props.is_empty() {
            return None;
        }
        self.fx_water_near_ready();
        let m = mv.0;
        let mvp = proj.mul(mv).0;
        let (rx, ry, rz) = (m[0], m[4], m[8]);
        let (ux, uy, uz) = (m[1], m[5], m[9]);
        // no water in sight: nothing to mirror
        if !puddles && !self.fx_water_in_sight(&mvp) {
            return None;
        }
        let smooth = crate::enhanced::smooth_motion();
        let water = sg_core::course::t::WATER as i32;
        // what is mirrored: standing sprites near water, not in it (the water's own sprites), on or just off the screen
        let mut items: Vec<(f32, usize, f32, f32, f32, f32)> = Vec::new();
        for (i, p) in self.props.iter().enumerate() {
            if p.hidden || p.flat || p.beyond > 0.0 || p.bed.is_some() || p.weed || p.body.is_none() || self.scenery_hidden(p) {
                continue;
            }
            let (x, z, lift) = if smooth { self.shown_at(p) } else { (p.x, p.z, p.lift) };
            let (tx, ty) = self.terrain.tile_of(x, z);
            if !self.terrain.inside(tx, ty) || self.terrain.type_at(tx, ty) == water {
                continue;
            }
            let level = if puddles {
                self.terrain.height_at(x, z)
            } else {
                let Some(level) = self.fx_mirror_level(x, z) else { continue };
                level
            };
            let gy = self.terrain.height_at(x, z) + lift;
            if gy < level - 1.0 {
                continue;
            }
            let my = 2.0 * level - gy;
            let cw = mvp[3] * x + mvp[7] * my + mvp[11] * z + mvp[15];
            let (cx, cy) = ((mvp[0] * x + mvp[4] * my + mvp[8] * z + mvp[12]) / cw, (mvp[1] * x + mvp[5] * my + mvp[9] * z + mvp[13]) / cw);
            if cx.abs() > 1.6 || !(-2.5..=1.3).contains(&cy) {
                continue;
            }
            items.push((m[2] * x + m[6] * gy + m[10] * z, i, x, z, lift, level));
        }
        if items.is_empty() {
            return None;
        }
        items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        // the target: half the frame's size (low quality: a third, high: full)
        let s = crate::fx::settings();
        let div = [3.0, 2.0, 1.0][s.quality.min(2) as usize];
        let (cw, ch) = crate::fx::course_size(self.draw_w, self.draw_h);
        let size = ((cw / div).ceil().max(1.0) as u32, (ch / div).ceil().max(1.0) as u32);
        let slot = if puddles { &mut self.fx.puddle_reflect } else { &mut self.fx.reflect };
        let (tex, pass) = target(g, slot, size);
        g.flush();
        let back = self.fx.pass_now;
        g.ctx.pause_render_pass();
        g.ctx.begin_pass(Some(pass), PassAction::clear_color(0.0, 0.0, 0.0, 0.0));
        // blurred by the ripples anyway: the pixel-art scaler is not worth its cost here
        crate::fx::pause_scaler(true);
        let u = Uniforms::flat(proj, mv);
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        let upp = 2.0 / (proj.0[0] * self.draw_w).max(1e-6);
        let px = upp * vscale;
        for &(_, i, x, z, lift, level) in &items {
            let p = self.props[i].clone();
            let Some(si) = p.body else { continue };
            let view = self.prop_view(&p, si, quarter);
            let fi = self.sprites[si].s.frame_index(view, p.frame);
            let tex = match p.outfit {
                Some(o) => self.outfit_texture(g, si, view, p.frame, o).unwrap_or_else(|| self.sprite_texture(g, si, view, p.frame)),
                None => self.sprite_texture(g, si, view, p.frame),
            }
            // (whole textures: the atlas is Classic's, atlas.rs)
            .id;
            let plain = tex;
            let tex = self.fx_season_texture(g, si, fi, plain).unwrap_or(plain);
            let bend = self.fx_sway(si, fi, x, z).unwrap_or(Bend { lean: 0.0, curve: 1.0, flip: false });
            let tint = self.fx_sprite_tint(x, z, false).unwrap_or([1.0; 4]);
            let sp = &self.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let (l, r, t, b) = (-ax * k, (w - ax) * k, ay * k, -(h - ay) * k);
            // the ground point mirrored in the water's plane, with the exe's screen offset (flipped up and down)
            let gy = self.terrain.height_at(x, z) + lift;
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
            let (bx, by, bz) = (x + rx * ox - ux * oy, 2.0 * level - gy + ry * ox - uy * oy, z + rz * ox - uz * oy);
            // a mirrored prop (a left-handed golfer's swing) is reflected mirrored
            let flip = if p.mirror { -1.0 } else { 1.0 };
            // an upright thing is flipped up and down about its mirrored ground point. A level one (the blimp) keeps the
            // picture the right way up, or its nose would point along the mirrored line (issue #147), over the same span
            // below that point as the flipped picture: drawn at its own height it covered its shadow and looked like one
            let lies_level = p.level;
            // (`cy` up from the mirrored ground point)
            let at = |(cx, cy, tu, tv): (f32, f32, f32, f32), c: [f32; 4]| {
                let cx = cx * flip;
                Vert::new(bx + rx * cx + ux * cy, by + ry * cx + uy * cy, bz + rz * cx + uz * cy, tu, tv).col(c)
            };
            let flipped = self.fx_flipped(&p, si, view, k);
            for q in flipped.quads(l, r, t, b, bend) {
                // a little darker than the thing itself
                let v = q.map(|(cx, cy, tu, tv, a)| {
                    let cy = if lies_level { -t - b - cy } else { cy };
                    at((cx, cy, tu, tv), [tint[0] * 0.95, tint[1] * 0.95, tint[2] * 0.97, 0.95 * a])
                });
                g.quad(Mode::Flat, Some(tex), &u, v);
            }
            // a building's lit windows, bright in the mirrored walls too (fx_night.rs)
            if s.window_lights && p.object {
                if let Some(glow) = self.fx_window_glow(g, si, fi, plain) {
                    let e = crate::fx_night::GLOW_PAD as f32 * k;
                    for q in flipped.quads(l - e, r + e, t + e, b - e, bend) {
                        let night = self.fx.atmos.night;
                        let v = q.map(|(cx, cy, tu, tv, a)| at((cx, cy, tu, tv), [0.95, 0.9, 0.82, 0.9 * a * night]));
                        g.quad(Mode::Flat, Some(glow), &u, v);
                    }
                }
            }
        }
        g.flush();
        crate::fx::pause_scaler(false);
        g.ctx.end_render_pass();
        g.ctx.begin_pass(back, PassAction::Nothing);
        Some(tex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: Bend = Bend { lean: 0.0, curve: 1.0, flip: false };

    #[test]
    fn a_buildings_walls_are_mirrored_from_their_feet() {
        // walls standing at about -20, a garden before them and the eaves beside them
        let foot = foot(vec![60.0, -20.0, -22.0, -18.0, -20.0, -60.0, -55.0, -20.0, -21.0, 40.0]);
        assert_eq!(foot, -20.0);
        let q = Flipped { walls: Some(Walls { foot, fade: (50.0, 100.0), shown: vec![1.0, 1.0] }) }.quads(-90.0, 80.0, 140.0, -60.0, STILL);
        // two quads, meeting: fading, then the wall whole, 50 up it 50 down in the water
        assert_eq!(q.len(), 2);
        assert_eq!((q[0][0].1, q[0][0].4), (-120.0, 0.0));
        assert_eq!((q[1][0].1, q[1][0].4), (-70.0, 1.0));
        assert_eq!((q[0][3], q[0][2]), (q[1][0], q[1][1]));
        assert_eq!((q[1][2].0, q[1][2].1, q[1][2].2, q[1][2].3), (80.0, 20.0, 1.0, 1.0));
    }

    #[test]
    fn beds_beside_a_building_are_left_out_of_its_mirror_image() {
        assert_eq!(stands(&[0.0, 30.0, 40.0, 100.0, 120.0, 110.0, 90.0, 60.0]), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_tower_shows_more_of_itself_than_a_wide_building() {
        assert!((walls(250.0, 200.0).0 - 56.0).abs() < 1e-3);
        assert!(walls(60.0, 200.0).0 > 150.0);
    }

    #[test]
    fn what_stands_on_a_point_is_flipped_about_it() {
        let q = Flipped::default().quads(-5.0, 5.0, 20.0, -2.0, STILL);
        assert_eq!(q.len(), 1);
        assert_eq!((q[0][0].1, q[0][2].1), (-20.0, 2.0));
    }
}
