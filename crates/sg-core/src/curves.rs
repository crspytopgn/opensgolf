//! Curved ground (an OpenSGolf extra, `Extras::curves`): the borders between kinds of ground as flowing curves in place of
//! the tiles' squares. One contour for the whole map decides both what is drawn (simgolf curved.rs) and what a ball lies on
//! (`Course::lie`), so a ball that looks to be on the fairway is on the fairway. Tiles, prices, upkeep and saves are the
//! same as ever; only the border between two tiles of different ground moves, and every tile keeps its own ground in its
//! middle.
//!
//! The contour: each tile is a box of its kind of ground blurred by a Gaussian, and at any point the strongest kind wins, in
//! layers: sand first, then all mown ground together (greens and both fairways) against all wild ground, then which of them
//! it is, so striped fairways keep one clean outline. Two additions keep a design as it was drawn: a tile the blur would
//! swallow gets a bump of its own ground in its middle, and wild tiles touching only at a corner between mown ones (a
//! diagonal line of trees between two holes) are joined.
//!
//! Creeks (ravines) and paths run as lines: a tile with two neighbours of the line is crossed by one curve from the middle
//! of one side to the middle of the other, so a staircase of tiles is a straight diagonal.
//!
//! The rules use this, so it is plain arithmetic (no library functions that could differ between systems): shared games and
//! replays stay in step.

/// Kinds of ground as the contour tells them apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Base,
    Green,
    Fair,
    Firm,
    Sand,
    Waste,
    Water,
    Woods,
    Deep,
    Brush,
}
pub const KINDS: usize = 10;
const ALL: [Kind; KINDS] =
    [Kind::Base, Kind::Green, Kind::Fair, Kind::Firm, Kind::Sand, Kind::Waste, Kind::Water, Kind::Woods, Kind::Deep, Kind::Brush];

impl Kind {
    pub fn of(ty: u8) -> Kind {
        match ty {
            1 => Kind::Green,
            2 => Kind::Fair,
            3 => Kind::Firm,
            5 => Kind::Deep,
            7 => Kind::Sand,
            8 => Kind::Waste,
            11 => Kind::Brush,
            13..=16 => Kind::Woods,
            17 => Kind::Water,
            _ => Kind::Base,
        }
    }
    pub fn mown(self) -> bool {
        matches!(self, Kind::Green | Kind::Fair | Kind::Firm)
    }
    pub fn sunk(self) -> bool {
        matches!(self, Kind::Sand | Kind::Waste)
    }
    pub fn wild(self) -> bool {
        !self.mown() && !self.sunk()
    }
}

/// Tiles that are drawn and played whole, whatever lies beside them: tees, pot bunkers and land out of bounds.
pub fn whole(ty: u8) -> bool {
    matches!(ty, 0 | 9 | 20)
}

const R: usize = 2;
const N: usize = 2 * R + 1;
/// Points the blur is worked out for across a tile (the texels of a drawn tile).
pub const STEPS: usize = 80;
const SIGMA: f32 = 0.62;
const SAND_SIGMA: f32 = 0.36;
// strong enough that a lone tile (a one-tile green, pond or flower bed) keeps about half its area as a round patch, not a
// speck; it fades to nothing at the tile's sides, so the border stays smooth across them
const BUMP: f32 = 4.0;
const BUMP_R: f32 = 0.5;
const RIDGE: f32 = 0.62;
const RIDGE_R: f32 = 0.46;

/// e^-x for x >= 0 by plain arithmetic.
fn exp_neg(x: f64) -> f64 {
    if x > 60.0 {
        return 0.0;
    }
    let y = -x / 1024.0;
    let mut v = 1.0 + y * (1.0 + y / 2.0 * (1.0 + y / 3.0 * (1.0 + y / 4.0)));
    for _ in 0..10 {
        v *= v;
    }
    v
}

/// The error function (Abramowitz and Stegun 7.1.26, to 1.5e-7).
fn erf(x: f64) -> f64 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let p = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let v = 1.0 - p * exp_neg(a * a);
    if x < 0.0 {
        -v
    } else {
        v
    }
}

