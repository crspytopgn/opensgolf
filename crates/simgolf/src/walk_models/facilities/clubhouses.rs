//! The worlds' clubhouses as models for the walk camera: each follows its overhead picture's plan (a picture's lower
//! right is the model's front, +z, and its upper right +x), as plain coloured geometry of the project's own design.

use super::*;

pub mod buildings;

/// The clubhouse of a world, or none where the ordinary theme's stands.
fn plan(world: &str) -> Option<fn(&Look) -> Build> {
    Some(match world {
        "alpine" => chalet_club,
        "ancient-egypt" => temple_club,
        "bayou" => plantation_club,
        "dinosaur-island" => dinosaur_club,
        "haunted" => haunted_club,
        "japanese-garden" => pagoda_club,
        "jungle-ruins" => jungle_club,
        "mediterranean" => villa_club,
        "moon-base" => moon_club,
        "nordic" => nordic_club,
        "outback" => homestead_club,
        "safari" => safari_club,
        "sugar-island" => gingerbread_club,
        "volcanic-islands" => volcano_club,
        _ => return None,
    })
}

/// The variants of `model` that are a world's clubhouse, after the ordinary ones (0..4).
pub const FIRST: usize = 100;

/// The variant of `super::super::model` for the clubhouse of a world, if it has one of its own.
pub fn variant(world: &str) -> Option<usize> {
    plan(world)?;
    LOOKS.iter().position(|l| l.world == world).map(|k| FIRST + k)
}

/// The clubhouse of a variant, if it is a world's.
pub(in crate::walk_models) fn model(variant: usize) -> Option<Build> {
    let l = LOOKS.get(variant.checked_sub(FIRST)?)?;
    Some(plan(l.world)?(l).trimmed())
}

/// Half the footprint's edge, a step inside it.
const EDGE: f32 = 33.0;

impl Build {
    /// A window box full of flowers under a window on a wall that faces +z, or +x or -x (`side`: 0, 1, -1).
    fn window_box(&mut self, at: V, side: i32, w: f32, col: Rgb) {
        let half = if side == 0 { [w * 0.5, 0.2, 0.25] } else { [0.25, 0.2, w * 0.5] };
        self.cuboid([at[0] - half[0], at[1] - 0.2, at[2] - half[2]], [at[0] + half[0], at[1] + 0.2, at[2] + half[2]], WOOD);
        let n = (w / 0.5).round() as i32;
        for k in 0..n {
            let o = (k as f32 + 0.5) / n as f32 * w - w * 0.5;
            let p = if side == 0 { [at[0] + o, at[1] + 0.35, at[2]] } else { [at[0], at[1] + 0.35, at[2] + o] };
            self.bud(p, 0.34, if k % 3 == 1 { PINK } else { col });
        }
    }

    /// A dome of plates: rows of white panels up to a cap of blue glass, a coloured band at its foot and round windows.
    fn plated_dome(&mut self, l: &Look, at: (f32, f32), r: f32, drum: f32, band: Rgb) {
        let glass = [0.36, 0.66, 0.92];
        self.drum(at, 0.0, r * 0.9, drum, r, l.wall);
        // (the band goes round the widest place)
        self.spun([at.0, drum - 0.45, at.1], &[(0.0, r + 0.12), (0.9, r + 0.12)], 32, band);
        let rows = 7;
        // (the small ones have fewer plates)
        let n = if r < 10.0 { 16 } else { 32 };
        let p: Vec<(f32, f32)> =
            (0..=rows).map(|k| (FRAC_PI_2 * k as f32 / rows as f32 * 0.94).sin_cos()).map(|(s, c)| (s * r * 0.92, c * r)).collect();
        lathe(&mut self.v, [at.0, drum, at.1], UP, &p, n, |i, j| {
            let odd = ((i * n as f32) as usize + j) % 2 == 1;
            if (3..6).contains(&j) {
                if odd {
                    glass
                } else {
                    scale(glass, 1.12)
                }
            } else {
                scale(l.wall, if odd { 0.95 } else { 1.0 })
            }
        });
        // the ribs between the plates, and the vent on top
        for i in 0..n / 2 {
            let a = TAU * i as f32 / (n / 2) as f32;
            let q: Vec<V> = p.iter().map(|&(y, r)| [at.0 + a.cos() * r * 1.004, drum + y, at.1 + a.sin() * r * 1.004]).collect();
            for w in q.windows(2) {
                rod(&mut self.v, w[0], w[1], 0.09, 0.09, 4, STEEL);
            }
        }
        let top = drum + p[rows].0;
        self.drum(at, top - 0.3, r * 0.13, top + 0.5, r * 0.11, STEEL);
        self.ball([at.0, top + 0.8, at.1], 0.35, RED);
        // the windows, warm
        let n = (r * 0.85) as usize;
        for i in 0..n {
            let a = TAU * (i as f32 + 0.5) / n as f32;
            let d = [a.cos(), 0.0, a.sin()];
            let c = [at.0 + d[0] * r * 0.955, drum * 0.52, at.1 + d[2] * r * 0.955];
            let s = (drum * 0.27).min(1.3);
            lathe(&mut self.v, c, d, &[(0.0, s * 1.25), (0.16, s * 1.25), (0.16, s)], 14, |_, _| STEEL);
            self.glass = true;
            let t = [-d[2], 0.0, d[0]];
            let face: Vec<V> = ring(0.0, 0.0, s, 14, 0.0)
                .into_iter()
                .map(|(u, h)| [c[0] + t[0] * u + d[0] * 0.18, c[1] + h, c[2] + t[2] * u + d[2] * 0.18])
                .collect();
            self.poly(&face, [at.0, c[1], at.1], [0.99, 0.86, 0.42]);
            self.glass = false;
        }
    }

    /// A stone lantern, its light lit.
    fn stone_lantern(&mut self, q: (f32, f32), k: f32) {
        self.drum(q, 0.0, 0.7 * k, 0.4 * k, 0.6 * k, STONE);
        self.drum(q, 0.4 * k, 0.3 * k, 1.8 * k, 0.3 * k, STONE);
        self.glass = true;
        self.cuboid([q.0 - 0.45 * k, 1.8 * k, q.1 - 0.45 * k], [q.0 + 0.45 * k, 2.6 * k, q.1 + 0.45 * k], LAMP);
        self.glass = false;
        self.step(q, 2.6 * k, 1.0 * k, 3.3 * k, 0.15 * k, STONE);
    }
}

/// The Swiss chalet: stone and white plaster under a timber storey, a great gable to the front with two balconies full of
/// geraniums, a terrace with parasols, and a bell turret on the ridge.
fn chalet_club(l: &Look) -> Build {
    let mut b = Build::default();
    let logs = rgb(150, 94, 52);
    let green = rgb(52, 110, 66);
    let p = house_palette(l, l.wall, l.trim, l.roof, 0);
    let (w, back, front) = (17.0, -25.0, 15.0);
    // the terrace in front, on a stone foot, and its steps
    let foot = 1.6;
    b.cuboid([-w - 1.0, -0.5, back - 1.0], [w + 1.0, foot, front], STONE);
    b.cuboid([-w - 3.0, -0.5, front], [w + 3.0, foot - 0.1, front + 9.5], STONE);
    b.pad(-w - 3.0, front, w + 3.0, front + 9.5, foot - 0.08, rgb(170, 116, 68));
    for k in 0..4 {
        b.cuboid(
            [-3.5, -0.5, front + 9.5 + 0.6 * k as f32],
            [3.5, foot * (1.0 - 0.25 * k as f32) - 0.1, front + 10.1 + 0.6 * k as f32],
            STONE,
        );
    }
    for (x0, x1) in [(-w - 3.0, -3.8), (3.8, w + 3.0)] {
        b.cuboid([x0, foot + 0.9, front + 9.1], [x1, foot + 1.1, front + 9.4], WOOD);
        let n = ((x1 - x0) / 0.8) as i32;
        for k in 0..=n {
            let x = x0 + (x1 - x0 - 0.16) * k as f32 / n as f32;
            b.cuboid([x, foot - 0.1, front + 9.18], [x + 0.16, foot + 0.9, front + 9.32], WOOD);
        }
        b.window_box([(x0 + x1) * 0.5, foot + 1.2, front + 9.5], 0, x1 - x0 - 1.0, RED);
    }
    // the ground floor
    let h1 = 5.0;
    let c = rect(-w, back, w, front);
    b.walls(&c, foot, foot + h1, l.wall);
    for (side, n) in [(0usize, 7), (1, 8), (2, 6), (3, 8)] {
        for i in 0..n {
            let along = (i as f32 + 0.5) / n as f32;
            if side == 2 && (i == 2 || i == 3) {
                continue;
            }
            b.window(&c, side, along, 1.7, foot + 1.6, foot + 3.6, &p);
            // green shutters
            let len = if side % 2 == 0 { 2.0 * w } else { front - back };
            for s in [-1.0, 1.0] {
                b.panel(&c, side, along + s * 1.5 / len, 0.85, foot + 1.5, foot + 3.7, 0.12, green);
            }
        }
    }
    b.panel(&c, 2, 0.5, 4.6, foot, foot + 3.7, 0.05, l.trim);
    b.panel(&c, 2, 0.5, 4.0, foot, foot + 3.4, 0.09, RED);
    b.glass_panel(&c, 2, 0.43, 1.3, foot + 1.5, foot + 3.0, 0.12, p.glass);
    b.glass_panel(&c, 2, 0.57, 1.3, foot + 1.5, foot + 3.0, 0.12, p.glass);
    // the timber storey, and the gable over it
    let (y1, h2) = (foot + h1, 4.4);
    let wood = Palette { wall: logs, ..p };
    b.walls(&c, y1, y1 + h2, logs);
    b.courses(&c, &[2.0 * w, front - back, 2.0 * w, front - back], y1, y1 + h2, &wood);
    for (side, n) in [(0usize, 6), (1, 8), (2, 6), (3, 8)] {
        for i in 0..n {
            b.window(&c, side, (i as f32 + 0.5) / n as f32, 1.5, y1 + 1.3, y1 + 3.2, &p);
        }
    }
    for i in 0..8 {
        let z = back + (front - back) * (i as f32 + 0.5) / 8.0;
        for s in [-1, 1] {
            b.window_box([s as f32 * (w + 0.35), y1 + 0.9, z], s, 2.0, RED);
            b.window_box([s as f32 * (w + 0.35), foot + 1.2, z], s, 2.0, RED);
        }
    }
    let (y2, rise) = (y1 + h2, 11.5);
    b.rect_roof(-w, back, w, front, y2, rise, 4.0, Roof::Gable, &wood);
    // (the roof's edge boards, and the stones that hold its shingles)
    for z in [back - 4.0, front + 4.0] {
        for s in [-1.0, 1.0] {
            beam(&mut b.v, [s * (w + 4.0), y2 - 0.2, z], [0.0, y2 + rise - 0.2, z], 0.4, 0.8, UP, rgb(204, 140, 78));
        }
    }
    for r in 1..4 {
        let t = r as f32 / 4.0;
        for k in 0..9 {
            let z = back - 2.0 + (front - back + 4.0) * k as f32 / 8.0;
            for s in [-1.0, 1.0] {
                b.ball([s * (w + 4.0) * (1.0 - t), y2 + rise * t + 0.15, z], 0.35, scale(STONE, 1.2));
            }
        }
    }
    // the balconies across the front
    for (y, half) in [(y1, w), (y1 + h2 + 0.3, 9.5)] {
        b.cuboid([-half, y - 0.25, front], [half, y, front + 2.6], WOOD);
        b.cuboid([-half, y + 0.95, front + 2.4], [half, y + 1.12, front + 2.6], l.trim);
        let n = (half * 2.0 / 0.55) as i32;
        for k in 0..=n {
            let x = -half + 0.1 + (half * 2.0 - 0.2) * k as f32 / n as f32;
            b.cuboid([x - 0.13, y, front + 2.44], [x + 0.13, y + 0.95, front + 2.56], if k % 2 == 0 { l.trim } else { logs });
        }
        b.window_box([0.0, y + 1.1, front + 2.8], 0, half * 2.0 - 0.6, RED);
    }
    let gable = rect(-w, front - 0.1, w, front);
    for x in [-0.12, 0.0, 0.12] {
        b.window(&gable, 2, 0.5 + x, 1.5, y2 + 1.4, y2 + 3.4, &p);
    }
    b.window(&gable, 2, 0.5, 1.3, y2 + 5.4, y2 + 7.0, &p);
    // chimneys and the bell turret
    let slate = rgb(100, 102, 110);
    for (x, z) in [(-8.5, -4.0), (8.5, -13.0)] {
        chimney(&mut b, x, z, y2 + 4.0, y2 + 11.0, STONE);
    }
    let t = (0.0, -6.0);
    let y3 = y2 + rise - 1.0;
    let tc = rect(t.0 - 2.4, t.1 - 2.4, t.0 + 2.4, t.1 + 2.4);
    b.prism(&tc, y3 - 2.0, y3 + 3.2, logs);
    for side in 0..4 {
        b.window(&tc, side, 0.5, 1.5, y3 + 1.0, y3 + 2.6, &p);
    }
    b.roof(&rect(t.0 - 3.3, t.1 - 3.3, t.0 + 3.3, t.1 + 3.3), y3 + 3.2, y3 + 8.6, 0.0, slate);
    rod(&mut b.v, [t.0, y3 + 8.4, t.1], [t.0, y3 + 9.8, t.1], 0.1, 0.06, 5, GOLD);
    b.ball([t.0, y3 + 9.9, t.1], 0.35, GOLD);
    // the parasols, the firs at the corners and the flower beds round the walls
    let red = Palette { awning: RED, frame: WHITE, trim: WOOD, ..p };
    for (x, z, col) in [(-23.5, 27.0, RED), (-13.0, 29.0, green), (13.0, 29.5, RED), (24.0, 26.5, green)] {
        b.parasol(x, z, &Palette { awning: col, ..red });
    }
    for (x, z, h) in [(-28.0, -26.0, 17.0), (28.0, -27.0, 14.0), (-29.0, 17.0, 11.0), (29.0, 19.0, 12.0), (27.5, -8.0, 9.0)] {
        fir(&mut b, x, z, h, false);
    }
    for k in 0..36 {
        let z = back + (front - back) * (k / 2) as f32 / 17.0;
        let x = if k % 2 == 0 { -w - 3.0 } else { w + 3.0 };
        b.shrub(x, z, 0.7, &Palette { leaf: rgb(84, 140, 70), ..p }, false);
        b.ball([x + 0.2, 1.1, z + 0.5], 0.4, [RED, YELLOW, BLUE, PINK][k % 4]);
    }
    b
}

