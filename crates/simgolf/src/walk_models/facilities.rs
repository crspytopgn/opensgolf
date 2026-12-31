//! The golf academy and the mini golf (sg_core::facilities) as models for the walk camera: the lots both share, in each
//! world's colours, and a clubhouse and centrepieces for each world.
//!
//! They follow the overhead pictures' layout: the academy has its house at the back and its practice lane along the
//! front, a giant golf ball in a mortarboard at the lane's end; the mini golf has four felt lanes round a plaza with the
//! world's centrepiece, a windmill at its front corner and a ticket booth at the back. All is plain coloured geometry of
//! the project's own design. The lots keep the pictures' proportions; what stands on them is smaller, so that it is in scale
//! with the people walking round it.

use super::*;

pub mod benches;
pub mod clubhouses;

use crate::walk_sky::{add, beam, block, lathe, mul, rod, vert, V};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

const UP: V = [0.0, 1.0, 0.0];
const X: V = [1.0, 0.0, 0.0];
const Z: V = [0.0, 0.0, 1.0];
const WHITE: Rgb = [0.96, 0.96, 0.94];
const BLACK: Rgb = [0.12, 0.12, 0.14];
const RED: Rgb = [0.84, 0.16, 0.13];
const YELLOW: Rgb = [0.97, 0.80, 0.20];
const BLUE: Rgb = [0.20, 0.43, 0.86];
const PINK: Rgb = [0.94, 0.42, 0.64];
const GOLD: Rgb = [0.92, 0.73, 0.24];
const WOOD: Rgb = [0.53, 0.36, 0.21];
const STEEL: Rgb = [0.48, 0.50, 0.54];
const STONE: Rgb = [0.60, 0.57, 0.50];
const SNOW: Rgb = [0.94, 0.96, 1.0];
const LEAF: Rgb = [0.24, 0.48, 0.20];
const LAMP: Rgb = [1.0, 0.82, 0.36];
const LAVA: Rgb = [1.0, 0.48, 0.10];

/// One world's take on the two.
#[derive(Clone, Copy)]
struct Look {
    world: &'static str,
    pave: Rgb,
    plaza: Rgb,
    kerb: Rgb,
    felt: Rgb,
    wall: Rgb,
    trim: Rgb,
    roof: Rgb,
    stripe: Rgb,
    flag: Rgb,
    /// The academy's house, plain or upgraded, its front to +z.
    house: fn(&Look, bool) -> Build,
    /// The mini golf's centrepiece, the upgraded course's, and what stands by that one.
    pieces: [fn(&Look) -> Build; 3],
}

const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// The worlds' looks; the last is for any other world whose pack offers the two.
const LOOKS: [Look; 15] = [
    Look {
        world: "alpine",
        pave: rgb(163, 158, 148),
        plaza: rgb(140, 134, 126),
        kerb: rgb(122, 78, 44),
        felt: rgb(53, 152, 70),
        wall: rgb(238, 230, 210),
        trim: rgb(104, 64, 36),
        roof: rgb(135, 82, 47),
        stripe: rgb(204, 40, 36),
        flag: rgb(204, 40, 36),
        house: chalet,
        pieces: [cuckoo_clock, clock_tower, cuckoo_clock],
    },
    Look {
        world: "ancient-egypt",
        pave: rgb(222, 190, 136),
        plaza: rgb(204, 168, 112),
        kerb: rgb(240, 214, 160),
        felt: rgb(39, 152, 130),
        wall: rgb(236, 204, 146),
        trim: rgb(196, 92, 40),
        roof: rgb(48, 98, 183),
        stripe: rgb(40, 150, 190),
        flag: rgb(226, 170, 40),
        house: temple_house,
        pieces: [sphinx, pyramid, sphinx],
    },
    Look {
        world: "bayou",
        pave: rgb(161, 83, 65),
        plaza: rgb(150, 144, 130),
        kerb: rgb(240, 238, 230),
        felt: rgb(57, 147, 72),
        wall: rgb(240, 238, 230),
        trim: rgb(112, 56, 150),
        roof: rgb(88, 97, 111),
        stripe: rgb(112, 56, 150),
        flag: rgb(230, 184, 50),
        house: plantation,
        pieces: [alligator, paddle_wheel, alligator],
    },
    Look {
        world: "dinosaur-island",
        pave: rgb(215, 179, 123),
        plaza: rgb(176, 146, 100),
        kerb: rgb(236, 224, 194),
        felt: rgb(47, 152, 81),
        wall: rgb(232, 216, 180),
        trim: rgb(226, 130, 50),
        roof: rgb(35, 142, 136),
        stripe: rgb(226, 130, 50),
        flag: rgb(226, 130, 50),
        house: cave_house,
        pieces: [dinosaur, skeleton, dinosaur],
    },
    Look {
        world: "haunted",
        pave: rgb(102, 99, 110),
        plaza: rgb(82, 80, 90),
        kerb: rgb(58, 54, 66),
        felt: rgb(76, 127, 56),
        wall: rgb(146, 136, 164),
        trim: rgb(44, 40, 54),
        roof: rgb(80, 69, 107),
        stripe: rgb(236, 124, 30),
        flag: rgb(236, 124, 30),
        house: mansion,
        pieces: [pumpkin, ruined_tower, pumpkin],
    },
    Look {
        world: "japanese-garden",
        pave: rgb(182, 176, 160),
        plaza: rgb(158, 152, 138),
        kerb: rgb(58, 48, 42),
        felt: rgb(57, 143, 66),
        wall: rgb(240, 234, 218),
        trim: rgb(176, 46, 34),
        roof: rgb(84, 92, 106),
        stripe: rgb(200, 50, 40),
        flag: rgb(240, 240, 240),
        house: tea_house,
        pieces: [small_pagoda, pagoda, torii],
    },
    Look {
        world: "jungle-ruins",
        pave: rgb(157, 147, 122),
        plaza: rgb(128, 122, 98),
        kerb: rgb(120, 112, 92),
        felt: rgb(51, 144, 62),
        wall: rgb(190, 176, 140),
        trim: rgb(110, 76, 42),
        roof: rgb(186, 149, 87),
        stripe: rgb(222, 60, 40),
        flag: rgb(236, 150, 30),
        house: jungle_lodge,
        pieces: [jungle_temple, stepped_temple, jaguar],
    },
    Look {
        world: "mediterranean",
        pave: rgb(222, 172, 132),
        plaza: rgb(196, 178, 146),
        kerb: rgb(246, 242, 232),
        felt: rgb(45, 152, 92),
        wall: rgb(250, 248, 242),
        trim: rgb(30, 84, 190),
        roof: rgb(216, 104, 60),
        stripe: rgb(30, 96, 200),
        flag: rgb(30, 96, 200),
        house: villa,
        pieces: [stone_head, lighthouse, stone_head],
    },
    Look {
        world: "moon-base",
        pave: rgb(196, 200, 210),
        plaza: rgb(140, 144, 156),
        kerb: rgb(236, 238, 244),
        felt: rgb(59, 182, 140),
        wall: rgb(236, 238, 244),
        trim: rgb(236, 120, 40),
        roof: rgb(64, 109, 213),
        stripe: rgb(236, 120, 40),
        flag: rgb(60, 110, 220),
        house: moon_dome,
        pieces: [rocket, rocket, moon_rabbit],
    },
    Look {
        world: "nordic",
        pave: rgb(219, 227, 238),
        plaza: rgb(176, 168, 160),
        kerb: rgb(120, 76, 46),
        felt: rgb(38, 140, 110),
        wall: rgb(190, 52, 42),
        trim: rgb(246, 246, 246),
        roof: rgb(238, 242, 250),
        stripe: rgb(196, 40, 40),
        flag: rgb(196, 40, 40),
        house: log_house,
        pieces: [snowman, stave_church, snowman],
    },
    Look {
        world: "outback",
        pave: rgb(195, 108, 66),
        plaza: rgb(176, 90, 52),
        kerb: rgb(236, 222, 190),
        felt: rgb(66, 145, 68),
        wall: rgb(238, 226, 194),
        trim: rgb(36, 96, 62),
        roof: rgb(168, 52, 40),
        stripe: rgb(36, 110, 70),
        flag: rgb(226, 170, 40),
        house: homestead,
        pieces: [red_rock, red_rock, stockman],
    },
    Look {
        world: "safari",
        pave: rgb(187, 151, 104),
        plaza: rgb(140, 104, 66),
        kerb: rgb(110, 76, 44),
        felt: rgb(86, 147, 62),
        wall: rgb(222, 196, 144),
        trim: rgb(112, 72, 40),
        roof: rgb(205, 165, 96),
        stripe: rgb(196, 64, 36),
        flag: rgb(232, 160, 40),
        house: safari_lodge,
        pieces: [giraffes, giraffes, elephant],
    },
    Look {
        world: "sugar-island",
        pave: rgb(252, 222, 200),
        plaza: rgb(206, 146, 86),
        kerb: rgb(255, 250, 250),
        felt: rgb(135, 223, 180),
        wall: rgb(255, 240, 226),
        trim: rgb(236, 84, 140),
        roof: rgb(250, 155, 195),
        stripe: rgb(236, 84, 140),
        flag: rgb(120, 200, 240),
        house: cake_house,
        pieces: [gumball_machine, sundae, gumball_machine],
    },
    Look {
        world: "volcanic-islands",
        pave: rgb(82, 82, 88),
        plaza: rgb(66, 66, 70),
        kerb: rgb(232, 224, 200),
        felt: rgb(51, 142, 74),
        wall: rgb(236, 228, 206),
        trim: rgb(196, 70, 30),
        roof: rgb(36, 133, 115),
        stripe: rgb(226, 120, 30),
        flag: rgb(226, 120, 30),
        house: lava_house,
        pieces: [volcano, volcano, torch_hut],
    },
    Look {
        world: "",
        pave: rgb(182, 176, 160),
        plaza: rgb(158, 152, 138),
        kerb: rgb(240, 238, 230),
        felt: rgb(57, 143, 66),
        wall: rgb(238, 230, 210),
        trim: rgb(104, 64, 36),
        roof: rgb(150, 70, 50),
        stripe: rgb(204, 40, 36),
        flag: rgb(204, 40, 36),
        house: villa,
        pieces: [clock_tower, clock_tower, clock_tower],
    },
];

/// How many looks there are (each plain and upgraded: two variants of `model`).
#[cfg(test)]
pub const VARIANTS: usize = LOOKS.len() * 2;

/// The worlds with a look of their own.
#[cfg(test)]
pub fn worlds() -> impl Iterator<Item = &'static str> {
    LOOKS.iter().map(|l| l.world).filter(|w| !w.is_empty())
}

/// The variant of `super::model` for a building in a world.
pub fn variant(world: &str, upgraded: bool) -> usize {
    let look = LOOKS.iter().position(|l| l.world == world).unwrap_or(LOOKS.len() - 1);
    look * 2 + upgraded as usize
}

/// A lot's half width in the overhead pictures' units, and the size of one of those in metres.
const UNIT: f32 = 25.0 * 0.9144 / 96.0;

fn lot(up: bool) -> f32 {
    if up {
        190.0 * UNIT
    } else {
        142.0 * UNIT
    }
}

/// Where the windmill's sails turn: their middle, and their size.
fn mill(up: bool) -> ((f32, f32), f32) {
    if up {
        ((-150.0 * UNIT, 146.0 * UNIT), 1.3)
    } else {
        ((-104.0 * UNIT, 100.0 * UNIT), 1.05)
    }
}

/// Where the academy's flag flies: its pole and its height.
fn flagpole(up: bool) -> ((f32, f32), f32) {
    let e = lot(up);
    ((e - 3.0, e - if up { 28.0 } else { 23.0 }), if up { 15.0 } else { 12.0 })
}

pub(super) fn academy(variant: usize) -> Build {
    let (l, up) = (&LOOKS[variant / 2 % LOOKS.len()], variant % 2 == 1);
    let mut b = Build::default();
    let e = lot(up);
    let z = if up { 145.0 } else { 95.0 } * UNIT;
    b.ground(l, e);
    // the lane: felt, with mats to hit from, a bucket of balls by each
    let half = 31.0 * UNIT * 0.8;
    b.lane(l, (0.0, z), (e * 2.0 - 5.0, half * 2.0));
    let mats: &[f32] = if up { &[-123.0, -41.0, 41.0, 123.0] } else { &[-41.0, 41.0] };
    for (k, &x) in mats.iter().enumerate() {
        let x = x * UNIT;
        b.cuboid([x - 1.9, 0.14, z - 1.3], [x + 1.9, 0.25, z + 1.3], BLACK);
        b.cuboid([x - 1.7, 0.25, z - 1.1], [x + 1.7, 0.29, z + 1.1], scale(l.felt, 0.75));
        b.cuboid([x - 1.3, 0.29, z + 0.2], [x + 1.3, 0.32, z + 0.28], WHITE);
        b.ball([x + 0.4, 0.38, z + 0.7], 0.09, WHITE);
        b.bucket((x + 2.8, z + 0.9), [l.stripe, YELLOW, BLUE, l.stripe][k]);
    }
    // the nets at its ends
    if up {
        for q in [-2.6, 2.6] {
            b.join(net(l), (e - 1.8, z + q), -FRAC_PI_2, 0.8);
        }
        b.join(net(l), (-e + 1.8, z), FRAC_PI_2, 0.8);
    } else {
        b.join(net(l), (e - 1.8, z), -FRAC_PI_2, 0.8);
    }
    // the sign: the ball, on its tee and in its mortarboard
    let (at, k) = if up { ((-e + 8.5, z - 14.0), 1.25) } else { ((-e + 5.0, z - 1.4), 1.0) };
    b.join(scholar(l), at, 0.0, k);
    if up {
        b.join(blackboard(), (24.0, z - 9.0), -0.3, 1.2);
        b.join(blackboard(), (-20.0, z - 9.0), 0.3, 1.2);
    } else {
        b.join(blackboard(), (14.0, z - 7.6), -0.3, 1.2);
    }
    b.join((l.house)(l, up), (0.0, if up { -15.0 } else { -12.0 }), 0.0, if up { 1.45 } else { 1.25 });
    b.flowers(l, (-e + 4.5, -e + 4.5), 3.2);
    b.shrub(e - 5.0, -e + 5.0, 1.5, &planting(l), false);
    let ((x, z), h) = flagpole(up);
    rod(&mut b.v, [x, 0.0, z], [x, h, z], 0.12, 0.08, 6, WHITE);
    b.ball([x, h + 0.15, z], 0.25, GOLD);
    b.trimmed()
}

pub(super) fn mini_golf(variant: usize) -> Build {
    let (l, up) = (&LOOKS[variant / 2 % LOOKS.len()], variant % 2 == 1);
    let mut b = Build::default();
    let e = lot(up);
    let (m, w) = if up { (161.0 * UNIT, 206.0 * UNIT) } else { (111.0 * UNIT, 150.0 * UNIT) };
    b.ground(l, e);
    // the plaza in the middle, in its kerb
    let r = if up { 27.0 } else { 17.5 };
    b.cap(&ring(0.0, 0.0, r + 0.5, 40, 0.0), 0.12, true, l.kerb);
    b.cap(&ring(0.0, 0.0, r, 40, 0.0), 0.15, true, l.plaza);
    // a lane along each side: a white-lined tee, the hole and its flag, a stray ball
    let half = 3.1;
    for k in 0..4 {
        let at = |a: f32, o: f32| match k {
            0 => (a, m + o),
            1 => (m + o, -a),
            2 => (-a, -m - o),
            _ => (-m - o, a),
        };
        let c = at(0.0, 0.0);
        b.lane(l, c, if k % 2 == 0 { (w, half * 2.0) } else { (half * 2.0, w) });
        let t = at(-w * 0.5 + 2.6, 0.0);
        b.cuboid([t.0 - 0.9, 0.14, t.1 - 0.9], [t.0 + 0.9, 0.25, t.1 + 0.9], scale(l.felt, 0.7));
        let h = at(w * 0.5 - 3.0, -0.4);
        b.cap(&ring(h.0, h.1, 0.3, 10, 0.0), 0.24, true, BLACK);
        rod(&mut b.v, [h.0, 0.1, h.1], [h.0, 2.6, h.1], 0.05, 0.05, 5, WHITE);
        let col = [RED, YELLOW, BLUE, RED][k];
        b.sheet(&[[h.0, 2.6, h.1], [h.0 + 0.9, 2.3, h.1], [h.0, 2.0, h.1]], col);
        for (a, o) in [(-3.0, 1.2), (5.5, -1.4)] {
            let p = at(a, o);
            b.ball([p.0, 0.27, p.1], 0.13, [RED, YELLOW, BLUE, PINK][k]);
        }
    }
    // what is in the way: a mill at the front corner, a ramp and a loop the loop
    let ((x, z), k) = mill(up);
    b.join(windmill(l), (x, z), 0.0, k);
    b.ramp(l, (m, w * 0.5 - 11.0));
    b.loop_the_loop(l, (-w * 0.5 + 12.0, -m), if up { 3.4 } else { 2.7 });
    // the ticket booth at the back
    let p = if up { 156.0 } else { 109.0 } * UNIT;
    b.join(booth(l), (p, -p), 0.0, if up { 1.3 } else { 1.1 });
    // flowers at the other two corners, between poles strung with pennants
    let c = e - 3.6;
    b.flowers(l, (c, c), 2.9);
    b.flowers(l, (-c, -c), 2.9);
    let q = e - 1.0;
    b.pennants([q, 6.5, q], [q, 6.5, -e + 16.0]);
    b.pennants([-q, 6.5, -q], [-q, 6.5, e - 18.0]);
    // and the world's own piece
    if up {
        b.join((l.pieces[1])(l), (0.0, 0.0), 0.0, 1.7);
        b.join((l.pieces[2])(l), (17.0, 13.0), -FRAC_PI_4 * 0.5, 0.95);
        b.shrub(-15.0, -14.0, 1.8, &planting(l), false);
    } else {
        b.join((l.pieces[0])(l), (0.0, 0.0), -FRAC_PI_4 * 0.5, 1.35);
    }
    b.trimmed()
}

