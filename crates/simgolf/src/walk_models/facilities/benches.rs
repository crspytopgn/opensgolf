//! The worlds' benches as models for the walk camera: the six kinds the game places (the path's bench and the five of the
//! build menu), each in the shape and colours its world's overhead picture gives it.
//!
//! The parts are in the pictures' own units, 50 to a bench's length, x along the seat, y towards its back and z up, and
//! `model` brings them to a size a golfer can sit on.

use super::*;

/// A picture's unit in metres of the walk's world, whose people stand `HERO` times their height.
const UNIT: f32 = 0.048 * crate::walk::HERO;

/// The benches' pictures, in the order of the kinds below.
const PICTURES: [&str; 6] = [
    "scenic/benw01",
    "flowers/box bench",
    "flowers/red bench",
    "flowers/round wood bench",
    "flowers/backless bench",
    "flowers/lovers bench",
];
const PATH: usize = 0;
const STONE_BENCH: usize = 1;
const RED_BENCH: usize = 2;
const ROUND: usize = 3;
const BACKLESS: usize = 4;

/// Which bench the picture `name` (lower case, with no extension) shows.
pub fn of_picture(name: &str) -> Option<usize> {
    PICTURES.iter().position(|p| *p == name)
}

const TIMBER: Rgb = rgb(158, 106, 66);
const DARK: Rgb = rgb(62, 46, 38);
const CRIMSON: Rgb = rgb(200, 36, 34);
const GREY: Rgb = rgb(158, 160, 152);
const GREY_DARK: Rgb = rgb(104, 106, 102);
const JADE: Rgb = rgb(66, 164, 134);
const IRON: Rgb = rgb(46, 44, 56);

/// A point of the pictures' space in the model's, whose front is +z.
fn at(x: f32, y: f32, z: f32) -> V {
    [x, z, -y]
}

#[derive(Default)]
struct Bench(Build);

impl Bench {
    /// A box by its centre and its whole size.
    fn block(&mut self, c: (f32, f32, f32), s: (f32, f32, f32), col: Rgb) {
        let (h, c) = ([s.0 * 0.5, s.2 * 0.5, s.1 * 0.5], at(c.0, c.1, c.2));
        self.0.cuboid(sub(c, h), add(c, h), col);
    }

    /// A round piece from `a` to `b`, radii `ra` and `rb`, with flat ends.
    fn tube(&mut self, a: (f32, f32, f32), b: (f32, f32, f32), ra: f32, rb: f32, col: Rgb) {
        let (a, b) = (at(a.0, a.1, a.2), at(b.0, b.1, b.2));
        let d = sub(b, a);
        let l = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        let e = l * 0.01;
        lathe(&mut self.0.v, a, norm(d), &[(0.0, 0.0), (0.0, ra), (e, ra), (l - e, rb), (l, rb), (l, 0.0)], 10, |_, _| col);
    }

    fn blob(&mut self, c: (f32, f32, f32), r: (f32, f32, f32), col: Rgb) {
        self.0.egg(at(c.0, c.1, c.2), [r.0, r.2, r.1], col);
    }

    /// Square posts up to `h` at each of `xs` and `y`.
    fn legs(&mut self, xs: f32, y: f32, h: f32, col: Rgb) {
        for x in [-xs, xs] {
            self.block((x, y, h * 0.5), (3.0, 3.0, h), col);
        }
    }

    /// A thick slab on two feet.
    fn slab(&mut self, top: Rgb, feet: Rgb) {
        self.block((0.0, 0.0, 13.0), (48.0, 17.0, 5.0), top);
        for x in [-15.0, 15.0] {
            self.block((x, 0.0, 5.2), (9.0, 13.0, 10.6), feet);
        }
    }

    /// A plank on two feet.
    fn plank(&mut self, top: Rgb, feet: Rgb) {
        self.block((0.0, 0.0, 12.0), (50.0, 18.0, 4.0), top);
        for x in [-17.0, 17.0] {
            self.block((x, 0.0, 5.0), (5.0, 15.0, 10.0), feet);
        }
    }

    /// A whole log on two crosspieces.
    fn log(&mut self, bark: Rgb, ends: Rgb, feet: Rgb) {
        self.tube((-26.0, 0.0, 12.0), (26.0, 0.0, 12.0), 7.0, 6.6, bark);
        self.tube((-26.3, 0.0, 12.0), (26.3, 0.0, 12.0), 5.8, 5.6, ends);
        for x in [-15.0, 15.0] {
            self.tube((x, -8.0, 3.6), (x, 8.0, 3.6), 4.4, 4.4, feet);
        }
    }

    /// A log with its top sawn flat, on stones.
    fn half_log(&mut self, bark: Rgb, top: Rgb, feet: Rgb) {
        self.tube((-25.0, 0.0, 10.6), (25.0, 0.0, 10.6), 7.8, 7.8, bark);
        self.block((0.0, 0.0, 17.6), (50.0, 12.0, 2.4), top);
        for x in [-16.0, 16.0] {
            self.block((x, 0.0, 3.0), (7.0, 17.0, 6.0), feet);
        }
    }

