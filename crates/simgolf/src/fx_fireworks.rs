//! Enhanced graphics' fireworks (docs/ENHANCED.md, "Fireworks"; the port's own, off by default): the club's big moments
//! celebrated over the course. A hole-in-one sends a few rockets up over that green and showers it with confetti; the end
//! of a tournament lights up the sky over the last green, for longer and in more colours when the player's pro won; the
//! end of the club's year sets off a display over the clubhouse. On the real 31 December and 1 January (today.rs) a course
//! opens with a short display over its clubhouse and a "Happy New Year!".
//!
//! Only the look: nothing in the simulation knows about them. Everything is drawn here (glowing dots and small coloured
//! paper pieces), placed in the world and projected like the fireflies (fx_night.rs), so a show stays over its green as
//! the camera moves. Colours, paths and timings come from render-side hashes of the show, never from the game's random
//! generator.
use crate::app::App;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use sg_core::terrain::TILE_SIZE;
use std::f32::consts::TAU;

/// What a show is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// A hole-in-one: a few rockets and confetti on the green.
    Ace,
    /// A tournament's end (`won`: the player's pro won it).
    Tournament { won: bool },
    /// The end of the club's year.
    YearEnd,
    /// The real New Year, as a course is opened.
    NewYear,
}

/// A show going on: where (world x, z), when it began (the effects' clock), its moment and its own hash.
#[derive(Clone, Copy, Debug)]
pub struct Show {
    x: f32,
    z: f32,
    start: f32,
    moment: Moment,
    seed: u32,
}

/// The shows going on.
#[derive(Default)]
pub struct FireworksState {
    shows: Vec<Show>,
    count: u32,
    /// A course was just opened at New Year: its show starts with the first frame drawn.
    new_year: bool,
    /// That show waited for a message (a new course's welcome) to go first.
    waited: bool,
    /// The test hook's show was started (SG_FX_FIREWORKS).
    hooked: bool,
}

/// Seconds a rocket climbs, and a burst lasts.
const CLIMB: f32 = 1.15;
const BURST: f32 = 2.1;

