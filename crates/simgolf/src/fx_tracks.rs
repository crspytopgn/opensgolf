//! Enhanced graphics footprints and tracks (docs/ENHANCED.md, "Footprints and tracks"; the port's own, off by default):
//! the golfers leave footprints across the bunkers, and across the grass while the morning's dew, frost or snow lies on
//! it, and the buggies leave two faint wheel lines on the grass. Bunker prints and wheel lines fade over a few hours of the
//! game's day; prints in the dew go as it dries. Drawing only: the golfers' places are read from the simulation after
//! each tick, as the ball trails' are (fx_ball.rs), and nothing is written back.
use crate::app::App;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use sg_core::golfer::flag;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL as PX;

/// The most marks kept; the oldest go first.
const MAX_MARKS: usize = 6000;
/// A footstep's length and a print's size, in world units (the art's pixels times PX).
const STRIDE: f32 = 3.0 * PX;
/// How far a buggy goes between two pieces of its wheel lines.
const WHEEL_STEP: f32 = 2.5 * PX;
/// Half the buggy's track, wheel to wheel.
const GAUGE: f32 = 1.4 * PX;
/// How long a bunker print and a wheel line last, in light days (the light's day, fx_light.rs `day_ticks`).
const SAND_DAYS: f32 = 0.18;
const WHEEL_DAYS: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A footprint in a bunker.
    Sand,
    /// A footprint in the dew, the frost or the snow on the grass.
    Dew,
    /// A piece of a buggy's two wheel lines, from the last piece's place.
    Wheel,
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    kind: Kind,
    /// Where (world x, z), and for a wheel line where its last piece was.
    x: f32,
    z: f32,
    from: [f32; 2],
    /// Which way it points (world x, z, unit).
    dir: [f32; 2],
    /// The game tick it was made at.
    born: u32,
}

/// The marks and, per golfer, where the last one was made and which foot is next.
#[derive(Default)]
pub struct TrackState {
    marks: std::collections::VecDeque<Mark>,
    last: Vec<Option<([f32; 2], bool, bool)>>,
}

/// What a footprint is made in, from the ground's kind (sg_core tile types) and the morning's cover on the grass, or None.
fn ground_for(ty: u8, cover: f32) -> Option<Kind> {
    match ty {
        7..=9 => Some(Kind::Sand),
        // grass: tee, fairways, rough (not the greens, which the golfers keep off in spirit)
        0 | 2..=5 if cover > 0.15 => Some(Kind::Dew),
        _ => None,
    }
}

/// How strong a mark still is (0 gone .. 1 new) after `age` light days, for `kind` with the grass's morning cover `cover`.
fn strength(kind: Kind, age: f32, cover: f32) -> f32 {
    let fade = |life: f32| (1.0 - age / life).clamp(0.0, 1.0);
    match kind {
        Kind::Sand => fade(SAND_DAYS),
        Kind::Wheel => fade(WHEEL_DAYS),
        Kind::Dew => (cover * 1.4).min(1.0) * fade(0.25),
    }
}

impl App {
    /// The grass's morning cover now: the dew, the frost or the snow, whichever lies thickest (0..1).
    fn fx_track_cover(&self) -> f32 {
        // SG_FX_TRACKS_COVER=<0..1> (for stills: a fast-forward draws no frames, so the morning's cover is not worked out)
        if let Some(c) = std::env::var("SG_FX_TRACKS_COVER").ok().and_then(|v| v.parse::<f32>().ok()) {
            return c.clamp(0.0, 1.0);
        }
        let a = &self.fx.atmos;
        a.season.dew.max(a.season.frost.min(1.0)).max(a.snow.min(1.0))
    }

    /// The course's ground kind (sg_core::course::t) under a world point.
    fn fx_track_ground(&self, x: f32, z: f32) -> u8 {
        let (x0, z0) = self.units_to_world(0, 0);
        let k = sg_core::staff::UNIT as f32 / sg_core::terrain::TILE_SIZE;
        self.course.tile_type(((x - x0) * k) as i32, ((z - z0) * k) as i32)
    }

