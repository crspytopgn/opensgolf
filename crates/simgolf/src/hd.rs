//! The optional HD graphics mode: the game's own art upscaled by the player, on their machine, from their own copy of the game
//! (tools/hd_pack, docs/HD.md). Nothing of it ships with the port.
//!
//! Classic is the default and stays exactly as it is: every hook into the art loaders is guarded by [`active`], which is only
//! true after the player chose HD and a pack was found, so with HD off none of this module's loading or drawing code runs.
//!
//! A pack is a folder with a `manifest.json` and PNGs, each exactly `scale` times its source picture. The loaders here create
//! the textures at the higher resolution but report the source's size, so every layout, cut (`Screen::image_part` works in
//! texture coordinates relative to that size) and hit test of the game is unchanged. Whatever the pack does not have is
//! loaded the classic way.
use crate::app::App;
use crate::gfx::Gfx;
use crate::ui::Image;
use miniquad::TextureId;
use sg_core::assets::{decode_pcx, Rgba};
use sg_core::lang::tr;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The settings file in the save folder: `{"graphics": "hd"}` or `{"graphics": "classic"}`.
pub const SETTINGS_FILE: &str = "settings.json";

/// What the player sees when they ask for HD and there is no pack (a text key).
pub const NO_PACK: &str = "STR_ERROR_NO_HD_PACK";

/// The App's HD state.
#[derive(Default)]
pub struct HdState {
    /// HD graphics are on (a pack is loaded).
    pub enabled: bool,
    /// Where the pack is looked for: <save folder>/HD unless --hd-pack says otherwise.
    pub pack_dir: PathBuf,
    /// HD frames of the loaded sprites, by sprite index.
    pub sprites: HashMap<usize, HdSprite>,
    /// The frames the Enhanced effects asked for last (`drawn`).
    pub kept: RefCell<HashMap<(usize, usize), Rgba>>,
    /// The anti-aliased frame target.
    pub msaa: Option<MsaaTarget>,
    /// Remove HD graphics was confirmed: the next frame switches HD off and deletes the pack (hd_make.rs).
    pub remove_pending: bool,
}

/// How many pixels of frames `HdState::drawn` keeps (four bytes each).
const KEPT: usize = 12_000_000;

impl HdState {
    /// Lets go of the sprites' frames: others take their numbers.
    pub fn forget(&mut self) {
        self.sprites.clear();
        self.kept.borrow_mut().clear();
    }

    /// Lets go of the kept frames of sprite `si`, whose picture is another now.
    pub fn changed(&self, si: usize) {
        self.kept.borrow_mut().retain(|k, _| k.0 != si);
    }

    /// Frame `i` of sprite `si` and how many times the original's size it is, for the Enhanced effects that make a new picture
    /// of it. The last ones are kept: the same few are lit again and again as the sun moves on.
    pub fn drawn(&self, si: usize, i: usize) -> Option<(Rgba, u32)> {
        let s = self.sprites.get(&si).filter(|_| active())?;
        let mut kept = self.kept.borrow_mut();
        if let Some(img) = kept.get(&(si, i)) {
            return Some((img.clone(), s.scale));
        }
        let img = s.frame(i)?;
        if kept.values().map(|k| k.px.len() / 4).sum::<usize>() > KEPT {
            kept.clear();
        }
        kept.insert((si, i), img.clone());
        Some((img, s.scale))
    }
}

struct Entry {
    file: Option<String>,
    dir: Option<String>,
    w: u32,
    h: u32,
    frames: usize,
}

pub struct Pack {
    root: PathBuf,
    scale: u32,
    files: HashMap<String, Entry>,
}