/// The Kyoto pavilion: two storeys under great sweeping tiled roofs, paper screens between dark posts, a red veranda, and a
/// porch on red pillars behind two stone lanterns.
fn pagoda_club(l: &Look) -> Build {
    let mut b = Build::default();
    let dark = rgb(70, 48, 36);
    let red = rgb(204, 48, 34);
    let tile = scale(l.roof, 0.92);
    let screen = Palette { frame: dark, glass: rgb(250, 240, 210), ..house_palette(l, l.wall, dark, tile, 2) };
    let back = -3.0;
    // the stone terrace and the red veranda over it
    b.cuboid([-25.0, -0.5, back - 25.0], [25.0, 0.7, back + 25.0], scale(STONE, 1.05));
    let deck = rect(-21.0, back - 21.0, 21.0, back + 21.0);
    b.prism(&deck, 0.7, 1.7, dark);
    b.cap(&deck, 1.72, true, rgb(140, 92, 58));
    for side in 0..4 {
        let (p, q) = (deck[side], deck[(side + 1) % 4]);
        let n = 14;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            if side == 2 && (t - 0.5).abs() < 0.12 {
                continue;
            }
            let (x, z) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
            b.cuboid([x - 0.16, 1.7, z - 0.16], [x + 0.16, 3.1, z + 0.16], red);
        }
        let gaps: &[(f32, f32)] = if side == 2 { &[(0.0, 0.4), (0.6, 1.0)] } else { &[(0.0, 1.0)] };
        for &(t0, t1) in gaps {
            for y in [2.25, 2.95] {
                let at = |t: f32| [p.0 + (q.0 - p.0) * t, y, p.1 + (q.1 - p.1) * t];
                beam(&mut b.v, at(t0), at(t1), 0.2, 0.2, UP, red);
            }
        }
    }
    // the storeys: paper screens between posts, each under its roof
    let mut y = 1.7;
    for (k, &(w, h, n)) in [(17.5, 5.4, 9usize), (11.5, 3.6, 7)].iter().enumerate() {
        let c = rect(-w, back - w, w, back + w);
        b.walls(&c, y, y + h, l.wall);
        for side in 0..4 {
            for i in 0..n {
                let along = (i as f32 + 0.5) / n as f32;
                if k == 0 && side == 2 && i == n / 2 {
                    b.panel(&c, side, along, 3.2, y, y + 3.9, 0.06, red);
                    b.panel(&c, side, along, 0.12, y, y + 3.9, 0.1, dark);
                    continue;
                }
                let pw = 2.0 * w / n as f32;
                b.glass_panel(&c, side, along, pw - 0.5, y + 0.8, y + h - 0.9, 0.06, screen.glass);
                b.panel(&c, side, along, pw - 0.5, y, y + 0.75, 0.06, dark);
                for q in [-0.17, 0.17] {
                    b.panel(&c, side, along + q * (pw - 0.5) / (2.0 * w), 0.08, y + 0.8, y + h - 0.9, 0.09, dark);
                }
                for q in [0.33, 0.66] {
                    let m = y + 0.8 + (h - 1.7) * q;
                    b.panel(&c, side, along, pw - 0.5, m, m + 0.08, 0.09, dark);
                }
            }
            for i in 0..=n {
                let (p, q, t) = (c[side], c[(side + 1) % 4], i as f32 / n as f32);
                let (x, z) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                b.cuboid([x - 0.22, y, z - 0.22], [x + 0.22, y + h, z + 0.22], dark);
            }
        }
        y += h;
        let (r, top, rise) = if k == 0 { (w + 6.0, 11.8, 5.2) } else { (w + 5.0, 5.2, 4.8) };
        tiled_roof(&mut b, (0.0, back), y, r, top, rise, tile);
        y += rise;
    }
    // the top roof ends in a gabled ridge, with gold at its ends
    let g = 5.2;
    b.rect_roof(-g, back - g, g, back + g, y - 0.3, 4.6, 0.5, Roof::Gable, &Palette { roof: tile, wall: l.wall, ..screen });
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [0.0, y + 4.4, back], [s * (g + 1.0), y + 4.8, back], 0.6, 0.7, UP, scale(tile, 0.7));
        b.ball([s * (g + 1.0), y + 5.3, back], 0.55, GOLD);
    }
    // the porch: four red pillars under a roof of its own, and a small gable on the great roof behind it
    let z = back + 24.5;
    for (x, q) in [(-5.0, z + 2.0), (5.0, z + 2.0), (-5.0, z - 4.0), (5.0, z - 4.0)] {
        b.drum((x, q), 0.6, 0.75, 1.1, 0.7, STONE);
        rod(&mut b.v, [x, 1.0, q], [x, 6.6, q], 0.48, 0.44, 10, red);
    }
    b.cuboid([-5.6, 5.8, z + 1.6], [5.6, 6.5, z + 2.4], red);
    tiled_roof(&mut b, (0.0, z - 1.0), 6.6, 7.0, 1.0, 3.0, tile);
    b.ball([0.0, 10.1, z - 1.0], 0.5, GOLD);
    let q = back + 17.5;
    b.rect_roof(-3.4, q - 6.0, 3.4, q + 1.0, 8.6, 4.2, 1.0, Roof::Gable, &Palette { roof: tile, wall: dark, ..screen });
    b.ball([0.0, 13.3, q + 1.9], 0.5, GOLD);
    // the steps and the lanterns
    for k in 0..4 {
        b.cuboid([-4.6, -0.5, z + 3.0 + k as f32 * 0.8], [4.6, 1.5 - 0.38 * k as f32, z + 3.8 + k as f32 * 0.8], scale(STONE, 1.1));
    }
    b.stone_lantern((-7.6, z + 5.0), 1.5);
    b.stone_lantern((7.6, z + 5.0), 1.5);
    // the garden
    let pink = Palette { leaf: rgb(248, 172, 200), ..screen };
    for (x, z, h) in [(-27.5, 17.0, 9.5), (27.0, 18.0, 10.0), (-26.5, -27.5, 8.5)] {
        b.tree(x, z, h, &pink);
    }
    b.tree(27.5, -27.0, 8.5, &Palette { leaf: rgb(60, 112, 48), ..screen });
    for k in 0..30 {
        let a = TAU * (k as f32 + 0.5) / 30.0;
        let e = 28.0 / a.cos().abs().max(a.sin().abs());
        let (x, z) = (e * a.cos(), e * a.sin() - 1.0);
        if z > 20.0 && x.abs() < 12.0 {
            continue;
        }
        let leaf = if k % 3 == 1 { rgb(228, 62, 128) } else { rgb(68, 122, 52) };
        b.shrub(x, z, 1.0 + 0.5 * hash(x, z), &Palette { leaf, ..screen }, false);
    }
    b
}

/// A square tiled roof (`tiled_rect`): half width `r` at its eaves and `w` at its top.
fn tiled_roof(b: &mut Build, at: (f32, f32), y: f32, r: f32, w: f32, h: f32, col: Rgb) {
    tiled_rect(b, at, y, (r, r), (w, w), h, col);
}

/// A hipped tiled roof that sags between its lifted corners, in rows of tiles: half widths `r` at its eaves (`y`) and `w`
/// at its top (`y + h`).
fn tiled_rect(b: &mut Build, at: (f32, f32), y: f32, r: (f32, f32), w: (f32, f32), h: f32, col: Rgb) {
    let (cols, rows) = (12, 7);
    let k = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    // `u` -1..1 along a side, `t` 0..1 up it: steeper to the top, and the eaves rise to the corners
    let at_ = |side: usize, u: f32, t: f32| -> V {
        let (p, q) = (k[side], k[(side + 1) % 4]);
        let s = (r.0 + (w.0 - r.0) * t, r.1 + (w.1 - r.1) * t);
        let (cx, cz) = ((p.0 + q.0) * 0.5, (p.1 + q.1) * 0.5);
        let (dx, dz) = ((q.0 - p.0) * 0.5, (q.1 - p.1) * 0.5);
        let lift = h * 0.32 * u.abs().powi(3) * (1.0 - t).powi(2);
        [at.0 + (cx + dx * u) * s.0, y + h * (0.62 * t + 0.38 * t * t) + lift, at.1 + (cz + dz * u) * s.1]
    };
    let inside = [at.0, y - r.0.max(r.1), at.1];
    for side in 0..4 {
        for i in 0..cols {
            let (u0, u1) = (-1.0 + 2.0 * i as f32 / cols as f32, -1.0 + 2.0 * (i + 1) as f32 / cols as f32);
            for j in 0..rows {
                let (t0, t1) = (j as f32 / rows as f32, (j + 1) as f32 / rows as f32);
                let c = scale(col, if j % 2 == 0 { 1.0 } else { 0.9 });
                b.poly(&[at_(side, u0, t0), at_(side, u1, t0), at_(side, u1, t1)], inside, c);
                b.poly(&[at_(side, u0, t0), at_(side, u1, t1), at_(side, u0, t1)], inside, c);
            }
            // the eaves' edge and their underside
            let (p, q) = (at_(side, u0, 0.0), at_(side, u1, 0.0));
            beam(&mut b.v, p, q, 0.3, 0.45, UP, scale(col, 0.7));
            b.poly(&[p, q, [at.0, y + h * 0.2, at.1]], [at.0, y + 40.0, at.1], rgb(120, 78, 52));
        }
        for j in 0..rows {
            let (t0, t1) = (j as f32 / rows as f32, (j + 1) as f32 / rows as f32);
            beam(&mut b.v, at_(side, -1.0, t0), at_(side, -1.0, t1), 0.5, 0.5, UP, scale(col, 0.72));
        }
    }
    b.cap(&rect(at.0 - w.0, at.1 - w.1, at.0 + w.0, at.1 + w.1), y + h, true, col);
}

/// The Moon base: a great plated dome and two small ones on a fenced lawn, a control tower, a porch like a saucer over the
/// door (to -x), and solar panels.
fn moon_club(l: &Look) -> Build {
    let mut b = Build::default();
    let grass = rgb(70, 190, 78);
    let kerb = scale(STEEL, 1.3);
    b.cuboid([-EDGE, -0.5, -EDGE], [EDGE, 0.3, EDGE], kerb);
    b.pad(-EDGE + 1.0, -EDGE + 1.0, EDGE - 1.0, EDGE - 1.0, 0.32, grass);
    // a low white fence with blue lamps on its posts, open at the way in
    let n = 12;
    let fence = rect(-EDGE + 1.2, -EDGE + 1.2, EDGE - 1.2, EDGE - 1.2);
    let door = -4.0;
    for side in 0..4 {
        let (p, q) = (fence[side], fence[(side + 1) % 4]);
        let at = |t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
        for k in 0..n {
            let (a, c) = (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32));
            b.cuboid([a.0 - 0.14, 0.3, a.1 - 0.14], [a.0 + 0.14, 1.7, a.1 + 0.14], l.wall);
            b.ball([a.0, 1.9, a.1], 0.28, [0.45, 0.86, 0.95]);
            if side == 3 && ((a.1 + c.1) * 0.5 - door).abs() < 5.5 {
                continue;
            }
            for y in [0.8, 1.35] {
                beam(&mut b.v, [a.0, y, a.1], [c.0, y, c.1], 0.1, 0.12, UP, l.wall);
            }
        }
    }
    // the chequered way in, under its saucer
    let (x0, x1) = (-EDGE, -13.0);
    let tiles = 8;
    for i in 0..tiles {
        for j in 0..4 {
            let (x, z) = (x0 + (x1 - x0) * i as f32 / tiles as f32, door - 5.0 + 2.5 * j as f32);
            let col = if (i + j) % 2 == 0 { l.wall } else { BLACK };
            b.pad(x, z, x + (x1 - x0) / tiles as f32, z + 2.5, 0.36, col);
        }
    }
    let s = (-20.5, door);
    for (dx, dz) in [(-4.5, -4.0), (-4.5, 4.0)] {
        rod(&mut b.v, [s.0 + dx, 0.3, s.1 + dz], [s.0 + dx * 0.9, 6.4, s.1 + dz * 0.9], 0.3, 0.24, 8, l.wall);
        b.ball([s.0 + dx, 0.6, s.1 + dz], 0.55, l.trim);
    }
    b.spun([s.0, 6.0, s.1], &[(0.0, 0.0), (0.2, 5.0), (0.8, 7.6), (1.2, 7.6), (1.9, 4.6), (2.3, 0.0)], 28, l.wall);
    b.spun([s.0, 6.78, s.1], &[(0.0, 7.72), (0.45, 7.72)], 28, l.trim);
    // the domes
    let main = (5.0, 5.0);
    b.plated_dome(l, main, 18.5, 5.4, l.trim);
    b.plated_dome(l, (-13.0, -21.0), 9.5, 4.0, l.roof);
    b.plated_dome(l, (-15.5, 21.0), 8.0, 3.6, l.roof);
    // the great dome's airlock, a tunnel to the way in
    b.cuboid([-16.0, 0.3, door - 3.2], [-10.0, 5.2, door + 3.2], l.wall);
    b.cuboid([-16.3, 0.3, door - 3.4], [-15.9, 5.4, door + 3.4], l.trim);
    b.glass = true;
    b.cuboid([-16.42, 0.4, door - 2.4], [-16.3, 4.4, door + 2.4], [0.56, 0.84, 0.98]);
    b.glass = false;
    b.cuboid([-16.5, 0.4, door - 0.12], [-16.4, 4.4, door + 0.12], STEEL);
    // the control tower: a shaft, its bright windows all round under a round roof, a dish and a red light on top
    let t = (20.0, -21.5);
    b.drum(t, 0.0, 4.2, 1.2, 3.6, STEEL);
    b.drum(t, 1.2, 3.2, 24.0, 2.8, l.wall);
    for y in [6.0, 20.0] {
        b.drum(t, y, 3.4, y + 0.8, 3.4, l.trim);
    }
    for y in [10.0, 13.0, 16.0] {
        b.drum(t, y, 3.12, y + 0.12, 3.12, STEEL);
    }
    b.spun([t.0, 23.0, t.1], &[(0.0, 2.8), (1.8, 7.0)], 28, l.wall);
    b.glass = true;
    b.spun([t.0, 24.8, t.1], &[(0.0, 7.0), (2.4, 8.4)], 28, [0.99, 0.86, 0.42]);
    b.glass = false;
    for k in 0..14 {
        let (s, c) = (TAU * k as f32 / 14.0).sin_cos();
        rod(&mut b.v, [t.0 + c * 7.05, 24.8, t.1 + s * 7.05], [t.0 + c * 8.45, 27.2, t.1 + s * 8.45], 0.12, 0.12, 4, STEEL);
    }
    let cap = [(0.0, 8.6), (0.9, 8.5), (2.4, 7.4), (3.8, 5.0), (4.6, 2.0), (4.7, 0.0)];
    lathe(&mut b.v, [t.0, 27.2, t.1], UP, &cap, 28, |i, j| scale(l.wall, if ((i * 28.0) as usize + j) % 2 == 1 { 0.94 } else { 1.0 }));
    rod(&mut b.v, [t.0, 31.5, t.1], [t.0, 35.6, t.1], 0.14, 0.08, 5, STEEL);
    b.ball([t.0, 35.8, t.1], 0.4, RED);
    let axis = norm([-0.6, 0.5, 0.6]);
    lathe(
        &mut b.v,
        [t.0 - 1.8, 32.2, t.1 + 1.2],
        axis,
        &[(0.0, 0.0), (0.3, 1.3), (0.9, 2.2), (0.95, 2.1), (0.4, 1.2), (0.1, 0.0)],
        18,
        |_, _| l.trim,
    );
    // the solar panels
    for (x, z) in [(27.0, 17.0), (27.0, 26.0)] {
        rod(&mut b.v, [x, 0.3, z], [x, 3.6, z], 0.25, 0.2, 6, STEEL);
        let (hx, hy, hz) = (2.4, 2.4, 3.6);
        let q = |a: f32, c: f32, o: f32| [x + a * hx + o * 0.7, 3.8 - a * hy + o * 0.7, z + c * hz];
        b.sheet(&[q(-1.0, -1.0, 0.0), q(1.0, -1.0, 0.0), q(1.0, 1.0, 0.0), q(-1.0, 1.0, 0.0)], l.wall);
        for i in 0..4 {
            for j in 0..5 {
                let (a0, c0) = (-0.94 + 0.48 * i as f32, -0.95 + 0.385 * j as f32);
                let f = [(a0, c0), (a0 + 0.44, c0), (a0 + 0.44, c0 + 0.355), (a0, c0 + 0.355)].map(|(a, c)| q(a, c, 0.08));
                b.poly(&f, [x - 5.0, 0.0, z], rgb(40, 66, 140));
            }
        }
    }
    // plants, round lamps and a flag
    let p = planting(l);
    for (k, &(x, z)) in
        [(-27.0, 9.0), (-27.5, -15.0), (-26.0, 13.0), (-3.0, 27.5), (3.0, 28.5), (28.0, -8.0), (-1.0, -27.0), (4.0, -25.0), (-28.0, 28.0)]
            .iter()
            .enumerate()
    {
        b.shrub(x, z, 1.4 + 0.5 * hash(x, z), &p, k % 2 == 0);
    }
    for (x, z) in [(-29.0, door - 7.0), (-29.0, door + 7.0), (12.0, 28.5), (28.0, 2.0)] {
        rod(&mut b.v, [x, 0.3, z], [x, 4.4, z], 0.14, 0.12, 6, STEEL);
        b.glass = true;
        b.ball([x, 4.9, z], 0.65, [0.99, 0.92, 0.55]);
        b.glass = false;
    }
    rod(&mut b.v, [-29.0, 0.3, -28.5], [-29.0, 9.0, -28.5], 0.12, 0.08, 6, WHITE);
    b.sheet(&[[-29.0, 9.0, -28.5], [-29.0, 6.6, -28.5], [-25.6, 7.6, -28.5]], l.trim);
    b
}

