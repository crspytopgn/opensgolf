//! Curved ground's height steps (`Extras::curves`). In the original a water tile lies at its lowest corner and a tee at its highest
//! corner, so beside higher or lower land the ground steps at the tile's square edge, with a wall there. With curved ground
//! the step follows what is drawn: the curved shore, and the tee's rounded pad. Only the picture's ground changes; the
//! course the golfers play (course.rs) keeps its own heights.

use crate::curves::{Hood, Kind};
use crate::terrain::{Terrain, HEIGHT_STEP, TT_POT_SAND_BUNKER, TT_TEE, TT_WATER_SHALLOW};
use std::collections::HashMap;

/// Pieces a stepped tile's side is cut into.
pub const CUT: usize = 12;
const ROW: usize = CUT + 1;

/// A tile with a step in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The level part's height: water's or a tee's.
    pub flat: f32,
    /// The land's height at the tile's corners: north-west, north-east, south-west, south-east.
    pub land: [f32; 4],
    /// Whether the level part is water.
    pub water: bool,
    /// Above 0 in the level part, at the lattice's points, row by row.
    s: Vec<f32>,
}

/// A piece of a stepped tile's ground: three points of the tile with their heights, and whether it is of the level part.
pub type Piece = ([[f32; 3]; 3], bool);

/// A piece of the step: its two ends in the tile, each with the heights of the level part and of the land, the level part on
/// the left hand going from the first to the second (seen from above, the first coordinate to the right and the second
/// down).
pub type Face = [[f32; 4]; 2];

fn bilinear(c: &[f32; 4], u: f32, v: f32) -> f32 {
    (c[0] * (1.0 - u) + c[1] * u) * (1.0 - v) + (c[2] * (1.0 - u) + c[3] * u) * v
}

/// How far a point of a tee's tile is inside its rounded pad, below 0 outside it.
pub fn tee_pad(u: f32, v: f32) -> f32 {
    let p = |t: f32| ((t - 0.5).abs() - 0.19).max(0.0);
    0.275 - (p(u).powi(2) + p(v).powi(2)).sqrt()
}

impl Step {
    /// Whether the step's tile (x, y) is itself of the level part's kind, not land the water reaches into.
    pub fn flat_tile(&self, t: &Terrain, x: i32, y: i32) -> bool {
        matches!(t.type_at(x, y) as u8, TT_WATER_SHALLOW | TT_TEE)
    }

    pub fn land_at(&self, u: f32, v: f32) -> f32 {
        bilinear(&self.land, u, v)
    }

    /// The ground's height at a point of the tile.
    pub fn height(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (u * CUT as f32, v * CUT as f32);
        let (i, j) = ((x as usize).min(CUT - 1), (y as usize).min(CUT - 1));
        let s = |i: usize, j: usize| self.s[j * ROW + i];
        let c = [s(i, j), s(i + 1, j), s(i, j + 1), s(i + 1, j + 1)];
        if bilinear(&c, x - i as f32, y - j as f32) > 0.0 {
            self.flat
        } else {
            self.land_at(u, v)
        }
    }

    /// The tile's ground and the faces of its step.
    pub fn pieces(&self) -> (Vec<Piece>, Vec<Face>) {
        let (mut top, mut faces) = (Vec::new(), Vec::new());
        let k = 1.0 / CUT as f32;
        let at = |i: usize, j: usize| ([i as f32 * k, j as f32 * k], self.s[j * ROW + i]);
        for j in 0..CUT {
            for i in 0..CUT {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                for t in [[a, b, c], [a, c, d]] {
                    self.cut(t, &mut top, &mut faces);
                }
            }
        }
        (top, faces)
    }

