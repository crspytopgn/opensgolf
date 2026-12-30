//! The worlds' other buildings as models for the walk camera: snack bar, pro shop, cart garage, tennis club, hotel, marina,
//! airstrip, homes, driving range and putting green. Each world has one way of building (`Kit`): its walls, its roof, its tower and its
//! trees; the buildings are put together from those, after their overhead pictures, and a few are the world's own
//! altogether (the cheese on the Moon, the cake hotel).

use super::*;

/// How a world builds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Make {
    Chalet,
    Nile,
    Gallery,
    Scales,
    Gothic,
    Tiles,
    Straw,
    Villa,
    Pods,
    Snow,
    Tin,
    Thatch,
    Candy,
    Copper,
}

/// A world's materials.
#[derive(Clone, Copy)]
struct Kit {
    make: Make,
    look: Look,
    p: Palette,
    /// The paving round its buildings, its landing stages, its runway, its tennis court and the ground round that.
    pave: Rgb,
    deck: Rgb,
    strip: Rgb,
    court: Rgb,
    lawn: Rgb,
    /// Its shrubs: green ones are plain, the others are in flower.
    border: [Rgb; 4],
}

/// A world's kit, if its buildings are its own.
fn kit(world: &str) -> Option<Kit> {
    use Make::*;
    let l = LOOKS.iter().find(|l| l.world == world)?;
    let green = rgb(78, 128, 58);
    let of = |make, wall: Rgb, trim: Rgb, roof: Rgb, style: u8, frame: Rgb, awning: Rgb| Kit {
        make,
        look: *l,
        p: Palette { frame, awning, door: scale(trim, 0.8), ..house_palette(l, wall, trim, roof, style) },
        pave: l.pave,
        deck: rgb(150, 98, 60),
        strip: rgb(76, 76, 82),
        court: rgb(52, 140, 84),
        lawn: rgb(186, 96, 58),
        border: [green, RED, rgb(92, 140, 66), YELLOW],
    };
    let asphalt = rgb(70, 70, 76);
    Some(match world {
        "alpine" => Kit { border: [green, RED, green, rgb(80, 110, 226)], ..of(Chalet, l.wall, l.trim, l.roof, 2, WHITE, RED) },
        "ancient-egypt" => Kit {
            deck: rgb(232, 202, 146),
            strip: rgb(214, 164, 112),
            court: rgb(40, 118, 156),
            border: [green, RED, rgb(80, 110, 226), WHITE],
            ..of(Nile, rgb(244, 222, 176), rgb(196, 70, 38), rgb(202, 138, 86), 2, rgb(204, 112, 70), rgb(24, 152, 136))
        },
        "bayou" => Kit {
            pave: rgb(166, 82, 62),
            deck: rgb(152, 140, 124),
            lawn: rgb(170, 100, 78),
            border: [green, rgb(222, 66, 126), green, WHITE],
            ..of(Gallery, l.wall, rgb(48, 84, 66), l.roof, 0, WHITE, RED)
        },
        "dinosaur-island" => Kit {
            deck: rgb(206, 134, 68),
            strip: rgb(200, 150, 100),
            court: rgb(232, 126, 60),
            lawn: rgb(224, 194, 142),
            border: [rgb(104, 164, 62), rgb(48, 140, 98), rgb(104, 164, 62), rgb(226, 150, 170)],
            ..of(Scales, rgb(196, 122, 66), rgb(238, 138, 44), rgb(30, 146, 138), 2, WHITE, rgb(238, 138, 44))
        },
        "haunted" => Kit {
            deck: rgb(96, 80, 84),
            strip: rgb(68, 66, 80),
            court: rgb(92, 80, 142),
            lawn: rgb(86, 96, 82),
            border: [rgb(64, 84, 48), rgb(176, 30, 56), rgb(64, 84, 48), rgb(72, 80, 52)],
            ..of(Gothic, rgb(124, 114, 146), rgb(206, 200, 206), rgb(84, 74, 108), 0, rgb(206, 200, 206), rgb(120, 60, 160))
        },
        "japanese-garden" => Kit {
            deck: rgb(140, 92, 58),
            strip: asphalt,
            lawn: rgb(178, 66, 46),
            border: [green, rgb(232, 70, 136), green, green],
            ..of(Tiles, l.wall, rgb(70, 48, 36), scale(l.roof, 0.92), 2, rgb(70, 48, 36), RED)
        },
        "jungle-ruins" => Kit {
            deck: rgb(158, 104, 62),
            strip: rgb(186, 86, 48),
            lawn: rgb(178, 168, 134),
            border: [green, rgb(240, 130, 36), rgb(92, 156, 62), green],
            ..of(Straw, rgb(178, 168, 136), rgb(110, 76, 42), l.roof, 1, rgb(110, 76, 42), RED)
        },
        "mediterranean" => Kit {
            deck: rgb(232, 214, 176),
            court: rgb(204, 98, 58),
            lawn: rgb(240, 220, 172),
            border: [RED, rgb(222, 70, 150), rgb(140, 120, 220), green],
            ..of(Villa, rgb(244, 206, 134), rgb(44, 104, 66), l.roof, 2, WHITE, BLUE)
        },
        "moon-base" => Kit {
            pave: rgb(150, 154, 168),
            deck: rgb(206, 210, 220),
            strip: rgb(74, 78, 98),
            court: rgb(112, 60, 170),
            lawn: rgb(60, 156, 148),
            border: [rgb(60, 180, 120), PINK, rgb(60, 180, 160), rgb(150, 90, 210)],
            ..of(Pods, l.wall, l.trim, l.roof, 2, STEEL, l.trim)
        },
        "nordic" => Kit {
            deck: rgb(164, 104, 60),
            strip: rgb(190, 228, 236),
            court: rgb(40, 126, 140),
            lawn: rgb(206, 216, 232),
            border: [SNOW, SNOW, rgb(66, 110, 72), SNOW],
            ..of(Snow, rgb(178, 108, 50), rgb(84, 54, 38), scale(SNOW, 0.97), 0, WHITE, RED)
        },
        "outback" => Kit {
            deck: rgb(156, 100, 62),
            court: rgb(40, 118, 146),
            lawn: rgb(198, 88, 46),
            border: [RED, rgb(108, 124, 82), rgb(212, 176, 86), rgb(108, 124, 82)],
            ..of(Tin, rgb(244, 230, 186), rgb(36, 96, 62), rgb(188, 78, 46), 0, WHITE, YELLOW)
        },
        "safari" => Kit {
            deck: rgb(152, 96, 56),
            strip: rgb(212, 152, 108),
            court: rgb(136, 176, 54),
            lawn: rgb(158, 92, 56),
            border: [rgb(112, 128, 58), rgb(214, 182, 96), rgb(232, 112, 40), rgb(112, 128, 58)],
            ..of(Thatch, rgb(222, 170, 112), rgb(124, 72, 42), rgb(214, 172, 94), 2, rgb(124, 72, 42), rgb(214, 172, 94))
        },
        "sugar-island" => Kit {
            deck: rgb(240, 194, 104),
            strip: rgb(112, 54, 44),
            court: rgb(150, 216, 240),
            lawn: rgb(250, 156, 196),
            border: [rgb(248, 140, 190), rgb(120, 190, 250), rgb(190, 130, 240), rgb(250, 170, 210)],
            ..of(Candy, rgb(206, 130, 60), rgb(255, 246, 246), rgb(248, 140, 190), 2, WHITE, RED)
        },
        "volcanic-islands" => Kit {
            pave: rgb(112, 108, 112),
            deck: rgb(130, 96, 74),
            strip: rgb(64, 64, 72),
            court: rgb(38, 130, 130),
            lawn: rgb(118, 62, 44),
            border: [green, rgb(224, 60, 34), rgb(92, 156, 50), rgb(236, 180, 46)],
            ..of(Copper, rgb(238, 228, 202), rgb(88, 88, 98), rgb(38, 142, 124), 2, rgb(238, 228, 202), rgb(226, 60, 34))
        },
        _ => return None,
    })
}

/// Whether a world's buildings of this kind (sg_core::data::object_id) are here.
fn ours(id: &str) -> bool {
    matches!(
        id,
        "snack-bar"
            | "pro-shop"
            | "cart-garage"
            | "swim-club"
            | "resort-hotel"
            | "marina"
            | "airstrip"
            | "home-site"
            | "driving-range"
            | "putting-green"
    )
}

/// The variant of `walk_models::model` for a building of a world, if it is one of its own: `place` (0..4) varies its homes.
pub fn variant(world: &str, kind: usize, upgraded: bool, place: usize) -> Option<usize> {
    if !ours(sg_core::data::object_id(kind)) {
        return None;
    }
    kit(world)?;
    let look = LOOKS.iter().position(|l| l.world == world)?;
    Some(FIRST + look * 8 + upgraded as usize * 4 + place % 4)
}

/// Whether the building's front is to its picture's lower left (-x), not its lower right (+z).
fn to_left(k: &Kit, id: &str) -> bool {
    use Make::*;
    match id {
        "marina" | "driving-range" | "putting-green" => false,
        "airstrip" => matches!(k.make, Nile | Gallery | Snow | Tin),
        _ => matches!(k.make, Nile | Gallery | Gothic | Pods | Snow | Tin | Candy),
    }
}

fn of_variant(variant: usize) -> Option<(Kit, bool, usize)> {
    let v = variant.checked_sub(FIRST)?;
    Some((kit(LOOKS.get(v / 8)?.world)?, v / 4 % 2 == 1, v % 4))
}

/// The building of a variant, if it is a world's.
pub(in crate::walk_models) fn model(id: &str, variant: usize) -> Option<Build> {
    let (k, up, place) = of_variant(variant)?;
    let b = match id {
        "snack-bar" => snack_bar(&k, up),
        "pro-shop" => pro_shop(&k, up),
        "cart-garage" => garage(&k, up),
        "swim-club" => tennis(&k, up),
        "resort-hotel" => hotel(&k, up),
        "marina" => marina(&k, up),
        "airstrip" => airstrip(&k, up),
        "home-site" => home(&k, place),
        "driving-range" => driving_range(&k, up),
        "putting-green" => putting_green(&k, up),
        _ => return None,
    };
    let b = b.trimmed();
    Some(if to_left(&k, id) { b.to_the_left() } else { b })
}

/// What of it stops a walk: its main part's middle and half size, in metres.
pub(in crate::walk_models) fn half(id: &str, variant: usize) -> Option<(f32, f32, f32, f32)> {
    let (k, up, _) = of_variant(variant)?;
    // (the range's shop and the putting green's shelter stand on their lot's corner tile)
    let corner = |n: usize| tile(n + up as usize, 0, 0).0;
    let (cx, cz, hx, hz) = match id {
        "snack-bar" => (0.0, -2.5, 4.6, 3.8),
        "pro-shop" => (0.0, -4.5, 11.0, 7.0),
        "cart-garage" => (0.0, -7.0, 14.0, 6.0),
        "swim-club" => (0.0, -25.5, 13.0, 4.5),
        "resort-hotel" => (0.0, -22.0, 26.0, 8.5),
        "marina" => (-3.0, -13.0, 6.5, 5.0),
        "airstrip" => (0.0, -32.0, 17.0, 6.0),
        "home-site" => (0.0, -3.0, 7.0, 5.5),
        "driving-range" => (corner(5), corner(5) - 1.0, 6.0, 5.0),
        "putting-green" => (corner(3), corner(3) - 3.1, 3.5, 0.7),
        _ => return None,
    };
    Some(if to_left(&k, id) { (-cz, cx, hz, hx) } else { (cx, cz, hx, hz) })
}

const STOREY: f32 = 4.4;
const FOOT: f32 = 0.6;

impl Build {
    /// A building of the world's kind over the rectangle `r` (x0, z0, x1, z1), its door in the middle of its front. Answers
    /// the height of its eaves.
    fn lodge(&mut self, k: &Kit, r: [f32; 4], storeys: usize, door: bool) -> f32 {
        let p = &k.p;
        let [x0, z0, x1, z1] = r;
        let (w, d) = (x1 - x0, z1 - z0);
        let mid = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        let top = FOOT + STOREY * storeys as f32;
        match k.make {
            Make::Pods => {
                self.pod(k, r, storeys, door);
                return top;
            }
            Make::Thatch => {
                self.long_house(k, r, storeys, door);
                return top;
            }
            _ => {}
        }
        let c = rect(x0, z0, x1, z1);
        let lens = [w, d, w, d];
        self.cuboid([x0 - 0.4, -0.5, z0 - 0.4], [x1 + 0.4, FOOT, z1 + 0.4], if k.make == Make::Gallery { k.pave } else { p.stone });
        self.walls(&c, FOOT, top, p.wall);
        self.courses(&c, &lens, FOOT, top, p);
        match k.make {
            // plaster below, timber above
            Make::Chalet if storeys > 1 => {
                let c = rect(x0 - 0.12, z0 - 0.12, x1 + 0.12, z1 + 0.12);
                let logs = Palette { wall: rgb(150, 94, 52), style: 0, ..*p };
                self.walls(&c, FOOT + STOREY, top, logs.wall);
                self.courses(&c, &lens, FOOT + STOREY, top, &logs);
            }
            Make::Chalet | Make::Straw => {}
            // logs between posts
            Make::Snow | Make::Scales => {
                for &(x, z) in &c {
                    self.drum((x, z), FOOT, 0.5, top, 0.46, scale(p.wall, 0.8));
                }
            }
            Make::Copper => {
                for side in 0..4 {
                    self.panel(&c, side, 0.5, lens[side] + 0.3, FOOT, FOOT + 1.4, 0.14, p.trim);
                }
            }
            Make::Candy => {
                for &(x, z) in &c {
                    self.cane((x, z), FOOT, top, 0.4);
                }
            }
            Make::Nile => {
                for (side, len) in lens.into_iter().enumerate() {
                    self.panel(&c, side, 0.5, len, FOOT, FOOT + 0.5, 0.06, p.trim);
                    self.panel(&c, side, 0.5, len, top - 0.9, top - 0.5, 0.06, p.trim);
                }
            }
            Make::Villa => {}
            _ => {
                for &(x, z) in &c {
                    self.cuboid([x - 0.22, FOOT, z - 0.22], [x + 0.22, top, z + 0.22], p.frame);
                }
            }
        }
        for (side, &len) in lens.iter().enumerate() {
            let n = ((len / 4.0).round() as usize).max(1);
            for s in 0..storeys {
                let y = FOOT + STOREY * s as f32;
                for i in 0..n {
                    let along = (i as f32 + 0.5) / n as f32;
                    if door && side == 2 && s == 0 && (along - 0.5).abs() * len < 2.4 {
                        continue;
                    }
                    self.pane(k, &c, side, along, len, y);
                }
            }
        }
        if door {
            // (in front of the band of basalt, where there is one)
            let o = if k.make == Make::Copper { 0.1 } else { 0.0 };
            let front = rect(x0 - o, z0 - o, x1 + o, z1 + o);
            self.doors(&front, 2, FOOT, 2.2, 2.9, p.frame, p.door);
            self.stairs(mid.0, z1 + 0.4, 3.2, FOOT, if k.make == Make::Gallery { k.pave } else { p.stone });
        }
        self.top(k, r, top);
        top
    }

    /// A window as the world has them, on a storey whose floor is at `y`.
    #[allow(clippy::too_many_arguments)]
    fn pane(&mut self, k: &Kit, c: &[(f32, f32)], side: usize, along: f32, len: f32, y: f32) {
        let p = &k.p;
        match k.make {
            Make::Tiles => {
                let w = (len * 0.9).min(3.4);
                self.glass_panel(c, side, along, w, y + 0.8, y + 3.4, 0.06, rgb(250, 240, 210));
                for q in [-0.5, -0.17, 0.17, 0.5] {
                    self.panel(c, side, along + q * w / len, 0.1, y + 0.4, y + 3.6, 0.09, p.frame);
                }
                for h in [0.7, 1.7, 2.6, 3.4] {
                    self.panel(c, side, along, w, y + h, y + h + 0.1, 0.09, p.frame);
                }
            }
            Make::Gothic => {
                let lit = hash(along * 7.0 + side as f32, y) > 0.3;
                self.window(c, side, along, 1.4, y + 1.1, y + 3.4, &Palette { glass: if lit { LAMP } else { rgb(52, 58, 84) }, ..*p });
            }
            Make::Candy => {
                let glass = [LAMP, rgb(120, 200, 250), rgb(120, 228, 190), rgb(248, 150, 210)][((along * 11.0 + y) as usize + side) % 4];
                self.window(c, side, along, 1.5, y + 1.0, y + 3.2, &Palette { glass, ..*p });
            }
            _ => {
                self.window(c, side, along, 1.3, y + 1.1, y + 3.0, p);
                if matches!(k.make, Make::Villa | Make::Gallery | Make::Chalet) {
                    let col = if k.make == Make::Chalet { RED } else { p.trim };
                    for q in [-1.0, 1.0] {
                        self.panel(c, side, along + q * 1.15 / len, 0.65, y + 1.0, y + 3.1, 0.1, col);
                    }
                }
            }
        }
    }