impl Pack {
    /// Reads the pack's manifest.
    pub fn open(root: &Path) -> Result<Pack, String> {
        let data = sg_core::fsutil::read_file(root.join("manifest.json")).ok_or_else(|| format!("{}: no manifest.json", root.display()))?;
        let v: serde_json::Value = serde_json::from_slice(&data).map_err(|e| format!("manifest.json: {e}"))?;
        if v["format"] != "simgolf-hd-pack" {
            return Err("manifest.json is not a SimGolf HD pack".into());
        }
        let scale = v["scale"].as_u64().filter(|s| (2..=8).contains(s)).ok_or("manifest.json: bad scale")? as u32;
        let mut files = HashMap::new();
        if let Some(m) = v["files"].as_object() {
            for (k, e) in m {
                let num = |n: &str| e[n].as_u64().unwrap_or(0);
                files.insert(
                    k.to_lowercase(),
                    Entry {
                        file: e["file"].as_str().map(str::to_string),
                        dir: e["dir"].as_str().map(str::to_string),
                        w: num("w") as u32,
                        h: num("h") as u32,
                        frames: num("frames") as usize,
                    },
                );
            }
        }
        if files.is_empty() {
            return Err("the HD pack is empty".into());
        }
        Ok(Pack { root: root.to_path_buf(), scale, files })
    }

    fn path(&self, rel: &str) -> PathBuf {
        rel.split('/').filter(|c| !c.is_empty()).fold(self.root.clone(), |p, c| p.join(c))
    }

    /// The pack's picture for a source file, checked to be exactly `scale` times the source size.
    fn image(&self, key: &str) -> Option<(Rgba, u32, u32)> {
        let e = self.files.get(key)?;
        let img = decode_png(&read_picture(&self.path(e.file.as_deref()?))?)?;
        (img.w == e.w * self.scale && img.h == e.h * self.scale).then_some((img, e.w, e.h))
    }
}

struct State {
    pack: Option<Rc<Pack>>,
    game_dir: PathBuf,
    /// Interface textures made by the loaders, deleted when the art is reloaded for a change of mode.
    tracked: Vec<TextureId>,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State { pack: None, game_dir: PathBuf::new(), tracked: Vec::new() }) };
}

/// True when HD art is in use. Every HD hook checks this first.
pub fn active() -> bool {
    STATE.with(|s| s.borrow().pack.is_some())
}

fn pack() -> Option<Rc<Pack>> {
    STATE.with(|s| s.borrow().pack.clone())
}

fn set_pack(p: Option<Pack>, game_dir: &Path) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pack = p.map(Rc::new);
        s.game_dir = game_dir.to_path_buf();
    });
}

/// Remembers a texture made by an interface loader (so a change of mode can free it).
pub fn track(t: TextureId) {
    STATE.with(|s| s.borrow_mut().tracked.push(t));
}

fn take_tracked() -> Vec<TextureId> {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().tracked))
}

/// Deletes the interface textures made so far (before the art is loaded again).
pub fn free_tracked(g: &mut Gfx) {
    for t in take_tracked() {
        g.ctx.delete_texture(t);
    }
}

/// The manifest key of a file in the game folder: its path relative to the folder, lower case, with '/'. None for a file
/// an enabled content pack replaces: the HD pack is the first layer over the game's art (docs/MODDING.md), so a mod's
/// picture wins over the HD upscale of the picture it replaces, and is loaded the classic way.
fn key_of(path: &Path) -> Option<String> {
    if sg_core::vfs::overridden(path) {
        return None;
    }
    let game = STATE.with(|s| s.borrow().game_dir.clone());
    let rel = path.strip_prefix(&game).ok()?;
    Some(rel.to_string_lossy().replace('\\', "/").trim_start_matches('/').to_lowercase())
}

// ---- the settings file ------------------------------------------------------------------------------------------------------

/// The graphics mode saved in the settings file (false = Classic, also when there is no file).
pub fn saved_choice() -> bool {
    crate::settings_file::read()["graphics"] == "hd"
}

fn save_choice(hd: bool) {
    let mut v = crate::settings_file::read();
    v["graphics"] = serde_json::Value::from(if hd { "hd" } else { "classic" });
    crate::settings_file::write(&v);
}

