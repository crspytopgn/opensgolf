//! Drawing Curved ground's height steps (sg_core::steps): the stepped tiles' own ground, and the walls along the curved
//! shores and round the tees' pads in place of the square ones, with the original's wall pictures running along them.

use crate::app::{App, EDGE_NORMALS};
use crate::gfx::Vert;
use sg_core::terrain::{Terrain, TileTri, Vertex, HEIGHT_STEP, TILE_SIZE};
use std::collections::HashMap;

/// Whether the wall between two tiles side by side is made here: one of them has a step of its own.
pub fn step_curves(t: &Terrain, a: (i32, i32), b: (i32, i32)) -> bool {
    [a, b].iter().any(|p| t.steps.contains_key(&t.tile_index(p.0, p.1)))
}

/// The ground's normals over a tile, between the 3 x 3 ones its neighbours are drawn with. A water tile's own are level:
/// where each tile is shaded by itself (Enhanced graphics) the land in it takes its slope's.
fn land_normals(t: &Terrain, x: i32, y: i32, s: &sg_core::steps::Step) -> impl Fn(f32, f32) -> [f32; 3] {
    let mut n = sg_core::terrain::vertex_normals(t, x, y);
    if t.own_tile_normals && s.flat_tile(t, x, y) {
        for (j, row) in n.iter_mut().enumerate() {
            for (i, n) in row.iter_mut().enumerate() {
                let (u, v) = (i as f32 * 0.5, j as f32 * 0.5);
                let h = |u: f32, v: f32| s.land_at(u, v);
                *n = [(h(0.0, v) - h(1.0, v)) / TILE_SIZE, 1.0, (h(u, 0.0) - h(u, 1.0)) / TILE_SIZE];
            }
        }
    }
    move |u, v| {
        let (i, j) = (((u * 2.0) as usize).min(1), ((v * 2.0) as usize).min(1));
        let (a, b) = (u * 2.0 - i as f32, v * 2.0 - j as f32);
        let m: [f32; 3] = std::array::from_fn(|k| {
            (n[j][i][k] * (1.0 - a) + n[j][i + 1][k] * a) * (1.0 - b) + (n[j + 1][i][k] * (1.0 - a) + n[j + 1][i + 1][k] * a) * b
        });
        let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(1e-6);
        m.map(|v| v / l)
    }
}

/// Places in a tile's side where two faces' ends count as the same.
const GRID: f32 = 2048.0;

impl App {
    /// A stepped tile's ground: triangles as `build_tile_triangles` gives them, their pictures left to the tile's own.
    pub(crate) fn stepped_ground(&self, x: i32, y: i32) -> Option<Vec<TileTri>> {
        let t = &self.terrain;
        let s = t.steps.get(&t.tile_index(x, y))?;
        let (ox, oz) = (x as f32 - t.w as f32 * 0.5, y as f32 - t.h as f32 * 0.5);
        let land = land_normals(t, x, y, s);
        let tris = s.pieces().0.into_iter().map(|(p, level)| TileTri {
            tex_type: 0,
            set: 0,
            variation: 0,
            shore: 0,
            v: p.map(|q| {
                let n = if level { [0.0, 1.0, 0.0] } else { land(q[0], q[2]) };
                Vertex { x: (ox + q[0]) * TILE_SIZE, y: q[1], z: (oz + q[2]) * TILE_SIZE, u: 0.0, v: 0.0, nx: n[0], ny: n[1], nz: n[2] }
            }),
        });
        Some(tris.collect())
    }