    /// The world's roof over a rectangle, its eaves at `y`. Answers the height of its ridge.
    fn top(&mut self, k: &Kit, r: [f32; 4], y: f32) -> f32 {
        let p = &k.p;
        let [x0, z0, x1, z1] = r;
        let (w, d) = (x1 - x0, z1 - z0);
        let short = w.min(d);
        let at = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        // the ends of a gabled roof's ridge, and its boards
        let ends = |b: &mut Build, o: f32, h: f32, col: Rgb| -> [V; 2] {
            let along_x = w >= d;
            let e = if along_x { w * 0.5 + o } else { d * 0.5 + o };
            let half = short * 0.5 + o;
            [-1.0, 1.0].map(|s| {
                let q = |a: f32, u: f32| if along_x { [at.0 + s * e, y + u, at.1 + a] } else { [at.0 + a, y + u, at.1 + s * e] };
                for a in [-1.0, 1.0] {
                    beam(&mut b.v, q(a * half, -0.1), q(0.0, h - 0.1), 0.25, 0.55, UP, col);
                }
                q(0.0, h)
            })
        };
        match k.make {
            Make::Chalet => {
                let h = short * 0.42;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.7, Roof::Gable, &Palette { wall: rgb(150, 94, 52), ..*p });
                let e = ends(self, 1.7, h, rgb(204, 140, 78));
                for i in 0..5 {
                    let t = (i as f32 + 0.5) / 5.0;
                    let m = [e[0][0] + (e[1][0] - e[0][0]) * t, y + h * 0.5 + 0.12, e[0][2] + (e[1][2] - e[0][2]) * t];
                    for s in [-1.0, 1.0] {
                        let o = s * (short * 0.25 + 0.85);
                        let q = if w >= d { [m[0], m[1], m[2] + o] } else { [m[0] + o, m[1], m[2]] };
                        self.bud(q, 0.3, scale(STONE, 1.2));
                    }
                }
                y + h
            }
            Make::Nile => {
                self.cuboid([x0 - 0.5, y, z0 - 0.5], [x1 + 0.5, y + 0.7, z1 + 0.5], scale(p.wall, 1.04));
                self.pad(x0 - 0.1, z0 - 0.1, x1 + 0.1, z1 + 0.1, y + 0.73, p.roof);
                y + 0.7
            }
            Make::Gallery => {
                let h = short * 0.46;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.3, Roof::Hip, p);
                y + h
            }
            Make::Scales => {
                let h = short * 0.55;
                self.scales(at, y - 0.6, (w * 0.5 + 2.2, d * 0.5 + 2.2), h + 0.6, p.roof, p.trim);
                y + h
            }
            Make::Gothic => {
                let h = short * 0.72;
                self.rect_roof(x0, z0, x1, z1, y, h, 0.8, Roof::Gable, p);
                for q in ends(self, 0.8, h, p.frame) {
                    self.spun(q, &[(0.0, 0.14), (1.6, 0.0)], 5, BLACK);
                }
                y + h
            }
            Make::Tiles => {
                let h = short * 0.3;
                let o = 2.3;
                tiled_rect(self, at, y, (w * 0.5 + o, d * 0.5 + o), (w * 0.5 - short * 0.22, d * 0.5 - short * 0.22), h, p.roof);
                let (gx, gz) = (w * 0.5 - short * 0.2, d * 0.5 - short * 0.2);
                let g = short * 0.2;
                let gable = Palette { wall: p.frame, ..*p };
                self.rect_roof(at.0 - gx, at.1 - gz, at.0 + gx, at.1 + gz, y + h - 0.2, g, 0.4, Roof::Gable, &gable);
                for s in [-1.0, 1.0] {
                    let q = if w >= d { [at.0 + s * (gx + 0.5), y + h + g, at.1] } else { [at.0, y + h + g, at.1 + s * (gz + 0.5)] };
                    self.ball(q, 0.4, GOLD);
                }
                y + h + g
            }
            Make::Straw => {
                let h = short * 0.5;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.6, Roof::Hip, p);
                let half = (w - d).abs() * 0.5;
                let q = |s: f32| if w >= d { [at.0 + s * half, y + h, at.1] } else { [at.0, y + h, at.1 + s * half] };
                if half > 0.5 {
                    rod(&mut self.v, q(-1.0), q(1.02), 0.45, 0.45, 8, scale(p.roof, 0.7));
                }
                self.ball(q(1.0), 0.6, scale(p.roof, 0.8));
                y + h
            }
            Make::Villa => {
                let h = short * 0.32;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.2, Roof::Hip, p);
                y + h
            }
            Make::Snow => {
                let h = short * 0.66;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.3, Roof::Gable, p);
                ends(self, 1.3, h, p.trim);
                // the snow over its eaves
                let n = (w.max(d) / 1.6) as usize;
                for i in 0..n {
                    let t = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    for s in [-1.0, 1.0] {
                        let (a, o) = (t * (w.max(d) * 0.5 + 0.8), s * (short * 0.5 + 1.2));
                        let q = if w >= d { (at.0 + a, at.1 + o) } else { (at.0 + o, at.1 + a) };
                        self.egg([q.0, y - 0.1, q.1], [1.0, 0.3 + 0.35 * hash(q.0, q.1), 0.6], SNOW);
                    }
                }
                y + h
            }
            Make::Tin => {
                let h = short * 0.4;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.8, Roof::Hip, p);
                y + h
            }
            Make::Candy => {
                let h = short * 0.72;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.0, Roof::Gable, p);
                let e = ends(self, 1.0, h, WHITE);
                let n = (w.max(d) / 1.5) as usize;
                for i in 0..=n {
                    let t = i as f32 / n as f32;
                    let q = [e[0][0] + (e[1][0] - e[0][0]) * t, y + h + 0.3, e[0][2] + (e[1][2] - e[0][2]) * t];
                    self.ball(q, 0.42, SWEETS[i % SWEETS.len()]);
                }
                y + h
            }
            Make::Copper => {
                let h = short * 0.72;
                self.rect_roof(x0, z0, x1, z1, y, h, 1.5, Roof::Gable, p);
                ends(self, 1.5, h, rgb(186, 98, 48));
                y + h
            }
            Make::Pods | Make::Thatch => y,
        }
    }

    /// A scaly mound of a roof with plates along its back.
    fn scales(&mut self, at: (f32, f32), y: f32, (rx, rz): (f32, f32), h: f32, skin: Rgb, plate: Rgb) {
        self.shell([at.0, y, at.1], [rx, h, rz], |i, j| {
            let q = hash((i * 7 + j % 2) as f32, j as f32 * 3.1);
            if q > 0.82 {
                rgb(74, 186, 154)
            } else {
                scale(skin, 0.86 + 0.24 * q)
            }
        });
        let along_x = rx >= rz;
        let e = rx.max(rz);
        let n = ((e * 2.0 / 2.6) as usize).max(4);
        for i in 0..n {
            let t = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * 0.86;
            let s = e.min(9.0) * 0.17 * (1.0 - 0.55 * t.abs());
            let y = y + h * (1.0 - t * t).sqrt() - 0.4 * s;
            let o = if i % 2 == 0 { 0.5 } else { -0.5 };
            let q = |a: f32, u: f32, side: f32| {
                let (a, o) = (t * e + a, o + side);
                if along_x {
                    [at.0 + a, y + u, at.1 + o]
                } else {
                    [at.0 + o, y + u, at.1 + a]
                }
            };
            for side in [-0.12, 0.12] {
                let f = [(-0.6, 0.0), (0.6, 0.0), (1.1, 1.7), (0.0, 2.8), (-1.1, 1.7)].map(|(a, u)| q(a * s, u * s, side));
                self.poly(&f, q(0.0, 0.0, -side * 40.0), if side > 0.0 { plate } else { scale(plate, 0.85) });
            }
        }
    }

    /// A post of red and white rounds.
    fn cane(&mut self, at: (f32, f32), y0: f32, y1: f32, r: f32) {
        let n = ((y1 - y0) / 0.9).ceil() as usize;
        for i in 0..n {
            let q = |i: usize| y0 + (y1 - y0) * i as f32 / n as f32;
            self.drum(at, q(i), r, q(i + 1), r, if i % 2 == 0 { RED } else { WHITE });
        }
    }

    /// Icing piped in a swirl from half width `r` at `y`, a cherry on top. Answers the cherry's height.
    fn swirl(&mut self, at: (f32, f32), y: f32, r: f32, cols: [Rgb; 2]) -> f32 {
        let n = 6;
        let step = r * 0.26;
        for i in 0..n {
            let q = r * (1.0 - i as f32 / (n as f32 + 0.4));
            let a = i as f32 * 1.3;
            self.egg([at.0 + a.cos() * r * 0.05, y + step * i as f32, at.1 + a.sin() * r * 0.05], [q, step * 0.8, q], cols[i % 2]);
        }
        let top = y + step * n as f32 + r * 0.05;
        self.ball([at.0, top, at.1], r * 0.18, RED);
        top
    }

    /// An arched shed along z over `x` - r .. `x` + r, from `z0` to `z1`, its foot at `y`: rows of panels in the colours of
    /// `col` (which gets the panel's place along it), ribs of `rim` at its ends, and a dark way in at its front.
    #[allow(clippy::too_many_arguments)]
    fn barrel(&mut self, x: f32, z0: f32, z1: f32, y: f32, r: f32, rim: Rgb, end: Rgb, col: impl Fn(usize) -> Rgb) {
        let n = 12;
        let q = |i: usize, r: f32| {
            let (s, c) = (PI * i as f32 / n as f32).sin_cos();
            (x + c * r, y + s * r)
        };
        let m = ((z1 - z0) / 2.0).ceil() as usize;
        for j in 0..m {
            let (a, b) = (z0 + (z1 - z0) * j as f32 / m as f32, z0 + (z1 - z0) * (j + 1) as f32 / m as f32);
            for i in 0..n {
                let ((px, py), (qx, qy)) = (q(i, r), q(i + 1, r));
                let shade = if (i + j) % 2 == 0 { 1.0 } else { 0.95 };
                self.poly(&[[px, py, a], [qx, qy, a], [qx, qy, b], [px, py, b]], [x, y, (a + b) * 0.5], scale(col(j), shade));
            }
        }
        for (z, out) in [(z0, -1.0), (z1 - 0.3, 1.0)] {
            let f: Vec<V> = (0..=n).map(|i| q(i, r)).map(|(px, py)| [px, py, z]).collect();
            self.poly(&f, [x, y, z - out * 9.0], end);
            for i in 0..n {
                let ((px, py), (qx, qy)) = (q(i, r + 0.05), q(i + 1, r + 0.05));
                beam(&mut self.v, [px, py, z], [qx, qy, z], 0.45, 0.8, Z, rim);
            }
        }
    }

    /// A Moon building over a rectangle: a plated dome where it is near square, or an arched hall.
    fn pod(&mut self, k: &Kit, r: [f32; 4], storeys: usize, door: bool) {
        let [x0, z0, x1, z1] = r;
        let (w, d) = (x1 - x0, z1 - z0);
        let at = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        let l = &k.look;
        let lift = STOREY * (storeys as f32 - 1.0) + 2.6;
        if w.max(d) < 1.5 * w.min(d) {
            self.plated_dome(l, at, w.min(d) * 0.5, lift, l.trim);
        } else {
            let mut s = Build::default();
            let (half, r) = (w.max(d) * 0.5, w.min(d) * 0.5);
            for z in [-half, half] {
                s.cuboid([-r, 0.0, z.min(z * 0.99)], [r, lift, z.max(z * 0.99)], l.wall);
            }
            s.walls(&rect(-r, -half, r, half), 0.0, lift, l.wall);
            s.barrel(0.0, -half, half, lift, r, l.trim, l.wall, |j| if j % 3 == 1 { rgb(186, 192, 206) } else { l.wall });
            for j in 0..(half / 2.2) as usize * 2 {
                let z = -half + 2.0 + j as f32 * 2.2;
                for q in [-1.0, 1.0] {
                    for y in 0..storeys {
                        let y = 1.6 + STOREY * y as f32;
                        s.glass = true;
                        lathe(&mut s.v, [q * (r + 0.02), y, z], [q, 0.0, 0.0], &[(0.12, 0.75), (0.13, 0.0)], 14, |_, _| [0.99, 0.86, 0.42]);
                        s.glass = false;
                        lathe(&mut s.v, [q * r, y, z], [q, 0.0, 0.0], &[(0.0, 0.95), (0.1, 0.95), (0.1, 0.7)], 14, |_, _| STEEL);
                    }
                }
            }
            self.join(s, at, if w >= d { FRAC_PI_2 } else { 0.0 }, 1.0);
        }
        if door {
            // an airlock
            let z = if w.max(d) < 1.5 * w.min(d) { at.1 + w.min(d) * 0.5 } else { z1 };
            self.cuboid([at.0 - 1.9, 0.0, z - 1.6], [at.0 + 1.9, 3.8, z + 0.7], l.wall);
            self.cuboid([at.0 - 2.1, 0.0, z + 0.5], [at.0 + 2.1, 4.1, z + 0.8], l.trim);
            self.glass = true;
            self.cuboid([at.0 - 1.4, 0.0, z + 0.8], [at.0 + 1.4, 3.3, z + 0.9], [0.56, 0.84, 0.98]);
            self.glass = false;
            self.cuboid([at.0 - 0.06, 0.0, z + 0.85], [at.0 + 0.06, 3.3, z + 0.95], STEEL);
        }
    }

    /// A long house with rounded ends under thatch.
    fn long_house(&mut self, k: &Kit, r: [f32; 4], storeys: usize, door: bool) {
        let p = &k.p;
        let mut s = Build::default();
        let (w, d) = (r[2] - r[0], r[3] - r[1]);
        let (rx, rz) = (w.max(d) * 0.5, w.min(d) * 0.5);
        let top = FOOT + STOREY * storeys as f32;
        let n = 20;
        let oval: Vec<(f32, f32)> =
            ring(0.0, 0.0, 1.0, n, PI / n as f32).into_iter().map(|(x, z)| (x.signum() * (rx - rz) + x * rz, z * rz)).collect();
        s.walls(&oval, 0.0, top, p.wall);
        for i in 0..n {
            let (a, c) = (oval[i], oval[(i + 1) % n]);
            rod(&mut s.v, [a.0, 0.0, a.1], [a.0, top, a.1], 0.2, 0.18, 6, p.trim);
            let len = ((a.0 - c.0).powi(2) + (a.1 - c.1).powi(2)).sqrt();
            let m = (len / 3.4).round().max(1.0) as usize;
            if m == 1 && i % 2 == 0 {
                continue;
            }
            for q in 0..m {
                for y in 0..storeys {
                    let y = FOOT + STOREY * y as f32;
                    s.window(&oval, i, (q as f32 + 0.5) / m as f32, 1.2, y + 1.1, y + 3.0, p);
                }
            }
        }
        s.long_thatch((0.0, 0.0), top, (rx + 2.2, rz + 2.2), (rx - rz) + rz * 0.35, rz * 1.15, p.roof);
        let at = ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
        self.join(s, at, if w >= d { 0.0 } else { FRAC_PI_2 }, 1.0);
        if door {
            self.cuboid([at.0 - 1.5, 0.0, r[3] - 0.6], [at.0 + 1.5, 3.5, r[3] + 0.12], p.trim);
            self.cuboid([at.0 - 1.1, 0.0, r[3] - 0.6], [at.0 + 1.1, 3.1, r[3] + 0.18], rgb(74, 46, 32));
        }
    }

    /// The world's tower, `r` in half width and its eaves about `h` up.
    fn turret(&mut self, k: &Kit, at: (f32, f32), r: f32, h: f32) {
        let p = &k.p;
        let sq = |r: f32| [at.0 - r, at.1 - r, at.0 + r, at.1 + r];
        let round = |b: &mut Build, r: f32, from: f32, n: usize, glass: Rgb| {
            for i in 0..n {
                let (s, c) = (TAU * (i as f32 + 0.5) / n as f32).sin_cos();
                let mut y = from;
                while y < h - 1.0 {
                    block(&mut b.v, [at.0 + c * r, y, at.1 + s * r], [0.06, 1.0, 0.65], [c, 0.0, s], UP, p.frame);
                    b.glass = true;
                    b.glass_block([at.0 + c * r, y, at.1 + s * r], [0.12, 0.8, 0.45], [c, 0.0, s], UP, glass);
                    b.glass = false;
                    y += STOREY;
                }
            }
        };
        match k.make {
            Make::Chalet => {
                self.drum(at, 0.0, r, h, r, p.wall);
                round(self, r, 3.0, 6, p.glass);
                self.drum(at, h, r + 0.5, h + 0.5, r + 0.5, p.trim);
                // an onion of green copper
                let g = rgb(82, 160, 122);
                let onion =
                    [(0.0, 1.15), (0.5, 0.85), (1.0, 1.0), (1.6, 0.8), (2.1, 0.3), (2.6, 0.2), (3.2, 0.0)].map(|(y, q)| (y * r, q * r));
                self.spun([at.0, h + 0.5, at.1], &onion, 18, g);
                self.ball([at.0, h + 0.6 + 3.2 * r, at.1], 0.3, GOLD);
            }
            Make::Nile => {
                self.leaning(at.0 - r, at.1 - r, at.0 + r, at.1 + r, 0.0, h, r * 0.2, scale(p.roof, 0.96));
                let q = r * 0.8;
                self.cuboid([at.0 - q - 0.3, h, at.1 - q - 0.3], [at.0 + q + 0.3, h + 0.6, at.1 + q + 0.3], p.trim);
                self.glass = true;
                self.cuboid([at.0 - q * 0.8, h + 0.6, at.1 - q * 0.8], [at.0 + q * 0.8, h + 2.6, at.1 + q * 0.8], p.glass);
                self.glass = false;
                self.cuboid([at.0 - q - 0.3, h + 2.6, at.1 - q - 0.3], [at.0 + q + 0.3, h + 3.2, at.1 + q + 0.3], p.wall);
                self.step(at, h + 3.2, q, h + 3.2 + q * 1.1, 0.05, GOLD);
            }
            Make::Gallery => {
                // a lighthouse, white and dark by turns
                for i in 0..5 {
                    let q = |i: usize| (h * i as f32 / 5.0, r * (1.0 - 0.06 * i as f32));
                    let ((y0, r0), (y1, r1)) = (q(i), q(i + 1));
                    self.drum(at, y0, r0, y1, r1, if i % 2 == 0 { WHITE } else { rgb(44, 66, 62) });
                }
                self.drum(at, h, r * 1.05, h + 0.4, r * 1.05, WHITE);
                self.railing(&ring(at.0, at.1, r, 8, 0.0), h + 0.4, 3.0, None, WHITE);
                self.glass = true;
                self.drum(at, h + 0.4, r * 0.6, h + 2.6, r * 0.6, LAMP);
                self.glass = false;
                self.dome(at, h + 2.6, r * 0.8, r * 0.7, p.roof);
            }
            Make::Scales => {
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    rod(
                        &mut self.v,
                        [at.0 + sx * r, 0.0, at.1 + sz * r],
                        [at.0 + sx * r * 0.75, h, at.1 + sz * r * 0.75],
                        0.3,
                        0.26,
                        7,
                        p.wall,
                    );
                    let q = |y: f32, sx: f32| [at.0 + sx * r * (1.0 - 0.25 * y / h), y, at.1 + sz * r * (1.0 - 0.25 * y / h)];
                    rod(&mut self.v, q(0.5, sx), q(h * 0.5, -sx), 0.15, 0.15, 5, p.wall);
                    rod(&mut self.v, q(h * 0.5, sx), q(h, -sx), 0.15, 0.15, 5, p.wall);
                }
                self.cuboid([at.0 - r, h, at.1 - r], [at.0 + r, h + 0.4, at.1 + r], p.trim);
                self.railing(&rect(at.0 - r, at.1 - r, at.0 + r, at.1 + r), h + 0.4, 2.0, None, p.wall);
                self.eggshell((at.0, h + 0.4, at.1), r * 0.8, p);
            }
            Make::Gothic => {
                let c = ring(at.0, at.1, r, 8, OCT);
                self.walls(&c, 0.0, h, p.wall);
                for i in 0..8 {
                    let mut y = FOOT;
                    while y < h - 3.0 {
                        let glass = if hash(i as f32, y) > 0.3 { LAMP } else { rgb(52, 58, 84) };
                        self.window(&c, i, 0.5, r * 0.36, y + 1.0, y + 3.4, &Palette { glass, ..*p });
                        self.panel(&c, i, 0.5, r * 0.76, y + STOREY - 0.4, y + STOREY, 0.1, p.frame);
                        y += STOREY;
                    }
                }
                self.roof(&ring(at.0, at.1, r + 1.2, 8, OCT), h, h + r * 0.6, 0.62, p.roof);
                self.roof(&ring(at.0, at.1, (r + 1.2) * 0.62, 8, OCT), h + r * 0.6, h + r * 2.4, 0.0, scale(p.roof, 1.08));
                rod(&mut self.v, [at.0, h + r * 2.3, at.1], [at.0, h + r * 2.4 + 1.6, at.1], 0.1, 0.06, 5, BLACK);
                self.ball([at.0, h + r * 2.5, at.1], 0.3, GOLD);
            }
            Make::Tiles => {
                let n = (h / 4.4).round().max(2.0) as usize;
                let mut y = 0.0;
                for i in 0..n {
                    let q = r * (0.86 - 0.12 * i as f32);
                    let c = rect(at.0 - q, at.1 - q, at.0 + q, at.1 + q);
                    self.walls(&c, y, y + 2.9, p.wall);
                    for side in 0..4 {
                        self.glass_panel(&c, side, 0.5, q * 1.2, y + 0.6, y + 2.3, 0.06, rgb(250, 240, 210));
                        for a in [0.0, 0.2, 0.5, 0.8] {
                            self.panel(&c, side, a, 0.22, y, y + 2.9, 0.1, if i % 2 == 0 { p.awning } else { p.frame });
                        }
                    }
                    let last = i + 1 == n;
                    let rise = if last { 3.2 } else { 1.5 };
                    tiled_roof(self, at, y + 2.9, q + 1.7, if last { 0.15 } else { q * 0.8 }, rise, p.roof);
                    y += 2.9 + rise;
                }
                rod(&mut self.v, [at.0, y - 0.2, at.1], [at.0, y + 2.2, at.1], 0.14, 0.05, 6, GOLD);
            }
            Make::Straw => {
                // a shrine under a beehive of stone
                let stone = rgb(168, 158, 126);
                let low = h * 0.45;
                self.leaning(at.0 - r, at.1 - r, at.0 + r, at.1 + r, 0.0, low, 0.2, stone);
                let c = rect(at.0 - r, at.1 - r, at.0 + r, at.1 + r);
                for side in 0..4 {
                    self.panel(&c, side, 0.5, r * 0.6, 0.6, low * 0.7, 0.1, BLACK);
                    self.panel(&c, side, 0.5, r * 1.9, low - 0.9, low - 0.3, 0.05, p.awning);
                }
                self.cuboid([at.0 - r - 0.4, low, at.1 - r - 0.4], [at.0 + r + 0.4, low + 0.6, at.1 + r + 0.4], scale(stone, 0.9));
                let step = (h * 1.15 - low) / 6.0;
                for i in 0..6 {
                    let q = r * 0.8 * (1.0 - (i as f32 / 7.2).powf(1.7));
                    let y = low + 0.6 + step * i as f32;
                    self.drum(at, y, q, y + step * 0.75, q * 0.94, scale(stone, 1.05));
                    self.drum(at, y + step * 0.75, q * 1.12, y + step, q * 1.08, scale(stone, 0.8));
                }
                self.spun([at.0, low + 0.6 + step * 6.0, at.1], &[(0.0, r * 0.2), (0.5, r * 0.26), (r * 0.6, 0.0)], 8, GOLD);
            }
            Make::Villa => {
                let storeys = (h / STOREY).floor().max(1.0);
                self.rooms(sq(r), 0.0, storeys as usize, STOREY, 3.6, p);
                let y = storeys * STOREY;
                self.cuboid([at.0 - r - 0.3, y, at.1 - r - 0.3], [at.0 + r + 0.3, y + 0.5, at.1 + r + 0.3], WHITE);
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
                    let (x, z) = (at.0 + sx * (r - 0.4), at.1 + sz * (r - 0.4));
                    self.cuboid([x - 0.32, y + 0.5, z - 0.32], [x + 0.32, y + 2.8, z + 0.32], p.wall);
                }
                let s = sq(r);
                self.rect_roof(s[0], s[1], s[2], s[3], y + 2.8, r * 0.8, 0.9, Roof::Hip, p);
            }
            Make::Pods => {
                let l = &k.look;
                self.drum(at, 0.0, r * 0.8, h, r * 0.7, l.wall);
                for y in [h * 0.3, h * 0.75] {
                    self.drum(at, y, r * 0.84, y + 0.5, r * 0.84, l.trim);
                }
                round(self, r * 0.76, 2.2, 5, [0.99, 0.86, 0.42]);
                self.spun([at.0, h - 1.0, at.1], &[(0.0, r * 0.7), (1.2, r * 1.5)], 24, l.wall);
                self.glass = true;
                self.spun([at.0, h + 0.2, at.1], &[(0.0, r * 1.5), (1.6, r * 1.7)], 24, [0.99, 0.86, 0.42]);
                self.glass = false;
                self.spun([at.0, h + 1.8, at.1], &[(0.0, r * 1.75), (0.8, r * 1.6), (1.9, r * 0.9), (2.4, 0.0)], 24, l.wall);
                rod(&mut self.v, [at.0, h + 4.0, at.1], [at.0, h + 6.4, at.1], 0.1, 0.06, 5, STEEL);
                self.ball([at.0, h + 6.5, at.1], 0.3, RED);
            }
            Make::Snow | Make::Tin | Make::Thatch => {
                // a lookout on legs
                let wood = if k.make == Make::Thatch { p.trim } else { WHITE };
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let q = |y: f32, sx: f32, sz: f32| [at.0 + sx * r * (1.0 - 0.25 * y / h), y, at.1 + sz * r * (1.0 - 0.25 * y / h)];
                    rod(&mut self.v, q(0.0, sx, sz), q(h, sx, sz), 0.26, 0.22, 6, wood);
                    for i in 0..2 {
                        let (a, c) = (h * i as f32 * 0.5, h * (i + 1) as f32 * 0.5);
                        rod(&mut self.v, q(a, sx, sz), q(c, -sx, sz), 0.12, 0.12, 5, wood);
                        rod(&mut self.v, q(a, sx, sz), q(c, sx, -sz), 0.12, 0.12, 5, wood);
                    }
                }
                self.cuboid([at.0 - r, h, at.1 - r], [at.0 + r, h + 0.4, at.1 + r], p.trim);
                self.railing(&rect(at.0 - r, at.1 - r, at.0 + r, at.1 + r), h + 0.4, 2.0, None, wood);
                let q = sq(r * 0.7);
                if k.make == Make::Thatch {
                    self.thatch(at, h + 3.6, r * 1.45, r * 1.2, p.roof);
                    self.cuboid([q[0], h + 0.4, q[1]], [q[2], h + 1.6, q[3]], p.wall);
                } else {
                    self.rooms(q, h + 0.4, 1, 3.2, 2.0, p);
                    self.rect_roof(q[0], q[1], q[2], q[3], h + 3.6, r * 0.8, 1.0, Roof::Hip, p);
                }
            }
            Make::Candy => {
                let cream = rgb(244, 206, 134);
                self.drum(at, 0.0, r, h, r, cream);
                for i in 0..6 {
                    let (s, c) = (TAU * (i as f32 + 0.5) / 6.0).sin_cos();
                    let mut y = 2.8;
                    while y < h - 1.0 {
                        let q = [at.0 + c * r, y, at.1 + s * r];
                        block(&mut self.v, q, [0.08, 1.1, 0.75], [c, 0.0, s], UP, WHITE);
                        self.glass = true;
                        let glass = [LAMP, rgb(120, 200, 250), rgb(120, 228, 190), rgb(248, 150, 210)][(i + y as usize) % 4];
                        self.glass_block(q, [0.14, 0.85, 0.5], [c, 0.0, s], UP, glass);
                        self.glass = false;
                        y += STOREY;
                    }
                }
                self.drum(at, h - 0.3, r + 0.5, h + 0.5, r + 0.6, WHITE);
                self.swirl(at, h + 0.9, r + 0.3, [rgb(150, 232, 204), rgb(176, 240, 216)]);
            }
            Make::Copper => {
                let n = ((TAU * r) / 1.3).round() as usize;
                self.drum(at, 0.0, r, h, r, p.trim);
                for (i, (x, z)) in ring(at.0, at.1, r, n, 0.0).into_iter().enumerate() {
                    self.prism(&ring(x, z, 0.7, 6, 0.0), 0.0, h - 0.4 * hash(x, z), scale(p.trim, 0.86 + 0.07 * (i % 5) as f32));
                }
                self.drum(at, h - 0.2, r + 0.5, h + 2.6, r + 0.4, p.wall);
                for i in 0..10 {
                    let (s, c) = (TAU * i as f32 / 10.0).sin_cos();
                    self.glass = true;
                    self.glass_block([at.0 + c * (r + 0.45), h + 1.2, at.1 + s * (r + 0.45)], [0.1, 0.8, 0.5], [c, 0.0, s], UP, p.glass);
                    self.glass = false;
                }
                self.cone(at, h + 2.5, r + 1.7, r * 1.1, p.roof);
            }
        }
    }

    /// A round copper roof that sweeps up to a gold point.
    fn cone(&mut self, at: (f32, f32), y: f32, r: f32, h: f32, col: Rgb) {
        let c = [(0.0, 1.0), (0.2, 0.75), (0.45, 0.48), (0.78, 0.18), (1.0, 0.0)].map(|(u, q)| (u * h, q * r));
        lathe(&mut self.v, [at.0, y, at.1], UP, &c, 20, |i, _| {
            scale(col, if ((i * 20.0) as usize).is_multiple_of(2) { 1.0 } else { 0.86 })
        });
        self.cap(&ring(at.0, at.1, r, 20, 0.0), y, false, scale(col, 0.5));
        self.spun([at.0, y + h - 0.2, at.1], &[(0.0, 0.3), (0.4, 0.36), (1.6, 0.0)], 7, GOLD);
    }

    /// A great speckled egg with a door in it.
    fn eggshell(&mut self, (x, y, z): (f32, f32, f32), r: f32, p: &Palette) {
        self.egg([x, y + r, z], [r, r * 1.3, r], rgb(246, 238, 218));
        for i in 0..8 {
            let a = i as f32 * 2.1;
            let u = r * (0.9 + 0.14 * i as f32);
            let q = r * (1.0 - ((u - r) / (r * 1.3)).powi(2)).max(0.0).sqrt() * 0.96;
            self.egg([x + a.cos() * q, y + u, z + a.sin() * q], [r * 0.13; 3], p.trim);
        }
        self.egg([x, y + 1.0, z + r * 0.82], [r * 0.36, r * 0.6, r * 0.24], rgb(66, 48, 38));
    }

    /// The world's tree.
    fn plant(&mut self, k: &Kit, x: f32, z: f32, h: f32) {
        let p = &k.p;
        match k.make {
            Make::Chalet => fir(self, x, z, h, false),
            Make::Snow => fir(self, x, z, h, true),
            Make::Nile | Make::Scales => self.palm(x, z, h * 0.9, &planting(&k.look)),
            Make::Straw if hash(x, z) > 0.5 => self.palm(x, z, h * 0.9, &planting(&k.look)),
            Make::Straw => self.spreading(x, z, h, rgb(104, 82, 56), rgb(54, 100, 46), None),
            Make::Gallery => {
                self.spreading(x, z, h, rgb(98, 80, 66), rgb(62, 92, 52), None);
                for i in 0..8 {
                    let a = TAU * i as f32 / 8.0;
                    let (x, z) = (x + a.cos() * h * 0.3, z + a.sin() * h * 0.3);
                    self.spun([x, h * 0.46, z], &[(0.0, 0.0), (h * 0.18, h * 0.024)], 5, rgb(150, 160, 132));
                }
            }
            Make::Gothic => {
                let bark = rgb(58, 48, 56);
                self.chain(
                    &[([x, 0.0, z], 0.5), ([x + 0.5, h * 0.35, z], 0.38), ([x - 0.3, h * 0.65, z], 0.24), ([x + 0.6, h, z], 0.08)],
                    bark,
                );
                for i in 0..5 {
                    let (s, c) = (i as f32 * 1.4).sin_cos();
                    let y = h * (0.4 + 0.1 * i as f32);
                    self.chain(
                        &[([x, y, z], 0.18), ([x + c * 1.4, y + 0.8, z + s * 1.4], 0.1), ([x + c * 2.0, y + 2.0, z + s * 2.0], 0.03)],
                        bark,
                    );
                }
            }
            Make::Tiles => self.tree(x, z, h, &Palette { leaf: rgb(248, 172, 200), ..*p }),
            Make::Villa => self.cypress(x, z, h, &planting(&k.look)),
            Make::Pods => {
                for (dx, dz, r) in [(0.0, 0.0, 1.3), (1.4, 0.5, 0.9), (-0.8, 1.2, 0.8)] {
                    self.shrub(x + dx, z + dz, r, &Palette { leaf: k.border[(hash(x + dx, z) * 3.99) as usize], ..*p }, false);
                }
            }
            Make::Tin => self.spreading(x, z, h, rgb(232, 226, 214), rgb(116, 130, 88), None),
            Make::Thatch => self.acacia(x, z, h * 0.95),
            Make::Candy => {
                let col = SWEETS[(hash(x, z) * 4.99) as usize];
                rod(&mut self.v, [x, 0.0, z], [x, h * 0.6, z], 0.2, 0.2, 6, WHITE);
                let r = h * 0.22;
                lathe(
                    &mut self.v,
                    [x, h * 0.6 + r * 0.8, z - 0.3],
                    Z,
                    &[(0.0, 0.0), (0.0, r * 0.9), (0.3, r), (0.6, r * 0.9), (0.6, 0.0)],
                    20,
                    |i, _| {
                        if ((i * 10.0) as usize).is_multiple_of(2) {
                            col
                        } else {
                            WHITE
                        }
                    },
                );
            }
            Make::Copper => self.spreading(x, z, h, rgb(96, 70, 52), rgb(64, 112, 44), Some(rgb(224, 60, 34))),
        }
    }

    /// The lot: its paving, out to `x` and from `z0` to `z1`, and the planting round three sides of it.
    fn yard(&mut self, k: &Kit, x: f32, z0: f32, z1: f32) {
        self.pad(-x, z0, x, z1, 0.04, k.pave);
        let n = ((2.0 * x + 2.0 * (z1 - z0)) / 3.4) as usize;
        let len = 2.0 * (z1 - z0) + 2.0 * x;
        for i in 0..n {
            let s = len * (i as f32 + 0.5) / n as f32;
            let d = z1 - z0;
            let q = if s < d {
                (-x - 0.6, z1 - s)
            } else if s < d + 2.0 * x {
                (-x + s - d, z0 - 0.6)
            } else {
                (x + 0.6, z0 + s - d - 2.0 * x)
            };
            self.bush(k, q, i);
        }
    }

    /// One of the world's shrubs.
    fn bush(&mut self, k: &Kit, (x, z): (f32, f32), i: usize) {
        let col = k.border[i % 4];
        let r = 0.7 + 0.4 * hash(x, z);
        if k.make == Make::Snow {
            if col == SNOW {
                self.egg([x, 0.0, z], [r * 1.7, r * 0.8, r * 1.4], SNOW);
            } else {
                self.shrub(x, z, r * 0.9, &Palette { leaf: col, ..k.p }, false);
                self.egg([x, r * 1.25, z], [r * 0.7, r * 0.3, r * 0.7], SNOW);
            }
            return;
        }
        let green = k.make == Make::Candy || (col[1] > col[0] && col[1] > col[2]);
        self.ball([x, r * 0.7, z], r, if green { col } else { LEAF });
        self.ball([x + r * 0.7, r * 0.5, z + 0.3], r * 0.7, scale(if green { col } else { LEAF }, 0.9));
        if !green {
            for j in 0..5 {
                let (s, c) = (j as f32 * 1.26 + r).sin_cos();
                self.bud([x + c * r * 0.75, r * (1.1 + 0.08 * j as f32), z + s * r * 0.75], r * 0.28, col);
            }
        }
    }

    /// A flower, a sweet or another small round thing, of eight faces.
    pub(super) fn bud(&mut self, c: V, r: f32, col: Rgb) {
        let k = ring(c[0], c[2], r, 4, 0.0);
        for i in 0..4 {
            let (p, q) = (k[i], k[(i + 1) % 4]);
            for u in [-r, r] {
                self.poly(&[[p.0, c[1], p.1], [q.0, c[1], q.1], [c[0], c[1] + u, c[2]]], c, if u > 0.0 { col } else { scale(col, 0.8) });
            }
        }
    }

    /// A table under the world's own shade.
    fn table(&mut self, k: &Kit, x: f32, y: f32, z: f32, i: usize) {
        let mut s = Build::default();
        if k.make == Make::Thatch {
            s.drum((0.0, 0.0), 0.0, 0.6, 0.8, 0.6, WOOD);
            rod(&mut s.v, [0.0; 3], [0.0, 2.6, 0.0], 0.08, 0.08, 5, WOOD);
            s.thatch((0.0, 0.0), 2.2, 1.7, 1.0, k.p.roof);
        } else {
            let col = match k.make {
                Make::Tiles => RED,
                Make::Scales | Make::Nile if i % 2 == 1 => k.p.roof,
                Make::Tin if i % 2 == 1 => RED,
                _ => k.p.awning,
            };
            let frame = if k.make == Make::Tiles { RED } else { WHITE };
            s.parasol(0.0, 0.0, &Palette { awning: col, frame, trim: WOOD, ..k.p });
        }
        self.join_at(s, [x, y, z], 0.0, 1.3);
    }

    /// A lamp by a path or a court, `h` tall.
    fn light(&mut self, k: &Kit, x: f32, z: f32, h: f32) {
        let post = match k.make {
            Make::Tiles => RED,
            Make::Chalet | Make::Thatch | Make::Scales | Make::Straw => k.p.trim,
            Make::Gothic | Make::Snow => BLACK,
            _ => WHITE,
        };
        rod(&mut self.v, [x, 0.0, z], [x, h, z], 0.13, 0.1, 6, post);
        self.glass = true;
        self.ball([x, h + 0.3, z], 0.4, LAMP);
        self.glass = false;
        if k.make == Make::Thatch {
            self.thatch((x, z), h + 0.5, 0.9, 0.6, k.p.roof);
        }
    }
}