/// The parts that move, at time `t`: the mill's sails (`kind` the mini golf) or the academy's flag, in world units.
pub fn moving(mini_golf: bool, variant: usize, t: f32) -> Vec<Vert> {
    let (l, up) = (&LOOKS[variant / 2 % LOOKS.len()], variant % 2 == 1);
    let mut b = Build::default();
    if mini_golf {
        let ((x, z), k) = mill(up);
        b.join(sails(l, t * 0.7), (x, z), 0.0, k);
    } else {
        let ((x, z), h) = flagpole(up);
        let n = 7;
        let (len, tall) = (4.6, 2.8);
        let at = |i: usize, y: f32| {
            let s = i as f32 / n as f32;
            [x - s * len, h - 0.2 - y * tall - s * 0.25, z + (s * 7.0 - t * 4.0).sin() * 0.5 * s]
        };
        for i in 0..n {
            b.sheet(&[at(i, 0.0), at(i + 1, 0.0), at(i + 1, 1.0), at(i, 1.0)], scale(l.flag, 1.0 - 0.12 * (i % 2) as f32));
        }
    }
    metres(b)
}

/// What of a placed lot takes an outline: all but its paving and felt. Those lie so flat and wide that the outline's shell,
/// drawn pushed back from the eye, would show through them from afar. `ground` is the lot's own height.
pub fn inked(v: &[Vert], ground: f32) -> Vec<Vert> {
    v.chunks_exact(3).filter(|t| t.iter().any(|p| p.normal[1] < 0.99 || p.pos[1] > ground + 0.3 * M)).flatten().copied().collect()
}

/// A world's greenery and window colours, for the parts of `Build` that take a palette.
fn planting(l: &Look) -> Palette {
    let p = Palette {
        wall: l.wall,
        trim: l.trim,
        roof: l.roof,
        awning: l.stripe,
        stone: l.pave,
        door: scale(l.trim, 0.85),
        rail: l.kerb,
        ..clubhouse_palette(0)
    };
    match l.world {
        "nordic" => Palette { leaf: [0.80, 0.88, 0.90], leaf_dark: [0.24, 0.40, 0.34], flower: RED, ..p },
        "haunted" => Palette { leaf: [0.32, 0.36, 0.22], leaf_dark: [0.22, 0.20, 0.26], flower: [0.60, 0.36, 0.74], glass: LAMP, ..p },
        "sugar-island" => Palette { leaf: [0.98, 0.66, 0.80], leaf_dark: [0.56, 0.86, 0.72], flower: YELLOW, ..p },
        "moon-base" => Palette { leaf: [0.30, 0.72, 0.62], leaf_dark: [0.86, 0.40, 0.62], flower: [0.60, 0.80, 0.98], ..p },
        "outback" | "safari" => Palette { leaf: [0.48, 0.52, 0.28], leaf_dark: [0.34, 0.40, 0.20], flower: [0.92, 0.52, 0.16], ..p },
        "volcanic-islands" => Palette { leaf: [0.28, 0.54, 0.18], leaf_dark: [0.20, 0.40, 0.14], flower: RED, ..p },
        _ => p,
    }
}

/// The parts of the lots.
impl Build {
    /// Another part, turned by `yaw` (its front, +z, towards +x) and made `k` times as large, at `at`.
    fn join(&mut self, part: Build, at: (f32, f32), yaw: f32, k: f32) {
        self.join_at(part, [at.0, 0.0, at.1], yaw, k);
    }

    fn join_at(&mut self, part: Build, at: V, yaw: f32, k: f32) {
        let (s, c) = yaw.sin_cos();
        let turn = |v: V| [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s];
        self.v.extend(part.v.into_iter().map(|mut v| {
            v.pos = add(at, mul(turn(v.pos), k));
            v.normal = turn(v.normal);
            v
        }));
    }

    /// The model with nothing reaching far under the ground (a mound is the top of a whole ball).
    fn trimmed(mut self) -> Build {
        for v in &mut self.v {
            v.pos[1] = v.pos[1].max(-0.5);
        }
        self
    }

    /// The part turned by `yaw`: a long piece, side on to the front.
    fn turned(self, yaw: f32) -> Build {
        let mut b = Build::default();
        b.join(self, (0.0, 0.0), yaw, 1.0);
        b
    }

    /// A thin flat shape seen from both sides.
    fn sheet(&mut self, p: &[V], col: Rgb) {
        let n = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        self.poly(p, sub(p[0], n), col);
        self.poly(p, add(p[0], n), col);
    }

    /// The corners from the `from`th on marked as glass, when it is glass that is being built.
    fn mark_glass(&mut self, from: usize) {
        if self.glass {
            for v in &mut self.v[from..] {
                v.uv = glass_uv([v.color[0], v.color[1], v.color[2]]);
            }
        }
    }

    /// A block (`walk_sky::block`), marked when it is glass.
    fn glass_block(&mut self, c: V, h: V, x: V, y: V, col: Rgb) {
        let from = self.v.len();
        block(&mut self.v, c, h, x, y, col);
        self.mark_glass(from);
    }

    /// A smooth rounded shape: an ellipsoid of radii `r`.
    fn egg(&mut self, c: V, r: V, col: Rgb) {
        let from = self.v.len();
        let (nu, nv) = (12, 8);
        let at = |i: usize, j: usize| {
            let (u, v) = (TAU * i as f32 / nu as f32, PI * j as f32 / nv as f32);
            let d = [v.sin() * u.cos(), v.cos(), v.sin() * u.sin()];
            let p = [c[0] + d[0] * r[0], c[1] + d[1] * r[1], c[2] + d[2] * r[2]];
            vert(p, norm([d[0] / r[0], d[1] / r[1], d[2] / r[2]]), col)
        };
        for i in 0..nu {
            for j in 0..nv {
                let (a, b, cc, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                if j > 0 {
                    self.v.extend([a, b, cc]);
                }
                if j + 1 < nv {
                    self.v.extend([a, cc, d]);
                }
            }
        }
        self.mark_glass(from);
    }

    /// A round upright shape through `profile`'s (height, radius) points, from `at`.
    fn spun(&mut self, at: V, profile: &[(f32, f32)], seg: usize, col: Rgb) {
        let from = self.v.len();
        lathe(&mut self.v, at, UP, profile, seg, |_, _| col);
        self.mark_glass(from);
    }

    /// A drum or cone, capped: radii `r0` at `y0` and `r1` at `y1`.
    fn drum(&mut self, at: (f32, f32), y0: f32, r0: f32, y1: f32, r1: f32, col: Rgb) {
        // (its rims doubled, so that its side shades as a side)
        let e = (y1 - y0) * 0.01;
        self.spun([at.0, y0, at.1], &[(0.0, r0), (e, r0), (y1 - y0 - e, r1), (y1 - y0, r1)], 16, col);
        self.cap(&ring(at.0, at.1, r1, 16, 0.0), y1, true, col);
    }

    /// A limb: a rod with rounded ends.
    fn limb(&mut self, a: V, b: V, ra: f32, rb: f32, col: Rgb) {
        rod(&mut self.v, a, b, ra, rb, 8, col);
        self.egg(b, [rb; 3], col);
    }

    /// A row of limbs through `p`'s points and radii.
    fn chain(&mut self, p: &[(V, f32)], col: Rgb) {
        for w in p.windows(2) {
            self.limb(w[0].0, w[1].0, w[0].1, w[1].1, col);
        }
    }

    /// The paved lot, in its kerb.
    fn ground(&mut self, l: &Look, e: f32) {
        // (above the overhead picture of the lot, which the ground is painted with)
        self.pad(-e, -e, e, e, 0.09, l.pave);
        let t = 0.35;
        for s in [-1.0, 1.0] {
            self.cuboid([s * (e - t) - t, 0.0, -e], [s * (e - t) + t, 0.4, e], l.kerb);
            self.cuboid([-e, 0.0, s * (e - t) - t], [e, 0.4, s * (e - t) + t], l.kerb);
        }
    }

    /// A felt lane with its kerb, `size` across in x and z.
    fn lane(&mut self, l: &Look, c: (f32, f32), size: (f32, f32)) {
        let (hx, hz) = (size.0 * 0.5, size.1 * 0.5);
        self.pad(c.0 - hx, c.1 - hz, c.0 + hx, c.1 + hz, 0.17, l.felt);
        // mown in bands
        let long_x = hx > hz;
        let n = ((hx.max(hz) * 2.0) / 3.0) as usize;
        for k in (0..n).step_by(2) {
            let (t0, t1) = (k as f32 / n as f32 * 2.0 - 1.0, (k + 1) as f32 / n as f32 * 2.0 - 1.0);
            let q = if long_x {
                [c.0 + hx * t0, c.1 - hz, c.0 + hx * t1, c.1 + hz]
            } else {
                [c.0 - hx, c.1 + hz * t0, c.0 + hx, c.1 + hz * t1]
            };
            self.pad(q[0], q[1], q[2], q[3], 0.20, scale(l.felt, 1.12));
        }
        let t = 0.25;
        for s in [-1.0, 1.0] {
            self.cuboid([c.0 + s * hx - t, 0.0, c.1 - hz - t], [c.0 + s * hx + t, 0.45, c.1 + hz + t], l.kerb);
            self.cuboid([c.0 - hx - t, 0.0, c.1 + s * hz - t], [c.0 + hx + t, 0.45, c.1 + s * hz + t], l.kerb);
        }
    }

    fn bucket(&mut self, at: (f32, f32), col: Rgb) {
        self.drum(at, 0.12, 0.42, 1.0, 0.55, col);
        for k in 0..7 {
            let a = TAU * k as f32 / 6.0;
            let r = if k == 6 { 0.0 } else { 0.3 };
            self.ball([at.0 + a.cos() * r, if k == 6 { 1.2 } else { 1.05 }, at.1 + a.sin() * r], 0.17, WHITE);
        }
    }

    /// A round flower bed in the world's colours.
    fn flowers(&mut self, l: &Look, at: (f32, f32), r: f32) {
        let p = planting(l);
        self.prism(&ring(at.0, at.1, r, 12, 0.0), 0.0, 0.35, l.kerb);
        self.prism(&ring(at.0, at.1, r - 0.25, 12, 0.0), 0.35, 0.45, p.leaf);
        let cols = [p.flower, l.stripe, YELLOW, WHITE, l.flag];
        for k in 0..26 {
            let a = k as f32 * 2.4;
            let q = (r - 0.55) * ((k as f32 + 0.5) / 26.0).sqrt();
            let (x, z) = (at.0 + a.cos() * q, at.1 + a.sin() * q);
            let y = 1.25 - 0.5 * q / r;
            self.cuboid([x - 0.04, 0.4, z - 0.04], [x + 0.04, y, z + 0.04], p.leaf_dark);
            self.ball([x, y, z], 0.26, cols[k % cols.len()]);
        }
    }

    /// A string of pennants between the tops of two poles.
    fn pennants(&mut self, p: V, q: V) {
        for a in [p, q] {
            rod(&mut self.v, [a[0], 0.0, a[2]], a, 0.11, 0.08, 6, WHITE);
            self.ball(a, 0.18, GOLD);
        }
        let n = 14;
        let at = |i: usize| {
            let t = i as f32 / n as f32;
            [p[0] + (q[0] - p[0]) * t, p[1] - 0.2 - 5.0 * t * (1.0 - t), p[2] + (q[2] - p[2]) * t]
        };
        for i in 0..n {
            let (a, c) = (at(i), at(i + 1));
            rod(&mut self.v, a, c, 0.025, 0.025, 3, WHITE);
            let mid = add(mul(add(a, c), 0.5), [0.0, -1.0, 0.0]);
            let d = mul(sub(c, a), 0.15);
            self.sheet(&[add(a, d), sub(c, d), mid], [RED, YELLOW, BLUE, WHITE][i % 4]);
        }
    }

    /// A little hill across a lane that runs along z.
    fn ramp(&mut self, l: &Look, at: (f32, f32)) {
        let (w, d, h) = (2.6, 2.9, 1.0);
        let (x, z) = at;
        for s in [-1.0, 1.0] {
            self.poly(
                &[[x - w, 0.13, z + s * d], [x + w, 0.13, z + s * d], [x + w, h, z], [x - w, h, z]],
                [x, -3.0, z],
                scale(l.felt, if s > 0.0 { 1.2 } else { 1.05 }),
            );
            self.poly(&[[x + s * w, 0.1, z - d], [x + s * w, 0.1, z + d], [x + s * w, h, z]], [x, 0.3, z], l.kerb);
        }
    }

    /// A loop the loop on a lane that runs along x.
    fn loop_the_loop(&mut self, l: &Look, at: (f32, f32), r: f32) {
        let n = 24;
        let w = 0.9;
        let p = |i: usize, side: f32| {
            let t = i as f32 / n as f32;
            let a = -FRAC_PI_2 + TAU * t;
            [at.0 + r * a.cos(), r + 0.2 + r * a.sin(), at.1 + (t - 0.5) * 2.2 + side * w]
        };
        for i in 0..n {
            let col = if (i / 2) % 2 == 0 { l.stripe } else { WHITE };
            self.sheet(&[p(i, -1.0), p(i, 1.0), p(i + 1, 1.0), p(i + 1, -1.0)], col);
            for s in [-1.0, 1.0] {
                rod(&mut self.v, p(i, s), p(i + 1, s), 0.1, 0.1, 5, WHITE);
            }
        }
        for s in [-1.0, 1.0] {
            let x = at.0 + s * (r + 0.1);
            rod(&mut self.v, [x, 0.0, at.1 + s * 0.5], [x, r + 0.2, at.1 + s * 0.5], 0.1, 0.1, 6, STEEL);
        }
    }

    /// A clock face looking along `n`, `r` across, its middle at `c`.
    fn clock(&mut self, c: V, n: V, r: f32) {
        let side = cross(UP, n);
        lathe(&mut self.v, c, n, &[(0.0, r), (0.12, r), (0.12, r * 0.86)], 20, |_, _| GOLD);
        lathe(&mut self.v, c, n, &[(0.09, r * 0.88), (0.1, 0.0)], 20, |_, _| WHITE);
        let f = add(c, mul(n, 0.16));
        for k in 0..12 {
            let a = TAU * k as f32 / 12.0;
            let d = add(mul(side, a.cos()), mul(UP, a.sin()));
            beam(&mut self.v, add(f, mul(d, r * 0.68)), add(f, mul(d, r * 0.82)), r * 0.07, 0.03, n, BLACK);
        }
        beam(&mut self.v, f, add(f, mul(UP, r * 0.62)), r * 0.08, 0.05, n, BLACK);
        beam(&mut self.v, f, add(f, add(mul(side, r * 0.4), mul(UP, r * 0.14))), r * 0.1, 0.05, n, BLACK);
    }

    /// A square roof with its corners turned up: the eaves `r` out from the middle, rising `h`, down to `w` across.
    fn eaves(&mut self, at: (f32, f32), y: f32, r: f32, w: f32, h: f32, col: Rgb) {
        let c = |s: (f32, f32), q: f32, y: f32| [at.0 + s.0 * q, y, at.1 + s.1 * q];
        let k = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for i in 0..4 {
            let (a, b) = (k[i], k[(i + 1) % 4]);
            let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
            // (each side sags between its corners)
            let (ca, cb) = (c(a, r * 1.06, y + h * 0.3), c(b, r * 1.06, y + h * 0.3));
            let m = c(mid, r, y);
            let (ta, tb) = (c(a, w, y + h), c(b, w, y + h));
            let tm = c(mid, w, y + h);
            let inside = [at.0, y - 4.0, at.1];
            self.poly(&[ca, m, tm, ta], inside, col);
            self.poly(&[m, cb, tb, tm], inside, scale(col, 0.92));
            let above = [at.0, y + 6.0, at.1];
            let low = c((0.0, 0.0), 0.0, y + h * 0.2);
            self.poly(&[ca, m, low], above, scale(col, 0.6));
            self.poly(&[m, cb, low], above, scale(col, 0.6));
            for (p, q) in [(ca, m), (m, cb)] {
                beam(&mut self.v, p, q, 0.16, 0.22, UP, scale(col, 0.75));
            }
            beam(&mut self.v, ca, ta, 0.2, 0.2, UP, scale(col, 0.8));
        }
        self.cap(&rect(at.0 - w, at.1 - w, at.0 + w, at.1 + w), y + h, true, col);
    }

    /// A round thatched roof, shaggy at its edge.
    fn thatch(&mut self, at: (f32, f32), y: f32, r: f32, h: f32, col: Rgb) {
        let rows = 4;
        for k in 0..rows {
            let t = k as f32 / rows as f32;
            let (y0, r0) = (y + h * t, r * (1.0 - t * 0.92));
            let r1 = r * (1.0 - (t + 1.0 / rows as f32) * 0.92);
            self.spun(
                [at.0, y0 - 0.3, at.1],
                &[(0.0, r0), (h / rows as f32 + 0.35, r1.max(0.05))],
                14,
                scale(col, 1.0 - 0.09 * (k % 2) as f32),
            );
        }
        self.cap(&ring(at.0, at.1, r, 14, 0.0), y - 0.3, false, scale(col, 0.6));
        self.ball([at.0, y + h, at.1], 0.3, scale(col, 0.8));
    }

    /// A round hut under thatch, its door to the front.
    fn hut(&mut self, l: &Look, at: (f32, f32), r: f32, h: f32) {
        self.drum(at, 0.0, r + 0.3, 0.4, r + 0.3, l.trim);
        self.drum(at, 0.4, r, h, r, l.wall);
        for k in 0..10 {
            let a = TAU * (k as f32 + 0.5) / 10.0;
            let (x, z) = (at.0 + a.cos() * r, at.1 + a.sin() * r);
            rod(&mut self.v, [x, 0.0, z], [x, h, z], 0.13, 0.13, 5, l.trim);
        }
        self.cuboid([at.0 - 0.75, 0.4, at.1 + r - 0.3], [at.0 + 0.75, 2.8, at.1 + r + 0.08], scale(l.trim, 0.6));
        self.thatch(at, h, r * 1.45, r * 1.25, l.roof);
    }

    /// A porch along a wall's front: a floor, posts every `step` and a sloping roof.
    fn porch(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32, post: Rgb, roof: Rgb) {
        // (a little above the house's own doorstep, which it covers)
        self.cuboid([x0, 0.0, z0], [x1, 0.54, z1], scale(post, 0.8));
        let n = ((x1 - x0) / 3.2).round().max(1.0) as usize;
        for k in 0..=n {
            let x = x0 + 0.3 + (x1 - x0 - 0.6) * k as f32 / n as f32;
            self.cuboid([x - 0.16, 0.5, z1 - 0.5], [x + 0.16, h, z1 - 0.18], post);
        }
        self.slope(
            [x0 - 0.4, h, z1 + 0.4],
            [x1 + 0.4, h, z1 + 0.4],
            [x1 + 0.4, h + 1.1, z0],
            [x0 - 0.4, h + 1.1, z0],
            [(x0 + x1) * 0.5, -9.0, z0],
            roof,
        );
        self.poly(
            &[[x0 - 0.4, h, z1 + 0.4], [x1 + 0.4, h, z1 + 0.4], [x1 + 0.4, h + 1.1, z0], [x0 - 0.4, h + 1.1, z0]],
            [(x0 + x1) * 0.5, 40.0, z0],
            scale(roof, 0.6),
        );
    }

    /// A dome on a drum.
    fn dome(&mut self, at: (f32, f32), y: f32, r: f32, h: f32, col: Rgb) {
        let p: Vec<(f32, f32)> = (0..=7).map(|k| (FRAC_PI_2 * k as f32 / 7.0).sin_cos()).map(|(s, c)| (s * h, c * r)).collect();
        self.spun([at.0, y, at.1], &p, 20, col);
    }

    /// A square-sided block with sloping sides, for ruins and pyramids: half widths `w0` at `y0` and `w1` at `y1`.
    fn step(&mut self, at: (f32, f32), y0: f32, w0: f32, y1: f32, w1: f32, col: Rgb) {
        let c = |w: f32| rect(at.0 - w, at.1 - w, at.0 + w, at.1 + w);
        let (lo, hi) = (c(w0), c(w1));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.poly(
                &[[lo[i].0, y0, lo[i].1], [lo[j].0, y0, lo[j].1], [hi[j].0, y1, hi[j].1], [hi[i].0, y1, hi[i].1]],
                [at.0, (y0 + y1) * 0.5, at.1],
                col,
            );
        }
        self.cap(&hi, y1, true, scale(col, 1.06));
    }
}

