//! Enhanced graphics' Sun shafts (docs/ENHANCED.md, "Sun shafts"; the port's own): with the time of day, while the sun is
//! low at dawn and golden hour, soft beams of warm light slant down through the trees' crowns to the ground, away from the
//! sun, longer the lower it is and stronger in the morning mist. Rain and thick cloud put them out. A share of the trees
//! carries them (picked by their place, so the same trees each day), and each beam shimmers slowly. They are drawn over
//! the sprites, faint and soft-edged, as light in the air between the camera and the course. Drawing only.
use crate::app::App;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL;
use sg_core::terrain::TILE_SIZE;

/// How many beams a frame draws at most.
const MOST: usize = 160;

/// A steady 0..1 value for a place.
fn spot(x: f32, z: f32, k: f32) -> f32 {
    ((x * 12.9898 + z * 78.233 + k * 37.719).sin() * 43758.547).fract().abs()
}

/// How strong the beams are now (0 none .. 1), from the light: a low sun above the horizon, not in rain or under a full
/// cover of cloud; the morning mist makes them show more.
pub(crate) fn strength(a: &crate::fx_light::Atmos) -> f32 {
    if a.sun_w[1] <= 0.03 || a.night >= 0.6 {
        return 0.0;
    }
    // the sun's height: none above about 35 degrees, full below about 15
    let low = 1.0 - ((a.sun_w[1] - 0.26) / (0.57 - 0.26)).clamp(0.0, 1.0);
    let k = low.max(a.golden * 0.8) * (1.0 - a.rain).max(0.0) * (1.0 - 0.7 * a.cloud.min(1.0)) * (1.0 - a.night / 0.6);
    k * (0.75 + 0.6 * a.mist.min(1.0))
}

impl App {
    /// The beams, over the sprites (render.rs), in the course's space.
    pub(crate) fn fx_sun_shafts(&mut self, g: &mut Gfx, u: &Uniforms) {
        let s = crate::fx::settings();
        if !s.sun_shafts || !s.time_of_day || !self.show_props {
            return;
        }
        let a = self.fx.atmos;
        let k = strength(&a);
        if k < 0.02 {
            return;
        }
        let sun = a.sun_w;
        // down and away from the sun, along the cast shadows (fx_light.rs: the art's pre-drawn shadows set their way)
        let el = sun[1].clamp(0.05, 1.0).asin();
        let sd = a.shadow_dir;
        let d = [sd[0] * el.cos(), -el.sin(), sd[1] * el.cos()];
        let mv = self.mv;
        // across a beam: square to it and to the line of sight
        let eye = [mv[2], mv[6], mv[10]];
        let cr = [d[1] * eye[2] - d[2] * eye[1], d[2] * eye[0] - d[0] * eye[2], d[0] * eye[1] - d[1] * eye[0]];
        let cl = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        if cl < 1e-4 {
            return;
        }
        let across = [cr[0] / cl, cr[1] / cl, cr[2] / cl];
        // warm sunlight, paler in mist
        let warm = [1.0, 0.86 + 0.08 * a.mist.min(1.0), 0.62 + 0.2 * a.mist.min(1.0)];
        let t = self.fx.time;
        let dot = crate::fx::gpu(g).dot;
        let mut v: Vec<Vert> = Vec::new();
        let mut n = 0;
        for p in &self.props {
            if n >= MOST {
                break;
            }
            if !p.tree || p.hidden || p.beyond > 0.0 || spot(p.x, p.z, 1.0) > 0.3 {
                continue;
            }
            let (tx, ty) = self.terrain.tile_of(p.x, p.z);
            if self.tile_on_screen(tx, ty).is_none() {
                continue;
            }
            let Some(b) = p.body else { continue };
            let sp = &self.sprites[b].s;
            let sc = SPRITE_UNITS_PER_PIXEL * p.scale;
            let crown = sp.anchor_y as f32 * sc * 0.7;
            let wide = sp.w as f32 * sc * 0.5;
            if crown < 8.0 {
                continue;
            }
            let gy = self.terrain.height_at(p.x, p.z);
            // from above the crown on the sun's side, through it, to the ground beyond (at most a few tiles off)
            let reach = (crown / sun[1].max(0.05)).min(3.5 * TILE_SIZE);
            let c = [p.x, gy + crown, p.z];
            let at = |f: f32| [c[0] + d[0] * reach * f, c[1] + d[1] * reach * f, c[2] + d[2] * reach * f];
            for j in 0..2 {
                let h = spot(p.x, p.z, 2.0 + j as f32);
                let off = (h - 0.5) * wide * 1.6;
                let w = wide * if j == 0 { 0.7 + 0.3 * h } else { 0.3 + 0.2 * h };
                let shimmer = 0.75 + 0.25 * (t * (0.35 + 0.3 * h) + h * std::f32::consts::TAU).sin();
                let peak = 0.42 * k * shimmer * (0.6 + 0.4 * spot(p.x, p.z, 5.0 + j as f32));
                let pts = [(-0.35, 0.0), (0.15, peak), (1.0, 0.0)];
                let side = |q: [f32; 3], s: f32| [q[0] + across[0] * (off + s), q[1] + across[1] * (off + s), q[2] + across[2] * (off + s)];
                for w2 in pts.windows(2) {
                    let ((f0, a0), (f1, a1)) = (w2[0], w2[1]);
                    let (p0, p1) = (at(f0), at(f1));
                    // narrower where it leaves the crown, wider as it spreads to the ground
                    let (h0, h1) = (w * (0.7 + 0.5 * f0.max(0.0)), w * (0.7 + 0.5 * f1));
                    let vx = |q: [f32; 3], uu: f32, al: f32| Vert::new(q[0], q[1], q[2], uu, 0.5).col([warm[0], warm[1], warm[2], al]);
                    let (l0, r0, l1, r1) = (side(p0, -h0), side(p0, h0), side(p1, -h1), side(p1, h1));
                    v.extend_from_slice(&[
                        vx(l0, 0.0, a0),
                        vx(r0, 1.0, a0),
                        vx(r1, 1.0, a1),
                        vx(l0, 0.0, a0),
                        vx(r1, 1.0, a1),
                        vx(l1, 0.0, a1),
                    ]);
                }
                n += 1;
            }
        }
        if !v.is_empty() {
            g.tris(Mode::Flat, Some(dot), u, &v);
        }
    }
}