const SWEETS: [Rgb; 5] = [RED, YELLOW, BLUE, rgb(120, 220, 120), rgb(170, 90, 210)];

/// A sign with a golf ball on it.
fn sign(k: &Kit) -> Build {
    let mut b = Build::default();
    for x in [-1.7, 1.7] {
        b.cuboid([x - 0.1, 0.0, -0.1], [x + 0.1, 2.9, 0.1], WOOD);
    }
    b.cuboid([-2.1, 1.1, -0.12], [2.1, 2.9, 0.12], k.p.trim);
    b.cuboid([-1.95, 1.25, 0.12], [1.95, 2.75, 0.16], if k.p.trim[0] > 0.9 { k.p.awning } else { scale(k.p.trim, 1.35) });
    lathe(&mut b.v, [0.0, 2.0, 0.15], Z, &[(0.0, 0.62), (0.12, 0.5), (0.16, 0.0)], 16, |_, _| WHITE);
    b
}

/// A yard's half width on a lot of two tiles.
const TWO: f32 = 20.0;

fn snack_bar(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let p = &k.p;
    b.yard(k, 9.0, -8.0, 9.0);
    let r = [-4.4, -6.0, 4.4, 1.0];
    match k.make {
        Make::Pods => {
            // the Moon is made of it
            let l = &k.look;
            let at = (0.0, -2.5);
            b.drum(at, 0.0, 4.8, 3.2, 4.8, l.wall);
            b.glass = true;
            b.drum(at, 1.0, 4.86, 2.6, 4.86, [0.45, 0.80, 0.95]);
            b.glass = false;
            b.drum(at, 3.2, 5.6, 4.0, 6.2, l.wall);
            b.drum(at, 3.6, 6.26, 3.9, 6.3, l.trim);
            b.drum(at, 4.0, 4.6, 5.2, 4.6, l.roof);
            let cheese = rgb(252, 200, 48);
            let f = [(-4.2, -5.6), (4.2, -5.6), (0.0, 2.6)];
            let (y0, y1) = (5.2, 9.4);
            b.walls(&f, y0, y1, cheese);
            b.cap(&f, y1, true, rgb(255, 214, 82));
            for (x, z, q) in [(-1.4, -4.2, 0.8), (1.5, -3.4, 0.65), (0.0, -0.6, 0.55), (-0.2, -2.6, 0.45)] {
                b.cap(&ring(x, z, q, 12, 0.0), y1 + 0.03, true, rgb(226, 164, 30));
            }
            for (side, along, y, q) in
                [(1usize, 0.3, 7.6, 0.8), (1, 0.62, 6.4, 0.6), (2, 0.35, 6.6, 0.7), (2, 0.68, 8.0, 0.75), (1, 0.8, 8.4, 0.4)]
            {
                b.panel(&f, side, along, q * 1.7, y - q * 0.8, y + q * 0.8, 0.05, rgb(226, 164, 30));
            }
            if up {
                b.turret(k, (6.6, -6.0), 1.7, 6.0);
            }
        }
        Make::Candy => {
            // a cupcake in its paper, with a chocolate finger
            let at = (0.0, -2.5);
            let n = 22;
            for i in 0..n {
                let (a, c) = (TAU * i as f32 / n as f32, TAU * (i + 1) as f32 / n as f32);
                let q = |a: f32, r: f32, y: f32| [at.0 + a.cos() * r, y, at.1 + a.sin() * r];
                let col = if i % 2 == 0 { rgb(240, 120, 170) } else { WHITE };
                b.poly(&[q(a, 3.9, 0.0), q(c, 3.9, 0.0), q(c, 5.0, 3.8), q(a, 5.0, 3.8)], [at.0, 2.0, at.1], col);
            }
            b.drum(at, 3.7, 5.3, 4.5, 5.4, rgb(206, 140, 70));
            let cols = if up { [rgb(150, 232, 204), rgb(176, 240, 216)] } else { [rgb(255, 238, 214), rgb(255, 246, 230)] };
            b.swirl(at, 5.2, 5.3, cols);
            for i in 0..22 {
                let (a, t) = (i as f32 * 2.4, 0.2 + 0.7 * i as f32 / 22.0);
                let q = 5.2 * (1.0 - t * 0.8);
                b.ball([at.0 + a.cos() * q, 5.5 + t * 7.0, at.1 + a.sin() * q], 0.18, SWEETS[i % 5]);
            }
            rod(&mut b.v, [2.2, 8.0, -3.4], [4.4, 14.0, -4.4], 0.5, 0.5, 8, rgb(110, 62, 38));
            b.plant(k, -7.0, 4.0, 5.0);
        }
        Make::Gothic => {
            // the witch's hat, and her cauldron
            let at = (0.0, -2.5);
            let c = ring(at.0, at.1, 4.2, 8, OCT);
            b.walls(&c, 0.0, 4.2, p.wall);
            for i in 0..8 {
                b.window(&c, i, 0.5, 1.3, 1.3, 3.3, &Palette { glass: LAMP, ..*p });
                b.cuboid([c[i].0 - 0.2, 0.0, c[i].1 - 0.2], [c[i].0 + 0.2, 4.2, c[i].1 + 0.2], p.frame);
            }
            let hat = rgb(116, 58, 160);
            b.roof(&ring(at.0, at.1, 6.6, 8, OCT), 3.8, 5.4, 0.62, hat);
            b.roof(&ring(at.0, at.1, 4.1, 8, OCT), 5.4, 8.6, 0.5, scale(hat, 1.1));
            b.chain(&[([0.0, 8.0, -2.5], 1.9), ([0.5, 10.4, -2.5], 1.0), ([1.6, 11.6, -2.5], 0.15)], hat);
            chimney(&mut b, -2.4, -4.0, 5.0, 10.0, rgb(116, 58, 54));
            b.egg([-6.4, 1.3, 4.4], [1.6, 1.3, 1.6], BLACK);
            b.glass = true;
            b.egg([-6.4, 2.2, 4.4], [1.5, 0.7, 1.5], rgb(120, 236, 110));
            b.glass = false;
            b.join(pumpkin(&k.look), (5.6, 5.0), 0.3, 0.26);
            b.join(pumpkin(&k.look), (-3.4, 5.8), -0.3, 0.18);
            if up {
                b.turret(k, (4.8, -5.4), 1.8, 6.4);
            }
        }
        Make::Scales => {
            // a hide on four bones over a bar
            let (r, at) = ((5.4, 4.6), (0.0, -2.5));
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let q = [at.0 + sx * r.0 * 0.74, 0.0, at.1 + sz * r.1 * 0.74];
                rod(&mut b.v, q, add(q, [0.0, 4.6, 0.0]), 0.3, 0.26, 7, rgb(246, 238, 218));
                b.ball(add(q, [0.0, 0.2, 0.0]), 0.5, rgb(246, 238, 218));
            }
            b.scales(at, 4.2, (r.0 + 0.8, r.1 + 0.8), 3.4, p.roof, p.trim);
            b.cuboid([-3.4, 0.0, -0.2], [3.4, 1.3, 0.6], p.wall);
            b.cuboid([-3.6, 1.3, -0.4], [3.6, 1.5, 0.8], WHITE);
            b.cuboid([-3.4, 0.0, -5.4], [3.4, 2.6, -4.8], p.wall);
            for i in 0..5 {
                b.ball([-2.6 + 1.3 * i as f32, 1.8, 0.2], 0.32, [RED, YELLOW, rgb(140, 200, 70)][i % 3]);
            }
        }
        Make::Thatch => {
            b.hut(&k.look, (0.0, -2.5), 4.2, 3.8);
            b.cuboid([-2.2, 1.2, 1.4], [2.2, 1.5, 2.4], p.trim);
        }
        Make::Snow => {
            // a grill hut, six sided, under its snow
            let at = (0.0, -2.5);
            let c = ring(at.0, at.1, 4.6, 6, PI / 6.0);
            b.walls(&c, 0.0, 3.6, p.wall);
            for i in 0..6 {
                b.window(&c, i, 0.5, 2.4, 1.4, 3.0, &Palette { glass: LAMP, ..*p });
                b.drum(c[i], 0.0, 0.35, 3.6, 0.32, p.trim);
            }
            b.roof(&ring(at.0, at.1, 6.0, 6, PI / 6.0), 3.6, 7.8, 0.16, SNOW);
            b.drum(at, 7.4, 0.7, 8.8, 0.7, BLACK);
            b.egg([at.0, 8.9, at.1], [0.9, 0.4, 0.9], SNOW);
            b.fire_bowl(-5.6, 4.4, BLACK);
        }
        Make::Copper => {
            let at = (0.0, -2.5);
            b.drum(at, 0.0, 4.4, 1.3, 4.4, p.trim);
            b.drum(at, 1.3, 4.7, 1.55, 4.7, WOOD);
            for (x, z) in ring(at.0, at.1, 4.2, 8, 0.2) {
                rod(&mut b.v, [x, 1.3, z], [x, 4.2, z], 0.2, 0.2, 6, WOOD);
            }
            b.drum(at, 1.3, 2.2, 4.2, 2.2, WOOD);
            b.cone(at, 4.0, 6.4, 3.6, p.roof);
            if up {
                b.drum(at, 6.2, 2.0, 8.2, 2.0, p.wall);
                b.cone(at, 8.0, 3.8, 3.2, p.roof);
            }
            for (x, z) in ring(at.0, at.1, 5.6, 9, 0.0) {
                b.drum((x, z), 0.0, 0.36, 0.8, 0.42, RED);
            }
        }
        Make::Tiles if !up => {
            // straw, on a wooden deck
            let at = (0.0, -2.5);
            b.cuboid([-6.0, 0.0, -8.0], [6.0, 0.7, 3.4], k.deck);
            let c = rect(-3.8, -6.0, 3.8, 1.0);
            b.walls(&c, 0.7, 4.0, p.wall);
            for side in 0..4 {
                b.pane(k, &c, side, 0.5, 7.4, 0.5);
            }
            tiled_roof(&mut b, at, 3.8, 6.6, 0.5, 5.0, rgb(186, 142, 78));
            b.drum(at, 8.4, 0.6, 9.8, 0.4, rgb(110, 76, 42));
        }
        _ => {
            // a hut with a hatch under an awning
            let wall = if k.make == Make::Gallery { rgb(150, 144, 134) } else { p.wall };
            let roof = if k.make == Make::Gallery { rgb(178, 92, 58) } else { p.roof };
            let hut = Kit { p: Palette { wall, roof, ..*p }, ..*k };
            let y = if k.make == Make::Gallery {
                b.block(r[0], r[1], r[2], r[3], 1, STOREY - 0.6, Roof::Gable, 4.6, &hut.p, false);
                STOREY
            } else {
                b.lodge(&hut, r, 1, false)
            };
            let c = rect(r[0], r[1], r[2], r[3]);
            b.panel(&c, 2, 0.5, 5.6, 1.6, 3.4, 0.16, [0.12, 0.10, 0.08]);
            b.cuboid([-3.0, 0.0, 1.0], [3.0, 1.5, 1.9], p.trim);
            let red = Palette { awning: if k.make == Make::Villa { BLUE } else { RED }, frame: WHITE, ..*p };
            b.awning(&c, 2, 7.0, y - 0.5, 2.6, 1.1, &red);
            match k.make {
                Make::Gallery => {
                    // the lobster on the roof, and the pot
                    let shell = rgb(232, 62, 34);
                    b.chain(
                        &[([-0.5, 7.2, 0.4], 0.8), ([0.2, 8.8, -1.6], 1.0), ([1.0, 10.2, -3.6], 0.6), ([1.4, 11.4, -5.0], 0.75)],
                        shell,
                    );
                    for s in [-1.0, 1.0] {
                        b.chain(
                            &[([-0.4 + s * 0.6, 7.6, 0.4], 0.3), ([-0.5 + s * 2.2, 8.2, 1.4], 0.26), ([-0.6 + s * 2.4, 8.2, 2.8], 0.2)],
                            shell,
                        );
                        b.egg([-0.6 + s * 2.3, 8.4, 3.6], [0.75, 0.5, 1.2], shell);
                        for i in 0..3 {
                            let q = [0.1 + 0.3 * i as f32, 8.2 + 0.6 * i as f32, -0.8 - 0.9 * i as f32];
                            b.chain(&[(q, 0.16), (add(q, [s * 1.7, 0.4, 0.0]), 0.13), (add(q, [s * 2.4, -0.8, 0.0]), 0.06)], shell);
                        }
                        b.ball([-0.8 + s * 0.4, 7.9, 1.1], 0.2, BLACK);
                    }
                    b.drum((-6.4, 1.5), 0.0, 1.4, 2.2, 1.4, STEEL);
                    b.drum((-6.4, 1.5), 2.2, 1.25, 2.3, 1.25, RED);
                }
                Make::Nile => {
                    for (x, z, q) in [(-1.8, -4.0, 0.8), (1.6, -2.6, 0.6)] {
                        b.spun([x, y + 0.7, z], &[(0.0, q * 0.5), (q, q), (q * 1.8, q * 0.5), (q * 2.1, q * 0.7)], 10, rgb(206, 104, 56));
                    }
                }
                Make::Tin => {
                    b.cuboid([-3.4, y + 0.6, 0.6], [3.4, y + 2.6, 1.0], YELLOW);
                    b.cuboid([-2.8, y + 1.0, 1.0], [2.8, y + 2.2, 1.06], RED);
                }
                Make::Chalet => chimney(&mut b, -1.6, -4.0, y + 1.0, y + 5.4, STONE),
                _ => {}
            }
            if up && !matches!(k.make, Make::Gallery | Make::Chalet) {
                let q = [r[0] + 1.6, r[1] + 1.2, r[2] - 1.6, r[3] - 1.6];
                b.rooms(q, y + 0.4, 1, 3.0, 2.4, &hut.p);
                b.top(&hut, q, y + 3.4);
            }
        }
    }
    b.table(k, -4.6, 0.0, 6.4, 0);
    b.table(k, 4.4, 0.0, 6.0, 1);
    if up {
        b.table(k, 0.0, 0.0, 7.4, 2);
    }
    b
}