/// The weight of each of the five tiles across, and its slope, at each step across the middle one.
struct Axis {
    w: [[f32; N]; STEPS],
    g: [[f32; N]; STEPS],
}

impl Axis {
    fn new(sigma: f32) -> Axis {
        let mut a = Axis { w: [[0.0; N]; STEPS], g: [[0.0; N]; STEPS] };
        let s = sigma as f64;
        let k = 1.0 / (s * std::f64::consts::SQRT_2);
        let q = 1.0 / (s * 2.506_628_274_631);
        for i in 0..STEPS {
            let x = (i as f64 + 0.5) / STEPS as f64;
            let (mut w, mut g, mut sum) = ([0.0f64; N], [0.0f64; N], 0.0);
            for j in 0..N {
                let lo = j as f64 - R as f64 - x;
                let hi = lo + 1.0;
                w[j] = 0.5 * (erf(hi * k) - erf(lo * k));
                g[j] = q * (exp_neg(lo * lo * k * k) - exp_neg(hi * hi * k * k));
                sum += w[j];
            }
            for j in 0..N {
                a.w[i][j] = (w[j] / sum) as f32;
                a.g[i][j] = (g[j] / sum) as f32;
            }
        }
        a
    }
}

/// An axis's weights and slopes at one step.
type Row = ([f32; N], [f32; N]);

fn axes() -> &'static (Axis, Axis) {
    static A: std::sync::OnceLock<(Axis, Axis)> = std::sync::OnceLock::new();
    A.get_or_init(|| (Axis::new(SIGMA), Axis::new(SAND_SIGMA)))
}

/// Strength of each kind of ground at a point, with its slope.
#[derive(Clone)]
pub struct Field {
    f: [f32; KINDS],
    gx: [f32; KINDS],
    gy: [f32; KINDS],
}

impl Field {
    /// Adds to one kind (the drawing's ragged edges between wild kinds).
    pub fn push(&mut self, k: Kind, v: f32) {
        self.f[k as usize] += v;
    }
}

/// What lies at a point: the kind of ground, the kind across the nearest border, how far that border is (in tiles) and the
/// way to it.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub on: Kind,
    pub across: Kind,
    pub dist: f32,
    pub nx: f32,
    pub ny: f32,
}

type Ridge = ([f32; 2], f32, Kind, Kind);

/// The ground round one tile: the kinds of the 5 x 5 tiles centred on it.
#[derive(Clone)]
pub struct Hood {
    k: [[Kind; N]; N],
    /// Some of the 3 x 3 differ: the tile has a border in it.
    pub mixed: bool,
    bump: bool,
    ridges: [Option<Ridge>; 4],
}

impl Hood {
    /// `at` gives a tile's type, none off the map (taken as more of the tile at the map's edge).
    pub fn new(at: impl Fn(i32, i32) -> Option<u8>, x: i32, y: i32) -> Hood {
        let own = at(x, y).map_or(Kind::Base, Kind::of);
        let mut h = Hood { k: [[own; N]; N], mixed: false, bump: false, ridges: [None; 4] };
        for j in 0..N {
            for i in 0..N {
                let (dx, dy) = (i as i32 - R as i32, j as i32 - R as i32);
                let (mut ax, mut ay) = (dx, dy);
                let k = loop {
                    if let Some(t) = at(x + ax, y + ay) {
                        break Kind::of(t);
                    }
                    if at(x, y + ay).is_none() {
                        if ay == 0 {
                            break own;
                        }
                        ay -= ay.signum();
                    } else {
                        ax -= ax.signum();
                    }
                };
                h.k[j][i] = k;
                h.mixed |= k != own && dx.abs() < 2 && dy.abs() < 2;
            }
        }
        if !h.mixed {
            return h;
        }
        for c in 0..4 {
            let (x0, y0) = (R - 1 + (c & 1), R - 1 + (c >> 1));
            let (a, b, d, e) = (h.k[y0][x0], h.k[y0][x0 + 1], h.k[y0 + 1][x0], h.k[y0 + 1][x0 + 1]);
            let (fx, fy) = (x0 as f32 - R as f32 + 0.5, y0 as f32 - R as f32 + 0.5);
            if a.wild() && e.wild() && b.mown() && d.mown() {
                h.ridges[c] = Some(([fx, fy], 1.0, a, e));
            } else if b.wild() && d.wild() && a.mown() && e.mown() {
                h.ridges[c] = Some(([fx + 1.0, fy], -1.0, b, d));
            }
        }
        let mid = h.hit(0.5, 0.5);
        h.bump = mid.on != own || mid.dist < 0.16;
        h
    }

