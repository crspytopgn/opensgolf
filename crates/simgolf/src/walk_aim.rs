//! Playing the pro's round in the walk camera (walk.rs): when the player's own pro waits for his shot, the walk camera
//! stands behind him looking down the hole, the pointer aims at the ground under it and a click takes the shot, as a
//! click on the course does in the overhead view.
//!
//! Nothing here decides where the ball goes. The pointer's ground point becomes the same tile or corner the overhead view's
//! pointer would give (app.rs `aim_pointer`), the click is the same Swing (`aim_click`) and the shot shapes are the same
//! actions, so the planner rolls the shot from the pro's skills exactly as it does in the overhead view, and the walk shows
//! the same things the overhead view shows while aiming: the aim line bending with the shot's shape, the aimed tile, and
//! the panel's attitude, club, distance, lie and skills. It only draws them in the round: the aim line as an arc in the air
//! with its shadow on the ground, and the camera can go up over the hole (V, the Up and Down keys, or a drag up and down)
//! so a far target can be picked as easily as from overhead.
//!
//! Keys while the pro aims in the walk: the shot shape keys (S F D H L unless the player moved them) as in the overhead
//! view, Space takes the shot at the tile aimed at, Q E or Left Right turn the view round the pro, Up Down or V raise and
//! lower it; Esc or a walk key leaves the view behind the pro to walk freely (a click still aims and takes the shot), and V
//! goes back to it.
//!
//! Test hooks for stills: `SG_WALK_AIMING=1` makes a scripted still wait until the pro aims (the game run on fast),
//! `SG_WALK_POINTER=X,Y` puts the pointer there (drawable pixels) and `SG_WALK_AIM_HIGH=H` raises the view (0..1).
use crate::app::App;
use crate::gfx::{Gfx, Mat4};
use crate::ui::{rgba, Screen as Ui, F_ARIAL10};
use crate::walk::{heading, Cam, EYE, METRE, PM};
use crate::Stage;
use miniquad::KeyCode;
use sg_core::terrain::{Terrain, TILE_SIZE};

/// How far (drawable pixels, before the dpi scale) the pointer may move between press and release for it to be a click.
const CLICK_SLOP: f32 = 6.0;
/// How fast Q E and the arrows turn the view round the pro (degrees a second).
const ORBIT: f32 = 75.0;
/// The view's height steps (Up, Down) and how fast it eases there.
const HIGH_STEP: f32 = 0.25;
const HIGH_RATE: f32 = 3.0;

/// The walk's state for the pro's shots.
#[derive(Default)]
pub(crate) struct Aiming {
    /// The pro was waiting for his shot at the last frame.
    pub was: bool,
    /// The view behind the pro is on (else the player walks freely while he waits).
    pub view: bool,
    /// The view's heading (degrees, as Cam::yaw), set down the hole when each shot comes up.
    pub yaw: f32,
    /// The view's height, 0 over the pro's shoulder up to 1 high over the hole, and the height it eases to (kept from one
    /// shot to the next).
    pub high: f32,
    pub high_to: f32,
    /// Turning round the pro with Q E or the arrows: left, right.
    pub turn: [bool; 2],
    /// A left press on the view: where (drawable pixels) and how far the pointer has moved since.
    pub press: Option<([f32; 2], f32)>,
    /// Where the last shot was aimed (world), which way the camera sets off after the ball.
    pub target: Option<(f32, f32)>,
    /// The aim line and the aimed tile on the screen this frame.
    pub marks: Option<Marks>,
}

/// A point of the aim on the screen: drawable pixels and its distance from the eye (None for a point behind the eye).
type Pt = Option<[f32; 3]>;

/// The aim on the screen.
pub(crate) struct Marks {
    /// The ball's flight and roll, and the flight's shadow on the ground.
    arc: Vec<Pt>,
    shadow: Vec<Pt>,
    /// The aimed tile's outline on the ground, and its centre.
    tile: Vec<Pt>,
    target: Pt,
    /// The pro's body on the screen: the marks are drawn over the view, so the parts farther off than him that his body
    /// covers are left out (they would show through him).
    cover: Option<Cover>,
}