impl App {
    /// Turns HD on or off before any art is loaded (start up). Returns an error message when HD was asked for and no pack
    /// could be opened (the game then stays Classic).
    pub fn init_hd(&mut self, on: bool) -> Option<String> {
        if !on {
            return None;
        }
        match Pack::open(&self.hd.pack_dir) {
            Ok(p) => {
                println!("HD: pack {} ({}x, {} pictures)", self.hd.pack_dir.display(), p.scale, p.files.len());
                set_pack(Some(p), &self.game_dir);
                self.hd.enabled = true;
                None
            }
            Err(e) => {
                crate::bugreport::warn(&format!("HD: {e}"));
                Some(tr(NO_PACK).to_string())
            }
        }
    }

    /// The player's choice from the Preferences: switches the mode, saves it, and reloads the course's textures and sprites.
    /// The interface art is reloaded by the caller (main.rs, load_art). Returns true when the mode changed.
    pub fn switch_hd(&mut self, g: &mut Gfx, on: bool) -> bool {
        if on == self.hd.enabled {
            return false;
        }
        if on {
            if let Some(msg) = self.init_hd(true) {
                self.show_toast(&msg);
                return false;
            }
        } else {
            set_pack(None, &self.game_dir);
            self.hd.enabled = false;
        }
        save_choice(on);
        for t in take_tracked() {
            g.ctx.delete_texture(t);
        }
        // terrain: drop the textures and rebuild the meshes, which load them again
        self.curved.forget(g);
        self.fx.bunkers.forget();
        for t in self.textures.drain().filter_map(|(_, t)| t) {
            g.ctx.delete_texture(t);
        }
        self.rebuild_batches(g);
        // sprites: kept in place (props, clips and queues hold their indices); only their textures and HD frames change
        self.hd.forget();
        self.fx_forget_sprites(g);
        self.forget_atlas(g);
        let keys: Vec<(String, usize)> = self.sprite_index.iter().filter_map(|(k, v)| v.map(|i| (k.clone(), i))).collect();
        for (key, i) in keys {
            for t in self.sprites[i].tex.iter_mut().filter_map(Option::take) {
                g.ctx.delete_texture(t);
            }
            if on && !self.sprites[i].s.shadow {
                if let Some((rel, pal)) = key.split_once('|').filter(|(r, _)| !r.starts_with("holemark")) {
                    let path = self.game_path(&format!("Flics/{rel}"));
                    let pal = (!pal.is_empty()).then(|| self.game_path(&format!("Flics/{pal}")));
                    if let Some(h) = sprite(&path, pal.as_deref(), &self.sprites[i].s) {
                        self.hd.sprites.insert(i, h);
                    }
                }
            }
        }
        for (_, t) in self.red_tex.drain() {
            g.ctx.delete_texture(t);
        }
        // the bent flower beds are made again from the new pictures
        self.beds.forget();
        self.beds_again(g);
        true
    }
}

// ---- anti-aliasing (HD only) --------------------------------------------------------------------------------------------------

/// MSAA samples of the HD frame.
const SAMPLES: i32 = 4;

/// The multisampled frame HD draws into, resolved into a plain texture that is then copied to the window.
pub struct MsaaTarget {
    size: (u32, u32),
    pass: miniquad::RenderPass,
    color: TextureId,
    depth: TextureId,
    resolved: TextureId,
}

/// A multisampled pass of w x h resolving into `resolve`, plus its two textures to delete after use; None in Classic or
/// when the renderer cannot resolve.
pub fn msaa_pass(g: &mut Gfx, resolve: TextureId, w: u32, h: u32) -> Option<(miniquad::RenderPass, [TextureId; 2])> {
    use miniquad::{TextureFormat, TextureParams};
    // not in the browser: WebGL 2 refuses miniquad's depth render textures (see Stage::grab)
    if !(active() || crate::enhanced::msaa()) || cfg!(target_arch = "wasm32") || !g.ctx.info().features.resolve_attachments {
        return None;
    }
    let p = |format| TextureParams { width: w, height: h, format, sample_count: SAMPLES, ..Default::default() };
    let color = g.ctx.new_render_texture(p(TextureFormat::RGBA8));
    let depth = g.ctx.new_render_texture(p(TextureFormat::Depth));
    let pass = g.ctx.new_render_pass_mrt(&[color], Some(&[resolve]), Some(depth));
    Some((pass, [color, depth]))
}