    pub fn own(&self) -> Kind {
        self.k[R][R]
    }

    /// The field at a point of the tile (0..1 each way).
    pub fn field(&self, x: f32, y: f32) -> Field {
        let (wide, sand) = axes();
        let step = |v: f32| ((v * STEPS as f32) as i32).clamp(0, STEPS as i32 - 1) as usize;
        let (ix, iy) = (step(x), step(y));
        let row = |a: &Axis, i: usize| (a.w[i], a.g[i]);
        self.field_of(x, y, [row(wide, ix), row(wide, iy)], [row(sand, ix), row(sand, iy)])
    }

    /// `field` between the steps too, for drawing finer than they are (what a ball lies on goes by the steps).
    pub fn field_fine(&self, x: f32, y: f32) -> Field {
        let (wide, sand) = axes();
        let row = |a: &Axis, v: f32| {
            let p = v * STEPS as f32 - 0.5;
            let i = (p as i32).clamp(0, STEPS as i32 - 2) as usize;
            let t = p - i as f32;
            let m = |t0: &[f32; N], t1: &[f32; N]| std::array::from_fn(|k| t0[k] + (t1[k] - t0[k]) * t);
            (m(&a.w[i], &a.w[i + 1]), m(&a.g[i], &a.g[i + 1]))
        };
        self.field_of(x, y, [row(wide, x), row(wide, y)], [row(sand, x), row(sand, y)])
    }

    fn field_of(&self, x: f32, y: f32, wide: [Row; 2], sand: [Row; 2]) -> Field {
        let mut o = Field { f: [0.0; KINDS], gx: [0.0; KINDS], gy: [0.0; KINDS] };
        for j in 0..N {
            for i in 0..N {
                let k = self.k[j][i];
                let [a, b] = if k.sunk() { &sand } else { &wide };
                let c = k as usize;
                o.f[c] += a.0[i] * b.0[j];
                o.gx[c] += a.1[i] * b.0[j];
                o.gy[c] += a.0[i] * b.1[j];
            }
        }
        if self.bump && !self.own().sunk() {
            let (dx, dy, q) = (x - 0.5, y - 0.5, 1.0 / (BUMP_R * BUMP_R));
            let t = 1.0 - (dx * dx + dy * dy) * q;
            if t > 0.0 {
                let c = self.own() as usize;
                o.f[c] += BUMP * t * t;
                o.gx[c] -= BUMP * 4.0 * q * t * dx;
                o.gy[c] -= BUMP * 4.0 * q * t * dy;
            }
        }
        for &([ax, ay], ex, ka, kb) in self.ridges.iter().flatten() {
            let (px, py) = (x - ax, y - ay);
            let t = ((px * ex + py) * 0.5).clamp(0.0, 1.0);
            let (ox, oy, q) = (px - t * ex, py - t, 1.0 / (RIDGE_R * RIDGE_R));
            let u = 1.0 - (ox * ox + oy * oy) * q;
            if u > 0.0 {
                let c = if t < 0.5 { ka } else { kb } as usize;
                o.f[c] += RIDGE * u * u;
                o.gx[c] -= RIDGE * 4.0 * q * u * ox;
                o.gy[c] -= RIDGE * 4.0 * q * u * oy;
            }
        }
        o
    }

    pub fn hit(&self, x: f32, y: f32) -> Hit {
        self.field(x, y).hit()
    }
}

