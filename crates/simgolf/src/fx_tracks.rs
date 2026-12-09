//! Enhanced graphics buggy tracks (docs/ENHANCED.md, "Buggy tracks"; the port's own, off by default): the buggies leave
//! two faint wheel lines on the grass, a little darker while the morning's dew, frost or snow lies on it, fading over a
//! few hours of the game's day. Drawing only: the golfers' places are read from the simulation after each tick, as the
//! ball trails' are (fx_ball.rs), and nothing is written back.
use crate::app::App;
use crate::gfx::{Gfx, Mode, Uniforms, Vert};
use sg_core::golfer::flag;
use sg_core::sprites::SPRITE_UNITS_PER_PIXEL as PX;

/// The most marks kept; the oldest go first.
const MAX_MARKS: usize = 6000;
/// How far a buggy goes between two pieces of its wheel lines.
const WHEEL_STEP: f32 = 2.5 * PX;
/// Half the buggy's track, wheel to wheel.
const GAUGE: f32 = 1.4 * PX;
/// How long a wheel line lasts, in light days (the light's day, fx_light.rs `day_ticks`).
const WHEEL_DAYS: f32 = 0.12;

/// A piece of a buggy's two wheel lines.
#[derive(Clone, Copy, Debug)]
struct Mark {
    /// Where it ends and where the last piece was (world x, z).
    x: f32,
    z: f32,
    from: [f32; 2],
    /// Which way it points (world x, z, unit).
    dir: [f32; 2],
    /// The game tick it was made at.
    born: u32,
}

/// The marks and, per golfer, where the last one was made and whether they were in a buggy.
#[derive(Default)]
pub struct TrackState {
    marks: std::collections::VecDeque<Mark>,
    last: Vec<Option<([f32; 2], bool)>>,
}

/// How strong a wheel line still is (0 gone .. 1 new) after `age` light days.
fn strength(age: f32) -> f32 {
    (1.0 - age / WHEEL_DAYS).clamp(0.0, 1.0)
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

    /// After each simulation tick (Buggy tracks on): notes the buggies' new wheel lines. Reads the simulation only.
    pub(crate) fn fx_tracks_tick(&mut self) {
        if !crate::fx::settings().tracks {
            return;
        }
        let tick = self.game_tick;
        let n = self.club.g.len().min(sg_core::golfer::SLOTS);
        let mut new = Vec::new();
        self.fx.tracks.last.resize(n, None);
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
            let Some((p, was_cart)) = self.fx.tracks.last[i] else {
                self.fx.tracks.last[i] = Some(([x, z], cart));
                continue;
            };
            let (dx, dz) = (x - p[0], z - p[1]);
            let d = dx.hypot(dz);
            // a jump (a drop after a penalty, a new hole's tee) leaves nothing between
            if d > 3.0 * sg_core::terrain::TILE_SIZE || cart != was_cart || !cart {
                self.fx.tracks.last[i] = Some(([x, z], cart));
                continue;
            }
            if d < WHEEL_STEP {
                continue;
            }
            let (tx, ty) = self.terrain.tile_of(x, z);
            let path = self.terrain.path_at(tx, ty) != 0;
            // on the grass only (the paths and the greens keep none)
            if !path && matches!(self.course.tile_type(gl.x, gl.y), 0 | 2..=5) {
                new.push(Mark { x, z, from: p, dir: [dx / d, dz / d], born: tick });
            }
            self.fx.tracks.last[i] = Some(([x, z], cart));
        }
        let st = &mut self.fx.tracks;
        st.marks.extend(new);
        let day = crate::fx_light::day_ticks().max(1) as f32;
        st.marks.retain(|m| (tick.wrapping_sub(m.born) as f32 / day) < WHEEL_DAYS);
        while st.marks.len() > MAX_MARKS {
            st.marks.pop_front();
        }
        if std::env::var_os("SG_FX_LOG").is_some() && tick % 50 == 0 {
            println!("fx: tracks wheel {}", st.marks.len());
        }
    }

    /// The wheel lines on the ground, under the sprites and their shadows: two thin faint strips.
    pub(crate) fn fx_tracks_draw(&mut self, g: &mut Gfx, u: &Uniforms) {
        if !crate::fx::settings().tracks || self.fx.tracks.marks.is_empty() {
            return;
        }
        let cover = self.fx_track_cover();
        let day = crate::fx_light::day_ticks().max(1) as f32;
        let now = self.game_tick;
        let white = g.white;
        let mut wheels: Vec<Vert> = Vec::new();
        for m in &self.fx.tracks.marks {
            let k = strength(now.wrapping_sub(m.born) as f32 / day);
            if k <= 0.01 {
                continue;
            }
            let y = |x: f32, z: f32| self.terrain.height_at(x, z) + 0.4;
            let (sx, sz) = (-m.dir[1], m.dir[0]);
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
        g.tris(Mode::Flat, Some(white), u, &wheels);
        g.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_lines_fade() {
        assert!((strength(0.0) - 1.0).abs() < 1e-5);
        assert!(strength(WHEEL_DAYS * 0.5) > 0.4);
        assert_eq!(strength(WHEEL_DAYS + 0.01), 0.0);
    }
}