impl App {
    /// In HD, the pass to draw the frame into (multisampled, window sized); None in Classic, which draws straight to the
    /// window as it always has.
    pub fn hd_frame_pass(&mut self, g: &mut Gfx) -> Option<miniquad::RenderPass> {
        if !(active() || crate::enhanced::msaa()) {
            if let Some(t) = self.hd.msaa.take() {
                free_target(g, t);
            }
            return None;
        }
        let size = (self.draw_w as u32, self.draw_h as u32);
        if let Some(t) = self.hd.msaa.take() {
            if t.size == size {
                let pass = t.pass;
                self.hd.msaa = Some(t);
                return Some(pass);
            }
            free_target(g, t);
        }
        let resolved = g.ctx.new_render_texture(miniquad::TextureParams {
            width: size.0,
            height: size.1,
            format: miniquad::TextureFormat::RGBA8,
            ..Default::default()
        });
        let Some((pass, [color, depth])) = msaa_pass(g, resolved, size.0, size.1) else {
            g.ctx.delete_texture(resolved);
            return None;
        };
        self.hd.msaa = Some(MsaaTarget { size, pass, color, depth, resolved });
        Some(pass)
    }

    /// Copies the resolved HD frame to the window, pixel for pixel.
    pub fn hd_present(&mut self, g: &mut Gfx) {
        let Some(t) = &self.hd.msaa else { return };
        present_texture(g, t.resolved, t.size.0 as f32, t.size.1 as f32);
    }
}

/// Copies a frame drawn offscreen (`w` x `h`, a render texture) to the window, pixel for pixel.
pub fn present_texture(g: &mut Gfx, tex: miniquad::TextureId, w: f32, h: f32) {
    use crate::gfx::{Mat4, Mode, Uniforms, Vert};
    let u = Uniforms::flat(&Mat4::ortho(0.0, w, h, 0.0, -1.0, 1.0), &Mat4::identity());
    g.ctx.begin_default_pass(miniquad::PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
    // render textures have their first row at the bottom
    let q = [
        Vert::new(0.0, 0.0, 0.0, 0.0, 1.0),
        Vert::new(w, 0.0, 0.0, 1.0, 1.0),
        Vert::new(w, h, 0.0, 1.0, 0.0),
        Vert::new(0.0, h, 0.0, 0.0, 0.0),
    ];
    g.quad(Mode::Solid, Some(tex), &u, q);
    g.flush();
    g.ctx.end_render_pass();
}

fn free_target(g: &mut Gfx, t: MsaaTarget) {
    g.ctx.delete_render_pass(t.pass);
    for x in [t.color, t.depth, t.resolved] {
        g.ctx.delete_texture(x);
    }
}

// ---- loaders (only called while HD is active) --------------------------------------------------------------------------------

fn finish(g: &mut Gfx, img: &Rgba, w: u32, h: u32) -> Image {
    let small = smaller(img, w, h);
    let img = small.as_ref().unwrap_or(img);
    let tex = g.texture_hd(img);
    track(tex);
    Image { tex: Some(tex), w: w as f32, h: h as f32 }
}

/// An interface picture at twice the original's size instead of the pack's four times: the 800 x 600 screens are drawn at
/// 1.8 times that on a 1080p display, and the hundred or so kept loaded took over four gigabytes of the graphics card's
/// memory. The full size only on a bigger display whose card says it has room.
fn smaller(img: &Rgba, w: u32, h: u32) -> Option<Rgba> {
    if w == 0 || h == 0 || img.w < w * 4 || img.h < h * 4 || img.w % 2 != 0 || img.h % 2 != 0 {
        return None;
    }
    #[cfg(not(test))]
    if miniquad::window::screen_size().1 > 1440.0 && crate::sysdiag::card_memory().is_some_and(|(all, _)| all >= 9000) {
        return None;
    }
    Some(halved(img))
}

/// A picture at half its size: each pixel the mean of four, by their opacity.
fn halved(img: &Rgba) -> Rgba {
    let (w, h) = (img.w as usize / 2, img.h as usize / 2);
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let at = |dx: usize, dy: usize| {
                let k = ((y * 2 + dy) * img.w as usize + x * 2 + dx) * 4;
                &img.px[k..k + 4]
            };
            let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            let a: u32 = four.iter().map(|p| p[3] as u32).sum();
            for c in 0..3 {
                let v = if a > 0 {
                    (four.iter().map(|p| p[c] as u32 * p[3] as u32).sum::<u32>() + a / 2) / a
                } else {
                    four.iter().map(|p| p[c] as u32).sum::<u32>() / 4
                };
                px.push(v as u8);
            }
            px.push(((a + 2) / 4) as u8);
        }
    }
    Rgba { w: w as u32, h: h as u32, px }
}