impl Field {
    /// How far one wild kind leads all others here: above 0 where it is what lies on the ground (`hit`).
    pub fn lead(&self, k: Kind) -> f32 {
        let f = |k: Kind| self.f[k as usize];
        let (mut mown, mut wild, mut next) = (0.0, 0.0, f32::MIN);
        for o in ALL {
            if o.mown() {
                mown += f(o);
            } else if o.wild() {
                wild += f(o);
                if o != k {
                    next = next.max(f(o));
                }
            }
        }
        (wild - mown).min(f(k) - next).min(0.5 - f(Kind::Sand).max(f(Kind::Waste)))
    }

    pub fn hit(&self) -> Hit {
        use Kind::*;
        let f = |k: Kind| self.f[k as usize];
        let g = |k: Kind| (self.gx[k as usize], self.gy[k as usize]);
        let sand = if f(Waste) > f(Sand) { Waste } else { Sand };
        let (mut mown, mut mg, mut wild, mut wg) = (0.0, (0.0, 0.0), 0.0, (0.0, 0.0));
        let (mut w1, mut w2): (Kind, Option<Kind>) = (Base, None);
        for k in ALL {
            if k.mown() {
                mown += f(k);
                mg = (mg.0 + g(k).0, mg.1 + g(k).1);
            } else if k.wild() {
                wild += f(k);
                wg = (wg.0 + g(k).0, wg.1 + g(k).1);
                if f(k) > f(w1) {
                    w1 = k;
                }
            }
        }
        for k in ALL {
            if k.wild() && k != w1 && w2.is_none_or(|w| f(k) > f(w)) {
                w2 = Some(k);
            }
        }
        let fair = f(Fair) + f(Firm);
        let (st, st2) = if f(Firm) > f(Fair) { (Firm, Fair) } else { (Fair, Firm) };
        let green = f(Green) > fair;
        let (m1, m2) = if green { (Green, st) } else { (st, Green) };
        let play = mown > wild;
        let top = if play { m1 } else { w1 };
        let mut h = Hit { on: top, across: top, dist: 9.0, nx: 0.0, ny: 0.0 };
        // `diff` is positive on our side of the border, (gx, gy) its slope
        let edge = |h: &mut Hit, other: Kind, diff: f32, gx: f32, gy: f32, least: f32| {
            let l = (gx * gx + gy * gy).sqrt();
            if l < 1e-4 {
                return;
            }
            let d = diff / l.max(least);
            if d < h.dist {
                *h = Hit { on: h.on, across: other, dist: d, nx: -gx / l, ny: -gy / l };
            }
        };
        let (sx, sy) = g(sand);
        if f(sand) > 0.5 {
            h.on = sand;
            edge(&mut h, top, f(sand) - 0.5, sx, sy, 0.6);
            return h;
        }
        if play {
            if wild > 1e-4 {
                edge(&mut h, w1, mown - wild, mg.0 - wg.0, mg.1 - wg.1, 0.35);
            }
            if f(Green) > 1e-4 && fair > 1e-4 {
                let (gx, gy) = (g(Green).0 - g(Fair).0 - g(Firm).0, g(Green).1 - g(Fair).1 - g(Firm).1);
                let s = if green { 1.0 } else { -1.0 };
                edge(&mut h, m2, (f(Green) - fair) * s, gx * s, gy * s, 0.35);
            }
            if !green && f(st2) > 1e-4 && h.dist > 0.14 {
                edge(&mut h, st2, f(st) - f(st2), g(st).0 - g(st2).0, g(st).1 - g(st2).1, 0.35);
            }
        } else {
            if mown > 1e-4 {
                edge(&mut h, m1, wild - mown, wg.0 - mg.0, wg.1 - mg.1, 0.35);
            }
            if let Some(w2) = w2.filter(|&w| f(w) > 1e-4 && !(h.across.mown() && h.dist < 0.1)) {
                edge(&mut h, w2, f(w1) - f(w2), g(w1).0 - g(w2).0, g(w1).1 - g(w2).1, 0.35);
            }
        }
        if f(sand) > 1e-4 {
            let mut k = h;
            k.dist = k.dist.min(0.12);
            let was = k.dist;
            edge(&mut k, sand, 0.5 - f(sand), -sx, -sy, 0.6);
            if k.dist < was {
                h = k;
            }
        }
        h
    }
}