    /// The walls of the curved steps that face the camera, in the wall pictures' batches.
    pub(crate) fn curved_walls(&self, view: i32, on_ground: &mut Vec<Vert>, on_water: &mut Vec<Vert>) {
        let t = &self.terrain;
        // towards the camera on the ground, by the view's quarter turn
        let camera = [[-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 1.0f32]][view.rem_euclid(4) as usize];
        let odd = (view & 1) as usize;
        // the faces of the whole course, joined end to end so that the picture runs on along them
        struct Face {
            p: [[f32; 4]; 2],
            water: bool,
        }
        let mut faces = Vec::new();
        for (&i, s) in &t.steps {
            let (x, y) = ((i as i32 % t.w) as f32, (i as i32 / t.w) as f32);
            faces.extend(s.pieces().1.into_iter().map(|f| Face { p: f.map(|e| [e[0] + x, e[1] + y, e[2], e[3]]), water: s.water }));
        }
        let key = |p: &[f32; 4]| ((p[0] * GRID).round() as i32, (p[1] * GRID).round() as i32);
        // the ends on that grid, so that those on either side of a piece too short to keep still meet
        faces
            .iter_mut()
            .flat_map(|f: &mut Face| f.p.iter_mut())
            .for_each(|p| (p[0], p[1]) = ((p[0] * GRID).round() / GRID, (p[1] * GRID).round() / GRID));
        faces.retain(|f| key(&f.p[0]) != key(&f.p[1]));
        faces.sort_by_key(|f| (key(&f.p[0]), key(&f.p[1])));
        let from: HashMap<_, usize> = faces.iter().enumerate().map(|(i, f)| (key(&f.p[0]), i)).collect();
        let into: HashMap<_, usize> = faces.iter().enumerate().map(|(i, f)| (key(&f.p[1]), i)).collect();
        let mut along = vec![f32::NAN; faces.len()];
        // each line from where it starts, then the closed ones
        let starts = (0..faces.len()).filter(|&i| !into.contains_key(&key(&faces[i].p[0]))).chain(0..faces.len());
        for i in starts.collect::<Vec<_>>() {
            let (mut k, mut at) = (i, 0.0);
            while along[k].is_nan() {
                along[k] = at;
                let p = &faces[k].p;
                at += ((p[1][0] - p[0][0]).powi(2) + (p[1][1] - p[0][1]).powi(2)).sqrt();
                let Some(&n) = from.get(&key(&p[1])) else { break };
                k = n;
            }
        }
        // each face is lit by the way the line runs round it, so that a very short one does not stand out
        let ways: Vec<[f32; 2]> = (0..faces.len())
            .map(|i| {
                let way = |k: usize| {
                    let p = &faces[k].p;
                    [p[1][0] - p[0][0], p[1][1] - p[0][1]]
                };
                let near = [Some(i), into.get(&key(&faces[i].p[0])).copied(), from.get(&key(&faces[i].p[1])).copied()];
                near.into_iter().flatten().map(way).fold([0.0; 2], |s, w| [s[0] + w[0], s[1] + w[1]])
            })
            .collect();
        // where the land in a stepped tile and the tile beside it still differ (a building's level lot by the shore): a
        // straight wall between them
        let cut = sg_core::steps::CUT;
        let mut straight = Vec::new();
        for &i in t.steps.keys() {
            let (x, y) = (i as i32 % t.w, i as i32 / t.w);
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !t.inside(nx, ny) || t.type_at(nx, ny) == 20 || (dx + dy < 0 && t.steps.contains_key(&t.tile_index(nx, ny))) {
                    continue;
                }
                let height = |x: i32, y: i32, u: f32, v: f32| match t.steps.get(&t.tile_index(x, y)) {
                    Some(s) => s.height(u, v),
                    None => {
                        let l = t.tile_levels(x, y).map(|l| l as f32 * HEIGHT_STEP);
                        (l[0] * (1.0 - u) + l[1] * u) * (1.0 - v) + (l[2] * (1.0 - u) + l[3] * u) * v
                    }
                };
                // the point `f` along the side, with the height beyond it and on this side; what is beyond is on the left
                let at = |f: f32| {
                    let (u, v) = match (dx, dy) {
                        (1, 0) => (1.0, f),
                        (-1, 0) => (0.0, 1.0 - f),
                        (0, 1) => (1.0 - f, 1.0),
                        _ => (f, 0.0),
                    };
                    let (a, b) = (height(x, y, u, v), height(nx, ny, u - dx as f32, v - dy as f32));
                    [x as f32 + u, y as f32 + v, b, a]
                };
                // halved where the shore crosses it, down to a piece too short to see, which is left out
                let mut parts: Vec<(f32, f32)> = (0..cut).map(|k| (k as f32 / cut as f32, (k + 1) as f32 / cut as f32)).collect();
                while let Some((f, g)) = parts.pop() {
                    let p = [at(f), at(g)];
                    if (2..4).any(|i| (p[0][i] - p[1][i]).abs() > 5.0) {
                        if g - f > 1e-3 {
                            let m = (f + g) * 0.5;
                            parts.extend([(f, m), (m, g)]);
                        }
                    } else if p.iter().any(|p| (p[2] - p[3]).abs() > 0.5) {
                        let way = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
                        straight.push(((Face { p, water: false }, f), way));
                    }
                }
            }
        }
        let faces = faces.into_iter().zip(along).zip(ways).chain(straight);
        let (ox, oz) = (t.w as f32 * 0.5, t.h as f32 * 0.5);
        for ((f, at), way) in faces {
            let [a, b] = f.p;
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dz * dz).sqrt();
            // square to the face, towards the level part; the wall looks to the lower side
            let up = (a[3] - a[2] + b[3] - b[2]) * 0.5;
            let side = if up >= 0.0 { 1.0 } else { -1.0 };
            let n = [dz / l * side, -dx / l * side];
            if up.abs() < 0.5 || n[0] * camera[0] + n[1] * camera[1] <= 0.0 {
                continue;
            }
            let w = (way[0] * way[0] + way[1] * way[1]).sqrt().max(1e-6);
            let n = [way[1] / w * side, -way[0] / w * side];
            // lit between the two square walls it lies between (EDGE_NORMALS: a wall on the tile's north, south, west, east
            // side looks the other way)
            let (ew, ns) = (if n[0] > 0.0 { 2 } else { 3 }, if n[1] > 0.0 { 0 } else { 1 });
            let k = n[0] * n[0];
            let lit: [f32; 3] = std::array::from_fn(|i| EDGE_NORMALS[ew][odd][i] * k + EDGE_NORMALS[ns][odd][i] * (1.0 - k));
            let out = if f.water { &mut *on_water } else { &mut *on_ground };
            let end = |k: f32| -> [f32; 4] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) };
            let tall = (a[2] - a[3]).abs().max((b[2] - b[3]).abs());
            for (n, (down, deep, v0, v1)) in bands(tall).into_iter().enumerate() {
                // each layer of a cliff's rock starts elsewhere, so that the picture's marks do not stand in columns
                let at = at + [0.0, 0.43, 0.81, 0.27, 0.62][n % 5];
                // the picture once a tile along (it does not repeat by itself, so the face is cut where it starts again)
                let mut from = 0.0;
                while from < 1.0 {
                    let u0 = at + l * from;
                    let tile = (u0 + 1e-4).floor();
                    let to = if tile + 1.0 - u0 >= l * (1.0 - from) { 1.0 } else { (tile + 1.0 - at) / l };
                    let vert = |k: f32, u: f32, low: bool| {
                        let p = end(k);
                        let (hi, lo) = (p[2].max(p[3]), p[2].min(p[3]));
                        let y = (hi - if low { deep } else { down }).max(lo);
                        let mut v = Vert::new((p[0] - ox) * TILE_SIZE, y, (p[1] - oz) * TILE_SIZE, u, if low { v1 } else { v0 });
                        v.normal = lit;
                        v
                    };
                    let (u0, u1) = ((u0 - tile).max(0.0), (at + l * to - tile).min(1.0));
                    let q = [vert(from, u0, false), vert(from, u0, true), vert(to, u1, true), vert(to, u1, false)];
                    out.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
                    from = to;
                }
            }
        }
    }
}

