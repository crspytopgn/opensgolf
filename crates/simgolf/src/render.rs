//! Drawing: the course (terrain, paths, walls), sprites in painter's order, the ball, the edit cursor, and the 2D screens (title
//! menu, select difficulty, heads-up display with the dock). The property chooser and land screen are in world_ui, the
//! course report in info_ui.
use crate::app::*;
use crate::atlas::STex;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use crate::ui::{money, rgb, rgba, text_width, Screen as Ui};
use miniquad::TextureId;
use sg_core::decor::WEEDY_BED;
use sg_core::economy::{Economy, STAFF_KINDS};
use sg_core::lang::{tr, trf};
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::{DEPTH_RANGE, HEIGHT_STEP, TILE_SIZE};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

/// The pro's aim line's points (map units) and how far up the screen each is drawn (`App::aim_path`).
pub(crate) type AimPath = (Vec<(i32, i32)>, Vec<f32>);

/// Whether a point in the world is on the screen or within `room` world units of it, `mvp` the (orthographic) view's.
pub(crate) fn on_screen(mvp: &[f32; 16], p: [f32; 3], room: f32) -> bool {
    (0..2).all(|k| {
        let row = [mvp[k], mvp[4 + k], mvp[8 + k]];
        let at = row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + mvp[12 + k];
        at.abs() <= 1.0 + room * (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt()
    })
}

/// CALIBRATED: the decoded light leaves flat ground at about 58% of its texture, but the game's own rendered terrain icons
/// (Data/<theme>.pcx, e.g. desert sand 223,161,96 against its texture's 234,171,110) show about 95%, so something in the
/// original's setup brightens it further (not yet found). Ambient and diffuse are scaled to match.
pub(crate) const BRIGHTNESS: f32 = 1.74;

// ---- the course ---------------------------------------------------------------------------------------------------------------

impl App {
    /// Draws the course and everything on it. Camera as the original: ortho +-5000 depth, pitch about X, then yaw 45 degrees.
    pub fn render_world(&mut self, g: &mut Gfx) {
        // world units per drawable pixel: the zoom is in the 800 x 600 screen's pixels, so a bigger window shows the same view
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        // the zoom and turn as shown: eased by Enhanced's smooth camera, else the camera's own (enhanced.rs)
        let upp = 2.0 / (self.view_zoom() * vscale);
        let (hw, hh) = (self.draw_w * upp * 0.5, self.draw_h * upp * 0.5);
        // a map larger than the original's (sg_core::mapsize) gets a depth range grown with its edge, so its far corners stay
        // inside it when zoomed out (the original's +-5000 on 50 x 50 and smaller)
        let mut depth = DEPTH_RANGE * (self.terrain.w.max(self.terrain.h) as f32 / sg_core::mapsize::ORIGINAL as f32).max(1.0);
        // the Outside your land line's blurred land reaches past the map's edges (beyond.rs): the range grows with it
        if self.beyond.mesh.is_some() {
            let n = self.terrain.w.max(self.terrain.h) as f32;
            depth *= (n + 2.0 * crate::beyond::REACH as f32) / n;
        }
        let proj = Mat4::ortho(-hw, hw, -hh, hh, -depth, depth);
        // the ground shakes in some world events (happenings_ui.rs)
        let shake = self.happening_shake();
        let mv = Mat4::rotate(self.pitch(), 1.0, 0.0, 0.0)
            .mul(&Mat4::rotate((45.0 + self.view_rot()) as f64, 0.0, 1.0, 0.0))
            .mul(&Mat4::translate(-self.cam_x - shake.0, 0.0, -self.cam_z - shake.1));
        // Terrain.dll's light 0: the theme's Lighting.txt colours, a direction fixed in eye space, OpenGL's default material
        // with a white specular of shininess 13 (sg_core::terrain::Lighting). The water's texture is not animated (the
        // renderer has no clock); the exe animates water with its ripple, rock and waterfall sprites (wild_ui).
        let mut lit = Uniforms::flat(&proj, &mv);
        lit.lit = 1.0;
        lit.light_amb = self.light.ambient.map(|v| v * BRIGHTNESS);
        lit.light_dif = self.light.diffuse.map(|v| v * BRIGHTNESS);
        lit.light_spec = self.light.specular;
        lit.light_dir = self.light_eye();
        let mut overlay = lit;
        overlay.alpha_ref = 0.04;
        self.mv = mv.0;
        self.upp = upp;
        self.behind_update();
        if crate::fx::active() {
            // what stands on the course moves on first: its shadows are laid out before the ground is drawn, as the water
            // draws its own (fx_shadow.rs)
            if self.show_props && !self.props.is_empty() {
                self.update_props();
                self.fx.cast.moved = true;
            }
            // Enhanced graphics (fx.rs): the sky, the ground with the effects' light, the water shader
            self.fx_draw_ground(g, &proj, &mv, &lit, &overlay);
        } else {
            // the Outside your land line (beyond.rs): the sky or the haze behind, the blurred land past the property (built
            // again without Enhanced graphics' season)
            if self.beyond.season != [0; 2] && crate::extras::land_beyond() {
                self.beyond.season = [0; 2];
                self.build_beyond(g);
                self.refresh_trees();
            }
            self.draw_beyond_background(g, false, &lit, None);
            self.draw_beyond_land(g, &lit);
            for b in &self.batches {
                g.draw_mesh(Mode::Solid, &b.mesh, b.tex, &lit);
            }
            for b in &self.wall_batches {
                g.draw_mesh(Mode::Solid, &b.mesh, b.tex, &lit);
            }
            for b in self.high_batches.iter().chain(&self.path_batches).chain(&self.mud_batches) {
                g.draw_lying(&b.mesh, b.tex, &overlay, &proj);
            }
        }
        // the water's glints go onto the frame in the tile loop (0x411574), before the queued sprites
        self.draw_water_glints(g);
        // Enhanced graphics' grass tufts (fx_life.rs), on the ground and under the sprites
        if crate::fx::active() {
            self.fx_grass(g, &Uniforms::flat(&proj, &mv));
            // and the reeds, lily pads, ducks, fish and spray on the water (fx_water.rs)
            self.fx_water_life(g, &Uniforms::flat(&proj, &mv));
        }
        // the line round the owned land (the Outside your land line's blurred land, beyond.rs), under the sprites
        self.draw_beyond_line(g, &Uniforms::flat(&proj, &mv));
        self.draw_props(g, &Uniforms::flat(&proj, &mv));
        if crate::fx::active() {
            // the low sun's beams through the trees (fx_shafts.rs), over the sprites and under the haze
            self.fx_sun_shafts(g, &Uniforms::flat(&proj, &mv));
            // Enhanced graphics (fx_light.rs): the haze in the distance and the rain, over the course
            self.fx_overlay(g);
        }
        self.draw_happening_tint(g);
        // photo mode (photo.rs) shows the course alone: no tool preview, aim line or layout path
        if self.photo.is_none() {
            if self.edit && self.has_hit {
                self.draw_cursor_preview(g, &Uniforms::flat(&proj, &mv));
            }
            self.draw_aim(g, &Uniforms::flat(&proj, &mv));
            self.draw_layout_path(g, &Uniforms::flat(&proj, &mv));
        }
        g.flush();
    }

    /// The pro's aim line (0x41bbe1) in map units from the ball, and how far up the screen each point is drawn (800 x 600
    /// pixels); None when the pro is not aiming.
    pub(crate) fn aim_path(&self) -> Option<AimPath> {
        let (Some(gi), Some(p)) = (self.club.pro_aiming(), self.aim) else { return None };
        let gg = &self.club.g[gi];
        let opt = self.club.planner.option;
        // a left-handed pro's draw and fade bend the other way (the Left-handed golfers extra)
        let line = sg_core::pro::aim_line((gg.bx, gg.by), &p, self.club.hand_bend(gi, opt));
        let lifts = match self.air_scale() {
            // the shape at the original's closest zoom, scaled with the course
            Some(k) => sg_core::pro::aim_lifts(p.distance, opt, 4.0).into_iter().map(|l| l * k / 4.0).collect(),
            None => sg_core::pro::aim_lifts(p.distance, opt, self.exe_zoom()),
        };
        Some((line, lifts))
    }

    /// The pro's aim line (0x41bbe1): from the ball, bending with the shot type, drawn white over a dark copy; and a box on
    /// the aimed tile.
    fn draw_aim(&mut self, g: &mut Gfx, u: &Uniforms) {
        let (Some(p), Some((line, lifts))) = (self.aim, self.aim_path()) else { return };
        let zoom = self.exe_zoom();
        let mv = self.mv;
        let (ux, uy, uz) = (mv[1], mv[5], mv[9]);
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        let px = self.upp * vscale; // world units per 800 x 600 pixel
                                    // a ground point moved `up` pixels up the screen
        let lifted = |p: [f32; 3], up: f32| [p[0] + ux * up * px, p[1] + uy * up * px, p[2] + uz * up * px];
        let ground: Vec<[f32; 3]> = line
            .iter()
            .map(|&(x, y)| {
                let (wx, wz) = self.units_to_world(x, y);
                [wx, self.terrain.height_at(wx, wz), wz]
            })
            .collect();
        let shadow: Vec<[f32; 3]> = ground.iter().map(|&q| lifted(q, -1.0)).collect();
        let arc: Vec<[f32; 3]> = ground.iter().zip(&lifts).map(|(&q, &l)| lifted(q, l)).collect();
        // line width 2 pixels at the nearest zoom, 1 below it
        let half = if zoom >= 4.0 { 1.0 } else { 0.5 } * vscale;
        // both Terrain::drawLine calls at alpha 7 tenths (0x41bbdc, 0x41bc47)
        self.draw_lines(g, u, &shadow, false, half, crate::ui::line_rgba(0, 7));
        self.draw_lines(g, u, &arc, false, half, crate::ui::line_rgba(0x7fff, 7));
        let (wx, wz) = self.units_to_world(p.x, p.y);
        let r = TILE_SIZE * 0.5;
        let corners = [(wx - r, wz - r), (wx + r, wz - r), (wx + r, wz + r), (wx - r, wz + r)];
        let bx: Vec<[f32; 3]> = corners.iter().map(|&(x, z)| [x, self.terrain.height_at(x, z) + 3.0, z]).collect();
        self.draw_lines(g, u, &bx, true, 1.0, [1.0, 0.95, 0.3, 1.0]);
    }

    /// A person's frame in the palette of an outfit, recoloured on first use and cached (in Classic, in the sprite atlas,
    /// atlas.rs).
    pub(crate) fn outfit_texture(&mut self, g: &mut Gfx, si: usize, view: i32, frame: i32, o: sg_core::bodies::Outfit) -> Option<STex> {
        let i = self.sprites[si].s.frame_index(view, frame);
        if crate::packart::active() {
            if let Some(t) = self.pack_outfit_texture(g, si, i, o) {
                return Some(STex::whole(t));
            }
        }
        if !self.sprites[si].s.recolourable() {
            return None;
        }
        if let Some(t) = self.hd_outfit_texture(g, si, i, o) {
            return Some(STex::whole(t));
        }
        if let Some(&(t, slot)) = self.outfit_atlas.get(&(si, i, o)) {
            if g.atlas_valid(slot) {
                return Some(t);
            }
            self.outfit_atlas.remove(&(si, i, o));
        }
        if let Some(&t) = self.outfit_tex.get(&(si, i, o)) {
            return Some(STex::whole(t));
        }
        if !self.outfit_pals.contains_key(&o) {
            let pal = self.swaps.compose(&o)?;
            self.outfit_pals.insert(o, pal);
        }
        // (an umbrella in the hand has colours of its own, fx_umbrella.rs)
        let pal = self.fx_umbrella_colours(si, self.outfit_pals[&o], &o);
        let img = sg_core::sprites::recolour(&self.sprites[si].s, i, &pal)?;
        if !crate::packart::active() {
            if let Some((t, slot)) = g.atlas_texture(&img) {
                self.outfit_atlas.insert((si, i, o), (t, slot));
                return Some(t);
            }
        }
        self.thin_outfits(g, 6000);
        let t = g.texture(&img, false);
        self.outfit_tex.insert((si, i, o), t);
        Some(STex::whole(t))
    }

    /// Past `most` recoloured frames half of them go (never every texture at once: the golfers on screen would all be made
    /// again together).
    pub(crate) fn thin_outfits(&mut self, g: &mut Gfx, most: usize) {
        if self.outfit_tex.len() <= most {
            return;
        }
        let mut keys: Vec<_> = self.outfit_tex.keys().copied().collect();
        keys.truncate(keys.len() / 2);
        for k in keys {
            if let Some(t) = self.outfit_tex.remove(&k) {
                g.ctx.delete_texture(t);
            }
        }
    }

    /// A frame as a texture of its own (the interface's pictures of people and things, drawn whole).
    pub(crate) fn sprite_texture_whole(&mut self, g: &mut Gfx, si: usize, view: i32, frame: i32) -> TextureId {
        let i = self.sprites[si].s.frame_index(view, frame);
        if let Some(t) = self.sprites[si].tex[i] {
            return t;
        }
        let t = match self.sprite_texture_made(g, si, i) {
            Some(t) => t,
            None => g.texture(&self.sprites[si].s.frame(i), false),
        };
        self.sprites[si].tex[i] = Some(t);
        t
    }

    /// A recoloured frame as a texture of its own (the customise screen's figure).
    pub(crate) fn outfit_texture_whole(
        &mut self,
        g: &mut Gfx,
        si: usize,
        view: i32,
        frame: i32,
        o: sg_core::bodies::Outfit,
    ) -> Option<TextureId> {
        let i = self.sprites[si].s.frame_index(view, frame);
        if crate::packart::active() {
            if let Some(t) = self.pack_outfit_texture(g, si, i, o) {
                return Some(t);
            }
        }
        if let Some(t) = self.hd_outfit_texture(g, si, i, o) {
            return Some(t);
        }
        if let Some(&t) = self.outfit_tex.get(&(si, i, o)) {
            return Some(t);
        }
        if !self.outfit_pals.contains_key(&o) {
            let pal = self.swaps.compose(&o)?;
            self.outfit_pals.insert(o, pal);
        }
        let pal = self.outfit_pals[&o];
        let img = sg_core::sprites::recolour(&self.sprites[si].s, i, &pal)?;
        let t = g.texture(&img, false);
        self.outfit_tex.insert((si, i, o), t);
        Some(t)
    }

    /// A frame's texture from a content pack's art or HD art, when either is on.
    fn sprite_texture_made(&mut self, g: &mut Gfx, si: usize, i: usize) -> Option<TextureId> {
        // (a content pack's object sheet is drawn from its own sheet whether or not a pack's art is mounted: mods_ui.rs)
        if crate::packart::active() || !self.pack_art.is_empty() {
            if let Some(t) = self.pack_sprite_texture(g, si, i) {
                return Some(t);
            }
        }
        if crate::hd::active() {
            if let Some(img) = self.hd.sprites.get(&si).and_then(|h| h.frame(i)) {
                return Some(g.texture_hd(&img));
            }
        }
        None
    }

    pub(crate) fn sprite_texture(&mut self, g: &mut Gfx, si: usize, view: i32, frame: i32) -> STex {
        let i = self.sprites[si].s.frame_index(view, frame);
        if let Some(t) = self.sprites[si].tex[i] {
            return STex::whole(t);
        }
        if let Some(&(t, slot)) = self.sprite_atlas.get(&(si, i)) {
            if g.atlas_valid(slot) {
                return t;
            }
            self.sprite_atlas.remove(&(si, i));
        }
        if let Some(t) = self.sprite_texture_made(g, si, i) {
            self.sprites[si].tex[i] = Some(t);
            return STex::whole(t);
        }
        // the frame made RGBA once, for the atlas or else its own texture
        let img = self.sprites[si].s.frame(i);
        if let Some((t, slot)) = g.atlas_texture(&img) {
            self.sprite_atlas.insert((si, i), (t, slot));
            return t;
        }
        let t = g.texture(&img, false);
        self.sprites[si].tex[i] = Some(t);
        STex::whole(t)
    }

    /// Props as camera-facing quads. Sprites are pre-rendered, so they ignore lighting and depth: ground overlays first, then
    /// each sprite's shadow and body together, far to near (painter's order).
    fn draw_props(&mut self, g: &mut Gfx, u: &Uniforms) {
        if !self.show_props || self.props.is_empty() {
            return;
        }
        // (Enhanced graphics has done it before the ground)
        if !std::mem::take(&mut self.fx.cast.moved) {
            self.update_props();
        }
        if self.follow {
            if let Some(gl) = self.club.g.iter().take(sg_core::golfer::SLOTS).find(|g| g.hole > 0 && g.hole < 19) {
                let (x, z) = self.units_to_world(gl.x, gl.y);
                self.cam_x = x;
                self.cam_z = z;
            }
        }
        let mv = self.mv;
        let (rx, ry, rz) = (mv[0], mv[4], mv[8]); // eye X axis in world space
        let (ux, uy, uz) = (mv[1], mv[5], mv[9]); // eye Y axis in world space
                                                  // The sprites were rendered at 4 camera yaws, 90 degrees apart; 8 view sprites (people) face 45 degree steps.
        let quarter = ((self.view_rot() / 90.0).round() as i32 % 4 + 4) % 4;
        let s = SPRITE_UNITS_PER_PIXEL;
        let px = self.upp * crate::ui::view_scale(self.draw_w, self.draw_h); // world units per 800 x 600 pixel
        let mut items: Vec<(f32, usize)> = Vec::new();
        // where each prop is drawn: between the last two ticks with Enhanced's smooth motion (enhanced.rs), else where it is
        let smooth = crate::enhanced::smooth_motion();
        let shown: Vec<(f32, f32, f32)> = if smooth { self.props.iter().map(|p| self.shown_at(p)).collect() } else { Vec::new() };
        for (i, p) in self.props.iter().enumerate() {
            if p.hidden || self.scenery_hidden(p) {
                continue;
            }
            let (x, z) = if smooth { (shown[i].0, shown[i].1) } else { (p.x, p.z) };
            let y = if p.beyond > 0.0 { self.beyond_height(x, z) } else { self.terrain.height_at(x, z) };
            if self.behind_cliff(p, x, z) {
                continue;
            }
            items.push((mv[2] * x + mv[6] * y + mv[10] * z, i));
        }
        items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let land = if crate::fx_shadow::hide_art_shadows() { None } else { self.seen_land() };
        let quad = |app: &mut App, g: &mut Gfx, si: Option<usize>, pi: usize, shadow: bool| {
            let Some(si) = si else { return };
            let mut p = app.props[pi].clone();
            if let Some(&(x, z, lift)) = shown.get(pi) {
                (p.x, p.z, p.lift) = (x, z, lift);
            }
            let view = app.prop_view(&p, si, quarter);
            let sp = &app.sprites[si].s;
            let (w, h, ax, ay) = (sp.w as f32, sp.h as f32, sp.anchor_x as f32, sp.anchor_y as f32);
            let st = match p.outfit.filter(|_| !shadow) {
                Some(o) => app.outfit_texture(g, si, view, p.frame, o).unwrap_or_else(|| app.sprite_texture(g, si, view, p.frame)),
                None => app.sprite_texture(g, si, view, p.frame),
            };
            // (Enhanced graphics draws whole textures: the atlas is Classic's, atlas.rs)
            let tex = st.id;
            // Enhanced graphics only: a sprite well off the screen stops here, its picture made and ready for when the view
            // reaches it (each is a draw of its own there, with more made for its shadow, its colours and its glow). The
            // room left is several times what the wind, the tilt and the padded pictures move or add.
            if crate::fx::active() {
                let ground = if p.beyond > 0.0 { app.beyond_height(p.x, p.z) } else { app.terrain.height_at(p.x, p.z) };
                let up = if shadow { 0.0 } else { p.lift };
                let room = 1.5 * (w + h + ax.abs() + ay.abs() + 32.0) * s * p.scale + (p.shift.0.abs() + p.shift.1.abs()) * px * 2.0;
                if !on_screen(&u.mvp, [p.x, ground + up, p.z], room) {
                    return;
                }
            }
            // Enhanced graphics only: the art's own shadow frame, softened (fx.rs), and a flag's mirrored when the wind blows
            // the flag the other way (fx_nature.rs)
            let flag_shadow = match p.body.filter(|_| shadow && crate::fx::active()) {
                Some(b) => {
                    let (fi, bfi) = (app.sprites[si].s.frame_index(view, p.frame), app.sprites[b].s.frame_index(view, p.frame));
                    let soft = crate::fx::settings().soft_sprite_shadows;
                    app.fx_flag_shadow(g, si, fi, b, bfi, p.x, p.z, soft, tex)
                }
                None => None,
            };
            let tex = match flag_shadow {
                Some(t) => t,
                None if shadow && crate::fx::active() => app.fx_shadow(g, si, view, p.frame, tex).unwrap_or(tex),
                None => tex,
            };
            // Enhanced graphics only: the time of day, rain and clouds tint the pre-lit sprite (fx_light.rs); the seasons
            // recolour trees, the wind bends them, lit windows glow at dusk (fx_nature.rs, fx_night.rs)
            let tint = if crate::fx::active() { app.fx_sprite_tint(p.x, p.z, shadow) } else { None };
            // a rock or ripple in the water is dimmed as the water's shadow over it is (fx_shadow.rs)
            let tint = match if p.in_water && crate::fx::active() { app.fx_water_dim(p.x, p.z) } else { None } {
                Some(d) => {
                    let t = tint.unwrap_or([1.0; 4]);
                    Some([t[0] * d[0], t[1] * d[1], t[2] * d[2], t[3]])
                }
                None => tint,
            };
            // a tree past the property (beyond.rs): no wind or glow, faded into the haze, and drawn softened below
            let soft = p.beyond > 0.0;
            let tint = if soft {
                let t = tint.unwrap_or([1.0; 4]);
                Some([t[0] * 0.94, t[1] * 0.96, t[2] * 0.94, t[3] * (1.0 - 0.9 * p.beyond)])
            } else {
                tint
            };
            let smoke = if crate::fx::active() && !shadow && !soft && !p.flat { app.fx_smoking(si, view, p.x, p.z) } else { Vec::new() };
            let plain = tex;
            let (tex, bend, glow) =
                if crate::fx::active() && !shadow { app.fx_sprite_extras(g, si, view, &p, tex) } else { (tex, None, None) };
            // (a softened tree keeps the season's colours, not the wind)
            let (bend, glow) = if soft { (None, None) } else { (bend, glow) };
            // the art's painted shadow of what sways goes with it (fx_shadow.rs): its bend, and how tall what casts it is
            let sway = match p.body.filter(|_| shadow && !soft && crate::fx::active()) {
                Some(b) => {
                    let bfi = app.sprites[b].s.frame_index(view, p.frame);
                    app.fx_shadow_sway(b, bfi, p.x, p.z).map(|bend| (bend, app.sprites[b].s.anchor_y as f32 * s * p.scale))
                }
                None => None,
            };
            // softened, as a blurred copy of its frame: drawn once; in the season's colours, twice a little apart (and a
            // shadow as it is)
            let (tex, copies) = match (soft, shadow) {
                (true, false) if tex == plain => match app.beyond_soft_tree(g, si, view, p.frame) {
                    Some(t) => (t, 1),
                    None => (tex, 2),
                },
                (true, false) => (tex, 2),
                _ => (tex, 1),
            };
            let ground = if soft { app.beyond_height(p.x, p.z) } else { app.terrain.height_at(p.x, p.z) };
            let y = ground + if shadow { 0.0 } else { p.lift };
            // the exe's screen offset, in world units along the eye's axes; a flat picture's (a waterfall's) is a step along
            // the ground, so tilted (views.rs Warp) it is stretched as the ground is
            let up = if p.flat { app.sprite_warp().ground } else { 1.0 };
            let (ox, oy) = (p.shift.0 * px, -p.shift.1 * px * up);
            let p = Prop { x: p.x + rx * ox + ux * oy, z: p.z + rz * ox + uz * oy, ..p };
            let y = y + ry * ox + uy * oy;
            let y0 = y;
            let s = s * p.scale;
            let (l, r) = (-ax * s, (w - ax) * s);
            let (t, b) = (ay * s, -(h - ay) * s); // up is positive
                                                  // a mirrored prop (a left-handed golfer's swing) is flipped left to right about its anchor
            let flip = if p.mirror { -1.0 } else { 1.0 };
            // the frame's place on its texture (all of it, or its part of an atlas page)
            let uv = if tex == st.id { st } else { STex::whole(tex) };
            // More zoom and tilt (views.rs Warp): the picture's ground stretched like the course, what stands on it like a
            // height; a flat base or a shadow is all ground
            let warp = app.sprite_warp();
            // a shadow, and a building's lot under it, are reshaped with what casts it (a building by its picture's shape),
            // so the part the original hides behind the walls or a tree's crown stays hidden: stretched as ground it
            // showed as smears behind roofs and trees
            let ground_only = p.flat && p.shape_of.is_none();
            // a building's shape across its picture (views.rs shape), in world units from the anchor
            let edges: Vec<crate::views::Column> = if !warp.is_none() && !ground_only && p.foot > 0.0 {
                match (p.shape_of, shadow, p.body) {
                    (Some(m), _, _) => app.base_edges(m, view, 0),
                    (None, true, Some(b)) => app.base_edges(b, view, p.frame),
                    _ => app.base_edges(si, view, p.frame),
                }
                .iter()
                .map(|c| crate::views::Column { x: c.x * s, base: c.base * s, back: c.back * s, top: c.top * s })
                .collect()
            } else {
                Vec::new()
            };
            let edge_at = |x: f32| -> crate::views::Column {
                match edges.iter().position(|e| e.x >= x) {
                    None => edges.last().copied().unwrap_or_default(),
                    Some(0) => edges[0],
                    Some(k) => {
                        let (a, b) = (edges[k - 1], edges[k]);
                        let f = (x - a.x) / (b.x - a.x).max(1e-6);
                        let m = |u: f32, v: f32| u + (v - u) * f;
                        crate::views::Column { x, base: m(a.base, b.base), back: m(a.back, b.back), top: m(a.top, b.top) }
                    }
                }
            };
            // a tree keeps its round crown, a person shrinks less (views.rs Warp::y_tree, y_figure)
            let tree = !ground_only && (p.tree || p.scenic);
            let figure = !ground_only && (p.golfer.is_some() || p.employee.is_some());
            let reshape = |cx: f32, cy: f32| {
                if warp.is_none() {
                    cy
                } else if tree {
                    warp.y_tree(cy, t)
                } else if figure {
                    warp.y_figure(cy)
                } else {
                    warp.y(cy, edge_at(cx), ground_only)
                }
            };
            // Enhanced graphics only: the morning mist veiling what stands in it (fx_nature.rs), drawn as the sprite's
            // silhouette in the mist's colour over it, thinning up the sprite
            let veil = if crate::fx::active() && !shadow && !soft && !ground_only {
                let d = app.fx_mist_at(p.x, p.z);
                (d > 0.01).then(|| {
                    let fi = app.sprites[si].s.frame_index(view, p.frame);
                    let c = app.fx.atmos.mist_col;
                    (app.fx_silhouette(g, si, fi, plain), [c[0], c[1], c[2], d])
                })
            } else {
                None
            };
            // Enhanced graphics' Wet shine (the port's own): in and after rain what stands on the course (not the people or
            // the animals) is a little darker, and a pale sheen of the sky lies along its tops, drying as the ground dries
            let wet = app.fx.atmos.wet;
            let t_top = t.max(1e-3);
            let shine = if crate::fx::active()
                && crate::fx::settings().wet_shine
                && wet > 0.02
                && !shadow
                && !soft
                && !ground_only
                && !figure
                && !p.ambient
            {
                let fi = app.sprites[si].s.frame_index(view, p.frame);
                let c = app.fx.atmos.sky_low;
                let k = wet.min(1.0);
                // (leaves only glisten: a tree's crown takes less of the sheen than a roof or a rock)
                let most = if p.tree { 0.08 } else { 0.18 };
                Some((app.fx_silhouette(g, si, fi, plain), [0.72 + 0.28 * c[0], 0.74 + 0.26 * c[1], 0.78 + 0.22 * c[2], most * k]))
            } else {
                None
            };
            let tint = match shine {
                Some(_) => {
                    let t = tint.unwrap_or([1.0; 4]);
                    let d = 1.0 - 0.12 * wet.min(1.0);
                    Some([t[0] * d, t[1] * d, t[2] * (d + 0.02), t[3]])
                }
                None => tint,
            };
            // (one of a world event's herd coming into sight or leaving it)
            let tint = if p.fade > 0.0 {
                let t = tint.unwrap_or([1.0; 4]);
                Some([t[0], t[1], t[2], t[3] * (1.0 - p.fade)])
            } else {
                tint
            };
            // what this pass draws: the picture and its colour (0), the mist's silhouette (1), or the wet sheen's (2)
            let pass = std::cell::Cell::new((uv, tint, 0u8));
            let c = |cx: f32, cy: f32, tu: f32, tv: f32| {
                let (uv, tint, layer) = pass.get();
                let up = cy;
                let cy = reshape(cx, cy);
                let cx = cx * flip;
                let (tu, tv) = uv.at(tu, tv);
                let v = match p.fall {
                    Some(f) => {
                        let at = f.at(cx / s, -up / s);
                        Vert::new(at[0], at[1], at[2], tu, tv)
                    }
                    None => Vert::new(p.x + rx * cx + ux * cy, y + ry * cx + uy * cy, p.z + rz * cx + uz * cy, tu, tv),
                };
                match tint {
                    // the mist lies low: full at the ground, a little less than half as thick at the top of a tall sprite
                    Some(t) if layer == 1 => v.col([t[0], t[1], t[2], t[3] * (1.0 - 0.55 * (up / (64.0 * s)).clamp(0.0, 1.0))]),
                    // the sheen on what faces the sky: strongest along the top, none at the foot
                    Some(t) if layer == 2 => v.col([t[0], t[1], t[2], t[3] * (up / t_top).clamp(0.0, 1.0).powf(2.5)]),
                    Some(t) => v.col(t),
                    None => v,
                }
            };
            // the art's painted shadow ends where the land does, as the cast ones do (fx_shadow.rs)
            let land = land.as_ref().filter(|_| shadow && !soft);
            let put = |g: &mut Gfx, tex: miniquad::TextureId, q: [Vert; 4]| match land.and_then(|l| l.cut(&q)) {
                Some(v) => g.tris(Mode::Flat, Some(tex), u, &v),
                None => g.quad(Mode::Flat, Some(tex), u, q),
            };
            // (one that sways is somewhere else in every frame, so its cut is not kept)
            let put_moving = |g: &mut Gfx, q: [Vert; 4]| match land.and_then(|l| l.cut_now(&q)) {
                Some(v) => g.tris(Mode::Flat, Some(tex), u, &v),
                None => g.quad(Mode::Flat, Some(tex), u, q),
            };
            // Enhanced graphics only: a golfer, a member of staff or an animal lit by the sun of the hour (fx_figure.rs)
            let sunlit = if crate::fx::active() && !shadow && !p.flat { app.fx_figure_light(si, view, p.frame, p.mirror) } else { None };
            let draw = |g: &mut Gfx, tex: miniquad::TextureId| match bend {
                _ if sunlit.is_some() && pass.get().2 == 0 => {
                    let lit = sunlit.as_ref().expect("checked above");
                    let at = |f: crate::fx_figure::Corner| {
                        let v = c(l + (r - l) * f.u, t + (b - t) * f.v, f.u, f.v);
                        let k = v.color;
                        v.col([k[0] * f.col[0], k[1] * f.col[1], k[2] * f.col[2], k[3]])
                    };
                    for q in lit.quads() {
                        put(g, tex, q.map(at));
                    }
                }
                Some(bend) => {
                    for q in crate::fx_nature::strips(l, r, t, b, bend) {
                        put(g, tex, q.map(|(x, y, tu, tv)| c(x, y, tu, tv)));
                    }
                }
                // tilted, a building is drawn in the columns of its shape (views.rs Warp), each reshaped evenly
                None if edges.len() > 1 => {
                    let mut xs: Vec<f32> = edges.iter().map(|e| e.x).filter(|&x| x > l && x < r).collect();
                    xs.insert(0, l);
                    xs.push(r);
                    // and in rows: the stretch changes across the columns, and one tall quad per column bends the picture
                    // along its diagonal (saw-toothed rails, awnings and flower beds)
                    const ROWS: usize = 16;
                    for w in xs.windows(2) {
                        let (x0, x1) = (w[0], w[1]);
                        let (u0, u1) = ((x0 - l) / (r - l), (x1 - l) / (r - l));
                        for k in 0..ROWS {
                            let (v0, v1) = (k as f32 / ROWS as f32, (k + 1) as f32 / ROWS as f32);
                            let (y0, y1) = (t + (b - t) * v0, t + (b - t) * v1);
                            put(g, tex, [c(x0, y0, u0, v0), c(x1, y0, u1, v0), c(x1, y1, u1, v1), c(x0, y1, u0, v1)]);
                        }
                    }
                }
                // softened: four copies apart by a share of the picture's height, so the land past the property stays out of
                // focus at any zoom
                None if copies > 1 => {
                    let j = (0.03 * (t - b)).max(1.5 * px);
                    for (dx, dy) in [(-j, -j), (j, j)] {
                        // (each copy's share of the whole)
                        let o = |v: Vert| Vert {
                            pos: [v.pos[0] + rx * dx + ux * dy, v.pos[1] + ry * dx + uy * dy, v.pos[2] + rz * dx + uz * dy],
                            color: [v.color[0], v.color[1], v.color[2], 1.0 - (1.0 - v.color[3]).sqrt()],
                            ..v
                        };
                        g.quad(
                            Mode::Flat,
                            Some(tex),
                            u,
                            [c(l, t, 0.0, 0.0), c(r, t, 1.0, 0.0), c(r, b, 1.0, 1.0), c(l, b, 0.0, 1.0)].map(o),
                        );
                    }
                }
                None => put(g, tex, [c(l, t, 0.0, 0.0), c(r, t, 1.0, 0.0), c(r, b, 1.0, 1.0), c(l, b, 0.0, 1.0)]),
            };
            match sway {
                // in a grid: each corner goes as far as the point of the tree whose shadow it is
                Some((bend, tall)) => {
                    const COLS: usize = 6;
                    const ROWS: usize = 3;
                    let at = |i: usize, j: usize| {
                        let (tu, tv) = (i as f32 / COLS as f32, j as f32 / ROWS as f32);
                        let (x, y) = (l + (r - l) * tu, t + (b - t) * tv);
                        c(x + bend.shift(crate::fx_shadow::painted_height(x, y, [ux, uy, uz]), tall), y, tu, tv)
                    };
                    for (i, j) in (0..ROWS).flat_map(|j| (0..COLS).map(move |i| (i, j))) {
                        put_moving(g, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                    }
                }
                None => draw(g, tex),
            }
            if let Some((sil, col)) = shine {
                pass.set((STex::whole(sil), Some(col), 2));
                draw(g, sil);
            }
            if let Some((sil, col)) = veil {
                pass.set((STex::whole(sil), Some(col), 1));
                draw(g, sil);
            }
            if let Some((gt, alpha)) = glow {
                let e = crate::fx_night::GLOW_PAD as f32 * s;
                let w = |x: f32, y: f32, tu: f32, tv: f32| {
                    let y = reshape(x, y);
                    Vert::new(p.x + rx * x + ux * y, y0 + ry * x + uy * y, p.z + rz * x + uz * y, tu, tv).col([1.0, 1.0, 1.0, alpha])
                };
                g.quad(
                    Mode::Flat,
                    Some(gt),
                    u,
                    [w(l - e, t + e, 0.0, 0.0), w(r + e, t + e, 1.0, 0.0), w(r + e, b - e, 1.0, 1.0), w(l - e, b - e, 0.0, 1.0)],
                );
            }
            // Enhanced graphics' Chimney smoke (fx_smoke.rs), over its building and under what stands nearer
            for &(mx, my, seed, k) in &smoke {
                let (x, y) = ((mx - ax) * s, reshape((mx - ax) * s, (ay - my) * s));
                let at = [p.x + rx * x + ux * y, y0 + ry * x + uy * y, p.z + rz * x + uz * y];
                // (tilted, the smoke climbs as the buildings' height is stretched)
                let tall = s * warp.height;
                let (right, up) = ([rx * s, ry * s, rz * s], [ux * tall, uy * tall, uz * tall]);
                app.fx_smoke(g, u, (seed, k), at, right, up, tint.unwrap_or([1.0; 4]));
            }
        };
        // a flower bed piece sprite keeps the palette it is drawn in and a weedy bed is drawn in the one kept (App::bed_palette),
        // so the beds are walked in the exe's tile loop order (0x410604: b outer, a inner, both rising, tiles on the screen
        // only) to find each weedy bed's colour
        let mut beds: Vec<(i32, i32, usize)> = Vec::new();
        for &(_, i) in &items {
            if let Some((_, _, a, b)) = self.props[i].bed {
                if self.tile_on_screen(a, b).is_some() {
                    beds.push((b, a, i));
                }
            }
        }
        beds.sort_unstable();
        let mut weedy: Vec<(usize, Option<usize>)> = Vec::new();
        for &(_, _, i) in &beds {
            let Some((id, pal, _, _)) = self.props[i].bed else { continue };
            let k = (id - 0x1a2) as usize;
            if pal != WEEDY_BED {
                self.bed_palette[k] = pal;
            } else if self.bed_palette[k] != 0 {
                let kept = self.decor_sprite(id, self.bed_palette[k]).0;
                weedy.push((i, kept));
            }
        }
        // Enhanced graphics' water draws the shadows on itself, fainter than the ground's (fx_shadow.rs): the rocks and ripples
        // in it are drawn after those are laid on the ground, or they would stand out dark in every shadow
        let after = crate::fx::active() && self.fx.has_water() && self.fx_cast_mask().is_some();
        for &(_, i) in &items {
            if self.props[i].flat && !(after && self.props[i].in_water) {
                let b = weedy.iter().find(|w| w.0 == i).and_then(|w| w.1).or(self.props[i].body);
                quad(self, g, b, i, false);
            }
        }
        // Enhanced graphics only: shadows cast along the sun, on the ground under every sprite (fx_shadow.rs)
        if crate::fx::active() {
            // the footprints and the buggies' tracks, under the shadows (fx_tracks.rs)
            self.fx_tracks_draw(g, u);
            self.fx_cast_shade(g);
            for &(_, i) in items.iter().filter(|_| after) {
                if self.props[i].flat && self.props[i].in_water {
                    quad(self, g, self.props[i].body, i, false);
                }
            }
            // the evening's pools of lamp and window light on the ground (fx_night.rs)
            self.fx_light_pools(g, u);
            // and the shadows of those who walk through the lamps' (fx_lamplight.rs)
            self.fx_lamp_shadows(g, u);
            // the grass the dawn's sprinklers water (fx_dawn.rs)
            self.fx_sprinkler_wet(g, u);
        }
        let art_shadows = !crate::fx_shadow::hide_art_shadows();
        let by_water = if crate::fx::active() { std::mem::take(&mut self.fx.cast.by_water) } else { Default::default() };
        // the exe composites each sprite's shadow under its body when it loads them (0x43d740 draws NameShadow.flc, then
        // Name.flc over it, into the same frames), so a sprite's shadow is drawn with it in the depth order: a nearer
        // sprite's shadow falls over a farther sprite
        // the bank rocks are queued with the sprites (wild_ui's bank_rock_quads)
        let mut rocks = self.bank_rock_quads();
        rocks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let rock_tex = self.cliffs.tex;
        let mut next_rock = 0;
        // Enhanced graphics only: the evening's lamps, in the sprites' order (fx_night.rs)
        let lamp_tex = if crate::fx::active() { Some(crate::fx::gpu(g).dot) } else { None };
        let mut lamps: Vec<(f32, Option<miniquad::TextureId>, Vec<Vert>)> =
            if crate::fx::active() { self.fx_lamp_quads(px).into_iter().map(|(k, v)| (k, lamp_tex, v)).collect() } else { Vec::new() };
        // and the Path styles and lamps extra's lamp posts (paths_lamps.rs)
        lamps.extend(self.lamp_quads(g.white, lamp_tex));
        // Enhanced graphics only: the dawn's sprinklers, in the same order (fx_dawn.rs)
        if crate::fx::active() {
            lamps.extend(self.fx_sprinkler_quads(g.white));
            // and the tournament gallery's ropes (fx_crowd.rs)
            lamps.extend(self.fx_rope_quads(g.white));
        }
        lamps.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut next_lamp = 0;
        for &(key, i) in &items {
            while next_rock < rocks.len() && rocks[next_rock].0 < key {
                g.tris(Mode::Flat, rock_tex, u, &rocks[next_rock].1);
                next_rock += 1;
            }
            while next_lamp < lamps.len() && lamps[next_lamp].0 < key {
                g.tris(Mode::Flat, lamps[next_lamp].1, u, &lamps[next_lamp].2);
                next_lamp += 1;
            }
            // (what stands by the water has cast its shadow with the others: fx_shadow.rs)
            let sh = self.props[i].shadow.filter(|_| art_shadows && !by_water.contains(&i));
            quad(self, g, sh, i, true);
            if !self.props[i].flat {
                let b = self.props[i].body;
                quad(self, g, b, i, false);
            }
        }
        for r in &rocks[next_rock..] {
            g.tris(Mode::Flat, rock_tex, u, &r.1);
        }
        for l in &lamps[next_lamp..] {
            g.tris(Mode::Flat, l.1, u, &l.2);
        }
        self.draw_balls(g, u);
    }

    /// Whether scenery at (x, z) stands behind a cliff's top, more than half of it hidden.
    pub(crate) fn behind_cliff(&self, p: &Prop, x: f32, z: f32) -> bool {
        if !(p.tree || p.scenic || p.ambient) || p.beyond != 0.0 {
            return false;
        }
        let (a, b) = self.terrain.tile_of(x, z);
        let up = self.behind_land(a, b);
        let tall = p.body.map_or(0.0, |b| self.sprites[b].s.anchor_y as f32) * SPRITE_UNITS_PER_PIXEL * p.scale;
        up > HEIGHT_STEP && (up - p.lift) * self.mv[5] > tall * 0.5
    }

    /// The view of a prop's sprite drawn with the camera turned `quarter` quarter turns.
    pub(crate) fn prop_view(&self, p: &Prop, si: usize, quarter: i32) -> i32 {
        let views = self.sprites[si].s.views;
        let mut view = if views >= 8 {
            (quarter * 2) % 8
        } else if views >= 4 {
            (quarter + p.facing).rem_euclid(views)
        } else if views == 2 {
            // two views (a scenic bridge, a deck): the prop's own facing counts, as for four (0x41192c picks the bridge's
            // view from the paths at its ends; issue #53)
            (quarter + p.facing).rem_euclid(2)
        } else {
            0
        };
        if views >= 8 && p.heading > -999.0 {
            // View 0 faces world -X (heading 180); each further view turns 45 degrees counter clockwise on screen, i.e.
            // heading - 45; a 90 degree camera turn adds 2 views.
            let k = ((180.0 - p.heading) / 45.0).round() as i32;
            view = ((k + 2 * quarter) % 8 + 8) % 8;
        }
        if let Some(v) = p.view {
            view = v.rem_euclid(views.max(1));
        }
        if p.mirror && views >= 8 {
            // a mirrored prop (a left-handed golfer's address and swing): the view whose mirror image sends the ball the same
            // way on the screen. A golf clip's view sends it the way a walker in that view faces: 3 to the screen's right and
            // 7 to its left, which the mirror swaps, 1 and 5 down and up the screen, which it keeps, so view k is drawn from
            // view 2 - k. (Up to 0.6.4 it was 6 - k, which kept the body's facing and so aimed the other way.)
            view = (2 - view).rem_euclid(8);
        }
        view
    }

    /// The balls (0x41557f, for every golfer with a ball): the 2 x 2 white cut at (192, 0) of BLDG.PCX with the 2 x 2 black
    /// cut under it (192, 2) as its shadow, a pixel below the ground point; a ball resting on ground whose hazard byte is
    /// above 0 (rough, sand and the like) is a white dash two pixels long instead, without a shadow. Both cuts are queued at
    /// scale 4, so they are 2 pixels at the closest zoom and shrink with it. A sweet shot (golfer flag 0x400000) leaves a
    /// yellow streak 2 pixels wide from where the ball was drawn last frame. A ball in the air is drawn `ball_lift` pixels
    /// straight up the screen from its ground point.
    fn draw_balls(&mut self, g: &mut Gfx, u: &Uniforms) {
        use sg_core::golfer::flag;
        let mv = self.mv;
        let (rx, ry, rz) = (mv[0], mv[4], mv[8]);
        let (ux, uy, uz) = (mv[1], mv[5], mv[9]);
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        let px = self.upp * vscale; // world units per 800 x 600 pixel
                                    // off the original's own views (Enhanced's smooth zoom, More zoom and tilt) the ball keeps its size on the course, but
                                    // is never smaller than the original draws it
        let art = if self.air_scale().is_some() { self.art_scale() } else { self.exe_zoom() / 4.0 };
        let side = (2.0 * art).max(1.0f32);
        let dash = art.max(1.0);
        if self.ball_trail.len() != self.club.g.len() {
            self.ball_trail = vec![None; self.club.g.len()];
        }
        // Enhanced graphics only: the trails behind balls in the air, under the balls (fx_ball.rs)
        if crate::fx::active() {
            self.fx_ball_trails(g, u);
        }
        // Enhanced graphics' night sky (fx_stars.rs): after dark the balls are a glowing fluorescent yellow
        let night = if crate::fx::active() { self.fx.atmos.night_balls } else { 0.0 };
        let white = [1.0 - 0.12 * night, 1.0, 1.0 - 0.85 * night, 1.0];
        let black = [0.0, 0.0, 0.0, 1.0];
        let dot = if night > 0.0 { Some(crate::fx::gpu(g).dot) } else { None };
        // the glow round a night ball, `r` pixels across
        let halo = |g: &mut Gfx, p: [f32; 3], r: f32| {
            let Some(dot) = dot else { return };
            let col = [0.85, 1.0, 0.25, 0.45 * night];
            let c = |cx: f32, cy: f32, tu: f32, tv: f32| {
                let (cx, cy) = (cx * px, cy * px);
                Vert::new(p[0] + rx * cx + ux * cy, p[1] + ry * cx + uy * cy, p[2] + rz * cx + uz * cy, tu, tv).col(col)
            };
            let (a, b, cc, d) = (c(-r, r, 0.0, 0.0), c(r, r, 1.0, 0.0), c(r, -r, 1.0, 1.0), c(-r, -r, 0.0, 1.0));
            g.tris(Mode::Flat, Some(dot), u, &[a, b, cc, a, cc, d]);
        };
        let yellow = crate::ui::line_rgba(0x7f9c, 7); // a Terrain::drawLine at alpha 7 tenths (0x415809)
                                                      // a w x h pixel box, its top left (dx, dy) pixels from a world point (screen y down)
        let quad = |g: &mut Gfx, p: [f32; 3], dx: f32, dy: f32, w: f32, h: f32, col: [f32; 4]| {
            let c = |cx: f32, cy: f32| {
                let (cx, cy) = (cx * px, -cy * px);
                Vert::new(p[0] + rx * cx + ux * cy, p[1] + ry * cx + uy * cy, p[2] + rz * cx + uz * cy, 0.0, 0.0).col(col)
            };
            let (a, b, cc, d) = (c(dx, dy), c(dx + w, dy), c(dx + w, dy + h), c(dx, dy + h));
            g.tris(Mode::Flat, None, u, &[a, b, cc, a, cc, d]);
        };
        // the golfers' balls only: the hole tool's trial golfer past them (sg_core::holetool::TRIAL) keeps the last ball of
        // its layout pass at the cup of the hole it planned, which the exe never draws (its golfer table ends at SLOTS)
        for i in 0..self.club.g.len().min(sg_core::golfer::SLOTS) {
            let gl = &self.club.g[i];
            if gl.bx == 0 || gl.hole <= 0 || gl.hole >= 19 || gl.flags & flag::PENALTY != 0 {
                self.ball_trail[i] = None;
                continue;
            }
            // with Enhanced's smooth motion the ball is drawn between its places at the last two ticks (enhanced.rs)
            let smooth = self.shown_ball(i);
            let (bx, bz) = match smooth {
                Some((x, y, _)) => {
                    let (x0, z0) = self.units_to_world(0, 0);
                    let k = TILE_SIZE / sg_core::staff::UNIT as f32;
                    (x0 + x * k, z0 + y * k)
                }
                None => self.units_to_world(gl.bx, gl.by),
            };
            let gy = self.terrain.height_at(bx, bz);
            let ground = [bx, gy, bz];
            let resting = (gl.flags & flag::BALL_MOVING == 0 || gl.speed <= 0x400) && gl.bz == 0;
            let hazard = self.course.hazard[self.course.tile_type(gl.bx, gl.by).min(22) as usize];
            if resting && hazard > 0 {
                halo(g, [ground[0] + rx * px * dash, ground[1] + ry * px * dash, ground[2] + rz * px * dash], 2.5 * side);
                quad(g, ground, 0.0, 0.0, 2.0 * dash, dash, white);
                self.ball_trail[i] = Some(ground);
                continue;
            }
            let half = side / 2.0;
            // (a ball out over the land's edge has nothing under it to shade)
            if !self.shadows_end() || self.fx_on_land_at(bx, bz) {
                quad(g, ground, -half, 1.0 - half, side, side, black);
            }
            let lift = match smooth {
                // the height between ticks, not stepped to whole pixels
                Some((_, _, h)) => self.ball_height_px(h) * px,
                None if self.air_scale().is_some() => self.ball_height_px(gl.bz as f32) * px,
                None => sg_core::flight::ball_lift(gl.bz, self.exe_zoom()) * px,
            };
            let ball = [bx + ux * lift, gy + uy * lift, bz + uz * lift];
            halo(g, ball, 2.5 * side);
            quad(g, ball, -half, -half, side, side, white);
            if gl.flags & flag::SWEET != 0 {
                if let Some(prev) = self.ball_trail[i] {
                    self.draw_lines(g, u, &[prev, ball], false, vscale, yellow);
                }
            }
            self.ball_trail[i] = Some(ball);
        }
        // Enhanced graphics only: sand, water or grass thrown up where balls came down (fx_ball.rs)
        if crate::fx::active() {
            self.fx_ball_impacts(g, u);
            // and the birds, butterflies and falling leaves (fx_life.rs)
            self.fx_life(g, u);
        }
    }

    /// A line through world points, `px` pixels either side, closed into a loop or not.
    pub(crate) fn draw_lines(&self, g: &mut Gfx, u: &Uniforms, pts: &[[f32; 3]], closed: bool, px: f32, col: [f32; 4]) {
        let mv = self.mv;
        let (rx, ry, rz, ux, uy, uz) = (mv[0], mv[4], mv[8], mv[1], mv[5], mv[9]);
        let half = self.upp * px;
        let mut v = Vec::new();
        let n = if closed { pts.len() } else { pts.len().saturating_sub(1) };
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let (sx, sy) = (rx * d[0] + ry * d[1] + rz * d[2], ux * d[0] + uy * d[1] + uz * d[2]);
            let l = (sx * sx + sy * sy).sqrt().max(1e-6);
            let (px, py) = (-sy / l * half, sx / l * half);
            let off = [rx * px + ux * py, ry * px + uy * py, rz * px + uz * py];
            let q = |p: [f32; 3], s: f32| Vert::new(p[0] + off[0] * s, p[1] + off[1] * s, p[2] + off[2] * s, 0.0, 0.0).col(col);
            let (a0, a1, b0, b1) = (q(a, -1.0), q(a, 1.0), q(b, -1.0), q(b, 1.0));
            v.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
        }
        g.tris(Mode::Flat, None, u, &v);
    }
}

// ---- screens ------------------------------------------------------------------------------------------------------------------

/// The title's bottom line: the version, then the time played once it is a minute or more.
pub fn title_version_line(played: f64) -> String {
    let v = trf("STR_TITLE_VERSION", &[("VERSION", &crate::update::VERSION)]);
    let played = played.max(0.0) as u64;
    if played < 60 {
        return v;
    }
    format!("{v}  \u{b7}  {}", trf("STR_TITLE_PLAYED", &[("TIME", &crate::support::time_words(played))]))
}

/// The bottom line's room (`App::title_version_room`): the original title's trademark lines end at x 245; the free set's
/// bottom left corner is bare.
pub fn title_version_room(free: bool) -> (f32, f32) {
    (if free { 16.0 } else { 252.0 }, crate::editor::title_button_rect().x - 10.0)
}

impl App {
    /// The room of the title's bottom line (left and right edge): the middle of the bottom strip, right of the original
    /// title's trademark lines and left of Course editor... (editor.rs), so neither is ever written over.
    pub fn title_version_room(&self) -> (f32, f32) {
        // (an expansion's title has its own lines in that corner, title_pack.rs)
        title_version_room(self.on_free_set() && self.title_pack.is_none())
    }
}

/// Regions of the 800x600 title art (read off TitleBASE / TitleUnSel / TitleMO in the disc's Interface folder).
pub const MENU_BTN: [Rect; 6] = [
    Rect::new(40.0, 25.0, 325.0, 120.0),
    Rect::new(415.0, 40.0, 360.0, 135.0),
    Rect::new(12.0, 395.0, 285.0, 100.0),
    Rect::new(508.0, 380.0, 270.0, 95.0),
    Rect::new(285.0, 478.0, 285.0, 105.0),
    Rect::new(718.0, 528.0, 64.0, 64.0),
];
/// The title menu's labels (0x420e.. and the menu's opening 0x40f5c0): Klepto ITC 18 (0x51a028) in 0x6318, centred on the
/// label's point with the text's top 8 below it; "Start New Game" has the theme pack's name in brackets 24 further down.
const MENU_LABEL_KEYS: [&str; 5] =
    ["STR_TITLE_CONTINUE", "STR_TITLE_NEW_GAME", "STR_TITLE_SANDBOX", "STR_TITLE_SELECT_THEME", "STR_TITLE_CHAMPIONSHIP"];
const MENU_LABEL_X: [f32; 5] = [182.0, 573.0, 141.0, 631.0, 415.0];
const MENU_LABEL_Y: [f32; 5] = [66.0, 88.0, 431.0, 409.0, 525.0];
/// The free set's title labels (its plates, tools/freeset_art/uititle.py PLATES): centre x and y, the room and the size.
const FREE_MENU_LABELS: [(f32, f32, f32, f32); 5] = [
    (238.0, 85.0, 190.0, 24.0),
    (636.0, 108.0, 200.0, 30.0),
    (186.0, 447.0, 164.0, 23.0),
    (673.0, 431.0, 156.0, 23.0),
    (459.0, 530.0, 168.0, 23.0),
];

/// Select Difficulty (0x43a400, docs/DECODE_TITLE2.md 5): each item's lit cut in TitleSelDiffMO.pcx (x, y, w, h), where it
/// goes, its hit centre (an ellipse twice as wide as tall, octagonal distance under 80) and its label position.
pub const DIFF_CUTS: [(f32, f32, f32, f32, f32, f32); 4] = [
    (0.0, 0.0, 338.0, 146.0, 193.0, 32.0),
    (400.0, 0.0, 338.0, 146.0, 150.0, 161.0),
    (0.0, 300.0, 332.0, 114.0, 161.0, 320.0),
    (400.0, 300.0, 332.0, 130.0, 200.0, 436.0),
];
pub const DIFF_CENTRES: [(f32, f32); 4] = [(348.0, 107.0), (319.0, 218.0), (320.0, 367.0), (363.0, 495.0)];
pub const DIFF_LABELS: [(f32, f32); 4] = [(388.0, 113.0), (360.0, 227.0), (366.0, 346.0), (402.0, 464.0)];

/// The octagonal distance the exe's hit tests use: max + min / 2.
pub fn oct_dist(dx: f32, dy: f32) -> f32 {
    let (a, b) = (dx.abs(), dy.abs());
    a.max(b) + a.min(b) / 2.0
}

/// The course size button on Select Difficulty (the port's own, docs/PLAYING.md "Course size"): a box in the bottom left.
pub const COURSE_SIZE_RECT: Rect = Rect::new(14.0, 548.0, 300.0, 44.0);
/// Its hover code.
pub const COURSE_SIZE_HIT: i32 = 101;

/// The Game box on Select Difficulty (the port's own, docs/PLAYING.md "Original game or OpenSGolf extras": the presets),
/// a box right of the course size.
/// It starts right of x 472, where the Impossible face's hit area (DIFF_CENTRES[3]) ends at this height.
pub const STYLE_RECT: Rect = Rect::new(480.0, 548.0, 255.0, 44.0);
/// Its hover code.
pub const STYLE_HIT: i32 = 102;

/// Which Select Difficulty item a point is on: 0..3, 100 the back button, 101 the course size, 102 the game style, -1
/// nothing.
pub fn difficulty_hit(vx: f32, vy: f32) -> i32 {
    if oct_dist(vx - 767.0, vy - 557.0) < 25.0 {
        return 100;
    }
    if COURSE_SIZE_RECT.has(vx, vy) {
        return COURSE_SIZE_HIT;
    }
    if STYLE_RECT.has(vx, vy) {
        return STYLE_HIT;
    }
    DIFF_CENTRES.iter().position(|&(cx, cy)| oct_dist((vx - cx) / 2.0, vy - cy) < 80.0).map(|i| i as i32).unwrap_or(-1)
}
/// The four difficulties the manual names, in the exe's order (0 easiest).
pub const DIFFICULTY_KEYS: [&str; 4] =
    ["STR_DIFFICULTY_EASY", "STR_DIFFICULTY_MODERATE", "STR_DIFFICULTY_DIFFICULT", "STR_DIFFICULTY_IMPOSSIBLE"];

/// The lower left dock: centre and radius of each button's hit disc.
pub struct DockBtn {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
}
const fn db(cx: f32, cy: f32, r: f32) -> DockBtn {
    DockBtn { cx, cy, r }
}
/// Measured from Interface/3mainLowerLeft.pcx (the assembled dock sits in the bottom left of the sheet).
pub const DOCK: [DockBtn; 10] = [
    db(43.0, 473.0, 33.0),  // Build Course
    db(117.0, 497.0, 30.0), // Add Buildings
    db(177.0, 536.0, 26.0), // People
    db(32.0, 543.0, 11.0),  // zoom in
    db(31.0, 585.0, 11.0),  // zoom out
    db(17.0, 565.0, 11.0),  // rotate right
    db(47.0, 565.0, 11.0),  // rotate left
    db(75.0, 552.0, 14.0),  // information (course report)
    db(107.0, 568.0, 14.0), // pause
    db(133.0, 583.0, 13.0), // tools (save the course)
];
/// The dock's lit looks (0x432ba0, cuts at 0x5873a8 from the loader 0x447000): sheet cut (x, y, w, h) of the bright blue
/// hover look and where it is drawn (the exe's table at 0x4c7960, picked through 0x4c7994), in our button order. The big
/// buttons' gold look is the same cut 100 to the right, the small ones' 50 to the right.
pub const DOCK_LIT: [(f32, f32, f32, f32, f32, f32); 10] = [
    (0.0, 0.0, 78.0, 81.0, 7.0, 436.0),
    (0.0, 100.0, 78.0, 81.0, 84.0, 463.0),
    (0.0, 200.0, 78.0, 81.0, 146.0, 503.0),
    (600.0, 50.0, 36.0, 38.0, 19.0, 530.0),
    (600.0, 100.0, 36.0, 38.0, 19.0, 573.0),
    (600.0, 150.0, 36.0, 38.0, 4.0, 551.0),
    (600.0, 200.0, 36.0, 38.0, 33.0, 552.0),
    (600.0, 250.0, 36.0, 38.0, 59.0, 535.0),
    (600.0, 300.0, 36.0, 38.0, 94.0, 553.0),
    (600.0, 350.0, 36.0, 38.0, 121.0, 570.0),
];
/// Where the gold trail of dock mode 0, 1 and 2 (cut (300, 100 * mode, 214, 91)) is drawn (0x432d01..0x432db7).
const DOCK_TRAIL: [(f32, f32); 3] = [(34.0, 509.0), (95.0, 525.0), (142.0, 555.0)];

/// The dock's tooltip captions (0x432ba0), in our button order.
pub const DOCK_HELP_KEYS: [&str; 10] = [
    "STR_DOCK_BUILD_COURSE",
    "STR_DOCK_ADD_BUILDINGS",
    "STR_DOCK_PEOPLE",
    "STR_DOCK_ZOOM",
    "STR_DOCK_UNZOOM",
    "STR_DOCK_ROTATE",
    "STR_DOCK_ROTATE",
    "STR_DOCK_INFORMATION",
    "STR_DOCK_PAUSE",
    "STR_DOCK_SYSTEM",
];

/// The pro's shot buttons (panel buttons 4..8) and their option values and keys.
pub const SHOT_NAME_KEYS: [&str; 5] =
    ["STR_PLAIN_SHOT_STRAIGHT", "STR_PLAIN_SHOT_FADE", "STR_PLAIN_SHOT_DRAW", "STR_PLAIN_SHOT_HIGH", "STR_PLAIN_SHOT_LOW"];
pub const SHOT_OPTS: [i32; 5] = [0, -1, 1, 3, 4];
pub const SHOT_KEYS: [&str; 5] = ["S", "F", "D", "H", "L"];

/// Items in the open panel. kind: 0 paint (arg PAINT index), 1 path, 2 raise, 3 lower, 4 building (arg BUILD index), 5 staff.
pub struct PanelItem {
    pub label: String,
    pub kind: i32,
    pub arg: usize,
}

pub fn dock_hit(vx: f32, vy: f32) -> i32 {
    DOCK.iter().position(|b| (vx - b.cx).powi(2) + (vy - b.cy).powi(2) <= b.r * b.r).map(|i| i as i32).unwrap_or(-1)
}

pub fn panel_item_rect(i: usize, cols: usize) -> Rect {
    let cw = if cols == 1 { 540.0 } else { 182.0 };
    Rect::new(232.0 + (i % cols) as f32 * cw, 462.0 + (i / cols) as f32 * 18.5, cw - 4.0, 17.0)
}

const MONTH_KEYS: [&str; 12] = [
    "STR_MONTH_JANUARY",
    "STR_MONTH_FEBRUARY",
    "STR_MONTH_MARCH",
    "STR_MONTH_APRIL",
    "STR_MONTH_MAY",
    "STR_MONTH_JUNE",
    "STR_MONTH_JULY",
    "STR_MONTH_AUGUST",
    "STR_MONTH_SEPTEMBER",
    "STR_MONTH_OCTOBER",
    "STR_MONTH_NOVEMBER",
    "STR_MONTH_DECEMBER",
];

impl App {
    pub fn panel_cols(&self) -> usize {
        if self.panel == 3 || self.panel == 5 {
            1
        } else {
            3
        }
    }

    pub fn panel_items(&self) -> Vec<PanelItem> {
        let mut v = Vec::new();
        match self.panel {
            1 => {
                for (i, p) in PAINT.iter().enumerate().take(15) {
                    v.push(PanelItem {
                        label: format!("{}  {}", tr(p.name_key), money(Economy::terrain_cost_units(p.ty) as i64 * 100)),
                        kind: 0,
                        arg: i,
                    });
                }
                v.push(PanelItem { label: tr("STR_PLAIN_PATH_GRAVEL").into(), kind: 1, arg: 1 });
                v.push(PanelItem { label: tr("STR_PLAIN_PATH_PAVED").into(), kind: 1, arg: 2 });
                v.push(PanelItem { label: tr("STR_PLAIN_RAISE").into(), kind: 2, arg: 0 });
                v.push(PanelItem { label: tr("STR_PLAIN_LOWER").into(), kind: 3, arg: 0 });
            }
            2 => {
                for &k in OFFERED_KINDS.iter() {
                    let k = k as usize;
                    if self.build_available(k) {
                        let price = sg_core::data::buildings()[k].2;
                        v.push(PanelItem {
                            label: format!("{}  {}", sg_core::land::building_name(k as i32), money(price as i64 * 100)),
                            kind: 4,
                            arg: k,
                        });
                    }
                }
            }
            // 3 People (this list only when the panel art is missing), 5 the player's pro
            3 | 5 if self.club.pro_aiming().is_some() => {
                // the pro waits for the aim: the five shot buttons (panel buttons 4..8)
                for (i, name) in SHOT_NAME_KEYS.iter().enumerate() {
                    v.push(PanelItem { label: format!("{}  ({})", tr(name), SHOT_KEYS[i]), kind: 7, arg: i });
                }
                v.push(PanelItem { label: tr("STR_PLAIN_CLICK_TO_AIM").into(), kind: 8, arg: 0 });
            }
            3 | 5 => {
                let pro = self.pro_name();
                if self.club.gary == -1 {
                    v.push(PanelItem { label: trf("STR_PLAIN_PRACTICE", &[("PRO", &pro)]), kind: 6, arg: 0 });
                    let m = if self.club.game & sg_core::pro::CHALLENGE != 0 && self.club.challenge_pro >= 0 {
                        let who = self.club.pros.get(self.club.challenge_pro as usize).map(|p| p.name.clone()).unwrap_or_default();
                        trf("STR_PLAIN_MATCH_VS", &[("PRO", &pro), ("PRO2", &who), ("MONEY", &(self.club.wager_level * 2000))])
                    } else {
                        trf("STR_PLAIN_MATCH_WAITING", &[("PRO", &pro)])
                    };
                    v.push(PanelItem { label: m, kind: 6, arg: 1 });
                    if self.club.can_begin_tournament() {
                        v.push(PanelItem { label: trf("STR_PLAIN_BEGIN_TOURNAMENT", &[("PRO", &pro)]), kind: 6, arg: 4 });
                    }
                } else if self.club.game & sg_core::golfer::game::TOURNAMENT != 0 {
                    v.push(PanelItem { label: tr("STR_PLAIN_TOURNAMENT_CANCEL").into(), kind: 6, arg: 3 });
                } else {
                    v.push(PanelItem { label: trf("STR_PLAIN_PRO_PLAYING", &[("PRO", &pro)]), kind: 6, arg: 3 });
                }
                let pts = if self.club.skill_points > 0 {
                    trf("STR_PLAIN_POINTS_TO_ADD", &[("POINTS", &self.club.skill_points)])
                } else {
                    String::new()
                };
                v.push(PanelItem { label: trf("STR_PLAIN_SKILLS", &[("PRO", &pro), ("POINTS", &pts)]), kind: 6, arg: 2 });
                v.push(PanelItem { label: tr("STR_PLAIN_GOLFERS").into(), kind: 9, arg: 0 });
                if self.panel == 5 {
                    // hiring and firing are on the Employee panel
                    v.push(PanelItem { label: tr("STR_PLAIN_EMPLOYEES").into(), kind: 10, arg: 0 });
                    return v;
                }
                for k in 0..STAFF_KINDS {
                    v.push(PanelItem {
                        label: trf("STR_PLAIN_STAFF", &[("KIND", &Economy::staff_name(k)), ("COUNT", &(self.econ.staff[k]))]),
                        kind: 5,
                        arg: k,
                    });
                }
            }
            _ => {}
        }
        v
    }

    /// The title picture of the game's own art, its logo and the button under the pointer lit.
    fn draw_title_art(&self, g: &mut Gfx, s: &Ui) {
        s.image(g, &self.title_base, 0.0, 0.0);
        // the logo and the lit buttons live in the highlight picture, split into their own shapes at load time
        if let Some(logo) = self.title_mo_parts.get(6) {
            s.image(g, logo, 0.0, 0.0);
        }
        s.image(g, &self.title_un, 0.0, 0.0);
        if let Some(lit) = self.title_mo_parts.get(self.hover.max(0) as usize).filter(|_| (0..6).contains(&self.hover)) {
            s.image(g, lit, 0.0, 0.0);
        }
    }

    pub fn draw_menu(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        let free = self.on_free_set() && self.title_pack.is_none();
        if let Some(t) = &self.title_pack {
            let logo = self.title_mo_parts.get(6).filter(|_| !self.on_free_set());
            t.draw(g, &s, logo, self.hover);
        } else {
            self.draw_title_art(g, &s);
        }
        let theme = format!("({})", self.pack_label());
        if free {
            // the free set's plates (tools/freeset_art/uititle.py): white labels with a drop, each fitted to its plate
            for (b, &(cx, cy, room, px)) in FREE_MENU_LABELS.iter().enumerate() {
                let label = tr(MENU_LABEL_KEYS[b]);
                let probe = crate::ui::Fnt { face: crate::ui::Face::Klepto, px };
                let f = crate::ui::Fnt { face: crate::ui::Face::Klepto, px: (px * room / probe.width(label).max(1.0)).min(px) };
                let cy = if b == 1 { cy - 10.0 } else { cy };
                let top = cy + f.px * 0.36 - f.base();
                let shadow = if b == 1 { rgba(0.45, 0.2, 0.02, 0.85) } else { rgba(0.05, 0.25, 0.1, 0.85) };
                s.put_centered(g, f, cx + 1.0, top + 2.0, label, shadow);
                s.put_centered(g, f, cx, top, label, rgb(1.0, 1.0, 1.0));
            }
            let (cx, cy, _, _) = FREE_MENU_LABELS[1];
            let f = crate::ui::Fnt { face: crate::ui::Face::Klepto, px: 16.0 };
            s.put_centered(g, f, cx, cy + 15.0 + f.px * 0.36 - f.base(), &theme, rgba(0.42, 0.18, 0.0, 1.0));
        } else {
            let grey = crate::info_ui::c15(0x6318);
            // a label longer than its sign (a translation): smaller or cut (ui.rs fit_line; issue #164)
            let room = |b: usize| MENU_BTN[b].w - 20.0;
            for b in 0..5 {
                let (x, y) = (MENU_LABEL_X[b], MENU_LABEL_Y[b] + 8.0);
                s.put_centered_fit(g, crate::ui::F_KLEPTO18, x, y, room(b), tr(MENU_LABEL_KEYS[b]), grey);
            }
            s.put_centered_fit(g, crate::ui::F_KLEPTO18, MENU_LABEL_X[1], MENU_LABEL_Y[1] + 24.0, room(1), &theme, grey);
        }
        // the port's own: "Use my SimGolf files..." (gamefiles.rs)
        self.draw_files_button(g, &s);
        // and "Launcher..." beside it (launcher.rs)
        self.draw_launcher_button(g, &s);
        // and "Mods..." beside that (content.rs)
        self.draw_mods_button(g, &s);
        // and "Check for updates" (update.rs)
        self.draw_update_button(g, &s);
        // and "Continue" with the newest save under it (backups.rs)
        self.draw_continue_button(g, &s);
        // and "Extras..." under Start New Game (extras_ui.rs)
        self.draw_extras_button(g, &s);
        // and "Supporters..." under Continue Saved Game (supporters.rs)
        self.draw_supporters_button(g, &s);
        // and the expansion under the logo (expansion.rs)
        self.draw_expansion_button(g, &s);
        self.draw_tour_button(g, &s);
        // and "Course editor..." (editor.rs)
        self.draw_editor_button(g, &s);
        // and the big "Join us on Discord" (welcome.rs)
        self.draw_discord_button(g, &s);
        // and "This week's challenge" above it (mp/title.rs)
        #[cfg(feature = "multiplayer")]
        self.draw_weekly_button(g, &s);
        // the port's own: the version, small at the bottom middle, under Play a Championship (the free set's light on a
        // shadow, the original's in its dark title ink), and after it the player's own time played (support.rs's counter;
        // from a minute on). Kept to the bottom strip so it never meets the port's buttons (title_layout tests).
        let v = title_version_line(self.support.record.played);
        let f = crate::ui::F_MANUAL15;
        let (l, r) = self.title_version_room();
        let (cx, w) = ((l + r) / 2.0, r - l);
        if self.draw_free_hint(g, &s) {
            // the free graphics' hint has the line this run (gamefiles.rs)
        } else if free {
            s.put_centered_fit(g, f, cx + 1.0, 583.0, w, &v, rgba(0.0, 0.0, 0.0, 0.6));
            s.put_centered_fit(g, f, cx, 582.0, w, &v, rgb(1.0, 1.0, 1.0));
        } else {
            s.put_centered_fit(g, f, cx, 582.0, w, &v, crate::info_ui::c15(0x2108));
        }
        if !self.toast.is_empty() && self.clock < self.toast_until {
            // with bigger text (textsize.rs) the note grows up from the bottom, as wide as the screen at most
            let size = crate::textsize::fit_px(18.0, 2.0, &self.toast, 780.0);
            let w = text_width(&self.toast, size) + 24.0;
            let h = 30.0 + (size - 18.0);
            s.fill(g, 400.0 - w / 2.0, 590.0 - h, w, h, rgba(0.1, 0.1, 0.3, 0.9));
            s.text_centered(g, 400.0, 581.0, &self.toast, size, rgb(1.0, 1.0, 0.8));
        }
        g.flush();
    }

    /// The port's boxes on Select Difficulty: a deep blue capsule on the free set, the plain dark box otherwise.
    fn free_box_or_fill(&self, g: &mut Gfx, s: &Ui, r: Rect, lit: bool) {
        if self.on_free_set() {
            let tint = if lit { [0.2, 0.36, 0.86, 1.0] } else { [0.13, 0.22, 0.55, 1.0] };
            crate::glass_ui::capsule(g, s, r.x - 6.0, r.y, r.w + 12.0, r.h, tint);
        } else {
            s.fill(g, r.x, r.y, r.w, r.h, if lit { rgba(0.15, 0.2, 0.45, 0.9) } else { rgba(0.08, 0.1, 0.3, 0.8) });
        }
    }

    /// Select Difficulty: the screen, the hovered item lit from the sheet, the four names (black when hovered, grey a little
    /// lower otherwise) and the title.
    pub fn draw_difficulty(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        s.image(g, &self.diff_base, 0.0, 0.0);
        if let Some(&(sx, sy, w, h, dx, dy)) = DIFF_CUTS.get(self.hover.max(0) as usize).filter(|_| (0..4).contains(&self.hover)) {
            s.image_part(g, &self.diff_mo, dx, dy, sx, sy, w, h);
        }
        if self.hover == 100 {
            s.image_part(g, &self.diff_mo, 732.0, 532.0, 732.0, 532.0, 68.0, 68.0);
        }
        // 0x43a400: all in Klepto ITC 24 (0x519a40), centred with the given tops; the hovered name black, the others in
        // 0x4210, two pixels lower
        let k24 = crate::ui::F_KLEPTO24;
        // longer names (a translation) are fitted: the title to the top right's room, each name to its sign (the free set's
        // plates are smaller: tools/freeset_art) (ui.rs fit_line; issue #164)
        let (title_room, room) = if self.on_free_set() {
            (330.0, 172.0)
        } else {
            (2.0 * (800.0 - 602.0) - 16.0, DIFF_CUTS.iter().map(|c| c.2).fold(f32::MAX, f32::min) - 32.0)
        };
        s.put_centered_fit(g, k24, 602.0, 42.0, title_room, tr("STR_TITLE_SELECT_DIFFICULTY"), rgb(0.0, 0.0, 0.0));
        for (i, &(x, y)) in DIFF_LABELS.iter().enumerate() {
            if self.hover == i as i32 {
                s.put_centered_fit(g, k24, x, y, room, tr(DIFFICULTY_KEYS[i]), rgb(0.0, 0.0, 0.0));
            } else {
                s.put_centered_fit(g, k24, x, y + 2.0, room, tr(DIFFICULTY_KEYS[i]), crate::info_ui::c15(0x4210));
            }
        }
        if self.course_size_choosable() {
            self.draw_course_size_box(g, &s, COURSE_SIZE_RECT, self.hover == COURSE_SIZE_HIT);
        }
        self.draw_style_box(g, &s, STYLE_RECT, self.hover == STYLE_HIT);
        g.flush();
    }

    /// The course size box (the port's own; not for a championship or a scenario, which bring their own course): on Select
    /// Difficulty, and on the world map for a sandbox, which skips that screen.
    pub fn draw_course_size_box(&self, g: &mut Gfx, s: &Ui, r: Rect, lit: bool) {
        self.free_box_or_fill(g, s, r, lit);
        let n = self.course_size;
        let name = trf("STR_COURSE_SIZE", &[("SIZE", &sg_core::mapsize::name(n))]);
        s.text_fit(g, r.x + 10.0, r.y + 19.0, r.w - 20.0, &name, 17.0, if lit { rgb(1.0, 1.0, 0.6) } else { rgb(1.0, 1.0, 1.0) });
        let detail = trf("STR_COURSE_SIZE_DETAIL", &[("TILES", &n), ("YARDS", &(n * 25))]);
        s.text_fit(g, r.x + 10.0, r.y + 37.0, r.w - 20.0, &detail, 12.0, rgb(0.85, 0.85, 1.0));
    }

    /// The game's preset box (the port's own, extras_ui.rs Preset): Original, Original + helpers, OpenSGolf or Custom, a
    /// click steps to the next.
    pub fn draw_style_box(&self, g: &mut Gfx, s: &Ui, r: Rect, lit: bool) {
        self.free_box_or_fill(g, s, r, lit);
        let p = self.game_style();
        // Klepto ITC, the title screens' face, draws its plus sign as a bar: "Original & helpers" here
        let name = trf("STR_STYLE_GAME", &[("PRESET", &tr(p.key()))]).replace('+', "&");
        let detail = match p {
            crate::extras_ui::Preset::Original => "STR_STYLE_ORIGINAL_DETAIL",
            crate::extras_ui::Preset::Helpers => "STR_STYLE_HELPERS_DETAIL",
            crate::extras_ui::Preset::OpenSGolf => "STR_STYLE_OPENSGOLF_DETAIL",
            crate::extras_ui::Preset::Custom => "STR_STYLE_CUSTOM_DETAIL",
        };
        s.text_fit(g, r.x + 10.0, r.y + 19.0, r.w - 20.0, &name, 17.0, if lit { rgb(1.0, 1.0, 0.6) } else { rgb(1.0, 1.0, 1.0) });
        s.text_fit(g, r.x + 10.0, r.y + 37.0, r.w - 20.0, tr(detail), 12.0, rgb(0.85, 0.85, 1.0));
    }

    /// Whether Select Difficulty offers the course size: for a new game or a sandbox, not a championship or a scenario.
    pub fn course_size_choosable(&self) -> bool {
        self.scen.chosen.is_none() && !self.title.champ_pending
    }

    /// The next course size on Select Difficulty (they go round).
    pub fn next_course_size(&mut self) {
        let sizes = sg_core::mapsize::SIZES;
        let k = sizes.iter().position(|s| s.0 == self.course_size).map(|k| (k + 1) % sizes.len()).unwrap_or(0);
        self.course_size = sizes[k].0;
    }

    /// Heads-up display over the course: the exe's face strip, badge and rating pills (hud_ui), then the dock, advisor and
    /// story.
    pub fn draw_hud(&mut self, g: &mut Gfx) {
        if !self.ui_ok {
            return;
        }
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        // the OpenSGolf extras' landing map (insight.rs): dots on the course, under the golfers' names
        if self.great_shot.is_none() {
            self.draw_landing_map(g, &s);
            // the height map (heightview_ui.rs), the same way
            self.draw_height_view(g, &s);
            // the Hole boundaries brush's area (bounds_ui.rs)
            self.draw_bounds_view(g, &s);
            // a content pack's map view and the Mods tool's footprint (mods_ui.rs)
            self.draw_mod_views(g, &s);
            self.draw_height_pick(g, &s);
        }
        // "Happy New Year!" with its fireworks (fx_fireworks.rs)
        self.draw_new_year(g, &s);
        // the golfers' names and thoughts belong to the course, under the HUD
        self.draw_names(g, &s);
        self.draw_home_labels(g, &s);
        self.draw_thoughts(g, &s);
        // the OpenSGolf extras' path view and name tag (extras.rs), over the course and under the HUD
        if self.great_shot.is_none() {
            self.draw_path_view(g, &s);
            self.draw_staff_view(g, &s);
            self.draw_landing_legend(g, &s);
            self.draw_name_tag(g, &s);
            self.draw_design_tag(g, &s);
            self.draw_home_details(g, &s);
        }
        // the great-shot SimFoto is drawn over the course alone: footage of the original shows the frozen frame without
        // the dock, the name plate, the rating pills, the leader board and the ticker
        if self.great_shot.is_some() {
            self.draw_great_shot(g, &s);
            g.flush();
            return;
        }
        // footage of the original: the End of Year report hides the HUD (dock, name plate, rating pills, leader board) and
        // leaves the golfers' names and words on the course
        if self.screen == Screen::YearEnd {
            g.flush();
            return;
        }
        // Enhanced widescreen holds each piece of the HUD to its corner or edge of the window (Screen::anchor; nothing in
        // Classic)
        use crate::enhanced::Anchor;
        if self.hud_art.tex.is_some() {
            // the exe's face strip, badge and rating pills (hud_ui)
            self.draw_exe_hud(g, &s);
        } else {
            // a plain stand-in without the art
            let mi = self.econ.month_index();
            let date = trf("STR_DATE", &[("MONTH", &tr(MONTH_KEYS[((2 + mi % 8) % 12) as usize])), ("YEAR", &(2001 + mi / 8))]);
            let panel_bg = rgba(0.12, 0.1, 0.3, 0.78);
            let red = self.econ.cash < 0.0 && !self.econ.sandbox;
            let cash = if self.econ.sandbox { tr("STR_PLAIN_SANDBOX").to_string() } else { money(self.econ.cash as i64) };
            let rt = self.club.ratings;
            let fun = format!("{}", rt.fun);
            let skill = format!("{}.{:02}", rt.skill / 100, (rt.skill % 100).abs());
            s.anchor(Anchor::TopLeft);
            s.fill(g, 8.0, 8.0, 230.0, 46.0, panel_bg);
            s.text(g, 18.0, 28.0, &self.course_name, 17.0, rgb(1.0, 1.0, 1.0));
            s.text(g, 18.0, 47.0, &date, 14.0, rgb(0.85, 0.85, 1.0));
            s.anchor(Anchor::TopRight);
            s.fill(g, 560.0, 8.0, 232.0, 52.0, panel_bg);
            s.text(g, 572.0, 30.0, &cash, 19.0, if red { rgb(1.0, 0.5, 0.5) } else { rgb(1.0, 1.0, 0.7) });
            s.text(g, 572.0, 52.0, &trf("STR_PLAIN_FUN_SKILL", &[("FUN", &fun), ("SKILL", &skill)]), 15.0, rgb(0.9, 0.9, 1.0));
        }
        s.anchor(Anchor::Centre);
        self.draw_floats(g, &s);
        self.draw_advisor(g, &s);
        self.draw_dock(g, &s);
        s.anchor(Anchor::TopLeft);
        self.draw_leaderboard(g, &s);
        // what the multiplayer game is about, under the name plate (mp/hud.rs)
        #[cfg(feature = "multiplayer")]
        self.draw_mp_hud(g, &s);
        s.anchor(Anchor::Top);
        self.draw_card(g, &s);
        s.anchor(Anchor::Centre);
        self.draw_simfoto(g, &s);
        s.anchor(Anchor::Top);
        self.draw_paused(g, &s);
        self.draw_compare(g, &s);
        s.anchor(Anchor::Bottom);
        self.draw_following(g, &s);
        self.draw_pause_reason(g, &s);
        s.anchor(Anchor::Top);
        // the ticker goes over the golfer card, as in the exe's frame
        self.draw_ticker(g, &s);
        s.anchor(Anchor::BottomRight);
        // without the Player panel's art the aim's lines go in a box of their own (with it they are in the panel)
        if !self.player_panel_ready() || self.panel != 5 {
            if let Some((lines, skills)) = self.aim_text() {
                let rows: Vec<(String, bool)> = lines.into_iter().map(|l| (l, true)).chain(skills).collect();
                let h = 12.0 + 16.0 * rows.len() as f32;
                s.fill(g, 600.0, 440.0 - h, 192.0, h, rgba(0.12, 0.1, 0.3, 0.85));
                for (i, (l, on)) in rows.iter().enumerate() {
                    let c = if *on { rgb(1.0, 1.0, 1.0) } else { rgb(0.55, 0.55, 0.65) };
                    // a line wider than the box (a translation, issue #164): a little smaller or cut (ui.rs fit_line)
                    s.text_fit(g, 608.0, 440.0 - h + 20.0 + 16.0 * i as f32, 176.0, l, 13.0, c);
                }
            }
        }
        // "Challenge complete" over everything when the weekly challenge's year is over (mp/done.rs)
        #[cfg(feature = "multiplayer")]
        {
            s.anchor(Anchor::Centre);
            self.draw_challenge_done(g, &s);
        }
        g.flush();
    }

    /// The exe's dock mode (0x567afc) for the open panel: 0 Build Course, 1 Add Buildings, 2 People (golfers, player and the
    /// employee overlay), -1 none.
    pub fn dock_mode(&self) -> i32 {
        match self.panel {
            1 => 0,
            2 => 1,
            3..=5 => 2,
            _ => -1,
        }
    }

    /// The exe's raw dock mode: the Golfers panel is mode 2, the Player panel mode 4 (the port has no separate mode 3), and
    /// the Employee overlay keeps the mode it was opened from.
    pub fn exe_dock_mode(&self) -> i32 {
        let p = if self.panel == 3 { self.pstate.emp_base } else { self.panel };
        match p {
            4 => 2,
            5 => 4,
            _ => self.dock_mode(),
        }
    }

    fn draw_dock(&mut self, g: &mut Gfx, s: &Ui) {
        use crate::enhanced::Anchor;
        // Enhanced widescreen: the dock and its panels in the window's lower left corner
        s.anchor(Anchor::BottomLeft);
        if self.dock_art.tex.is_some() {
            s.image_part(g, &self.dock_art, 0.0, 430.0, 0.0, 430.0, 215.0, 170.0);
            // 0x432ba0: the hovered button in its bright blue look (column 0 of the sheet), unless it is the open mode's (the
            // raw mode, so People lights over the Player panel, mode 4)
            let mode = self.exe_dock_mode();
            if self.dock_hover >= 0 && self.dock_hover != mode {
                let (sx, sy, w, h, dx, dy) = DOCK_LIT[self.dock_hover as usize];
                s.image_part(g, &self.dock_art, dx, dy, sx, sy, w, h);
            }
            // while paused the Pause button blinks gold (0x5a9f5c counts the paused frames, lit while bit 2 is set). The exe
            // drew a frame per game tick (about 87 ms); counted in time rather than in our frames, so the blink keeps that
            // pace at any refresh rate instead of strobing at 60-144 fps
            if self.paused {
                self.dock_blink = self.exe_frame as u32;
                if self.dock_blink & 4 != 0 {
                    let (sx, sy, w, h, dx, dy) = DOCK_LIT[8];
                    s.image_part(g, &self.dock_art, dx, dy, sx + 50.0, sy, w, h);
                }
            }
            // the open mode's button in gold (column 100) and its gold trail along the dock towards the panel (0x587534 +
            // mode), as footage of the original shows: Build Course gold with the trail while the terrain panel is open
            if (0..3).contains(&mode) {
                let m = mode as usize;
                let (sx, sy, w, h, dx, dy) = DOCK_LIT[m];
                s.image_part(g, &self.dock_art, dx, dy + if m == 2 { 1.0 } else { 0.0 }, sx + 100.0, sy, w, h);
                let (tx, ty) = DOCK_TRAIL[m];
                s.image_part(g, &self.dock_art, tx, ty, 300.0, 100.0 * m as f32, 214.0, 91.0);
            }
            // the tooltip bubble after 11 still frames (0x432620): a translucent black bar 6 pixels a letter wide at the
            // pointer, the caption centred 5 pixels above it in white. The exe's frames, counted on the clock (exe_steps)
            if self.dock_hover >= 0 && self.dock_hover == self.dock_tip.0 {
                self.dock_tip.1 = self.dock_tip.1.saturating_add(self.exe_steps);
            } else {
                self.dock_tip = (self.dock_hover, 0);
            }
            if self.dock_hover >= 0 && self.dock_tip.1 > 11 {
                // the shared bar: a 10 pixel black line at half opacity (Terrain::drawLine's alpha in tenths, 5), the words in
                // Arial Bold 10 with their top 5 above the line
                let tip = tr(DOCK_HELP_KEYS[self.dock_hover as usize]);
                let (px, py) = self.info.pointer;
                crate::panels_ui::tip_bar(g, s, tip, px, py);
            }
        }
        if self.art_panel_open() {
            self.draw_panel(g, s);
        } else if self.panel == 4 {
            s.fill(g, 226.0, 452.0, 570.0, 144.0, rgba(0.16, 0.14, 0.34, 0.88));
            self.draw_golfers_panel(g, s);
        } else if self.panel != 0 {
            s.fill(g, 226.0, 452.0, 570.0, 144.0, rgba(0.16, 0.14, 0.34, 0.88));
            let cols = self.panel_cols();
            for (i, it) in self.panel_items().iter().enumerate() {
                let r = panel_item_rect(i, cols);
                let sel = match it.kind {
                    0 => self.tool == 0 && self.paint_idx == it.arg,
                    1 => self.tool == 2 && self.path_kind as usize == it.arg,
                    2 => self.tool == 1 && self.raise_sign > 0,
                    3 => self.tool == 1 && self.raise_sign < 0,
                    4 => self.tool == 4 && self.build_idx == it.arg,
                    7 => self.club.planner.option == SHOT_OPTS[it.arg],
                    _ => false,
                };
                if sel {
                    s.fill(g, r.x, r.y, r.w, r.h, rgba(0.9, 0.75, 0.2, 0.55));
                } else if i as i32 == self.panel_hover {
                    s.fill(g, r.x, r.y, r.w, r.h, rgba(0.5, 0.5, 0.9, 0.45));
                }
                s.text(g, r.x + 4.0, r.y + 13.0, &it.label, 13.0, rgb(1.0, 1.0, 1.0));
            }
        }
        s.anchor(Anchor::Centre);
        if self.pstate.hire_open && self.panel == 3 && self.panel_art_ready() {
            self.draw_hire_dialog(g, s);
        }
    }
}

#[cfg(test)]
mod title_layout_tests {
    use super::*;

    fn meets(a: &Rect, b: &Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    /// The port's own title buttons, with the longest labels they show: they never meet each other, and the ones off the
    /// top row never meet the title art's own buttons (MENU_BTN).
    #[test]
    fn the_port_buttons_never_overlap() {
        let files = crate::gamefiles::files_button_rect("Use my SimGolf files...");
        let launcher = crate::launcher::title_button_rect(Some("Use my SimGolf files..."));
        let mods = crate::content::title_button_rect(launcher);
        let update = crate::update::update_button_rect("Check for updates");
        let long = "Continue Autosave (Quick Game) with a very long name (5 minutes ago)";
        for (cont, with_update) in [(crate::backups::continue_rect(long), true), (crate::backups::continue_rect("Continue A (now)"), false)]
        {
            let editor = crate::editor::title_button_rect();
            let discord = crate::welcome::discord_button_rect();
            let extras = crate::extras_ui::title_button_rect();
            let expansion = crate::expansion::TITLE_RECT;
            let supporters = crate::supporters::title_button_rect();
            let mut all = vec![files, launcher, mods, cont, editor, discord, extras, expansion, supporters];
            if with_update {
                all.push(update);
            }
            #[cfg(feature = "multiplayer")]
            all.push(crate::mp::title::button_rect_between(mods.x + mods.w, if with_update { update.x } else { 792.0 }));
            let (l, r) = title_version_room(false);
            assert!(r - l >= 280.0, "the version line keeps room: {l}..{r}");
            let (l, r) = title_version_room(true);
            assert!(r - l >= 200.0, "the version line keeps room: {l}..{r}");
            all.push(Rect::new(l, 580.0, r - l, 18.0));
            for (i, a) in all.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= 800.0 && a.y >= 0.0 && a.y + a.h <= 600.0, "on screen: {i} {a:?}");
                for (j, b) in all.iter().enumerate().skip(i + 1) {
                    assert!(!meets(a, b), "{i} {a:?} meets {j} {b:?}");
                }
            }
            // and the logo in the middle (its hover region, main.rs)
            let logo = Rect::new(168.0, 198.0, 472.0, 176.0);
            for b in [cont, editor, discord, extras, expansion, supporters] {
                assert!(!meets(&b, &logo), "{b:?} meets the logo");
                for (k, m) in MENU_BTN.iter().enumerate() {
                    assert!(!meets(&b, m), "{b:?} meets the title's button {k}");
                }
            }
        }
    }
}