impl Build {
    /// A building whose walls lean in as they rise (a temple's): a rectangle at `y0`, `lean` smaller all round at `y1`.
    fn leaning(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y0: f32, y1: f32, lean: f32, col: Rgb) {
        let (lo, hi) = (rect(x0, z0, x1, z1), rect(x0 + lean, z0 + lean, x1 - lean, z1 - lean));
        let inside = [(x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5];
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.poly(&[[lo[i].0, y0, lo[i].1], [lo[j].0, y0, lo[j].1], [hi[j].0, y1, hi[j].1], [hi[i].0, y1, hi[i].1]], inside, col);
        }
        self.cap(&hi, y1, true, col);
    }

    /// Plain walls round a rectangle with rows of windows about `step` metres apart.
    fn rooms(&mut self, r: [f32; 4], y0: f32, storeys: usize, sh: f32, step: f32, p: &Palette) -> Vec<(f32, f32)> {
        let c = rect(r[0], r[1], r[2], r[3]);
        self.prism(&c, y0, y0 + storeys as f32 * sh, p.wall);
        for side in 0..4 {
            let len = if side % 2 == 0 { r[2] - r[0] } else { r[3] - r[1] };
            let n = (len / step).round().max(1.0) as usize;
            for s in 0..storeys {
                let y = y0 + sh * s as f32;
                for i in 0..n {
                    self.window(&c, side, (i as f32 + 0.5) / n as f32, 1.5, y + sh * 0.3, y + sh * 0.76, p);
                }
            }
        }
        c
    }

    /// Double doors on a wall's middle.
    fn doors(&mut self, c: &[(f32, f32)], side: usize, y: f32, w: f32, h: f32, frame: Rgb, col: Rgb) {
        self.panel(c, side, 0.5, w + 0.8, y, y + h + 0.4, 0.1, frame);
        self.panel(c, side, 0.5, w, y, y + h, 0.14, col);
        self.panel(c, side, 0.5, 0.1, y, y + h, 0.17, frame);
    }

    /// Steps down to the front (+z) from height `y` at `z`, `w` wide.
    fn stairs(&mut self, x: f32, z: f32, w: f32, y: f32, col: Rgb) {
        let n = (y / 0.32).ceil() as usize;
        for k in 0..n {
            let h = y * (1.0 - k as f32 / n as f32);
            self.cuboid([x - w * 0.5, -0.5, z + 0.55 * k as f32], [x + w * 0.5, h, z + 0.55 * (k + 1) as f32], col);
        }
    }

    /// Shrubs and flowers round the lot's edge, but for the way in at the front.
    fn border(&mut self, e: f32, n: usize, gap: f32, cols: &[Rgb], p: &Palette) {
        for k in 0..n {
            let a = TAU * (k as f32 + 0.5) / n as f32;
            let s = e / a.cos().abs().max(a.sin().abs());
            let (x, z) = (s * a.cos(), s * a.sin());
            if z > e - 1.0 && x.abs() < gap {
                continue;
            }
            let (r, col) = (0.9 + 0.5 * hash(x, z), cols[k % cols.len()]);
            // (green ones are plain, any other colour is that of the flowers on a green one)
            if col[1] > col[0] && col[1] > col[2] {
                self.shrub(x, z, r, &Palette { leaf: col, ..*p }, false);
                continue;
            }
            self.shrub(x, z, r, &Palette { leaf: rgb(74, 122, 54), ..*p }, false);
            for i in 0..9 {
                let (a, v) = (i as f32 * 2.4, 0.25 + 0.7 * (i as f32 + 0.5) / 9.0);
                let q = r * (1.0 - v * v).sqrt() * 1.05;
                self.bud([x + a.cos() * q, r * (0.75 + v * 0.85), z + a.sin() * q], r * 0.24, col);
            }
        }
    }

    /// A burning bowl on a stand.
    fn fire_bowl(&mut self, x: f32, z: f32, col: Rgb) {
        self.drum((x, z), 0.0, 0.5, 1.6, 0.35, col);
        self.drum((x, z), 1.6, 0.45, 2.1, 0.85, col);
        self.glass = true;
        self.spun([x, 2.1, z], &[(0.0, 0.7), (0.6, 0.6), (1.8, 0.0)], 8, [1.0, 0.62, 0.16]);
        self.glass = false;
    }

    /// Half an ellipsoid of plates, coloured by `paint` (round, up).
    fn shell(&mut self, c: V, r: V, paint: impl Fn(usize, usize) -> Rgb) {
        let (nu, nv) = (30, 9);
        let at = |i: usize, j: usize| {
            let (u, v) = (TAU * i as f32 / nu as f32, FRAC_PI_2 * j as f32 / nv as f32);
            let d = [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()];
            ([c[0] + d[0] * r[0], c[1] + d[1] * r[1], c[2] + d[2] * r[2]], norm([d[0] / r[0], d[1] / r[1], d[2] / r[2]]))
        };
        for i in 0..nu {
            for j in 0..nv {
                let col = paint(i, j);
                let [p, q, s, t] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)].map(|(p, n)| vert(p, n, col));
                self.v.extend([p, q, s]);
                if j + 1 < nv {
                    self.v.extend([p, s, t]);
                }
            }
        }
        // (its edge seen from below)
        let edge = ring(0.0, 0.0, 1.0, nu, 0.0).into_iter().map(|(x, z)| (c[0] + x * r[0], c[2] + z * r[2])).collect::<Vec<_>>();
        self.cap(&edge, c[1], false, scale(paint(0, 0), 0.55));
    }

    /// A long thatched roof, rounded at its ends: its eaves an oval of half sizes `rx` and `rz`, its ridge `ridge` either way.
    fn long_thatch(&mut self, at: (f32, f32), y: f32, (rx, rz): (f32, f32), ridge: f32, h: f32, col: Rgb) {
        let (rows, n) = (7, 28);
        let p = |t: f32, i: usize, out: f32| {
            let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
            let k = (1.0 - t).max(0.0).powf(0.8);
            [at.0 + c * (ridge + (rx - ridge + out) * k), y + h * t, at.1 + s * (rz + out) * k]
        };
        for r in 0..rows {
            let (t0, t1) = (r as f32 / rows as f32, (r + 1) as f32 / rows as f32);
            let c = scale(col, 1.0 - 0.1 * (r % 2) as f32);
            for i in 0..n {
                let inside = [at.0, y - 2.0, at.1];
                let (a, b, cc, d) = (p(t0, i, 0.5), p(t0, i + 1, 0.5), p(t1, i + 1, 0.0), p(t1, i, 0.0));
                self.poly(&[a, b, cc, d], inside, c);
                // (each row's shaggy foot)
                let down = |q: V| [q[0], q[1] - 0.45, q[2]];
                self.poly(&[a, b, down(b), down(a)], inside, scale(col, 0.78));
            }
        }
        let edge: Vec<(f32, f32)> = (0..n).map(|i| p(0.0, i, 0.5)).map(|q| (q[0], q[2])).collect();
        self.cap(&edge, y - 0.4, false, scale(col, 0.5));
        rod(&mut self.v, [at.0 - ridge - 0.6, y + h, at.1], [at.0 + ridge + 0.6, y + h, at.1], 0.45, 0.45, 8, scale(col, 0.55));
    }

    /// A flat-topped acacia.
    fn acacia(&mut self, x: f32, z: f32, h: f32) {
        let bark = rgb(120, 92, 62);
        rod(&mut self.v, [x, 0.0, z], [x + 0.3, h * 0.55, z], 0.4, 0.28, 7, bark);
        for (dx, dz) in [(-2.2, 0.4), (2.0, -0.8), (0.4, 2.0)] {
            rod(&mut self.v, [x + 0.3, h * 0.5, z], [x + dx, h * 0.88, z + dz], 0.22, 0.12, 5, bark);
            self.egg([x + dx, h * 0.92, z + dz], [2.7, 0.8, 2.4], rgb(112, 128, 58));
        }
        self.egg([x, h, z], [3.2, 0.9, 3.0], rgb(126, 142, 66));
    }

    /// A tree of a few wide crowns on a forked trunk.
    fn spreading(&mut self, x: f32, z: f32, h: f32, bark: Rgb, leaf: Rgb, fruit: Option<Rgb>) {
        rod(&mut self.v, [x, 0.0, z], [x, h * 0.45, z], h * 0.05, h * 0.035, 7, bark);
        for k in 0..5 {
            let a = TAU * (k as f32 / 5.0 + hash(x, z));
            let c = [x + a.cos() * h * 0.2, h * (0.72 + 0.05 * (k % 2) as f32), z + a.sin() * h * 0.2];
            rod(&mut self.v, [x, h * 0.4, z], c, h * 0.026, h * 0.014, 5, bark);
            self.egg(c, [h * 0.2, h * 0.13, h * 0.2], scale(leaf, 0.86 + 0.06 * (k % 3) as f32));
            if let Some(col) = fruit {
                for q in 0..5 {
                    let b = TAU * q as f32 / 5.0 + k as f32;
                    self.ball([c[0] + b.cos() * h * 0.15, c[1] + h * 0.075, c[2] + b.sin() * h * 0.15], h * 0.045, col);
                }
            }
        }
        self.egg([x, h * 0.87, z], [h * 0.19, h * 0.13, h * 0.19], leaf);
    }

    /// This building, its front turned to -x: the overhead picture's lower left.
    fn to_the_left(self) -> Build {
        self.turned(-FRAC_PI_2)
    }
}

/// The temple on the Nile: two painted gate towers with their flagpoles, a court, and the hall behind with its gilded top;
/// obelisks and sphinxes stand by the steps.
fn temple_club(l: &Look) -> Build {
    let mut b = Build::default();
    let stone = rgb(246, 226, 184);
    let clay = rgb(198, 134, 84);
    let red = rgb(196, 62, 34);
    let teal = rgb(24, 152, 136);
    let p = Palette { awning: teal, frame: rgb(200, 96, 60), ..house_palette(l, stone, red, clay, 2) };
    b.cuboid([-30.0, -0.5, -29.0], [30.0, 0.9, 23.0], rgb(236, 200, 144));
    // the gate towers
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s < 0.0 { (-20.5, -3.6) } else { (3.6, 20.5) };
        b.leaning(x0, 8.0, x1, 17.0, 0.9, 15.4, 1.1, stone);
        b.cuboid([x0 + 0.5, 15.4, 8.5], [x1 - 0.5, 16.0, 16.5], stone);
        b.cuboid([x0 + 0.2, 16.0, 8.2], [x1 - 0.2, 16.6, 16.8], clay);
        b.leaning(x0 - 0.12, 7.88, x1 + 0.12, 17.12, 0.9, 2.1, 0.08, red);
        // a king painted on each
        let (x, z) = ((x0 + x1) * 0.5, 17.12);
        let at = |y: f32| z - (y - 0.9) * 0.076;
        // (each patch a little further out than the last, as they overlap)
        let mut out = 0.0;
        let mut paint = |cx: f32, w: f32, y0: f32, y1: f32, col: Rgb| {
            out += 0.05;
            let (z0, z1) = (at(y0) + out, at(y1) + out);
            let q = [[cx - w, y0, z0], [cx + w, y0, z0], [cx + w, y1, z1], [cx - w, y1, z1]];
            b.poly(&q, [cx, y0, 0.0], col);
        };
        let skin = rgb(166, 88, 48);
        paint(x - 0.8, 0.45, 3.0, 6.2, skin);
        paint(x + 0.8, 0.45, 3.0, 6.2, skin);
        paint(x, 1.4, 6.2, 7.8, WHITE);
        paint(x, 1.2, 7.8, 10.2, skin);
        paint(x + 1.9, 0.9, 8.6, 9.3, skin);
        paint(x, 0.8, 10.2, 11.5, skin);
        paint(x, 1.0, 11.3, 12.6, l.roof);
        paint(x, 1.5, 9.7, 10.2, GOLD);
        for dx in [-5.6, 5.6] {
            paint(x + dx * 0.95, 0.35, 3.2, 12.6, if dx < 0.0 { l.roof } else { teal });
        }
        for dx in [-4.0, 4.0] {
            let q = x + dx;
            rod(&mut b.v, [q, 0.9, 18.0], [q, 21.0, 17.0], 0.24, 0.16, 6, rgb(130, 66, 34));
            b.ball([q, 21.3, 17.0], 0.4, GOLD);
        }
    }
    // the gate between them, a winged sun over it
    b.cuboid([-3.8, 0.9, 9.5], [3.8, 11.0, 15.0], stone);
    b.cuboid([-4.0, 11.0, 9.2], [4.0, 11.8, 15.5], clay);
    b.cuboid([-3.6, 8.2, 14.9], [3.6, 9.8, 15.25], l.roof);
    b.ball([0.0, 9.0, 15.2], 0.75, GOLD);
    b.cuboid([-2.2, 0.9, 14.9], [2.2, 7.6, 15.1], BLACK);
    for s in [-1.0, 1.0] {
        b.cuboid([s * 2.7 - 0.5, 0.9, 14.9], [s * 2.7 + 0.5, 8.2, 15.4], teal);
        b.fire_bowl(s * 5.2, 19.6, GOLD);
    }
    // the court's walls and colonnade
    for s in [-1.0, 1.0] {
        b.cuboid([s * 17.5 - 1.2, 0.9, -9.0], [s * 17.5 + 1.2, 8.4, 9.0], rgb(230, 194, 140));
        b.cuboid([s * 15.5 - 3.0, 8.4, -9.0], [s * 15.5 + 3.4, 9.0, 9.0], clay);
        for k in 0..5 {
            let q = (s * 13.2, -6.5 + 3.4 * k as f32);
            b.drum(q, 0.9, 0.7, 7.4, 0.6, stone);
            b.drum(q, 3.0, 0.72, 4.0, 0.7, teal);
            b.drum(q, 7.4, 0.6, 8.4, 1.1, red);
        }
    }
    // the hall, its upper storey and the gold on top
    b.leaning(-21.0, -27.0, 21.0, -9.0, 0.9, 9.8, 0.7, stone);
    b.leaning(-21.1, -27.1, 21.1, -8.9, 0.9, 2.0, 0.08, red);
    let c = rect(-20.4, -26.4, 20.4, -9.6);
    for (side, n) in [(0usize, 7), (1, 3), (3, 3)] {
        for i in 0..n {
            b.window(&c, side, (i as f32 + 0.5) / n as f32, 1.6, 4.2, 7.4, &p);
        }
    }
    b.cuboid([-21.2, 9.8, -27.2], [21.2, 10.6, -8.8], stone);
    b.pad(-20.6, -26.6, 20.6, -9.4, 10.64, clay);
    let up = b.rooms([-10.5, -23.5, 10.5, -12.0], 10.6, 1, 6.0, 3.0, &p);
    for side in 0..4 {
        b.panel(&up, side, 0.5, if side % 2 == 0 { 20.8 } else { 11.3 }, 15.4, 16.1, 0.06, red);
    }
    b.cuboid([-11.2, 16.6, -24.2], [11.2, 17.4, -11.3], stone);
    b.pad(-10.6, -23.6, 10.6, -11.9, 17.44, clay);
    b.cuboid([-4.6, 17.4, -22.4], [4.6, 18.0, -13.2], l.roof);
    b.step((0.0, -17.8), 18.0, 4.0, 22.6, 0.05, GOLD);
    for s in [1usize, 3] {
        b.awning(&up, s, 8.0, 15.0, 5.5, 2.2, &p);
    }
    // the steps, the sphinxes and the obelisks
    b.stairs(0.0, 23.0, 12.0, 0.9, stone);
    for s in [-1.0, 1.0] {
        b.join(sphinx(l), (s * 10.0, 27.0), 0.0, 0.8);
        let q = (s * 27.0, 26.5);
        b.drum(q, 0.0, 2.6, 1.2, 2.4, stone);
        b.step(q, 1.2, 1.3, 15.0, 0.8, rgb(202, 110, 60));
        b.step(q, 15.0, 0.85, 17.0, 0.05, GOLD);
    }
    for (x, z, h) in [(26.5, 3.0, 12.0), (-26.0, -25.5, 14.0), (26.0, -25.5, 13.0)] {
        b.palm(x, z, h, &p);
    }
    b.border(31.5, 22, 32.0, &[rgb(70, 120, 48), RED, rgb(88, 134, 60), rgb(74, 98, 210)], &p);
    b.to_the_left()
}

