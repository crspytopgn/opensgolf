//! Enhanced graphics' wind and seasons (docs/ENHANCED.md, "Wind" and "Seasons"). Drawing only: nothing here touches the
//! simulation, and what varies (the day's wind, which leaves turn first) comes from render-side hashes seeded from the save,
//! never from the game's random generator.
//!
//! **Wind.** Each day (one game month, fx_light.rs) has a wind: a direction and a strength from a hash of the course and the
//! day, with gusts running across the course along it. Trees, palms, bushes and tall grasses lean and sway with it: the
//! sprite is drawn as a few horizontal strips whose corners are moved along the screen's right, more the higher they are
//! (the ground point stays where it is), so the art bends like a stem instead of sliding. Flags fly downwind: the art
//! (whose flag always points right) is mirrored about its pole when the wind blows to the left of the screen. The rain's
//! slant and the clouds' drift follow the same wind (fx_light.rs). Hit-testing and the drawing order are untouched: only the
//! drawn corners move, a few pixels at most.
//!
//! **Seasons.** The game's year runs from March to October. Deciduous trees get blossom flecks in March and April, fresher
//! greens in spring and turn orange, red and gold in September and October (the leaves turn patchily, a few at a time);
//! conifers only freshen in spring, palms and cacti do not change. That is a recoloured copy of each tree frame (foliage
//! picked by hue), made when the season moves on by an eighth and cached. The grass gets fresher or a little golden in the
//! ground's shader, which also lays frost and dew sparkle on early mornings in spring and autumn with the time of day.
use crate::app::App;
use crate::gfx::Gfx;
use miniquad::*;
use sg_core::assets::Rgba;
use sg_core::terrain::TILE_SIZE;
use std::collections::HashMap;

/// What a sprite is, for the wind, the seasons and the evening lights (from its file's name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Other,
    /// Broadleaf trees: they blossom a little in spring and turn in autumn.
    Deciduous,
    /// Flowering trees (dogwood, peach, plum): full of blossom in spring.
    Blossom,
    Conifer,
    Palm,
    Cactus,
    Bush,
    /// Tall grasses, reeds, bamboo, small flowers.
    Grass,
    Flag,
    Building,
    /// Golfers (and their buggies), staff, celebrities, animals and birds.
    Figure,
}

/// Whether a sprite is the body of a building, which can have windows, from its file (as `kind_of`): not the ground, water,
/// platforms and moving parts drawn as layers of their own, a building site, a yardage sign or a placement picture.
pub fn has_windows(rel: &str) -> bool {
    let n = rel.to_ascii_lowercase();
    let layer = ["dirt", "base", "water", "anim", "plat", "const", "status", "wheel", "elev", "scenic"];
    let picture = ["bldgs/1putt", "bldgs/2putt", "bldgs/1drive", "bldgs/2drive"];
    let sign = ["100", "200", "300"];
    kind_of(rel) == Kind::Building && !layer.iter().chain(&sign).any(|k| n.contains(k)) && !picture.iter().any(|k| n.starts_with(k))
}

/// Whether a building's picture (from its file, as `has_windows`) is walls and a roof rather than open ground with a fence
/// round it: the tennis courts, the spa, the pool and the putting green.
pub fn has_walls(rel: &str) -> bool {
    let n = rel.to_ascii_lowercase();
    has_windows(rel) && !["/ten", "/spa", "swim", "putt"].iter().any(|k| n.contains(k))
}

/// A sprite's kind from its file (the path under Flics/, any case).
pub fn kind_of(rel: &str) -> Kind {
    let n = rel.to_ascii_lowercase();
    let has = |k: &str| n.contains(k);
    if has("shadow") {
        return Kind::Other;
    }
    let bird = |b: &&str| n.starts_with(&format!("scenic/{}_", b.to_ascii_lowercase()));
    if ["male/", "female/", "employee/", "celebs/", "animals/", "scenic/dolphin"].iter().any(|k| n.starts_with(k))
        || sg_core::wildlife::BIRDS.iter().any(bird)
    {
        return Kind::Figure;
    }
    if n.starts_with("tees/") {
        return if has("flag") { Kind::Flag } else { Kind::Other };
    }
    if n.starts_with("bldgs/") || n.starts_with("homes/") {
        return if has("flag") {
            Kind::Flag
        } else if has("sign") || has("fence") || has("wall") || has("grill") || has("bag") || has("cars") {
            Kind::Other
        } else {
            Kind::Building
        };
    }
    if n.starts_with("landmarks/") {
        return if ["chapel", "chinesehouse", "lighthouse", "windmill", "barn", "pagoda", "wmill"].iter().any(|k| has(k)) {
            Kind::Building
        } else {
            Kind::Other
        };
    }
    if has("cactus") || has("joshua") {
        return Kind::Cactus;
    }
    if has("palm") || has("drac_") {
        return Kind::Palm;
    }
    if has("pine") || has("fir") || has("spruce") || has("cypress") || has("aerie") {
        return Kind::Conifer;
    }
    if has("dogwood") || has("peach") || has("plum") {
        return Kind::Blossom;
    }
    if has("maple")
        || has("willow")
        || has("elm")
        || has("aspen")
        || has("japanesetree")
        || has("scenic_tree")
        || has("mesquite")
        || has("linkstree")
        || has("cerc_")
        || has("mangrove")
    {
        return Kind::Deciduous;
    }
    if has("brush") || has("rosebush") || has("rhody") || has("bougainvillea") || has("vineyard") || has("heather") {
        return Kind::Bush;
    }
    if has("bamboo")
        || has("cattails")
        || has("ograss")
        || has("drygrass")
        || has("dandelion")
        || has("purpleflowers")
        || has("whiteflowers")
        || has("crabgrass")
    {
        return Kind::Grass;
    }
    Kind::Other
}

