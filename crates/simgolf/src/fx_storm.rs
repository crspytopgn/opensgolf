//! Enhanced graphics wilder weather (docs/ENHANCED.md, "Wilder weather"; the port's own, off by default): storm clouds on
//! the heaviest rain days (darker, thicker, faster cloud shadows and a darker sky), fog banks drifting across the course on
//! some still mornings, now and then a short burst of hail in a spring or summer shower, and dust devils wandering across
//! a desert course on dry afternoons. Drawing only: which days bring what is a hash of the course and the day (the same
//! render-side hash the rain uses, fx_light.rs), never the game's random generator.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use sg_core::terrain::TILE_SIZE;
use std::f32::consts::TAU;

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

/// The salts of the days' rolls.
const FOG: u32 = 0x666f_6762;
const HAIL: u32 = 0x6861_696c;
const DUST: u32 = 0x6475_7374;

/// How heavy the storm clouds are for a day's rain (0 none .. 1): the heaviest rain only.
pub fn storm_clouds(rain: f32) -> f32 {
    smoothstep(0.55, 0.9, rain)
}

/// How thick a fog bank is at day phase `p` on a fog morning (0..1): thick from before dawn, thinning through the morning,
/// gone by late morning.
pub fn fog_at(p: f32) -> f32 {
    if p > 0.9 {
        smoothstep(0.9, 0.98, p)
    } else {
        1.0 - smoothstep(0.06, 0.28, p)
    }
}

/// The same for a foggy property's evening: rising at dusk and staying for the night.
pub fn evening_fog_at(p: f32) -> f32 {
    0.8 * smoothstep(0.7, 0.86, p)
}

/// How hard it hails at `f` of the way through a hail day whose burst comes at `at` (0..1): a burst of about an
/// eighteenth of the day, rising and dying quickly.
pub fn hail_at(f: f32, at: f32) -> f32 {
    let d = (f - at).abs() / 0.028;
    (1.0 - d).clamp(0.0, 1.0).powf(0.6)
}

/// How many dust devils are about at day phase `p` on a desert day (0 .. their number, eased in and out): afternoons.
pub fn dust_at(p: f32, n: f32) -> f32 {
    n * smoothstep(0.42, 0.5, p) * (1.0 - smoothstep(0.74, 0.82, p))
}

impl App {
    /// Whether fog comes on day `day`, on a share `odds` of them.
    fn fog_day(&self, day: u32, odds: f32) -> bool {
        unit(hash(&[self.fx_seed(), day, FOG])) < odds || std::env::var_os("SG_FX_FOG").is_some()
    }

    /// The fog of a property a pack says is foggy (app.rs `foggy`): thicker than elsewhere on most dry mornings and
    /// evenings, with or without the wilder weather.
    pub(crate) fn fx_foggy_property(&self, a: &mut Atmos, day: u32, phase: f32, rain: f32) {
        if rain <= 0.0 && self.fog_day(day, 0.7) {
            a.fog_bank = 1.8 * fog_at(phase).max(evening_fog_at(phase));
        }
    }

