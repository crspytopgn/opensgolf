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

/// How something on the ground is mirrored in the water ([`App::fx_mirror`]).
#[derive(Clone, Copy)]
pub(crate) struct Mirror {
    /// The water's level.
    pub level: f32,
    /// How far its mirrored ground point is moved along the ground (x, z), with the hill it stands on.
    pub moved: (f32, f32),
    /// How much higher it is mirrored than it is.
    pub higher: f32,
    /// How much of it shows.
    pub shown: f32,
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
/// Anything standing on a point is flipped about that point. A building is flipped whole about one level, the foot of its
/// front walls ([`level`]), so that nothing leans. What lies before its walls, a garden or steps, is seen from above and
/// left out. A wing that stands further back would then hang in the water off the bank, with a gap between: the lowest part
/// of its walls is drawn out to the edge of the building's lot instead. The roof slopes away from the viewer and is hidden
/// behind the walls when seen from lower down, as it is in the water: the picture fades out above the walls.
#[derive(Clone, Default)]
pub(crate) struct Flipped {
    /// A building's columns, from left to right, measured from its anchor; none for the rest.
    walls: Vec<Wall>,
    /// The level it is flipped about, and how high above that it starts to fade and is gone ([`fades`]).
    level: f32,
    fade: (f32, f32),
}

/// A column of a building's picture: its place across, the foot of its wall (up), where that foot lies in the water (up),
/// and how much of the column shows ([`stands`]).
#[derive(Clone, Copy)]
struct Wall {
    x: f32,
    foot: f32,
    start: f32,
    shown: f32,
}

/// A corner of a mirrored picture: its place (x, y up from the mirrored ground point), its texture's u, v and how much of it
/// the water shows.
pub(crate) type Corner = (f32, f32, f32, f32, f32);

/// Where a building `w` wide and `h` high (sprite pixels) starts to fade in the water and where it is gone, above its foot.
/// How high its walls are is not known: about a third of a picture as wide as it is high, more of a tower, which stands on
/// less ground.
fn fades(w: f32, h: f32) -> (f32, f32) {
    let full = (0.28 * h).max(h - WALL_SLOPE * w);
    (full, full + 0.24 * h)
}

/// The slope on the screen of walls that run along the tiles, at the original's angle of about 40 degrees down.
const WALL_SLOPE: f32 = 0.643;

/// The foot of a building's front walls at `x`, from points that are on it or higher up the walls (x, y up): as low as
/// those near it, but never steeper than a wall on the ground can run.
fn foot(points: &[(f32, f32)], x: f32) -> f32 {
    points.iter().map(|p| p.1 + WALL_SLOPE * (p.0 - x).abs()).fold(f32::MAX, f32::min)
}

/// The row under the tallest solid piece of a column of `h` rows; a gap of a pixel or two does not end it.
fn tallest(h: usize, solid: impl Fn(usize) -> bool) -> Option<usize> {
    let (mut best, mut from, mut last) = (None, 0, None);
    for y in (0..h).filter(|&y| solid(y)) {
        if last.is_none_or(|l| y > l + 3) {
            from = y;
        }
        last = Some(y);
        if best.is_none_or(|(tall, _)| y + 1 - from > tall) {
            best = Some((y + 1 - from, y + 1));
        }
    }
    best.map(|b| b.1)
}

/// How much of each column shows, without strips of fewer than three columns by themselves.
fn wide(shown: &[f32]) -> Vec<f32> {
    let least = |a: usize| shown.get(a..a + 3).map_or(0.0, |s| s.iter().copied().fold(1.0, f32::min));
    (0..shown.len()).map(|c| (c.saturating_sub(2)..=c).map(least).fold(0.0, f32::max)).collect()
}

/// The level a building is flipped about, from the lowest pixels of its columns: the middle one or a little above it.
fn level(mut feet: Vec<f32>) -> f32 {
    feet.sort_by(f32::total_cmp);
    feet.get(feet.len() * 6 / 10).copied().unwrap_or(0.0)
}

/// How much of each column of a building's picture shows in the water, from how tall the columns are: none of one much lower
/// than the middle one, which holds a bed or a piece of lawn beside the walls.
fn stands(tall: &[f32]) -> Vec<f32> {
    let mut sorted: Vec<f32> = tall.iter().copied().filter(|&t| t > 0.0).collect();
    sorted.sort_by(f32::total_cmp);
    let middle = sorted.get(sorted.len() / 2).copied().unwrap_or(1.0).max(1.0);
    tall.iter().map(|t| ((t / middle - 0.4) / 0.1).clamp(0.0, 1.0)).collect()
}

impl Flipped {
    /// The quads of a picture spanning l..r and b..t; one standing on a point bends as `bend` says (fx_nature.rs `strips`).
    pub(crate) fn quads(&self, l: f32, r: f32, t: f32, b: f32, bend: Bend) -> Vec<[Corner; 4]> {
        let (Some(first), Some(last)) = (self.walls.first(), self.walls.last()) else {
            // fainter towards the top
            let faint = |y: f32| 1.0 - 0.3 * (y / t.max(1e-3)).clamp(0.0, 1.0);
            return strips(l, r, t, b, bend).into_iter().map(|q| q.map(|(x, y, u, v)| (x, -y, u, v, faint(y)))).collect();
        };
        // (the picture's edges take the columns next to them)
        let mut walls = vec![Wall { x: l, ..*first }];
        walls.extend(self.walls.iter().filter(|w| w.x > l && w.x < r));
        walls.push(Wall { x: r, ..*last });
        let (full, gone) = (self.level + self.fade.0, self.level + self.fade.1);
        // a column's points, from where it is gone down to its foot
        let points = |w: &Wall| {
            let drawn = w.start - (2.0 * self.level - w.foot);
            let reach = (2.0 * drawn).max(0.6 * self.fade.1);
            [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(|s| {
                let y = (gone + (w.foot - gone) * s).max(w.foot).clamp(b, t);
                let to = 2.0 * self.level - y + drawn * (1.0 - (y - w.foot) / reach).clamp(0.0, 1.0);
                let a = w.shown * ((gone - y) / (gone - full)).clamp(0.0, 1.0);
                (w.x, to, (w.x - l) / (r - l), (t - y) / (t - b), a)
            })
        };
        let columns: Vec<_> = walls.iter().map(points).collect();
        let quad = |w: &[[Corner; 6]], k: usize| [w[0][k], w[1][k], w[1][k + 1], w[0][k + 1]];
        columns.windows(2).flat_map(|w| (0..5).map(|k| quad(w, k)).collect::<Vec<_>>()).collect()
    }

    /// How a building's picture lies in the water, its anchor at `ax`, `ay` pixels, on a lot `tiles` across.
    fn building(img: &sg_core::assets::Rgba, ax: f32, ay: f32, tiles: f32) -> Flipped {
        let (w, h) = (img.w as usize, img.h as usize);
        let rows = crate::views::outline_rows(w, h, &img.px);
        let x = |c: usize| (c * w.saturating_sub(1) / crate::views::BASE_COLUMNS) as f32 - ax;
        // the walls' windows tell where they stand, whatever grows before them; else the lowest pixels
        let points = crate::fx_night::under_windows(img);
        let points: Option<Vec<_>> = points.map(|p| p.iter().map(|p| (p.0 - ax, ay - p.1)).collect());
        // (column, foot, height above it)
        let wall = |c: usize| {
            let (low, high) = rows[c]?;
            let foot = points.as_ref().map_or(f32::MIN, |p| foot(p, x(c))).max(ay - low);
            // (a bed with a lawn between it and the wall behind, which is not in the picture, is no part of the wall)
            let solid = |y: usize| img.px[(y * w + (x(c) + ax) as usize) * 4 + 3] > 32;
            let foot = tallest(h, solid).map_or(foot, |under| foot.max(ay - under as f32));
            Some((x(c), foot, (ay - high - foot).max(0.0)))
        };
        let found: Vec<_> = (0..rows.len()).filter_map(wall).collect();
        let level = level(rows.iter().flatten().map(|r| ay - r.0).collect());
        let shown = stands(&found.iter().map(|w| w.2).collect::<Vec<_>>());
        // the near edges of the lot, where the bank can begin
        let half = tiles * TILE_SIZE * std::f32::consts::FRAC_1_SQRT_2 / SPRITE_UNITS_PER_PIXEL;
        let edge = |x: f32| WALL_SLOPE * (x.abs() - half).min(0.0);
        let wall = |(&(x, foot, tall), shown): (&(f32, f32, f32), f32)| {
            let start = (2.0 * level - foot).max(edge(x));
            // (a low one drawn out over much more than its own height is no wall)
            let drawn = start - (2.0 * level - foot);
            Wall { x, foot, start, shown: shown * ((1.2 * tall - drawn) / (0.2 * tall).max(1.0)).clamp(0.0, 1.0) }
        };
        let mut walls: Vec<Wall> = found.iter().zip(shown).map(wall).collect();
        let shown = wide(&walls.iter().map(|w| w.shown).collect::<Vec<_>>());
        walls.iter_mut().zip(shown).for_each(|(w, s)| w.shown = s);
        Flipped { walls, level, fade: fades(w as f32, h as f32) }
    }

    /// The same, `k` times as large.
    fn scaled(&self, k: f32) -> Flipped {
        let wall = |w: &Wall| Wall { x: w.x * k, foot: w.foot * k, start: w.start * k, shown: w.shown };
        Flipped { walls: self.walls.iter().map(wall).collect(), level: self.level * k, fade: (self.fade.0 * k, self.fade.1 * k) }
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
        let kept = self.fx.mirror_feet.entry((si, fi));
        let read = || Flipped::building(&sp.frame(fi), sp.anchor_x as f32, sp.anchor_y as f32, p.foot);
        kept.or_insert_with(read).scaled(k)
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

    /// How something standing on the ground at (x, z) is mirrored in the water: by its own place when it is near it, and with
    /// the hill it is on (fx_hills.rs). None away from water.
    pub(crate) fn fx_mirror(&self, x: f32, z: f32) -> Option<Mirror> {
        let near = self.fx_mirror_level(x, z);
        let hill = self.fx_hill_spot(x, self.terrain.height_at(x, z), z);
        match (near, hill) {
            (None, None) => None,
            (Some(level), None) => Some(Mirror { level, moved: (0.0, 0.0), higher: 0.0, shown: 1.0 }),
            // (further off than what stands by the water, it fades as its hill does)
            (near, Some(hill)) => {
                let shown = if near.is_some() { 1.0 } else { hill.shown };
                (shown > 0.0).then_some(Mirror { shown, ..hill })
            }
        }
    }

    /// Draws the reflections into their target (made or resized as needed) and returns it; the frame's own pass is
    /// resumed afterwards. None when nothing stands near the water on the screen.
    ///
    /// `ground` is the ground's light, for the hills (fx_hills.rs). Without it (Reflections in the puddles, the port's own) this draws the puddles' target: everything standing
    /// on the screen, each mirrored about the ground at its own feet, which the terrain shader shows only in the puddles
    /// (fx_glsl.rs `wetted`). A puddle is a level patch of water lying on the ground, so the ground's height under a thing
    /// is the puddle's surface where its reflection falls.
    pub(crate) fn fx_reflections(&mut self, g: &mut Gfx, proj: &Mat4, mv: &Mat4, ground: Option<&Uniforms>) -> Option<TextureId> {
        let puddles = ground.is_none();
        let hills = !puddles && self.fx_hills_on();
        if (!self.show_props || self.props.is_empty()) && !hills {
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
        struct Item {
            key: f32,
            prop: usize,
            at: (f32, f32, f32),
            mirror: Mirror,
        }
        let mut items: Vec<Item> = Vec::new();
        for (i, p) in self.props.iter().enumerate().filter(|_| self.show_props) {
            if p.hidden || p.flat || p.beyond > 0.0 || p.bed.is_some() || p.weed || p.body.is_none() || self.scenery_hidden(p) {
                continue;
            }
            let (x, z, lift) = if smooth { self.shown_at(p) } else { (p.x, p.z, p.lift) };
            let (tx, ty) = self.terrain.tile_of(x, z);
            if !self.terrain.inside(tx, ty) || self.terrain.type_at(tx, ty) == water {
                continue;
            }
            let gy = self.terrain.height_at(x, z) + lift;
            let mirror = if puddles {
                Mirror { level: self.terrain.height_at(x, z), moved: (0.0, 0.0), higher: 0.0, shown: 1.0 }
            } else {
                let Some(m) = self.fx_mirror(x, z) else { continue };
                m
            };
            let level = mirror.level;
            let (mx, mz) = (x + mirror.moved.0, z + mirror.moved.1);
            if gy < level - 1.0 {
                continue;
            }
            let my = 2.0 * level - gy - mirror.higher;
            let cw = mvp[3] * mx + mvp[7] * my + mvp[11] * mz + mvp[15];
            let (cx, cy) =
                ((mvp[0] * mx + mvp[4] * my + mvp[8] * mz + mvp[12]) / cw, (mvp[1] * mx + mvp[5] * my + mvp[9] * mz + mvp[13]) / cw);
            if cx.abs() > 1.6 || !(-2.5..=1.3).contains(&cy) {
                continue;
            }
            items.push(Item { key: m[2] * x + m[6] * gy + m[10] * z, prop: i, at: (x, z, lift), mirror });
        }
        if items.is_empty() && !hills {
            return None;
        }
        items.sort_by(|a, b| a.key.total_cmp(&b.key));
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
        if let Some(lit) = ground.filter(|_| hills) {
            // the hills behind the water, and what stands on them over them
            let rot = crate::fx::view_rotation(self);
            let light = if self.fx.atmos.tinted { self.fx.atmos.sun_w } else { crate::fx::to_world(&rot, self.light_eye()) };
            self.fx_hills_draw(g, &u, lit, light, [rot[2], rot[6], rot[10]]);
        }
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        let upp = 2.0 / (proj.0[0] * self.draw_w).max(1e-6);
        let px = upp * vscale;
        for &Item { prop, at: (x, z, lift), mirror: Mirror { level, moved, higher, shown }, .. } in &items {
            let p = self.props[prop].clone();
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
            let tex = self.fx_sunlit(g, si, fi, tex).unwrap_or(tex);
            let bend = self.fx_sway(si, fi, x, z).unwrap_or(Bend { lean: 0.0, curve: 1.0, flip: false });
            let tint = self.fx_sprite_tint(x, z, false).unwrap_or([1.0; 4]);
            let sp = &self.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let k = SPRITE_UNITS_PER_PIXEL * p.scale;
            let (l, r, t, b) = (-ax * k, (w - ax) * k, ay * k, -(h - ay) * k);
            // the ground point mirrored in the water's plane, with the exe's screen offset (flipped up and down)
            let gy = self.terrain.height_at(x, z) + lift + higher;
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px);
            let (bx, by, bz) = (x + moved.0 + rx * ox - ux * oy, 2.0 * level - gy + ry * ox - uy * oy, z + moved.1 + rz * ox - uz * oy);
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
            // a figure in the sun of the hour (fx_figure.rs), as over the water
            if let Some(lit) = self.fx_figure_light(si, view, p.frame, p.mirror) {
                for q in lit.quads() {
                    let v = q.map(|f| {
                        let cy = -(t + (b - t) * f.v);
                        let cy = if lies_level { -t - b - cy } else { cy };
                        let c = [tint[0] * 0.95 * f.col[0], tint[1] * 0.95 * f.col[1], tint[2] * 0.97 * f.col[2], 0.95];
                        at((l + (r - l) * f.u, cy, f.u, f.v), c)
                    });
                    g.quad(Mode::Flat, Some(tex), &u, v);
                }
                continue;
            }
            for q in flipped.quads(l, r, t, b, bend) {
                // a little darker than the thing itself
                let v = q.map(|(cx, cy, tu, tv, a)| {
                    let cy = if lies_level { -t - b - cy } else { cy };
                    at((cx, cy, tu, tv), [tint[0] * 0.95, tint[1] * 0.95, tint[2] * 0.97, 0.95 * a * shown])
                });
                g.quad(Mode::Flat, Some(tex), &u, v);
            }
            // a building's lit windows, bright in the mirrored walls too (fx_night.rs)
            if s.window_lights && p.object {
                if let Some(glow) = self.fx_window_glow(g, si, fi, plain) {
                    let e = crate::fx_night::GLOW_PAD as f32 * k;
                    for q in flipped.quads(l - e, r + e, t + e, b - e, bend) {
                        let night = self.fx.atmos.night;
                        let v = q.map(|(cx, cy, tu, tv, a)| at((cx, cy, tu, tv), [0.95, 0.9, 0.82, 0.9 * a * night * shown]));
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
        // most walls stand at about -20, a garden before them and the eaves beside them
        assert_eq!(level(vec![60.0, -20.0, -22.0, -18.0, -20.0, -60.0, -55.0, -20.0, -21.0, 40.0]), -20.0);
        // one wall on that level, and one further back whose foot would lie at -60, 50 off the bank
        let wall = |x, foot, start| Wall { x, foot, start, shown: 1.0 };
        let f = Flipped { walls: vec![wall(-50.0, -20.0, -20.0), wall(50.0, 20.0, -10.0)], level: -20.0, fade: (50.0, 100.0) };
        let q = f.quads(-50.0, 50.0, 140.0, -60.0, STILL);
        let (left, right) = (q[q.len() - 1][3], q[q.len() - 1][2]);
        assert_eq!((left.0, left.1, left.4), (-50.0, -20.0, 1.0));
        assert_eq!((right.0, right.1, right.3), (50.0, -10.0, 0.6), "drawn out to the bank");
        assert_eq!((q[0][0].1, q[0][0].4, q[0][1].4), (-120.0, 0.0, 0.0));
        assert!(q.iter().all(|c| c[0].1 < c[3].1 && c[1].1 < c[2].1), "and nothing folds over");
    }

    #[test]
    fn walls_stand_below_their_windows() {
        // two windows of one wall and one of an upper floor
        let points = [(0.0, -30.0), (20.0, -30.0 + 20.0 * WALL_SLOPE), (0.0, 10.0)];
        assert_eq!(foot(&points, 0.0), -30.0);
        assert!((foot(&points, 40.0) - (-30.0 + 40.0 * WALL_SLOPE)).abs() < 1e-3);
    }

    #[test]
    fn beds_beside_a_building_are_left_out_of_its_mirror_image() {
        assert_eq!(stands(&[0.0, 30.0, 35.0, 100.0, 120.0, 110.0, 90.0, 60.0]), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_bed_before_a_lawn_is_no_wall() {
        // a flag, a wall with a slit in it, and a bed
        let solid = |y: usize| matches!(y, 0..=2 | 8..=20 | 23..=40 | 60..=75);
        assert_eq!(tallest(80, solid), Some(41));
        assert_eq!(tallest(80, |_| false), None);
    }

    #[test]
    fn a_strip_by_itself_does_not_show() {
        assert_eq!(wide(&[0.0, 1.0, 0.5, 0.0, 1.0, 0.8, 1.0, 1.0]), [0.0, 0.0, 0.0, 0.0, 0.8, 0.8, 0.8, 0.8]);
    }

    #[test]
    fn a_tower_shows_more_of_itself_than_a_wide_building() {
        assert!((fades(250.0, 200.0).0 - 56.0).abs() < 1e-3);
        assert!(fades(60.0, 200.0).0 > 150.0);
    }

    #[test]
    fn what_stands_on_a_point_is_flipped_about_it() {
        let q = Flipped::default().quads(-5.0, 5.0, 20.0, -2.0, STILL);
        assert_eq!(q.len(), 1);
        assert_eq!((q[0][0].1, q[0][2].1), (-20.0, 2.0));
    }
}