/// The kinds of the loaded sprites, and the recoloured (seasonal) tree frames.
#[derive(Default)]
pub struct NatureState {
    kinds: Vec<Kind>,
    /// Whether each sprite is a building's body, which can have windows.
    windowed: Vec<bool>,
    /// Whether each is one with walls (`has_walls`).
    walled: Vec<bool>,
    /// (sprites, sprite_index) lengths the kinds were made for.
    made_for: (usize, usize),
    /// (sprite, frame index) -> (the classic texture it was made from, the season it shows, the recoloured texture).
    season_tex: HashMap<(usize, usize), (TextureId, [u8; 4], TextureId)>,
    /// (sprite, frame index) -> the flag's art points right of its pole.
    flag_right: HashMap<(usize, usize), bool>,
    /// (shadow sprite, frame index, softened) -> (the classic texture it was made from, the shadow mirrored across its
    /// pole's shadow): a flag flying the other way casts its flag's shadow on the other side.
    flag_shadows: HashMap<(usize, usize, bool), (TextureId, TextureId)>,
    /// (sprite, frame index) -> (the classic texture it was made from, its silhouette in white): the morning mist laid
    /// over what stands in it.
    silhouettes: HashMap<(usize, usize), (TextureId, TextureId)>,
}

/// A flag's shadow mirrored across its pole's shadow, for a flag flying the other way: the pole's shadow (the line from
/// the ground point `ax`, `ay` that the pixels nearest it follow) stays where it is and the flag's shadow at its end goes
/// to the line's other side.
pub fn mirror_flag_shadow(img: &Rgba, ax: f32, ay: f32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    // the ground point's pixel, at its centre
    let (ax, ay) = (ax + 0.5, ay + 0.5);
    let mut far = 0f32;
    let pts: Vec<(f32, f32)> = (0..w * h)
        .filter(|&k| img.px[k * 4 + 3] > 0)
        .map(|k| ((k % w) as f32 + 0.5 - ax, (k / w) as f32 + 0.5 - ay))
        .inspect(|&(dx, dy)| far = far.max(dx.hypot(dy)))
        .collect();
    // the pole's shadow: the direction of the pixels in the nearer part of the shadow (the flag's is at the far end)
    let (mut sx, mut sy) = (0f32, 0f32);
    for &(dx, dy) in &pts {
        let d = dx.hypot(dy);
        if d > 1.0 && d < 0.5 * far {
            sx += dx / d;
            sy += dy / d;
        }
    }
    let l = sx.hypot(sy);
    if l < 1e-3 {
        return img.clone();
    }
    let (ux, uy) = (sx / l, sy / l);
    let mut out = Rgba::new(img.w, img.h);
    for y in 0..h {
        for x in 0..w {
            let (vx, vy) = (x as f32 + 0.5 - ax, y as f32 + 0.5 - ay);
            let d = vx * ux + vy * uy;
            let (rx, ry) = (2.0 * d * ux - vx + ax, 2.0 * d * uy - vy + ay);
            let (sx, sy) = (rx.floor() as i32, ry.floor() as i32);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let (s, o) = ((sy as usize * w + sx as usize) * 4, (y * w + x) * 4);
                out.px[o..o + 4].copy_from_slice(&img.px[s..s + 4]);
            }
        }
    }
    out
}

/// A frame's silhouette: white where it is drawn, with its alpha (the mist's veil is drawn with it in the mist's colour).
pub fn silhouette(img: &Rgba) -> Rgba {
    let mut out = img.clone();
    for p in out.px.chunks_exact_mut(4) {
        p[0] = 255;
        p[1] = 255;
        p[2] = 255;
    }
    out
}

/// The day's wind: towards where it blows (unit, world x and z), its strength (0 calm to 1 a strong breeze) and how much of
/// it is across the screen (-1 to the left .. 1 to the right).
#[derive(Clone, Copy, Debug, Default)]
pub struct Wind {
    pub dir: [f32; 2],
    pub k: f32,
    pub screen_x: f32,
}

/// The seasons' weights now (0..1 each, already scaled for the theme).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Season {
    /// Fresh spring greens.
    pub fresh: f32,
    /// Blossom on the trees.
    pub blossom: f32,
    /// Autumn colours.
    pub autumn: f32,
    /// Frost on the grass (early mornings, with the time of day).
    pub frost: f32,
    /// Dew sparkle (early mornings, with the time of day).
    pub dew: f32,
    /// Snow lying on the trees and roofs (fx_winter.rs).
    pub snow: f32,
}

/// How a sprite is bent this frame: its top moved `lean` times its height along the screen's right (the bend grows as
/// height^curve), and mirrored about its ground point (a flag flying the other way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub lean: f32,
    pub curve: f32,
    pub flip: bool,
}

impl Bend {
    /// How far right a point `y` above the ground point goes, of a picture reaching `t` above it.
    pub fn shift(&self, y: f32, t: f32) -> f32 {
        if y > 0.0 && t > 0.0 {
            self.lean * t * (y / t).powf(self.curve)
        } else {
            0.0
        }
    }
}

