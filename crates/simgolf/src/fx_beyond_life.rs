//! Enhanced graphics life beyond your land (docs/ENHANCED.md, "Life beyond your land"; the port's own, off by default),
//! with the Beyond your land extra's blurred land: cars coming and going on the road to the club, now and then a train on
//! a railway running past the land, and after dark the homes' windows, street lamps along the road and the lights of a
//! town further out. Drawing only: where the cars are and when the trains run come from the effects' clock and a hash of
//! the course, never the game's random generator.
use crate::app::App;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use sg_core::terrain::TILE_SIZE;

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn hash(w: &[u32]) -> u32 {
    crate::fx_light::hash_of(w)
}

/// Cars on the road (both ways together) and their speed, in tiles a second.
const CARS: u32 = 7;
const CAR_SPEED: f32 = 0.8;
/// A train's carriages, how fast it goes (tiles a second) and how often one comes (seconds).
const CARRIAGES: u32 = 7;
const TRAIN_SPEED: f32 = 1.6;
const TRAIN_EVERY: f32 = 150.0;

/// The point `d` world units along a polyline (x, z, faded), and its direction; None past either end.
pub fn along(line: &[[f32; 3]], d: f32) -> Option<([f32; 3], [f32; 2])> {
    if d < 0.0 {
        return None;
    }
    let mut left = d;
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz);
        if l <= 1e-4 {
            continue;
        }
        if left <= l {
            let t = left / l;
            return Some(([a[0] + dx * t, a[1] + dz * t, a[2] + (b[2] - a[2]) * t], [dx / l, dz / l]));
        }
        left -= l;
    }
    None
}