fn pro_shop(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let p = &k.p;
    b.yard(k, 17.0, -15.0, 13.0);
    let r = [-11.0, -11.5, 11.0, 2.5];
    let mut k = *k;
    match k.make {
        Make::Tin => k.p.roof = p.trim,
        Make::Candy => k.p.roof = rgb(150, 226, 200),
        Make::Chalet => k.p.roof = rgb(108, 110, 118),
        _ => {}
    }
    let k = &k;
    let p = &k.p;
    match k.make {
        Make::Pods => {
            b.lodge(k, [-6.0, -12.0, 8.0, 2.0], 1, true);
            b.lodge(k, [-14.0, -13.0, -7.0, 0.0], 1, false);
            if up {
                b.lodge(k, [6.0, -13.0, 15.0, -4.0], 1, false);
            }
        }
        Make::Thatch => {
            // a striped tent beside a hut
            let cream = rgb(238, 224, 186);
            for i in 0..8 {
                let (x0, x1) = (-12.0 + 1.75 * i as f32, -12.0 + 1.75 * (i + 1) as f32);
                let col = if i % 2 == 0 { cream } else { rgb(178, 160, 116) };
                for s in [-1.0, 1.0] {
                    let z = |o: f32| -5.0 + s * o;
                    let m = [(x0 + x1) * 0.5, 0.0, -5.0];
                    b.poly(&[[x0, 2.6, z(5.6)], [x1, 2.6, z(5.6)], [x1, 7.4, z(0.0)], [x0, 7.4, z(0.0)]], m, col);
                    b.poly(&[[x0, 0.0, z(5.0)], [x1, 0.0, z(5.0)], [x1, 2.7, z(5.4)], [x0, 2.7, z(5.4)]], m, col);
                }
            }
            for x in [-12.0, 2.0] {
                b.poly(&[[x, 0.0, -10.0], [x, 0.0, 0.0], [x, 2.7, 0.4], [x, 7.4, -5.0], [x, 2.7, -10.4]], [-5.0, 2.0, -5.0], cream);
            }
            b.cuboid([-6.4, 0.0, 0.1], [-3.6, 2.6, 0.5], rgb(74, 46, 32));
            b.hut(&k.look, (8.0, -5.0), 4.6, 4.2);
            if up {
                b.hut(&k.look, (-13.0, 6.0), 2.6, 3.4);
            }
        }
        _ => {
            let storeys = if matches!(k.make, Make::Gothic | Make::Villa | Make::Tiles | Make::Candy) { 2 } else { 1 };
            if matches!(k.make, Make::Gothic | Make::Candy) {
                b.lodge(k, [-9.0, -11.5, 1.0, 2.5], storeys, true);
                b.lodge(k, [1.0, -10.5, 10.0, -1.0], if up { 2 } else { 1 }, false);
                b.turret(k, (5.2, 1.6), 3.2, 8.2);
            } else if k.make == Make::Tiles {
                b.lodge(k, r, 1, true);
                let q = [-7.4, -9.6, 7.4, 0.6];
                b.rooms(q, FOOT + STOREY + 1.6, 1, 3.0, 3.0, p);
                b.top(k, q, FOOT + STOREY + 4.6);
            } else {
                let y = b.lodge(k, r, storeys, true);
                let c = rect(r[0], r[1], r[2], r[3]);
                match k.make {
                    Make::Nile => {
                        let q = [-8.0, -9.5, 1.0, -1.0];
                        b.rooms(q, y + 0.7, 1, 4.2, 2.8, p);
                        b.top(k, q, y + 4.9);
                        for x in [-7.0, 7.0] {
                            b.awning(&rect(x - 3.5, r[1], x + 3.5, r[3]), 2, 6.4, 4.4, 2.8, 1.2, p);
                        }
                        b.awning(&rect(3.0, -9.0, 9.0, -6.0), 2, 5.0, y + 3.2, 3.0, 1.0, &Palette { awning: RED, ..*p });
                    }
                    Make::Tin | Make::Gallery | Make::Snow => {
                        b.porch(r[0], r[2], r[3], r[3] + 3.4, 3.9, WHITE, p.roof);
                        if k.make == Make::Gallery {
                            for x in [-6.5, 0.0, 6.5] {
                                b.dormer(k, [x, y + 1.2, 1.2]);
                            }
                        }
                        if k.make == Make::Tin {
                            // the shop's false front
                            b.cuboid([-5.6, y, r[3] + 1.0], [5.6, y + 3.0, r[3] + 1.4], WHITE);
                            b.cuboid([-3.4, y + 3.0, r[3] + 1.0], [3.4, y + 3.9, r[3] + 1.4], WHITE);
                            b.cuboid([-4.8, y + 0.8, r[3] + 1.4], [4.8, y + 2.4, r[3] + 1.5], p.trim);
                            b.cuboid([-4.3, y + 1.2, r[3] + 1.5], [4.3, y + 2.0, r[3] + 1.56], YELLOW);
                            for x in [-9.0, 9.0] {
                                // the petrol pumps
                                b.cuboid([x - 0.5, 0.0, 9.0], [x + 0.5, 2.4, 9.8], RED);
                                b.drum((x, 9.4), 2.4, 0.5, 3.1, 0.5, WHITE);
                            }
                        }
                        chimney(&mut b, 6.0, -6.0, y + 1.0, y + 7.0, rgb(158, 72, 46));
                    }
                    Make::Chalet => {
                        // a gable to the front over the door
                        b.lodge(k, [-5.5, -8.0, 5.5, 5.0], 2, true);
                        chimney(&mut b, 7.5, -6.0, y, y + 6.5, STONE);
                    }
                    Make::Scales => {
                        b.eggshell((-13.0, 0.0, 5.5), 3.4, &Palette { trim: rgb(110, 170, 200), ..*p });
                        b.sauropod((13.0, 5.0), 9.0, p.trim);
                    }
                    Make::Copper => {
                        b.lodge(k, [-6.0, -6.0, 2.0, 6.0], 1, true);
                        b.drum((12.0, 3.4), 0.0, 3.4, 1.8, 3.4, p.trim);
                        b.drum((12.0, 3.4), 1.8, 3.4, 4.4, 3.4, p.wall);
                        b.cone((12.0, 3.4), 4.2, 5.2, 4.2, p.roof);
                    }
                    Make::Villa => {
                        b.lodge(k, [4.0, -4.0, 14.0, 7.0], 1, false);
                        b.awning(&c, 2, 9.0, 4.4, 2.8, 1.2, p);
                    }
                    Make::Straw => {
                        b.awning(&c, 2, 14.0, 4.3, 2.8, 1.2, p);
                        b.leaning(-16.0, -12.0, -9.0, 3.0, 0.0, 5.6, 0.4, rgb(150, 142, 112));
                        for (x, y, z) in [(-9.2, 4.4, 1.0), (-13.0, 5.6, 2.6), (-15.6, 4.6, -3.0), (-11.0, 5.8, -4.0), (-9.4, 2.4, 2.4)] {
                            b.egg([x, y, z], [1.4, 1.3, 1.4], rgb(70, 128, 46));
                        }
                    }
                    _ => {}
                }
                if up && !matches!(k.make, Make::Scales) {
                    b.turret(k, (-13.0, 2.0), 2.4, 8.8);
                }
            }
        }
    }
    b.join(sign(k), (6.0, 11.0), 0.0, 1.0);
    b.table(k, -9.0, 0.0, 9.0, 0);
    b.plant(k, -TWO + 3.0, -13.0, 8.8);
    b.plant(k, TWO - 2.5, -12.0, 8.0);
    b
}

impl Build {
    /// A dormer window that looks to +z.
    fn dormer(&mut self, k: &Kit, at: V) {
        let mut d = Build::default();
        d.cuboid([-1.2, 0.0, -3.0], [1.2, 2.4, 0.8], k.p.wall);
        d.window(&rect(-1.2, -3.0, 1.2, 0.8), 2, 0.5, 1.1, 0.5, 2.0, &k.p);
        d.rect_roof(-1.2, -3.0, 1.2, 0.8, 2.4, 1.4, 0.3, Roof::Gable, &k.p);
        self.join_at(d, at, 0.0, 1.0);
    }

    /// A long-necked dinosaur standing in the garden, `h` tall.
    fn sauropod(&mut self, at: (f32, f32), h: f32, skin: Rgb) {
        let q = |x: f32, y: f32, z: f32| [at.0 + x * h, y * h, at.1 + z * h];
        self.egg(q(0.0, 0.26, -0.12), [0.13 * h, 0.13 * h, 0.22 * h], skin);
        self.chain(&[(q(0.0, 0.3, 0.02), 0.1 * h), (q(0.0, 0.55, 0.14), 0.06 * h), (q(0.0, 0.88, 0.17), 0.042 * h)], skin);
        self.egg(q(0.0, 0.92, 0.22), [0.055 * h, 0.05 * h, 0.1 * h], skin);
        self.chain(&[(q(0.0, 0.24, -0.3), 0.07 * h), (q(0.05, 0.1, -0.5), 0.03 * h), (q(0.12, 0.05, -0.62), 0.008 * h)], skin);
        for s in [-1.0, 1.0] {
            self.limb(q(s * 0.08, 0.22, 0.0), q(s * 0.09, 0.0, 0.02), 0.045 * h, 0.05 * h, scale(skin, 0.9));
            self.limb(q(s * 0.08, 0.22, -0.24), q(s * 0.09, 0.0, -0.24), 0.05 * h, 0.05 * h, scale(skin, 0.9));
            self.ball(q(s * 0.045, 0.945, 0.24), 0.018 * h, BLACK);
        }
    }

    /// A golf cart in the world's colours, its front to +z.
    fn buggy(&mut self, x: f32, z: f32, body: Rgb, top: Rgb) {
        let mut s = Build::default();
        s.cart(0.0, 0.0, false, &Palette { awning: top, ..clubhouse_palette(0) });
        s.cuboid([-0.62, 0.45, -1.22], [0.62, 0.97, 1.22], body);
        s.cuboid([-0.5, 0.97, -0.5], [0.5, 1.1, 0.2], WHITE);
        s.cuboid([-0.5, 1.0, -0.7], [0.5, 1.6, -0.5], WHITE);
        self.join(s, (x, z), 0.0, 1.35);
    }
}