#[cfg(test)]
mod smaller_tests {
    use super::*;

    #[test]
    fn a_halved_picture_keeps_colours_by_opacity() {
        let img = Rgba { w: 2, h: 2, px: vec![200, 0, 0, 255, 200, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0] };
        assert_eq!(halved(&img).px, [200, 0, 0, 128]);
    }
}

/// ui::load_pcx from the pack. The pack's transparency is the port's magenta key plus the file's own key colour; a load
/// without any key gets the picture fully opaque, as the classic load does.
pub fn load_pcx(g: &mut Gfx, path: &Path, magenta_key: bool, key_rgb: Option<u32>) -> Option<Image> {
    let (mut img, w, h) = pack()?.image(&key_of(path)?)?;
    if !magenta_key && key_rgb.is_none() {
        img.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    }
    Some(finish(g, &img, w, h))
}

/// ui::load_pcx with the magenta key from the pack, its transparency taken from the classic picture: an HD pixel is clear
/// exactly where its classic pixel is the key, opaque elsewhere, and an HD pixel the upscaler left see-through or tinted by
/// the key inside the classic outline takes the classic pixel's colour. For cliffs01.pcx (the water banks' rocks), whose
/// upscaled cuts came out with pink rims and see-through holes in the rock that showed as dark blobs at the cliff corners
/// (docs/FIXES.md 1).
pub fn load_pcx_classic_key(g: &mut Gfx, path: &Path) -> Option<Image> {
    let p = pack()?;
    let (mut img, w, h) = p.image(&key_of(path)?)?;
    let mut low = decode_pcx(&sg_core::fsutil::read_file(path)?).ok()?;
    if low.w != w || low.h != h || img.w != w * p.scale || img.h != h * p.scale {
        return None;
    }
    crate::ui::clear_rock_frames(&mut low);
    let (s, pw, wu, hu) = (p.scale as usize, img.w as usize, w as usize, h as usize);
    let key = |k: usize| low.px[k * 4..k * 4 + 3] == [255, 0, 255];
    // the colour a clear pixel carries: a neighbouring opaque pixel's, so the filtering of the HD texture blends the rock's
    // edge with its own colour instead of the magenta key (the pink rims)
    let bleed: Vec<[u8; 3]> = (0..wu * hu)
        .map(|k| {
            let (x, y) = ((k % wu) as i32, (k / wu) as i32);
            (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                .filter(|&(nx, ny)| nx >= 0 && ny >= 0 && nx < wu as i32 && ny < hu as i32)
                .map(|(nx, ny)| ny as usize * wu + nx as usize)
                .find(|&n| !key(n))
                .map_or([128, 128, 128], |n| [low.px[n * 4], low.px[n * 4 + 1], low.px[n * 4 + 2]])
        })
        .collect();
    // how far a colour leans to the magenta key: red and blue above green
    let pink = |q: &[u8]| q[0].min(q[2]) as i32 - q[1] as i32;
    for (i, q) in img.px.chunks_exact_mut(4).enumerate() {
        let k = i / pw / s * wu + i % pw / s;
        let c = &low.px[k * 4..k * 4 + 3];
        if key(k) {
            q[..3].copy_from_slice(&bleed[k]);
            q[3] = 0;
        } else if q[3] < 250 || pink(q) > pink(c) + 24 {
            q[..3].copy_from_slice(c);
            q[3] = 255;
        } else {
            q[3] = 255;
        }
    }
    Some(finish(g, &img, w, h))
}

/// ui::load_pcx_alpha from the pack: the picture's own key, then the upscaled alpha sheet (white opaque, black clear).
pub fn load_pcx_alpha(g: &mut Gfx, path: &Path, alpha: &Path) -> Option<Image> {
    let p = pack()?;
    let (mut img, w, h) = p.image(&key_of(path)?)?;
    if let Some((a, aw, ah)) = key_of(alpha).and_then(|k| p.image(&k)) {
        if aw == w && ah == h {
            for (c, m) in img.px.chunks_exact_mut(4).zip(a.px.chunks_exact(4)) {
                c[3] = c[3].min(m[0].max(m[1]).max(m[2]));
            }
        }
    }
    Some(finish(g, &img, w, h))
}

/// ui::split_overlay from the pack: the pieces are found on the classic picture, and each HD pixel is kept when a pixel of
/// a kept piece is at or next to its place in the classic picture.
pub fn split_overlay(g: &mut Gfx, path: &Path, rects: &[(f32, f32, f32, f32)]) -> Option<Vec<Image>> {
    let p = pack()?;
    let (img, w, h) = p.image(&key_of(path)?)?;
    let mut low = decode_pcx(&sg_core::fsutil::read_file(path)?).ok()?;
    if low.w != w || low.h != h {
        return None;
    }
    for q in low.px.chunks_exact_mut(4) {
        q[3] = if q[0] == 255 && q[1] == 0 && q[2] == 255 { 0 } else { 255 };
    }
    let label = label_pieces(&low);
    let (wu, hu, s) = (w as usize, h as usize, p.scale as usize);
    let mut out = Vec::new();
    for keep in pieces_in_rects(&label, wu, hu, rects) {
        let near: Vec<bool> = (0..wu * hu)
            .map(|i| {
                let (x, y) = ((i % wu) as i32, (i / wu) as i32);
                (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (nx, ny) = (x + dx, y + dy);
                        nx >= 0 && ny >= 0 && nx < wu as i32 && ny < hu as i32 && keep[label[ny as usize * wu + nx as usize] as usize]
                    })
                })
            })
            .collect();
        let mut part = img.clone();
        let pw = wu * s;
        for (i, q) in part.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % pw / s, i / pw / s);
            if !near[y * wu + x] {
                q[3] = 0;
            }
        }
        out.push(finish(g, &part, w, h));
    }
    Some(out)
}