    fn cut(&self, t: [([f32; 2], f32); 3], top: &mut Vec<Piece>, faces: &mut Vec<Face>) {
        let y = |p: [f32; 2], flat: bool| if flat { self.flat } else { self.land_at(p[0], p[1]) };
        let mut ends = Vec::new();
        for flat in [true, false] {
            let mut poly: Vec<[f32; 2]> = Vec::new();
            for i in 0..3 {
                let ((p, s), (q, r)) = (t[i], t[(i + 1) % 3]);
                if (s > 0.0) == flat {
                    poly.push(p);
                }
                if (s > 0.0) != (r > 0.0) {
                    // worked out the same way from both of the triangles that share the side
                    let (p, s, q, r) = if s > 0.0 { (p, s, q, r) } else { (q, r, p, s) };
                    let f = s / (s - r);
                    let m = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
                    poly.push(m);
                    if flat {
                        ends.push((t[i].1 > 0.0, m));
                    }
                }
            }
            for i in 1..poly.len().saturating_sub(1) {
                top.push(([poly[0], poly[i], poly[i + 1]].map(|p| [p[0], y(p, flat), p[1]]), flat));
            }
        }
        if let [a, b] = ends[..] {
            // going round the level part clockwise on the screen, it is left at the one that comes out of it: the face runs
            // the other way
            let (from, to) = if a.0 { (b.1, a.1) } else { (a.1, b.1) };
            if from != to {
                faces.push([from, to].map(|p| [p[0], p[1], self.flat, self.land_at(p[0], p[1])]));
            }
        }
    }
}