// ---- what stands on both lots ----

/// The academy's sign: a golf ball the size of a shed, on its tee and in a mortarboard.
fn scholar(l: &Look) -> Build {
    let mut b = Build::default();
    b.drum((0.0, 0.0), 0.0, 3.7, 0.6, 3.6, l.kerb);
    b.drum((0.0, 0.0), 0.6, 3.1, 1.3, 2.9, l.trim);
    b.spun([0.0, 1.3, 0.0], &[(0.0, 0.8), (1.2, 0.6), (2.6, 0.7), (3.7, 1.7), (3.9, 1.9)], 16, l.stripe);
    let (r, y) = (3.2, 7.6);
    let n = 14;
    let p: Vec<(f32, f32)> = (0..=n).map(|k| PI * k as f32 / n as f32).map(|a| (-a.cos() * r, a.sin() * r)).collect();
    b.spun([0.0, y, 0.0], &p, 24, WHITE);
    // its dimples
    let count = 130;
    for i in 0..count {
        let v = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let a = PI * (1.0 + 5.0_f32.sqrt()) * i as f32;
        let q = (1.0 - v * v).sqrt();
        let d = [q * a.cos(), v, q * a.sin()];
        let (u, w) = crate::walk_sky::frame(d);
        let c = add([0.0, y, 0.0], mul(d, r + 0.005));
        let dot: Vec<V> = (0..6).map(|k| TAU * k as f32 / 6.0).map(|t| add(c, add(mul(u, t.cos() * 0.2), mul(w, t.sin() * 0.2)))).collect();
        b.poly(&dot, [0.0, y, 0.0], [0.80, 0.81, 0.84]);
    }
    let navy = [0.15, 0.16, 0.30];
    let top = y + r;
    b.drum((0.0, 0.0), top - 1.4, 2.5, top + 0.1, 2.6, navy);
    let (s, c) = 0.35_f32.sin_cos();
    let (ax, az) = ([c, 0.0, s], [-s, 0.0, c]);
    block(&mut b.v, [0.0, top + 0.3, 0.0], [3.6, 0.2, 3.6], ax, UP, navy);
    b.drum((0.0, 0.0), top + 0.5, 0.35, top + 0.75, 0.3, GOLD);
    let corner = add(mul(ax, -3.5), mul(az, 3.5));
    let edge = [corner[0], top + 0.55, corner[2]];
    rod(&mut b.v, [0.0, top + 0.6, 0.0], edge, 0.1, 0.1, 5, GOLD);
    rod(&mut b.v, edge, sub(edge, [0.0, 2.0, 0.0]), 0.1, 0.1, 5, GOLD);
    rod(&mut b.v, sub(edge, [0.0, 1.9, 0.0]), sub(edge, [0.0, 3.0, 0.0]), 0.18, 0.4, 8, GOLD);
    b
}

/// A practice net with a bull's eye, facing +z.
fn net(l: &Look) -> Build {
    let mut b = Build::default();
    let (w, h) = (3.0, 7.0);
    for s in [-1.0, 1.0] {
        rod(&mut b.v, [s * w, 0.0, 0.0], [s * w, h, 0.0], 0.16, 0.16, 6, l.trim);
        rod(&mut b.v, [s * w, h * 0.8, 0.0], [s * w, 0.0, -1.6], 0.1, 0.1, 5, l.trim);
    }
    rod(&mut b.v, [-w, h, 0.0], [w, h, 0.0], 0.16, 0.16, 6, l.trim);
    for k in 1..12 {
        let x = -w + 2.0 * w * k as f32 / 12.0;
        rod(&mut b.v, [x, 0.2, -0.05], [x, h, -0.05], 0.03, 0.03, 3, WHITE);
    }
    for k in 1..13 {
        let y = h * k as f32 / 13.0;
        rod(&mut b.v, [-w, y, -0.05], [w, y, -0.05], 0.03, 0.03, 3, WHITE);
    }
    for (k, (r, col)) in [(2.1, RED), (1.45, WHITE), (0.8, RED)].into_iter().enumerate() {
        let z = 0.06 + k as f32 * 0.06;
        // (only the widest has a back of its own, or the three would share one)
        let back = if k == 0 { -0.1 } else { 0.0 };
        lathe(&mut b.v, [0.0, 3.9, 0.0], Z, &[(back, 0.0), (back, r), (z, r)], 20, |_, _| col);
        let face: Vec<V> = ring(0.0, 3.9, r, 20, 0.0).into_iter().map(|(x, y)| [x, y, z]).collect();
        b.poly(&face, [0.0, 3.9, -1.0], col);
    }
    b
}

/// The lesson on a blackboard, facing +z.
fn blackboard() -> Build {
    let mut b = Build::default();
    for s in [-1.0, 1.0] {
        rod(&mut b.v, [s * 1.3, 0.0, 0.5], [s * 1.1, 3.6, 0.0], 0.09, 0.08, 5, WOOD);
    }
    rod(&mut b.v, [0.0, 0.0, -1.4], [0.0, 3.4, -0.1], 0.08, 0.08, 5, WOOD);
    b.cuboid([-1.8, 1.1, 0.2], [1.8, 3.4, 0.4], WOOD);
    b.cuboid([-1.6, 1.3, 0.4], [1.6, 3.2, 0.45], [0.14, 0.24, 0.20]);
    // the ball's flight, chalked
    let at = |k: usize| {
        let t = k as f32 / 10.0;
        [-1.3 + 2.4 * t, 1.6 + 4.4 * t * (1.0 - t), 0.47]
    };
    for k in 0..10 {
        beam(&mut b.v, at(k), at(k + 1), 0.05, 0.02, Z, WHITE);
    }
    b.cuboid([-1.4, 1.52, 0.45], [1.4, 1.57, 0.47], YELLOW);
    b
}

/// The windmill hole, without its sails: a tapering mill whose door is a tunnel for the ball.
fn windmill(l: &Look) -> Build {
    let mut b = Build::default();
    let at = |r: f32, y: f32| ring(0.0, 0.0, r, 8, OCT).into_iter().map(move |(x, z)| [x, y, z]).collect::<Vec<V>>();
    let mut band = |r0: f32, y0: f32, r1: f32, y1: f32, col: Rgb| {
        let (p, q) = (at(r0, y0), at(r1, y1));
        for i in 0..8 {
            let j = (i + 1) % 8;
            b.poly(&[p[i], p[j], q[j], q[i]], [0.0, (y0 + y1) * 0.5, 0.0], col);
        }
    };
    band(3.55, 0.0, 3.45, 0.9, l.trim);
    band(3.4, 0.9, 2.5, 6.6, l.wall);
    band(2.65, 6.3, 2.6, 6.9, l.trim);
    let (eave, tip) = (at(3.1, 6.8), [0.0, 10.4, 0.0]);
    for i in 0..8 {
        b.poly(&[eave[i], eave[(i + 1) % 8], tip], [0.0, 6.0, 0.0], scale(l.roof, if i % 2 == 0 { 1.0 } else { 1.2 }));
    }
    b.cap(&ring(0.0, 0.0, 3.1, 8, OCT), 6.8, false, scale(l.roof, 0.6));
    b.ball([0.0, 10.6, 0.0], 0.4, GOLD);
    // the ball's way through, front and back, and a window each side
    for s in [-1.0, 1.0] {
        let z = |d: f32| if s > 0.0 { (3.0, 3.2 + d) } else { (-3.2 - d, -3.0) };
        b.cuboid([-1.25, 0.0, z(0.1).0], [1.25, 2.9, z(0.1).1], l.trim);
        b.cuboid([-0.95, 0.0, z(0.2).0], [0.95, 2.55, z(0.2).1], BLACK);
        let x = |d: f32| if s > 0.0 { (2.3, 2.75 + d) } else { (-2.75 - d, -2.3) };
        b.cuboid([x(0.05).0, 3.6, -0.7], [x(0.05).1, 5.1, 0.7], WHITE);
        b.glass = true;
        b.cuboid([x(0.1).0, 3.75, -0.55], [x(0.1).1, 4.95, 0.55], [0.20, 0.26, 0.32]);
        b.glass = false;
    }
    b
}

/// The mill's sails, turned by `a`, on their shaft out of its front.
fn sails(l: &Look, a: f32) -> Build {
    let mut b = Build::default();
    let hub = [0.0, 6.0, 3.3];
    rod(&mut b.v, [0.0, 6.0, 2.2], [0.0, 6.0, 3.6], 0.35, 0.35, 8, l.trim);
    for k in 0..4 {
        let t = a + FRAC_PI_2 * k as f32;
        let d = [t.cos(), t.sin(), 0.0];
        let p = [-t.sin(), t.cos(), 0.0];
        let at = |r: f32, q: f32| add(hub, add(mul(d, r), mul(p, q)));
        beam(&mut b.v, at(0.0, 0.0), at(5.0, 0.0), 0.2, 0.2, Z, l.trim);
        b.sheet(&[at(1.1, 0.1), at(4.9, 0.1), at(4.9, 1.4), at(1.1, 1.4)], if k % 2 == 0 { WHITE } else { l.stripe });
        for r in [1.1, 2.4, 3.65, 4.9] {
            beam(&mut b.v, at(r, 0.0), at(r, 1.45), 0.1, 0.12, Z, l.trim);
        }
    }
    b
}

/// The ticket booth: a counter with a rack of putters under a striped awning, facing +z.
fn booth(l: &Look) -> Build {
    let mut b = Build::default();
    b.cuboid([-3.2, 0.0, -2.4], [3.2, 0.5, 2.4], l.trim);
    b.cuboid([-3.0, 0.5, -2.2], [3.0, 5.0, 2.2], l.wall);
    b.cuboid([-2.4, 2.2, 2.0], [2.4, 4.4, 2.25], BLACK);
    b.cuboid([-2.7, 1.9, 2.0], [2.7, 2.2, 3.0], l.trim);
    for x in [-3.4, 3.4] {
        for z in [-2.9, 2.9] {
            b.cuboid([x - 0.15, 0.0, z - 0.15], [x + 0.15, 5.0, z + 0.15], l.trim);
        }
    }
    let n = 8;
    let (hw, hz) = (4.1, 3.6);
    for i in 0..n {
        let (x0, x1) = (-hw + 2.0 * hw * i as f32 / n as f32, -hw + 2.0 * hw * (i + 1) as f32 / n as f32);
        let col = if i % 2 == 0 { WHITE } else { l.stripe };
        for s in [-1.0, 1.0] {
            let (z, edge) = (s * hz, s * (hz + 0.05));
            b.sheet(&[[x0, 4.9, z], [x1, 4.9, z], [x1, 7.3, 0.0], [x0, 7.3, 0.0]], col);
            b.sheet(&[[x0, 4.9, z], [x1, 4.9, z], [x1, 4.2, edge], [x0, 4.2, edge]], col);
        }
    }
    for s in [-1.0, 1.0] {
        b.sheet(&[[s * (hw - 0.05), 4.9, -hz], [s * (hw - 0.05), 4.9, hz], [s * (hw - 0.05), 7.3, 0.0]], l.wall);
    }
    b.ball([0.0, 8.2, 0.0], 1.0, WHITE);
    for (k, col) in [RED, YELLOW, BLUE, PINK].into_iter().enumerate() {
        let x = -1.35 + k as f32 * 0.9;
        rod(&mut b.v, [x, 2.2, 2.9], [x, 4.0, 2.5], 0.06, 0.06, 4, STEEL);
        b.ball([x, 2.4, 2.85], 0.2, col);
    }
    b
}

// ---- the academy's houses ----

/// A house's palette: its walls and roof, and how it is built (`Palette::style`).
fn house_palette(l: &Look, wall: Rgb, trim: Rgb, roof: Rgb, style: u8) -> Palette {
    Palette { wall, trim, roof, door: scale(trim, 0.8), style, ..planting(l) }
}

/// A chimney from `y` up.
fn chimney(b: &mut Build, x: f32, z: f32, y0: f32, y1: f32, col: Rgb) {
    b.cuboid([x - 0.6, y0, z - 0.6], [x + 0.6, y1, z + 0.6], col);
    b.cuboid([x - 0.75, y1, z - 0.75], [x + 0.75, y1 + 0.3, z + 0.75], scale(col, 0.75));
}

/// A conifer, snowed under or not.
fn fir(b: &mut Build, x: f32, z: f32, h: f32, snow: bool) {
    b.cuboid([x - 0.25, 0.0, z - 0.25], [x + 0.25, h * 0.2, z + 0.25], [0.30, 0.20, 0.13]);
    for k in 0..4 {
        let t = k as f32 / 4.0;
        let (y, r) = (h * (0.14 + 0.62 * t), h * 0.24 * (1.0 - t * 0.72));
        b.spun([x, y, z], &[(0.0, 0.0), (0.0, r), (h * 0.27, 0.0)], 9, if snow && k % 2 == 1 { SNOW } else { [0.13, 0.32, 0.18] });
    }
}

fn chalet(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let logs = rgb(140, 88, 50);
    let p = house_palette(l, if up { logs } else { l.wall }, l.trim, l.roof, 0);
    let (w, d) = if up { (13.0, 7.5) } else { (9.0, 5.5) };
    // the stone ground floor, then timber under a broad low gable
    b.block(-w + 0.8, -d + 0.8, w - 0.8, d - 0.8, 1, 3.4, Roof::Flat, 0.5, &Palette { wall: l.wall, style: 1, ..p }, true);
    let y = 3.9;
    let c = rect(-w, -d, w, d);
    b.prism(&c, y, y + 4.0, logs);
    b.courses(&c, &[2.0 * w, 2.0 * d, 2.0 * w, 2.0 * d], y, y + 4.0, &Palette { wall: logs, ..p });
    let n = if up { 6 } else { 4 };
    for i in 0..n {
        let along = (i as f32 + 0.5) / n as f32;
        for side in [0, 2] {
            b.window(&c, side, along, 1.4, y + 1.2, y + 2.8, &p);
        }
        // geraniums under the windows
        let x = -w + 2.0 * w * along;
        b.cuboid([x - 1.0, y + 0.6, d], [x + 1.0, y + 1.0, d + 0.5], l.trim);
        for q in [-0.7, 0.0, 0.7] {
            b.ball([x + q, y + 1.15, d + 0.3], 0.3, RED);
        }
    }
    for side in [1, 3] {
        b.window(&c, side, 0.5, 1.6, y + 1.2, y + 2.8, &p);
    }
    b.rect_roof(-w, -d, w, d, y + 4.0, 4.2, 1.8, Roof::Gable, &Palette { wall: logs, ..p });
    chimney(&mut b, w * 0.45, -1.5, y + 5.0, y + 9.6, STONE);
    if !up {
        b.drum((-w - 1.0, 0.0), 0.0, 3.0, 9.0, 2.9, l.wall);
        b.spun([-w - 1.0, 9.0, 0.0], &[(0.0, 3.6), (1.6, 2.6), (5.0, 0.0)], 14, rgb(96, 98, 106));
    }
    for (x, z, h) in [(w + 4.0, -5.0, 11.0), (w + 6.5, 0.0, 8.5), (-w - 6.5, -7.0, 10.0)] {
        fir(&mut b, x, z, h, false);
    }
    b
}