fn garage(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let p = &k.p;
    b.yard(k, 18.0, -15.0, 12.0);
    let bays = if up { 4 } else { 3 };
    let (x0, x1, z0, z1) = (-14.0, 14.0, -13.0, -1.0);
    let step = (x1 - x0) / bays as f32;
    let dark = rgb(48, 42, 40);
    match k.make {
        Make::Pods | Make::Copper => {
            // arched sheds side by side: the Moon's of plates, the volcano's under turf
            let turf = rgb(104, 168, 52);
            let pods = k.make == Make::Pods;
            for i in 0..bays {
                let x = x0 + step * (i as f32 + 0.5);
                let r = step * 0.5 - 0.1;
                b.barrel(x, z0, z1, 1.0, r, p.trim, scale(p.trim, 0.8), |j| match (pods, j % 3) {
                    (true, 1) => rgb(186, 192, 206),
                    (true, _) => p.wall,
                    (false, q) => scale(turf, 0.9 + 0.08 * q as f32),
                });
                b.walls(&rect(x - r, z0, x + r, z1), 0.0, 1.0, if pods { p.wall } else { p.trim });
                b.panel(&rect(x - r, z0, x + r, z1), 2, 0.5, r * 1.5, 0.0, r * 0.85, 0.35, dark);
                if !pods {
                    for q in 0..5 {
                        let z = z0 + 2.0 + 2.2 * q as f32;
                        b.egg([x + (hash(z, x) - 0.5) * r, 1.0 + r * 0.95, z], [0.8, 0.5, 0.8], rgb(76, 138, 42));
                    }
                }
            }
        }
        Make::Scales => {
            // ribs, with hides stretched between them
            let r = 5.6;
            let bone = rgb(246, 238, 218);
            let n = bays * 2 + 1;
            let at = |i: usize| x0 + (x1 - x0) * i as f32 / n as f32;
            let arc = |x: f32, a: f32, r: f32| [x, a.sin() * r * 1.1, -6.5 - a.cos() * r];
            for i in 0..=n {
                for j in 0..10 {
                    let (a, c) = (PI * j as f32 / 10.0, PI * (j + 1) as f32 / 10.0);
                    rod(&mut b.v, arc(at(i), a, r + 0.3), arc(at(i), c, r + 0.3), 0.42, 0.42, 7, bone);
                    if i < n && j < 8 {
                        let q = [arc(at(i), a, r), arc(at(i + 1), a, r), arc(at(i + 1), c, r), arc(at(i), c, r)];
                        b.sheet(&q, if i % 2 == 0 { p.trim } else { rgb(248, 240, 224) });
                    }
                }
                let (x, y) = (at(i), r * 1.1);
                b.sheet(
                    &[[x - 0.8, y, -6.5], [x + 0.8, y, -6.5], [x + 1.0, y + 1.2, -6.5], [x, y + 2.2, -6.5], [x - 1.0, y + 1.2, -6.5]],
                    p.trim,
                );
            }
        }
        _ => {
            // a shed with open bays: a back wall and two ends, posts between the bays, and the world's roof
            let y = 5.0;
            let shed = if k.make == Make::Gallery {
                Kit { make: Make::Tin, p: Palette { wall: rgb(150, 144, 134), roof: rgb(178, 92, 58), ..*p }, ..*k }
            } else {
                *k
            };
            let q = &shed.p;
            b.cuboid([x0, 0.0, z0], [x1, y, z0 + 0.5], q.wall);
            for x in [x0, x1 - 0.5] {
                b.cuboid([x, 0.0, z0], [x + 0.5, y, z1], q.wall);
            }
            b.cuboid([x0, y - 1.0, z1 - 0.5], [x1, y, z1], q.wall);
            b.cuboid([x0 + 0.5, 0.0, z0 + 0.5], [x1 - 0.5, 0.08, z1], scale(k.pave, 0.6));
            b.panel(&rect(x0 + 0.5, z0 - 1.0, x1 - 0.5, z0 + 0.5), 2, 0.5, x1 - x0 - 1.0, 0.0, y - 0.6, 0.04, dark);
            for i in 0..=bays {
                // (the end posts stand a little proud of the end walls)
                let x = (x0 + step * i as f32).clamp(x0 + 0.34, x1 - 0.34);
                if k.make == Make::Candy {
                    b.cane((x, z1), 0.0, y, 0.4);
                } else {
                    let col = if matches!(k.make, Make::Villa | Make::Straw | Make::Nile) { q.wall } else { q.trim };
                    b.cuboid([x - 0.4, 0.0, z1 - 0.6], [x + 0.4, y, z1 + 0.1], col);
                }
            }
            let c = rect(x0, z0, x1, z1);
            for side in [0, 1, 3] {
                for i in 0..2 {
                    b.pane(&shed, &c, side, 0.25 + 0.5 * i as f32, if side == 0 { 28.0 } else { 12.0 }, 0.6);
                }
            }
            if k.make == Make::Thatch {
                b.long_thatch((0.0, -7.0), y, (17.0, 8.6), 9.0, 6.4, p.roof);
            } else {
                let ridge = b.top(&shed, [x0, z0, x1, z1], y);
                match k.make {
                    Make::Nile => {
                        let r = [6.0, -11.5, 13.0, -4.5];
                        b.rooms(r, y + 0.7, 1, 3.6, 2.6, p);
                        b.top(k, r, y + 4.3);
                        b.pad(-10.0, -10.0, -5.0, -5.0, y + 0.78, RED);
                        b.pad(-9.4, -9.4, -5.6, -5.6, y + 0.8, YELLOW);
                        b.palm(-1.0, -9.0, 9.0, &planting(&k.look));
                    }
                    Make::Gothic | Make::Candy if up => b.turret(k, (0.0, -7.0), 2.0, ridge + 0.6),
                    Make::Gothic | Make::Candy | Make::Chalet | Make::Snow => {
                        chimney(&mut b, 9.0, -9.0, y + 1.0, ridge + 1.6, if k.make == Make::Candy { RED } else { p.stone })
                    }
                    Make::Tin => {
                        // a vent along the ridge
                        b.cuboid([-6.0, ridge - 1.2, -8.2], [6.0, ridge + 0.4, -5.8], WHITE);
                        b.rect_roof(-6.0, -8.2, 6.0, -5.8, ridge + 0.4, 0.9, 0.5, Roof::Gable, p);
                    }
                    Make::Gallery => {
                        b.cuboid([-1.2, ridge - 1.0, -8.2], [1.2, ridge + 1.4, -5.8], WHITE);
                        b.rect_roof(-1.2, -8.2, 1.2, -5.8, ridge + 1.4, 1.4, 0.4, Roof::Hip, &shed.p);
                    }
                    _ => {}
                }
            }
        }
    }
    let cols = [RED, BLUE, YELLOW, rgb(52, 120, 80)];
    for i in 0..bays {
        let x = x0 + step * (i as f32 + 0.5);
        let top = match k.make {
            Make::Nile | Make::Scales => p.trim,
            Make::Gothic => rgb(230, 170, 60),
            Make::Candy => PINK,
            _ => WHITE,
        };
        b.buggy(x + 0.6, 4.0 + 1.4 * hash(x, 1.0), if k.make == Make::Gothic { BLACK } else { cols[i % 4] }, top);
    }
    for x in [-17.0, 17.0] {
        b.light(k, x, 10.5, 3.6);
    }
    b.plant(k, -TWO + 3.0, -14.0, 8.8);
    b.plant(k, TWO - 2.0, 5.0, 7.0);
    b
}

/// A tennis court about its middle, its length along x.
fn court(b: &mut Build, k: &Kit, z: f32) {
    let (hl, sl, hw, sw) = (11.89, 6.40, 5.49, 4.11);
    b.pad(-hl - 3.2, z - hw - 1.8, hl + 3.2, z + hw + 1.8, 0.08, k.court);
    let mut line = |x0: f32, z0: f32, x1: f32, z1: f32| b.pad(x0 - 0.05, z + z0 - 0.05, x1 + 0.05, z + z1 + 0.05, 0.11, WHITE);
    for w in [-hw, -sw, sw, hw] {
        line(-hl, w, hl, w);
    }
    for l in [-hl, hl] {
        line(l, -hw, l, hw);
    }
    for l in [-sl, sl] {
        line(l, -sw, l, sw);
    }
    line(-sl, 0.0, sl, 0.0);
    for w in [-6.4, 6.4] {
        b.cuboid([-0.08, 0.0, z + w - 0.08], [0.08, 1.1, z + w + 0.08], BLACK);
    }
    b.cuboid([-0.03, 0.05, z - 6.4], [0.03, 0.95, z + 6.4], scale(BLACK, 1.6));
    b.cuboid([-0.05, 0.92, z - 6.4], [0.05, 1.04, z + 6.4], WHITE);
}

fn tennis(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let e = 31.5;
    b.pad(-e, -e, e, e, 0.05, k.lawn);
    if up {
        court(&mut b, k, -4.0);
        court(&mut b, k, 14.0);
    } else {
        court(&mut b, k, 6.0);
    }
    // the pavilion at the back
    if k.make == Make::Pods {
        b.lodge(k, [-6.0, -31.0, 6.0, -19.0], 1, true);
        b.lodge(k, [-15.0, -30.0, -7.0, -22.0], 1, false);
        b.lodge(k, [7.0, -30.0, 15.0, -22.0], 1, false);
    } else {
        let mut q = *k;
        if k.make == Make::Tin {
            q.p.roof = k.p.trim;
        }
        let y = b.lodge(&q, [-13.0, -30.0, 13.0, -21.0], 1, true);
        match k.make {
            Make::Gothic | Make::Candy => b.lodge(k, [-4.5, -28.0, 4.5, -18.6], 1, true),
            Make::Nile | Make::Tin | Make::Gallery => {
                b.porch(-13.0, 13.0, -21.0, -18.0, 3.9, WHITE, q.p.roof);
                y
            }
            Make::Villa | Make::Straw => {
                b.awning(&rect(-13.0, -30.0, 13.0, -21.0), 2, 18.0, 4.4, 2.8, 1.2, &q.p);
                y
            }
            _ => y,
        };
        match k.make {
            Make::Villa => b.turret(k, (-15.5, -26.0), 2.6, 9.0),
            Make::Copper if up => b.turret(k, (-15.0, -25.0), 3.0, 6.0),
            Make::Gothic | Make::Candy if up => {
                b.turret(k, (-14.0, -25.0), 2.6, 7.0);
                b.turret(k, (14.0, -25.0), 2.6, 7.0);
            }
            Make::Straw if up => b.turret(k, (0.0, -27.0), 2.4, 11.0),
            Make::Scales => b.eggshell((20.0, 0.0, -26.0), 3.2, &k.p),
            Make::Tiles | Make::Thatch | Make::Snow | Make::Gallery | Make::Tin if up => {
                let r = [-6.0, -28.0, 6.0, -23.0];
                b.rooms(r, y + 1.0, 1, 3.0, 2.6, &q.p);
                if k.make == Make::Thatch {
                    b.long_thatch((0.0, -25.5), y + 4.0, (7.4, 4.0), 4.0, 3.0, k.p.roof);
                } else {
                    b.top(&q, r, y + 4.0);
                }
            }
            _ => {}
        }
    }
    b.table(k, 18.0, 0.0, -19.0, 0);
    b.table(k, 22.5, 0.0, -17.0, 1);
    for x in [-15.0, 15.0] {
        b.cuboid([x - 2.0, 0.4, -12.4], [x + 2.0, 0.55, -11.6], WOOD);
        for q in [-1.6, 1.6] {
            b.cuboid([x + q - 0.1, 0.0, -12.3], [x + q + 0.1, 0.4, -11.7], WOOD);
        }
    }
    // the fence, low walls or rails as the world has them, and the flowers outside it
    let f = rect(-e, -e, e, e);
    let solid = match k.make {
        Make::Nile => Some(rgb(240, 214, 160)),
        Make::Tiles => Some(rgb(232, 222, 198)),
        Make::Villa => Some(WHITE),
        Make::Copper => Some(rgb(88, 88, 98)),
        Make::Straw => Some(rgb(150, 142, 112)),
        _ => None,
    };
    for i in 0..4 {
        let (a, c) = (f[i], f[(i + 1) % 4]);
        if let Some(col) = solid {
            let h = 1.3;
            if i == 2 {
                let m = [(a.0, a.1, 2.6, c.1), (-2.6, a.1, c.0, c.1)];
                for (x0, z0, x1, z1) in m {
                    beam(&mut b.v, [x0, h * 0.5, z0], [x1, h * 0.5, z1], 0.6, h, UP, col);
                }
            } else {
                beam(&mut b.v, [a.0, h * 0.5, a.1], [c.0, h * 0.5, c.1], 0.6, h, UP, col);
            }
            continue;
        }
        let col = match k.make {
            Make::Gothic | Make::Gallery | Make::Snow => rgb(50, 44, 48),
            Make::Candy | Make::Pods => WHITE,
            Make::Thatch => rgb(190, 146, 84),
            _ => WOOD,
        };
        let n = 21;
        let at = |t: f32| (a.0 + (c.0 - a.0) * t, a.1 + (c.1 - a.1) * t);
        for j in 0..n {
            let (q, r) = (at(j as f32 / n as f32), at((j + 1) as f32 / n as f32));
            b.cuboid(
                [q.0 - 0.12, 0.0, q.1 - 0.12],
                [q.0 + 0.12, 2.0, q.1 + 0.12],
                if k.make == Make::Candy && j % 2 == 0 { RED } else { col },
            );
            if i == 2 && j == n / 2 {
                continue;
            }
            for y in [0.7, 1.3, 1.8] {
                beam(&mut b.v, [q.0, y, q.1], [r.0, y, r.1], 0.08, 0.1, UP, col);
            }
        }
    }
    for (x, z) in [(-e, -e), (e, -e), (e, e), (-e, e)] {
        if k.make == Make::Nile {
            b.step((x, z), 0.0, 0.9, 7.0, 0.5, rgb(202, 110, 60));
            b.step((x, z), 7.0, 0.55, 8.2, 0.05, GOLD);
        } else if k.make != Make::Villa {
            b.light(k, x, z, 7.0);
        }
    }
    for i in 0..30 {
        let a = TAU * (i as f32 + 0.5) / 30.0;
        let s = 32.4 / a.cos().abs().max(a.sin().abs());
        let q = (s * a.cos(), s * a.sin());
        if q.1 < 32.0 || q.0.abs() > 4.0 {
            b.bush(k, q, i);
        }
    }
    b.plant(k, -26.0, -26.0, 11.0);
    b.plant(k, 27.0, -27.0, 12.0);
    b
}

fn pool(b: &mut Build, at: (f32, f32), size: (f32, f32), kerb: Rgb) {
    let c: Vec<(f32, f32)> = ring(0.0, 0.0, 1.0, 20, 0.0).into_iter().map(|(x, z)| (at.0 + x * size.0, at.1 + z * size.1)).collect();
    let o: Vec<(f32, f32)> =
        ring(0.0, 0.0, 1.0, 20, 0.0).into_iter().map(|(x, z)| (at.0 + x * (size.0 + 0.6), at.1 + z * (size.1 + 0.6))).collect();
    b.prism(&o, 0.0, 0.3, kerb);
    b.cap(&c, 0.33, true, rgb(66, 178, 216));
}