/// The tiles of a curved course with a step in them.
pub fn find(t: &Terrain) -> HashMap<usize, Step> {
    let mut out = HashMap::new();
    let ty = |x: i32, y: i32| t.inside(x, y).then(|| t.ty[t.tile_index(x, y)]);
    let level = |ty: u8| matches!(ty, TT_WATER_SHALLOW | TT_TEE | TT_POT_SAND_BUNKER);
    // the land's height at corner (x, y): the highest of the land tiles that meet there, else the course's own. Round a tee
    // a building's level lot counts only where there is no other land: the tee would lie in a pit beside a raised one.
    let corner = |x: i32, y: i32, tee: bool| {
        let of = |dx: i32, dy: i32, lot: bool| {
            let (a, b) = (x - dx, y - dy);
            ty(a, b)
                .filter(|&k| !level(k) && k != 20 && (!tee || matches!(k, 21 | 22) == lot))
                .map(|_| t.tile_levels(a, b)[(dy * 2 + dx) as usize])
        };
        let top = |lot: bool| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter_map(|&(dx, dy)| of(dx, dy, lot)).max();
        top(false).or_else(|| top(true))
    };
    // where only water meets, what land reaches there over the curved shore is as high as the land next to it: a cliff's top
    // runs on level to its edge
    let corner = |x: i32, y: i32, tee: bool| {
        let near = |ds: [(i32, i32); 4]| ds.into_iter().filter_map(|(dx, dy)| corner(x + dx, y + dy, tee)).max();
        let l = corner(x, y, tee)
            .or_else(|| near([(0, -1), (0, 1), (-1, 0), (1, 0)]))
            .or_else(|| near([(-1, -1), (1, -1), (-1, 1), (1, 1)]))
            .unwrap_or_else(|| t.corner_at(x, y));
        l.max(0) as f32 * HEIGHT_STEP
    };
    let mut hoods: HashMap<(i32, i32), Hood> = HashMap::new();
    for y in 0..t.h {
        for x in 0..t.w {
            let i = t.tile_index(x, y);
            let k = t.ty[i];
            if k == 20 {
                continue;
            }
            let own = t.tile_levels(x, y).map(|l| l as f32 * HEIGHT_STEP);
            if k == TT_TEE {
                let land = [corner(x, y, true), corner(x + 1, y, true), corner(x, y + 1, true), corner(x + 1, y + 1, true)];
                if land.iter().all(|&l| l == own[0]) {
                    continue;
                }
                let s = (0..ROW * ROW).map(|i| tee_pad((i % ROW) as f32 / CUT as f32, (i / ROW) as f32 / CUT as f32)).collect();
                out.insert(i, Step { flat: own[0], land, water: false, s });
                continue;
            }
            let wet = |dx: i32, dy: i32| ty(x + dx, y + dy) == Some(TT_WATER_SHALLOW);
            let near = (0..9).filter(|d| wet(d % 3 - 1, d / 3 - 1)).count();
            if near == 0 || near == 9 || k == TT_POT_SAND_BUNKER {
                continue;
            }
            let land = if k == TT_WATER_SHALLOW {
                [corner(x, y, false), corner(x + 1, y, false), corner(x, y + 1, false), corner(x + 1, y + 1, false)]
            } else {
                own
            };
            // the water beside a land tile: that across a side of it, else that at a corner (a pond on high ground has a level
            // of its own)
            let beside = |ds: [(i32, i32); 4]| ds.into_iter().filter(|d| wet(d.0, d.1)).map(|d| t.tile_levels(x + d.0, y + d.1)[0]).min();
            let flat = if k == TT_WATER_SHALLOW {
                own[0]
            } else {
                let level = beside([(0, -1), (0, 1), (-1, 0), (1, 0)]).or_else(|| beside([(-1, -1), (1, -1), (-1, 1), (1, 1)]));
                level.unwrap_or(0) as f32 * HEIGHT_STEP
            };
            if land.iter().all(|&l| l == flat) {
                continue;
            }
            let mut s = Vec::with_capacity(ROW * ROW);
            for j in 0..ROW as i32 {
                for i in 0..ROW as i32 {
                    // a point on a side is worked out from one tile for both
                    let mut p = (x, y);
                    let mut q = (i, j);
                    if i == CUT as i32 && x + 1 < t.w {
                        (p.0, q.0) = (x + 1, 0);
                    }
                    if j == CUT as i32 && y + 1 < t.h {
                        (p.1, q.1) = (y + 1, 0);
                    }
                    let h = hoods.entry(p).or_insert_with(|| Hood::new(ty, p.0, p.1));
                    s.push(h.field_fine(q.0 as f32 / CUT as f32, q.1 as f32 / CUT as f32).lead(Kind::Water));
                }
            }
            out.insert(i, Step { flat, land, water: true, s });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(f: impl Fn(f32, f32) -> f32) -> Step {
        let s = (0..ROW * ROW).map(|i| f((i % ROW) as f32 / CUT as f32, (i / ROW) as f32 / CUT as f32)).collect();
        Step { flat: 0.0, land: [20.0, 40.0, 20.0, 40.0], water: true, s }
    }

    #[test]
    fn the_pieces_cover_the_tile() {
        let st = step(|u, v| 0.35 - ((u - 0.4).powi(2) + (v - 0.5).powi(2)).sqrt());
        let (top, faces) = st.pieces();
        let area = |p: &Piece| {
            let [a, b, c] = p.0;
            ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() * 0.5
        };
        let (all, low): (f32, f32) = (top.iter().map(area).sum(), top.iter().filter(|p| p.1).map(area).sum());
        assert!((all - 1.0).abs() < 1e-3, "{all}");
        assert!((low - 0.385).abs() < 0.02, "{low}");
        // the faces close round the level part, which is on their left
        let mut sum = [0.0f32; 2];
        for f in &faces {
            let d = [f[1][0] - f[0][0], f[1][1] - f[0][1]];
            sum = [sum[0] + d[0], sum[1] + d[1]];
            let m = [(f[0][0] + f[1][0]) * 0.5, (f[0][1] + f[1][1]) * 0.5];
            let left = [d[1], -d[0]];
            assert!(left[0] * (0.4 - m[0]) + left[1] * (0.5 - m[1]) > 0.0, "{f:?}");
            assert_eq!(f[0][2], 0.0);
            assert!((f[0][3] - st.land_at(f[0][0], f[0][1])).abs() < 1e-4);
        }
        assert!(sum[0].abs() < 1e-4 && sum[1].abs() < 1e-4 && faces.len() > 20);
        assert_eq!(st.height(0.4, 0.5), 0.0);
        assert_eq!(st.height(0.95, 0.5), 39.0);
    }
}
