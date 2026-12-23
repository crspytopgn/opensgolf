//! The Smooth pixel-art scaler's pictures made once (the port's own; fx_smooth.rs). The Smooth filter reads sixteen texels
//! and weighs them for every pixel it draws, every frame: on built-in graphics at a big screen's size that alone took
//! three quarters of the frame. Its result only depends on the picture and its magnification, so here each magnified
//! picture is filtered once, into a texture of its own at a set magnification (1.5, 2, 3 or 4 times), and drawn from then on
//! as a plain premultiplied picture, which costs no more than Classic's. The magnification it is drawn at is never far
//! from the one it was made at (between 0.75 and 1.3 times it), so plain bilinear filtering keeps it as sharp.
//!
//! A picture seen for the first time is drawn with the filter itself (the same look) and made at the start of the next
//! frame, outside any render pass, a few at a time. The made pictures are kept within a memory budget, the ones drawn
//! longest ago going first, and forgotten with the picture they were made from (gfx.rs `Deferred` tells this module when
//! a texture is deleted or changed).

use crate::gfx::{Mat4, Vert};
use miniquad::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// Graphics memory kept for the made pictures.
const BUDGET: usize = 160 << 20;
/// No made picture larger than this on a side (the full-screen pictures stay with the live filter).
const MAX_SIDE: u32 = 4096;
/// Pixels made in one frame at most (the rest wait for the next frames; each made picture costs about what drawing it
/// with the live filter once at that size does).
const PIXELS_PER_FRAME: u64 = 4_000_000;
/// Pictures looked at in one frame at most.
const MAKE_AT_MOST: usize = 64;
/// Pictures waiting to be made at most.
const MAX_WANTED: usize = 512;

/// A picture, twice the magnification it is made at (3, 4, 6 or 8) and how its colours are held (fx.rs TEX_*).
type Key = (TextureId, u8, u8);

struct Made {
    tex: TextureId,
    pass: RenderPass,
    bytes: usize,
    used: u64,
}

#[derive(Default)]
struct State {
    made: HashMap<Key, Made>,
    wanted: Vec<Key>,
    bytes: usize,
    frame: u64,
    quad: Option<(BufferId, BufferId)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Twice the magnification a picture drawn at `scale` is made at, or None when it is not worth making (too little
/// magnified, or so much that bilinear filtering from the largest made size would blur it).
fn made_at(scale: f32) -> Option<u8> {
    if (1.2..1.5).contains(&scale) {
        return Some(3);
    }
    let m = scale.round().clamp(2.0, 4.0);
    let k = scale / m;
    (scale >= 1.2 && (0.75..=1.3).contains(&k)).then_some(m as u8 * 2)
}

/// The size of a side of `n` texels made at `twice` / 2 times.
fn side(n: u32, twice: u8) -> u32 {
    (n * twice as u32).div_ceil(2)
}

/// Whether the pictures are not made, so that the live filter can be compared with them (SG_FX_NO_BAKE, asked once: this
/// is looked at for every sprite).
fn off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("SG_FX_NO_BAKE").is_some())
}

/// The made picture for `tex` drawn at `scale`, or None: the caller
/// draws with the live filter, and the picture is made for the next frames.
pub fn lookup(ctx: &dyn RenderingBackend, tex: TextureId, scale: f32, colours: u8) -> Option<TextureId> {
    if off() {
        return None;
    }
    let m = made_at(scale)?;
    let key = (tex, m, colours);
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let frame = s.frame;
        if let Some(made) = s.made.get_mut(&key) {
            made.used = frame;
            return Some(made.tex);
        }
        let (w, h) = ctx.texture_size(tex);
        if side(w, m) <= MAX_SIDE && side(h, m) <= MAX_SIDE && s.wanted.len() < MAX_WANTED && !s.wanted.contains(&key) {
            s.wanted.push(key);
        }
        None
    })
}

/// At the start of a frame, before its first render pass: makes the pictures asked for (as many as the frame's share
/// allows) and lets the ones drawn longest ago go when over the budget.
pub fn make_wanted(g: &mut crate::gfx::Gfx) {
    let (wanted, frame) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.frame += 1;
        // the first ones asked for (the pixel count below decides how many are made)
        let n = s.wanted.len().min(MAKE_AT_MOST);
        let take: Vec<Key> = s.wanted.drain(..n).collect();
        let take = take.into_iter().filter(|k| !s.made.contains_key(k)).collect::<Vec<_>>();
        (take, s.frame)
    });
    if wanted.is_empty() {
        return;
    }
    let mut made_px = 0u64;
    let mut left = Vec::new();
    for key in wanted {
        let (tw, th) = g.ctx.texture_size(key.0);
        if tw == 0 || th == 0 {
            continue;
        }
        let (w, h) = (side(tw, key.1), side(th, key.1));
        if made_px > 0 && made_px + (w as u64 * h as u64) > PIXELS_PER_FRAME {
            left.push(key);
            continue;
        }
        made_px += w as u64 * h as u64;
        let (tex, pass) = make(g, key, (tw, th), (w, h));
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let bytes = (w * h * 4) as usize;
            s.bytes += bytes;
            s.made.insert(key, Made { tex, pass, bytes, used: frame });
        });
    }
    // over the budget: the made pictures drawn longest ago go (deleted after the borrow, which their deletion comes back to)
    let gone = STATE.with(|s| {
        let mut s = s.borrow_mut();
        for k in left.into_iter().rev() {
            s.wanted.insert(0, k);
        }
        let mut gone = Vec::new();
        if s.bytes > BUDGET {
            let mut by_age: Vec<(u64, Key)> = s.made.iter().map(|(k, m)| (m.used, *k)).collect();
            by_age.sort_unstable_by_key(|(used, _)| *used);
            for (used, k) in by_age {
                // never one drawn this frame or the last
                if s.bytes <= BUDGET * 3 / 4 || used + 1 >= frame {
                    break;
                }
                if let Some(m) = s.made.remove(&k) {
                    s.bytes -= m.bytes;
                    gone.push((m.tex, m.pass));
                }
            }
        }
        gone
    });
    for (tex, pass) in gone {
        g.ctx.delete_render_pass(pass);
        g.ctx.delete_texture(tex);
    }
}