/// The colours of the bursts: red, gold, green, blue, violet, white, orange, pink.
const COLOURS: [[f32; 3]; 8] = [
    [1.0, 0.30, 0.25],
    [1.0, 0.82, 0.32],
    [0.40, 1.0, 0.45],
    [0.40, 0.65, 1.0],
    [0.78, 0.45, 1.0],
    [1.0, 0.98, 0.92],
    [1.0, 0.58, 0.20],
    [1.0, 0.50, 0.80],
];

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn hash(w: &[u32]) -> u32 {
    crate::fx_light::hash_of(w)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How many rockets a moment sends up, and the seconds between them.
pub fn rockets(m: Moment) -> (u32, f32) {
    match m {
        Moment::Ace => (5, 0.7),
        Moment::Tournament { won: false } => (10, 0.8),
        Moment::Tournament { won: true } => (24, 0.55),
        Moment::YearEnd => (16, 0.65),
        Moment::NewYear => (22, 0.38),
    }
}

/// How large a moment's bursts are, against the others': the New Year's are the only ones a player opens a course to.
fn size(m: Moment) -> f32 {
    if m == Moment::NewYear {
        1.5
    } else {
        1.0
    }
}

/// How long a show lasts (seconds), from its first rocket to its last spark (and its confetti).
pub fn length(m: Moment) -> f32 {
    let (n, gap) = rockets(m);
    let spread = 0.35 * gap;
    let sky = (n.saturating_sub(1)) as f32 * gap + spread + CLIMB + BURST;
    if m == Moment::Ace {
        sky.max(CONFETTI)
    } else {
        sky
    }
}

/// How long the confetti of a hole-in-one falls.
const CONFETTI: f32 = 6.0;

/// A burst's spark `j` of rocket `i`: its direction (a unit vector, y up) and its speed share.
fn spark(seed: u32, i: u32, j: u32) -> ([f32; 3], f32) {
    let r = |k: u32| unit(hash(&[seed, i, j, k]));
    let y = 2.0 * r(0) - 1.0;
    let a = r(1) * TAU;
    let s = (1.0 - y * y).max(0.0).sqrt();
    ([s * a.cos(), y, s * a.sin()], 0.85 + 0.15 * r(2))
}

impl App {
    /// Starts a show for `moment` over tile (a, b), if the effects and the fireworks are on.
    pub(crate) fn fx_fireworks_at(&mut self, a: i32, b: i32, moment: Moment) {
        let s = crate::fx::settings();
        if !s.enabled || !s.fireworks {
            return;
        }
        let (x, z) = self.terrain.tile_centre(a, b);
        let base = self.fx_seed();
        let f = &mut self.fx.fireworks;
        f.count += 1;
        let seed = hash(&[base, f.count, 0x6669_7265]);
        f.shows.push(Show { x, z, start: self.fx.time, moment, seed });
        // a busy day's shows overlap; more than a few at once would only be noise
        if f.shows.len() > 4 {
            f.shows.remove(0);
        }
    }

    /// A hole-in-one on hole `hole` (its number): a show over its pin.
    pub(crate) fn fx_fireworks_ace(&mut self, hole: i32) {
        if let Some(h) = self.club.holes.get(hole as usize).filter(|h| h.par > 0) {
            let (a, b) = h.pin;
            self.fx_fireworks_at(a, b, Moment::Ace);
        }
    }

    /// A tournament's end: a show over the last hole's green (the clubhouse when there is none).
    pub(crate) fn fx_fireworks_tournament(&mut self, won: bool) {
        let pin = self.hole_numbers.iter().rev().find_map(|&n| self.club.holes.get(n as usize).filter(|h| h.par > 0).map(|h| h.pin));
        match pin {
            Some((a, b)) => self.fx_fireworks_at(a, b, Moment::Tournament { won }),
            None => self.fx_fireworks_clubhouse(Moment::Tournament { won }),
        }
    }

    /// A show over the clubhouse (the year's end).
    pub(crate) fn fx_fireworks_clubhouse(&mut self, moment: Moment) {
        let at = self.land.as_ref().and_then(|l| {
            let o = l.objects.iter().find(|o| o.kind == sg_core::land::K_CLUBHOUSE)?;
            let s = l.footprint_size(o);
            Some((o.a + s / 2, o.b + s / 2))
        });
        if let Some((a, b)) = at {
            self.fx_fireworks_at(a, b, moment);
        }
    }

    /// A course was opened, a new one or a saved one: the last one's shows are over, and at New Year this one's is due.
    pub(crate) fn fx_fireworks_opened(&mut self) {
        let s = crate::fx::settings();
        let due = s.enabled && s.fireworks && crate::today::month_day().is_some_and(crate::today::new_year);
        let f = &mut self.fx.fireworks;
        f.shows.clear();
        f.new_year = due;
        f.waited = false;
    }

    /// No New Year show for the course just opened (the quick save loaded again, in the middle of play).
    pub(crate) fn fx_fireworks_not_due(&mut self) {
        self.fx.fireworks.new_year = false;
    }

    /// The New Year show, when one is due: over the clubhouse, the camera brought to it when it is out of sight (a loaded
    /// game keeps no camera of its own). It waits for a message to go, as a new course's welcome would cover the bursts, and
    /// then leaves the camera where the player has it. Not in the course editor, nor in a replay.
    fn fx_fireworks_new_year(&mut self) {
        // (the welcome comes at game tick 0x20)
        if self.fx.fireworks.new_year && (self.ticker.showing || self.game_tick <= 0x20) {
            self.fx.fireworks.waited = true;
            return;
        }
        if !std::mem::take(&mut self.fx.fireworks.new_year) || self.editor.is_some() || self.rec.replay.is_some() {
            return;
        }
        self.fx_fireworks_clubhouse(Moment::NewYear);
        if self.fx.fireworks.waited {
            return;
        }
        let Some(&Show { x, z, .. }) = self.fx.fireworks.shows.last() else { return };
        let (px, py) = self.fx_fireworks_screen([x, self.terrain.height_at(x, z), z]);
        let (px, py) = (px / self.draw_w, py / self.draw_h);
        // room above it for the bursts
        if !(0.2..0.8).contains(&px) || !(0.4..0.85).contains(&py) {
            self.cam_x = x;
            self.cam_z = z;
        }
    }

    /// Where a point of the course is on the screen (pixels from the top left).
    fn fx_fireworks_screen(&self, [x, y, z]: [f32; 3]) -> (f32, f32) {
        let m = self.mv;
        let upp = self.upp.max(1e-6);
        let ex = m[0] * x + m[4] * y + m[8] * z + m[12];
        let ey = m[1] * x + m[5] * y + m[9] * z + m[13];
        (ex / upp + self.draw_w * 0.5, self.draw_h * 0.5 - ey / upp)
    }

    /// "Happy New Year!" under the clubhouse and its bursts while the New Year show goes on (render.rs `draw_hud`), fading in and out.
    pub(crate) fn draw_new_year(&self, g: &mut Gfx, s: &crate::ui::Screen) {
        let now = self.fx.time;
        let Some(show) = self.fx.fireworks.shows.iter().find(|s| s.moment == Moment::NewYear) else { return };
        let (t, end) = (now - show.start, length(Moment::NewYear));
        let a = smoothstep(0.6, 1.6, t) * (1.0 - smoothstep(end - 1.5, end, t));
        if a <= 0.0 {
            return;
        }
        let f = crate::ui::Fnt { face: crate::ui::Face::Klepto, px: 44.0 };
        let text = sg_core::lang::tr("STR_HAPPY_NEW_YEAR");
        s.put_centered_fit(g, f, 402.0, 383.0, 760.0, text, [0.05, 0.05, 0.2, 0.7 * a]);
        s.put_centered_fit(g, f, 400.0, 380.0, 760.0, text, [1.0, 0.9, 0.5, a]);
    }

    /// Whether a show is going on (fx_light.rs `fx_overlay` draws only then).
    pub(crate) fn fx_fireworks_on(&mut self) -> bool {
        self.fx_fireworks_hook();
        self.fx_fireworks_new_year();
        let now = self.fx.time;
        self.fx.fireworks.shows.retain(|s| now - s.start < length(s.moment));
        !self.fx.fireworks.shows.is_empty()
    }

    /// The test hook: SG_FX_FIREWORKS=ace|tournament|win|year|newyear starts that show once, SG_FX_FIREWORKS_AT=seconds into it
    /// (for a still), over the first hole's pin (the clubhouse for the year's end and the New Year).
    fn fx_fireworks_hook(&mut self) {
        if self.fx.fireworks.hooked {
            return;
        }
        let Ok(kind) = std::env::var("SG_FX_FIREWORKS") else { return };
        self.fx.fireworks.hooked = true;
        let into = std::env::var("SG_FX_FIREWORKS_AT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let n = self.fx.fireworks.shows.len();
        match kind.as_str() {
            "ace" => {
                let first = self.hole_numbers.first().copied().unwrap_or(1);
                self.fx_fireworks_ace(first);
            }
            "tournament" => self.fx_fireworks_tournament(false),
            "win" => self.fx_fireworks_tournament(true),
            "newyear" => self.fx_fireworks_clubhouse(Moment::NewYear),
            _ => self.fx_fireworks_clubhouse(Moment::YearEnd),
        }
        if let Some(s) = self.fx.fireworks.shows.get_mut(n) {
            s.start -= into;
            // the camera on the show, a little below it so the bursts are in the picture
            let (x, z) = (s.x, s.z);
            self.cam_x = x;
            self.cam_z = z;
        }
    }

    /// The shows, over the course (fx_light.rs `fx_overlay`): rockets climbing with a sparkling trail, their bursts
    /// spreading, falling and fading, and a hole-in-one's confetti fluttering down onto the green.
    pub(crate) fn fx_fireworks_draw(&mut self, g: &mut Gfx) {
        let shows = self.fx.fireworks.shows.clone();
        if shows.is_empty() {
            return;
        }
        let (w, h) = (self.draw_w, self.draw_h);
        let vscale = crate::ui::view_scale(w, h);
        let now = self.fx.time;
        let (sx, sy) = (2.0 / w, 2.0 / h);
        // a world length in pixels (the zoom)
        let px_per = 1.0 / self.upp.max(1e-6);
        let mut glow: Vec<Vert> = Vec::new();
        let mut paper: Vec<Vert> = Vec::new();
        let blob = |v: &mut Vec<Vert>, x: f32, y: f32, r: f32, c: [f32; 4]| {
            let p = |dx: f32, dy: f32, tu: f32, tv: f32| Vert::new((x + dx) * sx - 1.0, 1.0 - (y + dy) * sy, 0.0, tu, tv).col(c);
            v.extend_from_slice(&[
                p(-r, -r, 0.0, 0.0),
                p(r, -r, 1.0, 0.0),
                p(r, r, 1.0, 1.0),
                p(-r, -r, 0.0, 0.0),
                p(r, r, 1.0, 1.0),
                p(-r, r, 0.0, 1.0),
            ]);
        };
        // the sparks' size: a little larger zoomed in, never under a pixel and a half
        let dot_px = (0.055 * TILE_SIZE * px_per).clamp(1.5 * vscale, 4.5 * vscale);
        for s in &shows {
            let t = now - s.start;
            let ground = self.terrain.height_at(s.x, s.z);
            let (n, gap) = rockets(s.moment);
            let big = size(s.moment);
            let dot_px = dot_px * big;
            for i in 0..n {
                let r = |k: u32| unit(hash(&[s.seed, i, k]));
                let launch = i as f32 * gap + 0.35 * gap * r(0);
                let lt = t - launch;
                if lt < 0.0 || lt > CLIMB + BURST {
                    continue;
                }
                // where it bursts: up to two tiles off the show's spot, three to five tiles up
                let (ox, oz) = ((r(1) - 0.5) * 3.0 * big * TILE_SIZE, (r(2) - 0.5) * 3.0 * big * TILE_SIZE);
                let top = ground + (3.0 + 2.0 * r(3)) * TILE_SIZE;
                let col = COLOURS[(r(4) * COLOURS.len() as f32) as usize % COLOURS.len()];
                // now and then a second colour mixed in
                let col2 = if r(5) < 0.4 { COLOURS[(r(6) * COLOURS.len() as f32) as usize % COLOURS.len()] } else { col };
                let (bx, bz) = (s.x + ox, s.z + oz);
                if lt < CLIMB {
                    // climbing, slowing near the top, with a short trail of sparks
                    let e = lt / CLIMB;
                    let y = ground + (top - ground) * (1.0 - (1.0 - e) * (1.0 - e));
                    let (px, py) = self.fx_fireworks_screen([bx, y, bz]);
                    blob(&mut glow, px, py, dot_px * 2.6, [1.0, 0.85, 0.55, 0.30]);
                    blob(&mut glow, px, py, dot_px, [1.0, 0.95, 0.80, 0.95]);
                    for k in 1..6 {
                        let e2 = (lt - k as f32 * 0.05).max(0.0) / CLIMB;
                        let y2 = ground + (top - ground) * (1.0 - (1.0 - e2) * (1.0 - e2));
                        let jitter = (r(10 + k) - 0.5) * 0.12 * TILE_SIZE;
                        let (qx, qy) = self.fx_fireworks_screen([bx + jitter, y2, bz]);
                        blob(&mut glow, qx, qy, dot_px * 0.7, [1.0, 0.75, 0.40, 0.5 * (1.0 - k as f32 / 6.0)]);
                    }
                    continue;
                }
                // the burst: sparks thrown out, slowing, falling and fading, each with two fading dots behind it
                let bt = lt - CLIMB;
                let fade = 1.0 - smoothstep(0.45 * BURST, BURST, bt);
                let flash = 1.0 - smoothstep(0.0, 0.25, bt);
                let (fx, fy) = self.fx_fireworks_screen([bx, top, bz]);
                if flash > 0.0 {
                    blob(&mut glow, fx, fy, 5.0 * TILE_SIZE * px_per * 0.35, [col[0], col[1], col[2], 0.25 * flash]);
                }
                let sparks = 36 + (r(7) * 24.0) as u32;
                let reach = (1.2 + 0.9 * r(8)) * big * TILE_SIZE;
                let at = |tt: f32, d: [f32; 3], sp: f32| -> [f32; 3] {
                    // thrown out fast and slowed by the air, falling more and more
                    let out = reach * sp * (1.0 - (-3.0 * tt).exp());
                    let fall = 0.6 * TILE_SIZE * tt * tt;
                    [bx + d[0] * out, top + d[1] * out - fall, bz + d[2] * out]
                };
                for j in 0..sparks {
                    let (d, sp) = spark(s.seed, i, j);
                    let c = if j % 3 == 0 { col2 } else { col };
                    let twinkle = if bt > 0.8 { 0.6 + 0.4 * ((now * 23.0 + j as f32 * 1.7).sin() * 0.5 + 0.5) } else { 1.0 };
                    for (k, lag) in [0.0f32, 0.07, 0.14].iter().enumerate() {
                        let tt = (bt - lag).max(0.0);
                        let p = at(tt, d, sp);
                        let (px, py) = self.fx_fireworks_screen([p[0], p[1], p[2]]);
                        if px < -40.0 || py < -40.0 || px > w + 40.0 || py > h + 40.0 {
                            continue;
                        }
                        let al = fade * twinkle * [1.0, 0.45, 0.2][k];
                        if k == 0 {
                            blob(&mut glow, px, py, dot_px * 2.2, [c[0], c[1], c[2], 0.22 * al]);
                        }
                        let hot = [c[0] * 0.6 + 0.4, c[1] * 0.6 + 0.4, c[2] * 0.6 + 0.4];
                        blob(&mut glow, px, py, dot_px * [1.0, 0.8, 0.6][k], [hot[0], hot[1], hot[2], al]);
                    }
                }
            }
            if s.moment == Moment::Ace {
                // confetti: small paper pieces thrown up over the green, then fluttering down onto it
                let pieces = 150u32;
                for j in 0..pieces {
                    let r = |k: u32| unit(hash(&[s.seed, 0xc0f, j, k]));
                    let born = 0.4 * r(0);
                    let ct = t - born;
                    let life = CONFETTI - born - 0.6 * r(1);
                    if ct < 0.0 || ct > life {
                        continue;
                    }
                    let a = r(2) * TAU;
                    let spread = (0.3 + 1.6 * r(3).sqrt()) * TILE_SIZE;
                    // up for half a second, then down slowly to the ground, swinging side to side
                    let up = (1.4 + 0.8 * r(4)) * TILE_SIZE;
                    let rise = (ct / 0.5).min(1.0);
                    let peak = ground + up * (1.0 - (1.0 - rise) * (1.0 - rise));
                    let y =
                        if ct < 0.5 { peak } else { (peak - (ct - 0.5) * (0.32 + 0.18 * r(5)) * TILE_SIZE).max(ground + 0.05 * TILE_SIZE) };
                    let out = spread * (ct / 0.8).min(1.0);
                    let sway = (ct * (2.0 + 2.0 * r(6)) + r(7) * TAU).sin() * 0.25 * TILE_SIZE;
                    let (px, py) = self.fx_fireworks_screen([s.x + a.cos() * out + sway, y, s.z + a.sin() * out]);
                    let landed = y <= ground + 0.06 * TILE_SIZE;
                    let al = 1.0 - smoothstep(life - 0.8, life, ct);
                    let c = COLOURS[(r(8) * COLOURS.len() as f32) as usize % COLOURS.len()];
                    // a piece turning over: its width swings, its colour darkens on its back
                    let spin = if landed { 0.8 } else { (ct * (5.0 + 6.0 * r(9)) + r(10) * TAU).cos() };
                    let back = if spin < 0.0 { 0.7 } else { 1.0 };
                    let (hw, hh) =
                        ((0.05 * TILE_SIZE * px_per).clamp(1.0, 3.0) * spin.abs().max(0.15), (0.03 * TILE_SIZE * px_per).clamp(0.8, 1.8));
                    let col = [c[0] * back, c[1] * back, c[2] * back, al];
                    let q = |dx: f32, dy: f32| Vert::new((px + dx) * sx - 1.0, 1.0 - (py + dy) * sy, 0.0, 0.0, 0.0).col(col);
                    let (p0, p1, p2, p3) = (q(-hw, -hh), q(hw, -hh), q(hw, hh), q(-hw, hh));
                    paper.extend_from_slice(&[p0, p1, p2, p0, p2, p3]);
                }
            }
        }
        let u = Uniforms::flat(&Mat4::identity(), &Mat4::identity());
        if !paper.is_empty() {
            g.tris(Mode::Flat, None, &u, &paper);
        }
        if !glow.is_empty() {
            let dot = crate::fx::gpu(g).dot;
            g.tris(Mode::Flat, Some(dot), &u, &glow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_win_is_the_biggest_show() {
        let n = |m| rockets(m).0;
        assert!(n(Moment::Tournament { won: true }) > n(Moment::YearEnd));
        assert!(n(Moment::YearEnd) > n(Moment::Tournament { won: false }));
        assert!(n(Moment::Tournament { won: false }) > n(Moment::Ace));
        // every show ends, within half a minute
        for m in [Moment::Ace, Moment::Tournament { won: false }, Moment::Tournament { won: true }, Moment::YearEnd, Moment::NewYear] {
            assert!(length(m) > 3.0 && length(m) < 30.0, "{m:?}");
        }
        assert!(length(Moment::Ace) >= CONFETTI);
    }

    #[test]
    fn sparks_fly_every_way() {
        let (mut up, mut down) = (0, 0);
        for j in 0..200 {
            let (d, sp) = spark(42, 1, j);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-3 && (0.85..=1.0).contains(&sp));
            if d[1] > 0.0 {
                up += 1;
            } else {
                down += 1;
            }
        }
        assert!(up > 60 && down > 60);
    }
}