    /// The plain park bench: a seat, one board to lean on, four posts.
    fn board(&mut self, wood: Rgb, posts: Rgb) {
        self.block((0.0, 0.0, 12.0), (50.0, 18.0, 3.0), wood);
        self.block((0.0, 9.0, 24.0), (50.0, 2.0, 8.0), wood);
        self.legs(21.0, -7.0, 11.0, posts);
        self.legs(21.0, 10.4, 29.0, posts);
    }

    /// A seat with arms and a back of two rails.
    fn arms(&mut self, seat: Rgb, rails: [Rgb; 2], frame: Rgb) {
        self.block((0.0, -2.0, 12.0), (46.0, 18.0, 3.0), seat);
        for (z, col) in [(18.0, rails[0]), (24.0, rails[1])] {
            self.block((0.0, 8.0, z), (46.0, 2.0, 4.0), col);
        }
        self.legs(22.0, -10.0, 20.0, frame);
        self.legs(22.0, 9.0, 28.0, frame);
        for x in [-22.0, 22.0] {
            self.block((x, -1.0, 20.0), (3.4, 20.0, 2.0), frame);
        }
    }

    /// The garden bench by the paths: four slats to sit on, `backs` to lean on, sloping, in a dark frame.
    fn slats(&mut self, seat: Rgb, backs: &[Rgb], frame: Rgb, arms: bool) {
        for y in [-8.0, -3.0, 2.0, 7.0] {
            self.block((0.0, y, 12.5), (52.0, 4.0, 2.0), seat);
        }
        let step = 12.0 / backs.len() as f32 + 1.0;
        for (i, &col) in backs.iter().enumerate() {
            let i = i as f32;
            self.block((0.0, 10.0 + i * 0.8, 18.0 + i * step), (52.0, 1.8, step - 1.0), col);
        }
        for x in [-21.0, 21.0] {
            self.block((x, -7.0, 5.7), (3.0, 3.0, 11.4), frame);
            self.tube((x, 10.0, 0.0), (x, 14.0, 31.0), 1.7, 1.5, frame);
            self.block((x, 1.0, 10.4), (3.0, 20.0, 2.0), frame);
            if arms {
                self.block((x, -1.0, 20.0), (3.0, 21.0, 1.8), frame);
                self.block((x, -10.0, 15.0), (2.4, 2.4, 10.0), frame);
            }
        }
    }