/// A sprite's corners in strips: each quad's four corners (x right, y up, both relative to the ground point; texture u, v)
/// for a picture spanning l..r and b..t (b below the ground point, t above it). Without a bend, the plain quad.
pub fn strips(l: f32, r: f32, t: f32, b: f32, bend: Bend) -> Vec<[(f32, f32, f32, f32); 4]> {
    let (l, r, ul, ur) = if bend.flip { (-r, -l, 1.0, 0.0) } else { (l, r, 0.0, 1.0) };
    let tv = |y: f32| if t - b > 0.0 { (t - y) / (t - b) } else { 0.0 };
    let mut rows: Vec<f32> = Vec::with_capacity(7);
    if bend.lean != 0.0 && t > 0.0 {
        for k in [1.0, 0.72, 0.47, 0.24] {
            rows.push(t * k);
        }
        if b < 0.0 {
            rows.push(0.0);
        }
    } else {
        rows.push(t);
    }
    rows.push(b);
    rows.windows(2)
        .map(|w| {
            let (y0, y1) = (w[0], w[1]);
            let (o0, o1) = (bend.shift(y0, t), bend.shift(y1, t));
            [(l + o0, y0, ul, tv(y0)), (r + o0, y0, ur, tv(y0)), (r + o1, y1, ur, tv(y1)), (l + o1, y1, ul, tv(y1))]
        })
        .collect()
}

fn hash3(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth 1D value noise (0..1).
fn vnoise(x: f32, salt: u32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let f = f * f * (3.0 - 2.0 * f);
    let a = unit(hash3(i as i32 as u32, salt, 7));
    let b = unit(hash3((i as i32 + 1) as u32, salt, 7));
    a + (b - a) * f
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How a kind moves in the wind: (lean at full wind, sway, sway frequency in Hz, bend curve).
fn sway_params(k: Kind) -> Option<(f32, f32, f32, f32)> {
    Some(match k {
        Kind::Deciduous | Kind::Blossom => (0.040, 0.012, 0.55, 1.6),
        Kind::Conifer => (0.024, 0.008, 0.45, 1.8),
        Kind::Palm => (0.075, 0.024, 0.38, 2.2),
        Kind::Bush => (0.035, 0.018, 0.85, 1.3),
        Kind::Grass => (0.090, 0.040, 1.20, 1.2),
        _ => return None,
    })
}

/// The season's weights at calendar month `m` (3.0 the start of March .. 11.0 the end of October) for `theme` (the exe's
/// order: parkland, desert, tropical, links), and the mornings' frost and dew at day phase `phase` (None: no time of day).
pub fn season_at(m: f32, theme: u8, phase: Option<f32>) -> Season {
    // per theme: autumn colours, blossom, freshness, frost (none where the theme has no winter: the desert and the
    // tropics)
    let (ka, kb, kf, kc) = match theme {
        1 => (0.35, 0.3, 0.5, 0.0),
        2 => (0.0, 0.0, 0.4, 0.0),
        3 => (0.85, 0.6, 1.0, 1.0),
        _ => (1.0, 1.0, 1.0, 1.0),
    };
    let fresh = 1.0 - smoothstep(4.6, 5.8, m);
    let blossom = smoothstep(2.9, 3.25, m) * (1.0 - smoothstep(4.3, 5.0, m));
    let autumn = smoothstep(8.7, 10.3, m);
    let mut s = Season { fresh: fresh * kf, blossom: blossom * kb, autumn: autumn * ka, frost: 0.0, dew: 0.0, snow: 0.0 };
    if let Some(p) = phase {
        // early morning: from dawn to about mid morning
        let morning = if p > 0.95 { smoothstep(0.95, 1.0, p) } else { 1.0 - smoothstep(0.07, 0.2, p) };
        let cold = (1.0 - smoothstep(3.6, 4.6, m)).max(smoothstep(9.4, 10.6, m));
        let mild = (1.0 - smoothstep(4.6, 5.6, m)).max(smoothstep(8.4, 9.4, m));
        s.frost = cold * morning * kc;
        s.dew = mild * morning;
    }
    s
}

/// The season as cache keys of eighths: (fresh, blossom, autumn, snow), for a frame of `kind`.
fn season_key(s: &Season, kind: Kind) -> [u8; 4] {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 8.0).round() as u8;
    match kind {
        Kind::Deciduous | Kind::Blossom => [q(s.fresh), q(s.blossom), q(s.autumn), q(s.snow)],
        Kind::Conifer => [q(s.fresh * 0.5), 0, 0, q(s.snow)],
        Kind::Bush | Kind::Building => [0, 0, 0, q(s.snow)],
        _ => [0; 4],
    }
}

/// Snow on a frame (`snow` 0..1): every column's top pixels turn white (a cap on a crown, a ridge on a roof), deeper with
/// more snow, and on trees a dusting over the lit, upper part of the foliage. White keeps the art's own shading, a little
/// blue in its darker pixels, so the sprite still reads.
fn snow_on(img: &mut Rgba, kind: Kind, snow: f32, salt: u32, scale: u32) {
    if snow <= 0.0 {
        return;
    }
    let (w, h) = (img.w as usize, img.h as usize);
    let tree = matches!(kind, Kind::Deciduous | Kind::Blossom | Kind::Conifer | Kind::Bush);
    let depth = (1.0 + snow * if tree { 3.0 } else { 2.0 }).round() as usize * scale as usize;
    let whiten = |p: &mut [u8], k: f32| {
        let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        let v = (0.62 + 0.55 * l).min(1.0);
        let c = [0.93 + 0.07 * l, 0.95 + 0.05 * l, 1.0];
        for i in 0..3 {
            p[i] = (p[i] as f32 + (c[i] * v * 255.0 - p[i] as f32) * k).round().clamp(0.0, 255.0) as u8;
        }
    };
    // the top of each column, and of each run of pixels below a gap (the tiers of a pine, a roof's lower eaves)
    for x in 0..w {
        let mut run = 0usize;
        // (in a high-resolution picture a gap thinner than a classic pixel is none)
        let mut clear = scale;
        for y in 0..h {
            let k = (y * w + x) * 4;
            if img.px[k + 3] == 0 {
                clear += 1;
                run = 0;
                continue;
            }
            if clear >= scale {
                run = depth;
            }
            clear = 0;
            if run > 0 {
                let edge = if run + scale as usize > depth { 1.0 } else { 0.85 };
                whiten(&mut img.px[k..k + 4], edge * snow.clamp(0.6, 1.0));
                run -= 1;
            }
        }
    }
    // roofs: the art paints them in darker, greyer or browner shades than the light walls; in the upper part of the
    // building those pixels take the snow, as do the tops of each column (the ridges, spires and eaves)
    if kind == Kind::Building {
        let limit = h * 55 / 100;
        for y in 0..limit {
            for x in 0..w {
                let k = (y * w + x) * 4;
                if img.px[k + 3] == 0 {
                    continue;
                }
                let (r, g, b) = (img.px[k] as f32 / 255.0, img.px[k + 1] as f32 / 255.0, img.px[k + 2] as f32 / 255.0);
                let (_, sat, v) = rgb_to_hsv(r, g, b);
                if v < 0.62 && sat < 0.5 {
                    let k2 = (1.0 - v / 0.62).min(0.6) + 0.4;
                    whiten(&mut img.px[k..k + 4], (0.9 * snow.clamp(0.5, 1.0) * k2).min(0.9));
                }
            }
        }
    }
    // a dusting over the upper two thirds of a tree's lit foliage
    if tree {
        for y in 0..h * 2 / 3 {
            for x in 0..w {
                let k = (y * w + x) * 4;
                if img.px[k + 3] == 0 {
                    continue;
                }
                let l = (0.299 * img.px[k] as f32 + 0.587 * img.px[k + 1] as f32 + 0.114 * img.px[k + 2] as f32) / 255.0;
                let hp = unit(hash3((x as u32 / scale) >> 1, y as u32 / scale, salt ^ 0x5a0));
                if l > 0.32 && hp < snow * 0.45 {
                    whiten(&mut img.px[k..k + 4], 0.8);
                }
            }
        }
    }
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d <= 1e-6 {
        0.0
    } else if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx > 0.0 { d / mx } else { 0.0 }, mx)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (r + m, g + m, b + m)
}