/// The type of ground at a point of tile (x, y): the tile's own, or past a curved border the nearest tile's of the ground
/// that reaches in. `at` as for `Hood::new`.
pub fn type_at(at: impl Fn(i32, i32) -> Option<u8>, x: i32, y: i32, fx: f32, fy: f32) -> u8 {
    let Some(own) = at(x, y) else { return 20 };
    match border(&at, own, x, y) {
        Some(h) => type_in(&at, &h, own, x, y, fx, fy),
        None => own,
    }
}

/// The ground round a tile with a curved border in it; none where the whole tile is of its own type.
fn border(at: impl Fn(i32, i32) -> Option<u8>, own: u8, x: i32, y: i32) -> Option<Hood> {
    if (0..25).all(|k| at(x + k % 5 - 2, y + k / 5 - 2).is_none_or(|t| t == own)) {
        return None;
    }
    // a building's lot is played as the building
    if whole(own) || matches!(own, 21 | 22) {
        return None;
    }
    Some(Hood::new(at, x, y)).filter(|h| h.mixed)
}

/// The type of ground at `n` x `n` points of each tile of a `w` x `h` map, row by row.
pub fn type_map(at: impl Fn(i32, i32) -> Option<u8> + Sync, w: usize, h: usize, n: usize) -> Vec<u8> {
    let mut out = vec![20; w * h * n * n];
    let row = |y: usize, out: &mut [u8]| {
        for x in 0..w {
            let (tx, ty) = (x as i32, y as i32);
            let own = at(tx, ty).unwrap_or(20);
            let hood = if n > 1 { border(&at, own, tx, ty) } else { None };
            for j in 0..n {
                for i in 0..n {
                    let p = |k: usize| (k as f32 + 0.5) / n as f32;
                    out[j * w * n + x * n + i] = match &hood {
                        Some(hd) => type_in(&at, hd, own, tx, ty, p(i), p(j)),
                        None => own,
                    };
                }
            }
        }
    };
    let one = w * n * n;
    if one == 0 {
        return out;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        if hands > 1 && h >= 32 && n > 1 {
            // every so many rows to each, as the borders are not spread evenly
            let mut rows: Vec<Vec<(usize, &mut [u8])>> = (0..hands).map(|_| Vec::new()).collect();
            out.chunks_mut(one).enumerate().for_each(|(y, r)| rows[y % hands].push((y, r)));
            std::thread::scope(|s| {
                for mine in rows {
                    s.spawn(|| mine.into_iter().for_each(|(y, r)| row(y, r)));
                }
            });
            return out;
        }
    }
    out.chunks_mut(one).enumerate().for_each(|(y, r)| row(y, r));
    out
}

fn type_in(at: impl Fn(i32, i32) -> Option<u8>, h: &Hood, own: u8, x: i32, y: i32, fx: f32, fy: f32) -> u8 {
    let k = h.hit(fx, fy).on;
    if k == Kind::of(own) {
        return own;
    }
    let mut best = (f32::MAX, own);
    for dy in -2..=2 {
        for dx in -2..=2 {
            let Some(t) = at(x + dx, y + dy).filter(|&t| !whole(t) && !matches!(t, 21 | 22)) else { continue };
            let (ox, oy) = (dx as f32 + 0.5 - fx, dy as f32 + 0.5 - fy);
            let d = ox * ox + oy * oy;
            if Kind::of(t) == k && d < best.0 {
                best = (d, t);
            }
        }
    }
    best.1
}

// ---- lines: creeks and paths ------------------------------------------------------------------------------------------------

/// The sides of a tile, north, south, west, east: the way out and the middle of the side.
pub const SIDES: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
const MID: [[f32; 2]; 4] = [[0.5, 0.0], [0.5, 1.0], [0.0, 0.5], [1.0, 0.5]];
const BACK: [usize; 4] = [1, 0, 3, 2];
/// Straight pieces a curve across a tile is cut into.
pub const PIECES: usize = 12;