fn temple_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = house_palette(l, l.wall, l.trim, l.roof, 2);
    let (w, d) = if up { (13.0, 7.5) } else { (9.0, 6.0) };
    b.block(-w, -d, w, d, 1, 5.0, Roof::Flat, 0.5, &p, true);
    if up {
        b.block(-w + 2.0, -d + 1.0, 4.0, d - 4.0, 1, 4.0, Roof::Flat, 0.5, &Palette { stone: l.wall, ..p }, false);
        b.cuboid([-w + 2.0, 0.5, -d + 1.0], [4.0, 5.9, d - 4.0], l.wall);
    }
    // the upper storey and its gilded top
    let (x0, x1) = if up { (5.5, 11.5) } else { (-7.0, 0.0) };
    b.cuboid([x0, 5.8, -5.0], [x1, 10.0, 1.0], l.wall);
    let c = rect(x0, -5.0, x1, 1.0);
    for side in 0..4 {
        b.window(&c, side, 0.5, 1.2, 7.2, 8.8, &p);
    }
    b.cuboid([x0 - 0.4, 10.0, -5.4], [x1 + 0.4, 10.6, 1.4], l.roof);
    b.step(((x0 + x1) * 0.5, -2.0), 10.6, 2.6, if up { 13.0 } else { 11.0 }, if up { 0.05 } else { 2.4 }, GOLD);
    // painted columns along the front, lotus topped
    for k in 0..6 {
        let x = -w + 1.4 + (2.0 * w - 2.8) * k as f32 / 5.0;
        b.drum((x, d + 2.2), 0.0, 0.75, 0.5, 0.75, l.trim);
        b.drum((x, d + 2.2), 0.5, 0.5, 3.9, 0.45, l.wall);
        b.drum((x, d + 2.2), 1.6, 0.53, 2.2, 0.53, l.stripe);
        b.drum((x, d + 2.2), 3.9, 0.45, 4.8, 0.9, l.roof);
    }
    b.cuboid([-w, 4.8, d - 0.2], [w, 5.5, d + 3.2], l.wall);
    b.cuboid([-w - 0.1, 5.5, d - 0.2], [w + 0.1, 5.8, d + 3.4], l.trim);
    for (x, z, h) in [(-w - 4.0, 2.0, 9.0), (w + 4.0, -3.0, 10.0), (w + 6.0, 5.0, 7.5)] {
        b.palm(x, z, h, &p);
    }
    b
}

fn plantation(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = Palette { door: rgb(52, 74, 60), ..house_palette(l, l.wall, WHITE, l.roof, 0) };
    let (w, d) = if up { (12.0, 7.0) } else { (8.5, 5.5) };
    let top = 0.5 + 2.0 * 4.0;
    b.block(-w, -d, w, d, 2, 4.0, Roof::Hip, 4.2, &p, true);
    // galleries on both floors, behind tall white columns
    let z = d + 3.0;
    b.cuboid([-w, 0.0, d], [w, 0.5, z], l.pave);
    b.cuboid([-w, 4.3, d], [w, 4.6, z], WHITE);
    b.cuboid([-w - 0.3, top - 0.4, d], [w + 0.3, top + 0.4, z + 0.3], WHITE);
    let n = if up { 7 } else { 5 };
    for k in 0..n {
        let x = -w + 0.5 + (2.0 * w - 1.0) * k as f32 / (n - 1) as f32;
        b.drum((x, z - 0.5), 0.5, 0.42, top - 0.4, 0.34, WHITE);
        b.cuboid([x - 0.55, 0.5, z - 1.05], [x + 0.55, 0.9, z + 0.05], WHITE);
    }
    let r = rect(-w + 0.3, d + 0.3, w - 0.3, z - 0.2);
    b.railing(&r, 4.6, 3.6, Some(0), WHITE);
    if up {
        // a turret under a lilac band
        b.drum((w, d), 0.0, 3.0, top + 1.0, 3.0, l.wall);
        b.drum((w, d), 4.2, 3.06, 4.9, 3.06, l.trim);
        b.spun([w, top + 1.0, d], &[(0.0, 3.6), (1.0, 2.7), (4.6, 0.0)], 14, l.roof);
        b.ball([w, top + 5.8, d], 0.3, GOLD);
        for a in [0.2_f32, 0.9, 1.6] {
            let c = [w + a.cos() * 2.95, 0.0, d + a.sin() * 2.95];
            for y in [2.4, 6.8] {
                b.glass = true;
                b.glass_block(add(c, [0.0, y, 0.0]), [0.1, 1.0, 0.6], [a.cos(), 0.0, a.sin()], UP, p.glass);
                b.glass = false;
            }
        }
    } else {
        b.slope(
            [-4.0, top + 0.4, z + 0.2],
            [0.0, top + 0.4, z + 0.2],
            [0.0, top + 3.0, z + 0.2],
            [0.0, top + 3.0, z + 0.2],
            [0.0, 0.0, 0.0],
            WHITE,
        );
        b.slope(
            [0.0, top + 0.4, z + 0.2],
            [4.0, top + 0.4, z + 0.2],
            [0.0, top + 3.0, z + 0.2],
            [0.0, top + 3.0, z + 0.2],
            [0.0, 0.0, 0.0],
            WHITE,
        );
    }
    chimney(&mut b, -w * 0.5, -2.0, top, top + 6.0, rgb(150, 74, 58));
    b.tree(w + 7.0, -3.0, 9.0, &p);
    b.tree(-w - 6.0, -5.0, 10.0, &p);
    b
}

fn cave_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let bone = rgb(244, 236, 214);
    let (w, d) = if up { (9.0, 6.5) } else { (8.0, 5.0) };
    // rough stone walls under a hide roof, with a dinosaur's plates along its ridge
    b.egg([0.0, 0.5, 0.0], [w + 0.6, 7.0, d + 0.6], l.wall);
    b.egg([0.0, 5.2, 0.0], [w + 1.4, 4.6, d + 1.4], l.roof);
    for k in 0..7 {
        let t = k as f32 / 6.0 * 2.0 - 1.0;
        let x = t * w * 0.85;
        let y = 5.2 + 4.5 * (1.0 - (x / (w + 1.4)).powi(2)).sqrt();
        let s = 1.0 - 0.45 * t.abs();
        b.sheet(
            &[
                [x - 0.9 * s, y - 0.4, 0.0],
                [x + 0.9 * s, y - 0.4, 0.0],
                [x + 0.9 * s, y + 1.0 * s, 0.0],
                [x, y + 2.4 * s, 0.0],
                [x - 0.9 * s, y + 1.0 * s, 0.0],
            ],
            l.trim,
        );
    }
    // the way in, between tusks
    b.cuboid([-1.4, 0.0, d - 0.6], [1.4, 3.4, d + 0.9], rgb(70, 48, 34));
    for s in [-1.0, 1.0] {
        b.chain(
            &[
                ([s * 2.0, 0.0, d + 1.4], 0.5),
                ([s * 2.3, 2.4, d + 1.5], 0.4),
                ([s * 1.6, 4.2, d + 1.5], 0.25),
                ([s * 0.4, 5.0, d + 1.5], 0.08),
            ],
            bone,
        );
        b.egg([s * w * 0.6, 3.0, d * 0.86], [0.9, 0.9, 0.5], rgb(56, 44, 40));
    }
    let eggs: &[(f32, f32, f32)] = if up { &[(-13.0, 1.0, 3.2), (12.5, 3.0, 2.6), (-9.5, -7.0, 3.6)] } else { &[(11.0, 3.0, 1.8)] };
    for &(x, z, r) in eggs {
        b.egg([x, r * 1.0, z], [r, r * 1.35, r], WHITE);
        for k in 0..7 {
            let a = k as f32 * 2.1;
            let y = r * (0.6 + 0.16 * k as f32);
            let q = r * (1.0 - ((y - r) / (r * 1.35)).powi(2)).max(0.0).sqrt() * 0.95;
            b.egg([x + a.cos() * q, y, z + a.sin() * q], [r * 0.16; 3], l.trim);
        }
        b.cuboid([x - 0.8, 0.0, z + r * 0.7], [x + 0.8, 2.0, z + r * 0.98], rgb(70, 48, 34));
    }
    let p = planting(l);
    b.palm(-w - 8.0, -6.0, 8.0, &p);
    b.palm(w + 8.0, -5.0, 9.0, &p);
    b
}

fn mansion(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = Palette { glass: LAMP, ..house_palette(l, l.wall, l.trim, l.roof, 0) };
    let (w, d) = if up { (10.0, 6.5) } else { (8.0, 5.5) };
    b.block(-w, -d, w, d, 2, 4.0, Roof::Hip, 5.0, &p, true);
    // a steep gable over the door
    b.cuboid([-3.0, 0.5, d], [3.0, 8.5, d + 1.6], l.wall);
    let c = rect(-3.0, d, 3.0, d + 1.6);
    b.panel(&c, 2, 0.5, 2.0, 0.5, 3.2, 0.05, rgb(110, 26, 40));
    b.window(&c, 2, 0.5, 1.5, 4.8, 7.4, &p);
    b.rect_roof(-3.0, d - 5.4, 3.0, d + 1.6, 8.5, 5.0, 0.5, Roof::Gable, &p);
    let towers: &[(f32, f32, f32)] = if up { &[(-w, d - 1.0, 13.0), (w, d - 1.0, 11.0)] } else { &[(w - 1.0, -1.0, 11.5)] };
    for &(x, z, h) in towers {
        let r = 2.7;
        let c = ring(x, z, r, 8, OCT);
        b.walls(&c, 0.0, h, l.wall);
        for i in 0..8 {
            for y in [2.0, 6.0, h - 3.0] {
                b.window(&c, i, 0.5, 0.9, y, y + 1.6, &p);
            }
            b.panel(&c, i, 0.5, 2.05, h - 0.5, h, 0.08, l.trim);
        }
        b.roof(&ring(x, z, r + 0.8, 8, OCT), h, h + 6.5, 0.0, l.roof);
        b.cuboid([x - 0.06, h + 6.4, z - 0.06], [x + 0.06, h + 7.8, z + 0.06], BLACK);
        b.ball([x, h + 7.8, z], 0.2, GOLD);
    }
    chimney(&mut b, -w * 0.4, -3.0, 9.0, 14.0, rgb(98, 60, 62));
    // bare, crooked trees and a few headstones
    for (x, z, h) in [(-w - 7.0, -3.0, 8.0), (w + 7.0, -4.0, 9.0)] {
        let bark = rgb(58, 48, 56);
        b.chain(&[([x, 0.0, z], 0.5), ([x + 0.5, h * 0.35, z], 0.38), ([x - 0.3, h * 0.65, z + 0.4], 0.24), ([x + 0.6, h, z], 0.08)], bark);
        for k in 0..5 {
            let a = k as f32 * 1.4;
            let y = h * (0.4 + 0.1 * k as f32);
            b.chain(
                &[
                    ([x, y, z], 0.18),
                    ([x + a.cos() * 1.6, y + 0.8, z + a.sin() * 1.6], 0.1),
                    ([x + a.cos() * 2.2, y + 2.0, z + a.sin() * 2.2], 0.03),
                ],
                bark,
            );
        }
    }
    for x in [-w - 4.0, -w - 6.5] {
        b.cuboid([x - 0.6, 0.0, 5.0], [x + 0.6, 1.5, 5.3], STONE);
        lathe(&mut b.v, [x, 1.5, 5.0], Z, &[(0.0, 0.0), (0.0, 0.6), (0.3, 0.6), (0.3, 0.0)], 12, |_, _| STONE);
    }
    b
}

fn tea_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let dark = rgb(70, 48, 36);
    let p = Palette { frame: dark, glass: rgb(248, 238, 206), ..house_palette(l, l.wall, dark, l.roof, 2) };
    let straw = rgb(166, 122, 66);
    let tiers: &[(f32, f32, Rgb)] = if up { &[(9.0, 4.0, l.roof), (6.4, 3.0, l.roof), (4.0, 2.6, l.roof)] } else { &[(7.5, 3.8, straw)] };
    let mut y = 0.8;
    b.cuboid([-11.0, 0.0, -9.5], [11.0, 0.8, 9.5], dark);
    b.cuboid([-2.0, 0.0, 9.5], [2.0, 0.4, 10.7], STONE);
    for (k, &(w, h, col)) in tiers.iter().enumerate() {
        let c = rect(-w, -w * 0.8, w, w * 0.8);
        b.walls(&c, y, y + h, if up && k == 0 { l.trim } else { l.wall });
        for side in 0..4 {
            let n = 4;
            for i in 0..n {
                b.window(&c, side, (i as f32 + 0.5) / n as f32, w * 0.34, y + 0.5, y + h - 0.7, &p);
            }
        }
        y += h;
        let last = k + 1 == tiers.len();
        let (r, t, rise) =
            if up { (w + 2.2, if last { 0.2 } else { w * 0.66 }, if last { 3.4 } else { 1.8 }) } else { (w + 2.6, 2.2, 6.0) };
        b.eaves((0.0, 0.0), y, r, t, rise, col);
        y += rise;
    }
    if up {
        rod(&mut b.v, [0.0, y, 0.0], [0.0, y + 2.4, 0.0], 0.15, 0.05, 6, GOLD);
    } else {
        rod(&mut b.v, [-2.8, y + 0.1, 0.0], [2.8, y + 0.1, 0.0], 0.5, 0.5, 8, scale(straw, 0.75));
    }
    // cherry trees and a stone lantern
    let pink = Palette { leaf: rgb(246, 168, 196), ..p };
    for (x, z, h) in [(14.5, -5.0, 8.0), (-15.0, -7.0, 9.0), (15.0, 5.0, 6.0)] {
        b.tree(x, z, h, &pink);
    }
    let q = (-13.5, 5.0);
    b.drum(q, 0.0, 0.7, 0.4, 0.6, STONE);
    b.drum(q, 0.4, 0.3, 1.8, 0.3, STONE);
    b.glass = true;
    b.cuboid([q.0 - 0.45, 1.8, q.1 - 0.45], [q.0 + 0.45, 2.6, q.1 + 0.45], LAMP);
    b.glass = false;
    b.step(q, 2.6, 1.0, 3.3, 0.15, STONE);
    b
}

fn jungle_lodge(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = planting(l);
    let stone = rgb(150, 142, 112);
    if up {
        // the old temple at the back, a thatched hall before it
        let mut y = 0.0;
        for k in 0..5 {
            let w = 6.0 - k as f32 * 1.0;
            b.step((-7.0, -4.0), y, w, y + 2.0, w - 0.35, scale(stone, 1.0 - 0.07 * (k % 2) as f32));
            y += 2.0;
        }
        b.cuboid([-8.4, y, -5.4], [-5.6, y + 2.6, -2.6], stone);
        b.cuboid([-7.6, y, -2.7], [-6.4, y + 1.9, -2.5], BLACK);
        b.cuboid([-9.0, y + 2.6, -6.0], [-5.0, y + 3.2, -2.0], scale(stone, 0.85));
        for k in 0..10 {
            b.cuboid([-8.2, k as f32, 2.2 - k as f32 * 0.5], [-5.8, k as f32 + 1.0, 3.6 - k as f32 * 0.5], scale(stone, 1.1));
        }
    }
    let (x, w) = if up { (7.0, 6.5) } else { (0.0, 8.0) };
    b.cuboid([x - w - 1.0, 0.0, -5.0], [x + w + 1.0, 0.7, 7.0], stone);
    for k in 0..5 {
        for z in [-4.0, 6.2] {
            let px = x - w + 2.0 * w * k as f32 / 4.0;
            rod(&mut b.v, [px, 0.7, z], [px, 4.6, z], 0.25, 0.22, 7, l.trim);
        }
    }
    b.cuboid([x - w + 1.0, 0.7, -3.5], [x + w - 1.0, 4.4, 4.2], l.wall);
    let c = rect(x - w + 1.0, -3.5, x + w - 1.0, 4.2);
    b.panel(&c, 2, 0.5, 2.2, 0.7, 3.4, 0.05, BLACK);
    for along in [0.2, 0.8] {
        b.window(&c, 2, along, 1.5, 1.8, 3.2, &Palette { frame: l.trim, ..p });
    }
    let r = Palette { roof: l.roof, wall: l.trim, ..p };
    b.rect_roof(x - w, -4.0, x + w, 6.2, 4.4, 2.6, 1.4, Roof::Hip, &r);
    b.rect_roof(x - w + 3.2, -1.6, x + w - 3.2, 3.8, 6.4, 3.2, 0.6, Roof::Hip, &r);
    for (px, pz, h) in [(16.5, -6.0, 9.0), (-16.5, 1.0, 8.0), (16.5, 5.0, 6.5)] {
        b.palm(px, pz, h, &p);
    }
    b.shrub(-14.0, -7.0, 2.0, &p, false);
    b
}

