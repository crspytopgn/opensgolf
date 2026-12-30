//! What the evening's lights do to the things round them (docs/ENHANCED.md, "Evening lights"), with the time of day:
//!
//! * **On the water.** The lamps and the lit windows near water are drawn mirrored into a small target of their own before the
//!   ground, black where something standing nearer hides them; the water shader (fx_glsl.rs `water_fs`) spreads that light
//!   along the line of sight and breaks it up with its own waves, which makes the warm streaks a lamp lays on a pond.
//! * **On the people.** Golfers, staff and animals walking through a lamp's pool of light cast a soft shadow away from it: it
//!   turns round them as they pass, is short under the lamp, longer and wider further off, and gone where the pool ends.
//!   Between two lamps they have two.
//!
//! The lights are those of fx_night.rs and paths_lamps.rs, with their ticks; the first goes with *Water reflections*, the
//! second with *Cast shadows*. Nothing is drawn by day.
use crate::app::{App, Prop};
use crate::fx_shadow::{cast_point, drape, level_ground, picture_shapes, Corner, Outline, PAD};
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use miniquad::*;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::{HEIGHT_STEP, TILE_SIZE};

/// A kind of lamp: how high its light is and how wide its core and halo are (sprite pixels), and its two pools of light on
/// the ground, each its half width (tiles) and strength.
pub(crate) struct Lamp {
    pub head: f32,
    pub core: f32,
    pub halo: f32,
    pub pools: [(f32, f32); 2],
}

/// The evening's own lamps, by the buildings and along the paths (fx_night.rs).
pub(crate) const EVENING: Lamp = Lamp { head: 16.0, core: 2.6, halo: 9.0, pools: [(1.2, 0.42), (0.45, 0.22)] };

/// The lamp posts the player places (paths_lamps.rs).
pub(crate) const POST: Lamp = Lamp { head: 23.75, core: 4.5, halo: 13.0, pools: [(1.6, 0.5), (0.6, 0.28)] };

/// Half the length of the streak a lamp lays on the water (world units on the screen: a tile is 100).
const STREAK: f32 = 85.0;

/// How far past a lamp's pools of light its shadows are seen, times the pools' own width.
const REACH: f32 = 1.5;

/// The mirrored lights' target: its texture, pass and size.
type Target = (TextureId, RenderPass, (u32, u32));

/// The lights this frame and the target of those mirrored in the water.
#[derive(Default)]
pub struct LamplightState {
    /// The evening's lamps (world x, z), found once a frame.
    pub(crate) lamps: Vec<(f32, f32)>,
    target: Option<Target>,
}

/// The soft dot's strength (fx_ball.rs `dot_texture`) `d` of its half width from its middle.
fn dot_at(d: f32) -> f32 {
    let a = (1.0 - d).clamp(0.0, 1.0);
    a * a * (3.0 - 2.0 * a)
}

/// How dark a shadow in a lamp's light is `d` tiles from it: the share of the light there that is the lamp's, so that it
/// takes away what the lamp's pools have added there and is gone a way past them.
fn shade_at(lamp: &Lamp, d: f32) -> f32 {
    let left = lamp.pools.iter().map(|&(r, a)| 1.0 - a * dot_at(d / (r * REACH))).product::<f32>();
    let lit = 1.0 - left;
    0.9 * lit / (0.07 + lit)
}

/// How far out from a lamp `head` high the shadow of something `up` high falls, `d` away from it, measured on from that
/// thing, and how much wider it is there than the thing itself (half as much as from a point of light: a lamp's globe wraps
/// round people, and wider their shadows would lose their shape).
fn thrown(head: f32, up: f32, d: f32) -> (f32, f32) {
    let k = up / (head - up).max(head * 0.2);
    (d * k, 1.0 + 0.5 * k)
}

/// Something mirrored for the lights: a lamp, a building with lit windows, or what stands before one of them.
enum Item {
    Lamp(&'static Lamp),
    Windows(usize, TextureId, TextureId),
    Before(usize, TextureId),
}

/// An `Item` where it stands: its depth, its ground point and its height, the water's level, and where it is across the
/// screen and half its width there (clip space).
struct Mirrored {
    key: f32,
    at: [f32; 3],
    level: f32,
    across: (f32, f32),
    /// Where its mirrored ground point is up the screen.
    up: f32,
    item: Item,
}

impl App {
    /// Finds the evening's lamps for this frame.
    pub(crate) fn fx_find_lamps(&mut self) {
        let on = self.fx.atmos.night > 0.0 && crate::fx::settings().evening_lights;
        self.fx.lamplight.lamps = if on { self.fx_lamp_spots() } else { Vec::new() };
    }