/// A body's outline on the screen, in cells of COVER_CELL drawable pixels: each cell's nearest distance from the eye.
struct Cover {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    near: Vec<f32>,
}

const COVER_CELL: f32 = 2.0;

impl Cover {
    /// The triangles (corners on the screen with their distances) filled in.
    fn of(tris: &[Option<[f32; 3]>]) -> Option<Cover> {
        let pts = || tris.iter().flatten();
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in pts() {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        if lo[0] > hi[0] {
            return None;
        }
        let (x0, y0) = ((lo[0] / COVER_CELL).floor() as i32, (lo[1] / COVER_CELL).floor() as i32);
        let (w, h) = ((hi[0] / COVER_CELL).ceil() as i32 - x0 + 1, (hi[1] / COVER_CELL).ceil() as i32 - y0 + 1);
        if w <= 0 || h <= 0 || w * h > 4_000_000 {
            return None;
        }
        let mut c = Cover { x0, y0, w, h, near: vec![f32::MAX; (w * h) as usize] };
        for t in tris.chunks_exact(3) {
            let (Some(a), Some(b), Some(d)) = (t[0], t[1], t[2]) else { continue };
            let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let near = a[2].min(b[2]).min(d[2]);
            let cell = |v: f32, o: i32| (v / COVER_CELL).floor() as i32 - o;
            let (cx0, cx1) = (cell(a[0].min(b[0]).min(d[0]), x0).max(0), cell(a[0].max(b[0]).max(d[0]), x0).min(w - 1));
            let (cy0, cy1) = (cell(a[1].min(b[1]).min(d[1]), y0).max(0), cell(a[1].max(b[1]).max(d[1]), y0).min(h - 1));
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    let (px, py) = (((cx + x0) as f32 + 0.5) * COVER_CELL, ((cy + y0) as f32 + 0.5) * COVER_CELL);
                    let e = |p: [f32; 3], q: [f32; 3]| ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) * area.signum();
                    if e(a, b) >= 0.0 && e(b, d) >= 0.0 && e(d, a) >= 0.0 {
                        let i = (cy * w + cx) as usize;
                        c.near[i] = c.near[i].min(near);
                    }
                }
            }
        }
        Some(c)
    }

    /// Whether a point on the screen (with its distance) is behind the body.
    fn hides(&self, p: [f32; 3]) -> bool {
        let (cx, cy) = ((p[0] / COVER_CELL).floor() as i32 - self.x0, (p[1] / COVER_CELL).floor() as i32 - self.y0);
        cx >= 0 && cy >= 0 && cx < self.w && cy < self.h && p[2] > self.near[(cy * self.w + cx) as usize]
    }
}

impl Marks {
    /// Whether a point of the marks is hidden behind the pro.
    fn covered(&self, p: [f32; 3]) -> bool {
        self.cover.as_ref().is_some_and(|c| c.hides(p))
    }
}

/// The ground point under a pixel of the walk camera's view (world X, Z), or None for the sky or past the map: a ray from
/// the eye marched over the heightfield, its crossing bisected.
pub(crate) fn pick(t: &Terrain, eye: [f32; 3], cam: &Cam, fov: f32, size: (f32, f32), px: (f32, f32)) -> Option<(f32, f32)> {
    let (w, h) = (size.0.max(1.0), size.1.max(1.0));
    let f = cam.forward();
    let (_, [rx, rz]) = cam.axes();
    let r = [rx, 0.0, rz];
    let up = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    let ty = (fov.to_radians() * 0.5).tan();
    let tx = ty * w / h;
    let (nx, ny) = (px.0 / w * 2.0 - 1.0, 1.0 - px.1 / h * 2.0);
    let mut d = [0.0f32; 3];
    for k in 0..3 {
        d[k] = f[k] + r[k] * nx * tx + up[k] * ny * ty;
    }
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let d = d.map(|v| v / l);
    let (hw, hh) = (t.w as f32 * TILE_SIZE * 0.5, t.h as f32 * TILE_SIZE * 0.5);
    let above = |s: f32| {
        let (x, z) = (eye[0] + d[0] * s, eye[2] + d[2] * s);
        eye[1] + d[1] * s - t.height_at(x, z)
    };
    let reach = 2.0 * (hw * hw + hh * hh).sqrt();
    let (mut s0, mut s) = (0.0f32, 0.0f32);
    let mut hit = false;
    while s < reach {
        // finer steps near the eye, longer far off (a pixel covers more ground there)
        s += (s * 0.01).max(0.5 * METRE);
        if above(s) <= 0.0 {
            hit = true;
            break;
        }
        s0 = s;
    }
    if !hit {
        return None;
    }
    let (mut a, mut b) = (s0, s);
    for _ in 0..24 {
        let m = (a + b) * 0.5;
        if above(m) <= 0.0 {
            b = m;
        } else {
            a = m;
        }
    }
    let (x, z) = (eye[0] + d[0] * b, eye[2] + d[2] * b);
    (x.abs() < hw && z.abs() < hh).then_some((x, z))
}