/// The 8-connected runs of opaque pixels, numbered from 1 (0 = transparent), as ui::split_overlay finds them.
pub(crate) fn label_pieces(img: &Rgba) -> Vec<u32> {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut label = vec![0u32; w * h];
    let mut next = 0u32;
    let mut stack = Vec::new();
    for start in 0..w * h {
        if img.px[start * 4 + 3] == 0 || label[start] != 0 {
            continue;
        }
        next += 1;
        label[start] = next;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if label[j] == 0 && img.px[j * 4 + 3] != 0 {
                        label[j] = next;
                        stack.push(j);
                    }
                }
            }
        }
    }
    label
}

/// Per rectangle, which pieces have a pixel inside it (indexed by label).
pub(crate) fn pieces_in_rects(label: &[u32], w: usize, h: usize, rects: &[(f32, f32, f32, f32)]) -> Vec<Vec<bool>> {
    let n = label.iter().copied().max().unwrap_or(0) as usize;
    rects
        .iter()
        .map(|&(rx, ry, rw, rh)| {
            let mut keep = vec![false; n + 1];
            for y in (ry.max(0.0) as usize)..((ry + rh) as usize).min(h) {
                for x in (rx.max(0.0) as usize)..((rx + rw) as usize).min(w) {
                    keep[label[y * w + x] as usize] = true;
                }
            }
            keep[0] = false;
            keep
        })
        .collect()
}

