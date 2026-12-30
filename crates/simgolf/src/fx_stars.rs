//! Enhanced graphics' night sky (docs/ENHANCED.md, "Night sky"; the port's own, off by default): with the time of day,
//! stars come out in the sky past the course after dusk and fade again at dawn, and now and then a shooting star streaks
//! across. Rain, snow and a grey sky hide them.
//!
//! All of it is drawn here (points and a streak in the sky's own pass, before the course is drawn over it), so it
//! shows only where the sky does: past the map's edges, more of it with the camera tilted. Where the stars sit, how they
//! twinkle and when a star shoots come from render-side hashes; nothing of the game's own random generator is used.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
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

/// The sky of a property a pack says is airless (app.rs `airless`), over all the rest of this moment's atmosphere: black by
/// day too, with its stars (`stars`: the Night sky tick) a little fainter in the sun, and nothing that needs air to happen:
/// no wind, cloud, rain, snow, mist, haze or fireflies, and no season's colours on the ground.
pub(crate) fn airless_sky(a: &mut Atmos, stars: bool) {
    a.sky_top = [0.010, 0.010, 0.025];
    a.sky_low = [0.035, 0.040, 0.075];
    a.below = [0.020, 0.020, 0.040];
    a.haze_col = a.sky_low;
    if stars {
        a.stars = a.stars.max(0.7);
    }
    (a.cloud, a.cloud_vel, a.wind) = (0.0, [0.0; 2], Default::default());
    (a.rain, a.wet, a.puddles, a.rainbow, a.flash, a.storm, a.hail) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    (a.snow, a.snowfall, a.ice, a.season) = (0.0, 0.0, 0.0, Default::default());
    (a.mist, a.haze, a.fog_bank, a.dust_devils, a.fireflies) = (0.0, 0.0, 0.0, 0.0, 0.0);
}

impl App {
    /// The night sky's part of this moment's atmosphere: how bright the stars are (0 by day, under rain or snow or a grey
    /// sky).
    pub(crate) fn fx_night_sky_atmos(&self, a: &mut Atmos, phase: f32) {
        let dark = crate::fx_night::night_at(phase);
        let clear = (1.0 - a.rain) * (1.0 - a.snowfall);
        a.stars = dark * clear;
        // after dark the golfers play glowing yellow balls, as night golfers do
        a.night_balls = dark;
    }