    /// After each simulation tick (Footprints and tracks on): notes the golfers' new footprints and the buggies' wheel
    /// lines. Reads the simulation only.
    pub(crate) fn fx_tracks_tick(&mut self) {
        if !crate::fx::settings().tracks {
            return;
        }
        let tick = self.game_tick;
        let cover = self.fx_track_cover();
        let n = self.club.g.len().min(sg_core::golfer::SLOTS);
        let mut new = Vec::new();
        {
            let st = &mut self.fx.tracks;
            st.last.resize(n, None);
        }
        for i in 0..n {
            let gl = &self.club.g[i];
            let on = gl.hole > 0 && gl.hole < 19 && gl.x > 0;
            if !on {
                self.fx.tracks.last[i] = None;
                continue;
            }
            let (x, z) = self.units_to_world(gl.x, gl.y);
            // SG_FX_TRACKS_CART=1 (for stills) puts every golfer in a buggy
            let cart = gl.flags & flag::CART != 0 || std::env::var_os("SG_FX_TRACKS_CART").is_some();
            let Some((p, foot, was_cart)) = self.fx.tracks.last[i] else {
                self.fx.tracks.last[i] = Some(([x, z], false, cart));
                continue;
            };
            let (dx, dz) = (x - p[0], z - p[1]);
            let d = dx.hypot(dz);
            // a jump (a drop after a penalty, a new hole's tee) leaves nothing between
            if d > 3.0 * sg_core::terrain::TILE_SIZE || cart != was_cart {
                self.fx.tracks.last[i] = Some(([x, z], foot, cart));
                continue;
            }
            let step = if cart { WHEEL_STEP } else { STRIDE };
            if d < step {
                continue;
            }
            let dir = [dx / d, dz / d];
            let (tx, ty) = self.terrain.tile_of(x, z);
            let path = self.terrain.path_at(tx, ty) != 0;
            let ty_here = self.course.tile_type(gl.x, gl.y);
            if cart {
                // on the grass only (the paths and the greens keep none)
                if !path && matches!(ty_here, 0 | 2..=5) {
                    new.push(Mark { kind: Kind::Wheel, x, z, from: p, dir, born: tick });
                }
                self.fx.tracks.last[i] = Some(([x, z], foot, cart));
            } else {
                // a print each stride along the way walked, left and right in turn
                let steps = (d / STRIDE).floor() as i32;
                let mut f = foot;
                for s in 1..=steps {
                    let t = s as f32 * STRIDE / d;
                    let (mx, mz) = (p[0] + dx * t, p[1] + dz * t);
                    let side = if f { 0.35 * PX } else { -0.35 * PX };
                    let (fx, fz) = (mx - dir[1] * side, mz + dir[0] * side);
                    let ty = self.fx_track_ground(fx, fz);
                    let (ttx, tty) = self.terrain.tile_of(fx, fz);
                    if self.terrain.path_at(ttx, tty) == 0 {
                        if let Some(kind) = ground_for(ty, cover) {
                            new.push(Mark { kind, x: fx, z: fz, from: [fx, fz], dir, born: tick });
                        }
                    }
                    f = !f;
                }
                let t = steps as f32 * STRIDE / d;
                self.fx.tracks.last[i] = Some(([p[0] + dx * t, p[1] + dz * t], f, cart));
            }
        }
        let st = &mut self.fx.tracks;
        st.marks.extend(new);
        let day = crate::fx_light::day_ticks().max(1) as f32;
        st.marks.retain(|m| (tick.wrapping_sub(m.born) as f32 / day) < SAND_DAYS.max(WHEEL_DAYS).max(0.25));
        while st.marks.len() > MAX_MARKS {
            st.marks.pop_front();
        }
        if std::env::var_os("SG_FX_LOG").is_some() && tick % 50 == 0 {
            let count = |k: Kind| st.marks.iter().filter(|m| m.kind == k).count();
            println!("fx: tracks sand {} dew {} wheel {} (cover {cover:.2})", count(Kind::Sand), count(Kind::Dew), count(Kind::Wheel));
        }
    }