    /// Canes or irons: a seat of bars and a back of uprights under a rail (`uprights`) or of two more bars.
    fn bars(&mut self, col: Rgb, r: f32, uprights: bool) {
        for y in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            self.tube((-24.0, y, 12.0), (24.0, y, 12.0), r, r, col);
        }
        for x in [-22.0, 22.0] {
            self.tube((x, -7.0, 0.0), (x, -7.0, 12.0), r, r, col);
            self.tube((x, 10.0, 0.0), (x, 10.0, 31.0), r, r, col);
        }
        if uprights {
            self.tube((-24.0, 10.0, 28.0), (24.0, 10.0, 28.0), r, r, col);
            for i in -3..=3i32 {
                let x = i as f32 * 5.5;
                self.tube((x, 10.0, 12.0), (x, 10.0, 28.0 + 1.5 * (3 - i.abs()) as f32), r * 0.6, r * 0.6, col);
            }
        } else {
            for z in [19.0, 25.0] {
                self.tube((-24.0, 10.0, z), (24.0, 10.0, z), r * 0.8, r * 0.8, col);
            }
        }
    }

    /// The tea house's red bench under its paper parasol.
    fn parasol(&mut self) {
        self.block((0.0, 0.0, 12.0), (50.0, 24.0, 3.0), CRIMSON);
        self.legs(21.0, -8.0, 10.6, DARK);
        self.legs(21.0, 8.0, 10.6, DARK);
        self.tube((22.0, 14.0, 0.0), (22.0, 14.0, 60.0), 1.3, 1.3, DARK);
        self.tube((22.0, 14.0, 50.0), (22.0, 14.0, 61.0), 24.0, 1.0, CRIMSON);
    }

    /// A dark wooden settle with a red cushion.
    fn cushioned(&mut self) {
        self.arms(TIMBER, [DARK, DARK], DARK);
        self.block((0.0, -2.0, 14.0), (20.0, 14.0, 2.0), CRIMSON);
    }

    /// The temple's stone seat, jade cushioned, with a vine over its shoulder.
    fn temple(&mut self) {
        let pale = rgb(200, 192, 164);
        self.block((0.0, 2.0, 8.0), (48.0, 18.0, 16.0), GREY);
        self.block((0.0, 2.0, 17.0), (52.0, 20.0, 3.0), pale);
        self.block((0.0, 11.0, 27.0), (48.0, 5.0, 20.0), GREY);
        self.block((0.0, 11.0, 38.0), (52.0, 7.0, 3.0), pale);
        for x in [-23.5, 23.5] {
            self.block((x, 1.0, 22.0), (5.0, 17.0, 9.0), pale);
        }
        self.block((0.0, -0.4, 19.4), (36.0, 13.0, 2.0), JADE);
        for (x, z) in [(22.0, 39.0), (17.0, 40.0), (25.0, 33.0), (24.0, 27.0)] {
            self.blob((x, 8.0, z), (4.0, 3.4, 3.4), LEAF);
        }
    }

    /// The Moon's bench: half a tank with a cushion on it.
    fn tank(&mut self) {
        let (white, blue, orange) = (rgb(214, 218, 230), rgb(52, 104, 206), rgb(242, 124, 40));
        self.tube((-24.0, 0.0, 9.0), (24.0, 0.0, 9.0), 8.6, 8.6, white);
        for x in [-22.0, 22.0] {
            self.tube((x - 1.6, 0.0, 9.0), (x + 1.6, 0.0, 9.0), 9.6, 9.6, orange);
        }
        self.block((0.0, -1.0, 18.0), (40.0, 15.0, 3.0), blue);
        self.block((0.0, 7.6, 24.0), (46.0, 2.4, 16.0), white);
    }

    /// Waffle slats between candy canes.
    fn canes(&mut self) {
        let (a, b) = (rgb(236, 184, 104), rgb(218, 158, 80));
        for i in 0..4 {
            self.block((0.0, -8.0 + i as f32 * 5.0, 12.0), (46.0, 4.0, 2.4), if i % 2 == 0 { a } else { b });
        }
        for i in 0..3 {
            self.block((0.0, 9.6, 18.0 + i as f32 * 5.0), (46.0, 2.0, 4.0), if i % 2 == 0 { a } else { b });
        }
        for x in [-24.0, 24.0] {
            let mut path = vec![(9.6, 0.0)];
            path.extend((1..=10).map(|i| (9.6, i as f32 * 3.0)));
            path.extend((1..=5).map(|i| {
                let (s, c) = (i as f32 * PI / 5.0).sin_cos();
                (5.6 + 4.0 * c, 30.0 + 4.0 * s)
            }));
            for (i, w) in path.windows(2).enumerate() {
                self.tube((x, w[0].0, w[0].1), (x, w[1].0, w[1].1), 1.9, 1.9, if i % 2 == 0 { RED } else { WHITE });
            }
            for i in 0..4 {
                let z = i as f32 * 3.4;
                self.tube((x, -8.0, z), (x, -8.0, z + 3.4), 1.9, 1.9, if i % 2 == 0 { RED } else { WHITE });
            }
        }
    }

    /// A round seat about a planted middle.
    fn round(&mut self, wood: Rgb, foot: Rgb, r: f32) {
        self.tube((0.0, 0.0, 0.0), (0.0, 0.0, 11.0), r, r, foot);
        self.tube((0.0, 0.0, 11.0), (0.0, 0.0, 14.0), 25.0, 25.0, wood);
    }

    /// Snow lying along a seat at height `z`.
    fn snow(&mut self, y: f32, z: f32, half: (f32, f32)) {
        self.blob((2.0, y, z), (half.0, half.1, 2.0), SNOW);
    }

    fn fern(&mut self, x: f32, y: f32) {
        for i in 0..6 {
            let (s, c) = (i as f32 * TAU / 6.0).sin_cos();
            self.tube((x, y, 0.0), (x + 6.0 * c, y + 6.0 * s, 7.0), 1.2, 0.3, rgb(122, 178, 54));
        }
    }

    /// Two boards on a small plated dinosaur, its nose to +x.
    fn dinosaur(&mut self) {
        let (skin, plate, wood) = (rgb(62, 142, 126), rgb(226, 104, 44), rgb(214, 142, 74));
        self.blob((0.0, 0.0, 10.0), (17.0, 8.0, 7.0), skin);
        self.tube((13.0, 0.0, 10.0), (24.0, 0.0, 8.0), 4.0, 2.6, skin);
        self.blob((26.0, 0.0, 8.0), (5.0, 3.0, 3.0), skin);
        self.tube((-13.0, 0.0, 10.0), (-32.0, 0.0, 3.0), 4.6, 0.8, skin);
        for (x, y) in [(-9.0, -5.0), (9.0, -5.0), (-9.0, 5.0), (9.0, 5.0)] {
            self.tube((x, y, 0.0), (x, y, 8.0), 2.4, 2.8, skin);
        }
        self.block((0.0, 0.0, 18.0), (30.0, 17.0, 3.0), wood);
        self.block((0.0, 8.0, 26.0), (30.0, 2.4, 13.0), wood);
        for i in -2..=2 {
            let i = i as f32;
            self.blob((i * 7.0, 10.4, 30.0 - i.abs() * 2.0), (3.0, 1.2, 5.6), plate);
        }
    }

    /// A stone coffin, its lid leant up behind and its cushion red.
    fn coffin(&mut self) {
        let (stone, lid) = (rgb(120, 108, 102), rgb(98, 88, 84));
        let foot = [(-25.0, -6.0), (-14.0, -11.0), (25.0, -7.0), (25.0, 7.0), (-14.0, 11.0), (-25.0, 6.0)];
        let side = |k: f32| foot.map(|(x, y): (f32, f32)| (x * k, -y * k)).to_vec();
        self.0.prism(&side(1.0), 0.0, 12.0, stone);
        self.0.prism(&side(0.86), 12.0, 13.4, CRIMSON);
        let face = [(-25.0, 12.0), (-25.0, 17.0), (-14.0, 31.0), (25.0, 28.0), (25.0, 12.0)];
        let middle = at(0.0, 12.4, 18.0);
        let front: Vec<V> = face.iter().map(|&(x, z)| at(x, 11.2, z)).collect();
        let back: Vec<V> = face.iter().map(|&(x, z)| at(x, 13.6, z)).collect();
        self.0.poly(&front, middle, lid);
        self.0.poly(&back, middle, lid);
        for i in 0..face.len() {
            let j = (i + 1) % face.len();
            self.0.poly(&[front[i], front[j], back[j], back[i]], middle, stone);
        }
    }

    /// The porch swing of Louisiana, its seat hung from a white frame.
    fn swing(&mut self) {
        let (green, white) = (rgb(34, 82, 66), WHITE);
        for x in [-30.0, 30.0] {
            for y in [-13.0, 13.0] {
                self.tube((x, y, 0.0), (x, 0.0, 46.0), 1.6, 1.5, white);
            }
        }
        self.tube((-32.0, 0.0, 46.0), (32.0, 0.0, 46.0), 1.8, 1.8, white);
        for y in [-7.0, -2.0, 3.0] {
            self.block((0.0, y, 12.0), (46.0, 4.2, 2.0), green);
        }
        for z in [17.0, 22.0, 27.0] {
            self.block((0.0, 7.0 + (z - 17.0) * 0.16, z), (46.0, 1.8, 4.2), green);
        }
        for x in [-21.0, 21.0] {
            self.block((x, -0.5, 11.0), (2.4, 17.0, 1.6), green);
            for y in [-8.0, 7.6] {
                self.tube((x, y, 11.0), (x, 0.0, 46.0), 0.5, 0.5, STEEL);
            }
        }
    }
}