    /// Every lamp that is lit: where it stands and its kind.
    fn fx_lamps_lit(&self) -> Vec<((f32, f32), &'static Lamp)> {
        let own = self.fx.lamplight.lamps.iter().map(|&p| (p, &EVENING));
        own.chain(self.lamp_spots().into_iter().map(|p| (p, &POST))).collect()
    }

    /// Draws the lamps and lit windows that are mirrored in the water into their target and returns it with the part of
    /// the screen their light reaches; the frame's own pass is resumed afterwards. None by day, and with no light near the water in sight.
    pub(crate) fn fx_mirrored_lights(&mut self, g: &mut Gfx, proj: &Mat4, mv: &Mat4) -> Option<(TextureId, [f32; 4])> {
        let night = self.fx.atmos.night;
        let s = crate::fx::settings();
        let mvp = proj.mul(mv).0;
        if night <= 0.0 || !self.show_props || !self.fx_water_in_sight(&mvp) {
            return None;
        }
        self.fx_water_near_ready();
        let m = mv.0;
        let smooth = crate::enhanced::smooth_motion();
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        // something at (x, z), `lift` above the ground and `half` its width wide: where it is mirrored, or None away from water
        // and off the screen
        let place = |app: &App, x: f32, z: f32, lift: f32, half: f32, item: Item| -> Option<Mirrored> {
            let crate::fx_reflect::Mirror { level, moved, higher, .. } = app.fx_mirror(x, z)?;
            let y = app.terrain.height_at(x, z) + lift + higher;
            let (mx, mz) = (x + moved.0, z + moved.1);
            let (cx, cy) = crate::fx_reflect::mirrored_at(&mvp, mx, y, mz, level)?;
            let half = half * proj.0[0].abs();
            (cx.abs() - half < 1.2 && (-1.6..=1.6).contains(&cy)).then_some(Mirrored {
                key: m[2] * x + m[6] * y + m[10] * z,
                at: [mx, y, mz],
                level,
                across: (cx, half),
                up: cy,
                item,
            })
        };
        let mut lights: Vec<Mirrored> = Vec::new();
        for ((x, z), lamp) in self.fx_lamps_lit() {
            lights.extend(place(self, x, z, 0.0, lamp.halo * SPRITE_UNITS_PER_PIXEL, Item::Lamp(lamp)));
        }
        let stands = |p: &Prop| !(p.hidden || p.flat || p.beyond > 0.0 || p.bed.is_some() || p.weed || p.level);
        let half = |app: &App, p: &Prop, si: usize| app.sprites[si].s.w as f32 * 0.5 * SPRITE_UNITS_PER_PIXEL * p.scale;
        if s.window_lights {
            for i in 0..self.props.len() {
                let p = &self.props[i];
                let Some(si) = p.body.filter(|_| p.object && stands(p)) else { continue };
                let (x, z, lift, wide) = (p.x, p.z, p.lift, half(self, p, si));
                if self.fx_mirror(x, z).is_none() {
                    continue;
                }
                let p = p.clone();
                let view = self.prop_view(&p, si, quarter);
                let fi = self.sprites[si].s.frame_index(view, p.frame);
                let tex = self.sprite_texture(g, si, view, p.frame).id;
                if let Some(glow) = self.fx_window_glow(g, si, fi, tex) {
                    lights.extend(place(self, x, z, lift, wide, Item::Windows(i, tex, glow)));
                }
            }
        }
        if lights.is_empty() {
            return None;
        }
        // what stands nearer than a light and across it hides it
        let mut before: Vec<Mirrored> = Vec::new();
        for i in 0..self.props.len() {
            let p = &self.props[i];
            let Some(si) = p.body.filter(|_| stands(p) && !self.scenery_hidden(p)) else { continue };
            if lights.iter().any(|l| matches!(l.item, Item::Windows(k, ..) if k == i)) {
                continue;
            }
            let (x, z, lift) = if smooth { self.shown_at(p) } else { (p.x, p.z, p.lift) };
            let (a, b) = self.terrain.tile_of(x, z);
            if self.terrain.type_at(a, b) == sg_core::course::t::WATER as i32 {
                continue;
            }
            let Some(at) = place(self, x, z, lift, half(self, p, si), Item::Before(i, g.white)) else { continue };
            let hides = |l: &Mirrored| at.key > l.key && (at.across.0 - l.across.0).abs() < at.across.1 + l.across.1;
            if !lights.iter().any(hides) {
                continue;
            }
            let p = p.clone();
            let view = self.prop_view(&p, si, quarter);
            let tex = self.sprite_texture(g, si, view, p.frame).id;
            before.push(Mirrored { item: Item::Before(i, tex), ..at });
        }
        // the part of the screen their light reaches (0 to 1 from the lower left), with room for the streaks and the ripples:
        // the water outside it is spared the work
        let (wide, tall) = (60.0 * proj.0[0].abs(), 2.0 * STREAK * proj.0[5].abs());
        let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for l in &lights {
            let high = match l.item {
                Item::Lamp(lamp) => (lamp.head + lamp.halo) * SPRITE_UNITS_PER_PIXEL,
                Item::Windows(i, ..) | Item::Before(i, _) => {
                    let p = &self.props[i];
                    p.body.map_or(0.0, |b| self.sprites[b].s.h as f32 * SPRITE_UNITS_PER_PIXEL * p.scale)
                }
            } * proj.0[5].abs();
            let (x, y) = (l.across.0, l.up);
            let (x0, x1) = (x - 2.0 * l.across.1 - wide, x + 2.0 * l.across.1 + wide);
            area = [area[0].min(x0), area[1].min(y - high - tall), area[2].max(x1), area[3].max(y + tall)];
        }
        let area = area.map(|v| v * 0.5 + 0.5);
        lights.append(&mut before);
        lights.sort_by(|a, b| a.key.total_cmp(&b.key));
        // the target: the water spreads the light wide, so a third of the frame's size does (low quality: a quarter, high: half)
        let div = [4.0, 3.0, 2.0][s.quality.min(2) as usize];
        let (cw, ch) = crate::fx::course_size(self.draw_w, self.draw_h);
        let size = ((cw / div).ceil().max(1.0) as u32, (ch / div).ceil().max(1.0) as u32);
        let (tex, pass) = crate::fx_reflect::target(g, &mut self.fx.lamplight.target, size);
        g.flush();
        let back = self.fx.pass_now;
        g.ctx.pause_render_pass();
        g.ctx.begin_pass(Some(pass), PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        crate::fx::pause_scaler(true);
        let u = Uniforms::flat(proj, mv);
        let dot = crate::fx::gpu(g).dot;
        // world units per pixel of the target: a light smaller than one would flicker as the view moves
        let texel = 2.0 / (proj.0[0].abs() * size.0 as f32).max(1e-6);
        let upp = 2.0 / (proj.0[0] * self.draw_w).max(1e-6);
        let px = upp * crate::ui::view_scale(self.draw_w, self.draw_h);
        for l in &lights {
            let [x, y, z] = l.at;
            let y = 2.0 * l.level - y;
            // a point of the picture `cx` right of and `cy` above the ground point, mirrored below it
            let at = |cx: f32, cy: f32, tu: f32, tv: f32, c: [f32; 4]| {
                Vert::new(x + m[0] * cx - m[1] * cy, y + m[4] * cx - m[5] * cy, z + m[8] * cx - m[9] * cy, tu, tv).col(c)
            };
            match l.item {
                Item::Lamp(lamp) => {
                    let h = lamp.head * SPRITE_UNITS_PER_PIXEL;
                    // its glow, the streak it is drawn out into down the water, and its own bright spot: each how far below the
                    // mirrored light its middle is, half its width and height, and its colour
                    let (halo, core) = (lamp.halo * SPRITE_UNITS_PER_PIXEL, lamp.core * SPRITE_UNITS_PER_PIXEL);
                    let parts = [
                        (0.0, halo, halo, [1.0, 0.62, 0.26, 0.35]),
                        (STREAK * 0.5, 2.2 * core, STREAK, [1.0, 0.62, 0.27, 0.7]),
                        (0.0, 1.7 * core, 1.7 * core, [1.0, 0.84, 0.55, 0.9]),
                    ];
                    for (down, wide, tall, c) in parts {
                        let (r, t) = (wide.max(1.5 * texel), tall.max(1.5 * texel));
                        let c = [c[0], c[1], c[2], c[3] * night * wide / r];
                        let y = h + down;
                        let q =
                            [at(-r, y + t, 0.0, 0.0, c), at(r, y + t, 1.0, 0.0, c), at(r, y - t, 1.0, 1.0, c), at(-r, y - t, 0.0, 1.0, c)];
                        g.quad(Mode::Flat, Some(dot), &u, q);
                    }
                }
                Item::Windows(i, tex, _) | Item::Before(i, tex) => {
                    let p = self.props[i].clone();
                    let Some(si) = p.body else { continue };
                    let k = SPRITE_UNITS_PER_PIXEL * p.scale;
                    let view = self.prop_view(&p, si, quarter);
                    let flipped = self.fx_flipped(&p, si, view, k);
                    let sp = &self.sprites[si].s;
                    let (ax, ay) = (sp.anchor_x as f32 * k, sp.anchor_y as f32 * k);
                    let (left, right, top, foot) = (-ax, sp.w as f32 * k - ax, ay, ay - sp.h as f32 * k);
                    let flip = if p.mirror { -1.0 } else { 1.0 };
                    let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
                    let still = crate::fx_nature::Bend { lean: 0.0, curve: 1.0, flip: false };
                    let mut lay = |tex: TextureId, e: f32, down: f32, c: [f32; 4]| {
                        for q in flipped.quads(left - e, right + e, top + e, foot - e, still) {
                            let v = q.map(|(cx, cy, tu, tv, a)| at(cx * flip + ox, oy + down - cy, tu, tv, [c[0], c[1], c[2], c[3] * a]));
                            g.quad(Mode::Flat, Some(tex), &u, v);
                        }
                    };
                    lay(tex, 0.0, 0.0, [0.0, 0.0, 0.0, 1.0]);
                    if let Item::Windows(_, _, glow) = l.item {
                        // drawn out down the water, fainter the further (the windows themselves are in the mirrored
                        // building, fx_reflect.rs)
                        for (down, a) in [(0.75, 0.15), (0.5, 0.22), (0.25, 0.28), (0.0, 0.2)] {
                            lay(glow, crate::fx_night::GLOW_PAD as f32 * k, down * STREAK, [1.0, 0.82, 0.62, a * night]);
                        }
                    }
                }
            }
        }
        g.flush();
        crate::fx::pause_scaler(false);
        g.ctx.end_render_pass();
        g.ctx.begin_pass(back, PassAction::Nothing);
        Some((tex, area))
    }

    /// The shadows the people and animals in the lamps' light cast away from each lamp: called after the pools of light are
    /// laid on the ground, before the sprites.
    pub(crate) fn fx_lamp_shadows(&mut self, g: &mut Gfx, u: &Uniforms) {
        let night = self.fx.atmos.night;
        if night <= 0.0 || !self.show_props || !crate::fx::settings().cast_shadows {
            return;
        }
        let lamps = self.fx_lamps_lit();
        if lamps.is_empty() {
            return;
        }
        let smooth = crate::enhanced::smooth_motion();
        let mv = self.mv;
        let (rx, rz) = (mv[0], mv[8]); // the screen's right along the ground
                                       // and its up, a step of 1 along it moving 1 up the screen
        let fl = (mv[1] * mv[1] + mv[9] * mv[9]).max(1e-6);
        let (gx, gz) = (mv[1] / fl, mv[9] / fl);
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let px = self.upp * crate::ui::view_scale(self.draw_w, self.draw_h);
        let mut draws: Vec<(TextureId, Vec<Vert>)> = Vec::new();
        for i in 0..self.props.len() {
            let p = &self.props[i];
            let moves = p.golfer.is_some() || p.employee.is_some() || p.resident.is_some() || (p.track != 0 && p.lift == 0.0);
            let Some(si) = p.body.filter(|_| moves && !p.flat && !p.hidden && p.beyond <= 0.0) else { continue };
            let (x, z, lift) = if smooth { self.shown_at(p) } else { (p.x, p.z, p.lift) };
            let near = |&&((lx, lz), l): &&((f32, f32), &Lamp)| (x - lx).hypot(z - lz) < l.pools[0].0 * REACH * TILE_SIZE;
            if lift > 1.0 || !lamps.iter().any(|l| near(&l)) {
                continue;
            }
            let (a, b) = self.terrain.tile_of(x, z);
            let y = self.terrain.height_at(x, z);
            if self.terrain.type_at(a, b) == sg_core::course::t::WATER as i32 || !crate::render::on_screen(&u.mvp, [x, y, z], TILE_SIZE) {
                continue;
            }
            let p: Prop = p.clone();
            let view = self.prop_view(&p, si, quarter);
            let fi = self.sprites[si].s.frame_index(view, p.frame);
            let Outline { tex, mids } = self.fx_outline(g, si, fi);
            let sp = &self.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let pad = PAD as f32;
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
            let (bx, bz) = (x + rx * ox + gx * oy, z + rz * ox + gz * oy);
            let flip = if p.mirror { -1.0 } else { 1.0 };
            let mut v: Vec<Vert> = Vec::new();
            for ((lx, lz), lamp) in lamps.iter().filter(near) {
                let (dx, dz) = (bx - lx, bz - lz);
                let d = dx.hypot(dz);
                // right under the lamp the light comes from all round: no shadow to speak of
                let under = ((d / TILE_SIZE - 0.06) / 0.2).clamp(0.0, 1.0);
                if under <= 0.0 {
                    continue;
                }
                let dir = [dx / d, dz / d];
                // (someone taller than the lamp would throw a shadow without end: the light is taken as well above them, which
                // keeps most of the shadow inside the lamp's pool)
                let head = (lamp.head * SPRITE_UNITS_PER_PIXEL).max(ay * k * 1.6);
                let at = |px_x: f32, px_y: f32, mid: f32| -> Corner {
                    let c = (px_x - ax) * k * flip;
                    let up = (ay - px_y) * k;
                    let (ex, ez) = if up >= 0.0 {
                        let (out, wide) = thrown(head, up, d);
                        let (ex, ez) = cast_point((rx, rz), dir, (mid - ax) * k * flip, c);
                        (ex * wide + dir[0] * out, ez * wide + dir[1] * out)
                    } else {
                        (rx * c + gx * up, rz * c + gz * up)
                    };
                    [bx + ex, bz + ez, (px_x + pad) / (w + 2.0 * pad), (px_y + pad) / (h + 2.0 * pad)]
                };
                let shapes = picture_shapes(&mids, 1, w, h, ay, at);
                let mut lay = |c: &[Corner], ys: &[f32]| {
                    let p = |i: usize| {
                        let far = (c[i][0] - lx).hypot(c[i][1] - lz) / TILE_SIZE;
                        let col = [0.0, 0.0, 0.0, under * night * shade_at(lamp, far)];
                        Vert::new(c[i][0], ys[i] + 0.5, c[i][1], c[i][2], c[i][3]).col(col)
                    };
                    for i in 1..c.len() - 1 {
                        v.extend_from_slice(&[p(0), p(i), p(i + 1)]);
                    }
                };
                // (over the water's edge too, whose bank the pool lights as well)
                let land = |a: i32, b: i32| self.fx_on_land(a, b) && self.behind_land(a, b) <= HEIGHT_STEP;
                match level_ground(&self.terrain, shapes.iter().flatten(), land) {
                    Some(y) => shapes.iter().for_each(|s| lay(s, &[y; 4])),
                    None => shapes.iter().for_each(|s| drape(&self.terrain, s, land, &mut lay)),
                }
            }
            if !v.is_empty() {
                draws.push((tex, v));
            }
        }
        for (tex, v) in &draws {
            g.tris(Mode::Flat, Some(*tex), u, v);
        }
        g.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamps_shadow_grows_with_the_distance_and_ends_with_its_light() {
        for lamp in [&EVENING, &POST] {
            let reach = lamp.pools[0].0 * REACH;
            assert_eq!(shade_at(lamp, reach), 0.0);
            assert!(shade_at(lamp, 0.2) > shade_at(lamp, 0.5) && shade_at(lamp, 0.5) > shade_at(lamp, 0.9 * reach));
            assert!(shade_at(lamp, 0.0) < 0.85, "never black");
        }
        // half as high as the light: as far again behind, and half as wide again
        assert_eq!(thrown(40.0, 20.0, 50.0), (50.0, 1.5));
        assert_eq!(thrown(40.0, 0.0, 50.0), (0.0, 1.0), "the feet stay where they are");
        assert!(thrown(40.0, 10.0, 80.0).0 > thrown(40.0, 10.0, 30.0).0);
        assert!(thrown(40.0, 60.0, 50.0).0.is_finite(), "above the light it still ends");
    }
}