    /// The wilder weather's part of this moment's atmosphere, after the rain, the clouds and the mist: `day` and `f` the
    /// weather's day and how far through it, `phase` the light's (None without the time of day), `rain` the day's rain.
    pub(crate) fn fx_wild_weather(&self, a: &mut Atmos, day: u32, f: f32, phase: Option<f32>, rain: f32) {
        let seed = self.fx_seed();
        let theme = self.exe_theme();
        // storm clouds: the heaviest rain's sky darker and the clouds' shadows thicker, darker and quicker
        let k = storm_clouds(rain);
        if k > 0.0 {
            a.storm = k;
            if a.cloud > 0.0 {
                a.cloud = (a.cloud + 0.28 * k).min(0.72);
                a.cover -= 0.12 * k;
                a.cloud_vel = [a.cloud_vel[0] * (1.0 + 0.8 * k), a.cloud_vel[1] * (1.0 + 0.8 * k)];
            }
            let dark = |c: [f32; 3], d: f32| [c[0] * (1.0 - d), c[1] * (1.0 - d), c[2] * (1.0 - 0.7 * d)];
            a.sky_top = dark(a.sky_top, 0.38 * k);
            a.sky_low = dark(a.sky_low, 0.22 * k);
            a.haze_col = a.sky_low;
            a.sun = a.sun.map(|v| v * (1.0 - 0.2 * k));
            a.sprite = a.sprite.map(|v| v * (1.0 - 0.08 * k));
            a.tinted = true;
        }
        // fog banks: about one dry morning in six, not in the desert, with the time of day
        if let Some(p) = phase {
            if self.fog_day(day, 0.17) && rain <= 0.0 && theme != 1 {
                a.fog_bank = fog_at(p);
            }
        }
        // hail: about one shower in four from April to August, in a short burst somewhere in the day
        let month = self.fx_month();
        let hh = hash(&[seed, day, HAIL]);
        let forced = std::env::var("SG_FX_HAIL").ok().and_then(|v| v.parse::<f32>().ok());
        if let Some(v) = forced {
            a.hail = v.clamp(0.0, 1.0);
        } else if rain >= 0.3 && (4.0..9.0).contains(&month) && unit(hh) < 0.25 && theme != 1 {
            a.hail = hail_at(f, 0.2 + 0.55 * unit(hash(&[hh, 1])));
        }
        // dust devils: desert courses, dry afternoons (one to three; more on a hot day)
        if theme == 1 && rain <= 0.0 {
            let dh = hash(&[seed, day, DUST]);
            let n = if a.heat > 0.0 { 3.0 } else { 1.0 + (unit(dh) * 2.0).floor() };
            let on = unit(hash(&[dh, 1])) < 0.6 || a.heat > 0.0 || std::env::var_os("SG_FX_DUST").is_some();
            if on {
                a.dust_devils = match phase {
                    Some(p) => dust_at(p, n),
                    None => n,
                };
            }
        }
    }