/// The plantation house: white galleries on both floors all the way round, a great hipped roof with dormers and brick
/// chimneys, a belvedere on top, live oaks round it.
fn plantation_club(l: &Look) -> Build {
    let mut b = Build::default();
    let brick = rgb(166, 76, 58);
    let green = rgb(48, 84, 66);
    let p = Palette { door: green, ..house_palette(l, l.wall, WHITE, l.roof, 0) };
    let (e, w) = (22.5, 18.0);
    let foot = 1.4;
    b.cuboid([-e - 1.0, -0.5, -e - 1.0], [e + 1.0, foot, e + 1.0], brick);
    b.pad(-e, -e, e, e, foot + 0.03, rgb(176, 148, 116));
    let sh = 5.2;
    let c = rect(-w, -w, w, w);
    b.walls(&c, foot, foot + 2.0 * sh, l.wall);
    b.courses(&c, &[2.0 * w; 4], foot, foot + 2.0 * sh, &p);
    for side in 0..4 {
        for s in 0..2 {
            let y = foot + sh * s as f32;
            for i in 0..7 {
                if side == 2 && i == 3 {
                    continue;
                }
                let along = (i as f32 + 0.5) / 7.0;
                b.window(&c, side, along, 1.6, y + 0.9, y + 3.9, &p);
                for q in [-1.0, 1.0] {
                    b.panel(&c, side, along + q * 1.4 / (2.0 * w), 0.8, y + 0.8, y + 4.0, 0.1, green);
                }
            }
        }
    }
    b.doors(&c, 2, foot, 2.6, 3.4, WHITE, green);
    b.doors(&c, 2, foot + sh, 2.2, 3.2, WHITE, green);
    // the galleries
    let out = rect(-e, -e, e, e);
    let top = foot + 2.0 * sh;
    for (y, t) in [(foot + sh - 0.1, 0.45), (top, 0.7)] {
        for i in 0..4 {
            let (q, r) = (out[i], out[(i + 1) % 4]);
            beam(&mut b.v, [q.0, y - t * 0.5, q.1], [r.0, y - t * 0.5, r.1], 0.7, t, UP, WHITE);
        }
        b.cap(&out, y - 0.02, true, rgb(176, 148, 116));
        b.cap(&out, y - 0.2, false, rgb(214, 224, 226));
    }
    let n = 9;
    for i in 0..4 {
        let (q, r) = (out[i], out[(i + 1) % 4]);
        for k in 0..n {
            let t = k as f32 / n as f32;
            let (x, z) = (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
            b.drum((x, z), foot, 0.42, top - 0.6, 0.36, WHITE);
            for y in [foot, foot + sh] {
                b.cuboid([x - 0.55, y, z - 0.55], [x + 0.55, y + 0.4, z + 0.55], WHITE);
            }
        }
    }
    b.railing(&out, foot + sh, 5.0, None, WHITE);
    b.railing(&out, foot, 5.0, Some(2), WHITE);
    // the roof, its dormers and chimneys
    let (eave, rise) = (rect(-e - 1.6, -e - 1.6, e + 1.6, e + 1.6), 10.5);
    b.roof(&eave, top, top + rise, 0.19, l.roof);
    let dormers = Palette { roof: l.roof, ..p };
    for side in 0..4 {
        for x in [-10.0, 0.0, 10.0] {
            let mut d = Build::default();
            d.cuboid([-1.6, 0.0, -3.0], [1.6, 3.4, 1.0], l.wall);
            d.window(&rect(-1.6, -3.0, 1.6, 1.0), 2, 0.5, 1.4, 0.8, 2.9, &p);
            d.rect_roof(-1.6, -4.4, 1.6, 1.0, 3.4, 1.9, 0.4, Roof::Gable, &dormers);
            let a = FRAC_PI_2 * side as f32;
            let (s, cs) = a.sin_cos();
            let z = 17.5;
            b.join_at(d, [x * cs + z * s, top + 2.6, z * cs - x * s], a, 1.0);
        }
    }
    for (x, z) in [(-11.0, -11.0), (11.0, -11.0), (-11.0, 11.0), (11.0, 11.0)] {
        b.cuboid([x - 1.1, top + 4.0, z - 1.1], [x + 1.1, top + 11.5, z + 1.1], brick);
        b.cuboid([x - 1.4, top + 11.5, z - 1.4], [x + 1.4, top + 12.2, z + 1.4], WHITE);
        b.cuboid([x - 0.7, top + 12.2, z - 0.7], [x + 0.7, top + 13.0, z + 0.7], brick);
    }
    let y = top + rise;
    let deck = rect(-5.2, -5.2, 5.2, 5.2);
    b.prism(&deck, y - 0.6, y + 0.1, WHITE);
    b.railing(&deck, y + 0.1, 2.6, None, WHITE);
    let c = rect(-3.0, -3.0, 3.0, 3.0);
    b.prism(&c, y, y + 4.2, l.wall);
    for side in 0..4 {
        for along in [0.27, 0.73] {
            b.window(&c, side, along, 1.4, y + 1.0, y + 3.5, &p);
        }
    }
    b.roof(&rect(-4.0, -4.0, 4.0, 4.0), y + 4.2, y + 7.4, 0.0, l.roof);
    rod(&mut b.v, [0.0, y + 7.2, 0.0], [0.0, y + 11.6, 0.0], 0.12, 0.08, 6, WHITE);
    b.ball([0.0, y + 11.8, 0.0], 0.35, GOLD);
    // the front steps, the flowers and the oaks in their moss
    b.stairs(0.0, e + 1.0, 8.0, foot, brick);
    for s in [-1.0, 1.0] {
        b.cuboid([s * 4.6 - 0.6, -0.5, e + 1.0], [s * 4.6 + 0.6, foot + 0.6, e + 3.4], WHITE);
        b.glass = true;
        b.ball([s * 4.6, foot + 1.2, e + 2.9], 0.5, LAMP);
        b.glass = false;
    }
    b.border(26.4, 40, 6.5, &[rgb(222, 66, 126), rgb(72, 110, 58), WHITE, rgb(72, 110, 58)], &p);
    for (x, z) in [(28.0, 28.0), (-28.0, 27.5), (-28.0, -28.0)] {
        b.spreading(x, z, 14.0, rgb(98, 80, 66), rgb(62, 92, 52), None);
        for k in 0..12 {
            let a = TAU * k as f32 / 12.0;
            let (mx, mz) = (x + a.cos() * 4.4, z + a.sin() * 4.4);
            b.spun([mx, 6.4 + hash(mx, mz), mz], &[(0.0, 0.0), (2.6, 0.32)], 5, rgb(150, 160, 132));
        }
    }
    b.to_the_left()
}

/// The dinosaur: a scaly green roof with orange plates along its back, its head over the door and its paws either side,
/// with eggshells for summer houses.
fn dinosaur_club(l: &Look) -> Build {
    let mut b = Build::default();
    let skin = rgb(30, 146, 138);
    let light = rgb(74, 186, 154);
    let orange = rgb(238, 138, 44);
    let ivory = rgb(246, 238, 218);
    let p = Palette { frame: WHITE, awning: orange, ..planting(l) };
    b.pad(-EDGE + 2.0, -EDGE + 2.0, EDGE - 2.0, EDGE - 2.0, 0.12, l.pave);
    // the round walls under the shell
    let mid = (-1.0, -5.0);
    let n = 16;
    let oval: Vec<(f32, f32)> =
        ring(0.0, 0.0, 1.0, n, PI / n as f32).into_iter().map(|(x, z)| (mid.0 + x * 15.5, mid.1 + z * 18.5)).collect();
    b.walls(&oval, 0.0, 5.6, l.wall);
    for i in 0..n {
        let front = (oval[i].1 + oval[(i + 1) % n].1) * 0.5 > 11.0;
        if front {
            continue;
        }
        b.window(&oval, i, 0.5, 2.2, 1.4, 3.4, &p);
        b.awning(&oval, i, 5.0, 4.6, 2.2, 1.0, &p);
    }
    b.shell([mid.0, 4.8, mid.1], [18.0, 12.5, 21.0], |i, j| {
        let k = hash((i * 7 + j % 2) as f32, j as f32 * 3.1);
        if k > 0.82 {
            light
        } else {
            scale(skin, 0.86 + 0.24 * k)
        }
    });
    // the plates along its back, in two rows
    for k in 0..7 {
        let z = mid.1 - 15.5 + 5.0 * k as f32;
        let t = (z - mid.1) / 21.0;
        let s = 1.0 - 0.6 * t.abs();
        for (row, x) in [(-1.0, mid.0 - 1.4), (1.0, mid.0 + 1.4)] {
            let z = z + row * 1.1;
            let y = 4.8 + 12.5 * (1.0 - ((z - mid.1) / 21.0).powi(2)).max(0.0).sqrt() - 0.8;
            let h = 5.6 * s;
            let q = [[x, y, z - 1.2 * s], [x, y, z + 1.2 * s], [x, y + h * 0.6, z + 2.1 * s], [x, y + h, z], [x, y + h * 0.6, z - 2.1 * s]];
            for d in [-0.18, 0.18] {
                let q: Vec<V> = q.iter().map(|q| add(*q, [d, 0.0, 0.0])).collect();
                b.poly(&q, [x - d * 9.0, y, z], if d * row > 0.0 { orange } else { scale(orange, 0.85) });
            }
        }
    }
    // its neck and head, looking out over the front
    let hx = 6.0;
    b.chain(&[([1.0, 9.5, 8.0], 5.2), ([4.0, 11.5, 13.5], 4.2), ([hx, 12.0, 18.5], 3.4)], skin);
    b.egg([hx, 12.0, 21.5], [3.4, 2.9, 5.0], skin);
    b.egg([hx, 10.8, 24.6], [2.5, 1.9, 4.2], light);
    b.egg([hx, 11.7, 24.8], [2.6, 1.7, 4.4], skin);
    for s in [-1.0, 1.0] {
        b.ball([hx + s * 2.5, 13.8, 21.8], 1.25, WHITE);
        b.ball([hx + s * 3.1, 14.0, 22.5], 0.65, BLACK);
        b.ball([hx + s * 0.9, 12.7, 28.4], 0.35, BLACK);
        for k in 0..4 {
            b.spun([hx + s * (2.2 - 0.3 * k as f32), 9.3, 23.6 + 1.2 * k as f32], &[(0.0, 0.0), (0.9, 0.3)], 5, ivory);
        }
        // a leg and its claws
        let (x, z) = (hx * 0.4 + s * 14.0, 21.0);
        b.chain(&[([s * 9.0 + 1.0, 8.5, 7.0], 4.0), ([x - s * 1.0, 6.0, 14.0], 2.9), ([x, 1.3, z], 1.7)], skin);
        b.egg([x, 0.8, z + 1.8], [2.3, 1.0, 3.0], skin);
        for q in [-1.4, 0.0, 1.4] {
            b.chain(&[([x + q, 0.8, z + 4.0], 0.55), ([x + q, 0.35, z + 5.4], 0.12)], ivory);
        }
    }
    for k in 0..4 {
        let (y, z) = (17.0 - 0.9 * k as f32, 12.0 + 3.0 * k as f32);
        let x = 3.0 + 1.0 * k as f32;
        b.spun([x, y - 1.6, z], &[(0.0, 0.9), (2.6 - 0.3 * k as f32, 0.0)], 5, orange);
    }
    // the tail, round the back
    b.chain(&[([-3.0, 6.0, -21.0], 3.6), ([-8.0, 3.0, -27.0], 2.2), ([-15.0, 1.4, -29.0], 1.3), ([-21.0, 0.9, -27.0], 0.4)], skin);
    // the door, a cave mouth between its paws
    b.cuboid([-3.4, 0.0, 12.0], [3.4, 6.0, 14.4], l.wall);
    b.cuboid([-2.2, 0.0, 14.3], [2.2, 4.6, 14.6], rgb(56, 40, 34));
    for s in [-1.0, 1.0] {
        b.cuboid([s * 2.7 - 0.5, 0.0, 14.2], [s * 2.7 + 0.5, 5.0, 14.9], WHITE);
    }
    b.cuboid([-3.4, 4.6, 14.2], [3.4, 5.6, 15.0], WHITE);
    // the eggs: summer houses with a door in them
    for (x, z, r) in [(25.0, 4.0, 4.4), (-24.5, 15.0, 4.0)] {
        b.egg([x, r, z], [r, r * 1.35, r], ivory);
        for k in 0..9 {
            let a = k as f32 * 2.1;
            let y = r * (0.9 + 0.14 * k as f32);
            let q = r * (1.0 - ((y - r) / (r * 1.35)).powi(2)).max(0.0).sqrt() * 0.96;
            b.egg([x + a.cos() * q, y, z + a.sin() * q], [r * 0.13; 3], rgb(206, 182, 146));
        }
        b.egg([x, 1.2, z + r * 0.8], [1.6, 2.6, 1.0], rgb(66, 48, 38));
    }
    for (x, z, col) in [(-15.5, 26.0, orange), (-22.0, 24.5, skin), (22.0, 27.0, skin)] {
        b.parasol(x, z, &Palette { awning: col, trim: WOOD, ..p });
    }
    for (x, z) in [(-7.0, 28.0), (13.0, 30.0)] {
        rod(&mut b.v, [x, 0.0, z], [x, 3.6, z], 0.16, 0.14, 6, WOOD);
        b.glass = true;
        b.ball([x, 4.1, z], 0.65, LAMP);
        b.glass = false;
    }
    for (x, z, h) in [(-26.0, -14.0, 12.0), (26.5, 20.0, 7.0), (24.0, -12.0, 9.0), (-26.0, 26.0, 7.0)] {
        b.palm(x, z, h, &p);
    }
    b.spreading(24.0, -25.0, 15.0, rgb(126, 84, 48), rgb(240, 186, 40), None);
    b.border(31.0, 34, 14.0, &[rgb(92, 156, 62), rgb(48, 140, 98), rgb(226, 150, 170)], &p);
    b
}

/// What makes the haunted manor and the gingerbread house, which share a plan, look as they do.
struct Manor {
    wall: Rgb,
    trim: Rgb,
    roof: Rgb,
    lawn: Rgb,
    tower: Rgb,
    door: Rgb,
    chimney: Rgb,
    candy: bool,
}

/// A manor of two storeys under a steep roof with a flat top, a gabled wing at the front, a round tower beside it, and a
/// porch between the two.
fn manor(l: &Look, m: &Manor, panes: &[Rgb]) -> Build {
    let mut b = Build::default();
    let p = Palette { frame: m.trim, ..house_palette(l, m.wall, m.trim, m.roof, if m.candy { 2 } else { 0 }) };
    let e = EDGE - 1.0;
    b.cuboid([-e, -0.5, -e], [e, 0.5, e], if m.candy { m.trim } else { STONE });
    b.pad(-e + 0.8, -e + 0.8, e - 0.8, e - 0.8, 0.53, m.lawn);
    b.cuboid([-6.5, -0.5, 6.0], [2.5, 0.6, e + 0.8], if m.candy { rgb(240, 214, 150) } else { rgb(132, 128, 138) });
    let foot = 0.5;
    let sh = 6.0;
    // walls with corner posts, a band between the floors, and lit windows
    let body = |b: &mut Build, r: [f32; 4], ways: &[usize]| {
        let c = rect(r[0], r[1], r[2], r[3]);
        b.walls(&c, foot, foot + 2.0 * sh, m.wall);
        if !m.candy {
            b.courses(&c, &[r[2] - r[0], r[3] - r[1], r[2] - r[0], r[3] - r[1]], foot, foot + 2.0 * sh, &p);
        }
        for &(x, z) in &c {
            if m.candy {
                for k in 0..12 {
                    b.drum((x, z), foot + k as f32, 0.6, foot + k as f32 + 1.0, 0.6, if k % 2 == 0 { RED } else { WHITE });
                }
            } else {
                b.cuboid([x - 0.4, foot, z - 0.4], [x + 0.4, foot + 2.0 * sh, z + 0.4], m.trim);
            }
        }
        for &side in ways {
            let len = if side % 2 == 0 { r[2] - r[0] } else { r[3] - r[1] };
            for y in [foot + sh, foot + 2.0 * sh - 0.3] {
                b.panel(&c, side, 0.5, len, y - 0.3, y + 0.3, 0.12, m.trim);
            }
            let n = (len / 4.6).round().max(1.0) as usize;
            for s in 0..2 {
                for i in 0..n {
                    let glass = panes[(i * 3 + s * 2 + side) % panes.len()];
                    let y = foot + sh * s as f32;
                    b.window(&c, side, (i as f32 + 0.5) / n as f32, 1.8, y + 1.4, y + 4.4, &Palette { glass, ..p });
                }
            }
        }
    };
    let (main, wing) = ([-14.0, -23.0, 21.0, 2.0], [6.0, 2.0, 19.0, 20.0]);
    body(&mut b, main, &[0, 1, 2, 3]);
    body(&mut b, wing, &[1, 2, 3]);
    let top = foot + 2.0 * sh;
    // the roofs
    let eave = rect(main[0] - 1.4, main[1] - 1.4, main[2] + 1.4, main[3] + 1.4);
    let rise = 8.0;
    b.roof(&eave, top, top + rise, 0.52, m.roof);
    let mid = centre(&eave);
    let flat: Vec<(f32, f32)> = eave.iter().map(|q| (mid.0 + (q.0 - mid.0) * 0.52, mid.1 + (q.1 - mid.1) * 0.52)).collect();
    let icing = scale(m.roof, 1.1);
    b.cap(&flat, top + rise + 0.05, true, if m.candy { icing } else { BLACK });
    for i in 0..4 {
        let (q, r) = (flat[i], flat[(i + 1) % 4]);
        let n = 7;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let at = [q.0 + (r.0 - q.0) * t, top + rise, q.1 + (r.1 - q.1) * t];
            if m.candy {
                b.ball(add(at, [0.0, 0.5, 0.0]), 0.75, [RED, YELLOW, BLUE, rgb(120, 220, 120), rgb(170, 90, 210)][(i * 7 + k) % 5]);
            } else {
                b.spun(at, &[(0.0, 0.16), (if k == 0 { 3.0 } else { 1.5 }, 0.0)], 5, BLACK);
            }
        }
    }
    let gable = Palette { wall: m.wall, ..p };
    let ry = 9.5;
    b.rect_roof(wing[0], -8.0, wing[2], wing[3], top, ry, 1.2, Roof::Gable, &gable);
    let g = rect(wing[0], wing[1], wing[2], wing[3]);
    b.window(&g, 2, 0.5, 2.0, top + 1.6, top + 4.8, &Palette { glass: panes[0], ..p });
    let x = (wing[0] + wing[2]) * 0.5;
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [x + s * 7.7, top - 0.1, wing[3] + 1.2], [x, top + ry, wing[3] + 1.2], 0.4, 0.9, UP, m.trim);
    }
    b.ball([x, top + ry + 0.6, wing[3] + 1.0], 0.6, if m.candy { RED } else { BLACK });
    // a dormer to the front and two each side
    for (x, z, a) in [(-6.0, -0.5, 0.0), (18.0, -5.0, FRAC_PI_2), (18.0, -16.0, FRAC_PI_2), (-11.0, -16.0, -FRAC_PI_2), (3.0, -20.5, PI)] {
        let mut d = Build::default();
        d.cuboid([-1.5, 0.0, -3.0], [1.5, 3.4, 1.0], m.wall);
        d.window(&rect(-1.5, -3.0, 1.5, 1.0), 2, 0.5, 1.4, 0.8, 2.9, &Palette { glass: panes[0], ..p });
        d.rect_roof(-1.5, -4.0, 1.5, 1.0, 3.4, 2.6, 0.5, Roof::Gable, &gable);
        b.join_at(d, [x, top + 1.4, z], a, 1.0);
    }
    for (x, z) in [(-8.0, -15.0), (15.0, -16.0)] {
        let y = top + 5.0;
        if m.candy {
            for k in 0..9 {
                b.drum((x, z), y + k as f32, 1.2, y + k as f32 + 1.0, 1.2, if k % 2 == 0 { RED } else { WHITE });
            }
            b.drum((x, z), y + 9.0, 1.6, y + 9.8, 1.6, WHITE);
        } else {
            chimney(&mut b, x, z, y, y + 8.5, m.chimney);
            b.cuboid([x - 0.95, y, z - 0.95], [x + 0.95, y + 8.4, z + 0.95], m.chimney);
        }
    }
    // the tower
    let (t, r, h) = ((-17.0, 11.0), 6.4, 19.0);
    if m.candy {
        b.drum(t, foot, r, h, r, m.tower);
        for i in 0..8 {
            let a = TAU * (i as f32 + 0.5) / 8.0;
            let n = [a.cos(), 0.0, a.sin()];
            for (k, y) in [4.0, 9.5, 15.0].into_iter().enumerate() {
                let c = [t.0 + n[0] * r, y, t.1 + n[2] * r];
                b.glass_block(c, [0.14, 1.9, 1.2], n, UP, WHITE);
                b.glass = true;
                b.glass_block(c, [0.22, 1.5, 0.85], n, UP, panes[(i + k) % panes.len()]);
                b.glass = false;
            }
        }
        // the icing, piped in a swirl, and the cherry on top
        b.drum(t, h - 0.4, r + 0.8, h + 0.8, r + 1.0, rgb(238, 190, 110));
        for k in 0..7 {
            let q = (r + 0.7) * (1.0 - k as f32 / 7.4);
            let a = k as f32 * 1.3;
            let c = [t.0 + a.cos() * 0.35, h + 1.4 + 1.75 * k as f32, t.1 + a.sin() * 0.35];
            b.egg(c, [q, 1.35, q], if k % 2 == 0 { scale(l.trim, 1.02) } else { rgb(250, 130, 190) });
        }
        b.ball([t.0, h + 14.6, t.1], 1.2, RED);
    } else {
        let c = ring(t.0, t.1, r, 8, OCT);
        b.walls(&c, foot, h, m.tower);
        for i in 0..8 {
            for y in [2.0, 8.0, 14.0] {
                b.window(&c, i, 0.5, 1.9, y, y + 3.2, &Palette { glass: panes[(i + y as usize) % panes.len()], ..p });
            }
            for y in [6.4, 12.6, h - 0.5] {
                b.panel(&c, i, 0.5, 4.95, y, y + 0.6, 0.12, m.trim);
            }
            let q = c[i];
            b.cuboid([q.0 - 0.3, foot, q.1 - 0.3], [q.0 + 0.3, h, q.1 + 0.3], m.trim);
        }
        b.roof(&ring(t.0, t.1, r + 2.2, 8, OCT), h, h + 4.5, 0.62, m.roof);
        b.roof(&ring(t.0, t.1, (r + 2.2) * 0.62, 8, OCT), h + 4.5, h + 15.0, 0.0, scale(m.roof, 1.08));
        rod(&mut b.v, [t.0, h + 14.6, t.1], [t.0, h + 18.6, t.1], 0.14, 0.1, 5, BLACK);
        b.ball([t.0, h + 16.0, t.1], 0.5, GOLD);
        // a bat for a weathercock
        let y = h + 18.6;
        for s in [-1.0, 1.0] {
            let q = [[t.0, y, t.1], [t.0 + s * 1.6, y + 1.2, t.1], [t.0 + s * 2.6, y - 0.2, t.1], [t.0 + s * 1.2, y - 0.3, t.1]];
            b.sheet(&q, BLACK);
        }
    }
    // the porch, with its little gable, and the door
    let c = rect(main[0], main[1], main[2], main[3]);
    let at = (-2.0 - main[0]) / (main[2] - main[0]);
    b.panel(&c, 2, at, 4.0, foot, foot + 4.6, 0.16, m.trim);
    b.panel(&c, 2, at, 3.2, foot, foot + 4.2, 0.2, m.door);
    for x in [-6.2, 2.2] {
        b.cuboid([x - 0.3, foot, 10.0], [x + 0.3, 5.6, 10.6], m.trim);
    }
    b.rect_roof(-6.4, 2.0, 2.4, 10.6, 5.6, 3.6, 0.7, Roof::Gable, &gable);
    // the fence, open to the path
    let f = rect(-e + 0.4, -e + 0.4, e - 0.4, e - 0.4);
    for i in 0..4 {
        let (q, r) = (f[i], f[(i + 1) % 4]);
        let n = 30;
        let on = |t: f32| (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
        for k in 0..n {
            let (a, c) = (on(k as f32 / n as f32), on((k + 1) as f32 / n as f32));
            if i == 2 && a.0 < 4.2 && a.0 > -7.4 {
                continue;
            }
            if m.candy {
                b.cuboid([a.0 - 0.16, 0.5, a.1 - 0.16], [a.0 + 0.16, 2.2, a.1 + 0.16], if k % 2 == 0 { RED } else { WHITE });
            } else {
                b.spun([a.0, 0.5, a.1], &[(0.0, 0.1), (1.9, 0.1), (2.5, 0.0)], 4, BLACK);
            }
            for y in [1.0, 1.8] {
                beam(&mut b.v, [a.0, y, a.1], [c.0, y, c.1], 0.12, 0.14, UP, if m.candy { WHITE } else { BLACK });
            }
        }
        if m.candy {
            b.ball([q.0, 2.8, q.1], 0.8, RED);
        }
    }
    b
}