fn villa(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = Palette { frame: l.trim, door: l.trim, ..house_palette(l, l.wall, l.wall, l.roof, 0) };
    // (plastered: no boards on the walls)
    let plaster = |b: &mut Build, x0: f32, z0: f32, x1: f32, z1: f32, h: f32, n: usize| {
        let c = rect(x0, z0, x1, z1);
        b.prism(&c, 0.0, h, l.wall);
        for side in 0..4 {
            let len = if side % 2 == 0 { x1 - x0 } else { z1 - z0 };
            for s in 0..n {
                let y = h * (s as f32 + 0.3) / n as f32;
                let m = (len / 4.0).max(1.0) as usize;
                for i in 0..m {
                    b.window(&c, side, (i as f32 + 0.5) / m as f32, 1.2, y, y + 1.7, &p);
                }
            }
        }
    };
    if up {
        // terracotta roofs, a square tower and an arcade
        plaster(&mut b, -8.0, -7.0, 11.0, 3.0, 8.0, 2);
        b.rect_roof(-8.0, -7.0, 11.0, 3.0, 8.0, 3.2, 0.9, Roof::Hip, &p);
        plaster(&mut b, -13.0, -6.0, -7.0, 0.0, 13.0, 3);
        b.rect_roof(-13.0, -6.0, -7.0, 0.0, 13.0, 2.4, 0.8, Roof::Hip, &p);
        b.cuboid([-6.0, 0.0, 6.4], [10.0, 0.4, 7.4], l.pave);
        for k in 0..5 {
            let x = -5.5 + k as f32 * 3.8;
            b.cuboid([x - 0.5, 0.0, 6.3], [x + 0.5, 3.6, 7.3], l.wall);
        }
        b.cuboid([-6.0, 3.6, 6.3], [10.2, 4.4, 7.3], l.wall);
        b.slope([-6.5, 4.4, 8.0], [10.7, 4.4, 8.0], [10.7, 5.8, 3.0], [-6.5, 5.8, 3.0], [2.0, -9.0, 3.0], l.roof);
    } else {
        // white cubes under blue domes
        plaster(&mut b, -9.0, -5.0, 2.0, 5.0, 5.0, 1);
        plaster(&mut b, -7.0, -5.0, -1.0, 1.0, 10.0, 2);
        plaster(&mut b, 2.0, -4.0, 10.0, 4.0, 4.4, 1);
        for (x, z, y, r) in [(-4.0, -2.0, 10.0, 2.3), (6.0, 0.0, 4.4, 3.0)] {
            b.drum((x, z), y, r, y + 0.7, r, l.wall);
            b.dome((x, z), y + 0.7, r, r * 0.95, l.trim);
            b.ball([x, y + 0.9 + r * 0.95, z], 0.25, GOLD);
        }
        b.panel(&rect(-9.0, -5.0, 2.0, 5.0), 2, 0.75, 1.8, 0.0, 3.0, 0.1, l.trim);
        // the pool
        b.cuboid([-10.0, 0.0, 6.0], [-2.0, 0.35, 11.0], WHITE);
        b.pad(-9.5, 6.5, -2.5, 10.5, 0.38, rgb(70, 180, 214));
    }
    for (x, z, h) in [(-16.5, 4.0, 9.0), (15.0, -5.0, 10.0), (15.5, 4.0, 8.5)] {
        b.cypress(x, z, h, &planting(l));
    }
    b
}

fn moon_dome(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let grass = rgb(70, 176, 84);
    b.prism(&ring(0.0, 0.0, 13.0, 24, 0.0), 0.0, 0.25, grass);
    if up {
        // a striped dome on legs, like a landed saucer
        for k in 0..6 {
            let a = TAU * (k as f32 + 0.5) / 6.0;
            rod(&mut b.v, [a.cos() * 9.5, 0.2, a.sin() * 9.5], [a.cos() * 6.5, 3.2, a.sin() * 6.5], 0.3, 0.3, 7, l.trim);
        }
        b.drum((0.0, 0.0), 0.2, 3.2, 3.0, 3.2, l.wall);
        let p: Vec<(f32, f32)> = vec![(0.0, 4.0), (0.8, 9.0), (1.6, 9.9), (2.4, 9.6), (4.6, 8.0), (6.4, 5.6), (7.6, 2.6), (7.9, 0.0)];
        lathe(&mut b.v, [0.0, 2.6, 0.0], UP, &p, 24, |i, j| {
            if j == 2 {
                l.roof
            } else if j > 2 && ((i * 12.0) as usize).is_multiple_of(2) {
                PINK
            } else {
                l.wall
            }
        });
        for k in 0..16 {
            let a = TAU * k as f32 / 16.0;
            b.glass = true;
            b.glass_block([a.cos() * 9.8, 4.6, a.sin() * 9.8], [0.12, 0.35, 0.8], [a.cos(), 0.0, a.sin()], UP, [0.98, 0.90, 0.55]);
            b.glass = false;
        }
        b.join_at(rocket(l), [14.5, 0.0, -1.0], 0.0, 0.5);
    } else {
        let p = house_palette(l, l.wall, l.roof, l.roof, 2);
        b.block(-9.0, -5.5, 9.0, 5.5, 1, 5.5, Roof::Flat, 0.5, &p, true);
        for k in 0..6 {
            b.drum((-5.0 + k as f32 * 2.0, 7.6), 0.0, 0.4, 5.6, 0.35, l.wall);
        }
        b.cuboid([-6.0, 5.6, 5.0], [6.0, 6.6, 8.4], l.roof);
        b.drum((0.0, 0.0), 6.0, 4.4, 7.6, 4.4, l.wall);
        lathe(&mut b.v, [0.0, 7.6, 0.0], UP, &[(0.0, 4.2), (1.4, 3.9), (2.8, 2.9), (3.8, 1.5), (4.1, 0.0)], 20, |i, j| {
            if (((i * 20.0) as usize) + j).is_multiple_of(2) {
                [0.80, 0.86, 0.94]
            } else {
                l.wall
            }
        });
    }
    // steps, and a dish listening to the Earth
    for k in 0..4 {
        b.cuboid([-1.6, 0.0, 11.0 - k as f32 * 0.9], [1.6, 0.5 + k as f32 * 0.6, 12.0 - k as f32 * 0.9], l.trim);
    }
    rod(&mut b.v, [-14.5, 0.0, -5.0], [-14.5, 4.0, -5.0], 0.25, 0.2, 6, STEEL);
    let axis = norm([-0.4, 0.8, 0.45]);
    lathe(&mut b.v, [-14.5, 4.0, -5.0], axis, &[(0.0, 0.0), (0.3, 1.4), (1.1, 2.5), (1.15, 2.4), (0.45, 1.3), (0.15, 0.0)], 18, |_, _| {
        l.wall
    });
    rod(&mut b.v, [-14.5, 4.0, -5.0], add([-14.5, 4.0, -5.0], mul(axis, 2.2)), 0.08, 0.08, 5, l.trim);
    b
}

fn log_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let timber = rgb(168, 108, 56);
    let p = Palette { glass: LAMP, ..house_palette(l, timber, rgb(92, 56, 34), l.roof, 0) };
    let (w, d) = if up { (10.0, 6.0) } else { (8.0, 5.0) };
    if up {
        b.block(-w, -d, w, d, 1, 4.6, Roof::Gable, 7.0, &p, true);
        // a second gable to the front, icicles along its eaves
        b.block(3.0, 1.0, 11.0, 9.5, 1, 4.6, Roof::Gable, 5.6, &p, true);
    } else {
        b.block(-w, -d, w, d, 2, 3.6, Roof::Hip, 3.6, &Palette { wall: rgb(236, 206, 140), ..p }, true);
        b.porch(-3.0, 3.0, d, d + 2.4, 3.4, WHITE, SNOW);
    }
    let eave = if up { 5.1 } else { 7.7 };
    for k in 0..14 {
        let x = -w + 2.0 * w * k as f32 / 13.0;
        if up && x > 2.0 {
            continue;
        }
        let len = 0.5 + 0.5 * hash(x, 2.0);
        b.spun([x, eave - len, d + 0.5], &[(0.0, 0.0), (len, 0.14)], 5, [0.80, 0.92, 1.0]);
    }
    chimney(&mut b, -w * 0.5, -2.0, eave, eave + 7.0, STONE);
    b.cuboid([-w * 0.5 - 0.8, eave + 7.3, -2.8], [-w * 0.5 + 0.8, eave + 7.7, -1.2], SNOW);
    for (x, z, h) in [(w + 6.0, -4.0, 10.0), (-w - 6.0, -6.0, 11.0), (-w - 7.0, 3.0, 7.0)] {
        fir(&mut b, x, z, h, true);
    }
    for (x, z, r) in [(-w - 2.0, 6.5, 1.8), (-w - 0.5, 7.5, 1.2), (w + 3.0, 2.0, 1.6)] {
        b.egg([x, 0.1, z], [r * 1.3, r * 0.7, r], SNOW);
    }
    b
}

fn homestead(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let p = house_palette(l, l.wall, l.trim, if up { l.trim } else { rgb(150, 160, 170) }, 0);
    let (w, d) = if up { (10.0, 6.0) } else { (8.5, 5.0) };
    // a verandah all round under a tin roof
    b.cuboid([-w - 3.0, 0.0, -d - 3.0], [w + 3.0, 0.6, d + 3.0], rgb(146, 98, 60));
    b.block(-w, -d, w, d, 1, 4.6, Roof::Hip, 4.0, &p, true);
    let out = rect(-w - 3.0, -d - 3.0, w + 3.0, d + 3.0);
    let inn = rect(-w, -d, w, d);
    for i in 0..4 {
        let j = (i + 1) % 4;
        let (a, c, e, f) = (out[i], out[j], inn[j], inn[i]);
        let q = [[a.0, 3.7, a.1], [c.0, 3.7, c.1], [e.0, 4.8, e.1], [f.0, 4.8, f.1]];
        b.poly(&q, [0.0, -9.0, 0.0], scale(p.roof, 1.12));
        b.poly(&q, [0.0, 60.0, 0.0], scale(p.roof, 0.6));
        for k in 0..5 {
            let t = k as f32 / 5.0;
            let (x, z) = ((a.0 + (c.0 - a.0) * t) * 0.98, (a.1 + (c.1 - a.1) * t) * 0.98);
            b.cuboid([x - 0.14, 0.6, z - 0.14], [x + 0.14, 3.75, z + 0.14], WHITE);
        }
    }
    b.railing(&rect(-w - 2.8, -d - 2.8, w + 2.8, d + 2.8), 0.6, 4.0, Some(2), WHITE);
    if up {
        b.cuboid([-1.8, 7.4, -1.8], [1.8, 9.8, 1.8], l.wall);
        b.step((0.0, 0.0), 9.8, 2.5, 11.6, 0.1, p.roof);
    } else {
        chimney(&mut b, w * 0.5, 0.0, 5.0, 10.5, l.roof);
    }
    // the rain water tank and gum trees
    let t = (w + 6.0, 2.0);
    for y in 0..5 {
        b.drum(t, y as f32 * 0.8, 1.9 + 0.08 * (y % 2) as f32, y as f32 * 0.8 + 0.8, 1.9, [0.72, 0.75, 0.78]);
    }
    b.tree(-w - 7.0, -4.0, 9.0, &p);
    b.tree(w + 7.0, -6.0, 10.0, &p);
    b
}

fn safari_lodge(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    if up {
        b.cuboid([-9.0, 0.0, -5.0], [9.0, 0.3, 6.0], rgb(150, 112, 70));
        for (x, z, r, h) in [(-6.5, 0.0, 3.6, 4.0), (0.5, -3.0, 4.4, 5.2), (7.0, 1.0, 3.4, 3.8)] {
            b.hut(l, (x, z), r, h);
        }
    } else {
        let p = Palette { frame: l.trim, ..house_palette(l, l.wall, l.trim, l.roof, 3) };
        b.block(-8.5, -4.5, 8.5, 4.0, 1, 4.0, Roof::Hip, 3.6, &p, true);
        b.porch(-9.0, 9.0, 4.0, 7.0, 3.6, l.trim, l.roof);
    }
    // flat-topped acacias
    for (x, z, h) in [(13.5, -6.0, 9.5), (-13.5, -7.0, 11.0), (15.0, 4.0, 7.5)] {
        let bark = rgb(120, 92, 62);
        rod(&mut b.v, [x, 0.0, z], [x + 0.3, h * 0.55, z], 0.35, 0.25, 7, bark);
        for (dx, dz) in [(-2.2, 0.4), (2.0, -0.8), (0.4, 2.0)] {
            rod(&mut b.v, [x + 0.3, h * 0.5, z], [x + dx, h * 0.88, z + dz], 0.2, 0.1, 5, bark);
            b.egg([x + dx, h * 0.92, z + dz], [2.7, 0.8, 2.4], rgb(112, 128, 58));
        }
        b.egg([x, h, z], [3.0, 0.8, 2.8], rgb(126, 142, 66));
    }
    b
}

fn cake_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let sponge = rgb(232, 178, 106);
    let lolly = |b: &mut Build, x: f32, z: f32, h: f32, col: Rgb| {
        rod(&mut b.v, [x, 0.0, z], [x, h, z], 0.16, 0.16, 6, WHITE);
        lathe(&mut b.v, [x, h + 1.2, z - 0.3], Z, &[(0.0, 0.0), (0.0, 1.4), (0.3, 1.6), (0.6, 1.4), (0.6, 0.0)], 18, |i, _| {
            if ((i * 12.0) as usize).is_multiple_of(2) {
                col
            } else {
                WHITE
            }
        });
    };
    let cherry = |b: &mut Build, c: V, r: f32| {
        b.ball(c, r, RED);
        rod(&mut b.v, add(c, [0.0, r * 0.8, 0.0]), add(c, [r * 0.8, r * 2.2, 0.0]), r * 0.1, r * 0.08, 4, LEAF);
    };
    // a round of cake (or a square one) in dripping icing
    let r = if up { 7.0 } else { 6.2 };
    b.drum((0.0, 0.0), 0.0, r + 1.0, 0.5, r + 0.9, WHITE);
    b.drum((0.0, 0.0), 0.5, r, 6.0, r, if up { sponge } else { l.wall });
    b.drum((0.0, 0.0), 3.0, r + 0.12, 3.6, r + 0.12, l.trim);
    b.spun([0.0, 5.2, 0.0], &[(0.0, r + 0.1), (0.5, r + 0.5), (1.4, r + 0.3), (2.0, r - 1.2), (2.1, 0.0)], 22, l.roof);
    for k in 0..16 {
        let a = TAU * k as f32 / 16.0;
        let len = 0.7 + 1.1 * hash(k as f32, 3.0);
        b.egg([a.cos() * (r + 0.1), 5.3 - len * 0.4, a.sin() * (r + 0.1)], [0.6, len, 0.6], l.roof);
    }
    for k in 0..24 {
        let a = k as f32 * 2.4;
        let q = r * 0.85 * ((k as f32 + 0.5) / 24.0).sqrt();
        b.ball([a.cos() * q, 7.35, a.sin() * q], 0.22, [YELLOW, BLUE, WHITE, [0.55, 0.90, 0.60]][k % 4]);
    }
    if up {
        cherry(&mut b, [0.0, 8.4, 0.0], 1.3);
        // cupcake towers either side
        for s in [-1.0, 1.0] {
            let at = (s * 8.5, 3.5);
            b.drum(at, 0.0, 2.2, 4.5, 2.7, WHITE);
            for k in 0..12 {
                let a = TAU * k as f32 / 12.0;
                rod(
                    &mut b.v,
                    [at.0 + a.cos() * 2.25, 0.0, at.1 + a.sin() * 2.25],
                    [at.0 + a.cos() * 2.75, 4.5, at.1 + a.sin() * 2.75],
                    0.2,
                    0.2,
                    5,
                    l.trim,
                );
            }
            for (k, q) in [3.1, 2.3, 1.4].into_iter().enumerate() {
                b.egg([at.0, 5.0 + k as f32 * 1.3, at.1], [q, 1.0, q], if k % 2 == 0 { l.roof } else { WHITE });
            }
            cherry(&mut b, [at.0, 9.1, at.1], 0.6);
        }
    } else {
        b.drum((0.0, 0.0), 7.2, 3.6, 10.0, 3.6, l.roof);
        b.egg([0.0, 10.2, 0.0], [4.0, 1.2, 4.0], WHITE);
        cherry(&mut b, [0.0, 12.0, 0.0], 1.0);
    }
    // the door and round windows, piped in white
    b.cuboid([-1.4, 0.4, r - 0.4], [1.4, 3.7, r + 0.35], WHITE);
    b.cuboid([-1.1, 0.4, r - 0.4], [1.1, 3.4, r + 0.5], rgb(120, 70, 44));
    for a in [0.7_f32, 2.45, -0.6, -2.5] {
        let n = [a.cos(), 0.0, a.sin()];
        lathe(&mut b.v, add(mul(n, r - 0.1), [0.0, 4.6, 0.0]), n, &[(0.0, 0.0), (0.0, 0.9), (0.3, 0.9), (0.3, 0.0)], 14, |_, _| WHITE);
        b.glass = true;
        let from = b.v.len();
        lathe(&mut b.v, add(mul(n, r - 0.1), [0.0, 4.6, 0.0]), n, &[(0.3, 0.7), (0.34, 0.0)], 14, |_, _| rgb(150, 210, 236));
        b.mark_glass(from);
        b.glass = false;
    }
    for (x, z, h, col) in [(-13.0, -5.0, 6.0, PINK), (13.0, -6.0, 7.0, YELLOW), (14.0, 4.0, 5.0, BLUE), (-14.0, 4.0, 4.5, l.trim)] {
        lolly(&mut b, x, z, h, col);
    }
    b
}