    /// The marks on the ground, under the sprites and their shadows: prints as small dark ovals (in the dew a little
    /// greener, the dew knocked off), wheel lines as two thin faint strips.
    pub(crate) fn fx_tracks_draw(&mut self, g: &mut Gfx, u: &Uniforms) {
        if !crate::fx::settings().tracks || self.fx.tracks.marks.is_empty() {
            return;
        }
        let cover = self.fx_track_cover();
        let day = crate::fx_light::day_ticks().max(1) as f32;
        let now = self.game_tick;
        let dot = crate::fx::gpu(g).dot;
        let white = g.white;
        let mut prints: Vec<Vert> = Vec::new();
        let mut wheels: Vec<Vert> = Vec::new();
        let snow = self.fx.atmos.snow;
        for m in &self.fx.tracks.marks {
            let age = now.wrapping_sub(m.born) as f32 / day;
            let k = strength(m.kind, age, cover);
            if k <= 0.01 {
                continue;
            }
            let y = |x: f32, z: f32| self.terrain.height_at(x, z) + 0.4;
            let (ax, az) = (m.dir[0], m.dir[1]);
            let (sx, sz) = (-az, ax);
            match m.kind {
                Kind::Sand | Kind::Dew => {
                    let (len, wid) = (1.2 * PX, 0.75 * PX);
                    let c = match m.kind {
                        Kind::Sand => [0.30, 0.22, 0.10, 0.6 * k],
                        _ if snow > 0.3 => [0.30, 0.36, 0.44, 0.55 * k],
                        _ => [0.03, 0.14, 0.03, 0.5 * k],
                    };
                    let p = |a: f32, s: f32, tu: f32, tv: f32| {
                        let (x, z) = (m.x + ax * a * len + sx * s * wid, m.z + az * a * len + sz * s * wid);
                        Vert::new(x, y(m.x, m.z), z, tu, tv).col(c)
                    };
                    let (q0, q1, q2, q3) = (p(-1.0, -1.0, 0.0, 0.0), p(1.0, -1.0, 1.0, 0.0), p(1.0, 1.0, 1.0, 1.0), p(-1.0, 1.0, 0.0, 1.0));
                    prints.extend_from_slice(&[q0, q1, q2, q0, q2, q3]);
                }
                Kind::Wheel => {
                    // very faint: the grass pressed a little darker
                    let c = [0.04, 0.10, 0.03, (0.13 + 0.12 * cover) * k];
                    let half = 0.28 * PX;
                    for side in [-GAUGE, GAUGE] {
                        let (bx, bz) = (m.from[0] + sx * side, m.from[1] + sz * side);
                        let (ex, ez) = (m.x + sx * side, m.z + sz * side);
                        let v = |x: f32, z: f32, s: f32| Vert::new(x + sx * s, y(x, z), z + sz * s, 0.5, 0.5).col(c);
                        let (a0, a1, b0, b1) = (v(bx, bz, -half), v(bx, bz, half), v(ex, ez, -half), v(ex, ez, half));
                        wheels.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
                    }
                }
            }
        }
        g.tris(Mode::Flat, Some(dot), u, &prints);
        g.tris(Mode::Flat, Some(white), u, &wheels);
        g.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_go_on_sand_and_on_covered_grass() {
        assert_eq!(ground_for(7, 0.0), Some(Kind::Sand));
        assert_eq!(ground_for(9, 0.0), Some(Kind::Sand));
        assert_eq!(ground_for(2, 0.0), None);
        assert_eq!(ground_for(2, 0.5), Some(Kind::Dew));
        // never on the greens or the water
        assert_eq!(ground_for(1, 1.0), None);
        assert_eq!(ground_for(17, 1.0), None);
    }

    #[test]
    fn marks_fade() {
        assert!((strength(Kind::Sand, 0.0, 0.0) - 1.0).abs() < 1e-5);
        assert!(strength(Kind::Sand, SAND_DAYS * 0.5, 0.0) > 0.4);
        assert_eq!(strength(Kind::Sand, SAND_DAYS, 0.0), 0.0);
        assert_eq!(strength(Kind::Wheel, WHEEL_DAYS + 0.01, 0.0), 0.0);
        // dew prints go with the dew
        assert_eq!(strength(Kind::Dew, 0.0, 0.0), 0.0);
        assert!(strength(Kind::Dew, 0.0, 0.8) > 0.9);
    }
}