/// Makes one picture: `key`'s texture (`tw` x `th`) through the Smooth filter into a new texture of `w` x `h`.
fn make(g: &mut crate::gfx::Gfx, key: Key, (tw, th): (u32, u32), (w, h): (u32, u32)) -> (TextureId, RenderPass) {
    let (src, m, colours) = key;
    let quad = STATE.with(|s| s.borrow().quad);
    let (vb, ib) = quad.unwrap_or_else(|| {
        // the picture's whole square, positions and texture coordinates alike 0..1
        let v = [
            Vert::new(0.0, 0.0, 0.0, 0.0, 0.0),
            Vert::new(1.0, 0.0, 0.0, 1.0, 0.0),
            Vert::new(1.0, 1.0, 0.0, 1.0, 1.0),
            Vert::new(0.0, 1.0, 0.0, 0.0, 1.0),
        ];
        let vb = g.ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&v));
        let ib = g.ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&[0u32, 1, 2, 0, 2, 3]));
        STATE.with(|s| s.borrow_mut().quad = Some((vb, ib)));
        (vb, ib)
    });
    let tex = g.ctx.new_render_texture(TextureParams {
        width: w,
        height: h,
        format: TextureFormat::RGBA8,
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        ..Default::default()
    });
    let pass = g.ctx.new_render_pass(tex, None);
    let pipe = crate::fx::gpu(g).smooth_bake;
    g.ctx.begin_pass(Some(pass), PassAction::clear_color(0.0, 0.0, 0.0, 0.0));
    g.ctx.apply_pipeline(&pipe);
    g.ctx.apply_bindings(&Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![src] });
    // the texture's first row (v 0) goes to the target's first row, at the bottom: the made picture is laid out as its
    // source, so the batches' texture coordinates fit both
    let mvp = Mat4::ortho(0.0, 1.0, 0.0, 1.0, -1.0, 1.0);
    g.ctx.apply_uniforms(UniformsSource::table(&crate::fx::ScalerUniforms {
        mvp: mvp.0,
        sp: [tw as f32, th as f32, m as f32 * 0.5, crate::fx::SCALER_SMOOTH as f32],
        alpha_ref: -1.0,
        soft: crate::fx::soft_edge(),
        // straight pictures in, premultiplied out (fx_smooth.rs pm 3); the others are premultiplied out already
        pm: if colours == crate::fx::TEX_STRAIGHT { 3.0 } else { colours as f32 },
    }));
    g.ctx.draw(0, 6, 1);
    g.ctx.end_render_pass();
    (tex, pass)
}

/// A texture was deleted or its pixels changed: what was made from it goes (its texture and pass, to delete).
pub fn forget(tex: TextureId) -> Vec<(TextureId, RenderPass)> {
    STATE
        .try_with(|s| {
            let Ok(mut s) = s.try_borrow_mut() else { return Vec::new() };
            if s.made.is_empty() && s.wanted.is_empty() {
                return Vec::new();
            }
            s.wanted.retain(|k| k.0 != tex);
            let keys: Vec<Key> = s.made.keys().filter(|k| k.0 == tex).copied().collect();
            let mut gone = Vec::new();
            for k in keys {
                if let Some(m) = s.made.remove(&k) {
                    s.bytes -= m.bytes;
                    gone.push((m.tex, m.pass));
                }
            }
            gone
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_made_near_the_size_they_are_drawn_at() {
        assert_eq!(made_at(1.1), None);
        assert_eq!(made_at(1.2), Some(3));
        assert_eq!(made_at(1.49), Some(3));
        assert_eq!(made_at(1.5), Some(4));
        assert_eq!(made_at(2.67), Some(6));
        assert_eq!(made_at(3.9), Some(8));
        assert_eq!(made_at(5.0), Some(8));
        // far past the largest: the live filter
        assert_eq!(made_at(6.0), None);
        // none in between is left to the live filter
        assert!((120..=520).all(|s| made_at(s as f32 / 100.0).is_some()));
        assert_eq!((side(59, 3), side(76, 3), side(59, 4)), (89, 114, 118));
    }
}