fn hotel(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let mut k = *k;
    if k.make == Make::Tin {
        k.p.wall = rgb(168, 84, 60);
        k.p.style = 2;
    }
    let k = &k;
    let p = &k.p;
    let e = 38.0;
    b.yard(k, e, -34.0, 34.0);
    let storeys = if up { 4 } else { 3 };
    match k.make {
        Make::Pods => {
            // a tower like a mushroom, and pods round its garden
            let l = &k.look;
            b.pad(-e + 1.0, -33.0, e - 1.0, 33.0, 0.06, rgb(70, 190, 78));
            b.pad(-5.0, -10.0, 5.0, 33.0, 0.09, rgb(196, 200, 210));
            b.turret(k, (0.0, -20.0), if up { 10.0 } else { 9.0 }, if up { 34.0 } else { 27.0 });
            b.drum((0.0, -20.0), 0.0, 10.5, 1.2, 9.6, STEEL);
            b.cuboid([-3.4, 0.0, -13.0], [3.4, 5.2, -9.4], l.trim);
            b.glass = true;
            b.cuboid([-2.6, 0.1, -9.5], [2.6, 4.4, -9.2], [0.56, 0.84, 0.98]);
            b.glass = false;
            b.spun([0.0, 5.6, -5.0], &[(0.0, 0.0), (0.2, 4.0), (0.8, 6.4), (1.2, 6.4), (2.0, 0.0)], 24, l.wall);
            for x in [-3.6, 3.6] {
                rod(&mut b.v, [x, 0.0, -2.4], [x, 6.0, -2.4], 0.26, 0.22, 7, l.wall);
            }
            for (i, (x, z)) in
                [(-25.0, -24.0), (25.0, -24.0), (-29.0, -4.0), (29.0, -4.0), (-25.0, 15.0), (25.0, 15.0)].into_iter().enumerate()
            {
                b.plated_dome(l, (x, z), 6.6, 4.6, if i % 2 == 0 { l.trim } else { l.roof });
            }
            for i in 0..10 {
                b.plant(k, if i % 2 == 0 { -11.0 } else { 11.0 }, -8.0 + 8.0 * (i / 2) as f32, 3.0);
            }
        }
        Make::Candy => {
            // a wedding cake with cupcakes round it
            let cols = [rgb(255, 226, 178), rgb(250, 170, 206), rgb(255, 238, 214), rgb(250, 170, 206)];
            let at = (0.0, -14.0);
            b.pad(-e + 1.0, -33.0, e - 1.0, 33.0, 0.06, rgb(134, 206, 110));
            b.pad(-4.0, 0.0, 4.0, 33.0, 0.09, rgb(240, 214, 150));
            let mut y = 0.0;
            let mut r = 17.0;
            for col in cols.iter().take(storeys) {
                let h = 7.0;
                b.drum(at, y, r, y + h, r, *col);
                b.spun(
                    [at.0, y + h - 0.6, at.1],
                    &[(0.0, r + 0.1), (0.4, r + 0.8), (1.2, r + 0.6), (1.6, r - 0.8), (1.7, 0.0)],
                    30,
                    rgb(160, 232, 206),
                );
                let n = (r * 1.2) as usize;
                for i in 0..n {
                    let (s, c) = (TAU * (i as f32 + 0.5) / n as f32).sin_cos();
                    let q = [at.0 + c * r, y + 3.2, at.1 + s * r];
                    block(&mut b.v, q, [0.1, 1.7, 1.1], [c, 0.0, s], UP, WHITE);
                    b.glass = true;
                    b.glass_block(q, [0.18, 1.35, 0.75], [c, 0.0, s], UP, [LAMP, rgb(120, 200, 250), rgb(248, 150, 210)][i % 3]);
                    b.glass = false;
                    b.ball([at.0 + c * (r + 0.7), y + h + 0.5, at.1 + s * (r + 0.7)], 0.5, SWEETS[i % 5]);
                }
                y += h;
                r -= 4.4;
            }
            b.swirl(at, y + 1.6, r + 2.4, [rgb(250, 130, 190), rgb(252, 170, 212)]);
            for (x, z, h) in [(-19.0, -4.0, 11.0), (19.0, -4.0, 11.0), (-12.0, 5.0, 7.0), (12.0, 5.0, 7.0)] {
                b.turret(k, (x, z), 4.6, h);
            }
            b.cuboid([-2.6, 0.0, 2.0], [2.6, 5.4, 4.0], WHITE);
            b.cuboid([-2.0, 0.0, 3.9], [2.0, 4.6, 4.2], rgb(150, 82, 40));
            for x in [-3.4, 3.4] {
                b.cane((x, 5.0), 0.0, 6.0, 0.4);
            }
            for i in 0..8 {
                b.plant(k, if i % 2 == 0 { -26.0 - i as f32 } else { 26.0 + i as f32 }, -24.0 + 12.0 * (i / 2) as f32, 7.0);
            }
        }
        Make::Thatch => {
            b.lodge(k, [-22.0, -30.0, 14.0, -13.0], 2, true);
            if up {
                b.long_thatch((-4.0, -21.5), 14.5, (12.0, 6.4), 6.0, 7.0, p.roof);
            }
            for (x, z, r) in [(24.0, -20.0, 5.6), (28.0, -4.0, 5.0), (26.0, 11.0, 4.6), (-28.0, 2.0, 5.0), (-26.0, 17.0, 4.6)] {
                b.hut(&k.look, (x, z), r, 4.6);
            }
            pool(&mut b, (4.0, 10.0), (9.0, 6.0), rgb(212, 172, 150));
        }
        Make::Straw => {
            // the old temple between two thatched halls, round a pool
            b.lodge(k, [-34.0, -10.0, -20.0, 14.0], 2, false);
            b.lodge(k, [18.0, -12.0, 34.0, 12.0], 2, false);
            let stone = rgb(168, 158, 126);
            let mut y = 0.0;
            for i in 0..3 {
                let (w, d) = (19.0 - 3.0 * i as f32, 9.0 - 1.6 * i as f32);
                b.leaning(-w, -22.0 - d, w, -22.0 + d, y, y + 4.6, 0.3, scale(stone, 1.0 - 0.05 * i as f32));
                let c = rect(-w, -22.0 - d, w, -22.0 + d);
                for i in 0..7 {
                    b.panel(&c, 2, (i as f32 + 0.5) / 7.0, 1.6, y + 0.6, y + 3.4, 0.16, if i == 3 { BLACK } else { rgb(70, 62, 50) });
                }
                b.panel(&c, 2, 0.5, 2.0 * w - 0.6, y + 3.8, y + 4.3, 0.1, p.awning);
                for q in 0..5 {
                    let x = -w + 2.0 * w * hash(q as f32, y);
                    b.egg([x, y + 4.5, -22.0 + d - 0.4], [1.6, 1.2, 1.2], rgb(70, 128, 46));
                }
                y += 4.6;
            }
            let mut t = Build::default();
            t.turret(k, (0.0, 0.0), 5.2, if up { 20.0 } else { 15.0 });
            b.join_at(t, [0.0, y, -22.0], 0.0, 1.0);
            b.awning(&rect(-8.0, -30.0, 8.0, -13.0), 2, 12.0, 5.0, 3.4, 1.4, p);
            pool(&mut b, (0.0, 6.0), (10.0, 6.5), stone);
        }
        _ => {
            // the great house at the back with a wing forward at one end, or at both, round a terrace with its pool
            let low = matches!(k.make, Make::Nile | Make::Tiles | Make::Scales | Make::Copper | Make::Villa);
            let n = if low { storeys - 1 } else { storeys };
            let y = b.lodge(k, [-26.0, -30.0, 26.0, -13.5], n, true);
            match k.make {
                Make::Nile => {
                    let q = [-14.0, -28.0, 14.0, -16.0];
                    b.rooms(q, y + 0.7, 1, STOREY, 4.0, p);
                    b.top(k, q, y + 0.7 + STOREY);
                    let q = [-6.0, -26.0, 6.0, -18.0];
                    b.rooms(q, y + 1.4 + STOREY, 1, 3.6, 3.4, p);
                    let t = b.top(k, q, y + 5.0 + STOREY);
                    b.step((0.0, -22.0), t, 3.0, t + 3.6, 0.05, GOLD);
                    for (x, col) in [(-20.0, RED), (20.0, p.awning)] {
                        b.awning(&rect(x - 4.0, -30.0, x + 4.0, -24.0), 2, 7.0, y + 4.4, 4.0, 1.2, &Palette { awning: col, ..*p });
                    }
                    for s in [-1.0, 1.0] {
                        b.lodge(k, [s * 22.0 - 7.0, -14.0, s * 22.0 + 7.0, 4.0], 1, false);
                        b.leaning(s * 7.0 - 3.0, -13.6, s * 7.0 + 3.0, -10.0, 0.0, 9.4, 0.5, p.wall);
                        b.step((s * 8.0, 2.0), 0.0, 1.0, 8.0, 0.6, rgb(202, 110, 60));
                        b.step((s * 8.0, 2.0), 8.0, 0.65, 9.4, 0.05, GOLD);
                    }
                }
                Make::Tiles => {
                    let q = [-16.0, -28.0, 16.0, -15.5];
                    b.rooms(q, y + 2.0, 1, 3.6, 3.4, p);
                    b.top(k, q, y + 5.6);
                    for s in [-1.0, 1.0] {
                        b.lodge(k, [s * 24.0 - 6.0, -9.0, s * 24.0 + 6.0, 16.0], 1, false);
                    }
                    b.stone_lantern((-6.0, 22.0), 1.6);
                    b.stone_lantern((6.0, 22.0), 1.6);
                }
                Make::Scales => {
                    b.lodge(k, [-30.0, -12.0, -16.0, 12.0], 1, false);
                    // the beast's own head, over the pool
                    let skin = p.roof;
                    b.chain(&[([14.0, 9.0, -14.0], 4.6), ([18.0, 12.0, -7.0], 3.6), ([20.0, 12.6, -2.0], 3.0)], skin);
                    b.egg([20.0, 12.6, 1.0], [3.0, 2.6, 4.6], skin);
                    b.egg([20.0, 11.4, 3.6], [2.2, 1.5, 3.6], rgb(74, 186, 154));
                    for s in [-1.0, 1.0] {
                        b.ball([20.0 + s * 2.3, 14.0, 1.4], 1.0, WHITE);
                        b.ball([20.0 + s * 2.8, 14.2, 2.0], 0.5, BLACK);
                    }
                    b.eggshell((29.0, 0.0, -2.0), 4.4, p);
                    b.eggshell((30.0, 0.0, 12.0), 3.8, p);
                    b.eggshell((-27.0, 0.0, 22.0), 4.0, p);
                }
                Make::Gothic => {
                    b.lodge(k, [-30.0, -20.0, -17.0, 8.0], n - 1, false);
                    b.lodge(k, [17.0, -20.0, 30.0, 8.0], n - 1, false);
                    b.turret(k, (0.0, -14.0), 4.6, y + 8.0);
                    b.turret(k, (-23.5, 8.0), 4.2, y - 2.0);
                    b.turret(k, (23.5, 8.0), 4.2, y - 2.0);
                    if up {
                        b.turret(k, (-26.0, -26.0), 4.0, y + 3.0);
                    }
                }
                Make::Villa => {
                    b.lodge(k, [-30.0, -16.0, -17.0, 10.0], n, false);
                    b.lodge(k, [17.0, -16.0, 30.0, 4.0], n, false);
                    b.turret(k, (-7.0, -16.0), 4.2, y + 6.0);
                }
                Make::Copper => {
                    b.lodge(k, [-30.0, -16.0, -17.0, 10.0], 1, false);
                    b.lodge(k, [-6.0, -20.0, 6.0, -9.0], n, true);
                    b.turret(k, (-28.0, -28.0), 4.6, y + 2.0);
                    if up {
                        b.turret(k, (26.0, -26.0), 4.4, y + 4.0);
                    }
                }
                Make::Chalet => {
                    b.lodge(k, [-26.0, -22.0, -9.0, 2.0], n, false);
                    for x in [-14.0, 10.0] {
                        chimney(&mut b, x, -24.0, y + 2.0, y + 9.5, STONE);
                    }
                    for (y, x0, x1, z) in
                        [(FOOT + STOREY, -8.0, 26.0, -13.5), (FOOT + 2.0 * STOREY, -8.0, 26.0, -13.5), (FOOT + STOREY, -26.0, -9.0, 2.0)]
                    {
                        b.cuboid([x0, y - 0.2, z], [x1, y, z + 1.8], WOOD);
                        b.cuboid([x0, y, z + 1.6], [x1, y + 1.0, z + 1.8], p.trim);
                        b.window_box([(x0 + x1) * 0.5, y + 1.0, z + 2.0], 0, x1 - x0 - 1.0, RED);
                    }
                    if up {
                        b.turret(k, (-5.5, 0.0), 3.4, y);
                        b.turret(k, (28.0, -15.0), 3.4, y + 4.0);
                    }
                }
                Make::Snow => {
                    for x in [-18.0, 0.0, 18.0] {
                        b.lodge(k, [x - 5.0, -20.0, x + 5.0, -10.0], n, x == 0.0);
                    }
                    // glass igloos in the snow
                    for (x, z) in [(-24.0, 4.0), (-12.0, 10.0), (12.0, 10.0), (24.0, 4.0), (-20.0, 20.0), (20.0, 20.0)] {
                        b.drum((x, z), 0.0, 3.6, 0.8, 3.5, SNOW);
                        b.glass = true;
                        b.dome((x, z), 0.8, 3.4, 2.6, rgb(150, 214, 236));
                        b.glass = false;
                        for i in 0..4 {
                            let (s, c) = (FRAC_PI_4 * i as f32).sin_cos();
                            let q: Vec<V> = (0..=8)
                                .map(|j| (PI * j as f32 / 8.0).sin_cos())
                                .map(|(h, a)| [x + c * a * 3.45, 0.8 + h * 2.65, z + s * a * 3.45])
                                .collect();
                            for w in q.windows(2) {
                                rod(&mut b.v, w[0], w[1], 0.08, 0.08, 4, WHITE);
                            }
                        }
                    }
                    b.fire_bowl(0.0, 14.0, BLACK);
                    if up {
                        b.turret(k, (30.0, -22.0), 3.0, y);
                    }
                }
                _ => {
                    // galleries on every floor along the front, with flowers on their rails
                    let z = -10.0;
                    for s in 0..=n {
                        let y = FOOT + STOREY * s as f32;
                        b.cuboid([-27.0, y - 0.3, -13.5], [27.0, y, z], if s == 0 { k.pave } else { WHITE });
                        if s < n {
                            for i in 0..=12 {
                                let x = -26.6 + 53.2 * i as f32 / 12.0;
                                b.cuboid([x - 0.2, y, z - 0.5], [x + 0.2, y + STOREY, z - 0.1], WHITE);
                            }
                            if s > 0 {
                                b.railing(&rect(-26.8, -13.0, 26.8, z - 0.2), y, 4.0, Some(0), WHITE);
                                if k.make == Make::Gallery {
                                    for i in 0..18 {
                                        b.bud([-25.5 + 3.0 * i as f32, y + 1.1, z], 0.6, if i % 2 == 0 { PINK } else { LEAF });
                                    }
                                }
                            }
                        }
                    }
                    let y = FOOT + STOREY * n as f32;
                    b.slope(
                        [-27.6, y, z + 0.6],
                        [27.6, y, z + 0.6],
                        [27.6, y + 1.8, -14.4],
                        [-27.6, y + 1.8, -14.4],
                        [0.0, -9.0, -14.0],
                        p.roof,
                    );
                    if k.make == Make::Tin || up {
                        for x in [-22.0, 22.0] {
                            let q = [x - 3.0, -15.0, x + 3.0, -9.6];
                            b.rooms(q, y - 0.4, 1, 3.4, 2.4, p);
                            b.rect_roof(q[0], q[1], q[2], q[3], y + 3.0, 3.4, 0.9, Roof::Hip, &Palette { roof: rgb(166, 180, 190), ..*p });
                        }
                    }
                    for x in [-12.0, 12.0] {
                        chimney(&mut b, x, -24.0, y + 2.0, y + 9.0, rgb(158, 72, 46));
                    }
                }
            }
            if !matches!(k.make, Make::Gothic | Make::Snow) {
                pool(&mut b, (0.0, 9.0), (10.0, 6.0), k.p.stone);
            } else if k.make == Make::Gothic {
                b.join(pumpkin(&k.look), (-5.0, 20.0), 0.0, 0.5);
                b.join(pumpkin(&k.look), (6.0, 22.0), 0.3, 0.36);
            }
        }
    }
    if !matches!(k.make, Make::Pods | Make::Candy | Make::Gothic | Make::Snow) {
        for (i, (x, z)) in [(-13.0, 6.0), (-13.0, 14.0), (13.0, 14.0), (13.5, 21.0), (-9.0, 21.0), (8.0, 19.0)].into_iter().enumerate() {
            b.table(k, x, 0.0, z, i);
        }
    }
    for (x, z, h) in [(-36.0, -32.0, 14.0), (36.0, -31.0, 15.0), (-36.0, 30.0, 11.0), (36.0, 29.0, 12.0)] {
        b.plant(k, x, z, h);
    }
    for x in [-5.0, 5.0] {
        b.light(k, x, 32.5, 4.4);
    }
    b
}

/// A boat, its bow to +z: with a mast and a sail, or a plain one.
fn boat(hull: Rgb, sail: Option<[Rgb; 2]>) -> Build {
    let mut b = Build::default();
    let n = 8;
    // the hull: ribs from stern to bow
    let rib = |t: f32| {
        let w = 1.25 * (1.0 - t.powi(3)) * (0.75 + 0.25 * (t * 4.0).min(1.0));
        let (z, y) = (-2.8 + 6.2 * t, 0.75 + 0.45 * t * t);
        [[-w, y, z], [-w * 0.55, -0.3, z], [w * 0.55, -0.3, z], [w, y, z]]
    };
    for i in 0..n {
        let (p, q) = (rib(i as f32 / n as f32), rib((i + 1) as f32 / n as f32));
        for j in 0..3 {
            b.poly(&[p[j], p[j + 1], q[j + 1], q[j]], [0.0, 1.2, p[0][2]], if j == 1 { scale(hull, 0.7) } else { hull });
        }
        let y = 0.45;
        b.poly(
            &[[p[0][0] * 0.9, y, p[0][2]], [p[3][0] * 0.9, y, p[0][2]], [q[3][0] * 0.9, y, q[0][2]], [q[0][0] * 0.9, y, q[0][2]]],
            [0.0, -5.0, 0.0],
            WOOD,
        );
    }
    let s = rib(0.0);
    b.poly(&s, [0.0, 0.0, 3.0], hull);
    for z in [-1.4, 0.4] {
        b.cuboid([-1.0, 0.6, z - 0.2], [1.0, 0.72, z + 0.2], WOOD);
    }
    if let Some(cols) = sail {
        rod(&mut b.v, [0.0, 0.4, 0.6], [0.0, 8.4, 0.6], 0.09, 0.05, 6, WOOD);
        rod(&mut b.v, [0.0, 1.5, 0.6], [0.0, 1.4, -2.6], 0.06, 0.05, 5, WOOD);
        let n = 6;
        for i in 0..n {
            let q = |i: usize| (1.6 + 6.4 * i as f32 / n as f32, 3.0 * (1.0 - i as f32 / n as f32));
            let ((y0, w0), (y1, w1)) = (q(i), q(i + 1));
            b.sheet(&[[0.0, y0, 0.45], [0.25, y0, 0.45 - w0], [0.2, y1, 0.45 - w1], [0.0, y1, 0.45]], cols[i % 2]);
        }
        b.sheet(&[[0.0, 7.2, 0.75], [0.0, 1.3, 3.2], [0.2, 1.4, 0.9]], cols[0]);
    }
    b
}

/// The longship: shields along its side, a dragon at its bow and a striped sail.
fn longship() -> Build {
    let mut b = Build::default();
    b.join(boat(rgb(150, 92, 48), None), (0.0, 0.0), 0.0, 1.7);
    let neck = rgb(120, 72, 40);
    b.chain(&[([0.0, 1.6, 5.4], 0.4), ([0.0, 3.0, 6.4], 0.34), ([0.0, 4.4, 6.2], 0.34), ([0.0, 4.5, 7.2], 0.14)], neck);
    b.chain(&[([0.0, 1.2, -4.6], 0.4), ([0.0, 3.0, -5.6], 0.24), ([0.0, 3.8, -5.0], 0.12)], neck);
    for i in 0..5 {
        for s in [-1.0, 1.0] {
            let c = [s * 2.05, 1.2, -3.2 + 1.3 * i as f32];
            lathe(&mut b.v, c, [s, 0.0, 0.0], &[(0.0, 0.55), (0.14, 0.45), (0.2, 0.0)], 12, |_, _| [RED, YELLOW, BLUE][i % 3]);
        }
    }
    rod(&mut b.v, [0.0, 0.6, 0.0], [0.0, 8.6, 0.0], 0.15, 0.1, 6, WOOD);
    rod(&mut b.v, [-3.2, 7.8, 0.1], [3.2, 7.8, 0.1], 0.1, 0.1, 5, WOOD);
    for i in 0..6 {
        let (x0, x1) = (-3.0 + i as f32, -2.0 + i as f32);
        b.sheet(&[[x0, 7.7, 0.1], [x1, 7.7, 0.1], [x1, 4.6, 1.0], [x0, 4.6, 1.0]], if i % 2 == 0 { RED } else { WHITE });
        b.sheet(&[[x0, 4.6, 1.0], [x1, 4.6, 1.0], [x1, 2.8, 0.5], [x0, 2.8, 0.5]], if i % 2 == 0 { RED } else { WHITE });
    }
    b
}

fn marina(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let mut k = *k;
    if k.make == Make::Tin {
        k.p.roof = k.p.trim;
    }
    if k.make == Make::Candy {
        k.p.roof = rgb(150, 226, 200);
    }
    let k = &k;
    let p = &k.p;
    let stone = matches!(k.make, Make::Nile | Make::Villa | Make::Straw);
    // the landing stage and its two arms
    let y = 0.9;
    let arms: [[f32; 4]; 3] = [[-19.0, -20.0, 12.0, -5.0], [-19.0, -5.0, -14.5, 19.0], [8.0, -5.0, 12.0, 13.0]];
    for r in arms {
        b.cuboid([r[0], y - if stone { 2.6 } else { 0.35 }, r[1]], [r[2], y, r[3]], k.deck);
        let (nx, nz) = (((r[2] - r[0]) / 4.0) as usize, ((r[3] - r[1]) / 4.0) as usize);
        if !stone {
            let mut z = r[1];
            while z < r[3] {
                b.pad(r[0], z, r[2], z + 0.08, y + 0.02, scale(k.deck, 0.7));
                z += 1.0;
            }
            let post = match k.make {
                Make::Tiles => RED,
                Make::Gothic => rgb(72, 58, 62),
                Make::Snow | Make::Tin | Make::Gallery => WHITE,
                Make::Pods => STEEL,
                Make::Scales => rgb(246, 238, 218),
                _ => WOOD,
            };
            for i in 0..=nx {
                for j in 0..=nz {
                    if i > 0 && i < nx && j > 0 && j < nz {
                        continue;
                    }
                    let (x, z) = (r[0] + (r[2] - r[0]) * i as f32 / nx as f32, r[1] + (r[3] - r[1]) * j as f32 / nz as f32);
                    b.drum((x, z), -1.6, 0.24, y + 0.7, 0.24, post);
                }
            }
        }
    }
    let mut h = Build::default();
    let r = [-9.5, -18.0, 3.5, -8.0];
    let eaves = h.lodge(k, r, if matches!(k.make, Make::Villa | Make::Gothic) || (up && k.make != Make::Thatch) { 2 } else { 1 }, true);
    match k.make {
        Make::Gothic => h.turret(k, (-9.0, -17.0), 2.2, eaves + 3.0),
        Make::Candy => h.turret(k, (4.0, -17.0), 2.2, eaves + 3.0),
        Make::Villa => h.turret(k, (4.5, -17.0), 2.4, 13.4),
        Make::Pods => {
            h.lodge(k, [3.5, -19.5, 10.5, -12.5], 1, false);
        }
        Make::Straw if up => h.turret(k, (6.6, -16.0), 2.4, 10.0),
        Make::Copper if up => h.turret(k, (6.6, -15.0), 2.4, 8.0),
        Make::Straw | Make::Copper | Make::Nile => {
            h.awning(&rect(r[0], r[1], r[2], r[3]), 2, 9.0, 4.4, 2.6, 1.1, &Palette { awning: RED, ..*p })
        }
        Make::Snow => {
            let red = Kit { p: Palette { wall: rgb(178, 44, 36), style: 2, ..*p }, ..*k };
            h.lodge(&red, [4.8, -18.0, 11.0, -11.0], 1, false);
        }
        _ => {}
    }
    b.join_at(h, [0.0, y - 0.2, 0.0], 0.0, 1.0);
    b.table(k, 6.5, y, -8.0, 0);
    // what is moored between the arms
    let sail = |a: Rgb| Some([a, WHITE]);
    match k.make {
        Make::Snow => {
            b.join(longship(), (-3.0, 5.0), 0.15, 1.0);
            b.join(boat(WHITE, None), (16.0, 6.0), 0.0, 1.0);
        }
        Make::Pods => {
            for (x, z, col) in [(-6.0, 4.0, p.trim), (16.5, 5.0, YELLOW)] {
                // craft that hover
                b.egg([x, 0.4, z], [2.0, 0.6, 3.2], rgb(70, 74, 84));
                b.egg([x, 1.2, z], [1.8, 0.8, 3.0], col);
                b.glass = true;
                b.egg([x, 2.0, z + 0.4], [1.2, 1.0, 1.4], rgb(110, 190, 236));
                b.glass = false;
                b.drum((x, z - 2.2), 1.6, 0.9, 2.4, 1.0, WHITE);
            }
        }
        Make::Scales => {
            for (x, z, s) in [(-6.0, 4.0, 1.0), (16.0, 4.0, 0.85)] {
                // a pedal boat with a long neck
                let blue = rgb(120, 200, 216);
                b.egg([x, 0.4, z], [1.9 * s, 1.0 * s, 3.2 * s], blue);
                b.chain(
                    &[([x, 0.8, z + 2.2 * s], 0.7 * s), ([x, 3.0 * s, z + 3.4 * s], 0.42 * s), ([x, 4.6 * s, z + 3.2 * s], 0.36 * s)],
                    blue,
                );
                b.egg([x, 4.8 * s, z + 3.7 * s], [0.45 * s, 0.4 * s, 0.9 * s], blue);
                b.cuboid([x - 1.1 * s, 1.1 * s, z - 1.2 * s], [x + 1.1 * s, 2.2 * s, z - 0.8 * s], p.trim);
                b.cuboid([x - 1.1 * s, 1.0 * s, z - 1.0 * s], [x + 1.1 * s, 1.3 * s, z + 0.4 * s], p.trim);
            }
        }
        _ => {
            let (one, two, hull) = match k.make {
                Make::Chalet => (sail(RED), None, WHITE),
                Make::Nile => (sail(RED), sail(p.awning), rgb(170, 88, 44)),
                Make::Villa => (sail(BLUE), Some([WHITE, WHITE]), WHITE),
                Make::Candy => (sail(PINK), sail(rgb(150, 226, 200)), rgb(250, 160, 200)),
                Make::Gothic => (Some([rgb(60, 52, 66); 2]), None, rgb(58, 48, 56)),
                Make::Copper => (Some([rgb(60, 160, 150), rgb(60, 160, 150)]), None, rgb(120, 78, 50)),
                Make::Gallery => (None, None, rgb(46, 110, 70)),
                _ => (None, None, if k.make == Make::Tin { WHITE } else { rgb(158, 100, 58) }),
            };
            b.join(boat(hull, one), (-7.0, 4.0), 0.12, 1.15);
            b.join(boat(hull, two), (3.4, 5.0), -0.1, 1.0);
            b.join(boat(if k.make == Make::Chalet { BLUE } else { hull }, None), (16.0, 5.0), 0.05, 0.95);
        }
    }
    if up {
        b.join(boat(WHITE, None), (-3.0, 14.0), 0.5, 0.9);
    }
    b.light(k, -16.8, 18.0, 3.6);
    b.light(k, 10.0, 12.2, 3.6);
    if stone || k.make == Make::Chalet {
        b.plant(k, -16.0, -17.0, 9.0);
    }
    b
}