/// A terrain picture from the pack, for the Curved ground extra's own (curved.rs).
pub fn picture(path: &Path) -> Option<Rgba> {
    Some(pack()?.image(&key_of(path)?)?.0)
}

/// A terrain texture (BMP or TGA under Data/Textures) from the pack, mipmapped like the classic one.
pub fn texture(g: &mut Gfx, path: &Path) -> Option<TextureId> {
    let (img, _, _) = pack()?.image(&key_of(path)?)?;
    Some(g.texture_hd(&img))
}

// ---- sprites ------------------------------------------------------------------------------------------------------------------

/// HD frames of a sprite: the pack's PNGs, decoded when the frame's texture is first needed.
pub struct HdSprite {
    files: Vec<PathBuf>,
    w: u32,
    h: u32,
    scale: u32,
    /// For a sprite drawn in another palette than its file's (colour variants of trees, buildings...): per frame, the colour
    /// change of each source pixel (variant palette minus the file's palette), spread smoothly over the HD pixels.
    delta: Option<Vec<Vec<[i16; 3]>>>,
    /// A picture the game made itself (curved_beds.rs), in place of the files.
    made: Option<Rgba>,
}

/// The pack's frames for a sprite loaded from `flc` (in the palette of `pal` when given), or None when the pack has no
/// matching frames (the classic frames are drawn then).
pub fn sprite(flc: &Path, pal: Option<&Path>, s: &sg_core::sprites::Sprite) -> Option<HdSprite> {
    let p = pack()?;
    let e = p.files.get(&key_of(flc)?)?;
    let dir = e.dir.as_deref()?;
    if e.w != s.w || e.h != s.h || e.frames != s.frames.len() || e.frames == 0 {
        return None;
    }
    let files = (0..e.frames).map(|i| p.path(&format!("{dir}/{i:04}.png"))).collect();
    let delta = match pal {
        Some(pal) => Some(palette_delta(flc, pal)?),
        None => None,
    };
    Some(HdSprite { files, w: e.w, h: e.h, scale: p.scale, delta, made: None })
}

fn palette_delta(flc: &Path, pal: &Path) -> Option<Vec<Vec<[i16; 3]>>> {
    let f = sg_core::flc::decode_flc(&sg_core::fsutil::read_file(flc)?).ok()?;
    let over = sg_core::fsutil::read_file(pal).and_then(|d| sg_core::assets::read_pcx_palette(&d))?;
    let (w, h) = (f.w as usize, f.h as usize);
    Some(
        f.frames
            .iter()
            .map(|fr| {
                let mut d: Vec<Option<[i16; 3]>> = fr
                    .idx
                    .iter()
                    .map(|&c| {
                        let c = c as usize;
                        (c != 255).then(|| [0, 1, 2].map(|k| over[c * 3 + k] as i16 - fr.pal[c * 3 + k] as i16))
                    })
                    .collect();
                // transparent pixels take a neighbour's change, so the smoothing at the outline mixes no zero change in
                let snapshot = d.clone();
                for (i, v) in d.iter_mut().enumerate() {
                    if v.is_none() {
                        let (x, y) = ((i % w) as i32, (i / w) as i32);
                        *v = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1)].iter().find_map(|&(dx, dy)| {
                            let (nx, ny) = (x + dx, y + dy);
                            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                                return None;
                            }
                            snapshot[ny as usize * w + nx as usize]
                        });
                    }
                }
                d.into_iter().map(|v| v.unwrap_or([0; 3])).collect()
            })
            .collect(),
    )
}