/// How high the ball's arc is drawn over the ground at its top, per yard of the shot: the overhead view lifts its aim line
/// twice the distance for a plain shot, three times for the high shot and not at all for the low one (pro.rs `aim_lifts`).
fn arc_rise(opt: i32) -> f32 {
    let k = match opt {
        3 => 3.0,
        4 => 0.0,
        _ => 2.0,
    };
    k * 0.05 * 0.9144 * METRE
}

/// The shot buttons' places under the panel (the screen's virtual units): straight, fade, draw, high, low.
fn shot_buttons(s: &Ui) -> [(f32, f32, f32, f32); 5] {
    let (l, _, rt, bt) = s.extent();
    let (w, h, gap) = (96.0, 22.0, 4.0);
    let total = 5.0 * w + 4.0 * gap;
    let x0 = ((l + rt) - total) * 0.5;
    std::array::from_fn(|i| (x0 + i as f32 * (w + gap), bt - 52.0, w, h))
}

/// The key that picks shot shape `i` (render.rs SHOT_OPTS order), as the player set it.
fn shot_key(i: usize) -> String {
    const IDS: [&str; 5] = ["shot_straight", "shot_fade", "shot_draw", "shot_high", "shot_low"];
    crate::controls::key_label(IDS[i])
}

impl App {
    /// The aim line and tile on the walk camera's screen (`vp` its view and projection), while the pro aims.
    pub(crate) fn walk_aim_marks(&self, vp: &Mat4, pro: &[[f32; 3]]) -> Option<Marks> {
        let (Some(p), Some((line, lifts))) = (self.aim, self.aim_path()) else { return None };
        let (w, h) = (self.draw_w, self.draw_h);
        let project = |q: [f32; 3]| {
            let c = vp.apply(q);
            (c[3] > 0.05).then(|| [(c[0] / c[3] * 0.5 + 0.5) * w, (0.5 - c[1] / c[3] * 0.5) * h, c[3]])
        };
        // the pro's body on the screen
        let cover = Cover::of(&pro.iter().map(|&q| project(q)).collect::<Vec<_>>());
        let lift = 0.12 * METRE;
        let ground: Vec<[f32; 3]> = line
            .iter()
            .map(|&(x, y)| {
                let (wx, wz) = self.units_to_world(x, y);
                [wx, self.terrain.height_at(wx, wz), wz]
            })
            .collect();
        // the flight ends where the overhead view's line comes back down to the ground; then it runs along it (the roll)
        let land = lifts.iter().rposition(|&v| v > 0.0).map(|i| i + 1).unwrap_or(0).min(ground.len() - 1);
        let opt = self.club.planner.option;
        let mut arc = Vec::new();
        let mut shadow = Vec::new();
        if land > 0 {
            let mut cum = vec![0.0f32];
            for k in 1..=land {
                let (a, b) = (ground[k - 1], ground[k]);
                cum.push(cum[k - 1] + ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt());
            }
            let total = cum[land].max(1e-3);
            let top = arc_rise(opt) * p.distance as f32;
            let (y0, y1) = (ground[0][1], ground[land][1]);
            const N: usize = 48;
            for i in 0..=N {
                let t = i as f32 / N as f32;
                let at = t * total;
                let k = (1..=land).find(|&k| cum[k] >= at).unwrap_or(land);
                let u = ((at - cum[k - 1]) / (cum[k] - cum[k - 1]).max(1e-3)).clamp(0.0, 1.0);
                let (a, b) = (ground[k - 1], ground[k]);
                let (x, z) = (a[0] + (b[0] - a[0]) * u, a[2] + (b[2] - a[2]) * u);
                let g = self.terrain.height_at(x, z);
                let y = (y0 + (y1 - y0) * t + top * 4.0 * t * (1.0 - t)).max(g) + lift;
                arc.push(project([x, y, z]));
                shadow.push(project([x, g + lift * 0.5, z]));
            }
        }
        // the roll, along the ground
        for k in land..ground.len().saturating_sub(1) {
            let (a, b) = (ground[k], ground[k + 1]);
            for i in 0..=8 {
                let u = i as f32 / 8.0;
                let (x, z) = (a[0] + (b[0] - a[0]) * u, a[2] + (b[2] - a[2]) * u);
                arc.push(project([x, self.terrain.height_at(x, z) + lift, z]));
            }
        }
        // the aimed tile's square, its edges following the ground
        let (cx, cz) = self.units_to_world(p.x, p.y);
        let r = TILE_SIZE * 0.5;
        let corners = [(cx - r, cz - r), (cx + r, cz - r), (cx + r, cz + r), (cx - r, cz + r), (cx - r, cz - r)];
        let mut tile = Vec::new();
        for e in corners.windows(2) {
            for i in 0..8 {
                let u = i as f32 / 8.0;
                let (x, z) = (e[0].0 + (e[1].0 - e[0].0) * u, e[0].1 + (e[1].1 - e[0].1) * u);
                tile.push(project([x, self.terrain.height_at(x, z) + lift, z]));
            }
        }
        tile.push(tile[0]);
        let target = project([cx, self.terrain.height_at(cx, cz) + lift, cz]);
        Some(Marks { arc, shadow, tile, target, cover })
    }