/// The haunted manor, with its lit windows, headstones and pumpkins.
fn haunted_club(l: &Look) -> Build {
    let m = Manor {
        wall: rgb(112, 104, 132),
        trim: rgb(206, 200, 206),
        roof: rgb(84, 74, 108),
        lawn: rgb(82, 92, 52),
        tower: rgb(120, 112, 140),
        door: rgb(96, 28, 40),
        chimney: rgb(116, 58, 54),
        candy: false,
    };
    let night = rgb(52, 58, 84);
    let mut b = manor(l, &m, &[rgb(255, 196, 70), night, rgb(255, 206, 90), rgb(255, 188, 60)]);
    for (k, (x, z)) in [(-26.0, -8.0), (-22.0, -10.0), (-26.0, -14.0), (-22.0, -17.0), (-26.0, -21.0)].into_iter().enumerate() {
        b.cuboid([x - 0.9, 0.5, z], [x + 0.9, 2.4, z + 0.5], STONE);
        lathe(&mut b.v, [x, 2.4, z], Z, &[(0.0, 0.0), (0.0, 0.9), (0.5, 0.9), (0.5, 0.0)], 12, |_, _| STONE);
        if k == 4 {
            b.step((x, z), 0.5, 0.9, 6.0, 0.35, STONE);
        }
    }
    for (x, z, k) in [(-29.0, 28.0, 0.42), (28.5, 28.5, 0.42), (-8.0, 13.0, 0.3), (4.0, 14.0, 0.3), (4.0, 24.0, 0.26)] {
        b.join_at(pumpkin(l), [x, 0.5, z], 0.2, k);
    }
    for x in [-8.6, 4.6] {
        b.cuboid([x - 0.7, 0.5, 30.0], [x + 0.7, 4.0, 31.4], STONE);
        b.glass = true;
        b.ball([x, 4.8, 30.7], 0.7, LAMP);
        b.glass = false;
    }
    let bark = rgb(58, 48, 56);
    for (x, z, h) in [(27.0, -26.0, 13.0), (-27.0, -28.0, 10.0)] {
        b.chain(&[([x, 0.0, z], 0.8), ([x + 0.6, h * 0.35, z], 0.6), ([x - 0.4, h * 0.65, z + 0.5], 0.36), ([x + 0.7, h, z], 0.1)], bark);
        for k in 0..6 {
            let (s, c) = (k as f32 * 1.4).sin_cos();
            let y = h * (0.4 + 0.08 * k as f32);
            b.chain(&[([x, y, z], 0.28), ([x + c * 2.2, y + 1.2, z + s * 2.2], 0.16), ([x + c * 3.4, y + 3.0, z + s * 3.4], 0.04)], bark);
        }
    }
    b.to_the_left()
}

/// The gingerbread house: iced roofs studded with sweets, sugar panes, candy-cane corners and a tower like a cupcake.
fn gingerbread_club(l: &Look) -> Build {
    let m = Manor {
        wall: rgb(204, 124, 52),
        trim: rgb(255, 246, 246),
        roof: rgb(248, 130, 186),
        lawn: rgb(134, 206, 110),
        tower: rgb(244, 206, 134),
        door: rgb(150, 82, 40),
        chimney: WHITE,
        candy: true,
    };
    let mut b = manor(l, &m, &[rgb(255, 212, 96), rgb(120, 200, 250), rgb(120, 228, 190), rgb(248, 150, 210)]);
    let lolly = |b: &mut Build, x: f32, z: f32, h: f32, r: f32, col: Rgb| {
        rod(&mut b.v, [x, 0.5, z], [x, h, z], 0.3, 0.3, 7, WHITE);
        lathe(&mut b.v, [x, h + r * 0.8, z - 0.5], Z, &[(0.0, 0.0), (0.0, r * 0.9), (0.5, r), (1.0, r * 0.9), (1.0, 0.0)], 24, |i, _| {
            if ((i * 12.0) as usize).is_multiple_of(2) {
                col
            } else {
                WHITE
            }
        });
    };
    for (x, z, h, r, col) in [
        (27.0, 6.0, 10.0, 4.0, RED),
        (27.0, 14.0, 6.0, 2.4, rgb(166, 90, 214)),
        (-28.0, 18.0, 5.0, 2.4, rgb(160, 220, 60)),
        (-10.0, 24.0, 4.2, 1.8, YELLOW),
        (24.0, 26.0, 3.8, 1.8, YELLOW),
    ] {
        lolly(&mut b, x, z, h, r, col);
    }
    for (k, (x, z)) in [
        (-28.0, -10.0),
        (-27.0, -18.0),
        (-26.0, -26.0),
        (-29.0, 5.0),
        (-13.0, 28.0),
        (-22.0, 28.0),
        (9.0, 28.0),
        (16.0, 28.0),
        (28.0, -10.0),
        (28.0, -22.0),
    ]
    .into_iter()
    .enumerate()
    {
        let col = [rgb(248, 140, 190), RED, rgb(96, 200, 120), rgb(250, 170, 210), rgb(150, 190, 250)][k % 5];
        b.egg([x, 0.9, z], [1.7, 1.4, 1.7], col);
        for q in 0..5 {
            let (s, c) = (TAU * q as f32 / 5.0).sin_cos();
            b.ball([x + c * 1.0, 1.9, z + s * 1.0], 0.22, WHITE);
        }
    }
    for x in [-8.4, 4.4] {
        // candy canes by the path
        let col = |k: usize| if k.is_multiple_of(2) { RED } else { WHITE };
        for k in 0..6 {
            b.drum((x, 26.0), 0.5 + 0.8 * k as f32, 0.42, 1.3 + 0.8 * k as f32, 0.42, col(k));
        }
        for k in 0..7 {
            let (s, c) = (PI * k as f32 / 6.0).sin_cos();
            b.ball([x, 5.3 + s * 1.3, 26.0 + 1.3 - c * 1.3], 0.5, col(k));
        }
    }
    b.to_the_left()
}