    /// The stars and a shooting star over the sky's gradient (fx.rs `fx_sky`), before the course is drawn.
    pub(crate) fn fx_night_sky_draw(&mut self, g: &mut Gfx, a: &Atmos) {
        if a.stars <= 0.0 {
            return;
        }
        let (w, h) = (self.draw_w, self.draw_h);
        let vscale = crate::ui::view_scale(w, h);
        let dot = crate::fx::gpu(g).dot;
        let u = Uniforms::flat(&Mat4::identity(), &Mat4::identity());
        let (sx, sy) = (2.0 / w, 2.0 / h);
        // pixels (from the top left) to clip space
        let at = |px: f32, py: f32, tu: f32, tv: f32, c: [f32; 4]| Vert::new(px * sx - 1.0, 1.0 - py * sy, 0.0, tu, tv).col(c);
        let blob = |v: &mut Vec<Vert>, x: f32, y: f32, r: f32, c: [f32; 4]| {
            v.extend_from_slice(&[
                at(x - r, y - r, 0.0, 0.0, c),
                at(x + r, y - r, 1.0, 0.0, c),
                at(x + r, y + r, 1.0, 1.0, c),
                at(x - r, y - r, 0.0, 0.0, c),
                at(x + r, y + r, 1.0, 1.0, c),
                at(x - r, y + r, 0.0, 1.0, c),
            ]);
        };
        let seed = self.fx_seed();
        let time = self.fx.time;
        let k = a.stars;
        // about 300 stars on an 800 x 600 sky, thinning towards the horizon's haze (60 % of the way down)
        let n = ((w * h) / (800.0 * 600.0) / (vscale * vscale) * 300.0).clamp(150.0, 1400.0) as u32;
        let mut v: Vec<Vert> = Vec::with_capacity(n as usize * 6);
        for i in 0..n {
            let r = |j: u32| unit(hash(&[seed, 0x7374_6172, i, j]));
            let (x, y) = (r(0) * w, r(1).powf(1.35) * h * 0.62);
            let fade = 1.0 - smoothstep(0.35, 0.62, y / h);
            let mag = r(2).powf(3.0);
            let twinkle = 0.75 + 0.25 * (time * (1.3 + 2.5 * r(3)) + r(4) * TAU).sin();
            let al = k * fade * (0.25 + 0.75 * mag) * twinkle;
            if al <= 0.02 {
                continue;
            }
            // most a little blue-white, a few warmer
            let warm = r(5);
            let col = if warm > 0.85 {
                [1.0, 0.88, 0.72]
            } else if warm < 0.25 {
                [0.78, 0.86, 1.0]
            } else {
                [0.95, 0.96, 1.0]
            };
            let rad = (0.9 + 1.6 * mag) * vscale;
            blob(&mut v, x, y, rad * 2.2, [col[0], col[1], col[2], al * 0.35]);
            blob(&mut v, x, y, rad, [col[0], col[1], col[2], al]);
        }
        g.tris(Mode::Flat, Some(dot), &u, &v);
        v.clear();
        // a shooting star: in about one stretch of eight seconds in three, a streak for under a second
        let slot = (time / 8.0).floor();
        let hs = hash(&[seed, 0x6d65_7465, slot as i32 as u32]);
        if unit(hs) < 0.34 {
            let r = |j: u32| unit(hash(&[hs, j]));
            let start = slot * 8.0 + r(0) * 6.5;
            let life = 0.55 + 0.35 * r(1);
            let e = (time - start) / life;
            if (0.0..1.0).contains(&e) {
                let (x0, y0) = (w * (0.1 + 0.8 * r(2)), h * (0.03 + 0.22 * r(3)));
                // falling a little as it goes, to the left or the right
                let ang = 0.15 + 0.5 * r(4);
                let (dx, dy) = (ang.cos() * if r(5) < 0.5 { 1.0 } else { -1.0 }, ang.sin());
                let len = (140.0 + 120.0 * r(6)) * vscale;
                let head = e * len;
                let tail = (head - 60.0 * vscale).max(0.0);
                let fade = k * (1.0 - smoothstep(0.6, 1.0, e)) * smoothstep(0.0, 0.1, e);
                let (hx, hy) = (x0 + dx * head, y0 + dy * head);
                let (tx, ty) = (x0 + dx * tail, y0 + dy * tail);
                let half = 0.9 * vscale;
                let (nx, ny) = (-dy * half, dx * half);
                let ch = [1.0, 1.0, 0.95, 0.9 * fade];
                let ct = [0.8, 0.85, 1.0, 0.0];
                let q = [
                    at(tx + nx, ty + ny, 0.5, 0.5, ct),
                    at(hx + nx, hy + ny, 0.5, 0.5, ch),
                    at(hx - nx, hy - ny, 0.5, 0.5, ch),
                    at(tx - nx, ty - ny, 0.5, 0.5, ct),
                ];
                v.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                blob(&mut v, hx, hy, 3.0 * vscale, [1.0, 1.0, 0.95, 0.7 * fade]);
                g.tris(Mode::Flat, Some(dot), &u, &v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An airless property's sky is black whatever the hour and the weather before it, and shows its stars by day.
    #[test]
    fn an_airless_sky_is_black_with_stars_by_day() {
        let mut a =
            Atmos { sky_top: [0.3, 0.5, 0.8], sky_low: [0.8, 0.9, 1.0], rain: 1.0, cloud: 0.4, haze: 0.5, mist: 0.8, ..Atmos::default() };
        airless_sky(&mut a, true);
        assert!(a.sky_top.iter().chain(&a.sky_low).chain(&a.below).all(|&v| v < 0.1));
        assert!(a.stars > 0.0);
        assert_eq!((a.rain, a.cloud, a.haze, a.mist, a.wind.k), (0.0, 0.0, 0.0, 0.0, 0.0));
        let mut b = Atmos::default();
        airless_sky(&mut b, false);
        assert_eq!(b.stars, 0.0, "no stars with the Night sky tick off");
    }
}