    /// The walk's aiming help: the aim line and tile, the panel's lines and the shot buttons (the overhead view's Player
    /// panel while aiming, pro_ui.rs `aim_text`).
    pub(crate) fn walk_aim_hud(&self, g: &mut Gfx, s: &Ui, marks: Option<&Marks>) {
        let (l, tp, rt, _) = s.extent();
        let k = (rt - l) / self.draw_w.max(1.0);
        let to = |p: [f32; 2]| (l + p[0] * k, tp + p[1] * k);
        let Some(m) = marks else { return self.walk_aim_panel(g, s) };
        // each piece in short steps, leaving out the steps the pro's body hides
        let poly = |g: &mut Gfx, pts: &[Pt], w: f32, c: [f32; 4]| {
            for pair in pts.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else { continue };
                let n = if m.cover.is_some() { 12 } else { 1 };
                let at = |u: f32| [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
                for i in 0..n {
                    let (u0, u1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                    if m.covered(at((u0 + u1) * 0.5)) {
                        continue;
                    }
                    let ((x0, y0), (x1, y1)) = (to([at(u0)[0], at(u0)[1]]), to([at(u1)[0], at(u1)[1]]));
                    s.line(g, x0, y0, x1, y1, w, c);
                }
            }
        };
        {
            // as the overhead view draws it: a dark copy on the ground and the white line over it, at seven tenths
            poly(g, &m.shadow, 2.0, rgba(0.0, 0.0, 0.0, 0.55));
            poly(g, &m.arc, 2.5, rgba(1.0, 1.0, 1.0, 0.75));
            poly(g, &m.tile, 1.5, rgba(1.0, 0.95, 0.3, 1.0));
            if let Some(t) = m.target.filter(|t| !m.covered(*t)) {
                let (x, y) = to([t[0], t[1]]);
                s.line(g, x, y, x, y - 18.0, 1.5, rgba(1.0, 0.95, 0.3, 1.0));
                s.fill(g, x, y - 18.0, 9.0, 6.0, rgba(1.0, 0.95, 0.3, 1.0));
            }
        }
        self.walk_aim_panel(g, s)
    }

    /// The aiming help's panel lines and shot buttons.
    fn walk_aim_panel(&self, g: &mut Gfx, s: &Ui) {
        let (_, _, rt, bt) = s.extent();
        let shade = rgba(0.0, 0.0, 0.0, 0.5);
        let white = rgba(1.0, 1.0, 1.0, 0.95);
        // the panel's lines: attitude, club, distance, lie, then the pro's skills, bright where they count for this shot
        if let Some((lines, skills)) = self.aim_text() {
            let rows: Vec<(String, [f32; 4])> = lines
                .iter()
                .map(|t| (t.clone(), white))
                .chain(
                    skills.iter().map(|(t, on)| (t.clone(), if *on { rgba(0.55, 1.0, 0.55, 1.0) } else { rgba(0.75, 0.75, 0.75, 0.75) })),
                )
                .collect();
            let w = rows.iter().map(|r| F_ARIAL10.width(&r.0)).fold(120.0, f32::max) + 16.0;
            let h = rows.len() as f32 * 14.0 + 10.0;
            let (x, y) = (rt - 8.0 - w, bt - 60.0 - h);
            s.fill(g, x, y, w, h, shade);
            for (i, (t, c)) in rows.iter().enumerate() {
                s.put(g, F_ARIAL10, x + 8.0, y + 5.0 + i as f32 * 14.0, t, *c);
            }
        }
        // the shot shapes, the one chosen lit, each with its key
        let opt = self.club.planner.option;
        for (i, (x, y, w, h)) in shot_buttons(s).into_iter().enumerate() {
            let on = crate::render::SHOT_OPTS[i] == opt;
            s.fill(g, x, y, w, h, if on { rgba(0.9, 0.75, 0.2, 0.85) } else { shade });
            let label = format!("{} ({})", sg_core::lang::tr(crate::render::SHOT_NAME_KEYS[i]), shot_key(i));
            s.put_centered_fit(g, F_ARIAL10, x + w * 0.5, y + 5.0, w - 6.0, &label, white);
        }
    }
}

impl Stage {
    /// Whether the pro waits for the player's shot and the walk takes the aiming (not while a scripted run aims for him).
    pub(crate) fn walk_aiming(&self) -> bool {
        self.app.auto_aim != 1 && self.app.club.pro_aiming().is_some()
    }