    /// The wilder weather over the course, once the sprites are drawn: the fog banks, the hail and the dust devils.
    pub(crate) fn fx_wild_draw(&mut self, g: &mut Gfx) {
        let a = self.fx.atmos;
        if a.fog_bank <= 0.0 && a.hail <= 0.0 && a.dust_devils <= 0.0 {
            return;
        }
        let u = Uniforms::flat(&Mat4::identity(), &Mat4::identity());
        let (w, h) = (self.draw_w, self.draw_h);
        let m = self.mv;
        let upp = self.upp.max(1e-6);
        let (sx, sy) = (2.0 / w, 2.0 / h);
        let screen = |x: f32, y: f32, z: f32| -> (f32, f32) {
            let ex = m[0] * x + m[4] * y + m[8] * z + m[12];
            let ey = m[1] * x + m[5] * y + m[9] * z + m[13];
            (ex / upp + w * 0.5, h * 0.5 - ey / upp)
        };
        let blob = |v: &mut Vec<Vert>, x: f32, y: f32, rx: f32, ry: f32, c: [f32; 4]| {
            let p = |dx: f32, dy: f32, tu: f32, tv: f32| Vert::new((x + dx) * sx - 1.0, 1.0 - (y + dy) * sy, 0.0, tu, tv).col(c);
            v.extend_from_slice(&[
                p(-rx, -ry, 0.0, 0.0),
                p(rx, -ry, 1.0, 0.0),
                p(rx, ry, 1.0, 1.0),
                p(-rx, -ry, 0.0, 0.0),
                p(rx, ry, 1.0, 1.0),
                p(-rx, ry, 0.0, 1.0),
            ]);
        };
        let dot = crate::fx::gpu(g).dot;
        let seed = self.fx_seed();
        let t = self.fx.time;
        let vscale = crate::ui::view_scale(w, h);
        let (mw, mh) = (self.terrain.w as f32 * TILE_SIZE, self.terrain.h as f32 * TILE_SIZE);
        let mut v: Vec<Vert> = Vec::new();
        if a.fog_bank > 0.0 {
            // banks of fog drifting slowly with the wind (or a gentle drift), wrapping round the map: each a cluster of
            // soft puffs lying on the ground, flattened as the view sees the ground
            let (dx, dz) = if a.wind.k > 0.0 { (a.wind.dir[0], a.wind.dir[1]) } else { (0.8, 0.6) };
            let speed = 12.0 + 30.0 * a.wind.k;
            let banks = ((mw * mh) / (TILE_SIZE * TILE_SIZE * 260.0)).clamp(3.0, 40.0) as u32;
            let col = a.mist_col;
            let col = if col == [0.0; 3] { [0.86, 0.89, 0.93] } else { col };
            for b in 0..banks {
                let r = |j: u32| unit(hash(&[seed, FOG, b, j]));
                let bx = (r(0) * mw + dx * speed * t).rem_euclid(mw) - mw * 0.5;
                let bz = (r(1) * mh + dz * speed * t).rem_euclid(mh) - mh * 0.5;
                let size = (2.5 + 3.5 * r(2)) * TILE_SIZE;
                for p in 0..20u32 {
                    let q = |j: u32| unit(hash(&[seed, FOG, b, p, j]));
                    let ang = q(0) * TAU;
                    let d = q(1).sqrt() * size;
                    let (px, pz) = (bx + ang.cos() * d, bz + ang.sin() * d);
                    let gy = self.terrain.height_at(px, pz);
                    let (x, y) = screen(px, gy + 0.15 * TILE_SIZE, pz);
                    let rad = (0.9 + 0.8 * q(2)) * TILE_SIZE / upp;
                    if x < -rad * 2.0 || x > w + rad * 2.0 || y < -rad || y > h + rad {
                        continue;
                    }
                    // thinner at the bank's edge
                    let edge = 1.0 - (d / size).powi(2) * 0.6;
                    blob(&mut v, x, y, rad * 1.6, rad * 0.75, [col[0], col[1], col[2], 0.24 * a.fog_bank * edge]);
                }
            }
            g.tris(Mode::Flat, Some(dot), &u, &v);
            v.clear();
        }
        if a.dust_devils > 0.0 {
            // dust devils: a spinning, leaning column of sandy dust, wandering slowly across the course
            let n = a.dust_devils.ceil() as u32;
            for d in 0..n {
                let k = (a.dust_devils - d as f32).clamp(0.0, 1.0);
                let r = |j: u32| unit(hash(&[seed, DUST, d, j]));
                // a slow, looping wander
                let (cx, cz) = (
                    (r(0) - 0.5) * mw * 0.8 + (t * 0.05 + r(2) * TAU).sin() * 4.0 * TILE_SIZE + t * 9.0 * (r(4) - 0.5),
                    (r(1) - 0.5) * mh * 0.8 + (t * 0.037 + r(3) * TAU).cos() * 4.0 * TILE_SIZE,
                );
                let (mut cx, mut cz) = ((cx + mw * 0.5).rem_euclid(mw) - mw * 0.5, (cz + mh * 0.5).rem_euclid(mh) - mh * 0.5);
                // SG_FX_DUST=1 (for stills): the first one where the camera looks
                if d == 0 && std::env::var_os("SG_FX_DUST").is_some() {
                    (cx, cz) = (self.cam_x + 1.5 * TILE_SIZE, self.cam_z);
                }
                let gy = self.terrain.height_at(cx, cz);
                let tall = (1.8 + 0.8 * r(5)) * TILE_SIZE;
                let spin = 3.5 + 1.5 * r(6);
                for i in 0..160u32 {
                    let q = |j: u32| unit(hash(&[seed, DUST, d, i, j]));
                    let up = q(0).powf(0.8);
                    // wider towards the top, leaning a little downwind
                    let radius = (0.08 + 0.35 * up) * TILE_SIZE;
                    let ang = q(1) * TAU + t * spin * (1.4 - up * 0.6);
                    let lean = up * 0.25 * TILE_SIZE;
                    let (px, pz) = (cx + ang.cos() * radius + lean, cz + ang.sin() * radius * 0.6);
                    let (x, y) = screen(px, gy + up * tall, pz);
                    let size = (0.06 + 0.10 * up) * TILE_SIZE / upp;
                    let size = size.max(1.2 * vscale);
                    let al = k * (0.16 + 0.30 * (1.0 - up)) * (0.6 + 0.4 * q(2));
                    blob(&mut v, x, y, size, size, [0.93, 0.85, 0.70, al]);
                }
                // dust stirred at its foot
                let (fx, fy) = screen(cx, gy, cz);
                let foot = 0.45 * TILE_SIZE / upp;
                blob(&mut v, fx, fy, foot, foot * 0.45, [0.92, 0.84, 0.68, 0.3 * k]);
            }
            g.tris(Mode::Flat, Some(dot), &u, &v);
            v.clear();
        }
        if a.hail > 0.0 {
            // hail: small white pellets falling fast and nearly straight, bouncing once where they land
            let n = ((w * h) / (1920.0 * 1080.0) * 900.0 * a.hail).clamp(30.0, 3000.0) as u32;
            let fall = 0.5 * h;
            for i in 0..n {
                let r = |j: u32| unit(hash(&[seed, HAIL, i, j]));
                let f = (r(2) + t * (1.6 + 0.6 * r(3))).fract();
                let (x, ground) = (r(0) * w, r(1) * h);
                let size = (1.1 + 0.9 * r(4)) * vscale;
                if f < 0.8 {
                    let y = ground - fall * (1.0 - f / 0.8);
                    blob(&mut v, x + 0.05 * (ground - y), y, size, size * 1.5, [0.95, 0.97, 1.0, 0.8]);
                } else {
                    // the bounce: up a little and down again, fading
                    let e = (f - 0.8) / 0.2;
                    let hop = (e * std::f32::consts::PI).sin() * 9.0 * vscale * (0.5 + r(5));
                    blob(&mut v, x + 6.0 * e * vscale * (r(6) - 0.5), ground - hop, size, size, [0.95, 0.97, 1.0, 0.8 * (1.0 - e)]);
                }
            }
            g.tris(Mode::Flat, Some(dot), &u, &v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_clouds_need_heavy_rain() {
        assert_eq!(storm_clouds(0.3), 0.0);
        assert!(storm_clouds(0.75) > 0.3);
        assert_eq!(storm_clouds(1.0), 1.0);
    }

    #[test]
    fn fog_lies_in_the_morning() {
        assert_eq!(fog_at(0.0), 1.0);
        assert!(fog_at(0.15) > 0.2 && fog_at(0.15) < 0.9);
        assert_eq!(fog_at(0.5), 0.0);
        assert!(fog_at(0.97) > 0.8);
        assert_eq!(evening_fog_at(0.5), 0.0);
        assert!(evening_fog_at(0.86) > 0.7);
    }

    #[test]
    fn hail_is_a_short_burst() {
        assert!((hail_at(0.5, 0.5) - 1.0).abs() < 1e-5);
        assert!(hail_at(0.51, 0.5) > 0.3);
        assert_eq!(hail_at(0.56, 0.5), 0.0);
    }

    #[test]
    fn dust_devils_come_out_in_the_afternoon() {
        assert_eq!(dust_at(0.2, 2.0), 0.0);
        assert_eq!(dust_at(0.6, 2.0), 2.0);
        assert_eq!(dust_at(0.9, 2.0), 0.0);
    }
}
