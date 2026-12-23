//! What higher land stands in front of: the sprites are drawn over the whole ground, in the order of their depth, so a rock,
//! a tree or the fish's rings in the sea behind a cliff's top would lie on the top's grass. The original has no land high
//! enough to hide a tile; Curved ground's cliffs on a big map do.

use crate::app::App;
use sg_core::terrain::{Terrain, HEIGHT_STEP, TILE_SIZE};

/// For each tile how far up from its middle the view is blocked by land nearer the camera (world units, 0: not at all).
#[derive(Default)]
pub struct Behind {
    key: Option<(i32, i32)>,
    up: Vec<f32>,
    /// The highest land.
    top: f32,
}

/// How far up from `from` land between it and the camera hides the view.
fn hidden(t: &Terrain, mv: &[f32; 16], top: f32, from: [f32; 3]) -> f32 {
    const STEP: f32 = TILE_SIZE * 0.5;
    // towards the camera, by one world unit along the ground, and how much the line of sight rises on the way
    let flat = (mv[2] * mv[2] + mv[10] * mv[10]).sqrt().max(1e-3);
    let (dx, dz, rise) = (mv[2] / flat, mv[10] / flat, mv[6] / flat);
    let (w, d) = (t.w as f32 * TILE_SIZE * 0.5, t.h as f32 * TILE_SIZE * 0.5);
    let (mut most, mut k) = (0.0f32, STEP);
    while from[1] + k * rise < top && k < 40.0 * TILE_SIZE {
        let (px, pz) = (from[0] + dx * k, from[2] + dz * k);
        if px.abs() >= w || pz.abs() >= d {
            break;
        }
        most = most.max(t.height_at(px, pz) - from[1] - k * rise);
        k += STEP;
    }
    most
}

impl App {
    /// The ground or the view changed: looked at again in the next frame.
    pub(crate) fn behind_clear(&mut self) {
        self.behind.key = None;
        self.fx.cast.land = None;
    }

    /// Called each frame with the view's turn and tilt known (`self.mv`).
    pub(crate) fn behind_update(&mut self) {
        let mv = self.mv;
        // (while the view turns smoothly, in steps of a few degrees)
        let key = ((self.view_rot() / 6.0).round() as i32, (self.pitch() / 2.0).round() as i32);
        if self.behind.key == Some(key) {
            return;
        }
        self.behind.key = Some(key);
        let t = &self.terrain;
        let top = t.corner.iter().copied().max().unwrap_or(0) as f32 * HEIGHT_STEP;
        let mut up = vec![0.0; (t.w * t.h) as usize];
        for y in 0..t.h {
            for x in 0..t.w {
                let (cx, cz) = t.tile_centre(x, y);
                let from = t.height_at(cx, cz);
                up[t.tile_index(x, y)] = hidden(t, &mv, top, [cx, from, cz]);
            }
        }
        (self.behind.up, self.behind.top) = (up, top);
    }

    /// How far up from the ground at tile (x, y) higher land hides the view, in world units.
    pub(crate) fn behind_land(&self, x: i32, y: i32) -> f32 {
        if !self.terrain.inside(x, y) {
            return 0.0;
        }
        self.behind.up.get(self.terrain.tile_index(x, y)).copied().unwrap_or(0.0)
    }

    /// The same from a point of the world.
    pub(crate) fn behind_from(&self, from: [f32; 3]) -> f32 {
        hidden(&self.terrain, &self.mv, self.behind.top, from)
    }

    /// Whether land hides something that lies on the ground there.
    pub(crate) fn lies_behind(&self, wx: f32, wz: f32) -> bool {
        let (x, y) = self.terrain.tile_of(wx, wz);
        self.behind_land(x, y) > HEIGHT_STEP
    }
}