/// The two sides a line passes through, if the tile has just two neighbours of the line.
fn pair(on: &impl Fn(i32, i32) -> bool, x: i32, y: i32) -> Option<(usize, usize)> {
    let mut it = (0..4).filter(|&s| on(x + SIDES[s].0, y + SIDES[s].1));
    let p = (it.next()?, it.next()?);
    it.next().is_none().then_some(p)
}

/// The curve across tile (x, y) of a line of tiles, as points of the tile (0..1) from side to side: none if the line ends,
/// meets another or stands alone there. `on` says which tiles belong to the line, `bends` which of them may be curved.
pub fn across(on: &impl Fn(i32, i32) -> bool, bends: &impl Fn(i32, i32) -> bool, x: i32, y: i32) -> Option<[[f32; 2]; PIECES + 1]> {
    if !bends(x, y) {
        return None;
    }
    let (a, b) = pair(on, x, y)?;
    // the way of the line at the middle of side `s`, out of the tile: along the line through the next tile's far side,
    // square to the side where that tile is not curved. Both tiles work out the same.
    let way = |s: usize, other: usize| -> [f32; 2] {
        let (dx, dy) = SIDES[s];
        let (nx, ny) = (x + dx, y + dy);
        let square = [dx as f32, dy as f32];
        let Some((p, q)) = pair(on, nx, ny).filter(|_| bends(nx, ny)) else { return square };
        let far = if p == BACK[s] { q } else { p };
        let v = [MID[far][0] + dx as f32 - MID[other][0], MID[far][1] + dy as f32 - MID[other][1]];
        let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
        if l < 1e-3 {
            square
        } else {
            [v[0] / l, v[1] / l]
        }
    };
    let (p0, p1) = (MID[a], MID[b]);
    let (w0, w1) = (way(a, b), way(b, a));
    let l = ((p1[0] - p0[0]) * (p1[0] - p0[0]) + (p1[1] - p0[1]) * (p1[1] - p0[1])).sqrt();
    let (m0, m1) = ([-w0[0] * l, -w0[1] * l], [w1[0] * l, w1[1] * l]);
    Some(std::array::from_fn(|i| {
        let t = i as f32 / PIECES as f32;
        let (t2, t3) = (t * t, t * t * t);
        let (h0, h1, h2, h3) = (2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2);
        std::array::from_fn(|c| h0 * p0[c] + h1 * m0[c] + h2 * p1[c] + h3 * m1[c])
    }))
}

/// Half the width of a creek's water, in tiles (the original's is three sixteenths each side of the middle).
pub const CREEK: f32 = 0.11;

/// A creek as the straight pieces near tile (x, y), in that tile's own measure.
pub fn creek(at: &impl Fn(i32, i32) -> Option<u8>, x: i32, y: i32) -> Vec<[[f32; 2]; 2]> {
    let on = |a: i32, b: i32| at(a, b) == Some(10);
    let mut out = Vec::new();
    if !on(x, y) {
        return out;
    }
    let mut add = |tx: i32, ty: i32| {
        let o = [(tx - x) as f32, (ty - y) as f32];
        let put = |p: [f32; 2]| [p[0] + o[0], p[1] + o[1]];
        if let Some(c) = across(&on, &on, tx, ty) {
            out.extend(c.windows(2).map(|w| [put(w[0]), put(w[1])]));
            return;
        }
        let c = put([0.5, 0.5]);
        out.push([c, c]);
        for (s, d) in SIDES.iter().enumerate() {
            if on(tx + d.0, ty + d.1) {
                out.push([put(MID[s]), c]);
            }
        }
    };
    add(x, y);
    for d in SIDES {
        if on(x + d.0, y + d.1) {
            add(x + d.0, y + d.1);
        }
    }
    out
}