/// A light aeroplane, its nose to +z.
fn plane(body: Rgb, wing: Rgb) -> Build {
    let mut b = Build::default();
    b.chain(&[([0.0, 1.5, 3.0], 0.62), ([0.0, 1.6, 0.6], 0.78), ([0.0, 1.7, -4.2], 0.22)], body);
    b.glass = true;
    b.egg([0.0, 2.2, 0.8], [0.6, 0.5, 1.1], rgb(120, 170, 200));
    b.glass = false;
    for s in [-1.0_f32, 1.0] {
        let (x0, x1) = (s * 0.3, s * 4.4);
        b.cuboid([x0.min(x1), 2.7, 0.2], [x0.max(x1), 2.86, 1.8], body);
        let t = s * 6.0;
        b.cuboid([x1.min(t), 2.7, 0.2], [x1.max(t), 2.86, 1.8], wing);
        rod(&mut b.v, [s * 0.6, 1.3, 1.0], [s * 3.2, 2.7, 1.0], 0.06, 0.06, 5, body);
        rod(&mut b.v, [s * 0.4, 1.0, 1.2], [s * 1.1, 0.4, 1.2], 0.08, 0.08, 5, STEEL);
        lathe(&mut b.v, [s * 1.0, 0.4, 1.2], X, &[(0.0, 0.0), (0.0, 0.4), (0.25, 0.4), (0.25, 0.0)], 12, |_, _| BLACK);
    }
    b.cuboid([-2.0, 1.8, -4.4], [2.0, 1.9, -3.4], wing);
    b.sheet(&[[0.0, 1.8, -4.6], [0.0, 1.8, -3.2], [0.0, 3.3, -4.2], [0.0, 3.3, -4.8]], wing);
    b.ball([0.0, 1.5, 3.7], 0.25, BLACK);
    b.cuboid([-1.1, 1.42, 3.62], [1.1, 1.6, 3.68], BLACK);
    b
}

fn airstrip(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    // the runway along the front, its lines and lamps, and the apron
    let e = 66.0;
    let (z0, z1) = (8.0, 26.0);
    let mid = (z0 + z1) * 0.5;
    let edge = match k.make {
        Make::Tin => rgb(190, 84, 44),
        Make::Snow => SNOW,
        Make::Candy => WHITE,
        Make::Pods => rgb(196, 200, 210),
        _ => scale(k.strip, 1.25),
    };
    b.pad(-e, z0 - 1.6, e, z1 + 1.6, 0.04, edge);
    b.pad(-e + 1.6, z0, e - 1.6, z1, 0.07, k.strip);
    b.pad(-34.0, -38.0, 34.0, z0 - 1.6, 0.05, k.pave);
    b.pad(-8.0, z0 - 1.7, 8.0, z0, 0.08, k.strip);
    let line = if k.make == Make::Snow { rgb(70, 70, 82) } else { WHITE };
    let mut x = -54.0;
    while x < 52.0 {
        b.pad(x, mid - 0.3, x + 5.0, mid + 0.3, 0.1, line);
        x += 9.6;
    }
    for x in [-63.0, 57.0] {
        for i in 0..7 {
            let z = z0 + 1.2 + 2.4 * i as f32;
            b.pad(x, z, x + 6.0, z + 1.3, 0.1, line);
        }
    }
    for i in 0..14 {
        let x = -62.0 + 124.0 * i as f32 / 13.0;
        for z in [z0 - 1.0, z1 + 1.0] {
            if z < z1 && x.abs() < 9.0 {
                continue;
            }
            b.drum((x, z), 0.0, 0.16, 0.5, 0.16, STEEL);
            b.glass = true;
            b.bud([x, 0.7, z], 0.36, if k.make == Make::Candy { SWEETS[i % 5] } else { LAMP });
            b.glass = false;
        }
        b.bush(k, (x + 3.0, z1 + 4.0), i);
        if x.abs() > 38.0 {
            b.bush(k, (x, z0 - 4.6), i + 1);
        }
    }
    // the terminal and the control tower
    if k.make == Make::Pods {
        b.lodge(k, [-8.0, -38.0, 8.0, -22.0], 1, true);
        b.lodge(k, [-22.0, -35.0, -8.0, -27.0], 1, false);
        b.lodge(k, [8.0, -35.0, 22.0, -27.0], 1, false);
    } else {
        let y = b.lodge(k, [-17.0, -38.0, 17.0, -26.0], 1, true);
        match k.make {
            Make::Gothic | Make::Candy | Make::Copper | Make::Chalet => {
                b.lodge(k, [-5.5, -34.0, 5.5, -22.0], 1, true);
            }
            Make::Nile | Make::Gallery | Make::Tin | Make::Snow => b.porch(-17.0, 17.0, -26.0, -22.8, 3.9, WHITE, k.p.roof),
            Make::Villa | Make::Straw => b.awning(&rect(-17.0, -38.0, 17.0, -26.0), 2, 22.0, 4.4, 2.8, 1.2, &k.p),
            _ => {}
        }
        if up && !matches!(k.make, Make::Scales | Make::Thatch) {
            let r = [-8.0, -36.0, 8.0, -28.0];
            b.rooms(r, y + 1.0, 1, 4.6, 3.0, &k.p);
            b.top(k, r, y + 5.6);
        }
    }
    b.turret(k, (-27.0, -28.0), 3.4, 14.0);
    if matches!(k.make, Make::Nile | Make::Gallery | Make::Snow | Make::Tin) {
        // an arched hangar at the other end
        let band = k.p;
        b.barrel(29.0, -38.0, -22.0, 0.6, 7.6, band.trim, rgb(62, 60, 62), |j| match k.make {
            Make::Nile => [rgb(236, 204, 146), band.awning, rgb(202, 96, 52)][j % 3],
            Make::Snow => SNOW,
            _ => [rgb(166, 180, 190), rgb(150, 164, 176)][j % 2],
        });
    }
    // the aeroplanes
    let (body, wing) = match k.make {
        Make::Gothic => (rgb(54, 46, 70), rgb(112, 54, 160)),
        Make::Gallery => (YELLOW, RED),
        Make::Scales => (rgb(248, 240, 220), rgb(110, 180, 220)),
        Make::Candy => (PINK, YELLOW),
        Make::Nile => (WHITE, BLUE),
        _ => (WHITE, RED),
    };
    if k.make == Make::Pods {
        // a shuttle
        for (x, col) in [(-12.0, k.p.trim), (14.0, k.p.roof)].into_iter().take(if up { 2 } else { 1 }) {
            b.chain(&[([x, 2.0, 2.0], 0.5), ([x, 2.2, -1.0], 1.3), ([x, 2.4, -8.0], 1.5)], WHITE);
            for s in [-1.0, 1.0] {
                b.sheet(&[[x + s * 1.0, 1.6, -1.0], [x + s * 5.4, 1.4, -8.0], [x + s * 1.0, 1.6, -9.0]], col);
                rod(&mut b.v, [x + s * 0.8, 2.4, -8.4], [x + s * 0.8, 2.4, -9.8], 0.5, 0.7, 8, STEEL);
                rod(&mut b.v, [x + s * 1.2, 0.0, -6.0], [x + s * 1.0, 1.4, -6.0], 0.16, 0.16, 5, STEEL);
            }
            rod(&mut b.v, [x, 0.0, -0.6], [x, 1.4, -0.6], 0.16, 0.16, 5, STEEL);
            b.sheet(&[[x, 3.6, -5.6], [x, 6.4, -8.8], [x, 6.4, -9.8], [x, 3.6, -9.0]], col);
            b.glass = true;
            b.egg([x, 2.9, -0.4], [0.7, 0.5, 1.0], rgb(110, 190, 236));
            b.glass = false;
        }
    } else {
        b.join(plane(body, wing), (-13.0, -4.0), 0.7, 1.2);
        if up {
            b.join(plane(body, if wing == RED { BLUE } else { wing }), (13.0, -5.0), -0.6, 1.2);
        }
    }
    // the windsock
    rod(&mut b.v, [31.0, 0.0, -2.0], [31.0, 7.0, -2.0], 0.12, 0.1, 6, WHITE);
    for i in 0..4 {
        let q = |i: usize| ([31.2 + 0.9 * i as f32, 6.7 - 0.15 * i as f32, -2.0], 0.55 - 0.09 * i as f32);
        let ((a, ra), (c, rc)) = (q(i), q(i + 1));
        rod(&mut b.v, a, c, ra, rc, 9, if i % 2 == 0 { rgb(240, 120, 30) } else { WHITE });
    }
    for (x, z, h) in [(-38.0, -34.0, 13.0), (42.0, -32.0, 12.0), (-44.0, -14.0, 10.0), (44.0, -10.0, 11.0)] {
        b.plant(k, x, z, h);
    }
    b
}

/// A home: one of the world's own houses, its size, its walls and its garden by its place.
fn home(k: &Kit, place: usize) -> Build {
    let mut b = Build::default();
    let mut k = *k;
    // (walls by place: the world's own, and three neighbours')
    let tint = match k.make {
        Make::Gothic => [k.p.wall, rgb(104, 118, 126), rgb(140, 110, 130), rgb(118, 108, 100)],
        Make::Candy => [k.p.wall, rgb(255, 224, 180), rgb(250, 190, 214), rgb(190, 236, 214)],
        Make::Snow => [k.p.wall, rgb(178, 44, 36), rgb(226, 178, 84), rgb(74, 110, 140)],
        Make::Villa => [k.p.wall, rgb(248, 240, 224), rgb(238, 178, 140), rgb(250, 224, 160)],
        Make::Gallery => [k.p.wall, rgb(178, 206, 214), rgb(246, 224, 160), rgb(200, 216, 180)],
        Make::Tin => [k.p.wall, rgb(214, 226, 220), rgb(226, 196, 150), rgb(236, 236, 226)],
        Make::Pods => [k.p.wall; 4],
        _ => [1.0, 0.93, 1.05, 0.97].map(|s| scale(k.p.wall, s).map(|c| c.min(1.0))),
    };
    k.p.wall = tint[place % 4];
    if k.make == Make::Tin && place % 2 == 1 {
        k.p.roof = k.p.trim;
    }
    if k.make == Make::Candy && place % 2 == 1 {
        k.p.roof = rgb(150, 226, 200);
    }
    if k.make == Make::Tiles && place % 2 == 0 {
        k.p.roof = rgb(186, 142, 78);
    }
    let k = &k;
    let p = &k.p;
    b.pad(-1.4, 3.0, 1.4, 17.0, 0.05, k.pave);
    let two = if place < 2 { 2 } else { 1 };
    let r = if place % 2 == 0 { [-7.0, -8.0, 7.0, 2.0] } else { [-6.0, -8.5, 6.0, 2.5] };
    match k.make {
        Make::Thatch => {
            b.hut(&k.look, (-3.4, -2.0), 4.4, 4.0);
            b.hut(&k.look, (4.6, -4.4), 3.6, 3.6);
            if two == 2 {
                b.hut(&k.look, (7.6, 3.0), 2.6, 3.2);
            }
        }
        Make::Pods => {
            b.lodge(k, [-5.5, -8.5, 5.5, 2.5], 1, true);
            b.lodge(k, [-12.0, -8.0, -6.0, 1.0], 1, false);
        }
        Make::Scales => {
            b.lodge(k, r, 1, true);
            b.eggshell((-11.0, 0.0, 3.0), 2.8, p);
            if two == 2 {
                b.eggshell((11.0, 0.0, 0.0), 2.2, p);
            }
        }
        Make::Gothic | Make::Candy => {
            b.lodge(k, [-7.0, -8.0, 1.0, 2.5], 2, true);
            b.lodge(k, [1.0, -7.5, 7.5, -1.0], two, false);
            b.turret(k, (4.2, 0.4), 2.3, 7.6);
        }
        Make::Nile => {
            let y = b.lodge(k, r, 1, true);
            let q = if place % 2 == 0 { [-6.0, -7.4, 0.0, -2.0] } else { [0.0, -7.4, 5.4, -2.0] };
            b.rooms(q, y + 0.7, 1, 3.8, 2.6, p);
            b.top(k, q, y + 4.5);
            let c = rect(r[0], r[1], r[2], r[3]);
            b.awning(&c, 2, 5.4, 4.2, 2.4, 1.0, p);
            for i in 0..10 {
                // the stair up the side
                b.cuboid([r[2], 0.0, 1.6 - 0.8 * i as f32], [r[2] + 1.6, 0.5 * (i + 1) as f32, 2.4 - 0.8 * i as f32], p.wall);
            }
        }
        _ => {
            let y = b.lodge(k, r, two, true);
            match k.make {
                Make::Gallery | Make::Tin | Make::Snow => {
                    b.porch(r[0], r[2], r[3], r[3] + 2.8, 3.7, WHITE, p.roof);
                    if k.make == Make::Gallery {
                        for x in [-3.2, 3.2] {
                            b.dormer(k, [x, y + 0.8, r[3] - 0.8]);
                        }
                    }
                }
                Make::Villa => {
                    b.lodge(k, [r[2] - 1.0, -3.0, r[2] + 6.0, 5.0], if two == 2 { 1 } else { 2 }, false);
                }
                Make::Copper => {
                    b.lodge(k, [-3.4, -3.0, 3.4, 5.0], 1, true);
                }
                Make::Chalet => {
                    b.cuboid([r[0], FOOT + STOREY - 0.3, r[3]], [r[2], FOOT + STOREY - 0.1, r[3] + 1.4], WOOD);
                    b.cuboid([r[0], FOOT + STOREY - 0.1, r[3] + 1.2], [r[2], FOOT + STOREY + 0.8, r[3] + 1.4], p.trim);
                    b.window_box([0.0, FOOT + STOREY + 0.8, r[3] + 1.6], 0, r[2] - r[0] - 0.6, RED);
                }
                Make::Straw => {
                    let q = [r[0] - 5.0, -2.0, r[0] + 1.0, 4.0];
                    b.lodge(k, q, 1, false);
                }
                _ => {}
            }
            if !matches!(k.make, Make::Tiles | Make::Straw) {
                chimney(
                    &mut b,
                    r[2] - 2.6,
                    -5.6,
                    y,
                    y + 5.6,
                    if matches!(k.make, Make::Gallery | Make::Tin | Make::Villa) { rgb(158, 72, 46) } else { p.stone },
                );
            }
        }
    }
    // the garden
    let f = 14.0;
    for i in 0..18 {
        let t = i as f32 / 18.0 * 4.0;
        let (side, u) = (t as usize, t.fract() * 2.0 - 1.0);
        let q = [(u * f, -12.5), (f, u * 13.0 + 1.0), (-u * f, 14.5), (-f, -u * 13.0 + 1.0)][side];
        if q.1 > 14.0 && q.0.abs() < 3.0 {
            continue;
        }
        b.bush(k, q, i + place);
    }
    let s = if place % 2 == 0 { 1.0 } else { -1.0 };
    b.plant(k, s * 13.0, -11.0, 9.0 + place as f32 * 0.8);
    b.plant(k, -s * 13.5, 9.0, 6.0);
    if place != 1 {
        b.table(k, s * 8.0, 0.0, 9.5, place);
    }
    b
}

/// The middle of tile (i, j) of a lot of `n` tiles, in metres from the lot's own middle.
fn tile(n: usize, i: usize, j: usize) -> (f32, f32) {
    let at = |i: usize| (i as f32 + 0.5 - n as f32 * 0.5) * TILE;
    (at(i), at(j))
}

const TILE: f32 = sg_core::terrain::TILE_SIZE / M;

impl Build {
    /// The world's fence or wall along x from `x0` to `x1`, `h` tall.
    fn fence(&mut self, k: &Kit, x0: f32, x1: f32, z: f32, h: f32) {
        let p = &k.p;
        let solid = match k.make {
            Make::Nile | Make::Villa => Some((p.wall, if k.make == Make::Nile { rgb(226, 178, 112) } else { p.roof })),
            Make::Tiles => Some((rgb(176, 152, 96), p.roof)),
            Make::Copper => Some((rgb(98, 62, 44), p.roof)),
            Make::Scales => Some((rgb(206, 128, 62), WHITE)),
            Make::Straw => Some((p.wall, rgb(92, 140, 66))),
            _ => None,
        };
        if let Some((wall, cap)) = solid {
            self.cuboid([x0, 0.0, z - 0.25], [x1, h, z + 0.25], wall);
            self.cuboid([x0 - 0.2, h, z - 0.45], [x1 + 0.2, h + 0.3, z + 0.45], cap);
            for x in [x0, x1] {
                self.cuboid(
                    [x - 0.4, 0.0, z - 0.4],
                    [x + 0.4, h + 0.7, z + 0.4],
                    if k.make == Make::Tiles { RED } else { scale(wall, 1.1) },
                );
            }
            return;
        }
        let (post, rail) = match k.make {
            Make::Gothic => (BLACK, BLACK),
            Make::Pods => (STEEL, rgb(120, 220, 240)),
            Make::Candy => (RED, WHITE),
            _ => (WOOD, scale(WOOD, 1.2)),
        };
        let n = ((x1 - x0) / 2.6).round().max(1.0) as usize;
        for i in 0..=n {
            let x = x0 + (x1 - x0) * i as f32 / n as f32;
            if k.make == Make::Candy {
                self.cane((x, z), 0.0, h, 0.16);
            } else {
                self.cuboid([x - 0.14, 0.0, z - 0.14], [x + 0.14, h + 0.2, z + 0.14], post);
            }
        }
        for y in [0.38, 0.8] {
            self.cuboid([x0, h * y - 0.09, z - 0.06], [x1, h * y + 0.09, z + 0.06], rail);
        }
    }