    /// The ground point under the pointer in the walk camera's view.
    pub(crate) fn walk_pick(&self, px: (f32, f32)) -> Option<(f32, f32)> {
        let cam = self.walk.cam?;
        let eye = [cam.x, self.walk.eye_y.unwrap_or_else(|| crate::walk::eye_height(&self.app.terrain, cam.x, cam.z)), cam.z];
        pick(&self.app.terrain, eye, &cam, self.walk.fov(), (self.app.draw_w, self.app.draw_h), px)
    }

    /// The shot button under the pointer (render.rs SHOT_OPTS index).
    fn walk_shot_button(&self, px: (f32, f32)) -> Option<usize> {
        let s = Ui::new(self.app.draw_w, self.app.draw_h);
        let (l, tp, rt, _) = s.extent();
        let k = (rt - l) / self.app.draw_w.max(1.0);
        let (vx, vy) = (l + px.0 * k, tp + px.1 * k);
        shot_buttons(&s).iter().position(|&(x, y, w, h)| vx >= x && vx < x + w && vy >= y && vy < y + h)
    }

    /// Once a frame while the walk is shown (main.rs `pointer_preview`): the aim follows the pointer's ground point, as the
    /// overhead view's does, but not while the view is dragged round or the pointer is on a shot button.
    pub(crate) fn walk_aim_hover(&mut self) {
        if self.app.auto_aim != 0 {
            return;
        }
        if self.app.club.pro_aiming().is_none() {
            self.app.aim = None;
            return;
        }
        let mut at = self.mouse;
        if let Some(v) = std::env::var("SG_WALK_POINTER").ok().filter(|_| self.png_out.is_some()) {
            let v: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if v.len() >= 2 {
                at = (v[0], v[1]);
            }
        }
        let dragging = self.walk.aim.press.is_some_and(|p| p.1 > CLICK_SLOP * self.app.dpi.max(1.0));
        if dragging || self.walk_shot_button(at).is_some() {
            return;
        }
        if let Some((x, z)) = self.walk_pick(at) {
            self.app.aim_pointer(x, z);
        }
    }