/// Distance from a point to the nearest of some straight pieces, and the way from the piece to the point.
pub fn away(lines: &[[[f32; 2]; 2]], x: f32, y: f32) -> (f32, [f32; 2]) {
    let mut best = (81.0f32, [0.0; 2]);
    for [a, b] in lines {
        let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
        let l = vx * vx + vy * vy;
        let t = if l > 0.0 { (((x - a[0]) * vx + (y - a[1]) * vy) / l).clamp(0.0, 1.0) } else { 0.0 };
        let o = [x - a[0] - t * vx, y - a[1] - t * vy];
        let d = o[0] * o[0] + o[1] * o[1];
        if d < best.0 {
            best = (d, o);
        }
    }
    let d = best.0.sqrt();
    (d, if d > 1e-5 { [best.1[0] / d, best.1[1] / d] } else { [0.0, -1.0] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(rows: &'static [&'static str]) -> impl Fn(i32, i32) -> Option<u8> + Copy {
        move |x, y| {
            let c = *rows.get(usize::try_from(y).ok()?)?.as_bytes().get(usize::try_from(x).ok()?)?;
            Some(match c {
                b'F' => 2,
                b'f' => 3,
                b'G' => 1,
                b'S' => 7,
                b't' => 13,
                b'~' => 17,
                b'c' => 10,
                b'T' => 0,
                _ => 4,
            })
        }
    }

    const COURSE: [&str; 12] = [
        "....t...FF..",
        ".FFFt.FFF...",
        ".fffftfff.S.",
        "..FFFFtFFF..",
        "...ffftfff..",
        ".S..FFFtFGG.",
        "..~~..fftGGS",
        ".~~~~...F...",
        "..~~.tt...T.",
        ".c...t.FF...",
        ".cc....FF.S.",
        "..cccc..SS..",
    ];

    #[test]
    fn every_tile_keeps_its_ground_in_the_middle() {
        let at = map(&COURSE);
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(type_at(at, x, y, 0.5, 0.5), at(x, y).unwrap(), "tile {x},{y}");
            }
        }
    }

    #[test]
    fn borders_meet_across_tiles() {
        let at = map(&COURSE);
        for y in 0..11 {
            for x in 0..11 {
                let (a, e, s) = (Hood::new(at, x, y), Hood::new(at, x + 1, y), Hood::new(at, x, y + 1));
                for i in 0..20 {
                    let t = (i as f32 + 0.5) / 20.0;
                    // clear of a border the two sides of a shared edge show the same ground
                    for (p, q) in [(a.hit(0.999, t), e.hit(0.001, t)), (a.hit(t, 0.999), s.hit(t, 0.001))] {
                        let like = p.on == q.on || [p.on, q.on].iter().all(|k| matches!(k, Kind::Fair | Kind::Firm));
                        assert!(like || p.dist < 0.06 || q.dist < 0.06, "{x},{y} at {t}: {p:?} {q:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_diagonal_line_of_trees_parts_two_fairways() {
        let at = map(&COURSE);
        // between the trees at (5, 2) and (6, 3), on the corner they share
        assert_eq!(Kind::of(type_at(at, 5, 2, 0.98, 0.98)), Kind::Woods);
        assert_eq!(Kind::of(type_at(at, 6, 3, 0.02, 0.02)), Kind::Woods);
    }

    #[test]
    fn a_staircase_of_tiles_is_a_straight_line() {
        // (0,0) (1,0) (1,1) (2,1) (2,2) (3,2) ...
        let on = |x: i32, y: i32| x == y || x == y + 1;
        let c = across(&on, &on, 5, 5).unwrap();
        let (a, b) = (c[0], c[PIECES]);
        for p in c {
            let off = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            assert!(off.abs() < 0.01, "{p:?}");
        }
        // and a line that ends is left to the tile's own drawing
        let end = |x: i32, y: i32| y == 0 && (0..3).contains(&x);
        assert!(across(&end, &end, 2, 0).is_none());
        assert!(across(&end, &end, 1, 0).is_some());
    }

    #[test]
    fn plain_ground_is_untouched() {
        let h = Hood::new(|_, _| Some(2), 4, 4);
        assert!(!h.mixed);
        assert!((erf(0.5) - 0.5204999).abs() < 1e-5 && (exp_neg(1.0) - 0.36787944).abs() < 1e-6);
    }
}