/// The temple in the jungle: overgrown stone terraces with a stair up the front, the shrine on top under its tower, and
/// market awnings, parasols and fires at the foot.
fn jungle_club(l: &Look) -> Build {
    let mut b = Build::default();
    let stone = rgb(168, 158, 126);
    let red = rgb(222, 52, 38);
    let vine = rgb(70, 128, 46);
    let p = Palette { awning: red, frame: WHITE, ..planting(l) };
    let q = -4.0;
    let mut y = 0.0;
    for (k, w) in [25.0, 20.5, 16.0, 12.0].into_iter().enumerate() {
        let h = 3.4;
        b.leaning(-w, q - w, w, q + w, y, y + h, 0.4, scale(stone, 1.0 - 0.05 * (k % 2) as f32));
        b.leaning(-w - 0.2, q - w - 0.2, w + 0.2, q + w + 0.2, y + h - 0.6, y + h + 0.05, 0.0, scale(stone, 0.86));
        // its courses, and the green that hangs over its edge
        let c = rect(-w, q - w, w, q + w);
        for side in 0..4 {
            for j in 1..3 {
                b.panel(&c, side, 0.5, 2.0 * w - 1.0, y + 1.0 * j as f32, y + 1.0 * j as f32 + 0.12, 0.02, scale(stone, 0.7));
            }
            let (s, t) = (c[side], c[(side + 1) % 4]);
            let n = 7 - k;
            for i in 0..n {
                let u = (i as f32 + 0.15 + 0.7 * hash(i as f32 + side as f32 * 3.0, w)) / n as f32;
                let (x, z) = (s.0 + (t.0 - s.0) * u, s.1 + (t.1 - s.1) * u);
                if side == 2 && x.abs() < 6.0 {
                    continue;
                }
                b.egg([x, y + h - 0.4, z], [1.5, 1.2, 1.5], scale(vine, 0.85 + 0.3 * hash(x, z)));
                b.egg([x, y + h - 2.0, z], [0.7, 1.6, 0.7], scale(vine, 0.8));
                if (i + k) % 2 == 0 {
                    b.ball([x + 0.6, y + h + 0.6, z + 0.6], 0.5, [rgb(240, 130, 30), PINK][side % 2]);
                }
            }
        }
        y += h;
    }
    // the stair, between low walls
    let steps = 26;
    for k in 0..steps {
        let t = k as f32 / steps as f32;
        let z = 8.0 + 21.0 * (1.0 - t);
        b.cuboid([-3.6, -0.5, 7.0], [3.6, y * (t + 1.0 / steps as f32), z], scale(stone, if k % 2 == 0 { 1.1 } else { 1.02 }));
    }
    for s in [-1.0, 1.0] {
        for k in 0..4 {
            let z = 29.0 - 5.4 * k as f32;
            b.cuboid([s * 4.6 - 1.0, -0.5, z - 5.4], [s * 4.6 + 1.0, 3.4 * k as f32 + 2.2, z], scale(stone, 0.92));
        }
    }
    // the shrine: dark doorways under a painted band, and its tower of tiers
    let w = 8.6;
    b.leaning(-w, q - w, w, q + w, y, y + 8.0, 0.3, stone);
    let c = rect(-w, q - w, w, q + w);
    for side in 0..4 {
        for (along, dw, dh) in [(0.5, 2.8, 5.2), (0.18, 1.8, 3.6), (0.82, 1.8, 3.6)] {
            b.panel(&c, side, along, dw + 0.9, y, y + dh + 0.6, 0.1, scale(stone, 1.12));
            b.panel(&c, side, along, dw, y, y + dh, 0.14, BLACK);
        }
        b.panel(&c, side, 0.5, 2.0 * w, y + 6.2, y + 7.4, 0.12, red);
        for i in 0..7 {
            b.panel(&c, side, (i as f32 + 0.5) / 7.0, 0.8, y + 6.4, y + 7.2, 0.16, GOLD);
        }
    }
    b.cuboid([-w - 1.0, y + 8.0, q - w - 1.0], [w + 1.0, y + 9.0, q + w + 1.0], scale(stone, 0.95));
    let mut t = y + 9.0;
    for k in 0..7 {
        let r = 5.2 * (1.0 - (k as f32 / 8.6).powf(1.7));
        b.drum((0.0, q), t, r, t + 1.2, r * 0.94, scale(stone, 1.05));
        b.drum((0.0, q), t + 1.2, r * 1.12, t + 1.6, r * 1.08, scale(stone, 0.8));
        if k == 0 {
            for i in 0..4 {
                let (s, c) = (FRAC_PI_2 * i as f32).sin_cos();
                block(&mut b.v, [c * 5.0, t + 1.6, q + s * 5.0], [0.7, 1.8, 1.4], [c, 0.0, s], UP, scale(stone, 1.1));
                block(&mut b.v, [c * 5.5, t + 1.3, q + s * 5.5], [0.3, 1.3, 0.8], [c, 0.0, s], UP, BLACK);
            }
        }
        t += 1.6;
    }
    b.spun([0.0, t, q], &[(0.0, 1.4), (0.6, 1.7), (1.4, 1.1), (3.4, 0.0)], 10, GOLD);
    // the market round the foot
    for (x, z, a) in [(-26.5, 14.0, -FRAC_PI_2), (-26.5, 3.0, -FRAC_PI_2), (14.0, 22.5, 0.0), (26.5, 6.0, FRAC_PI_2)] {
        let mut s = Build::default();
        let c = rect(-2.6, -1.0, 2.6, 0.0);
        s.cuboid([-2.6, 0.0, 0.2], [2.6, 1.1, 1.4], WOOD);
        for (k, x) in [-1.8, -0.6, 0.6, 1.8].into_iter().enumerate() {
            s.ball([x, 1.35, 0.8], 0.4, [YELLOW, RED, [0.55, 0.78, 0.25], [0.95, 0.55, 0.15]][k]);
        }
        for x in [-2.5, 2.5] {
            s.cuboid([x - 0.1, 0.0, 1.9], [x + 0.1, 2.9, 2.1], WOOD);
        }
        s.awning(&c, 2, 5.6, 3.9, 2.6, 1.0, &p);
        b.join(s, (x, z), a, 1.15);
    }
    for (x, z) in [(-11.5, 28.5), (12.5, 29.0), (21.0, 28.5)] {
        b.parasol(x, z, &Palette { trim: WOOD, ..p });
    }
    for (x, z) in [(-6.8, 30.5), (6.8, 30.5)] {
        b.fire_bowl(x, z, scale(stone, 0.8));
    }
    for (x, z, h) in [(-22.0, 27.5, 8.0), (27.0, 22.0, 9.0), (26.5, -27.0, 13.0)] {
        b.palm(x, z, h, &p);
    }
    b.spreading(-27.0, -25.0, 13.0, rgb(104, 82, 56), rgb(54, 100, 46), None);
    b.border(31.0, 40, 24.0, &[rgb(58, 112, 48), rgb(78, 140, 54), rgb(240, 130, 36), rgb(58, 112, 48)], &p);
    b
}

