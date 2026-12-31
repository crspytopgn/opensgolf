//! The flower beds of the walk camera close up: the bed's picture lies on the ground, and seen from a few steps away its
//! painted flowers are smears a metre long. So near the eye the flowers stand in it as small models: a plant where the
//! picture shows leaves, a flower of the picture's colour where it shows one, and a stone where it has its edging. What
//! is a flower is read off the bed's own pictures: the texels that change between the newly planted bed (its first frame)
//! and the bed as it is now, so it works for the original's beds and for any world's.
use crate::gfx::Vert;
use crate::walk::METRE as M;
use sg_core::assets::Rgba;

/// Beds nearer than this have their flowers standing in them; over `FADE` before it the painted ones come back.
pub const NEAR: f32 = 34.0 * M;
const FADE: f32 = 10.0 * M;
/// Beds nearer than this have every plant, further ones fewer and simpler.
pub const CLOSE: f32 = 13.0 * M;

/// How much of the painted flowers shows at a distance (0 near the eye .. 1).
pub fn painted(dist: f32) -> f32 {
    ((dist - (NEAR - FADE)) / FADE).clamp(0.0, 1.0)
}

/// What a texel of a bed stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Leaf,
    Flower,
    Stone,
}

/// Something standing in a bed: where in the picture (its middle, in pixels), what, and its colour.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub px: f32,
    pub py: f32,
    pub kind: Kind,
    pub col: [f32; 3],
}

fn hash(a: u32, b: u32, n: u32) -> f32 {
    (crate::fx_light::hash_of(&[a, b, n, 0x6265_6473]) >> 8) as f32 / (1u32 << 24) as f32
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether a colour is a leaf's: green above all.
fn leafy(c: [f32; 3]) -> bool {
    c[1] > c[0] * 1.08 && c[1] > c[2] * 1.15
}

/// What stands in a bed whose picture is `now` and was `first` when it was planted.
pub fn plants(now: &Rgba, first: &Rgba) -> Vec<Plant> {
    let (w, h) = (now.w as i32, now.h as i32);
    let at = |img: &Rgba, x: i32, y: i32| -> Option<[f32; 3]> {
        if x < 0 || y < 0 || x >= img.w as i32 || y >= img.h as i32 {
            return None;
        }
        let i = (y as usize * img.w as usize + x as usize) * 4;
        (img.px[i + 3] > 127).then(|| [0, 1, 2].map(|k| img.px[i + k] as f32 / 255.0))
    };
    // the edging lies along the outline: within this many texels of what is clear (a row counts for two, as the picture is
    // seen from above at a slant)
    let rim = |x: i32, y: i32| [(-3, 0), (3, 0), (0, -2), (0, 2)].iter().any(|&(dx, dy)| at(first, x + dx, y + dy).is_none());
    let mut soil = ([0.0f32; 3], 0.0f32);
    for y in 0..h {
        for x in (0..w).filter(|&x| !rim(x, y)) {
            if let Some(c) = at(first, x, y).filter(|&c| !leafy(c)) {
                (0..3).for_each(|k| soil.0[k] += c[k]);
                soil.1 += 1.0;
            }
        }
    }
    let soil = soil.0.map(|v| v / soil.1.max(1.0));
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let Some(c) = at(now, x, y) else { continue };
            let old = at(first, x, y);
            let changed = old.is_none_or(|o| far(o, c) > 0.12);
            let most = c[0].max(c[1]).max(c[2]);
            let kind = if leafy(c) {
                Kind::Leaf
            } else if changed && most > 0.3 {
                Kind::Flower
            } else if !changed && rim(x, y) && far(c, soil) > 0.2 && most > 0.35 {
                Kind::Stone
            } else {
                continue;
            };
            let plant = Plant { px: x as f32 + 0.5, py: y as f32 + 0.5, kind, col: c };
            // (the leaves a flower hides from above are there still)
            if let Some(o) = old.filter(|&o| kind == Kind::Flower && leafy(o)) {
                out.push(Plant { kind: Kind::Leaf, col: o, ..plant });
            }
            out.push(plant);
        }
    }
    out
}

struct Pen<'a> {
    v: &'a mut Vec<Vert>,
}