fn lava_house(l: &Look, up: bool) -> Build {
    let mut b = Build::default();
    let basalt = rgb(92, 92, 100);
    let p = Palette { frame: l.wall, glass: LAMP, ..house_palette(l, basalt, l.wall, l.roof, 1) };
    if up {
        b.block(-6.0, -5.0, 10.0, 5.0, 1, 5.0, Roof::Gable, 5.5, &p, true);
        // the round tower under its copper dome
        b.drum((-8.0, 1.0), 0.0, 4.0, 9.0, 4.0, basalt);
        for y in [1.5, 6.0] {
            for k in 0..8 {
                let a = TAU * (k as f32 + 0.5) / 8.0;
                b.glass = true;
                b.glass_block([-8.0 + a.cos() * 3.98, y + 0.9, 1.0 + a.sin() * 3.98], [0.1, 0.9, 0.5], [a.cos(), 0.0, a.sin()], UP, LAMP);
                b.glass = false;
            }
        }
        b.drum((-8.0, 1.0), 8.8, 4.3, 9.3, 4.3, l.wall);
        b.dome((-8.0, 1.0), 9.3, 4.1, 3.8, l.roof);
        b.ball([-8.0, 13.3, 1.0], 0.35, GOLD);
    } else {
        // built into a grassy mound, with round windows
        b.egg([0.0, 0.0, -1.0], [11.0, 7.0, 7.5], rgb(92, 150, 52));
        for (x, r) in [(-6.0, 1.7), (0.0, 2.5), (6.0, 1.7)] {
            let z = if x == 0.0 { 5.2 } else { 3.8 };
            let c = [x, r + 0.1, z];
            lathe(&mut b.v, c, Z, &[(-3.0, r + 0.5), (1.3, r + 0.5), (1.3, r)], 18, |_, _| basalt);
            b.glass = x != 0.0;
            let col = if x == 0.0 { l.trim } else { LAMP };
            let face: Vec<V> = ring(x, r + 0.1, r, 18, 0.0).into_iter().map(|(a, y)| [a, y, z + 1.2]).collect();
            b.poly(&face, [x, r, z - 3.0], col);
            b.glass = false;
            b.cuboid([x - 0.07, 0.3, z + 1.2], [x + 0.07, 2.0 * r, z + 1.25], basalt);
        }
        chimney(&mut b, 4.5, -3.0, 4.0, 8.5, basalt);
    }
    let red = Palette { leaf: rgb(204, 66, 34), ..p };
    b.tree(14.0, -5.0, 8.0, &red);
    b.tree(-15.0, -5.0, 9.0, &red);
    b.shrub(14.0, 4.0, 1.5, &planting(l), false);
    b
}

// ---- the mini golf's centrepieces, about 8 m across, facing +z ----

fn cuckoo_clock(l: &Look) -> Build {
    let mut b = Build::default();
    let wood = rgb(128, 78, 42);
    let p = Palette { wall: wood, roof: rgb(92, 54, 30), ..planting(l) };
    b.cuboid([-3.4, 0.0, -2.4], [3.4, 0.8, 2.4], STONE);
    b.cuboid([-2.5, 0.8, -1.6], [2.5, 6.4, 1.6], wood);
    b.rect_roof(-2.5, -1.6, 2.5, 1.6, 6.4, 0.1, 0.0, Roof::Flat, &p);
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [s * 3.7, 5.6, 0.0], [0.0, 9.3, 0.0], 4.6, 0.35, [s * 0.7, 0.7, 0.0], p.roof);
        b.poly(&[[-2.5, 6.4, s * 1.55], [2.5, 6.4, s * 1.55], [0.0, 8.9, s * 1.55]], [0.0, 7.0, 0.0], wood);
    }
    b.clock([0.0, 4.0, 1.6], Z, 1.7);
    // the cuckoo at its door
    b.cuboid([-0.8, 6.3, 1.4], [0.8, 7.9, 1.65], BLACK);
    b.egg([0.0, 7.0, 2.2], [0.4, 0.45, 0.65], YELLOW);
    b.ball([0.0, 7.5, 2.6], 0.32, YELLOW);
    b.spun([0.0, 7.45, 2.8], &[(0.0, 0.0), (0.05, 0.14), (0.1, 0.0)], 6, RED);
    // carved leaves, the weights and the pendulum
    for k in 0..7 {
        let a = PI * k as f32 / 6.0;
        b.egg([a.cos() * 2.4, 4.0 + a.sin() * 2.3, 1.75], [0.42, 0.42, 0.14], LEAF);
    }
    for x in [-1.6, 1.6] {
        rod(&mut b.v, [x, 1.9, 1.9], [x, 0.9, 1.9], 0.05, 0.05, 4, GOLD);
        b.egg([x, 1.2, 1.9], [0.3, 0.6, 0.3], rgb(90, 56, 34));
    }
    b
}

fn clock_tower(l: &Look) -> Build {
    let mut b = Build::default();
    b.step((0.0, 0.0), 0.0, 3.0, 0.8, 2.8, STONE);
    b.step((0.0, 0.0), 0.8, 2.0, 9.6, 1.8, l.wall);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        beam(&mut b.v, [x * 2.0, 0.8, z * 2.0], [x * 1.8, 9.6, z * 1.8], 0.4, 0.4, X, l.stripe);
    }
    b.cuboid([-2.3, 9.6, -2.3], [2.3, 10.0, 2.3], l.trim);
    b.cuboid([-0.8, 0.8, 1.7], [0.8, 3.0, 2.1], l.trim);
    for n in [Z, X, [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0]] {
        b.clock(add(mul(n, 1.84), [0.0, 7.7, 0.0]), n, 1.35);
    }
    b.roof(&rect(-2.7, -2.7, 2.7, 2.7), 10.0, 14.6, 0.0, l.stripe);
    b.ball([0.0, 14.7, 0.0], 0.3, GOLD);
    b
}

fn sphinx(l: &Look) -> Build {
    let mut b = Build::default();
    let sand = rgb(230, 192, 128);
    b.cuboid([-3.0, 0.0, -5.2], [3.0, 0.8, 5.4], scale(sand, 0.85));
    b.egg([0.0, 2.5, -1.4], [2.1, 1.9, 3.6], sand);
    b.egg([0.0, 3.3, 1.6], [1.7, 2.3, 1.5], sand);
    for s in [-1.0, 1.0] {
        // the paws in front, the haunches behind, the tail
        b.limb([s * 1.4, 1.3, 1.4], [s * 1.4, 1.3, 4.6], 0.6, 0.55, sand);
        b.egg([s * 1.7, 1.9, -3.0], [0.9, 1.3, 1.7], sand);
        // the headcloth's sides
        beam(&mut b.v, [s * 1.45, 3.4, 2.4], [s * 1.0, 6.8, 1.7], 1.0, 0.5, X, l.roof);
        for k in 0..4 {
            let t = k as f32 / 4.0;
            b.cuboid([s * (1.45 - 0.45 * t) - 0.56, 3.6 + t * 3.0, 1.7], [s * (1.45 - 0.45 * t) + 0.56, 3.95 + t * 3.0, 2.8], GOLD);
        }
    }
    b.egg([0.0, 6.6, 1.6], [1.65, 1.4, 1.2], l.roof);
    b.egg([0.0, 5.8, 2.1], [1.1, 1.4, 1.1], rgb(238, 204, 146));
    b.cuboid([-1.35, 6.9, 1.8], [1.35, 7.25, 3.0], GOLD);
    b.egg([0.0, 5.6, 3.15], [0.2, 0.4, 0.25], sand);
    for s in [-1.0, 1.0] {
        b.egg([s * 0.45, 6.05, 3.0], [0.24, 0.13, 0.12], BLACK);
    }
    b.cuboid([-0.4, 5.05, 2.95], [0.4, 5.15, 3.15], rgb(170, 90, 60));
    b.limb([0.0, 4.6, 2.9], [0.0, 3.6, 3.1], 0.22, 0.28, GOLD);
    b
}

fn pyramid(_: &Look) -> Build {
    let mut b = Build::default();
    let sand = rgb(228, 188, 122);
    let n = 9;
    for k in 0..n {
        let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let w = 7.0 * (1.0 - t0);
        let col = if k + 2 >= n { rgb(250, 240, 214) } else { scale(sand, 1.0 - 0.08 * (k % 2) as f32) };
        b.step((0.0, 0.0), 9.6 * t0, w, 9.6 * t1, (w - 0.55).max(0.03), col);
    }
    b.cuboid([-1.2, 0.0, 6.2], [1.2, 2.7, 7.4], scale(sand, 0.9));
    b.cuboid([-0.8, 0.0, 7.3], [0.8, 2.2, 7.5], BLACK);
    b
}

fn alligator(_: &Look) -> Build {
    let mut b = Build::default();
    let (green, belly) = (rgb(76, 140, 56), rgb(206, 212, 140));
    b.egg([0.0, 1.5, -0.5], [1.5, 1.2, 3.2], green);
    b.egg([0.0, 1.2, -0.4], [1.35, 1.0, 3.0], belly);
    b.chain(&[([0.0, 1.5, -3.0], 0.95), ([0.8, 1.2, -4.8], 0.7), ([2.2, 0.9, -6.0], 0.45), ([3.8, 0.7, -6.2], 0.12)], green);
    // its jaws, wide open
    b.egg([0.0, 1.9, 2.6], [1.25, 1.0, 1.2], green);
    beam(&mut b.v, [0.0, 1.3, 2.8], [0.0, 1.2, 6.2], 1.9, 0.5, UP, green);
    beam(&mut b.v, [0.0, 1.6, 2.9], [0.0, 1.48, 6.0], 1.5, 0.1, UP, rgb(214, 84, 84));
    beam(&mut b.v, [0.0, 2.3, 2.8], [0.0, 4.0, 5.9], 1.8, 0.5, UP, green);
    for k in 0..6 {
        let t = k as f32 / 5.0;
        for s in [-1.0, 1.0] {
            b.spun([s * 0.8, 1.45, 3.4 + 2.6 * t], &[(0.0, 0.16), (0.5, 0.0)], 5, WHITE);
            let q = [s * 0.75, 2.45 + 1.4 * t, 3.4 + 2.4 * t];
            rod(&mut b.v, q, add(q, [0.0, -0.45, 0.2]), 0.15, 0.01, 5, WHITE);
        }
    }
    for s in [-1.0, 1.0] {
        b.ball([s * 0.65, 3.0, 2.7], 0.42, YELLOW);
        b.ball([s * 0.7, 3.05, 3.05], 0.18, BLACK);
        for z in [1.4, -2.4] {
            b.limb([s * 1.2, 1.2, z], [s * 2.1, 0.7, z + 0.2], 0.5, 0.4, green);
            b.limb([s * 2.1, 0.7, z + 0.2], [s * 2.3, 0.25, z + 0.9], 0.36, 0.3, green);
        }
    }
    for k in 0..7 {
        let z = -3.2 + k as f32 * 0.8;
        let y = 2.6 - 0.12 * (k as f32 - 3.5).powi(2) * 0.6;
        b.sheet(&[[0.0, y - 0.1, z - 0.35], [0.0, y - 0.1, z + 0.35], [0.0, y + 0.6, z - 0.1]], rgb(52, 104, 40));
    }
    b.turned(-0.8)
}

fn paddle_wheel(_: &Look) -> Build {
    let mut b = Build::default();
    let red = rgb(196, 38, 34);
    let (y, r, w) = (5.8, 5.2, 1.7);
    for s in [-1.0, 1.0] {
        let x = s * (w + 0.5);
        for z in [-3.6, 3.6] {
            beam(&mut b.v, [x, 0.0, z], [x, y, 0.0], 0.5, 0.5, X, WOOD);
        }
        b.cuboid([x - 0.35, 0.0, -4.4], [x + 0.35, 0.5, 4.4], WOOD);
    }
    rod(&mut b.v, [-w - 1.0, y, 0.0], [w + 1.0, y, 0.0], 0.4, 0.4, 10, STEEL);
    let n = 14;
    for k in 0..n {
        let (a, c) = (TAU * k as f32 / n as f32, TAU * (k + 1) as f32 / n as f32);
        let at = |x: f32, a: f32, q: f32| [x, y + a.sin() * q, a.cos() * q];
        for x in [-w, w] {
            for q in [r * 0.62, r * 0.96] {
                beam(&mut b.v, at(x, a, q), at(x, c, q), 0.3, 0.3, X, red);
            }
            beam(&mut b.v, at(x, a, 0.0), at(x, a, r), 0.24, 0.24, X, red);
        }
        beam(&mut b.v, at(-w, a, r * 0.92), at(w, a, r * 0.92), 1.4, 0.14, [0.0, a.cos(), -a.sin()], scale(red, 0.85));
    }
    b.turned(0.75)
}

fn dinosaur(l: &Look) -> Build {
    let mut b = Build::default();
    let hide = rgb(98, 124, 150);
    let back = scale(hide, 0.75);
    b.egg([0.0, 3.4, -0.6], [1.7, 1.6, 2.7], hide);
    b.chain(&[([0.0, 3.8, 1.2], 1.0), ([0.0, 5.2, 2.6], 0.75), ([0.0, 7.0, 3.1], 0.55), ([0.0, 8.4, 3.5], 0.45)], hide);
    b.egg([0.0, 8.8, 4.0], [0.62, 0.58, 1.05], hide);
    b.chain(&[([0.0, 3.4, -2.6], 1.0), ([0.4, 2.6, -4.4], 0.6), ([1.4, 1.9, -5.8], 0.35), ([3.0, 1.8, -6.4], 0.1)], hide);
    for s in [-1.0, 1.0] {
        for z in [0.9, -2.0] {
            b.limb([s * 1.0, 3.0, z], [s * 1.15, 0.4, z], 0.75, 0.55, hide);
            b.drum((s * 1.15, z), 0.0, 0.7, 0.4, 0.6, back);
        }
        b.ball([s * 0.5, 9.1, 4.2], 0.17, BLACK);
    }
    for (x, y, z) in [(0.0, 4.95, -0.6), (0.6, 4.75, 0.6), (-0.7, 4.7, -1.6), (0.5, 4.6, -2.0)] {
        b.egg([x, y, z], [0.45, 0.12, 0.45], back);
    }
    b.shrub(2.8, 1.8, 0.8, &planting(l), false);
    b.turned(-0.8)
}

fn skeleton(l: &Look) -> Build {
    let mut b = Build::default();
    let bone = rgb(244, 238, 220);
    b.drum((0.0, 0.0), 0.0, 5.6, 0.9, 5.4, l.pave);
    b.drum((0.0, 0.0), 0.9, 5.0, 0.95, 5.0, rgb(176, 96, 60));
    // the spine from the tail's tip to the skull
    let spine: [V; 9] = [
        [0.0, 6.0, -7.6],
        [0.0, 5.4, -5.8],
        [0.0, 5.1, -4.0],
        [0.0, 5.3, -2.2],
        [0.0, 5.7, -0.6],
        [0.0, 6.2, 1.0],
        [0.0, 7.0, 2.2],
        [0.0, 8.0, 2.8],
        [0.0, 8.8, 3.4],
    ];
    for w in spine.windows(2) {
        rod(&mut b.v, w[0], w[1], 0.14, 0.14, 6, bone);
        for t in [0.0, 0.5] {
            let c = add(w[0], mul(sub(w[1], w[0]), t));
            b.ball(c, 0.32, bone);
            b.sheet(&[add(c, [0.0, 0.2, -0.2]), add(c, [0.0, 0.2, 0.2]), add(c, [0.0, 0.95, -0.1])], bone);
        }
    }
    for k in 0..6 {
        let z = -1.4 + k as f32 * 0.55;
        let y = 5.6 + k as f32 * 0.15;
        let r = 1.5 - 0.1 * (k as f32 - 2.5).abs();
        for s in [-1.0, 1.0] {
            b.chain(
                &[
                    ([0.0, y, z], 0.1),
                    ([s * r, y - 0.6, z], 0.1),
                    ([s * r * 0.95, y - 1.8, z + 0.2], 0.09),
                    ([s * 0.3, y - 2.5, z + 0.4], 0.07),
                ],
                bone,
            );
        }
    }
    // the skull, its teeth and jaw
    b.egg([0.0, 9.2, 4.0], [0.8, 0.8, 1.0], bone);
    beam(&mut b.v, [0.0, 9.1, 4.2], [0.0, 8.9, 6.3], 1.1, 0.7, UP, bone);
    beam(&mut b.v, [0.0, 8.4, 4.0], [0.0, 7.7, 5.9], 0.9, 0.25, UP, bone);
    for s in [-1.0, 1.0] {
        b.ball([s * 0.62, 9.4, 4.4], 0.3, BLACK);
        for k in 0..5 {
            b.spun([s * 0.45, 8.2, 4.7 + k as f32 * 0.35], &[(0.0, 0.0), (0.4, 0.1)], 4, WHITE);
        }
        // legs and tiny arms
        b.ball([s * 0.7, 5.2, -1.6], 0.5, bone);
        b.chain(
            &[([s * 0.9, 5.0, -1.6], 0.24), ([s * 1.3, 3.4, 0.0], 0.2), ([s * 1.3, 1.9, -1.2], 0.18), ([s * 1.3, 1.05, -0.6], 0.2)],
            bone,
        );
        for q in [-0.4, 0.0, 0.4] {
            rod(&mut b.v, [s * 1.3, 1.1, -0.6], [s * 1.3 + q, 1.0, 0.5], 0.13, 0.05, 5, bone);
        }
        b.chain(&[([s * 0.8, 6.0, 1.6], 0.1), ([s * 1.0, 5.2, 2.1], 0.08), ([s * 0.8, 5.4, 2.8], 0.06)], bone);
    }
    b.turned(-1.0)
}