/// The villa on Corfu: terracotta roofs over yellow walls with green shutters, a square bell tower, and a balustraded
/// terrace with parasols and a fountain.
fn villa_club(l: &Look) -> Build {
    let mut b = Build::default();
    let wall = rgb(244, 206, 134);
    let red = rgb(220, 44, 40);
    let green = rgb(44, 104, 66);
    let p = Palette { awning: red, ..house_palette(l, wall, WHITE, l.roof, 2) };
    let foot = 1.2;
    let e = 27.0;
    b.cuboid([-e, -0.5, -e], [e, foot, e], l.wall);
    b.pad(-e + 0.4, -e + 0.4, e - 0.4, e - 0.4, foot + 0.03, rgb(220, 160, 116));
    let rooms = |b: &mut Build, r: [f32; 4], y0: f32, h: f32, ways: &[usize]| {
        let c = rect(r[0], r[1], r[2], r[3]);
        b.prism(&c, y0, y0 + h, wall);
        for &side in ways {
            let len = if side % 2 == 0 { r[2] - r[0] } else { r[3] - r[1] };
            let n = (len / 5.0).round().max(1.0) as usize;
            for i in 0..n {
                let along = (i as f32 + 0.5) / n as f32;
                b.window(&c, side, along, 1.6, y0 + h * 0.3, y0 + h * 0.72, &p);
                for s in [-1.0, 1.0] {
                    b.panel(&c, side, along + s * 1.45 / len, 0.85, y0 + h * 0.28, y0 + h * 0.74, 0.12, green);
                }
            }
        }
        c
    };
    // the house and its wing
    let h = 7.4;
    rooms(&mut b, [-20.0, -23.0, 20.0, -5.0], foot, h, &[0, 1, 3]);
    b.rect_roof(-20.0, -23.0, 20.0, -5.0, foot + h, 7.0, 1.6, Roof::Hip, &p);
    let wing = rooms(&mut b, [8.0, -5.0, 21.0, 13.0], foot, h, &[1, 2]);
    b.rect_roof(8.0, -9.0, 21.0, 13.0, foot + h + 0.4, 5.4, 1.6, Roof::Hip, &p);
    b.awning(&wing, 2, 10.0, foot + 6.0, 3.0, 1.4, &p);
    b.awning(&wing, 1, 12.0, foot + 6.0, 3.0, 1.4, &p);
    // the loggia between wing and tower
    let (x0, x1, z) = (-10.0, 8.0, -1.6);
    b.cuboid([x0, foot, -5.2], [x1, foot + 6.6, -4.9], scale(wall, 0.72));
    for k in 0..6 {
        let x = x0 + 0.6 + (x1 - x0 - 1.2) * k as f32 / 5.0;
        b.drum((x, z), foot, 0.55, foot + 4.6, 0.48, l.wall);
        b.cuboid([x - 0.7, foot + 4.6, z - 0.7], [x + 0.7, foot + 5.0, z + 0.7], l.wall);
    }
    b.cuboid([x0, foot + 5.0, z - 0.6], [x1, foot + 6.4, z + 0.6], wall);
    b.slope(
        [x0 - 0.5, foot + 6.2, z + 1.8],
        [x1, foot + 6.2, z + 1.8],
        [x1, foot + 8.6, -5.0],
        [x0 - 0.5, foot + 8.6, -5.0],
        [0.0, -9.0, -5.0],
        l.roof,
    );
    b.cuboid([-2.2, foot, -4.95], [0.2, foot + 3.8, -4.8], green);
    // the bell tower
    let t = [-19.0, -5.0, -10.0, 4.0];
    let c = rooms(&mut b, t, foot, 7.0, &[1, 2, 3]);
    rooms(&mut b, t, foot + 7.0, 6.0, &[0, 1, 2, 3]);
    b.awning(&c, 2, 7.0, foot + 6.2, 3.0, 1.4, &p);
    b.awning(&c, 3, 7.0, foot + 6.2, 3.0, 1.4, &p);
    let y = foot + 13.0;
    b.cuboid([t[0] - 0.5, y, t[1] - 0.5], [t[2] + 0.5, y + 0.8, t[3] + 0.5], WHITE);
    for x in [t[0] + 0.6, (t[0] + t[2]) * 0.5, t[2] - 0.6] {
        for z in [t[1] + 0.6, (t[1] + t[3]) * 0.5, t[3] - 0.6] {
            b.cuboid([x - 0.5, y + 0.8, z - 0.5], [x + 0.5, y + 4.2, z + 0.5], wall);
        }
    }
    b.spun([-14.5, y + 1.6, -0.5], &[(0.0, 1.3), (0.4, 1.0), (1.6, 0.7), (2.0, 0.0)], 12, GOLD);
    b.rect_roof(t[0], t[1], t[2], t[3], y + 4.2, 4.6, 1.5, Roof::Hip, &p);
    // the balustrade, open at the steps
    let edge = rect(-e + 0.5, -e + 0.5, e - 0.5, e - 0.5);
    for side in 0..4 {
        let (q, r) = (edge[side], edge[(side + 1) % 4]);
        let at = |t: f32| (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
        let gaps: &[(f32, f32)] = if side == 2 { &[(0.0, 0.42), (0.58, 1.0)] } else { &[(0.0, 1.0)] };
        for &(t0, t1) in gaps {
            let (a, c) = (at(t0), at(t1));
            beam(&mut b.v, [a.0, foot + 1.5, a.1], [c.0, foot + 1.5, c.1], 0.6, 0.3, UP, l.wall);
            let n = ((t1 - t0) * 44.0) as usize;
            for k in 0..=n {
                let (x, z) = at(t0 + (t1 - t0) * k as f32 / n as f32);
                b.drum((x, z), foot, 0.22, foot + 1.4, 0.18, l.wall);
            }
        }
    }
    b.stairs(0.0, e, 8.0, foot, l.wall);
    // the fountain, parasols, lemon trees and cypresses
    let f = (0.5, 10.0);
    b.drum(f, foot, 3.4, foot + 0.9, 3.4, l.wall);
    b.drum(f, foot + 0.9, 2.9, foot + 0.95, 2.9, rgb(60, 172, 206));
    b.drum(f, foot + 0.9, 0.5, foot + 2.6, 0.4, l.wall);
    b.drum(f, foot + 2.6, 0.5, foot + 3.0, 1.5, l.wall);
    for (x, z) in [(-9.0, 12.0), (-16.0, 11.0), (-13.0, 19.0), (17.0, 20.0)] {
        let mut s = Build::default();
        s.parasol(0.0, 0.0, &Palette { trim: BLUE, ..p });
        b.join_at(s, [x, foot, z], 0.0, 1.35);
    }
    for (x, z) in [(6.0, 19.0), (-6.0, 20.0), (5.5, 4.0)] {
        b.drum((x, z), foot, 0.8, foot + 1.4, 1.1, rgb(196, 98, 56));
        b.ball([x, foot + 3.2, z], 1.7, LEAF);
        for k in 0..7 {
            let a = k as f32 * 2.4;
            b.ball([x + a.cos() * 1.4, foot + 2.6 + 0.25 * k as f32, z + a.sin() * 1.4], 0.35, YELLOW);
        }
    }
    for (x, z, h) in
        [(-30.5, -29.5, 15.0), (30.5, -29.0, 17.0), (-30.5, 29.5, 14.0), (30.5, 29.5, 13.0), (-7.5, 29.8, 6.0), (7.5, 29.8, 6.0)]
    {
        b.cypress(x, z, h, &p);
    }
    let cols = [RED, rgb(80, 130, 60), rgb(222, 70, 150), rgb(140, 120, 220), rgb(150, 160, 110)];
    b.border(29.5, 44, 8.5, &cols, &p);
    b
}

/// The great log hall of the north: steep snowy roofs crossing, dragon heads on the gables, red cabins at its sides and
/// firs in the snow.
fn nordic_club(l: &Look) -> Build {
    let mut b = Build::default();
    let timber = rgb(178, 108, 50);
    let dark = rgb(84, 54, 38);
    let p = Palette { glass: LAMP, frame: dark, ..house_palette(l, timber, dark, SNOW, 0) };
    let ice = scale(SNOW, 0.97);
    b.cuboid([-28.0, -0.5, -26.0], [28.0, 0.5, 24.0], rgb(206, 216, 228));
    let foot = 0.5;
    // a log-walled hall with its steep roof and a dragon at each end of its ridge
    let hall = |b: &mut Build, r: [f32; 4], h: f32, rise: f32, heads: &[V]| {
        let c = rect(r[0], r[1], r[2], r[3]);
        b.walls(&c, foot, foot + h, timber);
        let lens = [r[2] - r[0], r[3] - r[1], r[2] - r[0], r[3] - r[1]];
        for (side, &len) in lens.iter().enumerate() {
            let mut y = foot + 0.8;
            while y < foot + h {
                b.panel(&c, side, 0.5, len, y - 0.1, y, 0.03, scale(timber, 0.7));
                y += 0.8;
            }
        }
        for &(x, z) in &c {
            b.drum((x, z), foot, 0.75, foot + h, 0.7, scale(timber, 0.8));
        }
        b.rect_roof(r[0], r[1], r[2], r[3], foot + h, rise, 1.8, Roof::Gable, &Palette { roof: ice, ..p });
        for &d in heads {
            // `d`: the gable's end on the ground, its height the way it looks along x (1) or z (0)
            let out = if d[1] > 0.5 { [d[0].signum(), 0.0, 0.0] } else { [0.0, 0.0, d[2].signum()] };
            let y = foot + h + rise;
            let at = |o: f32, u: f32| [d[0] + out[0] * o, y + u, d[2] + out[2] * o];
            b.chain(&[(at(-1.0, -0.3), 0.7), (at(1.0, 1.0), 0.65), (at(1.3, 2.8), 0.55), (at(0.8, 4.2), 0.55)], dark);
            b.chain(&[(at(0.8, 4.2), 0.6), (at(2.6, 4.0), 0.25)], dark);
            b.ball(at(0.4, 4.9), 0.35, GOLD);
        }
        // (its windows and doors go in front of the lines between the logs)
        rect(r[0] - 0.05, r[1] - 0.05, r[2] + 0.05, r[3] + 0.05)
    };
    let main = [-20.0, -21.0, 18.0, -3.0];
    let c = hall(&mut b, main, 6.0, 15.0, &[[-21.8, 1.0, -12.0], [19.8, 1.0, -12.0]]);
    for side in [0usize, 1, 3] {
        for i in 0..5 {
            b.window(&c, side, (i as f32 + 0.5) / 5.0, 1.7, 2.4, 4.6, &p);
        }
    }
    let front = [-9.0, -3.0, 7.0, 16.0];
    let c = hall(&mut b, front, 6.0, 13.0, &[[-1.0, 0.0, 17.8]]);
    for side in [1usize, 3] {
        for i in 0..3 {
            b.window(&c, side, (i as f32 + 0.5) / 3.0, 1.7, 2.4, 4.6, &p);
        }
    }
    // the front gable: glazed between its timbers, over blue doors
    let (x, z, y) = (-1.0, 16.1, foot + 6.0);
    b.glass = true;
    b.poly(&[[x - 5.6, y + 0.6, z], [x + 5.6, y + 0.6, z], [x, y + 9.6, z]], [x, y, 0.0], rgb(236, 170, 66));
    b.glass = false;
    for dx in [-3.0, 0.0, 3.0] {
        b.cuboid([x + dx - 0.25, y, z], [x + dx + 0.25, y + 9.4 - dx.abs() * 1.6, z + 0.3], dark);
    }
    for q in [y + 0.2, y + 3.6] {
        let w = 7.4 - (q - y) * 0.62;
        b.cuboid([x - w, q - 0.25, z], [x + w, q + 0.25, z + 0.35], dark);
    }
    b.doors(&c, 2, foot, 3.6, 4.2, dark, rgb(32, 92, 140));
    for along in [0.16, 0.84] {
        b.window(&c, 2, along, 1.9, 2.2, 5.0, &p);
    }
    for s in [-1.0, 1.0] {
        b.drum((x + s * 8.6, 20.6), foot, 1.0, foot + 6.2, 0.9, timber);
        beam(&mut b.v, [x + s * 9.8, foot + 5.8, 18.6], [x, foot + 6.0 + 13.2, 18.6], 0.5, 1.0, UP, dark);
        b.fire_bowl(x + s * 12.0, 22.0, dark);
    }
    b.stairs(x, 24.0, 10.0, 0.5, STONE);
    // the snow that slides over the eaves, with icicles under it
    for k in 0..24 {
        let x = main[0] - 1.0 + (main[2] - main[0] + 2.0) * k as f32 / 23.0;
        let len = 0.6 + 1.2 * hash(x, 2.0);
        for (z, on) in [(main[1] - 1.8, true), (main[3] + 1.8, !(-11.5..9.5).contains(&x))] {
            if on {
                b.egg([x, foot + 5.9, z], [1.2, 0.6 + 0.4 * hash(x, z), 0.6], SNOW);
                b.spun([x, foot + 5.6 - len, z], &[(0.0, 0.0), (len, 0.16)], 5, [0.80, 0.92, 1.0]);
            }
        }
    }
    // the cupola where the roofs cross, the chimneys and the red cabins
    let q = (-1.0, -12.0);
    let y = foot + 19.0;
    let cc = rect(q.0 - 2.8, q.1 - 2.8, q.0 + 2.8, q.1 + 2.8);
    b.prism(&cc, y - 1.0, y + 5.0, timber);
    for side in 0..4 {
        for along in [0.27, 0.73] {
            b.window(&cc, side, along, 1.3, y + 2.2, y + 4.2, &p);
        }
    }
    b.roof(&rect(q.0 - 4.0, q.1 - 4.0, q.0 + 4.0, q.1 + 4.0), y + 5.0, y + 11.0, 0.0, SNOW);
    b.ball([q.0, y + 11.3, q.1], 0.5, GOLD);
    for (x, z) in [(-13.0, -16.5), (12.0, -8.0)] {
        b.drum((x, z), foot + 9.0, 1.5, foot + 21.0, 1.4, STONE);
        b.drum((x, z), foot + 21.0, 1.8, foot + 21.6, 1.8, STONE);
        b.egg([x, foot + 21.7, z], [1.8, 0.8, 1.8], SNOW);
    }
    let red = Palette { wall: rgb(178, 44, 36), frame: WHITE, trim: WHITE, roof: ice, ..p };
    for r in [[17.0, 2.0, 27.0, 17.0], [-28.0, -8.0, -20.5, 7.0]] {
        let c = b.rooms(r, foot, 1, 4.6, 3.4, &red);
        b.rect_roof(r[0], r[1], r[2], r[3], foot + 4.6, 5.2, 1.1, Roof::Gable, &red);
        for side in 0..4 {
            b.panel(&c, side, 0.0, 0.7, foot, foot + 4.6, 0.05, WHITE);
        }
    }
    for (x, z, h) in [(-27.0, 21.0, 15.0), (28.0, 25.0, 14.0), (28.0, -22.0, 16.0), (-28.0, -26.0, 14.0)] {
        fir(&mut b, x, z, h, true);
    }
    for k in 0..34 {
        let a = TAU * k as f32 / 34.0;
        let s = 28.5 / a.cos().abs().max(a.sin().abs());
        let (x, z) = (s * a.cos(), s * a.sin());
        if z > 27.0 && (x + 1.0).abs() < 8.0 {
            continue;
        }
        let r = 1.8 + 1.4 * hash(x, z);
        b.egg([x, 0.0, z], [r * 1.3, r * 0.7, r], SNOW);
    }
    b.to_the_left()
}

/// The outback homestead: a wide tin roof over verandahs all round, a clerestory on top, a gabled porch, a rainwater tank and
/// a wind pump.
fn homestead_club(l: &Look) -> Build {
    let mut b = Build::default();
    let tin = rgb(166, 180, 190);
    let brick = rgb(158, 72, 46);
    let p = Palette { frame: WHITE, ..house_palette(l, rgb(244, 230, 186), WHITE, tin, 0) };
    let (e, w) = (24.0, 19.0);
    let foot = 1.3;
    b.cuboid([-e - 0.6, -0.5, -e - 0.6], [e + 0.6, foot, e + 0.6], brick);
    b.pad(-e, -e, e, e, foot + 0.03, rgb(168, 116, 72));
    let c = rect(-w, -w, w, w);
    b.walls(&c, foot, foot + 6.0, p.wall);
    b.courses(&c, &[2.0 * w; 4], foot, foot + 6.0, &p);
    for side in 0..4 {
        for i in 0..8 {
            if side == 2 && (i == 3 || i == 4) {
                continue;
            }
            b.window(&c, side, (i as f32 + 0.5) / 8.0, 1.8, foot + 1.0, foot + 3.9, &p);
        }
    }
    b.doors(&c, 2, foot, 3.2, 3.8, WHITE, l.trim);
    // the verandahs: posts, brackets, rails and their roof, then the great roof in two pitches
    let out = rect(-e, -e, e, e);
    b.railing(&out, foot, 4.0, Some(2), WHITE);
    for i in 0..4 {
        let (q, r) = (out[i], out[(i + 1) % 4]);
        for k in 0..8 {
            let t = k as f32 / 8.0;
            let (x, z) = (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
            b.cuboid([x - 0.24, foot, z - 0.24], [x + 0.24, foot + 4.4, z + 0.24], WHITE);
        }
        beam(&mut b.v, [q.0, foot + 4.3, q.1], [r.0, foot + 4.3, r.1], 0.3, 0.6, UP, WHITE);
    }
    let low = rect(-e - 1.4, -e - 1.4, e + 1.4, e + 1.4);
    let y = foot + 4.6;
    b.roof(&low, y, y + 2.4, 0.76, scale(tin, 0.96));
    b.roof(&rect(-w - 0.3, -w - 0.3, w + 0.3, w + 0.3), y + 2.4, y + 9.4, 0.3, tin);
    // (the ribs of the tin)
    for i in 0..4 {
        for k in 0..16 {
            let t = -0.94 + 1.88 * k as f32 / 15.0;
            let turn = |x: f32, y: f32, z: f32| match i {
                0 => [x, y, z],
                1 => [z, y, -x],
                2 => [-x, y, -z],
                _ => [-z, y, x],
            };
            let (a, c) = ((e + 1.4) * t, (e + 1.4) * 0.76 * t);
            beam(&mut b.v, turn(a, y + 0.05, e + 1.4), turn(c, y + 2.45, (e + 1.4) * 0.76), 0.12, 0.12, UP, scale(tin, 0.72));
            let (a, c) = ((w + 0.3) * t, (w + 0.3) * 0.3 * t);
            beam(&mut b.v, turn(a, y + 2.45, w + 0.3), turn(c, y + 9.45, (w + 0.3) * 0.3), 0.12, 0.12, UP, scale(tin, 0.72));
        }
    }
    let y = y + 9.0;
    let c = b.rooms([-5.4, -5.4, 5.4, 5.4], y, 1, 3.0, 2.2, &p);
    b.panel(&c, 2, 0.5, 10.8, y + 2.7, y + 3.0, 0.08, WHITE);
    b.roof(&rect(-7.0, -7.0, 7.0, 7.0), y + 3.0, y + 7.6, 0.0, tin);
    rod(&mut b.v, [0.0, y + 7.4, 0.0], [0.0, y + 11.6, 0.0], 0.12, 0.08, 6, WHITE);
    b.ball([0.0, y + 11.8, 0.0], 0.35, GOLD);
    for (x, z) in [(-12.0, -10.0), (12.0, -10.0)] {
        b.cuboid([x - 1.1, foot + 8.0, z - 1.1], [x + 1.1, foot + 17.0, z + 1.1], brick);
        b.cuboid([x - 1.4, foot + 17.0, z - 1.4], [x + 1.4, foot + 17.7, z + 1.4], scale(brick, 0.8));
    }
    // a tin gable either side of the porch
    for x in [-15.0, 15.0] {
        b.rect_roof(x - 6.0, 6.0, x + 6.0, e + 0.6, foot + 4.8, 4.6, 0.9, Roof::Gable, &p);
    }
    for x in [-3.6, 3.6] {
        b.cuboid([x - 0.35, foot, e + 2.0], [x + 0.35, foot + 5.2, e + 2.7], WHITE);
    }
    b.cuboid([-4.4, -0.5, e], [4.4, foot + 0.03, e + 3.4], rgb(168, 116, 72));
    b.rect_roof(-4.2, 10.0, 4.2, e + 2.8, foot + 5.2, 5.6, 1.0, Roof::Gable, &Palette { wall: rgb(244, 220, 120), ..p });
    b.stairs(0.0, e + 3.4, 7.0, foot, rgb(150, 100, 62));
    // the tank on its stand and the wind pump
    let t = (28.0, 6.0);
    for (dx, dz) in [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)] {
        b.cuboid([t.0 + dx - 0.25, 0.0, t.1 + dz - 0.25], [t.0 + dx + 0.25, 3.0, t.1 + dz + 0.25], WOOD);
    }
    b.drum(t, 3.0, 3.6, 3.4, 3.6, WOOD);
    for k in 0..6 {
        let y = 3.4 + 0.9 * k as f32;
        b.drum(t, y, 3.1 + 0.12 * (k % 2) as f32, y + 0.9, 3.1 + 0.12 * (k % 2) as f32, [0.72, 0.75, 0.78]);
    }
    b.spun([t.0, 8.8, t.1], &[(0.0, 3.3), (1.3, 0.0)], 16, [0.62, 0.66, 0.70]);
    let w = (-29.0, -20.0);
    let h = 19.0;
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        rod(&mut b.v, [w.0 + sx * 2.4, 0.0, w.1 + sz * 2.4], [w.0 + sx * 0.4, h, w.1 + sz * 0.4], 0.16, 0.12, 5, STEEL);
    }
    for k in 0..6 {
        let (y0, y1) = (h * k as f32 / 6.0, h * (k + 1) as f32 / 6.0);
        let r = |y: f32| 2.4 - 2.0 * y / h;
        let q = |y: f32| rect(w.0 - r(y), w.1 - r(y), w.0 + r(y), w.1 + r(y));
        let (a, c) = (q(y0), q(y1));
        for i in 0..4 {
            let j = (i + 1) % 4;
            rod(&mut b.v, [a[i].0, y0, a[i].1], [c[j].0, y1, c[j].1], 0.07, 0.07, 4, STEEL);
            rod(&mut b.v, [c[i].0, y1, c[i].1], [c[j].0, y1, c[j].1], 0.07, 0.07, 4, STEEL);
        }
    }
    for k in 0..16 {
        let (s, c) = (TAU * k as f32 / 16.0).sin_cos();
        let (s1, c1) = (TAU * (k as f32 + 0.6) / 16.0).sin_cos();
        let at = |r: f32, c: f32, s: f32, z: f32| [w.0 + c * r, h + 0.6 + s * r, w.1 + 1.2 + z];
        b.sheet(&[at(0.8, c, s, 0.0), at(3.4, c, s, 0.0), at(3.4, c1, s1, 0.4), at(0.8, c1, s1, 0.2)], [0.74, 0.77, 0.80]);
    }
    rod(&mut b.v, [w.0, h + 0.6, w.1 + 1.6], [w.0, h + 0.6, w.1 - 3.6], 0.14, 0.1, 5, STEEL);
    b.sheet(&[[w.0, h - 0.6, w.1 - 5.8], [w.0, h + 1.8, w.1 - 5.8], [w.0, h + 1.2, w.1 - 3.2], [w.0, h, w.1 - 3.2]], rgb(200, 36, 30));
    for (x, z, h) in [(28.5, 28.5, 12.0), (-28.5, 28.0, 13.0), (28.0, -27.5, 13.0)] {
        b.spreading(x, z, h, rgb(232, 226, 214), rgb(116, 130, 88), None);
    }
    b.border(26.5, 40, 6.0, &[RED, rgb(108, 124, 82), rgb(212, 176, 86), rgb(74, 104, 60)], &p);
    b.to_the_left()
}