/// A polyline's length.
pub fn length(line: &[[f32; 3]]) -> f32 {
    line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// The cars' paint: a few everyday colours.
const PAINT: [[f32; 3]; 6] =
    [[0.75, 0.12, 0.10], [0.92, 0.92, 0.90], [0.15, 0.25, 0.55], [0.18, 0.18, 0.20], [0.60, 0.62, 0.64], [0.20, 0.42, 0.25]];

impl App {
    /// After the land past the property is drawn (fx.rs, with its haze): the cars, the train and the night's lights.
    pub(crate) fn fx_life_draw(&mut self, g: &mut Gfx, lit: &Uniforms) {
        // (nobody drives where there is no air: a track to the domes, no traffic, trains or town)
        if !crate::fx::settings().life_beyond || !crate::extras::land_beyond() || self.airless {
            return;
        }
        // unlit: the cars and the train take the hour's light by hand (`shade`), the lights are their own colour
        let flat = Uniforms { lit: 0.0, alpha_ref: -1.0, light_amb: [1.0; 3], light_dif: [0.0; 3], light_spec: [0.0; 3], ..*lit };
        let u = &flat;
        let a = &self.fx.atmos;
        let shade = if a.tinted { [a.sprite[0].min(1.2), a.sprite[1].min(1.2), a.sprite[2].min(1.2)] } else { [1.0; 3] };
        let t = self.fx.time;
        let seed = self.fx_seed();
        // after dark, with the time of day (the evening's own night, fx_night.rs)
        let night = if crate::fx::settings().time_of_day { crate::fx_night::night_at(self.fx_day().1) } else { 0.0 };
        let haze = self.beyond.clear.unwrap_or(self.beyond.haze);
        let road = self.beyond.road_line.clone();
        let rail = self.beyond.rail_line.clone();
        let mut solid: Vec<Vert> = Vec::new();
        let mut glow: Vec<Vert> = Vec::new();
        let m = self.mv;
        let (rx, ry, rz, ux, uy, uz) = (m[0], m[4], m[8], m[1], m[5], m[9]);
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        let px = self.upp * vscale;
        // a soft blurred shape standing at (x, y, z) along `dir`: `len` long, and `wid` tall up the screen, to its soft
        // edge (a blur facing the view), so a car or a train reads by its colour and size, not its detail. Faded `f` into
        // the haze.
        let soft = |v: &mut Vec<Vert>, x: f32, z: f32, dir: [f32; 2], len: f32, wid: f32, y: f32, col: [f32; 3], k: f32, f: f32| {
            let c = [col[0] * shade[0], col[1] * shade[1], col[2] * shade[2]];
            let c = [c[0] * (1.0 - f) + haze[0] * f, c[1] * (1.0 - f) + haze[1] * f, c[2] * (1.0 - f) + haze[2] * f, k * (1.0 - f * f)];
            let (ax, az) = (dir[0] * len * 0.5, dir[1] * len * 0.5);
            let (wx, wy, wz) = (ux * wid * 0.5, uy * wid * 0.5, uz * wid * 0.5);
            let p = |a: f32, b: f32, tu: f32, tv: f32| Vert::new(x + ax * a + wx * b, y + wy * b, z + az * a + wz * b, tu, tv).col(c);
            let (q0, q1, q2, q3) = (p(-1.0, -1.0, 0.0, 0.0), p(1.0, -1.0, 1.0, 0.0), p(1.0, 1.0, 1.0, 1.0), p(-1.0, 1.0, 0.0, 1.0));
            v.extend_from_slice(&[q0, q1, q2, q0, q2, q3]);
        };
        // a light: a soft glow facing the screen, `r` of the art's pixels across (never too small to see far out)
        let light_px = px * self.art_scale().max(0.4);
        let light = |v: &mut Vec<Vert>, x: f32, y: f32, z: f32, r: f32, c: [f32; 4]| {
            let rr = r * light_px;
            let p = |cx: f32, cy: f32, tu: f32, tv: f32| {
                Vert::new(x + rx * cx + ux * cy, y + ry * cx + uy * cy, z + rz * cx + uz * cy, tu, tv).col(c)
            };
            v.extend_from_slice(&[
                p(-rr, rr, 0.0, 0.0),
                p(rr, rr, 1.0, 0.0),
                p(rr, -rr, 1.0, 1.0),
                p(-rr, rr, 0.0, 0.0),
                p(rr, -rr, 1.0, 1.0),
                p(-rr, -rr, 0.0, 1.0),
            ]);
        };
        // the traffic: cars spread along the road each way, on their own side, wrapping round from its far end
        let rl = length(&road);
        // the cars keep to the road past your land: it starts at the club, so they come out of (and go into) the land's
        // edge, fading there, and never drive on over the course
        let on_land = |p: &[f32; 3]| {
            let (tx, ty) = self.terrain.tile_of(p[0], p[1]);
            self.terrain.inside(tx, ty) && self.terrain.type_at(tx, ty) != sg_core::land::T_OUT as i32
        };
        let d0 = road.iter().position(|p| !on_land(p)).map_or(rl, |i| length(&road[..=i]));
        if rl - d0 > 2.0 * TILE_SIZE {
            let span = rl - d0;
            for i in 0..CARS {
                let r = |j: u32| unit(hash(&[seed, 0x6361_7273, i, j]));
                let out = i % 2 == 0;
                let speed = CAR_SPEED * (0.8 + 0.4 * r(1)) * TILE_SIZE;
                let s = (r(0) * span + speed * t).rem_euclid(span + 2.0 * TILE_SIZE) - 0.5 * TILE_SIZE;
                let d = if out { d0 + s } else { rl - s };
                if d < d0 {
                    continue;
                }
                // fading in over the first half tile past the land's edge
                let edge = ((d - d0) / (0.5 * TILE_SIZE)).clamp(0.0, 1.0);
                let Some((p, dir)) = along(&road, d) else { continue };
                let dir = if out { dir } else { [-dir[0], -dir[1]] };
                // keep to the right
                let lane = 0.07 * TILE_SIZE;
                let (x, z) = (p[0] - dir[1] * lane, p[1] + dir[0] * lane);
                let f = p[2].clamp(0.0, 1.0);
                if f > 0.97 {
                    continue;
                }
                let gy = self.beyond_height(x, z) + 6.0;
                let col = PAINT[(r(2) * PAINT.len() as f32) as usize % PAINT.len()];
                // the car, blurred: its paint, and a paler roof and windows on top
                soft(&mut solid, x, z, dir, 0.62 * TILE_SIZE, 0.34 * TILE_SIZE, gy + 0.1 * TILE_SIZE, col, edge, f);
                soft(&mut solid, x, z, dir, 0.3 * TILE_SIZE, 0.16 * TILE_SIZE, gy + 0.16 * TILE_SIZE, [0.62, 0.68, 0.74], 0.4 * edge, f);
                if night > 0.0 {
                    let k = night * (1.0 - f) * edge;
                    let (fx, fz) = (x + dir[0] * 0.13 * TILE_SIZE, z + dir[1] * 0.13 * TILE_SIZE);
                    let (bx, bz) = (x - dir[0] * 0.12 * TILE_SIZE, z - dir[1] * 0.12 * TILE_SIZE);
                    light(&mut glow, fx, gy + 3.0, fz, 3.2, [1.0, 0.95, 0.75, 0.75 * k]);
                    light(&mut glow, bx, gy + 3.0, bz, 1.8, [1.0, 0.15, 0.10, 0.6 * k]);
                }
            }
            // street lamps along the road after dark, every two tiles
            if night > 0.0 {
                let mut d = d0 + 0.5 * TILE_SIZE;
                while let Some((p, dir)) = along(&road, d) {
                    let f = p[2].clamp(0.0, 1.0);
                    let side = 0.22 * TILE_SIZE;
                    let (x, z) = (p[0] - dir[1] * side, p[1] + dir[0] * side);
                    let y = self.beyond_height(x, z) + 0.35 * TILE_SIZE;
                    light(&mut glow, x, y, z, 3.5, [1.0, 0.82, 0.50, 0.55 * night * (1.0 - f)]);
                    d += 2.0 * TILE_SIZE;
                }
                // the town at the road's far end: a cluster of warm windows and streets, deep in the haze
                let mut td = rl * 0.92;
                if let Some(i) = road.iter().position(|p| p[2] >= 0.5) {
                    td = td.min(length(&road[..=i]));
                }
                if let Some((end, _)) = along(&road, td) {
                    for i in 0..70u32 {
                        let r = |j: u32| unit(hash(&[seed, 0x746f_776e, i, j]));
                        let ang = r(0) * std::f32::consts::TAU;
                        let dist = r(1).sqrt() * 4.0 * TILE_SIZE;
                        let (x, z) = (end[0] + ang.cos() * dist, end[1] + ang.sin() * dist);
                        let y = self.beyond_height(x, z) + 0.2 * TILE_SIZE * r(2);
                        let twinkle = 0.8 + 0.2 * (t * (0.7 + r(3)) + r(4) * std::f32::consts::TAU).sin();
                        let warm = if r(5) < 0.8 { [1.0, 0.80, 0.45] } else { [0.85, 0.92, 1.0] };
                        light(&mut glow, x, y, z, 1.6 + 1.6 * r(6), [warm[0], warm[1], warm[2], 0.7 * night * twinkle]);
                    }
                }
            }
        }
        // the railway: its track, and now and then a train along it
        let ll = length(&rail);
        if ll > 4.0 * TILE_SIZE {
            let mut track: Vec<Vert> = Vec::new();
            for w in rail.windows(2) {
                let (a, b) = (w[0], w[1]);
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let l = dx.hypot(dz).max(1e-3);
                let (nx, nz) = (-dz / l, dx / l);
                // one soft dark band, blurred across (the dot texture's middle row) as the land round it is
                let half = 0.18 * TILE_SIZE;
                let v = |p: [f32; 3], s: f32, tu: f32| {
                    let (x, z) = (p[0] + nx * s, p[1] + nz * s);
                    let f = p[2].clamp(0.0, 1.0);
                    Vert::new(x, self.beyond_height(x, z) + 7.0, z, tu, 0.5).col([
                        0.24 * shade[0],
                        0.21 * shade[1],
                        0.18 * shade[2],
                        0.45 * (1.0 - f),
                    ])
                };
                track.extend_from_slice(&[
                    v(a, -half, 0.0),
                    v(b, -half, 0.0),
                    v(b, half, 1.0),
                    v(a, -half, 0.0),
                    v(b, half, 1.0),
                    v(a, half, 1.0),
                ]);
            }
            let dot = crate::fx::gpu(g).dot;
            g.tris(Mode::Flat, Some(dot), u, &track);
            // a train every TRAIN_EVERY seconds or so, one way then the other
            let run = (t / TRAIN_EVERY).floor();
            let mut into = t - run * TRAIN_EVERY;
            // test hook: SG_FX_TRAIN_AT=S puts the train S seconds into its run
            if let Some(at) = std::env::var("SG_FX_TRAIN_AT").ok().and_then(|v| v.parse::<f32>().ok()) {
                into = at;
            }
            let speed = TRAIN_SPEED * TILE_SIZE;
            let head = into * speed - 2.0 * TILE_SIZE;
            let back = run as i64 % 2 == 1;
            let car = 0.62 * TILE_SIZE;
            if head - CARRIAGES as f32 * car < ll {
                // the train, blurred into one smooth band: soft pieces a fifth of a tile apart from its tail to its head
                // (each a carriage and more long, so they melt together), the engine's red at the front
                let total = (CARRIAGES as f32 + 1.0) * car;
                let step = 0.2 * TILE_SIZE;
                let pieces = (total / step).ceil() as i32;
                for q in 0..=pieces {
                    let s = head - total + q as f32 * step;
                    let d = if back { ll - s } else { s };
                    let Some((p, dir)) = along(&rail, d) else { continue };
                    let f = p[2].clamp(0.0, 1.0);
                    if f > 0.97 {
                        continue;
                    }
                    let gy = self.beyond_height(p[0], p[1]) + 7.0 + 0.06 * TILE_SIZE;
                    let engine = s > head - car;
                    let col = if engine { [0.72, 0.16, 0.12] } else { [0.30, 0.42, 0.55] };
                    let len = if engine { car * 1.1 } else { car * 1.3 };
                    soft(&mut solid, p[0], p[1], dir, len, 0.7 * TILE_SIZE, gy + 0.12 * TILE_SIZE, col, 0.6, f);
                }
                // after dark its headlight and a row of lit windows
                if night > 0.0 {
                    for c in 0..=CARRIAGES {
                        let s = head - c as f32 * car - car * 0.5;
                        let d = if back { ll - s } else { s };
                        let Some((p, dir)) = along(&rail, d) else { continue };
                        let f = p[2].clamp(0.0, 1.0);
                        let k = night * (1.0 - f);
                        let gy = self.beyond_height(p[0], p[1]) + 7.0;
                        if c == 0 {
                            let sgn = if back { -1.0 } else { 1.0 };
                            let (hx, hz) = (p[0] + dir[0] * car * 0.5 * sgn, p[1] + dir[1] * car * 0.5 * sgn);
                            light(&mut glow, hx, gy + 6.0, hz, 4.0, [1.0, 0.95, 0.75, 0.8 * k]);
                        } else {
                            light(&mut glow, p[0], gy + 0.12 * TILE_SIZE, p[1], 4.0, [1.0, 0.85, 0.55, 0.45 * k]);
                        }
                    }
                }
            }
        }
        let dot = crate::fx::gpu(g).dot;
        g.tris(Mode::Flat, Some(dot), u, &solid);
        if !glow.is_empty() {
            g.tris(Mode::Flat, Some(dot), u, &glow);
        }
        g.flush();
    }

    /// The homes' lit windows after dark, over the houses' pictures (fx_overlay, after the props): two or three small
    /// warm squares on the wall facing the view, and a faint glow round each house.
    pub(crate) fn fx_life_windows(&mut self, g: &mut Gfx) {
        if !crate::fx::settings().life_beyond || !crate::extras::land_beyond() || !crate::fx::settings().time_of_day {
            return;
        }
        let night = crate::fx_night::night_at(self.fx_day().1);
        if night <= 0.0 || self.beyond.homes.is_empty() {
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
        // a tile's width on screen, for the windows' size and spacing
        let tile = {
            let (a, b) = (screen(0.0, 0.0, 0.0), screen(TILE_SIZE, 0.0, 0.0));
            (a.0 - b.0).hypot(a.1 - b.1)
        };
        let seed = self.fx_seed();
        let mut v: Vec<Vert> = Vec::new();
        let mut quad = |x: f32, y: f32, rx: f32, ry: f32, c: [f32; 4]| {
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
        let homes = self.beyond.homes.clone();
        for (i, &(x, z, fade, _)) in homes.iter().enumerate() {
            let k = night * (1.0 - fade);
            if k <= 0.02 {
                continue;
            }
            let y = self.beyond_height(x, z);
            let (cx, cy) = screen(x, y, z);
            // a soft spill of light round the house
            quad(cx, cy + 0.2 * tile, 1.1 * tile, 0.55 * tile, [1.0, 0.72, 0.38, 0.22 * k]);
            for j in 0..3u32 {
                let r = |q: u32| unit(hash(&[seed, 0x686f_6d65, i as u32, j, q]));
                if r(0) < 0.3 {
                    continue;
                }
                let wx = cx + (j as f32 - 1.0) * 0.24 * tile;
                let wy = cy + (0.24 + 0.03 * r(1)) * tile;
                let s = (0.06 * tile).max(2.0);
                quad(wx, wy, s, s * 1.2, [1.0, 0.85, 0.5, k]);
            }
        }
        if !v.is_empty() {
            let dot = crate::fx::gpu(g).dot;
            g.tris(Mode::Flat, Some(dot), &u, &v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_along_a_line() {
        let line = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.5], [100.0, 100.0, 1.0]];
        assert!((length(&line) - 200.0).abs() < 1e-3);
        let (p, d) = along(&line, 50.0).unwrap();
        assert!((p[0] - 50.0).abs() < 1e-3 && (p[2] - 0.25).abs() < 1e-3 && (d[0] - 1.0).abs() < 1e-3);
        let (p, d) = along(&line, 150.0).unwrap();
        assert!((p[1] - 50.0).abs() < 1e-3 && (d[1] - 1.0).abs() < 1e-3);
        assert!(along(&line, 250.0).is_none());
        assert!(along(&line, -1.0).is_none());
    }
}