/// How the wall picture goes down a face `tall` high: from and to how far down, and the picture's rows there. A low wall
/// shows the whole picture, as the original's do; down a cliff its rock goes on, turned over each time.
fn bands(tall: f32) -> Vec<(f32, f32, f32, f32)> {
    const HIGH: f32 = 75.0;
    const ROCK: (f32, f32) = (0.26, 0.82);
    if tall <= HIGH {
        return vec![(0.0, tall, 0.0, 1.0)];
    }
    let mut out = vec![(0.0, HIGH, 0.0, ROCK.1)];
    let one = HIGH * (ROCK.1 - ROCK.0) / ROCK.1;
    let (mut at, mut back) = (HIGH, true);
    while at < tall - 0.5 {
        let part = ((tall - at) / one).min(1.0);
        let (v0, v1) = if back { (ROCK.1, ROCK.0) } else { ROCK };
        out.push((at, at + one * part, v0, v0 + (v1 - v0) * part));
        (at, back) = (at + one, !back);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cliffs_rock_goes_all_the_way_down() {
        assert_eq!(bands(40.0), [(0.0, 40.0, 0.0, 1.0)]);
        let b = bands(270.0);
        assert!((b.last().unwrap().1 - 270.0).abs() < 0.6);
        for w in b.windows(2) {
            assert!((w[0].1 - w[1].0).abs() < 1e-3 && (w[0].3 - w[1].2).abs() < 1e-3);
        }
    }
}