/// The safari lodge: a long hall and round huts under thatch on a timber deck, a lookout on stilts, a gate of tusks and
/// acacias round about.
fn safari_club(l: &Look) -> Build {
    let mut b = Build::default();
    let straw = rgb(214, 172, 94);
    let clay = rgb(222, 170, 112);
    let wood = rgb(124, 72, 42);
    let ivory = rgb(246, 238, 218);
    let look = Look { wall: clay, trim: wood, roof: straw, ..LOOKS[LOOKS.len() - 1] };
    let p = Palette { frame: wood, ..house_palette(l, clay, wood, straw, 3) };
    let foot = 1.3;
    let e = 25.0;
    b.cuboid([-e, -0.5, -e], [e, foot, e], scale(wood, 0.7));
    b.pad(-e, -e, e, e, foot + 0.03, rgb(158, 100, 60));
    let mut x = -e;
    while x < e {
        b.pad(x, -e, x + 0.12, e, foot + 0.05, rgb(118, 72, 44));
        x += 1.2;
    }
    for k in 0..56 {
        let a = TAU * k as f32 / 56.0;
        let s = (e + 0.9) / a.cos().abs().max(a.sin().abs());
        let (x, z) = (s * a.cos(), s * a.sin());
        if z > e && (x - 6.0).abs() < 5.0 {
            continue;
        }
        let r = 1.0 + 0.6 * hash(x, z);
        b.egg([x, 0.5, z], [r, r * 0.9, r], scale(rgb(212, 172, 150), 0.85 + 0.3 * hash(z, x)));
    }
    // the rail round the deck
    let edge = rect(-e + 0.4, -e + 0.4, e - 0.4, e - 0.4);
    for side in 0..4 {
        let (q, r) = (edge[side], edge[(side + 1) % 4]);
        let at = |t: f32| (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
        let n = 14;
        for k in 0..n {
            let (a, c) = (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32));
            rod(&mut b.v, [a.0, foot, a.1], [a.0, foot + 1.5, a.1], 0.18, 0.16, 6, wood);
            if side == 2 && ((a.0 + c.0) * 0.5 - 6.0).abs() < 4.0 {
                continue;
            }
            for y in [0.7, 1.3] {
                rod(&mut b.v, [a.0, foot + y, a.1], [c.0, foot + y, c.1], 0.1, 0.1, 5, wood);
            }
        }
    }
    // the hall
    let (c0, rx, rz) = ((-1.0, -11.5), 18.0, 8.5);
    let n = 24;
    let oval: Vec<(f32, f32)> =
        ring(0.0, 0.0, 1.0, n, PI / n as f32).into_iter().map(|(x, z)| (c0.0 + x.signum() * (rx - rz) + x * rz, c0.1 + z * rz)).collect();
    b.walls(&oval, foot, foot + 5.6, clay);
    for i in 0..n {
        let (a, c) = (oval[i], oval[(i + 1) % n]);
        rod(&mut b.v, [a.0, foot, a.1], [a.0, foot + 5.6, a.1], 0.24, 0.22, 6, wood);
        let len = ((a.0 - c.0).powi(2) + (a.1 - c.1).powi(2)).sqrt();
        let m = if len > 6.0 { 5 } else { 1 };
        for k in 0..m {
            if m == 1 && i % 2 == 0 {
                continue;
            }
            b.window(&oval, i, (k as f32 + 0.5) / m as f32, 1.4, foot + 1.4, foot + 4.0, &p);
        }
    }
    b.long_thatch(c0, foot + 5.4, (rx + 3.6, rz + 3.6), 10.0, 11.0, straw);
    // the porch, between a pair of tusks, and the huts beside it
    let q = (6.0, 5.5);
    for (dx, dz) in [(-5.0, -4.0), (5.0, -4.0), (-5.0, 4.5), (5.0, 4.5)] {
        rod(&mut b.v, [q.0 + dx, foot, q.1 + dz], [q.0 + dx, foot + 5.0, q.1 + dz], 0.35, 0.3, 7, wood);
    }
    b.long_thatch(q, foot + 5.0, (8.0, 7.5), 2.4, 6.2, straw);
    b.cuboid([q.0 - 1.8, foot, -3.6], [q.0 + 1.8, foot + 4.2, -2.6], rgb(74, 46, 32));
    for s in [-1.0, 1.0] {
        let at = |x: f32, y: f32| [q.0 + s * x, foot + y, 15.5];
        b.chain(&[(at(4.0, 0.0), 0.65), (at(4.6, 2.6), 0.55), (at(4.0, 5.0), 0.4), (at(2.2, 6.8), 0.12)], ivory);
        b.fire_bowl(q.0 + s * 6.2, 27.6, wood);
    }
    for (x, z, r) in [(-11.0, 11.5, 5.2), (18.5, 9.5, 4.6)] {
        let mut h = Build::default();
        h.hut(&look, (0.0, 0.0), r, 5.2);
        for k in [0usize, 2, 4, 6] {
            let a = FRAC_PI_4 * k as f32 + 0.4;
            h.glass = true;
            block(&mut h.v, [a.cos() * r, 3.0, a.sin() * r], [0.12, 0.8, 0.7], [a.cos(), 0.0, a.sin()], UP, p.glass);
            h.glass = false;
        }
        b.join_at(h, [x, foot, z], 0.0, 1.0);
    }
    // the lookout on stilts
    let t = (-20.5, 1.0);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        rod(&mut b.v, [t.0 + sx * 3.2, foot, t.1 + sz * 3.2], [t.0 + sx * 2.4, foot + 18.0, t.1 + sz * 2.4], 0.36, 0.28, 7, wood);
        rod(&mut b.v, [t.0 + sx * 3.2, foot, t.1 + sz * 3.2], [t.0 - sx * 2.8, foot + 6.5, t.1 + sz * 2.9], 0.18, 0.18, 5, wood);
        rod(&mut b.v, [t.0 + sx * 2.8, foot + 6.5, t.1 + sz * 2.9], [t.0 + sx * 2.7, foot + 13.0, t.1 - sz * 2.6], 0.18, 0.18, 5, wood);
    }
    let y = foot + 13.0;
    b.cuboid([t.0 - 4.2, y, t.1 - 4.2], [t.0 + 4.2, y + 0.5, t.1 + 4.2], wood);
    b.railing(&rect(t.0 - 4.0, t.1 - 4.0, t.0 + 4.0, t.1 + 4.0), y + 0.5, 2.0, None, wood);
    b.thatch(t, y + 5.0, 6.4, 6.0, straw);
    // the ramp, the grasses and the acacias
    b.stairs(6.0, e, 8.0, foot, rgb(158, 100, 60));
    for (x, z, h) in [(27.5, -7.0, 13.0), (-27.5, -27.0, 14.0), (27.0, -27.5, 16.0)] {
        b.acacia(x, z, h);
    }
    b.border(29.0, 26, 13.0, &[rgb(112, 128, 58), rgb(214, 182, 96), rgb(232, 112, 40)], &p);
    b
}

/// The clubhouse under the volcano: a steep copper-green roof over basalt walls, an observatory with its telescope, a round
/// pavilion, and flame trees.
fn volcano_club(l: &Look) -> Build {
    let mut b = Build::default();
    let basalt = rgb(88, 88, 98);
    let copper = rgb(38, 142, 124);
    let cream = rgb(238, 228, 202);
    let p = Palette { frame: cream, awning: rgb(226, 60, 34), glass: rgb(70, 92, 110), ..house_palette(l, basalt, cream, copper, 2) };
    let foot = 1.6;
    let e = 26.5;
    // basalt: columns side by side, all round
    let columns = |b: &mut Build, c: &[(f32, f32)], y0: f32, y1: f32, r: f32| {
        for i in 0..c.len() {
            let (q, s) = (c[i], c[(i + 1) % c.len()]);
            let len = ((s.0 - q.0).powi(2) + (s.1 - q.1).powi(2)).sqrt();
            let n = (len / (r * 1.8)).ceil().max(1.0) as usize;
            for k in 0..n {
                let t = (k as f32 + 0.5) / n as f32;
                let (x, z) = (q.0 + (s.0 - q.0) * t, q.1 + (s.1 - q.1) * t);
                b.prism(&ring(x, z, r, 6, 0.0), y0, y1 - 0.25 * hash(x, z), scale(basalt, 0.85 + 0.3 * hash(z, x)));
            }
        }
    };
    b.cuboid([-e, -0.5, -e], [e, foot, e], basalt);
    b.pad(-e, -e, e, e, foot + 0.03, rgb(120, 116, 118));
    columns(&mut b, &rect(-e, -e, e, e), -0.5, foot, 1.0);
    let edge = rect(-e + 1.0, -e + 1.0, e - 1.0, e - 1.0);
    for side in 0..4 {
        let (q, r) = (edge[side], edge[(side + 1) % 4]);
        let at = |t: f32| (q.0 + (r.0 - q.0) * t, q.1 + (r.1 - q.1) * t);
        let n = 14;
        for k in 0..n {
            let (a, c) = (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32));
            b.cuboid([a.0 - 0.18, foot, a.1 - 0.18], [a.0 + 0.18, foot + 1.5, a.1 + 0.18], cream);
            if side == 2 && ((a.0 + c.0) * 0.5 - 4.0).abs() < 5.0 {
                continue;
            }
            for y in [0.7, 1.35] {
                beam(&mut b.v, [a.0, foot + y, a.1], [c.0, foot + y, c.1], 0.14, 0.18, UP, cream);
            }
        }
    }
    // the hall: basalt, then cream, under the steep roof
    let hall = |b: &mut Build, r: [f32; 4], rise: f32, ways: &[usize]| {
        let c = rect(r[0], r[1], r[2], r[3]);
        b.walls(&c, foot, foot + 3.0, basalt);
        columns(b, &c, foot, foot + 2.6, 0.7);
        b.walls(&rect(r[0] - 0.2, r[1] - 0.2, r[2] + 0.2, r[3] + 0.2), foot + 2.8, foot + 6.0, cream);
        let c = rect(r[0] - 0.2, r[1] - 0.2, r[2] + 0.2, r[3] + 0.2);
        for &side in ways {
            let len = if side % 2 == 0 { r[2] - r[0] } else { r[3] - r[1] };
            let n = (len / 3.4).round() as usize;
            for i in 0..n {
                b.window(&c, side, (i as f32 + 0.5) / n as f32, 1.6, foot + 3.4, foot + 5.4, &p);
            }
        }
        b.rect_roof(r[0], r[1], r[2], r[3], foot + 6.0, rise, 2.0, Roof::Gable, &Palette { wall: rgb(196, 190, 176), ..p });
        c
    };
    let main = [-19.0, -21.0, 19.0, -4.0];
    hall(&mut b, main, 14.0, &[0, 1, 2, 3]);
    for x in [-21.0, 21.0] {
        for s in [-1.0, 1.0] {
            beam(&mut b.v, [x, foot + 5.8, -12.5 + s * 10.5], [x, foot + 20.0, -12.5], 0.4, 0.8, UP, rgb(186, 98, 48));
        }
        b.window(&rect(-19.0, -21.0, 19.0, -4.0), if x > 0.0 { 1 } else { 3 }, 0.5, 2.2, foot + 8.0, foot + 11.5, &p);
    }
    let g = [-2.5, -4.0, 10.5, 9.0];
    let c = hall(&mut b, g, 10.5, &[1, 3]);
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [4.0 + s * 8.5, foot + 5.8, 11.0], [4.0, foot + 16.5, 11.0], 0.4, 0.8, UP, rgb(186, 98, 48));
    }
    b.doors(&c, 2, foot, 3.6, 4.0, cream, rgb(150, 52, 32));
    b.awning(&c, 2, 8.0, foot + 5.8, 3.2, 1.4, &p);
    for x in [-0.16, 0.0, 0.16] {
        b.window(&c, 2, 0.5 + x, 1.6, foot + 7.4, foot + 10.2 - x.abs() * 6.0, &p);
    }
    // the chimney: a clump of columns
    for (dx, dz, h) in [(0.0, 0.0, 22.0), (1.6, 0.3, 21.0), (0.7, 1.5, 21.4), (-0.9, 1.2, 20.4), (0.6, -1.4, 20.8)] {
        b.prism(&ring(12.0 + dx, -16.0 + dz, 1.0, 6, 0.0), foot + 8.0, foot + h, scale(basalt, 0.9 + 0.2 * hash(dx, dz)));
    }
    rod(&mut b.v, [-6.0, foot + 19.0, -12.5], [-6.0, foot + 26.0, -12.5], 0.14, 0.1, 6, WHITE);
    // the observatory and its telescope
    let (t, r) = ((-14.5, 12.0), 6.6);
    b.drum(t, foot, r - 0.6, foot + 10.0, r - 0.6, basalt);
    columns(&mut b, &ring(t.0, t.1, r - 0.4, 20, 0.0), foot, foot + 10.0, 0.95);
    b.drum(t, foot + 9.8, r + 0.5, foot + 13.4, r + 0.3, cream);
    for k in 0..12 {
        let (s, c) = (TAU * k as f32 / 12.0).sin_cos();
        b.glass = true;
        b.glass_block([t.0 + c * (r + 0.35), foot + 11.6, t.1 + s * (r + 0.35)], [0.12, 1.0, 0.7], [c, 0.0, s], UP, p.glass);
        b.glass = false;
    }
    b.shell([t.0, foot + 13.4, t.1], [r + 0.5, 6.4, r + 0.5], |i, _| scale(copper, if i % 3 == 0 { 0.85 } else { 1.0 }));
    let d = norm([0.55, 0.62, 0.56]);
    let from = [t.0 + d[0] * 3.2, foot + 13.6 + d[1] * 3.2, t.1 + d[2] * 3.2];
    b.join_at(
        {
            let mut s = Build::default();
            rod(&mut s.v, [0.0; 3], mul(d, 4.6), 1.9, 1.9, 4, BLACK);
            rod(&mut s.v, [0.0; 3], mul(d, 9.5), 0.95, 1.15, 12, GOLD);
            rod(&mut s.v, mul(d, 9.4), mul(d, 9.7), 1.3, 1.3, 12, scale(GOLD, 0.75));
            s
        },
        from,
        0.0,
        1.0,
    );
    // the round pavilion
    let (t, r) = ((19.0, 13.0), 5.4);
    b.drum(t, foot, r, foot + 2.6, r, basalt);
    b.drum(t, foot + 2.6, r, foot + 5.4, r, cream);
    for k in 0..12 {
        let (s, c) = (TAU * k as f32 / 12.0).sin_cos();
        b.glass = true;
        b.glass_block([t.0 + c * r, foot + 4.0, t.1 + s * r], [0.12, 0.9, 0.8], [c, 0.0, s], UP, p.glass);
        b.glass = false;
    }
    let cone = [(0.0, 7.4), (1.6, 5.6), (3.6, 3.6), (6.4, 1.3), (8.4, 0.0)];
    lathe(&mut b.v, [t.0, foot + 5.2, t.1], UP, &cone, 24, |i, _| {
        scale(copper, if ((i * 24.0) as usize).is_multiple_of(2) { 1.0 } else { 0.86 })
    });
    b.cap(&ring(t.0, t.1, 7.4, 24, 0.0), foot + 5.2, false, scale(copper, 0.5));
    b.spun([t.0, foot + 13.2, t.1], &[(0.0, 0.5), (0.7, 0.6), (2.6, 0.0)], 8, GOLD);
    // the way in, with its lamps, and the corners' columns
    b.stairs(4.0, e, 8.0, foot, rgb(126, 122, 124));
    for x in [-1.8, 9.8] {
        let z = e + 2.0;
        b.prism(&ring(x, z, 0.9, 6, 0.0), 0.0, 3.0, basalt);
        b.glass = true;
        b.spun([x, 3.0, z], &[(0.0, 0.9), (0.5, 1.5), (1.1, 1.2), (2.4, 0.0)], 10, rgb(255, 196, 62));
        b.glass = false;
    }
    for (x, z) in [(-29.0, 29.0), (29.0, 29.0), (-29.0, -29.0)] {
        for k in 0..6 {
            let (s, c) = (TAU * k as f32 / 6.0).sin_cos();
            b.prism(
                &ring(x + c * 1.9, z + s * 1.9, 1.1, 6, 0.0),
                0.0,
                2.4 + 2.6 * hash(x + c, z + s),
                scale(basalt, 0.9 + 0.3 * hash(c, x)),
            );
        }
        b.prism(&ring(x, z, 1.1, 6, 0.0), 0.0, 5.2, basalt);
    }
    let fire = Some(rgb(224, 60, 34));
    for (x, z, h) in [(-28.5, 8.0, 11.0), (28.0, -26.0, 14.0), (-27.0, -18.0, 10.0)] {
        b.spreading(x, z, h, rgb(96, 70, 52), rgb(64, 112, 44), fire);
    }
    b.border(29.3, 40, 7.5, &[rgb(56, 110, 44), rgb(214, 66, 36), rgb(90, 156, 48), rgb(236, 180, 46)], &p);
    b
}
