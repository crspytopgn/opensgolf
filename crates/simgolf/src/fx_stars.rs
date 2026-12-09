//! Enhanced graphics' night sky (docs/ENHANCED.md, "Night sky"; the port's own, off by default): with the time of day,
//! stars come out in the sky past the course after dusk and fade again at dawn, the moon crosses the sky through the night
//! in its phase (one step of a 29.5-night cycle each night), and now and then a shooting star streaks across. Rain, snow
//! and a grey sky hide them.
//!
//! All of it is drawn here (points, a disc and a streak in the sky's own pass, before the course is drawn over it), so it
//! shows only where the sky does: past the map's edges, more of it with the camera tilted. Where the stars sit, how they
//! twinkle and when a star shoots come from render-side hashes; nothing of the game's own random generator is used.
use crate::app::App;
use crate::fx_light::Atmos;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use std::f32::consts::{PI, TAU};

/// Nights in the moon's cycle (the synodic month).
pub const LUNATION: f32 = 29.53;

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

/// The moon's phase on night `night` of a course whose effects' seed is `seed`: 0 new, 0.25 first quarter, 0.5 full, 0.75
/// last quarter. Each course starts somewhere else in the cycle.
pub fn moon_phase(seed: u32, night: i64) -> f32 {
    let start = unit(hash(&[seed, 0x6d6f_6f6e])) * LUNATION;
    ((night as f32 + start) / LUNATION).rem_euclid(1.0)
}

/// How far through the night day phase `p` is (0 at dusk, 1 at dawn; the evening lights' night, fx_night.rs `night_at`).
pub fn night_progress(p: f32) -> f32 {
    let q = if p > 0.5 { p - 0.84 } else { p + 1.0 - 0.84 };
    (q / 0.22).clamp(0.0, 1.0)
}

/// The lit part of the moon's disc at height `y` (-1..1 of its radius) in phase `phase`: the span (from, to) across it, in
/// radii, or None where none of that row is lit. Waxing, the right side is lit (as seen from the northern half of the
/// world); waning, the left.
pub fn lit_span(phase: f32, y: f32) -> Option<(f32, f32)> {
    let hw = (1.0 - y * y).max(0.0).sqrt();
    let k = (TAU * phase).cos();
    let (a, b) = if phase <= 0.5 { (k * hw, hw) } else { (-hw, -k * hw) };
    (b - a > 1e-4).then_some((a, b))
}

impl App {
    /// The night sky's part of this moment's atmosphere: how bright the stars are (0 by day, under rain or snow or a grey
    /// sky), the moon's phase and how far through the night it is.
    pub(crate) fn fx_night_sky_atmos(&self, a: &mut Atmos, phase: f32) {
        let dark = crate::fx_night::night_at(phase);
        let clear = (1.0 - a.rain) * (1.0 - a.snowfall);
        a.stars = dark * clear;
        // after dark the golfers play glowing yellow balls, as night golfers do
        a.night_balls = dark;
        let dt = crate::fx_light::day_ticks() as f32;
        let t = self.game_tick as f32 + self.tick_fraction();
        // the night's number: it does not change during a night (dusk to dawn spans no middle of the day)
        let night = (t / dt + crate::fx_light::DAY_START - 0.5).floor() as i64;
        a.moon = moon_phase(self.fx_seed(), night);
        a.night_t = night_progress(phase);
    }

    /// The stars, the moon and a shooting star over the sky's gradient (fx.rs `fx_sky`), before the course is drawn.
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
        // the moon: rising low on the left at dusk, highest at midnight, setting on the right by dawn
        let t = a.night_t;
        let (mx, my) = (w * (0.12 + 0.76 * t), h * (0.30 - 0.20 * (PI * t).sin()));
        let rad = 15.0 * vscale;
        let mk = k * smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.92, 1.0, t));
        if mk > 0.0 {
            let lit_amount = 0.5 - 0.5 * (TAU * a.moon).cos();
            // the glow grows with the lit part
            blob(&mut v, mx, my, rad * 5.0, [0.75, 0.82, 1.0, 0.16 * mk * lit_amount]);
            blob(&mut v, mx, my, rad * 2.2, [0.9, 0.92, 1.0, 0.22 * mk * lit_amount]);
            g.tris(Mode::Flat, Some(dot), &u, &v);
            v.clear();
            // the dark of the disc, faintly lit by the earth, then its lit part row by row
            let rows = 24;
            let span = |v: &mut Vec<Vert>, y0: f32, y1: f32, (a0, b0): (f32, f32), (a1, b1): (f32, f32), c: [f32; 4]| {
                let p = |x: f32, y: f32| at(mx + x * rad, my + y * rad, 0.5, 0.5, c);
                let (p0, p1, p2, p3) = (p(a0, y0), p(b0, y0), p(b1, y1), p(a1, y1));
                v.extend_from_slice(&[p0, p1, p2, p0, p2, p3]);
            };
            for i in 0..rows {
                let (y0, y1) = (-1.0 + 2.0 * i as f32 / rows as f32, -1.0 + 2.0 * (i + 1) as f32 / rows as f32);
                let hw = |y: f32| (1.0 - y * y).max(0.0).sqrt();
                span(&mut v, y0, y1, (-hw(y0), hw(y0)), (-hw(y1), hw(y1)), [0.20, 0.24, 0.36, 0.55 * mk]);
            }
            for i in 0..rows {
                let (y0, y1) = (-1.0 + 2.0 * i as f32 / rows as f32, -1.0 + 2.0 * (i + 1) as f32 / rows as f32);
                if let (Some(s0), Some(s1)) = (lit_span(a.moon, y0), lit_span(a.moon, y1)) {
                    span(&mut v, y0, y1, s0, s1, [0.97, 0.96, 0.88, mk]);
                }
            }
            g.tris(Mode::Flat, Some(dot), &u, &v);
            v.clear();
        }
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

    #[test]
    fn the_moon_waxes_and_wanes() {
        // new: nothing lit; full: the whole row; first quarter: the right half; last quarter: the left half
        assert!(lit_span(0.0, 0.0).is_none());
        assert_eq!(lit_span(0.5, 0.0).map(|(a, b)| ((a * 100.0).round(), (b * 100.0).round())), Some((-100.0, 100.0)));
        let (a, b) = lit_span(0.25, 0.0).unwrap();
        assert!(a.abs() < 1e-4 && (b - 1.0).abs() < 1e-4);
        let (a, b) = lit_span(0.75, 0.0).unwrap();
        assert!((a + 1.0).abs() < 1e-4 && b.abs() < 1e-4);
        // a crescent is thin, a gibbous moon wide
        let w = |p: f32| lit_span(p, 0.0).map(|(a, b)| b - a).unwrap_or(0.0);
        assert!(w(0.1) < 0.4 && w(0.4) > 1.6 && w(0.9) < 0.4);
    }

    #[test]
    fn a_phase_step_a_night() {
        let p0 = moon_phase(7, 100);
        let p1 = moon_phase(7, 101);
        assert!(((p1 - p0).rem_euclid(1.0) - 1.0 / LUNATION).abs() < 1e-4);
        assert!((0.0..1.0).contains(&p0));
        // other courses start elsewhere in the cycle
        assert!((moon_phase(8, 100) - p0).abs() > 1e-3);
    }

    #[test]
    fn the_night_runs_from_dusk_to_dawn() {
        assert_eq!(night_progress(0.84), 0.0);
        assert!((night_progress(0.95) - 0.5).abs() < 1e-4);
        assert!((night_progress(0.06) - 1.0).abs() < 1e-4);
    }
}
