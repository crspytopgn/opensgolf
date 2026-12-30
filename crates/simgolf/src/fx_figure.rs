//! Enhanced graphics' sunlight on golfers, staff and animals (docs/ENHANCED.md, "Sunlit trees, buildings and people"; the port's
//! own). Their pictures are drawn lit from the left like the trees' (fx_relight.rs), but they move: a new picture every
//! tick, in the colours of every outfit, so making each again in the light of the hour would never end. Instead each frame is
//! read once for the way its parts face (each leg, the body, an animal's back are round: they face left at their left edge
//! and right at their right), and it is drawn as a mesh a few pixels fine whose corners carry the light. No picture
//! is made for it and nothing more is drawn over it.
use crate::app::App;
use crate::fx_nature::Kind;
use crate::fx_relight::{blur, change, Light, ART_SUN};
use sg_core::assets::Rgba;
use std::collections::HashMap;
use std::rc::Rc;

/// The mesh's cells, in the picture's pixels.
const CELL: (usize, usize) = (3, 6);
/// How far past the outline the mesh reaches: the smooth scaler rounds the outline by up to a pixel.
const PAST: usize = 1;
/// The contrast between the sunny side and the other.
const HARD: f32 = 0.75;
/// The light on the sunny side eases off past this many times the art's own.
const EASE: f32 = 1.0;
/// And never gets further past it than this.
const EASE_MORE: f32 = 0.08;
/// Frames kept at most.
const MOST: usize = 20_000;

/// Which way a frame's parts face, at the corners of a mesh over it.
pub struct Mesh {
    w: usize,
    h: usize,
    /// Cells across.
    cols: usize,
    /// At each corner, row by row: facing right (-127 left .. 127 right).
    side: Vec<i8>,
    /// The cells with some of the figure in them (across, down).
    cells: Vec<(u8, u8)>,
}

/// A corner of the mesh in this moment's light: its place on the picture (0..1) and what its colour is multiplied by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub u: f32,
    pub v: f32,
    pub col: [f32; 3],
}

/// A frame's mesh in this moment's light.
pub struct Lit {
    mesh: Rc<Mesh>,
    corners: Vec<Corner>,
}

pub type Figures = HashMap<(usize, usize), Rc<Mesh>>;

impl Mesh {
    pub fn of(img: &Rgba) -> Mesh {
        let (w, h) = (img.w as usize, img.h as usize);
        let solid = |x: usize, y: usize| img.px[(y * w + x) * 4 + 3] >= 128;
        let (mut side, mut cover) = (vec![0f32; w * h], vec![0f32; w * h]);
        for y in 0..h {
            let mut x = 0;
            while x < w {
                if !solid(x, y) {
                    x += 1;
                    continue;
                }
                let from = x;
                while x < w && solid(x, y) {
                    x += 1;
                }
                // a run of the figure on this row: a round thing seen from the front; one as thin as a club has no sides
                let wide = (x - from) as f32;
                let much = (wide / 6.0).min(1.0);
                for i in from..x {
                    side[y * w + i] = ((i - from) as f32 + 0.5 - wide / 2.0) / (wide / 2.0) * much;
                    cover[y * w + i] = 1.0;
                }
            }
        }
        // evened out between the rows, and carried a little past the outline
        let (near, near_n) = (blur(&side, w, h, 1), blur(&cover, w, h, 1));
        let (cols, rows) = (w.div_ceil(CELL.0), h.div_ceil(CELL.1));
        let corner = |cx: usize, cy: usize| {
            let (x, y) = (cx * CELL.0, cy * CELL.1);
            let (mut s, mut n) = (0.0, 1e-4);
            // (the corner lies between the pixels)
            for v in y.saturating_sub(1)..(y + 1).min(h) {
                for u in x.saturating_sub(1)..(x + 1).min(w) {
                    s += near[v * w + u];
                    n += near_n[v * w + u];
                }
            }
            (s / n * 1.6 * 127.0).clamp(-127.0, 127.0) as i8
        };
        let side = (0..=rows).flat_map(|cy| (0..=cols).map(move |cx| (cx, cy))).map(|(cx, cy)| corner(cx, cy)).collect();
        let used = |cx: usize, cy: usize| {
            let xs = (cx * CELL.0).saturating_sub(PAST)..((cx + 1) * CELL.0 + PAST).min(w);
            ((cy * CELL.1).saturating_sub(PAST)..((cy + 1) * CELL.1 + PAST).min(h)).any(|y| xs.clone().any(|x| solid(x, y)))
        };
        let cells = (0..rows.min(256))
            .flat_map(|cy| (0..cols.min(256)).map(move |cx| (cx, cy)))
            .filter(|&(cx, cy)| used(cx, cy))
            .map(|(cx, cy)| (cx as u8, cy as u8))
            .collect();
        Mesh { w, h, cols, side, cells }
    }