/// A tree frame in the season `key` (eighths of freshness, blossom and autumn); `salt` varies the colours between kinds of
/// tree. Only foliage (green hues) changes; trunks, shadows and the transparent key stay.
pub fn recolour(img: &Rgba, kind: Kind, key: [u8; 4], salt: u32, scale: u32) -> Rgba {
    let mut out = recolour_leaves(img, kind, [key[0], key[1], key[2]], salt, scale);
    snow_on(&mut out, kind, key[3] as f32 / 8.0, salt, scale);
    out
}

fn recolour_leaves(img: &Rgba, kind: Kind, key: [u8; 3], salt: u32, scale: u32) -> Rgba {
    let (fresh, blossom, autumn) = (key[0] as f32 / 8.0, key[1] as f32 / 8.0, key[2] as f32 / 8.0);
    let tsalt = unit(hash3(salt, 3, 9));
    let mut out = img.clone();
    let w = img.w as usize;
    for (k, p) in out.px.chunks_exact_mut(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        // (a high-resolution picture turns leaf by leaf as the classic one does)
        let (x, y) = ((k % w) as u32 / scale, (k / w) as u32 / scale);
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (mut h, mut s, mut v) = rgb_to_hsv(r, g, b);
        if !(48.0..=178.0).contains(&h) || s < 0.12 || v < 0.04 {
            continue;
        }
        let hp = unit(hash3(x, y, salt));
        // blossom: flecks in small clusters, shaded by the leaf they sit on
        if blossom > 0.0 {
            let dens = match kind {
                Kind::Blossom => 0.32,
                Kind::Deciduous => 0.05 + 0.08 * tsalt,
                _ => 0.0,
            };
            let hc = unit(hash3(x >> 1, y >> 1, salt ^ 0x5bd1));
            if hc < dens * blossom && v > 0.18 {
                let c = if (kind == Kind::Blossom && salt & 1 == 0) || tsalt < 0.5 { [1.0, 0.72, 0.84] } else { [1.0, 0.96, 0.95] };
                let shade = 0.62 + 0.55 * v.min(0.7) + 0.08 * hp;
                p[0] = (c[0] * shade * 255.0).clamp(0.0, 255.0) as u8;
                p[1] = (c[1] * shade * 255.0).clamp(0.0, 255.0) as u8;
                p[2] = (c[2] * shade * 255.0).clamp(0.0, 255.0) as u8;
                continue;
            }
        }
        // spring: a fresher, slightly yellower green
        h -= 9.0 * fresh;
        s = (s * (1.0 + 0.12 * fresh)).min(1.0);
        v = (v * (1.0 + 0.07 * fresh)).min(1.0);
        // autumn: the leaves turn a few at a time, darker ones red, lighter ones gold
        if autumn > 0.0 && matches!(kind, Kind::Deciduous | Kind::Blossom) {
            let turn = smoothstep(hp * 0.75, hp * 0.75 + 0.25, autumn);
            let pick = (0.35 * v + 0.25 * unit(hash3(x >> 1, y >> 1, salt ^ 0x77)) + 0.75 * tsalt - 0.22).clamp(0.0, 1.0);
            let target = 3.0 + 50.0 * pick;
            // the short way round the hue circle
            let d = (target - h + 540.0).rem_euclid(360.0) - 180.0;
            h += d * turn;
            s = (s * (1.0 + 0.45 * turn) + 0.08 * turn).min(1.0);
            v = (v * (1.0 + 0.32 * turn) + 0.05 * turn).min(1.0);
        }
        let (r, g, b) = hsv_to_rgb(h, s, v);
        p[0] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
        p[1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
        p[2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// A hash of a string (a sprite's file), for per-tree colour variation.
fn name_hash(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

impl NatureState {
    /// Forgets what was worked out by the sprites' numbers alone: other sprites take them (App::load_theme).
    pub(crate) fn forget(&mut self) {
        self.made_for = (0, 0);
        self.flag_right.clear();
    }
}

impl App {
    /// The kind of sprite `si` (its file's name, cached).
    pub(crate) fn fx_kind(&mut self, si: usize) -> Kind {
        let n = &mut self.fx.nature;
        if n.made_for != (self.sprites.len(), self.sprite_index.len()) {
            n.kinds = vec![Kind::Other; self.sprites.len()];
            n.windowed = vec![false; self.sprites.len()];
            n.walled = vec![false; self.sprites.len()];
            for (key, v) in &self.sprite_index {
                if let Some(i) = *v {
                    if i < n.kinds.len() {
                        let file = key.split('|').next().unwrap_or("");
                        n.kinds[i] = kind_of(file);
                        n.windowed[i] = has_windows(file);
                        n.walled[i] = has_walls(file);
                    }
                }
            }
            // (a golfer with an umbrella is one still, fx_umbrella.rs)
            for (copy, body) in self.fx.umbrellas.copies() {
                n.kinds[copy] = n.kinds[body];
            }
            n.made_for = (self.sprites.len(), self.sprite_index.len());
        }
        n.kinds.get(si).copied().unwrap_or(Kind::Other)
    }

    /// Whether sprite `si` is the body of a building (`has_windows`, cached with its kind).
    pub(crate) fn fx_has_windows(&mut self, si: usize) -> bool {
        self.fx_kind(si) == Kind::Building && self.fx.nature.windowed.get(si).copied().unwrap_or(false)
    }

    /// Whether sprite `si` is a building with walls (`has_walls`).
    pub(crate) fn fx_walled(&mut self, si: usize) -> bool {
        self.fx_kind(si) == Kind::Building && self.fx.nature.walled.get(si).copied().unwrap_or(false)
    }

    /// The colour salt of sprite `si` (its file and palette).
    fn fx_salt(&self, si: usize) -> u32 {
        self.sprite_index.iter().find(|(_, v)| **v == Some(si)).map(|(k, _)| name_hash(k)).unwrap_or(si as u32)
    }

    /// The day's wind (render-side hash of the course and the day; rainy days are windier). `SG_FX_WIND=strength` or
    /// `SG_FX_WIND=strength,degrees` (0 blows to the screen's right, 90 away from the viewer) fixes it for stills.
    pub(crate) fn fx_wind_of(&self, day: u32, rain: f32, rot: &[f32; 16]) -> Wind {
        let h = crate::fx_light::hash_of(&[self.fx_seed(), day, 0x7769_6e64]);
        let mut k = 0.12 + 0.75 * unit(h).powf(1.4) + 0.25 * rain;
        let (r, u) = ([rot[0], rot[8]], [rot[1], rot[9]]);
        let mut dir = {
            let a = unit(hash3(h, 1, 2)) * std::f32::consts::TAU;
            [a.cos(), a.sin()]
        };
        if let Ok(v) = std::env::var("SG_FX_WIND") {
            let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let Some(&s) = p.first() {
                k = s;
            }
            if let Some(&deg) = p.get(1) {
                // relative to the screen: along its right, turned towards its top
                let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
                let ul = u[0].hypot(u[1]).max(1e-4);
                let rl = r[0].hypot(r[1]).max(1e-4);
                let d = [r[0] / rl * c + u[0] / ul * s, r[1] / rl * c + u[1] / ul * s];
                let l = d[0].hypot(d[1]).max(1e-4);
                dir = [d[0] / l, d[1] / l];
            }
        }
        let rl = r[0].hypot(r[1]).max(1e-4);
        let screen_x = (dir[0] * r[0] + dir[1] * r[1]) / rl;
        Wind { dir, k: k.clamp(0.0, 1.2), screen_x }
    }

    /// The calendar month now (3.0 the start of March .. 11.0 the end of October), from the game's calendar tick.
    /// `SG_FX_MONTH` fixes it for stills (e.g. 10 for early October, 4.5 for mid April).
    pub(crate) fn fx_month(&self) -> f32 {
        if let Some(m) = std::env::var("SG_FX_MONTH").ok().and_then(|v| v.parse::<f32>().ok()) {
            return m.clamp(3.0, 10.999);
        }
        // the date (sg_core::extras::Calendar), moving between ticks at the calendar's own pace
        let t = self.date() as f32 + self.tick_fraction() * sg_core::extras::Calendar::rate(&self.club.extras);
        3.0 + (t / crate::fx_light::DAY_TICKS as f32).rem_euclid(8.0)
    }

    /// How sprite `si` (of kind `kind`) at (x, z) bends in the wind this frame, or None when it does not move.
    pub(crate) fn fx_sway(&mut self, si: usize, frame_index: usize, x: f32, z: f32) -> Option<Bend> {
        let a = self.fx.atmos;
        if a.wind.k <= 0.0 {
            return None;
        }
        let kind = self.fx_kind(si);
        if kind == Kind::Flag {
            // the art's flag points right of the pole: mirrored when the wind blows to the screen's left
            let right = *self.fx.nature.flag_right.entry((si, frame_index)).or_insert_with(|| {
                let sp = &self.sprites[si].s;
                let img = sp.frame(frame_index);
                let (mut m, mut n) = (0.0f32, 0.0f32);
                for (k, p) in img.px.chunks_exact(4).enumerate() {
                    if p[3] > 0 {
                        m += (k % img.w as usize) as f32;
                        n += 1.0;
                    }
                }
                n == 0.0 || m / n >= sp.anchor_x as f32
            });
            let flip = (a.wind.screen_x < -0.2) == right && a.wind.screen_x.abs() > 0.2 && a.wind.k > 0.08;
            return flip.then_some(Bend { lean: 0.0, curve: 1.0, flip: true });
        }
        let (lean_k, osc_k, freq, curve) = sway_params(kind)?;
        let w = a.wind;
        let t = self.fx.time;
        // gusts run across the course along the wind, about one every few seconds
        let along = (x * w.dir[0] + z * w.dir[1]) / (7.0 * TILE_SIZE);
        let gust = 0.5 + 0.5 * vnoise(t * 0.35 - along, 11) + 0.25 * vnoise(t * 1.1 - along * 2.0, 12);
        let ph = unit(hash3(x.to_bits(), z.to_bits(), 5)) * std::f32::consts::TAU;
        let f = freq * (0.85 + 0.3 * unit(hash3(z.to_bits(), x.to_bits(), 6)));
        let osc = (t * f * std::f32::consts::TAU + ph).sin() + 0.35 * (t * f * 2.3 * std::f32::consts::TAU + ph * 1.7).sin();
        let side = w.screen_x;
        let lean = w.k * gust * lean_k * side + w.k * osc_k * osc * (0.45 + 0.55 * gust) * (0.4 + 0.6 * side.abs());
        Some(Bend { lean, curve, flip: false })
    }

    /// What the newer effects change about a sprite's body as draw_props draws it: its texture (the season's colours), its
    /// bend in the wind and its windows' glow with that glow's strength.
    #[allow(clippy::type_complexity)]
    pub(crate) fn fx_sprite_extras(
        &mut self,
        g: &mut Gfx,
        si: usize,
        view: i32,
        p: &crate::app::Prop,
        tex: TextureId,
    ) -> (TextureId, Option<Bend>, Option<(TextureId, f32)>) {
        let s = crate::fx::settings();
        let fi = self.sprites[si].s.frame_index(view, p.frame);
        let seasonal = s.seasons || self.fx.atmos.season.snow > 0.0;
        let tex2 = if seasonal && p.outfit.is_none() { self.fx_season_texture(g, si, fi, tex).unwrap_or(tex) } else { tex };
        // lit by the sun of the hour (fx_relight.rs; not what lies on the ground, nor the blurred trees past the land)
        let tex2 = if p.flat || p.beyond > 0.0 { tex2 } else { self.fx_sunlit(g, si, fi, tex2).unwrap_or(tex2) };
        let bend = if s.wind { self.fx_sway(si, fi, p.x, p.z) } else { None };
        let night = self.fx.atmos.night;
        let glow = if s.window_lights && night > 0.0 { self.fx_window_glow(g, si, fi, tex).map(|t| (t, night)) } else { None };
        (tex2, bend, glow)
    }

    /// How what sprite `body` shows at (x, z) leans this frame, for its shadow to go with it; None when it stands still (or
    /// is a flag, which is mirrored instead).
    pub(crate) fn fx_shadow_sway(&mut self, body: usize, frame_index: usize, x: f32, z: f32) -> Option<Bend> {
        if !crate::fx::settings().wind {
            return None;
        }
        self.fx_sway(body, frame_index, x, z).filter(|b| b.lean != 0.0)
    }

    /// Whether the flag of sprite `body` (a pin's flag) flies mirrored this frame (the wind blowing it the other way).
    pub(crate) fn fx_flag_flipped(&mut self, body: usize, frame_index: usize, x: f32, z: f32) -> bool {
        crate::fx::settings().wind && self.fx_kind(body) == Kind::Flag && self.fx_sway(body, frame_index, x, z).is_some_and(|b| b.flip)
    }

    /// The art's shadow of a flag flying the other way: the shadow frame (softened when `soft`) mirrored across its pole's
    /// shadow (cached), or None when the flag flies as drawn.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fx_flag_shadow(
        &mut self,
        g: &mut Gfx,
        si: usize,
        frame_index: usize,
        body: usize,
        body_frame: usize,
        x: f32,
        z: f32,
        soft: bool,
        classic: TextureId,
    ) -> Option<TextureId> {
        if !self.fx_flag_flipped(body, body_frame, x, z) {
            return None;
        }
        let key = (si, frame_index, soft);
        if let Some(&(src, t)) = self.fx.nature.flag_shadows.get(&key) {
            if src == classic {
                return Some(t);
            }
            g.ctx.delete_texture(t);
        }
        let sp = &self.sprites[si].s;
        let frame = sp.frame(frame_index);
        let img = mirror_flag_shadow(&frame, sp.anchor_x as f32, sp.anchor_y as f32);
        let t = g.texture(&if soft { crate::fx::soften_shadow(&img) } else { img }, false);
        self.fx.nature.flag_shadows.insert(key, (classic, t));
        Some(t)
    }

    /// How thickly the mist veils what stands at (x, z) (0 none .. 0.55), as the ground's shader lays it there: thicker
    /// in low ground (fx_glsl.rs `misty`, without its drift and the hollows' share).
    pub(crate) fn fx_mist_at(&self, x: f32, z: f32) -> f32 {
        let a = &self.fx.atmos;
        if a.mist <= 0.0 {
            return 0.0;
        }
        let (level, depth) = self.fx.mist_level;
        let low = ((level - self.terrain.height_at(x, z)) / depth.max(1.0) + 0.5).clamp(0.0, 1.0);
        (a.mist * (0.08 + 0.3 * low + 0.12).clamp(0.0, 1.0) * 0.8).min(0.55)
    }

    /// A frame's white silhouette (cached), the mist's veil over it.
    pub(crate) fn fx_silhouette(&mut self, g: &mut Gfx, si: usize, frame_index: usize, classic: TextureId) -> TextureId {
        if let Some(&(src, t)) = self.fx.nature.silhouettes.get(&(si, frame_index)) {
            if src == classic {
                return t;
            }
            g.ctx.delete_texture(t);
        }
        if self.fx.nature.silhouettes.len() > 3000 {
            for (_, (_, t)) in self.fx.nature.silhouettes.drain() {
                g.ctx.delete_texture(t);
            }
        }
        let t = g.texture(&silhouette(&self.sprites[si].s.frame(frame_index)), false);
        self.fx.nature.silhouettes.insert((si, frame_index), (classic, t));
        t
    }

    /// A frame in the season's colours as [`App::fx_season_texture`] draws it, or None when the season leaves it alone,
    /// and how many times the original's size it is.
    pub(crate) fn fx_season_picture(&mut self, si: usize, frame_index: usize) -> Option<(Rgba, u32)> {
        // (that texture is made first, for this frame's season)
        let &(_, key, _) = self.fx.nature.season_tex.get(&(si, frame_index))?;
        let kind = self.fx_kind(si);
        if self.fx.atmos.season == Season::default() || season_key(&self.fx.atmos.season, kind) != key {
            return None;
        }
        let salt = self.fx_salt(si);
        let (img, scale) = self.drawn_frame(si, frame_index);
        Some((recolour(&img, kind, key, salt, scale), scale))
    }

    /// The seasonal colours of a tree frame (cached), or None for the classic art.
    pub(crate) fn fx_season_texture(&mut self, g: &mut Gfx, si: usize, frame_index: usize, classic: TextureId) -> Option<TextureId> {
        let season = self.fx.atmos.season;
        if season == Season::default() {
            return None;
        }
        let kind = self.fx_kind(si);
        let key = season_key(&season, kind);
        if key == [0; 4] {
            return None;
        }
        if let Some(&(src, k, t)) = self.fx.nature.season_tex.get(&(si, frame_index)) {
            if src == classic && k == key {
                return Some(t);
            }
            g.ctx.delete_texture(t);
            self.fx.nature.season_tex.remove(&(si, frame_index));
        }
        if self.fx.nature.season_tex.len() > 3000 {
            for (_, (_, _, t)) in self.fx.nature.season_tex.drain() {
                g.ctx.delete_texture(t);
            }
        }
        let salt = self.fx_salt(si);
        let (img, scale) = self.drawn_frame(si, frame_index);
        let img = recolour(&img, kind, key, salt, scale);
        let t = App::made_texture(g, &img, scale);
        self.fx.nature.season_tex.insert((si, frame_index), (classic, key, t));
        Some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_shadow_mirrors_across_its_pole() {
        // a 26 x 35 shadow: the pole's from the ground point (2, 33) up to the right, the flag's a blob above its far end
        let mut img = Rgba::new(26, 35);
        let mut put = |x: usize, y: usize| img.px[(y * 26 + x) * 4 + 3] = 200;
        for i in 0..18 {
            put(2 + i, 33 - i);
        }
        for (x, y) in [(18, 12), (19, 12), (20, 12), (19, 11), (20, 11), (21, 11)] {
            put(x, y);
        }
        let out = mirror_flag_shadow(&img, 2.0, 33.0);
        let a = |im: &Rgba, x: usize, y: usize| im.px[(y * 26 + x) * 4 + 3];
        // the pole's shadow stays
        assert!((0..12).all(|i| a(&out, 2 + i, 33 - i) > 0));
        // the blob above the line goes below it
        let above = |im: &Rgba| {
            (0..35).flat_map(|y| (0..26).map(move |x| (x, y))).filter(|&(x, y)| a(im, x, y) > 0 && (x as i32 + y as i32) < 34).count()
        };
        let below = |im: &Rgba| {
            (0..35).flat_map(|y| (0..26).map(move |x| (x, y))).filter(|&(x, y)| a(im, x, y) > 0 && (x as i32 + y as i32) > 36).count()
        };
        assert!(above(&img) >= 5 && below(&img) == 0);
        assert!(below(&out) >= 4 && above(&out) <= 1, "{} {}", above(&out), below(&out));
    }

    #[test]
    fn a_silhouette_is_white_with_the_art_alpha() {
        let mut img = Rgba::new(2, 1);
        img.px.copy_from_slice(&[10, 20, 30, 255, 40, 50, 60, 0]);
        assert_eq!(silhouette(&img).px, vec![255, 255, 255, 255, 255, 255, 255, 0]);
    }

    #[test]
    fn kinds_from_names() {
        assert_eq!(kind_of("Trees/TreeMapleLarge.flc"), Kind::Deciduous);
        assert_eq!(kind_of("Trees/TreePineFirLg.flc"), Kind::Conifer);
        assert_eq!(kind_of("Trees/Tropic/TreePalm/TreePalmLg.flc"), Kind::Palm);
        assert_eq!(kind_of("Trees/Desert/CactusA_Lg.flc"), Kind::Cactus);
        assert_eq!(kind_of("Scenic/Dogwood.flc"), Kind::Blossom);
        assert_eq!(kind_of("Tees/FlagPARK_open.flc"), Kind::Flag);
        assert_eq!(kind_of("Bldgs/Park/clubL1.flc"), Kind::Building);
        assert!(has_windows("Bldgs/Park/clubL1.flc") && has_windows("Homes/Sum_home") && has_windows("Landmarks/wmillA"));
        for other in ["bldgs/links/CastleL2_dirt", "bldgs/park/100DRL1", "Bldgs/1Drive", "bldgs/park/Houseconst", "Trees/Oak"] {
            assert!(!has_windows(other), "{other}");
        }
        assert!(has_walls("Bldgs/Park/clubL1.flc") && !has_walls("bldgs/park/tenL1") && !has_walls("bldgs/park/puttL1"));
        assert_eq!(kind_of("Bldgs/Park/clubL1Shadow.flc"), Kind::Other);
        for f in ["Male/MalePSS_Cart", "Female/FemaleSkTT_sq", "Celebs/x_SQ", "Employee/GKWalk", "Animals/Duck_SQ", "Scenic/Eagle_SQ"] {
            assert_eq!(kind_of(&format!("{f}.flc")), Kind::Figure);
        }
        assert_eq!(kind_of("Animals/Duck_SQShadow.flc"), Kind::Other);
    }

    #[test]
    fn strips_keep_the_ground_point() {
        let b = Bend { lean: 0.1, curve: 1.5, flip: false };
        let q = strips(-10.0, 10.0, 40.0, -5.0, b);
        assert_eq!(q.len(), 5);
        // the top moved by lean times the height, the ground row and below not at all
        assert!((q[0][0].0 - (-10.0 + 4.0)).abs() < 1e-4);
        assert_eq!(q[4][0].0, -10.0);
        assert_eq!(q[4][3].0, -10.0);
        // the strips meet
        for w in q.windows(2) {
            assert_eq!(w[0][3], w[1][0]);
        }
        // a flip mirrors about the ground point and swaps u
        let f = strips(-2.0, 8.0, 10.0, 0.0, Bend { lean: 0.0, curve: 1.0, flip: true });
        assert_eq!(f.len(), 1);
        assert_eq!((f[0][0].0, f[0][0].2), (-8.0, 1.0));
    }

    #[test]
    fn seasons_through_the_year() {
        let spring = season_at(3.5, 0, None);
        assert!(spring.blossom > 0.9 && spring.fresh > 0.9 && spring.autumn == 0.0);
        let summer = season_at(7.0, 0, None);
        assert_eq!((summer.blossom, summer.fresh, summer.autumn), (0.0, 0.0, 0.0));
        assert!(season_at(10.5, 0, None).autumn > 0.95);
        // the tropics have no autumn
        assert_eq!(season_at(10.5, 2, None).autumn, 0.0);
        // frost at dawn in March, none at midday
        assert!(season_at(3.2, 0, Some(0.03)).frost > 0.9);
        assert_eq!(season_at(3.2, 0, Some(0.5)).frost, 0.0);
    }

    #[test]
    fn autumn_turns_green_leaves_only() {
        let mut img = Rgba::new(4, 1);
        img.px.copy_from_slice(&[40, 120, 30, 255, 120, 80, 40, 255, 40, 120, 30, 0, 50, 140, 40, 255]);
        let o = recolour(&img, Kind::Deciduous, [0, 0, 8, 0], 1, 1);
        // the leaf is now warm, the trunk and the transparent pixel untouched
        assert!(o.px[0] > o.px[1]);
        assert_eq!(&o.px[4..12], &img.px[4..12]);
    }
}