    /// The pro's shot comes up, or the walk begins while he waits: the view stands behind him looking at the pin.
    pub(crate) fn walk_aim_begin(&mut self) {
        let Some(g) = self.app.club.pro_aiming() else { return };
        let app = &self.app;
        let gl = &app.club.g[g];
        let (gx, gz) = app.units_to_world(gl.x, gl.y);
        let pin = app.club.holes.get(gl.hole as usize).filter(|h| h.par > 0).map(|h| app.terrain.tile_centre(h.pin.0, h.pin.1));
        if let Some(p) = pin.filter(|p| (p.0 - gx).hypot(p.1 - gz) > 1.0) {
            self.walk.aim.yaw = heading((gx, gz), p);
        }
        if let Ok(h) = std::env::var("SG_WALK_AIM_HIGH") {
            if let Ok(h) = h.parse::<f32>() {
                self.walk.aim.high_to = h.clamp(0.0, 1.0);
                self.walk.aim.high = self.walk.aim.high_to;
            }
        }
        self.walk.aim.view = true;
        self.walk.aim.turn = [false; 2];
        self.walk_follow_start(Some(g));
    }

    /// Once a frame (walk.rs `walk_update`): the pro's shot coming up and going, and the view's turning and height.
    pub(crate) fn walk_aim_update(&mut self, dt: f32) {
        let aiming = self.walk_aiming();
        if aiming && !self.walk.aim.was {
            self.walk_aim_begin();
        }
        if !aiming {
            self.walk.aim.view = false;
            self.walk.aim.press = None;
        }
        self.walk.aim.was = aiming;
        let a = &mut self.walk.aim;
        a.yaw = (a.yaw + (a.turn[1] as i32 - a.turn[0] as i32) as f32 * ORBIT * dt).rem_euclid(360.0);
        a.high += (a.high_to - a.high) * (1.0 - (-HIGH_RATE * dt).exp());
        // test hooks: a scripted still waits (up to three minutes) until the pro aims, the game run on fast; with
        // SG_WALK_TAKE=1 he then takes the shot where the pointer aims (and SG_WALK_SHOT waits for the ball's flight)
        if self.png_out.is_some() && self.walk.aim.target.is_none() && self.walk.time < 180.0 {
            if std::env::var_os("SG_WALK_AIMING").is_some() && !aiming {
                self.frames = 0;
                self.app.time += 0.5;
            }
            if std::env::var_os("SG_WALK_TAKE").is_some() && aiming && self.app.aim.is_some() {
                self.frames = 0;
                if self.walk_aim_take(None) {
                    println!("walk: the pro's shot taken at {:?}", self.walk.aim.target);
                }
            }
        }
    }

