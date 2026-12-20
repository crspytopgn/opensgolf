//! Render resolution (the port's own; Enhanced graphics' Display page, `Settings::render_scale`): the course drawn at fewer
//! pixels than the window has and scaled up to fill it, while the interface and its text are drawn at the window's own
//! pixels over it. On a big laptop screen (2560 x 1600 is four million pixels) built-in graphics spend most of each frame
//! filling pixels: at 75% the course has 44% fewer of them to fill.
//!
//! With the effects' post-processing (fx.rs fx_world_begin) the course is already drawn offscreen: its target is simply
//! made smaller and the composite scales it up. Without it (Classic, or Enhanced with grading, sharpening, bloom and
//! tilt-shift all off, or in a browser) the course is drawn into a target of its own here and copied to the frame.
//! The view is the same either way: the camera works in the window's size (App::draw_w), the smaller target only has
//! fewer pixels across it (the viewport is the target's), and `fx::set_render_size` tells the pixel-art scaler how many.

use crate::gfx::Gfx;
use miniquad::{PassAction, RenderPass, TextureFormat, TextureId, TextureParams};
use std::cell::Cell;

#[derive(Clone, Copy)]
struct Target {
    size: (u32, u32),
    color: TextureId,
    depth: TextureId,
    pass: RenderPass,
    /// The multisampled colour and depth when the frame is multisampled.
    msaa: Option<[TextureId; 2]>,
}

thread_local! {
    static TARGET: Cell<Option<Target>> = const { Cell::new(None) };
    /// The course is being drawn into the target this frame.
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// The size, in pixels, of the course's drawing for a window of `w` x `h` and a scale `k` (1: the window's own).
pub fn scaled_size(w: f32, h: f32, k: f32) -> (u32, u32) {
    (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1))
}

/// Starts drawing the course into a target `k` times the window's size (made or resized as needed), cleared to `clear`;
/// returns the target's pass, or None (nothing changed) when `k` is 1. The frame's own pass must be ended by the caller
/// first.
pub fn begin(g: &mut Gfx, draw: (f32, f32), k: f32, clear: PassAction) -> Option<RenderPass> {
    if k >= 0.999 {
        free(g);
        return None;
    }
    let size = scaled_size(draw.0, draw.1, k);
    let msaa = crate::hd::active() || crate::enhanced::msaa();
    let t = match TARGET.with(|t| t.get()) {
        Some(t) if t.size == size && t.msaa.is_some() == msaa => t,
        _ => {
            free(g);
            let t = make(g, size, msaa);
            TARGET.with(|c| c.set(Some(t)));
            t
        }
    };
    g.ctx.begin_pass(Some(t.pass), clear);
    crate::fx::set_render_size(Some((size.0 as f32, size.1 as f32)));
    ON.with(|o| o.set(true));
    Some(t.pass)
}

/// After the course: copies it, scaled up, into the frame's pass `target` (the interface then draws over it).
pub fn end(g: &mut Gfx, target: Option<RenderPass>, draw: (f32, f32)) {
    if !ON.with(|o| o.replace(false)) {
        return;
    }
    crate::fx::set_render_size(None);
    g.flush();
    g.ctx.end_render_pass();
    g.ctx.begin_pass(target, PassAction::Nothing);
    let Some(t) = TARGET.with(|t| t.get()) else { return };
    blit(g, t.color, draw.0, draw.1);
}

/// Draws `tex` (a render texture, its first row at the bottom) over the whole of the pass being drawn, `w` x `h`.
fn blit(g: &mut Gfx, tex: TextureId, w: f32, h: f32) {
    use crate::gfx::{Mat4, Mode, Uniforms, Vert};
    let u = Uniforms::flat(&Mat4::ortho(0.0, w, h, 0.0, -1.0, 1.0), &Mat4::identity());
    let q = [
        Vert::new(0.0, 0.0, 0.0, 0.0, 1.0),
        Vert::new(w, 0.0, 0.0, 1.0, 1.0),
        Vert::new(w, h, 0.0, 1.0, 0.0),
        Vert::new(0.0, h, 0.0, 0.0, 0.0),
    ];
    g.quad(Mode::Solid, Some(tex), &u, q);
    g.flush();
}

fn make(g: &mut Gfx, size: (u32, u32), msaa: bool) -> Target {
    let (w, h) = size;
    let params = |format| TextureParams { width: w, height: h, format, ..Default::default() };
    let color = g.ctx.new_render_texture(params(TextureFormat::RGBA8));
    let depth = g.ctx.new_render_texture(params(TextureFormat::Depth));
    let ms = if msaa { crate::hd::msaa_pass(g, color, w, h) } else { None };
    let pass = ms.map(|m| m.0).unwrap_or_else(|| g.ctx.new_render_pass(color, Some(depth)));
    Target { size, color, depth, pass, msaa: ms.map(|m| m.1) }
}

/// Lets the target go (the setting back at 100%, or a new size).
pub fn free(g: &mut Gfx) {
    if let Some(t) = TARGET.with(|t| t.take()) {
        g.ctx.delete_render_pass(t.pass);
        for x in [t.color, t.depth].into_iter().chain(t.msaa.into_iter().flatten()) {
            g.ctx.delete_texture(x);
        }
        // miniquad keeps deleted textures in its cache of bound ones (fx.rs free_post)
        g.ctx.commit_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scaled_size_rounds_and_never_reaches_zero() {
        assert_eq!(scaled_size(2559.0, 1599.0, 0.75), (1919, 1199));
        assert_eq!(scaled_size(1.0, 1.0, 0.5), (1, 1));
    }
}