impl Pen<'_> {
    /// A triangle with one normal (seen from both sides: the walk camera's pipelines leave neither out).
    fn leaf(&mut self, p: [[f32; 3]; 3], n: [f32; 3], c: [[f32; 3]; 3]) {
        for i in 0..3 {
            let mut q = Vert::new(p[i][0], p[i][1], p[i][2], 0.0, 0.0).col([c[i][0], c[i][1], c[i][2], 1.0]);
            q.normal = n;
            self.v.push(q);
        }
    }
}

/// The plants as models: `ground` gives a texel's place on the ground (its height too), `full` every part of each.
pub fn build(list: &[Plant], ground: impl Fn(f32, f32) -> [f32; 3], full: bool) -> Vec<Vert> {
    let mut v = Vec::with_capacity(list.len() * if full { 100 } else { 30 });
    let mut pen = Pen { v: &mut v };
    for p in list {
        let (a, b) = (p.px as u32, p.py as u32);
        let r = |n: u32| hash(a, b, n);
        // (a row of the picture covers twice the ground a column does, so two stand on it)
        let twice = if p.kind == Kind::Leaf && !full { 1 } else { 2 };
        for t in 0..twice {
            let h = |n: u32| r(n + 20 * t);
            let [x, y, z] = ground(p.px + h(1) - 0.5, p.py + (h(2) - 0.5) * 0.6 + (t as f32 - 0.5) * 0.5);
            let turn = h(3) * std::f32::consts::TAU;
            let dir = |a: f32| (a.cos(), a.sin());
            let shade = |c: [f32; 3], k: f32| c.map(|q| (q * k).min(1.0));
            match p.kind {
                Kind::Stone => {
                    let (e, tall) = ((0.17 + 0.07 * h(4)) * M, (0.2 + 0.08 * h(5)) * M);
                    let c = shade(p.col, 0.9 + 0.2 * h(6));
                    let ring: Vec<[f32; 3]> = (0..5)
                        .map(|i| {
                            let (dx, dz) = dir(turn + i as f32 * std::f32::consts::TAU / 5.0);
                            [x + dx * e, y, z + dz * e]
                        })
                        .collect();
                    for i in 0..5 {
                        let (q, s) = (ring[i], ring[(i + 1) % 5]);
                        let up = |p: [f32; 3]| [x + (p[0] - x) * 0.72, y + tall, z + (p[2] - z) * 0.72];
                        let n = [(q[0] + s[0]) * 0.5 - x, e * 0.3, (q[2] + s[2]) * 0.5 - z];
                        pen.leaf([q, s, up(s)], n, [c; 3]);
                        pen.leaf([q, up(s), up(q)], n, [c; 3]);
                        pen.leaf([up(q), up(s), [x, y + tall * 1.1, z]], [0.0, 1.0, 0.0], [c; 3]);
                    }
                }
                Kind::Leaf => {
                    let tall = (0.22 + 0.16 * h(4)) * M;
                    // (the painted leaves are dark with the shade between them, which here the models make themselves)
                    let c = shade(p.col, 1.25 + 0.3 * h(5));
                    for i in 0..if full { 4 } else { 2 } {
                        let (dx, dz) = dir(turn + i as f32 * 2.2);
                        let (out, wide) = ((0.16 + 0.1 * h(6 + i)) * M, 0.055 * M);
                        let mid = [x + dx * out * 0.5, y + tall * (0.8 + 0.2 * h(10 + i)), z + dz * out * 0.5];
                        let tip = [x + dx * out * 1.3, mid[1] * 0.75 + y * 0.25, z + dz * out * 1.3];
                        let (l, k) = ([mid[0] - dz * wide, mid[1], mid[2] + dx * wide], [mid[0] + dz * wide, mid[1], mid[2] - dx * wide]);
                        pen.leaf([[x, y, z], l, k], [dx * 0.3, 1.0, dz * 0.3], [shade(c, 0.55), c, c]);
                        pen.leaf([l, tip, k], [dx * 0.5, 1.0, dz * 0.5], [c, shade(c, 1.1), c]);
                    }
                }
                Kind::Flower => {
                    let tall = (0.3 + 0.18 * h(4)) * M;
                    // (a further bed's, simpler, are larger, so it keeps its colour)
                    let size = (0.14 + 0.05 * h(5)) * if full { 1.0 } else { 1.55 } * M;
                    // the colour without the shade painted into it
                    let most = p.col[0].max(p.col[1]).max(p.col[2]).max(0.01);
                    let c = shade(p.col, (0.8 + 0.18 * h(6)) / most);
                    let (lx, lz) = ((h(7) - 0.5) * 0.7, (h(8) - 0.5) * 0.7);
                    let head = [x + lx * 0.1 * M, y + tall, z + lz * 0.1 * M];
                    if full {
                        let g = [0.22, 0.42, 0.14];
                        let e = 0.012 * M;
                        pen.leaf([[x - e, y, z], [x + e, y, z], head], [0.0, 1.0, 0.0], [shade(g, 0.6), shade(g, 0.6), g]);
                        let (dx, dz) = dir(turn);
                        let tip = [x + dx * 0.14 * M, y + tall * 0.55, z + dz * 0.14 * M];
                        let wide = 0.04 * M;
                        pen.leaf([[x, y + tall * 0.1, z], [tip[0] - dz * wide, tip[1], tip[2] + dx * wide], tip], [0.0, 1.0, 0.0], [g; 3]);
                    }
                    // the petals round a yellow heart (a dark one in yellow flowers), a shallow cup leaning its own way
                    let petals = if full { 6 } else { 4 };
                    let on = |a: f32, r: f32, up: f32| {
                        let (dx, dz) = dir(turn + a);
                        [head[0] + dx * r, head[1] + up - (dx * lx + dz * lz) * r, head[2] + dz * r]
                    };
                    let step = std::f32::consts::TAU / petals as f32;
                    for i in 0..petals {
                        let a = i as f32 * step;
                        let n = [lx + 0.4 * dir(turn + a).0, 1.0, lz + 0.4 * dir(turn + a).1];
                        let (l, k) = (on(a - step * 0.42, size * 0.8, size * 0.3), on(a + step * 0.42, size * 0.8, size * 0.3));
                        let deep = shade(c, 0.72);
                        pen.leaf([head, l, k], n, [deep, c, c]);
                        if full {
                            pen.leaf([l, on(a, size * 1.12, size * 0.34), k], n, [c, shade(c, 1.08), c]);
                        }
                    }
                    if full {
                        let yellow = c[0] > 0.7 && c[1] > 0.6 && c[2] < 0.45;
                        let heart = if yellow { [0.36, 0.2, 0.08] } else { [0.95, 0.78, 0.2] };
                        for i in 0..3 {
                            let a = i as f32 * 2.0944;
                            pen.leaf(
                                [on(a, size * 0.3, size * 0.16), on(a + 2.0944, size * 0.3, size * 0.16), on(0.0, 0.0, size * 0.34)],
                                [0.0, 1.0, 0.0],
                                [heart; 3],
                            );
                        }
                    }
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(texel: impl Fn(u32, u32) -> [u8; 4]) -> Rgba {
        let mut img = Rgba::new(20, 14);
        for y in 0..14 {
            for x in 0..20 {
                let i = ((y * 20 + x) * 4) as usize;
                img.px[i..i + 4].copy_from_slice(&texel(x, y));
            }
        }
        img
    }

    #[test]
    fn flowers_are_what_came_into_bloom() {
        let (soil, leaf, stone, red) = ([70, 50, 40, 255], [50, 110, 40, 255], [190, 190, 190, 255], [220, 40, 40, 255]);
        let bed = |bloom: bool| {
            picture(move |x, y| match (x, y) {
                (0 | 19, _) | (_, 0 | 13) => stone,
                _ if (x + y) % 3 == 0 => leaf,
                _ if bloom && (x + y) % 3 == 1 => red,
                _ => soil,
            })
        };
        let count = |l: &[Plant], k: Kind| l.iter().filter(|p| p.kind == k).count();
        let (young, now) = (plants(&bed(false), &bed(false)), plants(&bed(true), &bed(false)));
        assert_eq!(count(&young, Kind::Flower), 0);
        assert_eq!(count(&now, Kind::Flower), 72);
        assert_eq!((count(&now, Kind::Stone), count(&now, Kind::Leaf)), (64, 72));
        assert!(now.iter().filter(|p| p.kind == Kind::Flower).all(|p| p.col[0] > p.col[1] * 3.0));
        let at = |x: f32, y: f32| [x * 2.0, 5.0, y * 4.0];
        let (full, few) = (build(&now, at, true), build(&now, at, false));
        assert!(full.len() > few.len() && few.len().is_multiple_of(3) && full.len().is_multiple_of(3));
        // nothing under the ground or as tall as a golfer
        assert!(full.iter().all(|q| q.pos[1] >= 4.99 && q.pos[1] < 5.0 + M));
        assert!(painted(CLOSE) == 0.0 && painted(NEAR) == 1.0);
    }
}