    /// Where the view behind the pro puts the camera and what it looks at (walk.rs `walk_follow_tick`), or None when the
    /// pro is not waiting for his shot or the player walks freely.
    pub(crate) fn walk_aim_view(&self, slot: usize, golfer: (f32, f32), ground: f32) -> Option<([f32; 3], [f32; 3])> {
        if !self.walk.aim.view || self.app.club.pro_aiming() != Some(slot) {
            return None;
        }
        let app = &self.app;
        let gl = &app.club.g[slot];
        let (gx, gz) = golfer;
        let pin = app.club.holes.get(gl.hole as usize).filter(|h| h.par > 0).map(|h| app.terrain.tile_centre(h.pin.0, h.pin.1));
        // the hole's length sets how high the view goes over it
        let span = pin.map(|p| (p.0 - gx).hypot(p.1 - gz)).unwrap_or(150.0 * METRE).clamp(50.0 * METRE, 260.0 * METRE);
        let hgt = self.walk.aim.high.clamp(0.0, 1.0);
        let h = hgt * hgt * (3.0 - 2.0 * hgt);
        let mix = |a: f32, b: f32| a + (b - a) * h;
        let (s, c) = self.walk.aim.yaw.to_radians().sin_cos();
        let (dx, dz) = (s, -c);
        let back = mix(5.0 * PM, 0.32 * span);
        let side = mix(1.7 * PM, 0.0);
        let up = mix(1.5 * EYE, 0.62 * span);
        let ahead = mix(17.0 * PM, 0.62 * span);
        let p = [gx - dx * back - dz * side, ground + up, gz - dz * back + dx * side];
        let (ax, az) = (gx + dx * ahead, gz + dz * ahead);
        let at = [ax, app.terrain.height_at(ax, az) + mix(0.15 * EYE, 0.0), az];
        Some((p, at))
    }

    /// A key while the pro aims in the walk: true when the aiming took it.
    pub(crate) fn walk_aim_key(&mut self, k: KeyCode) -> bool {
        if !self.walk_aiming() {
            return false;
        }
        // the shot shapes, as the overhead view's keys pick them (they come first while the pro aims, as there)
        if let Some((d, _, Some(i))) = crate::controls::translate(k, self.shift, false, true) {
            if crate::controls::is_aim(i) {
                let opt = match d {
                    KeyCode::S => 0,
                    KeyCode::F => -1,
                    KeyCode::D => 1,
                    KeyCode::H => 3,
                    _ => 4,
                };
                self.app.act(sg_core::action::Action::ShotOption(opt));
                return true;
            }
        }
        match k {
            KeyCode::Space => {
                // the shot at the tile aimed at
                self.walk_aim_take(None);
            }
            KeyCode::V => {
                // back to the view behind the pro, or between low and high
                if self.walk.aim.view && self.walk.follow.is_some() {
                    self.walk.aim.high_to = if self.walk.aim.high_to < 0.5 { 1.0 } else { 0.0 };
                } else {
                    self.walk_aim_begin();
                }
            }
            _ if !self.walk.aim.view || self.walk.follow.is_none() => return false,
            KeyCode::Q | KeyCode::Left => self.walk.aim.turn[0] = true,
            KeyCode::E | KeyCode::Right => self.walk.aim.turn[1] = true,
            KeyCode::Up => self.walk.aim.high_to = (self.walk.aim.high_to + HIGH_STEP).min(1.0),
            KeyCode::Down => self.walk.aim.high_to = (self.walk.aim.high_to - HIGH_STEP).max(0.0),
            _ => return false,
        }
        true
    }

    /// A key let go: the turning round the pro stops.
    pub(crate) fn walk_aim_key_up(&mut self, k: KeyCode) {
        match k {
            KeyCode::Q | KeyCode::Left => self.walk.aim.turn[0] = false,
            KeyCode::E | KeyCode::Right => self.walk.aim.turn[1] = false,
            _ => {}
        }
    }

    /// A left press or release on the walk's view while the pro aims: a click (the pointer kept still) on a shot button
    /// picks that shape, on the ground aims there and takes the shot. True when the aiming took it.
    pub(crate) fn walk_aim_button(&mut self, down: bool) -> bool {
        if !self.walk_aiming() {
            self.walk.aim.press = None;
            return false;
        }
        if down {
            self.walk.aim.press = Some(([self.mouse.0, self.mouse.1], 0.0));
            return false;
        }
        let Some((_, moved)) = self.walk.aim.press.take() else { return false };
        if moved > CLICK_SLOP * self.app.dpi.max(1.0) {
            return false;
        }
        if let Some(i) = self.walk_shot_button(self.mouse) {
            self.app.act(sg_core::action::Action::ShotOption(crate::render::SHOT_OPTS[i]));
            return true;
        }
        match self.walk_pick(self.mouse) {
            Some(p) => self.walk_aim_take(Some(p)),
            None => false,
        }
    }