impl HdSprite {
    /// A picture made by the game for a sprite of one frame, `w` x `h` in the sprite's pixels.
    pub fn of(img: Rgba, w: u32, h: u32) -> HdSprite {
        HdSprite { files: Vec::new(), w, h, scale: img.w / w.max(1), delta: None, made: Some(img) }
    }

    /// Frame `i` at the pack's resolution.
    pub fn frame(&self, i: usize) -> Option<Rgba> {
        if let Some(m) = &self.made {
            return Some(m.clone());
        }
        let mut img = decode_png(&read_picture(self.files.get(i)?)?)?;
        if img.w != self.w * self.scale || img.h != self.h * self.scale {
            return None;
        }
        if let Some(d) = self.delta.as_ref().and_then(|d| d.get(i)) {
            let (w, h, s) = (self.w as usize, self.h as usize, self.scale as f32);
            let at = |x: usize, y: usize| d[y.min(h - 1) * w + x.min(w - 1)];
            let iw = img.w as usize;
            for (j, q) in img.px.chunks_exact_mut(4).enumerate() {
                let fx = ((j % iw) as f32 + 0.5) / s - 0.5;
                let fy = ((j / iw) as f32 + 0.5) / s - 0.5;
                let (x0, y0) = (fx.floor().max(0.0) as usize, fy.floor().max(0.0) as usize);
                let (tx, ty) = ((fx - x0 as f32).clamp(0.0, 1.0), (fy - y0 as f32).clamp(0.0, 1.0));
                let (a, b, c, e) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                for k in 0..3 {
                    let top = a[k] as f32 * (1.0 - tx) + b[k] as f32 * tx;
                    let bot = c[k] as f32 * (1.0 - tx) + e[k] as f32 * tx;
                    q[k] = (q[k] as f32 + top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        Some(img)
    }
}

/// The recoloured frames kept at a pack of four times the size (a person's frame is some 160 x 160 there).
const OUTFITS: usize = 2000;

impl App {
    /// A person's HD frame in the colours of an outfit, kept with the classic ones; None when there is no HD frame.
    pub(crate) fn hd_outfit_texture(&mut self, g: &mut Gfx, si: usize, i: usize, o: sg_core::bodies::Outfit) -> Option<TextureId> {
        if !active() {
            return None;
        }
        self.hd.sprites.get(&si)?;
        if let Some(&t) = self.outfit_tex.get(&(si, i, o)) {
            return Some(t);
        }
        if !self.outfit_pals.contains_key(&o) {
            let pal = self.swaps.compose(&o)?;
            self.outfit_pals.insert(o, pal);
        }
        let pal = self.fx_umbrella_colours(si, self.outfit_pals[&o], &o);
        let s = &self.sprites[si].s;
        let img = sg_core::sprites::recolour_big(s, i, &pal, &self.hd.sprites[&si].frame(i)?)?;
        self.thin_outfits(g, OUTFITS);
        let t = g.texture_hd(&img);
        self.outfit_tex.insert((si, i, o), t);
        Some(t)
    }
}

// ---- PNG decoding -------------------------------------------------------------------------------------------------------------

/// The PNG decoder moved to sg-core (content packs use it too).
/// HD pictures may be PNG or WebP (sg_core::png::decode_image tells them apart).
pub use sg_core::png::decode_image as decode_png;

/// A pack picture's bytes: the file as named, or the same name with `.webp` for a pack whose pictures were converted to
/// WebP (much smaller to download, see docs/HD.md).
fn read_picture(p: &Path) -> Option<Vec<u8>> {
    sg_core::fsutil::read_file(p).or_else(|| sg_core::fsutil::read_file(p.with_extension("webp")))
}