fn pumpkin(_: &Look) -> Build {
    let mut b = Build::default();
    let orange = rgb(238, 122, 24);
    let (r, y) = (2.3, 3.4);
    for k in 0..10 {
        let a = TAU * (k as f32 + 0.5) / 10.0;
        b.egg([a.cos() * r, y, a.sin() * r], [1.75, 3.3, 1.75], scale(orange, if k % 2 == 0 { 1.0 } else { 0.9 }));
    }
    b.chain(&[([0.0, 6.0, 0.0], 0.7), ([0.1, 7.2, 0.1], 0.45), ([0.7, 8.0, 0.4], 0.4)], rgb(86, 116, 44));
    // the grin, lit from inside
    let z = 4.12;
    b.glass = true;
    let shapes: [&[(f32, f32)]; 4] = [
        &[(-1.9, 4.0), (-0.6, 4.0), (-1.2, 5.3)],
        &[(0.6, 4.0), (1.9, 4.0), (1.2, 5.3)],
        &[(-0.35, 3.1), (0.35, 3.1), (0.0, 3.8)],
        &[
            (-2.2, 2.9),
            (-1.3, 2.3),
            (-0.8, 2.6),
            (-0.4, 2.1),
            (0.4, 2.1),
            (0.8, 2.6),
            (1.3, 2.3),
            (2.2, 2.9),
            (1.4, 1.4),
            (0.0, 0.95),
            (-1.4, 1.4),
        ],
    ];
    for s in shapes {
        // (it bends round the front)
        let p: Vec<V> = s.iter().map(|&(x, h)| [x, h, z - x * x * 0.14 - (h - y).powi(2) * 0.1]).collect();
        let c = p.iter().fold([0.0; 3], |a, q| add(a, mul(*q, 1.0 / p.len() as f32)));
        for i in 0..p.len() {
            b.poly(&[p[i], p[(i + 1) % p.len()], c], [0.0, 3.0, -4.0], [1.0, 0.86, 0.30]);
        }
    }
    b.glass = false;
    b
}

fn ruined_tower(l: &Look) -> Build {
    let mut b = Build::default();
    let stone = rgb(134, 130, 138);
    let r = 2.6;
    let c = ring(0.0, 0.0, r, 12, 0.0);
    // its wall stands to a different height all round
    for i in 0..12 {
        let h = 8.4 + 2.6 * hash(i as f32, 7.0) - if (3..6).contains(&i) { 2.6 } else { 0.0 };
        let (p, q) = (c[i], c[(i + 1) % 12]);
        let (pi, qi) = ((p.0 * 0.78, p.1 * 0.78), (q.0 * 0.78, q.1 * 0.78));
        b.prism(&[p, q, qi, pi], 0.0, h, scale(stone, 0.94 + 0.12 * hash(i as f32, 1.0)));
        for y in 0..(h as usize) {
            b.panel(&c, i, hash(i as f32, y as f32), 0.7, y as f32, y as f32 + 0.45, 0.04, scale(stone, 0.78));
        }
    }
    b.cap(&ring(0.0, 0.0, r * 0.9, 12, 0.0), 6.4, true, scale(stone, 0.6));
    b.glass = true;
    b.panel(&c, 2, 1.0, 0.8, 4.2, 6.0, 0.12, LAMP);
    b.glass = false;
    b.cuboid([-0.8, 0.0, 2.2], [0.8, 2.4, 2.75], BLACK);
    for k in 0..12 {
        let a = k as f32 * 2.1;
        let q = 3.4 + 1.8 * hash(a, 2.0);
        let s = 0.35 + 0.4 * hash(a, 5.0);
        let u = [a.sin(), 0.0, a.cos()];
        block(&mut b.v, [a.cos() * q, s * 0.7, a.sin() * q], [s, s * 0.7, s * 0.8], u, UP, scale(stone, 0.9));
    }
    // ivy
    for k in 0..12 {
        let a = 0.4 + 0.05 * k as f32;
        b.egg([a.cos() * (r + 0.05), 0.5 + k as f32 * 0.55, a.sin() * (r + 0.05)], [0.5, 0.45, 0.4], planting(l).leaf);
    }
    b
}

/// A pagoda of `tiers` storeys.
fn pagoda_of(l: &Look, tiers: usize) -> Build {
    let mut b = Build::default();
    b.step((0.0, 0.0), 0.0, 3.8, 0.8, 3.5, STONE);
    let (mut y, mut w) = (0.8, 2.3);
    for k in 0..tiers {
        let h = if k == 0 { 2.2 } else { 1.3 };
        b.cuboid([-w, y, -w], [w, y + h, w], l.trim);
        for side in 0..4 {
            b.panel(&rect(-w, -w, w, w), side, 0.5, w * 0.9, y + 0.15, y + h - 0.2, 0.05, if side == 2 && k == 0 { BLACK } else { l.wall });
        }
        y += h;
        b.eaves((0.0, 0.0), y, w + 1.35, w * 0.8, 0.95, l.roof);
        y += 0.95;
        w *= 0.84;
    }
    b.step((0.0, 0.0), y, w * 0.9, y + 0.7, 0.1, l.roof);
    rod(&mut b.v, [0.0, y + 0.5, 0.0], [0.0, y + 2.6, 0.0], 0.12, 0.04, 6, GOLD);
    for k in 0..4 {
        b.drum((0.0, 0.0), y + 0.9 + 0.35 * k as f32, 0.32, y + 1.0 + 0.35 * k as f32, 0.32, GOLD);
    }
    b
}

fn small_pagoda(l: &Look) -> Build {
    pagoda_of(l, 4)
}

fn pagoda(l: &Look) -> Build {
    pagoda_of(l, 5)
}

fn torii(l: &Look) -> Build {
    let mut b = Build::default();
    let red = rgb(208, 54, 34);
    for s in [-1.0, 1.0] {
        b.drum((s * 3.2, 0.0), 0.0, 0.65, 0.8, 0.6, BLACK);
        rod(&mut b.v, [s * 3.2, 0.8, 0.0], [s * 3.0, 6.6, 0.0], 0.42, 0.38, 10, red);
        // the upper beam rises to its ends
        beam(&mut b.v, [0.0, 7.0, 0.0], [s * 4.9, 7.5, 0.0], 0.9, 0.7, UP, red);
        beam(&mut b.v, [0.0, 7.5, 0.0], [s * 5.2, 8.05, 0.0], 1.2, 0.35, UP, l.roof);
    }
    b.cuboid([-4.1, 5.0, -0.25], [4.1, 5.6, 0.25], red);
    b.cuboid([-0.5, 5.6, -0.2], [0.5, 6.8, 0.2], GOLD);
    b
}

/// A stepped temple of `tiers`, stairs up its front, its cella on top.
fn temple_of(l: &Look, tiers: usize, w0: f32, h: f32) -> Build {
    let mut b = Build::default();
    let stone = rgb(150, 142, 112);
    let cut = (w0 - 1.9) / tiers as f32;
    for k in 0..tiers {
        let w = w0 - cut * k as f32;
        b.step((0.0, 0.0), h * k as f32, w, h * (k + 1) as f32, w - 0.25, scale(stone, 1.0 - 0.08 * (k % 2) as f32));
    }
    let top = h * tiers as f32;
    let run = w0 - 1.9;
    let n = tiers * 3;
    for k in 0..n {
        let t = k as f32 / n as f32;
        b.cuboid(
            [-1.0, top * t, w0 + 0.5 - run * t - run / n as f32],
            [1.0, top * (k + 1) as f32 / n as f32, w0 + 0.7 - run * t],
            scale(stone, 1.12),
        );
    }
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [s * 1.2, 0.2, w0 + 0.8], [s * 1.2, top + 0.2, 1.9], 0.45, 0.6, UP, scale(stone, 0.85));
    }
    b.cuboid([-1.5, top, -1.5], [1.5, top + 2.2, 1.3], stone);
    b.cuboid([-0.6, top, 1.2], [0.6, top + 1.7, 1.4], BLACK);
    b.step((0.0, -0.1), top + 2.2, 2.0, top + 3.6, 0.9, scale(stone, 0.88));
    // creepers down its corners
    let p = planting(l);
    for k in 0..14 {
        let t = k as f32 / 14.0;
        let w = w0 - run * t;
        for s in [-1.0, 1.0] {
            if hash(k as f32, s) > 0.35 {
                b.egg(
                    [s * w * 0.97, top * t + 0.3, w * 0.9 * (1.0 - 1.5 * hash(s, k as f32))],
                    [0.55, 0.4, 0.55],
                    if k % 2 == 0 { p.leaf } else { p.leaf_dark },
                );
            }
        }
    }
    b
}

fn jungle_temple(l: &Look) -> Build {
    temple_of(l, 3, 4.6, 1.5)
}

fn stepped_temple(l: &Look) -> Build {
    temple_of(l, 6, 6.6, 1.35)
}

fn jaguar(_: &Look) -> Build {
    let mut b = Build::default();
    let stone = rgb(176, 138, 92);
    b.step((0.0, 0.0), 0.0, 3.0, 1.2, 2.7, STONE);
    b.egg([0.0, 3.4, -0.8], [1.7, 2.3, 1.8], stone);
    b.egg([0.0, 5.7, 0.4], [1.7, 1.45, 1.4], stone);
    b.egg([0.0, 5.2, 1.6], [1.0, 0.75, 0.8], scale(stone, 1.12));
    b.cuboid([-0.6, 4.7, 2.0], [0.6, 5.0, 2.4], BLACK);
    b.ball([0.0, 5.6, 2.35], 0.22, BLACK);
    for s in [-1.0, 1.0] {
        b.egg([s * 1.2, 6.9, 0.1], [0.5, 0.6, 0.3], stone);
        b.egg([s * 0.7, 6.1, 1.55], [0.3, 0.2, 0.2], GOLD);
        b.limb([s * 1.0, 3.8, 0.6], [s * 1.0, 1.5, 1.5], 0.6, 0.55, stone);
        b.egg([s * 1.6, 2.2, -0.6], [0.7, 1.2, 1.4], stone);
        b.spun([s * 0.4, 4.4, 2.3], &[(0.0, 0.0), (0.5, 0.13)], 5, WHITE);
    }
    b
}

fn stone_head(_: &Look) -> Build {
    let mut b = Build::default();
    let marble = rgb(232, 228, 214);
    let shade = scale(marble, 0.82);
    b.step((0.0, 0.0), 0.0, 2.8, 1.0, 2.6, STONE);
    b.spun([0.0, 1.0, 0.0], &[(0.0, 2.1), (0.5, 1.5), (1.8, 1.25), (2.6, 1.4)], 14, marble);
    b.egg([0.0, 5.4, 0.0], [1.9, 2.6, 2.0], marble);
    b.egg([0.0, 3.9, 0.7], [1.2, 1.0, 1.2], marble);
    // the nose, brows, eyes and mouth
    beam(&mut b.v, [0.0, 6.2, 1.9], [0.0, 4.9, 2.4], 0.5, 0.5, Z, marble);
    b.egg([0.0, 4.85, 2.15], [0.45, 0.25, 0.4], marble);
    b.cuboid([-0.6, 4.1, 1.7], [0.6, 4.25, 2.0], shade);
    b.egg([0.0, 3.95, 1.8], [0.5, 0.17, 0.2], marble);
    for s in [-1.0, 1.0] {
        beam(&mut b.v, [s * 0.25, 6.15, 1.85], [s * 1.3, 6.0, 1.45], 0.35, 0.25, Z, marble);
        b.egg([s * 0.75, 5.6, 1.68], [0.38, 0.2, 0.18], shade);
        b.egg([s * 1.9, 5.2, 0.0], [0.25, 0.6, 0.4], marble);
    }
    // curls in a laurel wreath
    for k in 0..22 {
        let a = k as f32 * 2.4;
        let t = (k as f32 + 0.5) / 22.0;
        let q = 2.0 * (t * PI * 0.5).sin();
        b.egg(
            [a.sin() * q, 6.0 + 2.1 * (t * PI * 0.5).cos(), a.cos() * q - 0.3],
            [0.62; 3],
            scale(marble, if k % 2 == 0 { 0.94 } else { 0.86 }),
        );
    }
    for k in 0..16 {
        let a = TAU * k as f32 / 16.0;
        b.egg([a.sin() * 2.15, 6.6, a.cos() * 2.2 - 0.1], [0.42, 0.3, 0.42], rgb(110, 140, 62));
    }
    b
}

fn lighthouse(l: &Look) -> Build {
    let mut b = Build::default();
    b.drum((0.0, 0.0), 0.0, 3.2, 1.0, 2.9, STONE);
    for k in 0..7 {
        let r = |k: usize| 1.9 - 0.1 * k as f32;
        b.drum((0.0, 0.0), 1.0 + 1.5 * k as f32, r(k), 2.5 + 1.5 * k as f32, r(k + 1), if k % 2 == 0 { l.trim } else { WHITE });
    }
    b.drum((0.0, 0.0), 11.5, 1.9, 11.8, 1.9, WHITE);
    b.railing(&ring(0.0, 0.0, 1.75, 10, 0.0), 11.8, 2.0, None, WHITE);
    b.glass = true;
    b.drum((0.0, 0.0), 11.8, 0.95, 13.6, 0.95, LAMP);
    b.glass = false;
    b.dome((0.0, 0.0), 13.6, 1.3, 1.1, l.trim);
    b.ball([0.0, 14.8, 0.0], 0.22, GOLD);
    b.cuboid([-0.7, 1.0, 1.5], [0.7, 3.2, 2.05], WOOD);
    // the keeper's cottage
    let p = planting(l);
    b.cuboid([2.6, 0.0, -1.8], [6.8, 2.6, 1.8], l.wall);
    let c = rect(2.6, -1.8, 6.8, 1.8);
    b.panel(&c, 2, 0.5, 1.0, 0.0, 2.0, 0.05, l.trim);
    b.window(&c, 1, 0.5, 0.9, 0.9, 1.9, &p);
    b.rect_roof(2.6, -1.8, 6.8, 1.8, 2.6, 1.5, 0.35, Roof::Gable, &p);
    b
}

fn rocket(l: &Look) -> Build {
    let mut b = Build::default();
    b.drum((0.0, 0.0), 0.0, 3.4, 0.6, 3.2, STEEL);
    let body = [(0.0, 0.9), (0.6, 1.5), (3.0, 2.0), (6.0, 1.95), (8.0, 1.55), (10.0, 0.75), (11.0, 0.0)];
    lathe(&mut b.v, [0.0, 1.8, 0.0], UP, &body, 20, |_, j| match j {
        0 | 4 | 5 => l.trim,
        1 => l.roof,
        _ => l.wall,
    });
    b.spun([0.0, 0.7, 0.0], &[(0.0, 1.3), (1.2, 0.7)], 14, BLACK);
    rod(&mut b.v, [0.0, 12.6, 0.0], [0.0, 14.2, 0.0], 0.12, 0.04, 5, STEEL);
    for k in 0..4 {
        let a = TAU * (k as f32 + 0.5) / 4.0;
        let d = [a.cos(), 0.0, a.sin()];
        let at = |r: f32, y: f32| [d[0] * r, y, d[2] * r];
        let side = [-d[2] * 0.12, 0.0, d[0] * 0.12];
        for s in [-1.0, 1.0] {
            let p: Vec<V> =
                [at(1.5, 5.4), at(3.3, 2.6), at(3.5, 0.5), at(2.7, 0.6), at(1.4, 2.4)].iter().map(|q| add(*q, mul(side, s))).collect();
            b.sheet(&p, l.roof);
        }
    }
    for y in [5.6, 8.0] {
        lathe(&mut b.v, [0.0, y, 1.6], Z, &[(0.0, 0.8), (0.55, 0.8), (0.55, 0.6)], 16, |_, _| l.trim);
        b.glass = true;
        let face: Vec<V> = ring(0.0, y, 0.62, 16, 0.0).into_iter().map(|(x, h)| [x, h, 2.1]).collect();
        b.poly(&face, [0.0, y, 0.0], [0.56, 0.84, 0.98]);
        b.glass = false;
    }
    b
}

fn moon_rabbit(l: &Look) -> Build {
    let mut b = Build::default();
    b.drum((0.0, 0.0), 0.0, 2.8, 0.8, 2.6, l.trim);
    b.drum((0.0, 0.0), 0.8, 2.2, 1.2, 2.2, l.wall);
    let fur = WHITE;
    b.egg([0.0, 3.0, 0.0], [1.5, 1.9, 1.3], fur);
    b.egg([0.0, 3.0, 0.5], [1.0, 1.3, 1.0], rgb(250, 226, 226));
    b.egg([0.0, 5.7, 0.2], [1.25, 1.15, 1.15], fur);
    for s in [-1.0, 1.0] {
        b.egg([s * 0.6, 7.7, 0.0], [0.36, 1.5, 0.28], fur);
        b.egg([s * 0.6, 7.7, 0.18], [0.2, 1.1, 0.18], PINK);
        b.ball([s * 0.45, 5.95, 1.2], 0.17, BLACK);
        b.egg([s * 0.9, 1.5, 0.9], [0.55, 0.4, 0.9], fur);
        b.limb([s * 1.2, 3.7, 0.4], [s * 0.8, 3.1, 1.6], 0.35, 0.3, fur);
    }
    b.ball([0.0, 5.55, 1.35], 0.15, PINK);
    // its helmet's collar and its carrot
    b.drum((0.0, 0.0), 4.5, 1.3, 4.85, 1.2, l.roof);
    rod(&mut b.v, [0.8, 2.6, 1.7], [0.8, 4.2, 1.9], 0.08, 0.32, 8, l.trim);
    b.ball([0.8, 4.4, 1.9], 0.25, LEAF);
    b
}