    /// The shot: aimed at ground point `at` first if given, then taken as the overhead view's click takes it.
    fn walk_aim_take(&mut self, at: Option<(f32, f32)>) -> bool {
        if let Some((x, z)) = at {
            self.app.aim_pointer(x, z);
        }
        let target = self.app.aim.map(|p| self.app.units_to_world(p.x, p.y));
        // (a click in the shot's first moments does nothing, as in the overhead view: sg-core pro.rs `commit_aim`)
        if self.app.aim_click() && self.app.club.pro_aiming().is_none() {
            self.walk.aim.target = target;
            return true;
        }
        false
    }

    /// The pointer moved by (dx, dy) with a button held in the view behind the pro: it turns round him and goes up and down.
    pub(crate) fn walk_aim_drag(&mut self, dx: f32, dy: f32) -> bool {
        if let Some(p) = self.walk.aim.press.as_mut() {
            p.1 += dx.abs() + dy.abs();
        }
        if !self.walk.aim.view || self.walk.follow.is_none() || !self.walk_aiming() {
            return false;
        }
        if self.walk.aim.press.is_some_and(|p| p.1 <= CLICK_SLOP * self.app.dpi.max(1.0)) {
            return true;
        }
        let k = 0.25 / self.app.dpi.max(1.0);
        let a = &mut self.walk.aim;
        a.yaw = (a.yaw + dx * k).rem_euclid(360.0);
        a.high_to = (a.high_to + dy * k / 90.0).clamp(0.0, 1.0);
        a.high = a.high_to;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Terrain {
        let mut t = Terrain::demo_course(8, 8, 1);
        t.corner.iter_mut().for_each(|c| *c = 0);
        t
    }

    #[test]
    fn the_aim_goes_behind_the_body_not_in_front() {
        // one triangle 10 units from the eye covering pixels (100..200, 100..200)
        let tri = [Some([100.0, 100.0, 10.0]), Some([200.0, 100.0, 10.0]), Some([100.0, 200.0, 10.0])];
        let c = Cover::of(&tri).unwrap();
        assert!(c.hides([120.0, 120.0, 15.0]), "farther than the body, inside it");
        assert!(!c.hides([120.0, 120.0, 5.0]), "nearer than the body");
        assert!(!c.hides([190.0, 190.0, 15.0]), "outside the triangle");
        assert!(!c.hides([300.0, 120.0, 15.0]), "beside the body");
    }

    #[test]
    fn the_screen_centre_picks_the_ground_looked_at() {
        let t = flat();
        // looking down at 30 degrees from 10 units up: the centre ray meets the ground 10 / tan 30 ahead
        let cam = Cam { x: 0.0, z: 0.0, yaw: 0.0, pitch: -30.0 };
        let eye = [0.0, t.height_at(0.0, 0.0) + 10.0, 0.0];
        let (x, z) = pick(&t, eye, &cam, 50.0, (800.0, 600.0), (400.0, 300.0)).expect("a ground point");
        assert!(x.abs() < 0.5, "x {x}");
        assert!((z + 10.0 / 30f32.to_radians().tan()).abs() < 0.5, "z {z}");
        // a pixel to the right picks a point to the right (+X when looking towards -Z)
        let (xr, _) = pick(&t, eye, &cam, 50.0, (800.0, 600.0), (600.0, 300.0)).unwrap();
        assert!(xr > 1.0);
    }

    #[test]
    fn the_sky_picks_nothing() {
        let t = flat();
        let cam = Cam { x: 0.0, z: 0.0, yaw: 0.0, pitch: 10.0 };
        let eye = [0.0, t.height_at(0.0, 0.0) + 10.0, 0.0];
        assert!(pick(&t, eye, &cam, 50.0, (800.0, 600.0), (400.0, 100.0)).is_none());
    }

    #[test]
    fn the_arc_follows_the_overhead_views_lifts() {
        assert_eq!(arc_rise(4), 0.0);
        assert!(arc_rise(3) > arc_rise(0));
        assert_eq!(arc_rise(1), arc_rise(-1));
    }
}