    /// A distance board: `n` hundred yards, its face to -x.
    fn distance(&mut self, k: &Kit, x: f32, z: f32, n: usize) {
        let p = &k.p;
        let (face, ink) = match k.make {
            Make::Gothic | Make::Straw => (rgb(150, 148, 156), rgb(54, 52, 62)),
            Make::Pods => (rgb(48, 50, 62), YELLOW),
            Make::Tin | Make::Gallery | Make::Snow => (YELLOW, BLACK),
            Make::Thatch | Make::Scales => (rgb(206, 160, 98), rgb(70, 44, 28)),
            _ => (WHITE, RED),
        };
        for s in [-1.0, 1.0] {
            self.cuboid(
                [x - 0.15, 0.0, z + s * 2.3 - 0.15],
                [x + 0.15, 3.9, z + s * 2.3 + 0.15],
                if k.make == Make::Tiles { RED } else { p.trim },
            );
        }
        self.cuboid([x - 0.12, 1.3, z - 2.2], [x + 0.12, 3.6, z + 2.2], face);
        self.cuboid([x - 0.4, 3.75, z - 2.7], [x + 0.4, 4.0, z + 2.7], p.roof);
        // the figures, of seven strokes: top, upper right, lower right, bottom, lower left, upper left, middle
        for (i, d) in [n, 0, 0].into_iter().enumerate() {
            let on: [bool; 7] = match d {
                0 => [true, true, true, true, true, true, false],
                1 => [false, true, true, false, false, false, false],
                2 => [true, true, false, true, true, false, true],
                _ => [true, true, true, true, false, false, true],
            };
            let (c, y) = (z - 1.35 + 1.35 * i as f32, 2.45);
            let strokes = [
                (0.0, 0.75, 0.45, 0.1),
                (0.35, 0.37, 0.1, 0.45),
                (0.35, -0.37, 0.1, 0.45),
                (0.0, -0.75, 0.45, 0.1),
                (-0.35, -0.37, 0.1, 0.45),
                (-0.35, 0.37, 0.1, 0.45),
                (0.0, 0.0, 0.45, 0.1),
            ];
            for (dz, dy, hz, hy) in strokes.into_iter().zip(on).filter_map(|(s, on)| on.then_some(s)) {
                self.cuboid([x - 0.17, y + dy - hy, c + dz - hz], [x - 0.12, y + dy + hy, c + dz + hz], ink);
            }
        }
    }

    /// A roof of the world's kind on posts, over the square of half width `r` round `at`; `y` its eaves.
    fn shelter(&mut self, k: &Kit, at: (f32, f32), r: f32, y: f32) -> f32 {
        let p = &k.p;
        let (x, z) = at;
        let round = matches!(k.make, Make::Gallery | Make::Pods | Make::Thatch | Make::Candy | Make::Copper);
        let post = match k.make {
            Make::Gallery | Make::Pods | Make::Scales | Make::Snow | Make::Tin | Make::Villa => WHITE,
            Make::Nile | Make::Gothic => p.wall,
            Make::Tiles => RED,
            _ => WOOD,
        };
        let feet: Vec<(f32, f32)> =
            if round { ring(x, z, r * 0.92, 8, OCT) } else { rect(x - r * 0.85, z - r * 0.85, x + r * 0.85, z + r * 0.85).to_vec() };
        for &q in &feet {
            if k.make == Make::Candy {
                self.cane(q, 0.2, y, 0.2);
            } else {
                let w = if matches!(k.make, Make::Nile | Make::Villa | Make::Gothic) { 0.5 } else { 0.22 };
                self.cuboid([q.0 - w, 0.2, q.1 - w], [q.0 + w, y, q.1 + w], post);
            }
        }
        match k.make {
            Make::Gallery => {
                self.eaves(at, y, r, 1.0, r * 0.62, p.roof);
                y + r * 0.62
            }
            Make::Pods => {
                self.plated_dome(&k.look, at, r, y + 0.5, p.trim);
                y + r
            }
            Make::Thatch => {
                self.thatch(at, y, r + 1.2, r * 0.8, p.roof);
                y + r * 0.8
            }
            Make::Copper => {
                self.cone(at, y, r + 1.0, r * 0.8, p.roof);
                y + r * 0.8
            }
            Make::Candy => {
                let c = ring(x, z, r + 0.8, 16, 0.0);
                for i in 0..16 {
                    let (a, b) = (c[i], c[(i + 1) % 16]);
                    self.poly(
                        &[[a.0, y, a.1], [b.0, y, b.1], [x, y + r * 0.7, z]],
                        [x, y, z],
                        if i % 2 == 0 { p.roof } else { rgb(150, 232, 204) },
                    );
                    self.bud([a.0, y - 0.1, a.1], 0.45, if i % 2 == 0 { WHITE } else { rgb(150, 232, 204) });
                }
                self.cap(&c, y, false, WHITE);
                self.ball([x, y + r * 0.7 + 0.3, z], 0.6, RED);
                y + r * 0.7
            }
            Make::Scales => {
                self.cap(&ring(x, z, r + 0.6, 20, 0.0), y, false, scale(p.roof, 0.6));
                self.scales(at, y, (r + 0.8, r + 0.7), r * 0.72, p.roof, rgb(230, 130, 50));
                y + r * 0.72
            }
            _ => self.top(k, [x - r, z - r, x + r, z + r], y),
        }
    }

    /// The upgraded putting green's pond, and what stands in it.
    fn pond(&mut self, k: &Kit, (x, z): (f32, f32)) {
        let oval = |rx: f32, rz: f32| -> Vec<(f32, f32)> {
            ring(0.0, 0.0, 1.0, 22, 0.0).into_iter().map(|q| (x + q.0 * rx, z + q.1 * rz)).collect()
        };
        let water = match k.make {
            Make::Gothic => rgb(74, 130, 62),
            Make::Candy => rgb(104, 58, 40),
            Make::Gallery => rgb(82, 104, 76),
            Make::Snow => rgb(186, 222, 240),
            _ => rgb(66, 168, 200),
        };
        self.prism(&oval(8.4, 5.6), 0.0, 0.12, k.pave);
        self.cap(&oval(7.8, 5.0), 0.16, true, water);
        for (i, q) in oval(8.2, 5.4).into_iter().enumerate() {
            let col = match k.make {
                Make::Candy => SWEETS[i % 5],
                Make::Gallery | Make::Tin | Make::Thatch => scale(rgb(186, 104, 76), 0.9 + 0.2 * hash(q.0, q.1)),
                Make::Snow => SNOW,
                _ => scale(STONE, 0.85 + 0.3 * hash(q.0, q.1)),
            };
            let r = 0.55 + 0.2 * hash(q.1, q.0);
            self.egg([q.0, 0.1, q.1], [r * 1.2, r * 0.8, r], col);
        }
        match k.make {
            Make::Scales => self.sauropod((x, z), 7.0, rgb(38, 150, 130)),
            Make::Villa => {
                for (y, r) in [(0.0, 3.4), (1.6, 2.2), (3.0, 1.2)] {
                    self.drum((x, z), y, r * 0.35, y + 1.2, r * 0.3, k.p.wall);
                    self.spun([x, y + 0.9, z], &[(0.0, r * 0.4), (0.5, r), (0.7, r), (0.55, r * 0.85), (0.5, 0.0)], 18, k.p.wall);
                    self.cap(&ring(x, z, r * 0.88, 18, 0.0), y + 1.52, true, water);
                }
            }
            Make::Straw => {
                self.cuboid([x - 2.6, 0.0, z - 2.4], [x + 2.2, 2.2, z + 0.6], k.p.wall);
                self.cuboid([x - 1.8, 2.2, z - 2.2], [x + 1.6, 3.4, z], scale(k.p.wall, 0.92));
                self.cuboid([x - 1.1, 0.2, z + 0.6], [x + 0.7, 2.25, z + 0.85], rgb(220, 240, 246));
                self.ball([x + 2.4, 2.0, z - 1.2], 1.1, LEAF);
            }
            Make::Thatch => {
                // an elephant and her calf at the water
                for (q, s) in [((x - 0.5, z - 1.0), 1.0), ((x - 4.0, z + 1.0), 0.6)] {
                    let g = rgb(140, 134, 134);
                    let v = |dx: f32, y: f32, dz: f32| [q.0 + dx * s, y * s, q.1 + dz * s];
                    self.egg(v(0.0, 2.6, 0.0), [1.9 * s, 1.4 * s, 1.3 * s], g);
                    self.egg(v(2.0, 3.3, 0.0), [0.9 * s, 0.95 * s, 0.8 * s], g);
                    self.chain(&[(v(2.7, 3.2, 0.0), 0.35 * s), (v(3.3, 2.0, 0.0), 0.25 * s), (v(3.4, 0.7, 0.0), 0.15 * s)], g);
                    for d in [-1.0, 1.0] {
                        self.egg(v(1.7, 3.3, d * 0.95), [0.75 * s, 0.9 * s, 0.14 * s], scale(g, 0.9));
                        rod(&mut self.v, v(2.6, 2.8, d * 0.4), v(3.5, 2.4, d * 0.5), 0.1 * s, 0.04 * s, 5, WHITE);
                        for l in [-1.1, 1.1] {
                            self.limb(v(l, 2.2, d * 0.7), v(l, 0.0, d * 0.7), 0.45 * s, 0.4 * s, scale(g, 0.92));
                        }
                    }
                }
            }
            _ => {
                // a humped bridge from end to end
                let (rail, deck) = match k.make {
                    Make::Tiles => (RED, k.deck),
                    Make::Gothic => (BLACK, k.deck),
                    Make::Nile => (rgb(236, 190, 70), k.p.wall),
                    Make::Pods | Make::Gallery | Make::Snow => (WHITE, k.deck),
                    Make::Candy => (WHITE, rgb(240, 194, 104)),
                    _ => (WOOD, k.deck),
                };
                let n = 12;
                let q = |i: usize| {
                    let t = i as f32 / n as f32 * 2.0 - 1.0;
                    (x + t * 8.2, 0.25 + 2.5 * (1.0 - t * t))
                };
                for i in 0..n {
                    let ((ax, ay), (bx, by)) = (q(i), q(i + 1));
                    let mid = [(ax + bx) * 0.5, (ay + by) * 0.5 - 0.1, z];
                    let shade = scale(deck, if i % 2 == 0 { 1.0 } else { 0.92 });
                    self.poly(&[[ax, ay, z - 1.5], [bx, by, z - 1.5], [bx, by, z + 1.5], [ax, ay, z + 1.5]], mid, shade);
                    for s in [-1.5, 1.5] {
                        rod(&mut self.v, [ax, ay - 0.15, z + s], [bx, by - 0.15, z + s], 0.22, 0.22, 5, scale(rail, 0.85));
                        rod(&mut self.v, [ax, ay + 1.1, z + s], [bx, by + 1.1, z + s], 0.1, 0.1, 5, rail);
                        if i > 0 {
                            rod(&mut self.v, [ax, ay - 0.1, z + s], [ax, ay + 1.15, z + s], 0.09, 0.09, 5, rail);
                        }
                    }
                }
                for (i, _) in [q(0), q(n)].iter().enumerate() {
                    let e = q(i * n).0;
                    for s in [-1.5, 1.5] {
                        self.cuboid([e - 0.2, 0.0, z + s - 0.2], [e + 0.2, 1.7, z + s + 0.2], rail);
                        self.bud([e, 1.95, z + s], 0.3, if k.make == Make::Candy { RED } else { GOLD });
                    }
                }
            }
        }
    }
}

/// The driving range, laid as the game lays it (sg_core::objects::driving_range): its shop on the corner tile, a mat with a
/// partition on each other tile of that side, hedges down both edges and a board at 100 and at 200 yards. The flags on its
/// target greens are the game's own.
fn driving_range(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let p = &k.p;
    let n = 5 + up as usize;
    let e = n as f32 * TILE * 0.5;
    // the shop
    let c = tile(n, 0, 0);
    let mut h = Build::default();
    h.pad(-9.5, -9.0, 9.5, 9.0, 0.06, k.pave);
    if k.make == Make::Candy {
        // a pancake with a cherry
        h.drum((0.0, -1.0), 0.0, 5.4, 4.2, 5.4, p.wall);
        h.drum((0.0, -1.0), 4.2, 6.6, 5.0, 7.0, rgb(238, 178, 88));
        h.drum((0.0, -1.0), 5.0, 7.0, 5.9, 6.4, rgb(246, 196, 108));
        h.cuboid([-1.1, 0.0, 4.0], [1.1, 3.0, 4.6], p.trim);
        for x in [-2.8, 2.8] {
            h.cane((x, 4.6), 0.0, 4.2, 0.24);
        }
        if up {
            h.swirl((0.0, -1.0), 5.9, 3.4, [rgb(248, 140, 190), rgb(255, 176, 212)]);
        } else {
            h.ball([0.0, 6.5, -1.0], 0.9, RED);
        }
    } else {
        let y = h.lodge(k, [-6.0, -6.0, 6.0, 4.0], 1, true);
        if !matches!(k.make, Make::Pods | Make::Thatch) {
            h.awning(&rect(-6.0, -6.0, 6.0, 4.0), 2, 7.0, y - 0.6, 2.0, 0.8, p);
        }
        if up {
            h.turret(k, (-7.4, -6.6), 1.7, 8.0);
        }
    }
    for (i, q) in [(-9.0, 8.0), (-9.6, 2.0), (-9.6, -4.0), (-3.0, -9.6), (4.0, -9.6), (9.0, 8.4)].into_iter().enumerate() {
        h.bush(k, q, i);
    }
    b.join(h, c, 0.0, 1.0);
    // the mats
    for j in 1..n {
        let (x, z) = tile(n, 0, j);
        let (w, d) = (9.6, 8.6);
        b.pad(x - w, z - d, x + w, z + d, 0.07, k.deck);
        b.pad(x - w + 1.3, z - d + 1.3, x + w - 1.3, z + d - 1.3, 0.12, k.look.felt);
        let edge = z + d + 0.5;
        b.fence(k, x - w, x + w, edge, if up { 2.6 } else { 1.9 });
        b.bucket((x - w + 0.7, edge - 1.4), k.look.stripe);
        // (the last tee's peg and ball)
        b.ball([x + 3.0, 0.3, z], 0.16, WHITE);
        if up {
            match k.make {
                Make::Nile | Make::Tin | Make::Gallery | Make::Snow => {
                    // a roof over them that slopes to the back
                    let (x0, x1, z0, z1) = (x - w + 0.6, x + w - 0.6, z - 1.5, edge);
                    for (qx, qz, y) in [(x0, z0, 4.6), (x1, z0, 4.6), (x0, z1, 3.8), (x1, z1, 3.8)] {
                        rod(&mut b.v, [qx, 0.0, qz], [qx, y, qz], 0.14, 0.14, 6, if k.make == Make::Nile { GOLD } else { WHITE });
                    }
                    let m = 9;
                    for i in 0..m {
                        let f = |i: usize| x0 - 0.6 + (x1 - x0 + 1.2) * i as f32 / m as f32;
                        let col = match k.make {
                            Make::Nile => [RED, WHITE][i % 2],
                            Make::Snow => scale(SNOW, 1.0 - 0.05 * (i % 2) as f32),
                            _ => scale(rgb(188, 194, 198), 1.0 - 0.08 * (i % 2) as f32),
                        };
                        b.sheet(
                            &[[f(i), 4.75, z0 - 0.8], [f(i + 1), 4.75, z0 - 0.8], [f(i + 1), 3.8, z1 + 0.6], [f(i), 3.8, z1 + 0.6]],
                            col,
                        );
                    }
                }
                Make::Villa => b.table(k, x + w - 2.0, 0.0, edge - 2.4, j),
                _ => b.light(k, x + w - 0.4, edge - 0.6, 4.6),
            }
        }
    }
    // down both edges
    let fenced = matches!(k.make, Make::Gothic | Make::Scales | Make::Thatch | Make::Candy | Make::Straw | Make::Pods);
    for i in 1..n {
        let x = tile(n, i, 0).0;
        for (s, side) in [-1.0, 1.0].into_iter().enumerate() {
            let z = side * (e - 1.6);
            if fenced {
                b.fence(k, x - 10.4, x + 10.4, z, 1.0);
            }
            let step = if fenced { 5.2 } else { 2.6 };
            let m = (TILE / step) as usize;
            for q in 0..m {
                let along = x + (q as f32 + 0.5 - m as f32 * 0.5) * step;
                b.bush(k, (along, z - side * if fenced { 1.0 } else { 0.0 }), q + i + s);
            }
        }
    }
    for (i, j, y) in [(2, 2, 1), (4, 3, 2)] {
        let (x, z) = tile(n, i, j);
        b.distance(k, x, z + 4.0, y);
        b.bush(k, (x + 0.6, z + 1.0), y);
        b.bush(k, (x + 0.6, z + 7.2), y + 1);
    }
    b
}

/// The putting green's shelter, on its corner tile, and the upgraded one's pond. The green and its flags are the game's.
fn putting_green(k: &Kit, up: bool) -> Build {
    let mut b = Build::default();
    let n = 3 + up as usize;
    let c = tile(n, 0, 0);
    let mut h = Build::default();
    let round = matches!(k.make, Make::Gallery | Make::Pods | Make::Thatch | Make::Candy | Make::Copper);
    let floor = match k.make {
        Make::Chalet | Make::Tiles | Make::Gothic | Make::Snow => k.pave,
        Make::Gallery | Make::Tin | Make::Thatch => rgb(178, 92, 66),
        _ => k.pave,
    };
    if round {
        h.prism(&ring(0.0, 0.0, 6.6, 20, 0.0), 0.0, 0.2, floor);
    } else {
        h.cuboid([-6.6, 0.0, -6.6], [6.6, 0.2, 6.6], floor);
    }
    let top = h.shelter(k, (0.0, 0.0), 5.2, 3.9);
    if up {
        match k.make {
            Make::Pods | Make::Candy | Make::Thatch | Make::Straw | Make::Gallery | Make::Copper => {
                // a smaller one on top of it
                let mut s = Build::default();
                let y = match k.make {
                    Make::Candy => {
                        s.swirl((0.0, 0.0), 0.0, 2.6, [rgb(248, 140, 190), rgb(255, 176, 212)]);
                        top - 0.8
                    }
                    Make::Pods => {
                        s.drum((0.0, 0.0), 0.0, 1.0, 1.6, 0.8, WHITE);
                        s.spun([0.0, 1.6, 0.0], &[(0.0, 0.3), (0.5, 1.6), (0.8, 2.1), (0.7, 1.9), (0.5, 0.0)], 16, WHITE);
                        s.bud([0.0, 3.0, 0.0], 0.3, RED);
                        top - 0.2
                    }
                    Make::Straw => {
                        for (i, r) in [2.6, 2.1, 1.6, 1.0].into_iter().enumerate() {
                            s.cuboid([-r, i as f32 * 1.1, -r], [r, i as f32 * 1.1 + 1.0, r], scale(k.p.wall, 1.0 - 0.05 * (i % 2) as f32));
                        }
                        s.spun([0.0, 4.3, 0.0], &[(0.0, 0.7), (0.5, 0.8), (1.6, 0.0)], 8, k.p.wall);
                        top - 2.0
                    }
                    _ => {
                        s.drum((0.0, 0.0), 0.0, 1.8, 1.5, 1.8, k.p.wall);
                        match k.make {
                            Make::Thatch => s.thatch((0.0, 0.0), 1.2, 3.0, 2.4, k.p.roof),
                            Make::Copper => s.cone((0.0, 0.0), 1.2, 2.8, 2.2, k.p.roof),
                            _ => s.eaves((0.0, 0.0), 1.5, 2.0, 0.5, 1.6, k.p.roof),
                        }
                        top - 1.7
                    }
                };
                h.join_at(s, [0.0, y, 0.0], 0.0, 1.0);
            }
            Make::Nile => {
                h.cuboid([-4.0, top, -4.0], [4.0, top + 0.5, 4.0], rgb(40, 84, 190));
                let c = rect(-3.4, -3.4, 3.4, 3.4);
                for i in 0..4 {
                    let (p, q) = (c[i], c[(i + 1) % 4]);
                    h.poly(&[[p.0, top + 0.5, p.1], [q.0, top + 0.5, q.1], [0.0, top + 4.2, 0.0]], [0.0, top, 0.0], GOLD);
                }
            }
            _ => {
                let mut q = *k;
                if k.make == Make::Tin {
                    q.p.roof = RED;
                }
                h.cuboid([-2.0, top - 2.2, -2.0], [2.0, top + 0.6, 2.0], k.p.wall);
                h.top(&q, [-2.2, -2.2, 2.2, 2.2], top + 0.6);
            }
        }
    }
    // a counter with putters and balls, and the shrubs
    h.cuboid([-3.4, 0.2, -3.6], [3.4, 1.3, -2.6], k.p.trim);
    h.cuboid([-3.6, 1.3, -3.8], [3.6, 1.45, -2.4], scale(k.p.trim, 1.25));
    h.bucket((2.6, 3.0), k.look.stripe);
    h.bucket((-2.8, 3.2), k.p.awning);
    for (i, q) in [(-7.6, 5.0), (-8.0, -3.0), (-2.0, -8.0), (5.0, -7.8), (8.0, 3.0), (6.4, 7.8)].into_iter().enumerate() {
        h.bush(k, q, i);
    }
    b.join(h, c, 0.0, 1.0);
    if up {
        b.pond(k, tile(n, 1, 1));
    }
    b
}