    /// The mesh in the light `l`; `mirror`: drawn mirrored left to right, so the art's own light comes from the right.
    pub fn lit(self: &Rc<Mesh>, l: Light, mirror: bool) -> Lit {
        let m = if mirror { -1.0 } else { 1.0 };
        let art = [ART_SUN[0] * m, ART_SUN[1]];
        // few different ways to face: the light of each is worked out once
        let table: Vec<[f32; 3]> = (-16..=16)
            .map(|i| {
                let s = i as f32 / 16.0;
                let (k, mut t, _) = change([s * m, (1.0 - s * s).sqrt()], l, art, HARD);
                // (less yellow than on leaves: skin and white clothes show it at once)
                t[2] = t[2].sqrt();
                // (the shade a little deeper than a tree's: a figure is small, and stands on lighter ground)
                let k = if k < 1.0 { k.powf(1.5) } else { k };
                // the colours of the clothes are not known here: the light eases off towards its most, all three colours
                // alike, so that white trousers and buggies turn gold instead of clipping to a blank white
                let most = k * t[0].max(t[1]).max(t[2]);
                let ease = if most > EASE { (EASE + EASE_MORE * (1.0 - (-(most - EASE) / EASE_MORE).exp())) / most } else { 1.0 };
                t.map(|t| t * k * ease)
            })
            .collect();
        let corners = self
            .side
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let at = (s as f32 / 127.0 + 1.0) * 16.0;
                let (a, f) = ((at as usize).min(31), at - (at as usize).min(31) as f32);
                let (x, y) = ((i % (self.cols + 1) * CELL.0).min(self.w), (i / (self.cols + 1) * CELL.1).min(self.h));
                Corner {
                    u: x as f32 / self.w as f32,
                    v: y as f32 / self.h as f32,
                    col: std::array::from_fn(|c| table[a][c] * (1.0 - f) + table[a + 1][c] * f),
                }
            })
            .collect();
        Lit { mesh: self.clone(), corners }
    }
}

impl Lit {
    /// The mesh's cells, each from its top left corner round to its bottom left.
    pub fn quads(&self) -> impl Iterator<Item = [Corner; 4]> + '_ {
        let row = self.mesh.cols + 1;
        self.mesh.cells.iter().map(move |&(cx, cy)| {
            let i = cy as usize * row + cx as usize;
            [i, i + 1, i + row + 1, i + row].map(|i| self.corners[i])
        })
    }
}

impl App {
    /// A golfer's, a member of staff's or an animal's frame in the sun of the hour, or None when it is drawn as it is (no time
    /// of day, midday, night, or not a figure).
    pub(crate) fn fx_figure_light(&mut self, si: usize, view: i32, frame: i32, mirror: bool) -> Option<Lit> {
        let now = self.fx_picture_light()?;
        if self.fx_kind(si) != Kind::Figure {
            return None;
        }
        let fi = self.sprites[si].s.frame_index(view, frame);
        if self.fx.figures.len() > MOST {
            self.fx.figures.clear();
        }
        let sprite = &self.sprites[si].s;
        let mesh = self.fx.figures.entry((si, fi)).or_insert_with(|| Rc::new(Mesh::of(&sprite.frame(fi))));
        Some(mesh.lit(now, mirror))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Someone standing: a body, two legs apart and a thin club out to the right.
    fn figure() -> Rgba {
        let mut img = Rgba::new(37, 41);
        for (i, c) in img.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 37, i / 37);
            let body = (10..22).contains(&x) && (4..24).contains(&y);
            let legs = ((10..15).contains(&x) || (17..22).contains(&x)) && (24..38).contains(&y);
            let club = x == 30 && (10..30).contains(&y);
            if body || legs || club {
                c.copy_from_slice(&[120, 120, 120, 255]);
            }
        }
        img
    }

    fn from(x: f32) -> Light {
        Light { now: [x, 0.0], sun: 1.0, gold: 0.0 }
    }

    /// The light on the mesh's corner nearest pixel (x, y).
    fn at(l: &Lit, x: f32, y: f32) -> f32 {
        let d = |c: &Corner| (c.u * 37.0 - x).hypot(c.v * 41.0 - y);
        l.quads().flatten().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap().col[1]
    }

    #[test]
    fn the_sunny_side_is_the_suns() {
        let m = Rc::new(Mesh::of(&figure()));
        let right = m.lit(from(1.0), false);
        assert!((1.03..1.1).contains(&at(&right, 21.0, 12.0)) && at(&right, 11.0, 12.0) < 0.8);
        // each leg has sides of its own
        assert!(at(&right, 14.0, 32.0) > at(&right, 18.0, 32.0));
        // the art's own light changes nothing
        let own = m.lit(Light { now: ART_SUN, sun: 1.0, gold: 0.0 }, false);
        assert!(own.quads().flatten().all(|c| c.col.iter().all(|k| (k - 1.0).abs() < 1e-4)));
        // drawn mirrored, the picture's left is on the right
        let mirrored = m.lit(from(1.0), true);
        assert!(at(&mirrored, 11.0, 12.0) > at(&mirrored, 21.0, 12.0));
    }

    #[test]
    fn the_mesh_covers_the_figure() {
        let img = figure();
        let m = Rc::new(Mesh::of(&img));
        let l = m.lit(from(1.0), false);
        let q: Vec<[Corner; 4]> = l.quads().collect();
        for (i, c) in img.px.chunks_exact(4).enumerate() {
            let (u, v) = (((i % 37) as f32 + 0.5) / 37.0, ((i / 37) as f32 + 0.5) / 41.0);
            let over = q.iter().filter(|q| (q[0].u..q[2].u).contains(&u) && (q[0].v..q[2].v).contains(&v)).count();
            assert!(over <= 1 && (c[3] == 0 || over == 1));
        }
        // and leaves most of the empty picture out
        assert!(q.len() < 13 * 7 * 3 / 4);
    }
}