/// The bench `kind` (`of_picture`) of `world`, in the walk's units, its front to +z.
pub fn model(world: &str, kind: usize) -> Vec<Vert> {
    let mut b = Bench::default();
    draw(&mut b, world, kind);
    b.0.v
        .into_iter()
        .map(|mut v| {
            v.pos = v.pos.map(|q| q * UNIT * M);
            v
        })
        .collect()
}

fn draw(b: &mut Bench, world: &str, kind: usize) {
    let green = rgb(38, 92, 68);
    match (world, kind) {
        ("alpine", PATH) => b.slats(rgb(134, 86, 52), &[rgb(122, 74, 44); 3], rgb(84, 50, 32), true),
        ("alpine", STONE_BENCH) => b.half_log(rgb(132, 78, 42), rgb(206, 154, 98), rgb(92, 54, 32)),
        ("alpine", RED_BENCH) => b.board(rgb(178, 34, 34), rgb(92, 54, 32)),
        ("alpine", ROUND) => {
            b.round(rgb(206, 154, 98), rgb(120, 76, 46), 18.0);
            b.tube((0.0, 0.0, 14.0), (0.0, 0.0, 16.0), 11.0, 11.0, DARK);
            b.blob((0.0, 0.0, 20.0), (12.0, 12.0, 10.0), LEAF);
            for i in 0..9 {
                let (s, c) = (i as f32 * TAU / 9.0).sin_cos();
                b.blob((10.6 * c, 10.6 * s, 22.0 + 3.0 * (i % 3) as f32), (1.8, 1.8, 1.8), RED);
            }
        }
        ("alpine", BACKLESS) => b.plank(rgb(206, 154, 98), GREY),
        ("alpine", _) => {
            let (wood, side) = (rgb(206, 154, 98), rgb(104, 60, 36));
            b.block((0.0, -2.0, 12.0), (40.0, 16.0, 3.0), wood);
            b.block((0.0, 7.0, 24.0), (40.0, 2.6, 22.0), rgb(132, 78, 42));
            for x in [-21.0, 21.0] {
                b.block((x, -1.0, 10.0), (3.0, 18.0, 20.0), side);
            }
            // a heart on its back
            for x in [-4.0, 4.0] {
                b.tube((x, 5.8, 28.0), (x, 5.0, 28.0), 4.6, 4.6, CRIMSON);
            }
            b.0.sheet(&[at(-8.2, 5.1, 26.4), at(8.2, 5.1, 26.4), at(0.0, 5.1, 17.0)], CRIMSON);
        }

        ("ancient-egypt", PATH) => {
            let (sand, turquoise) = (rgb(232, 200, 140), rgb(38, 158, 158));
            for y in [-8.0, -3.0, 2.0, 7.0] {
                b.block((0.0, y, 12.5), (47.0, 4.2, 2.0), rgb(172, 118, 70));
            }
            for (i, col) in [turquoise, CRIMSON, turquoise].into_iter().enumerate() {
                let i = i as f32;
                b.block((0.0, 10.0 + i * 0.4, 17.0 + i * 5.0), (47.0, 1.8, 4.0), col);
            }
            for x in [-25.5, 25.5] {
                b.block((x, -1.4, 8.0), (5.0, 19.0, 16.0), sand);
                b.block((x, 11.0, 17.0), (5.0, 5.0, 34.0), sand);
                b.block((x, 11.0, 35.0), (6.0, 6.0, 2.0), GOLD);
                b.block((x, -1.4, 17.0), (6.0, 19.0, 2.0), GOLD);
            }
        }
        ("ancient-egypt", STONE_BENCH) => {
            b.slab(rgb(244, 240, 222), rgb(214, 170, 112));
            for y in [-8.7, 8.7] {
                b.block((0.0, y, 13.0), (46.0, 0.6, 2.4), rgb(38, 158, 158));
            }
        }
        ("ancient-egypt", RED_BENCH) => b.board(rgb(208, 66, 46), GOLD),
        ("ancient-egypt", ROUND) => {
            b.block((0.0, 0.0, 12.0), (52.0, 16.0, 6.0), rgb(242, 206, 142));
            for x in [-16.0, 16.0] {
                b.tube((x, -7.0, 4.6), (x, 7.0, 4.6), 4.6, 4.6, rgb(36, 66, 176));
            }
        }
        ("ancient-egypt", BACKLESS) => b.log(rgb(148, 104, 70), rgb(196, 150, 102), DARK),
        ("ancient-egypt", _) => b.arms(rgb(38, 172, 172), [rgb(36, 66, 176), GOLD], GOLD),

        ("bayou", PATH) => b.swing(),
        ("bayou", STONE_BENCH) => b.slab(rgb(192, 104, 84), rgb(140, 66, 54)),
        ("bayou", ROUND) => b.log(rgb(172, 162, 142), rgb(204, 192, 168), DARK),
        ("bayou", BACKLESS) => b.plank(rgb(182, 170, 146), rgb(80, 66, 58)),

        ("dinosaur-island", PATH) => {
            b.slats(rgb(218, 138, 72), &[rgb(160, 92, 48), rgb(160, 92, 48)], rgb(240, 230, 208), false);
        }
        ("dinosaur-island", STONE_BENCH) => {
            let bone = rgb(244, 238, 222);
            b.block((0.0, 0.0, 14.0), (50.0, 18.0, 5.0), rgb(238, 210, 160));
            for x in [-15.0, 15.0] {
                b.tube((x, 0.0, 2.0), (x, 0.0, 12.0), 5.0, 4.0, bone);
                for y in [-6.0, 6.0] {
                    b.blob((x, y, 3.4), (4.4, 4.0, 3.6), bone);
                }
            }
        }
        ("dinosaur-island", RED_BENCH) => b.board(rgb(236, 88, 40), rgb(244, 238, 222)),
        ("dinosaur-island", ROUND) => {
            b.half_log(rgb(170, 110, 60), rgb(226, 156, 88), GREY);
            b.fern(-27.0, -4.0);
        }
        ("dinosaur-island", BACKLESS) => b.plank(rgb(232, 158, 88), rgb(148, 88, 50)),
        ("dinosaur-island", _) => b.dinosaur(),

        ("haunted", PATH | ROUND) => b.bars(IRON, 1.6, true),
        ("haunted", STONE_BENCH) => b.slab(rgb(152, 148, 160), rgb(92, 90, 108)),
        ("haunted", RED_BENCH) => b.coffin(),
        ("haunted", BACKLESS) => b.half_log(rgb(84, 74, 74), rgb(132, 116, 106), rgb(74, 72, 90)),
        ("haunted", _) => {
            let (purple, black) = (rgb(104, 58, 146), rgb(32, 26, 40));
            b.block((0.0, -2.0, 12.0), (46.0, 18.0, 4.0), purple);
            b.block((0.0, 8.0, 20.0), (46.0, 3.0, 20.0), black);
            for x in [-11.0, 11.0] {
                b.blob((x, 8.0, 30.0), (12.0, 1.6, 7.0), black);
            }
            b.legs(21.0, -9.0, 10.0, black);
            b.legs(21.0, 7.0, 10.0, black);
            for x in [-22.0, 22.0] {
                b.block((x, -2.0, 17.0), (3.0, 18.0, 6.0), black);
            }
        }

        ("japanese-garden", PATH) => b.slats(TIMBER, &[TIMBER, TIMBER], DARK, false),
        ("volcanic-islands", PATH) => {
            let wood = rgb(166, 118, 72);
            for y in [-8.0, -3.0, 2.0, 7.0] {
                b.block((0.0, y, 13.0), (50.0, 4.4, 2.0), wood);
            }
            for i in 0..2 {
                let i = i as f32;
                b.block((0.0, 11.0 + i * 0.7, 20.0 + i * 7.0), (50.0, 1.8, 4.4), rgb(120, 80, 50));
            }
            for x in [-19.0, 19.0] {
                b.tube((x, -2.0, 0.0), (x, -2.0, 12.0), 7.0, 6.0, rgb(70, 68, 78));
                b.tube((x, 9.0, 10.0), (x, 13.4, 31.0), 1.7, 1.5, DARK);
            }
        }
        ("japanese-garden", STONE_BENCH) => b.slab(GREY, GREY_DARK),
        ("volcanic-islands", STONE_BENCH) => b.slab(rgb(80, 78, 86), rgb(52, 50, 60)),
        ("japanese-garden" | "volcanic-islands", RED_BENCH) => b.parasol(),
        ("japanese-garden", ROUND) => b.bars(rgb(204, 182, 96), 2.2, false),
        ("volcanic-islands", ROUND) => b.bars(rgb(142, 78, 46), 2.2, false),
        ("japanese-garden", BACKLESS) => b.plank(TIMBER, DARK),
        ("volcanic-islands", BACKLESS) => b.plank(rgb(192, 144, 98), DARK),
        ("japanese-garden" | "volcanic-islands", _) => b.cushioned(),

        ("jungle-ruins", STONE_BENCH) => {
            b.slab(rgb(222, 212, 176), rgb(156, 146, 120));
            for x in [-15.0, 15.0] {
                b.block((x, -6.6, 6.0), (5.0, 1.0, 5.0), rgb(160, 54, 42));
            }
        }
        ("jungle-ruins", RED_BENCH) => b.board(rgb(214, 62, 44), rgb(108, 60, 36)),
        ("jungle-ruins", ROUND) => {
            b.half_log(rgb(96, 66, 46), rgb(152, 100, 60), GREY);
            b.fern(-27.0, -4.0);
        }
        ("jungle-ruins", BACKLESS) => b.plank(rgb(152, 96, 58), rgb(82, 52, 36)),
        ("jungle-ruins", _) => b.temple(),

        ("mediterranean", PATH) => b.slats(rgb(164, 112, 68), &[rgb(164, 112, 68), rgb(164, 112, 68)], IRON, false),
        ("mediterranean", STONE_BENCH) => b.slab(rgb(240, 224, 194), rgb(192, 172, 138)),
        ("mediterranean", RED_BENCH) => {
            b.block((0.0, 0.0, 6.0), (50.0, 20.0, 12.0), WHITE);
            b.block((0.0, 0.0, 13.0), (50.0, 20.0, 2.0), BLUE);
            b.block((0.0, 12.0, 15.0), (50.0, 5.0, 30.0), WHITE);
            b.block((0.0, 12.0, 31.0), (54.0, 8.0, 2.4), rgb(206, 112, 68));
        }
        ("mediterranean", ROUND) => {
            b.block((0.0, 0.0, 11.0), (48.0, 16.0, 4.0), rgb(236, 172, 130));
            for x in [-15.0, 15.0] {
                b.tube((x, 0.0, 0.0), (x, 0.0, 9.0), 6.0, 7.4, rgb(196, 92, 58));
            }
        }
        ("mediterranean", BACKLESS) => b.plank(rgb(164, 112, 68), rgb(232, 222, 200)),
        ("mediterranean", _) => {
            b.block((0.0, -2.0, 12.0), (46.0, 18.0, 3.0), BLUE);
            for i in 0..5 {
                b.block((-18.0 + i as f32 * 9.0, 8.0, 21.0), (4.0, 2.0, 16.0), BLUE);
            }
            b.block((0.0, 8.0, 30.0), (46.0, 3.0, 3.0), BLUE);
            b.legs(21.0, -9.0, 11.0, BLUE);
            b.legs(21.4, 8.0, 29.0, BLUE);
        }

        ("moon-base", PATH | ROUND) => b.tank(),
        ("moon-base", STONE_BENCH) => {
            b.blob((0.0, 0.0, 12.0), (26.0, 9.0, 4.4), rgb(206, 204, 200));
            for x in [-14.0, 14.0] {
                b.blob((x, 0.0, 4.0), (6.0, 7.0, 6.0), rgb(130, 132, 142));
            }
        }
        ("moon-base", RED_BENCH) => {
            let orange = rgb(242, 124, 40);
            b.block((0.0, -2.0, 12.0), (44.0, 17.0, 4.0), orange);
            b.block((0.0, 7.0, 22.0), (48.0, 3.4, 18.0), orange);
            for x in [-23.4, 23.4] {
                b.block((x, -1.0, 8.0), (4.0, 20.0, 15.0), WHITE);
            }
            b.block((0.0, 7.0, 32.0), (50.0, 4.4, 3.0), WHITE);
        }
        ("moon-base", BACKLESS) => {
            b.block((0.0, 0.0, 13.0), (50.0, 16.0, 4.0), rgb(196, 202, 218));
            for x in [-16.0, 16.0] {
                b.tube((x, 0.0, 0.0), (x, 0.0, 11.0), 7.0, 4.0, rgb(96, 102, 126));
            }
            // a strip of light along its edge
            b.0.glass = true;
            b.block((0.0, -8.4, 12.6), (46.0, 1.0, 1.6), rgb(96, 206, 250));
            b.0.glass = false;
        }
        ("moon-base", _) => {
            b.tube((0.0, 0.0, 0.0), (0.0, 0.0, 6.0), 19.0, 17.0, WHITE);
            for (x, col) in [(-11.0, rgb(240, 106, 176)), (11.0, rgb(146, 88, 220))] {
                b.blob((x, -1.0, 11.0), (12.0, 10.0, 7.0), col);
                b.blob((x, 9.0, 22.0), (11.0, 4.0, 12.0), col);
            }
        }

        ("nordic", PATH) => {
            b.slats(CRIMSON, &[CRIMSON; 3], rgb(84, 52, 38), true);
            b.tube((-25.0, 13.2, 32.0), (25.0, 13.2, 32.0), 2.0, 2.0, SNOW);
            b.blob((-12.0, 0.0, 13.8), (11.0, 7.0, 2.2), SNOW);
        }
        ("nordic", STONE_BENCH) => {
            b.slab(rgb(170, 176, 190), rgb(128, 136, 156));
            b.snow(1.0, 15.6, (19.0, 6.0));
        }
        ("nordic", ROUND) => {
            b.log(rgb(156, 100, 60), rgb(206, 156, 104), DARK);
            b.snow(0.0, 18.6, (20.0, 4.4));
        }
        ("nordic", BACKLESS) => {
            b.plank(rgb(176, 112, 66), DARK);
            b.snow(1.0, 14.2, (20.0, 6.0));
        }
        ("nordic", RED_BENCH) => {
            b.board(CRIMSON, WHITE);
            b.snow(9.0, 28.4, (19.0, 1.8));
        }
        ("nordic", _) => {
            let blue = rgb(38, 88, 122);
            b.arms(blue, [blue, blue], WHITE);
            b.snow(8.0, 26.4, (18.0, 1.8));
        }

        ("outback", STONE_BENCH) => b.slab(rgb(216, 126, 82), rgb(164, 82, 50)),
        ("outback", ROUND) => b.log(rgb(140, 98, 62), rgb(190, 142, 94), DARK),
        ("outback", BACKLESS) => b.plank(rgb(158, 110, 72), DARK),
        ("outback", PATH) => b.slats(rgb(178, 160, 134), &[rgb(142, 128, 112); 3], rgb(78, 56, 44), true),
        ("bayou" | "outback", RED_BENCH) => b.board(rgb(206, 38, 36), WHITE),
        ("bayou" | "outback", _) => b.arms(green, [green, green], WHITE),

        ("safari", PATH) => {
            let (wood, pole) = (rgb(168, 116, 68), rgb(102, 68, 42));
            for y in [-6.0, 0.0, 6.0] {
                b.tube((-23.0, y, 13.0), (23.0, y, 13.0), 2.6, 2.6, wood);
            }
            for z in [20.0, 26.0, 32.0] {
                b.tube((-23.0, 10.0, z), (23.0, 10.0, z), 2.2, 2.2, pole);
            }
            for x in [-20.0, 20.0] {
                b.tube((x, -7.0, 0.0), (x, -7.0, 13.0), 2.2, 1.8, DARK);
                b.tube((x, 10.0, 0.0), (x, 12.0, 36.0), 2.2, 1.8, DARK);
            }
        }
        ("safari", STONE_BENCH) => {
            b.block((0.0, 0.0, 13.0), (48.0, 17.0, 5.0), rgb(198, 168, 130));
            for x in [-15.0, 15.0] {
                b.blob((x, 0.0, 5.0), (8.0, 8.0, 7.0), rgb(146, 118, 92));
            }
        }
        ("safari", RED_BENCH) => b.slats(rgb(170, 90, 50), &[rgb(170, 90, 50), rgb(170, 90, 50)], DARK, false),
        ("safari", ROUND) => {
            // about an acacia
            b.round(rgb(200, 150, 96), rgb(110, 76, 50), 9.0);
            b.tube((0.0, 0.0, 14.0), (2.0, 0.0, 52.0), 3.4, 2.4, rgb(112, 82, 56));
            for i in 0..5 {
                let (s, c) = (i as f32 * TAU / 5.0).sin_cos();
                b.tube((2.0, 0.0, 48.0), (2.0 + 17.0 * c, 17.0 * s, 64.0), 1.8, 1.0, rgb(112, 82, 56));
                let leaf = if i % 2 == 0 { rgb(104, 118, 48) } else { rgb(122, 134, 58) };
                b.blob((2.0 + 18.0 * c, 18.0 * s, 67.0), (17.0, 17.0, 5.0), leaf);
            }
            b.blob((2.0, 0.0, 71.0), (20.0, 20.0, 5.6), rgb(116, 130, 54));
        }
        ("safari", BACKLESS) => b.log(rgb(128, 82, 48), rgb(196, 146, 92), DARK),
        ("safari", _) => {
            let (canvas, pole) = (rgb(238, 222, 180), rgb(124, 80, 48));
            b.block((0.0, -1.0, 13.0), (46.0, 18.0, 2.0), canvas);
            b.block((0.0, 9.0, 25.0), (46.0, 1.6, 14.0), canvas);
            for x in [-24.0, 24.0] {
                b.tube((x, -10.0, 0.0), (x, -10.0, 19.0), 1.7, 1.7, pole);
                b.tube((x, 9.0, 0.0), (x, 9.0, 34.0), 1.7, 1.7, pole);
                b.block((x, -1.0, 19.6), (3.0, 21.0, 2.0), pole);
            }
        }

        ("sugar-island", PATH | ROUND) => b.canes(),
        ("sugar-island", STONE_BENCH) => {
            b.slab(rgb(228, 172, 92), rgb(244, 234, 212));
            b.block((0.0, 0.0, 16.4), (46.0, 15.0, 2.0), rgb(240, 146, 196));
        }
        ("sugar-island", RED_BENCH) => {
            let red = rgb(232, 36, 64);
            b.block((0.0, -2.0, 12.0), (44.0, 18.0, 5.0), red);
            b.block((0.0, 8.0, 21.0), (48.0, 4.0, 18.0), red);
            for x in [-16.0, 0.0, 16.0] {
                b.blob((x, 8.0, 31.0), (6.4, 5.0, 7.0), red);
            }
            b.legs(23.0, -9.0, 17.0, WHITE);
            b.legs(23.0, 7.0, 11.0, WHITE);
            for x in [-23.0, 23.0] {
                b.block((x, -2.0, 17.6), (3.4, 18.0, 2.4), WHITE);
            }
        }
        ("sugar-island", BACKLESS) => {
            // a striped stick under a waffle
            for i in 0..8 {
                let x = -26.0 + i as f32 * 6.5;
                b.tube((x, 0.0, 9.6), (x + 6.5, 0.0, 9.6), 7.8, 7.8, if i % 2 == 0 { RED } else { WHITE });
            }
            b.block((0.0, 0.0, 17.2), (50.0, 14.0, 2.8), rgb(232, 178, 92));
            for x in [-15.0, 15.0] {
                b.block((x, 0.0, 2.4), (7.0, 17.0, 4.8), rgb(96, 56, 36));
            }
        }
        ("sugar-island", _) => {
            let pink = rgb(240, 146, 196);
            b.block((0.0, -2.0, 12.0), (44.0, 18.0, 4.0), pink);
            b.block((0.0, 8.0, 19.0), (44.0, 3.0, 14.0), pink);
            for x in [-10.4, 10.4] {
                b.blob((x, 8.0, 27.0), (12.0, 2.4, 9.0), pink);
            }
            b.legs(23.0, -9.0, 18.0, WHITE);
            b.legs(23.0, 7.0, 18.0, WHITE);
            for x in [-23.0, 23.0] {
                b.block((x, -1.0, 18.6), (3.0, 19.0, 2.4), WHITE);
            }
        }

        (_, STONE_BENCH) => b.slab(GREY, GREY_DARK),
        (_, RED_BENCH) => b.board(CRIMSON, WHITE),
        (_, ROUND) => b.log(TIMBER, rgb(206, 154, 98), DARK),
        (_, BACKLESS) => b.plank(TIMBER, DARK),
        (_, PATH) => b.slats(TIMBER, &[TIMBER; 3], DARK, true),
        (_, _) => b.arms(green, [green, green], WHITE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_worlds_benches_stand_on_the_ground_at_a_size_to_sit_on() {
        for world in super::super::worlds() {
            for (kind, name) in PICTURES.iter().enumerate() {
                assert_eq!(of_picture(name), Some(kind));
                let v = model(world, kind);
                let of = |k: usize| {
                    v.iter().map(|v| v.pos[k] / M / crate::walk::HERO).fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p), a.1.max(p)))
                };
                let (x, y, z) = (of(0), of(1), of(2));
                assert!(!v.is_empty() && v.len().is_multiple_of(3), "{world} {name}");
                assert!(y.0.abs() < 0.1, "{world} {name} stands at {}", y.0);
                assert!(x.1 - x.0 > 1.6 && x.1 - x.0 < 3.6 && z.1 - z.0 < 3.6 && y.1 < 4.0, "{world} {name}: {x:?} {y:?} {z:?}");
                assert!(v.iter().all(|v| v.pos.iter().chain(&v.normal).all(|q| q.is_finite())), "{world} {name}");
            }
        }
    }
}