fn snowman(l: &Look) -> Build {
    let mut b = Build::default();
    b.egg([0.0, 1.9, 0.0], [2.5, 2.1, 2.5], SNOW);
    b.egg([0.0, 4.8, 0.0], [1.85, 1.6, 1.85], SNOW);
    b.egg([0.0, 7.1, 0.0], [1.3, 1.25, 1.3], SNOW);
    rod(&mut b.v, [0.0, 7.1, 1.2], [0.0, 6.95, 2.9], 0.26, 0.03, 8, rgb(240, 130, 30));
    for s in [-1.0, 1.0] {
        b.ball([s * 0.45, 7.5, 1.12], 0.17, BLACK);
        b.chain(&[([s * 1.6, 5.2, 0.0], 0.12), ([s * 3.2, 6.2, 0.4], 0.1), ([s * 3.9, 7.2, 0.5], 0.05)], WOOD);
        rod(&mut b.v, [s * 3.2, 6.2, 0.4], [s * 4.1, 6.3, 0.8], 0.07, 0.04, 4, WOOD);
    }
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.28;
        b.ball([a.sin() * 1.25, 6.75 - a.cos() * 0.25, a.cos() * 1.2], 0.1, BLACK);
    }
    for y in [4.1, 4.9, 5.7] {
        b.ball([0.0, y, 1.85 - (y - 4.8).abs() * 0.35], 0.18, BLACK);
    }
    // his scarf and top hat
    b.spun([0.0, 5.8, 0.0], &[(0.0, 1.3), (0.25, 1.5), (0.5, 1.2)], 16, l.stripe);
    beam(&mut b.v, [0.8, 6.0, 1.3], [1.1, 4.2, 1.8], 0.6, 0.16, Z, l.stripe);
    b.drum((0.0, 0.0), 8.0, 1.7, 8.2, 1.7, BLACK);
    b.drum((0.0, 0.0), 8.2, 1.1, 10.0, 1.15, BLACK);
    b.drum((0.0, 0.0), 8.2, 1.14, 8.6, 1.14, l.stripe);
    b
}

fn stave_church(l: &Look) -> Build {
    let mut b = Build::default();
    let tar = rgb(92, 58, 38);
    let p = Palette { wall: tar, roof: SNOW, ..planting(l) };
    b.cuboid([-4.4, 0.0, -4.4], [4.4, 0.6, 4.4], STONE);
    let mut y = 0.6;
    for (w, h, rise) in [(3.6, 2.0, 1.9), (2.4, 1.5, 1.9), (1.4, 1.2, 1.5)] {
        b.cuboid([-w, y, -w], [w, y + h, w], tar);
        for k in 0..=5 {
            let x = -w + 2.0 * w * k as f32 / 5.0;
            for z in [-w, w] {
                b.cuboid([x - 0.1, y, z - 0.12], [x + 0.1, y + h - 0.05, z + 0.12], scale(tar, 0.7));
            }
        }
        y += h;
        b.rect_roof(-w, -w, w, w, y, rise + 0.8, 0.5, Roof::Gable, &p);
        for x in [-w - 0.5, w + 0.5] {
            // the dragons at the gables' ends
            b.chain(
                &[([x, y + rise + 0.4, 0.0], 0.14), ([x * 1.1, y + rise + 1.3, 0.0], 0.1), ([x * 1.25, y + rise + 1.4, 0.0], 0.05)],
                scale(tar, 0.7),
            );
        }
        y += rise * 0.7;
    }
    b.roof(&rect(-0.9, -0.9, 0.9, 0.9), y + 0.6, y + 4.2, 0.0, SNOW);
    b.ball([0.0, y + 4.3, 0.0], 0.2, GOLD);
    b.cuboid([-0.9, 0.6, 3.5], [0.9, 2.5, 3.8], l.wall);
    b
}

fn red_rock(_: &Look) -> Build {
    let mut b = Build::default();
    let red = rgb(196, 84, 50);
    // one long flat-topped rock, its flanks fluted by the rain
    let n = 40;
    let rim = |i: usize, q: f32, y: f32| {
        let a = TAU * i as f32 / n as f32;
        let flute = 1.0 - 0.06 * (i % 2) as f32 - 0.05 * hash((i % n) as f32, 4.0);
        [a.cos() * 7.6 * q * flute, y * (1.0 - 0.12 * a.cos()), a.sin() * 4.6 * q * flute]
    };
    let rows = [(1.0, 0.0), (0.97, 1.2), (0.90, 2.8), (0.78, 4.2), (0.58, 5.0), (0.0, 5.3)];
    for (k, w) in rows.windows(2).enumerate() {
        for i in 0..n {
            let col = scale(red, (if i % 2 == 0 { 1.0 } else { 0.84 }) + 0.04 * k as f32);
            let (p, q) = (rim(i, w[0].0, w[0].1), rim(i + 1, w[0].0, w[0].1));
            let (r, s) = (rim(i + 1, w[1].0, w[1].1), rim(i, w[1].0, w[1].1));
            if w[1].0 == 0.0 {
                b.poly(&[p, q, r], [0.0, 0.5, 0.0], col);
            } else {
                b.poly(&[p, q, r, s], [0.0, 0.5, 0.0], col);
            }
        }
    }
    for (x, z, r) in [(6.2, 4.4, 0.9), (-6.6, 4.0, 0.7), (7.4, -3.0, 0.6)] {
        b.egg([x, r * 0.5, z], [r * 1.2, r * 0.8, r], scale(red, 0.9));
    }
    b
}

/// A stockman in stone, in his broad hat, leaning on his stick.
fn stockman(_: &Look) -> Build {
    let mut b = Build::default();
    let stone = rgb(216, 164, 104);
    b.step((0.0, 0.0), 0.0, 2.6, 0.8, 2.4, scale(stone, 0.8));
    b.step((0.0, 0.0), 0.8, 1.9, 2.4, 1.7, stone);
    for s in [-1.0, 1.0] {
        b.limb([s * 0.5, 4.8, 0.0], [s * 0.6, 2.7, 0.1], 0.48, 0.4, stone);
        b.limb([s * 1.0, 6.7, 0.0], [s * 1.4, 5.3, 0.6], 0.36, 0.3, stone);
    }
    b.egg([0.0, 5.8, 0.0], [1.15, 1.5, 0.8], stone);
    b.egg([0.0, 7.9, 0.1], [0.7, 0.85, 0.7], stone);
    b.drum((0.0, 0.0), 8.3, 1.5, 8.5, 1.45, scale(stone, 0.8));
    b.drum((0.0, 0.0), 8.5, 0.85, 9.3, 0.7, scale(stone, 0.8));
    rod(&mut b.v, [1.5, 2.4, 1.0], [1.4, 6.0, 0.6], 0.1, 0.1, 5, WOOD);
    b
}

/// One carved giraffe, `h` tall to its horns, at `at`, looking along `yaw`.
fn giraffe(h: f32) -> Build {
    let mut b = Build::default();
    let (hide, patch) = (rgb(228, 178, 96), rgb(150, 92, 44));
    let k = h / 9.0;
    let p = |x: f32, y: f32, z: f32| [x * k, y * k, z * k];
    b.egg(p(0.0, 4.1, -0.4), [0.85 * k, 0.95 * k, 1.7 * k], hide);
    b.chain(&[(p(0.0, 4.6, 0.8), 0.62 * k), (p(0.0, 6.6, 1.6), 0.4 * k), (p(0.0, 8.0, 2.0), 0.32 * k)], hide);
    b.egg(p(0.0, 8.2, 2.5), [0.36 * k, 0.36 * k, 0.75 * k], hide);
    for s in [-1.0, 1.0] {
        for z in [0.8, -1.5] {
            b.limb(p(s * 0.5, 3.8, z), p(s * 0.55, 0.3, z), 0.3 * k, 0.18 * k, hide);
            b.drum((s * 0.55 * k, z * k), 0.0, 0.25 * k, 0.35 * k, 0.2 * k, patch);
        }
        rod(&mut b.v, p(s * 0.17, 8.4, 2.2), p(s * 0.2, 9.0, 2.1), 0.07 * k, 0.09 * k, 5, patch);
        b.ball(p(s * 0.32, 8.35, 2.5), 0.09 * k, BLACK);
        b.egg(p(s * 0.5, 8.35, 2.0), [0.28 * k, 0.1 * k, 0.14 * k], hide);
        for (y, z) in [(4.4, 0.4), (4.5, -0.5), (3.9, -0.1), (4.3, -1.3), (3.8, -0.9)] {
            b.egg(p(s * 0.72, y, z), [0.18 * k, 0.32 * k, 0.33 * k], patch);
        }
        for (y, z) in [(5.4, 1.15), (6.2, 1.45), (7.0, 1.72)] {
            b.egg(p(s * 0.3, y, z), [0.16 * k, 0.26 * k, 0.2 * k], patch);
        }
    }
    rod(&mut b.v, p(0.0, 4.4, -2.0), p(0.0, 2.8, -2.3), 0.07 * k, 0.05 * k, 5, hide);
    b.egg(p(0.0, 2.7, -2.3), [0.12 * k, 0.3 * k, 0.12 * k], patch);
    b
}

fn giraffes(l: &Look) -> Build {
    let mut b = Build::default();
    for (x, z, yaw, h) in [(-1.6, 0.0, 0.5, 9.6), (1.9, -1.4, -0.4, 8.2), (1.2, 2.6, 1.6, 5.0)] {
        b.join(giraffe(h), (x, z), yaw, 1.0);
    }
    for (x, z) in [(-3.6, 2.8), (3.8, 1.4), (-3.4, -2.6)] {
        b.shrub(x, z, 0.7, &planting(l), false);
    }
    b
}

fn elephant(_: &Look) -> Build {
    let mut b = Build::default();
    let grey = rgb(134, 122, 112);
    b.step((0.0, 0.0), 0.0, 3.6, 0.6, 3.5, STONE);
    b.egg([0.0, 4.0, -0.9], [2.0, 1.9, 2.6], grey);
    b.egg([0.0, 5.1, 1.9], [1.35, 1.4, 1.3], grey);
    b.chain(&[([0.0, 4.8, 2.9], 0.6), ([0.0, 3.4, 3.5], 0.45), ([0.0, 2.0, 3.6], 0.34), ([0.0, 1.4, 4.2], 0.25)], grey);
    for s in [-1.0, 1.0] {
        for z in [0.8, -2.4] {
            b.limb([s * 1.1, 3.4, z], [s * 1.15, 1.0, z], 0.8, 0.62, grey);
            b.drum((s * 1.15, z), 0.6, 0.72, 1.0, 0.66, scale(grey, 0.8));
        }
        b.egg([s * 1.9, 5.0, 1.4], [1.2, 1.5, 0.22], scale(grey, 0.9));
        b.chain(&[([s * 0.65, 4.2, 2.9], 0.2), ([s * 0.8, 3.4, 3.7], 0.16), ([s * 0.75, 3.5, 4.6], 0.04)], WHITE);
        b.ball([s * 0.75, 5.5, 2.9], 0.15, BLACK);
    }
    rod(&mut b.v, [0.0, 4.6, -3.4], [0.0, 2.6, -3.8], 0.12, 0.07, 5, grey);
    b
}

fn gumball_machine(_: &Look) -> Build {
    let mut b = Build::default();
    b.drum((0.0, 0.0), 0.0, 2.9, 0.7, 2.7, WHITE);
    b.spun([0.0, 0.7, 0.0], &[(0.0, 2.2), (0.6, 1.8), (2.4, 1.6), (3.2, 2.1), (3.5, 2.2)], 18, RED);
    b.cuboid([-0.8, 1.4, 1.4], [0.8, 2.9, 2.1], [0.80, 0.82, 0.86]);
    lathe(&mut b.v, [0.0, 2.4, 2.1], Z, &[(0.0, 0.4), (0.2, 0.4), (0.2, 0.0)], 12, |_, _| GOLD);
    b.cuboid([-0.45, 1.45, 2.05], [0.45, 1.85, 2.15], BLACK);
    let (r, y) = (2.7, 6.6);
    b.egg([0.0, y, 0.0], [r * 0.93; 3], [0.86, 0.93, 0.98]);
    let n = 90;
    for i in 0..n {
        let v = 0.72 - 1.68 * (i as f32 + 0.5) / n as f32;
        let a = i as f32 * 2.399_963;
        let q = (1.0 - v * v).max(0.0).sqrt();
        let c = [RED, YELLOW, BLUE, PINK, LEAF, WHITE, rgb(240, 130, 30)][(i * 5 + i / 7) % 7];
        b.egg([q * a.cos() * r * 0.9, y + v * r * 0.9, q * a.sin() * r * 0.9], [0.36; 3], c);
    }
    b.spun([0.0, y + 2.1, 0.0], &[(0.0, 1.9), (0.5, 1.8), (1.1, 0.9), (1.2, 0.0)], 18, RED);
    b.ball([0.0, y + 3.5, 0.0], 0.4, GOLD);
    b
}

fn sundae(_: &Look) -> Build {
    let mut b = Build::default();
    let glass = rgb(214, 236, 246);
    b.spun([0.0, 0.0, 0.0], &[(0.0, 2.9), (0.4, 2.7), (0.8, 0.9), (1.8, 0.7), (2.4, 1.3)], 18, glass);
    // layers of ice cream, sauce and cream up the glass
    for (y0, r0, y1, r1, col) in [
        (2.4, 1.3, 3.6, 1.8, PINK),
        (3.6, 1.8, 4.4, 2.05, WHITE),
        (4.4, 2.05, 5.6, 2.35, YELLOW),
        (5.6, 2.35, 6.4, 2.5, rgb(236, 96, 130)),
        (6.4, 2.5, 7.2, 2.7, glass),
    ] {
        b.drum((0.0, 0.0), y0, r0, y1, r1, col);
    }
    for (k, col) in [PINK, rgb(120, 72, 46), rgb(170, 232, 196)].into_iter().enumerate() {
        let a = TAU * k as f32 / 3.0 + 0.5;
        b.ball([a.cos() * 1.25, 8.1, a.sin() * 1.25], 1.55, col);
    }
    b.ball([0.0, 9.8, 0.0], 1.5, rgb(255, 246, 226));
    b.egg([0.0, 10.7, 0.0], [1.3, 0.7, 1.3], rgb(120, 72, 46));
    b.ball([0.0, 11.7, 0.0], 0.65, RED);
    rod(&mut b.v, [0.0, 12.2, 0.0], [0.5, 13.2, 0.0], 0.06, 0.05, 4, LEAF);
    // a wafer and a straw
    rod(&mut b.v, [1.2, 8.0, -1.2], [2.6, 12.6, -2.4], 0.35, 0.35, 8, rgb(226, 168, 92));
    for k in 0..7 {
        let at = |t: f32| [-1.2 - 1.6 * t, 8.0 + 4.6 * t, -0.8];
        rod(&mut b.v, at(k as f32 / 7.0), at((k + 1) as f32 / 7.0), 0.2, 0.2, 6, if k % 2 == 0 { RED } else { WHITE });
    }
    b
}

fn volcano(l: &Look) -> Build {
    let mut b = Build::default();
    let rock = rgb(82, 66, 62);
    let n = 28;
    let at = |i: usize, q: f32, y: f32| {
        let a = TAU * i as f32 / n as f32;
        let w = q * (0.93 + 0.14 * hash((i % n) as f32, 9.0));
        [a.cos() * w, y, a.sin() * w]
    };
    let rows = [(6.6, 0.0), (5.0, 1.8), (3.6, 3.8), (2.5, 5.8), (1.8, 7.6)];
    for w in rows.windows(2) {
        for i in 0..n {
            // the lava runs down four gullies
            let col = if matches!(i, 3 | 10 | 17 | 24) { LAVA } else { scale(rock, 0.85 + 0.3 * hash(i as f32, w[0].1)) };
            b.poly(
                &[at(i, w[0].0, w[0].1), at(i + 1, w[0].0, w[0].1), at(i + 1, w[1].0, w[1].1), at(i, w[1].0, w[1].1)],
                [0.0, 0.0, 0.0],
                col,
            );
        }
    }
    b.glass = true;
    b.cap(&ring(0.0, 0.0, 1.85, 14, 0.0), 7.35, true, YELLOW);
    b.glass = false;
    for k in 0..5 {
        let a = k as f32 * 1.3;
        b.egg([a.cos() * 0.8, 7.9 + 0.35 * (k % 3) as f32, a.sin() * 0.8], [0.45, 0.6, 0.45], LAVA);
    }
    for (x, z) in [(6.2, 3.4), (-6.4, 2.6), (-5.0, -4.8), (5.4, -4.6)] {
        b.shrub(x, z, 0.8, &planting(l), false);
    }
    b
}

/// A little shrine on a stone pillar with a flame under its thatch.
fn torch_hut(l: &Look) -> Build {
    let mut b = Build::default();
    let basalt = rgb(92, 92, 100);
    b.step((0.0, 0.0), 0.0, 2.8, 0.9, 2.5, basalt);
    b.step((0.0, 0.0), 0.9, 1.6, 4.2, 1.3, scale(basalt, 1.15));
    b.cuboid([-1.9, 4.2, -1.9], [1.9, 4.6, 1.9], l.wall);
    for (x, z) in [(-1.5, -1.5), (1.5, -1.5), (1.5, 1.5), (-1.5, 1.5)] {
        rod(&mut b.v, [x, 4.6, z], [x, 7.0, z], 0.16, 0.16, 6, WOOD);
    }
    b.glass = true;
    b.spun([0.0, 4.6, 0.0], &[(0.0, 0.7), (0.5, 0.8), (1.2, 0.45), (1.9, 0.0)], 10, LAVA);
    b.glass = false;
    b.thatch((0.0, 0.0), 7.0, 2.9, 2.6, rgb(206, 162, 86));
    b
}
