//! The world map (property chooser, 0x46f550; the port's own other side of the globe, for the properties of world packs,
//! docs/MODDING.md) and the TRACTS FOR SALE screen (0x4587a0), on the disc's art. Layouts follow
//! docs/UI_SCREENS2.md 3 and 4 and docs/UI_SCREENS.md 10; the exe's text positions are the tops of the text, ours are baselines.

use crate::app::*;
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::ui::{money, rgb, rgba, text_width, wrap_text, Image, Screen as Ui};
use crate::Rect;
use sg_core::land;
use sg_core::lang::{tr, trf};

/// Card origins on WorldBase.pcx, one per property (the exe walks the property records and these together, 0x46f9bd and
/// 0x4703f0: card k is always property k, the deal only gives it a slot's acres and price; issue #143).
pub const CARD_POS: [(f32, f32); 16] = [
    (251.0, 13.0),
    (302.0, 64.0),
    (346.0, 115.0),
    (384.0, 166.0),
    (416.0, 220.0),
    (437.0, 277.0),
    (454.0, 337.0),
    (465.0, 398.0),
    (469.0, 458.0),
    (463.0, 520.0),
    (466.0, 13.0),
    (509.0, 64.0),
    (546.0, 115.0),
    (580.0, 166.0),
    (606.0, 220.0),
    (623.0, 277.0),
];

/// Hover codes beside the property indices (0..15, and the packs' own from 16 to 31).
pub const WORLD_CANCEL: i32 = 100;
pub const WORLD_RESET_SAVE: i32 = 101;
pub const WORLD_LOAD: i32 = 102;
/// The course size and Game boxes a sandbox shows here, as it skips Select Difficulty where a new game has them (the
/// port's own; issue #143). Bottom left, below the pins and left of the cards.
pub const WORLD_SIZE: i32 = 103;
pub const WORLD_STYLE: i32 = 104;
/// The button that turns the globe to the properties packs added, and back (the port's own; there only when a pack has
/// added one): its middle, right below the globe. A click on the globe away from every pin turns it too.
pub const WORLD_TURN: i32 = 105;
/// The expansion's button (expansion.rs), there until the player has it.
pub const WORLD_EXPANSION: i32 = 106;
/// The island that is on no other map (expansion.rs).
pub const WORLD_SECRET: i32 = 110;
/// The question about a ready-made course (ready_ui.rs): its two buttons, and the rest of its box.
pub const WORLD_READY_PLAY: i32 = 107;
pub const WORLD_READY_EMPTY: i32 = 108;
pub const WORLD_NOTHING: i32 = 109;
const TURN_AT: (f32, f32) = (396.0, 500.0);
pub const WORLD_SIZE_RECT: Rect = Rect::new(14.0, 440.0, 300.0, 44.0);
pub const WORLD_STYLE_RECT: Rect = Rect::new(14.0, 492.0, 300.0, 44.0);

/// The art of the globe's other side: none of it the game's own. The page is the player's own WorldBase with the globe's
/// place taken by our drawing of the eastern half and the cards nobody uses painted out.
#[derive(Default)]
pub struct WorldArt {
    base: Image,
    /// That globe at rest once more, drawn over the page's, when an HD pack has it.
    east: Image,
    /// The turn button, plain and lit side by side.
    turn: Image,
    /// That globe on its way round to the Americas (`WEST_STEPS` pictures in rows of four, the last at rest there), when a
    /// property lies there.
    west: Image,
    /// By property slot from 16: a property's own pictures.
    pub icons: Vec<WorldPictures>,
}

/// A world pack's pictures: the round one on its card, the same in the dark blue of a card out of reach, and its course's
/// emblem.
pub struct WorldPictures {
    slot: usize,
    icon: Image,
    dark: Image,
    emblem: Image,
    /// The property's challenge, as each difficulty asks it, and its medals (medals.rs), when the pack has them.
    id: String,
    challenge: Option<[sg_core::medals::Challenge; 4]>,
    medals: Image,
}

/// The globe on WorldBase: its middle and radius, the original's and the free set's.
pub const GLOBE: (f32, f32, f32) = (204.0, 308.0, 192.0);
const GLOBE_FREE: (f32, f32, f32) = (150.0, 300.0, 146.0);
/// How wide its pictures are.
const GLOBE_W: f32 = 388.0;
/// The pictures of the globe's turn to the Americas, one for each of the exe's frames, and how many
/// frames it waits there once the pointer has left the card, so that the pointer can reach the pin.
const WEST_STEPS: u32 = 8;
const WEST_WAIT: u32 = 8;

/// Whether the property in slot `k` is one a pack put in the Americas.
fn in_americas(k: usize) -> bool {
    sg_core::data::world_at(k).is_some_and(|w| w.americas)
}

/// The globe's next step on its way to the Americas and back: `step` of `WEST_STEPS`, `away` the frames the pointer has been
/// off, after `frames` more with `hover` under the pointer.
fn turn_west((step, away): (u32, u32), hover: i32, frames: u32) -> (u32, u32) {
    if hover >= 0 && in_americas(hover as usize) {
        return ((step + frames).min(WEST_STEPS), 0);
    }
    // on the globe it stays; over nothing it waits a little; anything else turns it back at once
    let away = match hover {
        WORLD_TURN => 0,
        -1 => away + frames,
        _ => WEST_WAIT,
    };
    if away < WEST_WAIT {
        (step, away)
    } else {
        (step.saturating_sub(frames), away.min(WEST_WAIT))
    }
}

impl WorldArt {
    pub fn load(g: &mut Gfx, base: &std::path::Path, free: bool) -> WorldArt {
        let slots = sg_core::data::world_slots();
        if slots.is_empty() {
            return WorldArt::default();
        }
        let picture = |g: &mut Gfx, d: Option<Vec<u8>>, w: f32| {
            d.and_then(|d| sg_core::png::decode_image(&d)).map(|i| Image::sized(g, &i, w)).unwrap_or_default()
        };
        // the pictures of the globe in an HD pack, by the names they have in assets/
        let big = |f: &str| sg_core::vfs::pack_picture(&format!("world_map/{f}"));
        let (globe, west): (&[u8], &[u8]) = if free {
            (include_bytes!("../assets/world_east_free.webp"), include_bytes!("../assets/world_west_free.webp"))
        } else {
            (include_bytes!("../assets/world_east.webp"), include_bytes!("../assets/world_west.webp"))
        };
        let (east_name, west_name) = if free { ("world_east_free", "world_west_free") } else { ("world_east", "world_west") };
        let page = sg_core::fsutil::read_file(base)
            .and_then(|d| sg_core::assets::decode_pcx(&d).ok())
            .filter(|b| (b.w, b.h) == (800, 600))
            .zip(sg_core::png::decode_image(globe))
            .map(|(mut b, globe)| {
                let before = crate::hd::active().then(|| b.px.clone());
                paint_out(&mut b, slots.len(), free);
                paste_globe(&mut b, &globe, if free { GLOBE_FREE } else { GLOBE });
                // with the player's HD graphics on, their page shows wherever this one is the same
                for (p, q) in b.px.chunks_exact_mut(4).zip(before.iter().flat_map(|b| b.chunks_exact(4))) {
                    if p[..3] == q[..3] {
                        p[3] = 0;
                    }
                }
                Image::sized(g, &b, 800.0)
            });
        WorldArt {
            base: page.unwrap_or_default(),
            east: picture(g, big(east_name), GLOBE_W),
            turn: picture(g, big("world_turn").or_else(|| Some(include_bytes!("../assets/world_turn.webp").to_vec())), 88.0),
            west: if slots.iter().any(|&k| in_americas(k)) {
                picture(g, big(west_name).or_else(|| Some(west.to_vec())), 4.0 * GLOBE_W)
            } else {
                Image::default()
            },
            icons: slots
                .into_iter()
                .map(|slot| {
                    let id = sg_core::data::property_id(slot);
                    let file = |f: &str| sg_core::vfs::world_picture(&id, &format!("world/{f}"));
                    let icon = file("icon").and_then(|d| sg_core::png::decode_image(&d));
                    let dark = icon.clone().map(|mut i| {
                        for p in i.px.chunks_exact_mut(4) {
                            let l = (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0;
                            p[..3].copy_from_slice(&[(18.0, 62.0), (30.0, 74.0), (52.0, 72.0)].map(|(a, b)| (a + b * l) as u8));
                        }
                        i
                    });
                    WorldPictures {
                        slot,
                        icon: icon.map(|i| Image::sized(g, &i, 46.0)).unwrap_or_default(),
                        dark: dark.map(|i| Image::sized(g, &i, 46.0)).unwrap_or_default(),
                        emblem: picture(g, file("emblem"), 80.0),
                        challenge: sg_core::vfs::world_file(&id, sg_core::medals::FILE).and_then(|d| {
                            sg_core::medals::Challenge::parse(&String::from_utf8_lossy(&d))
                                .map_err(|e| crate::bugreport::warn(&format!("{id}: {e}")))
                                .ok()
                                .map(|c| [0, 1, 2, 3].map(|d| c.at(d)))
                        }),
                        medals: picture(g, sg_core::vfs::world_picture(&id, sg_core::medals::ART), 450.0),
                        id,
                    }
                })
                .collect(),
        }
    }

    /// The round picture on slot `k`'s card, plain or `dark`.
    pub fn icon(&self, k: usize, dark: bool) -> Option<&Image> {
        self.icons.iter().find(|i| i.slot == k).map(|i| if dark { &i.dark } else { &i.icon }).filter(|i| i.tex.is_some())
    }

    /// The id of slot `k`'s property and its challenge on difficulty `d`.
    pub fn challenge(&self, k: usize, d: i32) -> Option<(&str, &sg_core::medals::Challenge)> {
        self.icons.iter().find(|i| i.slot == k).and_then(|i| Some((i.id.as_str(), &i.challenge.as_ref()?[d.clamp(0, 3) as usize])))
    }

    /// The picture of its medals.
    pub fn medals(&self, k: usize) -> Option<&Image> {
        self.icons.iter().find(|i| i.slot == k).map(|i| &i.medals).filter(|i| i.tex.is_some())
    }

    pub fn emblem(&self, k: usize) -> Option<&Image> {
        self.icons.iter().find(|i| i.slot == k).map(|i| &i.emblem).filter(|i| i.tex.is_some())
    }
}

/// How far a pixel lies from the card at `at` (0 on it): a disc for the picture and the plate beside it, the same on every
/// card of both pages.
fn card_distance(x: i32, y: i32, at: (f32, f32)) -> f32 {
    let (dx, dy) = (x as f32 - at.0, y as f32 - at.1);
    let disc = (dx - 24.0).hypot(dy - 25.0) - 24.5;
    let plate = (24.0 - dx).max(dx - 172.0).max(0.0).hypot((-dy).max(dy - 42.0).max(0.0));
    disc.min(plate).max(0.0)
}

/// The cord the original's right column hangs on, from the first card of the left one down to the round panel: read off the
/// page between the cards.
const CORD: [(f32, f32); 12] = [
    (425.0, 31.5),
    (452.0, 31.5),
    (478.0, 35.0),
    (504.5, 59.5),
    (551.0, 111.5),
    (586.0, 163.0),
    (614.5, 215.0),
    (638.0, 272.0),
    (655.5, 330.0),
    (661.0, 360.0),
    (665.5, 388.0),
    (668.5, 416.0),
];

/// `CORD` as points half a pixel apart or closer, smooth through each one of it.
fn cord() -> Vec<(f32, f32)> {
    let at = |i: i32| CORD[i.clamp(0, CORD.len() as i32 - 1) as usize];
    let mut out = Vec::new();
    for i in 0..CORD.len() as i32 - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let steps = ((c.0 - b.0).hypot(c.1 - b.1) * 2.5) as i32;
        let curve = |a: f32, b: f32, c: f32, d: f32, t: f32| {
            0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
        };
        out.extend((0..steps).map(|k| k as f32 / steps as f32).map(|t| (curve(a.0, b.0, c.0, d.0, t), curve(a.1, b.1, c.1, d.1, t))));
    }
    out
}

/// For each pixel its distance to the line of `points`, up to `reach` (further away it is `f32::MAX`).
fn distances(w: i32, h: i32, points: &[(f32, f32)], reach: i32) -> Vec<f32> {
    let mut out = vec![f32::MAX; (w * h) as usize];
    for &(px, py) in points {
        for y in (py as i32 - reach).max(0)..(py as i32 + reach + 2).min(h) {
            for x in (px as i32 - reach).max(0)..(px as i32 + reach + 2).min(w) {
                let d = &mut out[(y * w + x) as usize];
                *d = d.min((x as f32 - px).hypot(y as f32 - py));
            }
        }
    }
    out
}

/// Paints the cards from `used` on out of WorldBase, their shadows with them, and leaves the cards that stay and theirs as
/// they are. The original's left column lies on rings about a middle left of the picture, so each pixel under one of its
/// cards takes the colours met first both ways along its ring, the nearer the more. Everything else (the right column, and
/// all of the free set's landscape) is filled smoothly from what surrounds it, and the original's cord is drawn on again.
fn paint_out(img: &mut sg_core::assets::Rgba, used: usize, free: bool) {
    /// How far a card's shadow reaches.
    const SHADOW: f32 = 8.0;
    const MIDDLE: (f32, f32) = (-69.0, 480.0);
    const LEFT: usize = 10;
    let (w, h) = (img.w as i32, img.h as i32);
    let nearest = |x: i32, y: i32, cards: &[(f32, f32)]| cards.iter().map(|&c| card_distance(x, y, c)).fold(f32::MAX, f32::min);
    let (kept, gone) = CARD_POS.split_at(used.min(CARD_POS.len()));
    let (ringed, filled) = gone.split_at(if free { 0 } else { LEFT.saturating_sub(used) });
    let line = if free { Vec::new() } else { cord() };
    let from_cord = distances(w, h, &line, 7);
    // what each pixel is: 0 left as it is and taken from, 1 left as it is, 2 taken from its ring, 3 filled in
    let mut kind = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (k, r, f) = (nearest(x, y, kept), nearest(x, y, ringed), nearest(x, y, filled));
            let panel = (x < 470 && y > 545) || (x > 652 && y < 62);
            kind[(y * w + x) as usize] = match () {
                _ if r.min(f) < SHADOW && r.min(f) < k => 2 + (f < r) as u8,
                _ if k < SHADOW || panel || from_cord[(y * w + x) as usize] < 7.0 => 1,
                _ => 0,
            };
        }
    }
    let src = img.px.clone();
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) as usize;
            if kind[at] < 2 {
                continue;
            }
            let (dx, dy) = (x as f32 - MIDDLE.0, y as f32 - MIDDLE.1);
            let (r, a) = (dx.hypot(dy), dy.atan2(dx));
            let step = |k: i32| {
                let t = a + k as f32 / r;
                if kind[at] == 3 {
                    (x + k, y)
                } else {
                    ((MIDDLE.0 + r * t.cos()).round() as i32, (MIDDLE.1 + r * t.sin()).round() as i32)
                }
            };
            let clean = |x: i32, y: i32| (0..w).contains(&x) && (0..h).contains(&y) && kind[(y * w + x) as usize] == 0;
            let (mut sum, mut c) = (0.0f32, [0.0f32; 3]);
            for way in [1, -1] {
                if let Some((k, (px, py))) = (1..800).map(|k| (k, step(k * way))).find(|&(_, (px, py))| clean(px, py)) {
                    let i = ((py * w + px) * 4) as usize;
                    sum += 1.0 / k as f32;
                    (0..3).for_each(|n| c[n] += src[i + n] as f32 / k as f32);
                }
            }
            if sum > 0.0 {
                (0..3).for_each(|n| img.px[at * 4 + n] = (c[n] / sum).round() as u8);
            }
        }
    }
    // the smooth fill: every pixel the mean of those beside it (a few hundred rounds, over-relaxed, from the rows above)
    let filled: Vec<usize> = (0..kind.len()).filter(|&i| kind[i] == 3).collect();
    let mut px: Vec<[f32; 3]> = img.px.chunks_exact(4).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    let beside = |i: usize| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].map(|(x, y)| {
            let j = (y * w + x) as usize;
            ((0..w).contains(&x) && (0..h).contains(&y) && kind[j] != 1).then_some(j)
        })
    };
    let around: Vec<_> = filled.iter().map(|&i| beside(i)).collect();
    for _ in 0..300 {
        for (&i, near) in filled.iter().zip(&around) {
            let n = near.iter().flatten().count();
            if n > 0 {
                for c in 0..3 {
                    let mean = near.iter().flatten().map(|&j| px[j][c]).sum::<f32>() / n as f32;
                    px[i][c] += 1.9 * (mean - px[i][c]);
                }
            }
        }
    }
    // the cord two pixels wide with its soft shadow below and to the right
    let below: Vec<_> = line.iter().map(|p| (p.0 + 2.8, p.1 + 3.5)).collect();
    let from_shadow = distances(w, h, &below, 5);
    for &i in &filled {
        let dark = (1.0 - from_shadow[i] / 4.0).max(0.0) * 0.2;
        let ink = (1.5 - from_cord[i]).clamp(0.0, 1.0);
        for (c, cord) in [58.0, 63.0, 101.0].into_iter().enumerate() {
            let v = px[i][c] * (1.0 - dark);
            img.px[i * 4 + c] = (v + (cord - v) * ink).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Lays the globe picture over the page's own globe (its middle and radius), scaled to it.
fn paste_globe(img: &mut sg_core::assets::Rgba, globe: &sg_core::assets::Rgba, (cx, cy, r): (f32, f32, f32)) {
    let k = globe.w as f32 / (2.0 * r + 4.0);
    let texel = |x: i32, y: i32| {
        let inside = (0..globe.w as i32).contains(&x) && (0..globe.h as i32).contains(&y);
        let i = if inside { (y as usize * globe.w as usize + x as usize) * 4 } else { 0 };
        [globe.px[i], globe.px[i + 1], globe.px[i + 2], if inside { globe.px[i + 3] } else { 0 }].map(|v| v as f32)
    };
    for y in (cy - r - 2.0) as usize..(cy + r + 2.0) as usize {
        for x in (cx - r - 2.0).max(0.0) as usize..(cx + r + 2.0) as usize {
            let (u, v) = ((x as f32 + 0.5 - cx + r + 2.0) * k - 0.5, (y as f32 + 0.5 - cy + r + 2.0) * k - 0.5);
            let (fu, fv) = (u - u.floor(), v - v.floor());
            let (u, v) = (u.floor() as i32, v.floor() as i32);
            let (mut c, mut a) = ([0.0f32; 3], 0.0);
            for (du, dv, f) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                let t = texel(u + du, v + dv);
                let f = f * t[3] / 255.0;
                a += f;
                (0..3).for_each(|i| c[i] += t[i] * f);
            }
            let i = (y * img.w as usize + x) * 4;
            for (n, c) in c.iter().enumerate() {
                img.px[i + n] = (c + img.px[i + n] as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// A property on the page of the world map in view: its slot, its card's place and its pin's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Card {
    prop: usize,
    at: (f32, f32),
    pin: (f32, f32),
    /// Its pin is on the side of the Americas, which the globe turns to.
    west: bool,
}

impl App {
    /// The cards of the page in view: the exe's sixteen, or on the globe's other side the properties packs added, from the
    /// first card's place on.
    fn cards(&self) -> Vec<Card> {
        let r = sg_core::data::records();
        let pin = |k: usize| (r[k].map_x as f32, r[k].map_y as f32);
        if !self.info.world_east {
            return CARD_POS.iter().enumerate().map(|(k, &at)| Card { prop: k, at, pin: pin(k), west: false }).collect();
        }
        // their pins are given for the original's globe
        let (from, to) = (GLOBE, if self.on_free_set() { GLOBE_FREE } else { GLOBE });
        let place = |(x, y): (f32, f32)| (to.0 + (x - from.0) * to.2 / from.2, to.1 + (y - from.1) * to.2 / from.2);
        let card = |(k, at)| Card { prop: k, at, pin: place(pin(k)), west: in_americas(k) };
        // (the packs in their order, so that what a second one adds comes last)
        let mut worlds = sg_core::data::world_slots();
        worlds.sort_by_cached_key(|&k| sg_core::vfs::world_pack(&sg_core::data::property_id(k)));
        worlds.into_iter().zip(CARD_POS).map(card).collect()
    }

    /// A place on the original's globe as it is on the one in view, and that one's size to it.
    pub fn globe_place(&self, (x, y): (f32, f32)) -> (f32, f32, f32) {
        let (from, to) = (GLOBE, if self.on_free_set() { GLOBE_FREE } else { GLOBE });
        let k = to.2 / from.2;
        (to.0 + (x - from.0) * k, to.1 + (y - from.1) * k, k)
    }

    /// Whether a card's pin is on the side of the globe in view: none is while the globe turns.
    fn pin_in_view(&self, c: &Card) -> bool {
        !self.info.world_east || self.info.world_west == if c.west { WEST_STEPS } else { 0 }
    }

    /// Deals the properties packs added: each an offer slot's price and ground as the exe's are dealt, no two the same while
    /// they last, and one of them always among the four cheapest, so that a new game can start on one. The numbers come from
    /// a copy of the exe's generator, so the game's own sequence is as it is without them.
    pub fn deal_worlds(&mut self, sandbox: bool) {
        let mut rng = self.exe_rng;
        let worlds = sg_core::data::world_slots();
        let mut free: Vec<usize> = (0..16).collect();
        let cheap = if worlds.is_empty() { 0 } else { rng.below(worlds.len() as i32) as usize };
        let order = worlds.iter().skip(cheap).chain(worlds.iter().take(cheap));
        for (n, &k) in order.enumerate() {
            let room = if n == 0 { 4 } else { free.len() };
            let slot = free.remove(rng.below(room as i32) as usize);
            self.slot_of[k] = slot;
            self.world_offer[k - 16] = land::Slot { property: k, acres: land::slot_acres(slot as i32, k, sandbox) };
        }
        if worlds.is_empty() {
            self.info.world_east = false;
        } else {
            self.info.best_medals = crate::medals::best_medals();
        }
    }

    /// Puts the art and text of the course's own world pack in effect, when its property is one a pack added, and any other
    /// world's away. Returns whether that changed what the art is made from (it must be loaded again).
    pub fn enter_world(&self) -> bool {
        let id = self.land.as_ref().map(|l| l.slot.property).filter(|&p| p >= 16).map(sg_core::data::property_id);
        let id = id.as_deref().filter(|id| !id.is_empty());
        sg_core::lang::set_world(id);
        if let Some(m) = &self.mixer {
            m.set_world(id);
        }
        sg_core::vfs::set_world(id)
    }

    /// The property's acres and price in money.
    fn card(&self, k: usize) -> (usize, i32, i32) {
        let (acres, price) = self.offer_for(k);
        (k, acres, price)
    }

    fn world_cash(&self) -> f64 {
        if self.world_move {
            self.econ.cash
        } else {
            // a new game's starting funds, grown with a larger course size's edge as its prices are (start_game; #66: the
            // chooser compared the grown prices with the original's funds, so nothing was affordable on a larger map)
            sg_core::mapsize::scale_money_at(self.course_size, sg_core::data::economy().start_funds as i64) as f64
        }
    }

    /// Whether the world map shows the course size and Game boxes: a new sandbox game's.
    fn world_options(&self) -> bool {
        self.sandbox_choice && !self.world_move && !self.editor_start
    }

    fn world_unlimited(&self) -> bool {
        if self.world_move {
            self.econ.sandbox
        } else {
            self.sandbox_choice
        }
    }

    /// The year (0 = 2001) a property was bought in this game, if it was (the land record's byte +6, written when the
    /// property's land is generated, 0x470a60).
    pub fn bought_year(&self, prop: usize) -> Option<i32> {
        self.bought.get(prop).copied().filter(|&y| y >= 0)
    }

    /// Notes that the club's land is the property's from this year on.
    pub fn mark_bought(&mut self, prop: usize) {
        let n = 16.max(prop + 1);
        if self.bought.len() < n {
            self.bought.resize(n, -1);
        }
        let year = self.econ.year_index() as i32;
        if let Some(b) = self.bought.get_mut(prop) {
            *b = year;
        }
    }

    /// Whether a property is "Already purchased": only when the club moves (F6 in play). A new game deals a fresh list whose
    /// purchase markers are all 0xff (0x46f2b0), so every property the money covers is on offer whatever earlier games were
    /// played (#66: the port kept the last game's purchases and locked them on the next new game).
    fn world_owned(&self, prop: usize) -> bool {
        self.world_move && self.bought_year(prop).is_some()
    }

    /// Whether a property's price is within the starting funds (or the club's cash when it moves).
    pub fn can_afford(&self, prop: usize) -> bool {
        self.world_unlimited() || self.offer_for(prop).1 as f64 <= self.world_cash()
    }

    /// Whether the globe turns: a pack has added a property.
    fn world_turns(&self) -> bool {
        !self.info.art.worlds.icons.is_empty()
    }

    /// What is under the pointer (0x46f550): a button (Cancel, Reset World or Save Game, Load Game while moving the club), or
    /// the property whose card ball or map pin is nearest, within 30.
    pub fn world_hit(&self, x: f32, y: f32) -> i32 {
        if self.info.world_ready.is_some() {
            return self.ready_hit(x, y);
        }
        if (x - 768.0).hypot(y - 557.0) < 25.0 {
            return WORLD_CANCEL;
        }
        if (x - 760.0).hypot(y - 476.0) < 25.0 {
            return WORLD_RESET_SAVE;
        }
        if self.world_move && (x - 774.0).hypot(y - 425.0) < 20.0 {
            return WORLD_LOAD;
        }
        if self.world_options() {
            if WORLD_SIZE_RECT.has(x, y) {
                return WORLD_SIZE;
            }
            if WORLD_STYLE_RECT.has(x, y) {
                return WORLD_STYLE;
            }
        }
        if self.expansion_button().is_some_and(|r| r.has(x, y)) {
            return WORLD_EXPANSION;
        }
        if self.secret_mark().is_some_and(|r| r.has(x, y)) {
            return WORLD_SECRET;
        }
        let mut best = (-1, 30.0f32);
        if self.world_turns() && (x - TURN_AT.0).hypot(y - TURN_AT.1) < 22.0 {
            return WORLD_TURN;
        }
        for c in self.cards() {
            let pin = if self.pin_in_view(&c) { (x - c.pin.0).hypot(y - c.pin.1) } else { f32::MAX };
            let d = (x - c.at.0 - 25.0).hypot(y - c.at.1 - 25.0).min(pin);
            if d < best.1 {
                best = (c.prop as i32, d);
            }
        }
        let (gx, gy, r) = if self.on_free_set() { GLOBE_FREE } else { GLOBE };
        if best.0 < 0 && self.world_turns() && (x - gx).hypot(y - gy) < r {
            return WORLD_TURN;
        }
        best.0
    }

    /// A click on the world map. Returns false when the chooser is left for the title menu or the course.
    pub fn world_click(&mut self, g: &mut Gfx, hit: i32) {
        if self.info.world_go.is_some() {
            return;
        }
        if self.info.world_msg.take().is_some() {
            return;
        }
        if self.info.world_ready.is_some() {
            return self.ready_click(hit);
        }
        match hit {
            WORLD_CANCEL => {
                self.screen = if std::mem::take(&mut self.world_move) { Screen::Play } else { Screen::Menu };
                self.hover = -1;
            }
            WORLD_RESET_SAVE if self.world_move => {
                let f = self.game_file();
                match self.save_game(&f) {
                    Ok(()) => _ = self.post_message(tr("STR_MSG_GAME_SAVED"), 1, -4),
                    Err(e) => self.show_toast(&trf("STR_TOAST_COULD_NOT_SAVE_GAME", &[("ERROR", &e)])),
                }
            }
            WORLD_RESET_SAVE => {
                // Reset World deals a new list
                self.deal_offer(self.sandbox_choice);
                self.ui_sound(0x38);
            }
            WORLD_SIZE if self.world_options() => {
                if self.course_size_choosable() {
                    self.next_course_size();
                    // the acres follow the size
                    self.deal_offer(true);
                    self.ui_sound(0x18);
                }
            }
            WORLD_STYLE if self.world_options() => {
                self.next_game_style(g);
                self.ui_sound(0x18);
            }
            WORLD_LOAD => {
                let f = self.game_file();
                if let Err(e) = self.load_game(g, &f) {
                    self.show_toast(&trf("STR_TOAST_COULD_NOT_LOAD_GAME", &[("ERROR", &e)]));
                } else {
                    self.world_move = false;
                }
            }
            WORLD_EXPANSION => self.expansion_click(),
            WORLD_SECRET => self.secret_click(),
            WORLD_TURN => {
                self.info.world_east = !self.info.world_east;
                self.info.world_west = 0;
                self.hover = -1;
                self.ui_sound(0x18);
            }
            p if (0..sg_core::data::PROPERTY_SLOTS as i32).contains(&p) => {
                let p = p as usize;
                if self.world_owned(p) {
                    // a property already bought takes no click
                } else if !self.can_afford(p) {
                    self.info.world_msg = Some(tr("STR_TOAST_NEED_MONEY_PROPERTY").into());
                    self.ui_sound(0x18);
                } else if !self.ask_ready(p) {
                    self.set_off(p);
                }
            }
            _ => {}
        }
    }

    /// A property is bought: the game on it starts in a moment.
    pub fn set_off(&mut self, p: usize) {
        // "We're off to ...!" shows for a moment before the new course is built
        self.info.world_go = Some((p, 0));
        let sound = match sg_core::data::records()[p].theme {
            0 => 0x33,
            1 => 0x78 + self.deco_rng.below(3),
            2 => 0x6e + self.deco_rng.below(3),
            _ => 0x73 + self.deco_rng.below(3),
        };
        // a world pack's property sets off to its own tune
        if let Some(m) = &self.mixer {
            m.set_world(Some(sg_core::data::property_id(p)).as_deref().filter(|_| p >= 16));
        }
        self.ui_sound(sound);
    }

    pub fn draw_property(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        if let Some((p, n)) = self.info.world_go {
            if n >= 2 {
                self.info.world_go = None;
                if self.world_move {
                    self.move_to_property(g, p);
                } else if self.editor_start {
                    // the title's "Course editor..." (editor.rs)
                    self.start_editor(g, p);
                } else {
                    self.start_game(g, p, self.sandbox_choice);
                }
                return;
            }
            self.info.world_go = Some((p, n + 1));
        }
        let east = self.info.world_east && self.info.art.worlds.base.tex.is_some();
        s.image(g, &self.world_base, 0.0, 0.0);
        if east {
            let at = turn_west((self.info.world_west, self.info.west_away), self.hover, self.exe_steps);
            (self.info.world_west, self.info.west_away) = at;
            let a = &self.info.art.worlds;
            s.image(g, &a.base, 0.0, 0.0);
            let (cx, cy, r) = if self.on_free_set() { GLOBE_FREE } else { GLOBE };
            let place = (cx - r - 2.0, cy - r - 2.0, 2.0 * r + 4.0, 2.0 * r + 4.0);
            if let Some(k) = at.0.checked_sub(1) {
                let (w, h) = (a.west.w / 4.0, a.west.h / 2.0);
                s.image_scaled(g, &a.west, place, ((k % 4) as f32 * w, (k / 4) as f32 * h, w, h));
            } else {
                s.image_scaled(g, &a.east, place, (0.0, 0.0, a.east.w, a.east.h));
            }
        }
        let navy = c15(0x2108);
        // the port's own fitting of text too wide for its place (a translation, issue #164; ui.rs fit_line): the question to
        // its box, each card's lines to the card (`CardRoom`), the legend's words to the gap before the next pin
        s.text_centered_fit(g, 126.0, 29.0, WHERE_ROOM, tr("STR_WORLD_WHERE_1"), 13.0, navy);
        s.text_centered_fit(g, 126.0, 43.0, WHERE_ROOM, tr("STR_WORLD_WHERE_2"), 13.0, navy);
        let funds = if self.world_unlimited() { tr("STR_WORLD_UNLIMITED").to_string() } else { money(self.world_cash() as i64) };
        s.text_centered(g, 740.0, 30.0, &funds, 14.0, navy);
        let a = &self.info.art;
        let blink = (self.clock * 4.0) as i64 % 2 == 0;
        // the pins lean away from the globe's middle: TacksandArrow column by the map point's quarter (left of x 200 and
        // above y 300: column 0 at (x - 12, y - 14); left and below: 1 at (x - 15, y); right and above: 2 at (x, y - 14);
        // right and below: 3 at (x, y)), row by state; the card's pin is the same piece at the card's (160, 10)
        let pin_piece = |rx: f32, ry: f32| -> (i32, f32, f32) {
            match (rx >= 200.0, ry >= 300.0) {
                (false, false) => (0, -12.0, -14.0),
                (false, true) => (1, -15.0, 0.0),
                (true, false) => (2, 0.0, -14.0),
                (true, true) => (3, 0.0, 0.0),
            }
        };
        let pin = |g: &mut Gfx, x: f32, y: f32, variant: i32, state: i32| {
            // the exe cuts every pin 20 x 24, which clips the right-leaning pins (column 3 reaches x 21 in the mask);
            // the port shows those whole, its own small departure
            let w = if variant == 3 { 22.0 } else { 20.0 };
            s.image_part(g, &a.tacks, x, y, 50.0 * variant as f32, 50.0 * state as f32, w, 24.0);
        };
        // the selected card goes last: its box reaches over the card below
        let mut order = self.cards();
        order.sort_by_key(|c| c.prop as i32 == self.hover);
        for card in order {
            let (cx, cy) = card.at;
            let (p, acres, price) = self.card(card.prop);
            let owned = self.world_owned(p);
            let ok = self.can_afford(p);
            let sel = self.hover == p as i32;
            let theme = sg_core::data::properties()[p].theme;
            let icon = &self.theme_icons[theme];
            if icon.tex.is_some() {
                // the exe's cuts (0x46f550 loader): 59 x 49 from x 2 and 202, 182 x 73 from x 402 and 602, drawn at the
                // card's origin; the owned piece at 300 is not cut by the exe, so it keeps its own left edge
                let (sx, w, h) = match (sel, ok && !owned) {
                    (true, true) => (402.0, 182.0, 73.0),
                    (true, false) => (602.0, 182.0, 73.0),
                    (false, _) if owned => (300.0, 59.0, 49.0),
                    (false, true) => (202.0, 59.0, 49.0),
                    (false, false) => (2.0, 59.0, 49.0),
                };
                s.image_part(g, icon, cx + if sx == 300.0 { 0.0 } else { 2.0 }, cy, sx, 0.0, w, h);
            }
            // a world pack's own picture in the card's ring, in the light the theme's have there
            if let Some(i) = a.worlds.icon(p, !ok && !owned) {
                let c = match (sel, ok || owned) {
                    (true, true) => [1.0, 1.0, 1.0, 1.0],
                    (true, false) => [0.56, 0.56, 0.6, 1.0],
                    (false, true) => [0.86, 0.86, 0.86, 1.0],
                    (false, false) => [1.0, 1.0, 1.0, 1.0],
                };
                // over the theme's picture and a pixel more all round, so that its colours do not show at the soft edge: that
                // is 46 x 46 from (2, 2), and in the free set 42 x 42 from (10, 3), a little larger on the selected card
                let (dx, dy, d) = match (self.on_free_set(), sel) {
                    (false, _) => (1.0, 1.0, 48.0),
                    (true, false) => (9.0, 2.0, 44.0),
                    (true, true) => (7.5, 0.0, 47.0),
                };
                s.image_scaled_tint(g, i, (cx + dx, cy + dy, d, d), (0.0, 0.0, i.w, i.h), c);
            }
            let black = rgb(0.0, 0.0, 0.0);
            s.text_centered_fit(g, cx + 96.0, cy + 15.0, CardRoom::NAME, sg_core::data::records()[p].name(), 13.0, black);
            s.text_centered_fit(g, cx + 104.0, cy + 26.0, CardRoom::BONUS, sg_core::data::records()[p].bonus(), 10.0, black);
            let rec = &sg_core::data::records()[p];
            if sel && ok && !owned {
                let relief = [tr("STR_WORLD_FLAT"), tr("STR_WORLD_ROLLING"), tr("STR_WORLD_HILLY")][rec.relief.min(2) as usize];
                let lie = [tr("STR_WORLD_INLAND"), tr("STR_WORLD_COASTAL"), tr("STR_WORLD_ISLAND")][rec.coast.min(2) as usize];
                let kind = [tr("STR_WORLD_PARKLAND"), tr("STR_WORLD_DESERT"), tr("STR_WORLD_TROPICAL"), tr("STR_WORLD_LINKS")]
                    [rec.theme.min(3) as usize];
                let mut lines = vec![
                    (112.0, 37.0, trf("STR_WORLD_BUY_ACRES", &[("ACRES", &acres), ("RELIEF", &relief)])),
                    (106.0, 47.0, trf("STR_WORLD_PROPERTY_KIND", &[("LIE", &lie), ("KIND", &kind)])),
                ];
                // sandbox land has no price (0x46fdce)
                if !self.world_unlimited() {
                    lines.push((104.0, 57.0, trf("STR_WORLD_FOR_ONLY", &[("PRICE", &money(price as i64))])));
                }
                draw_offer(g, &s, cx, cy, &lines, navy);
            } else if !self.world_unlimited() {
                // a bought property shows the year it was bought and the year it was left (never kept: "????")
                let t = match self.bought_year(p).filter(|_| owned) {
                    Some(y) => format!("{} - ????", 2001 + y),
                    None => trf("STR_WORLD_ACRES_PRICE", &[("ACRES", &acres), ("PRICE", &money(price as i64))]),
                };
                s.text_centered_fit(g, cx + 112.0, cy + 40.0, CardRoom::FOOT, &t, 11.0, navy);
            }
            if sel && owned {
                s.text_centered_fit(g, cx + 112.0, cy + 53.0, CardRoom::FOOT, tr("STR_WORLD_ALREADY_PURCHASED"), 10.0, navy);
            }
            let state = if sel && blink {
                3
            } else if owned {
                2
            } else if ok {
                1
            } else {
                0
            };
            let (px, py) = card.pin;
            let (variant, dx, dy) = pin_piece(px, py);
            if self.pin_in_view(&card) {
                pin(g, px + dx, py + dy, variant, state);
            }
            pin(g, cx + 160.0, cy + 10.0, variant, state);
            // the best medal won there, hung on the card's picture (medals.rs)
            let best = a.worlds.challenge(p, self.difficulty).and_then(|(id, _)| self.info.best_medals.get(id));
            if let (Some(b), Some(art)) = (best, a.worlds.medals(p)) {
                crate::medals::small_medal(g, &s, art, b.medal, cx + 30.0, cy + 20.0);
            }
        }
        // legend
        // (each name's room: up to two pixels before the next pin)
        for (x, st, t, room) in [
            (24.0, 1, tr("STR_WORLD_AVAILABLE"), 78.0),
            (124.0, 0, tr("STR_WORLD_INSUFFICIENT_FUNDS"), 98.0),
            (244.0, 2, tr("STR_WORLD_LEGEND_PURCHASED"), LEGEND_LAST_ROOM),
        ] {
            s.image_part(g, &a.tacks, x, 550.0, 0.0, 50.0 * st as f32, 20.0, 24.0);
            s.text_fit(g, x + 20.0, 570.0, room, t, 11.0, rgb(0.0, 0.0, 0.0));
        }
        if east && !self.world_unlimited() && self.hover >= 16 && (self.hover as usize) < sg_core::data::PROPERTY_SLOTS {
            self.draw_map_challenge(g, &s, self.hover as usize);
        }
        if self.world_options() {
            if self.course_size_choosable() {
                self.draw_course_size_box(g, &s, WORLD_SIZE_RECT, self.hover == WORLD_SIZE);
            }
            self.draw_style_box(g, &s, WORLD_STYLE_RECT, self.hover == WORLD_STYLE);
        }
        if self.world_turns() {
            let lit = if self.hover == WORLD_TURN { 44.0 } else { 0.0 };
            s.image_part(g, &a.worlds.turn, TURN_AT.0 - 22.0, TURN_AT.1 - 22.0, lit, 0.0, 44.0, 44.0);
        }
        self.draw_expansion_button(g, &s);
        // the buttons: blue, lit under the pointer
        let wb = &a.world_buttons;
        if self.world_move {
            let save = if self.hover == WORLD_RESET_SAVE { 400.0 } else { 550.0 };
            let load = if self.hover == WORLD_LOAD { 400.0 } else { 550.0 };
            s.image_part(g, wb, 724.0, 458.0, save, 458.0, 76.0, 64.0);
            s.image_part(g, wb, 724.0, 408.0, load, 408.0, 76.0, 50.0);
        } else {
            let sx = if self.hover == WORLD_RESET_SAVE { 724.0 } else { 250.0 };
            s.image_part(g, wb, 724.0, 408.0, sx, 408.0, 76.0, 114.0);
        }
        if self.hover == WORLD_CANCEL {
            s.image_part(g, wb, 732.0, 532.0, 732.0, 532.0, 68.0, 68.0);
        }
        self.draw_secret_mark(g, &s);
        // the buttons' names show as the hover label beside the button once the pointer has stayed more than 20 frames
        // the exe's frames, counted on the clock (exe_steps), not ours
        let frames = if self.info.world_tip.0 == self.hover { self.info.world_tip.1.saturating_add(self.exe_steps) } else { 0 };
        self.info.world_tip = (self.hover, frames);
        let tip = match self.hover {
            WORLD_CANCEL => Some((768.0, 557.0, tr("STR_WORLD_CANCEL"))),
            WORLD_RESET_SAVE if self.world_move => Some((760.0, 476.0, tr("STR_WORLD_SAVE_GAME"))),
            WORLD_RESET_SAVE => Some((760.0, 476.0, tr("STR_WORLD_RESET_WORLD"))),
            WORLD_LOAD => Some((774.0, 425.0, tr("STR_WORLD_LOAD_GAME"))),
            WORLD_TURN => Some((TURN_AT.0, TURN_AT.1, tr("STR_WORLD_TURN_GLOBE"))),
            _ => None,
        };
        if let (Some((x, y, t)), true) = (tip, frames > 20) {
            crate::screens_ui::tooltip(g, &s, x, y, t);
        }
        self.draw_ready(g, &s);
        if let Some(m) = &self.info.world_msg {
            let lines = wrap_text(m, 15.0, 360.0);
            let h = 24.0 + 20.0 * lines.len() as f32;
            s.fill(g, 200.0, 200.0, 400.0, h, rgba(0.45, 0.0, 0.0, 0.95));
            for (i, l) in lines.iter().enumerate() {
                s.text_centered(g, 400.0, 222.0 + 20.0 * i as f32, l, 15.0, rgb(1.0, 1.0, 1.0));
            }
        }
        if let Some((p, _)) = self.info.world_go {
            s.fill(g, 204.0, 276.0, 192.0, 48.0, rgba(0.05, 0.06, 0.2, 0.75));
            let t = trf("STR_WORLD_OFF_TO", &[("PLACE", &(sg_core::data::records()[p].name()))]);
            let size = if text_width(&t, 13.0) > 186.0 { 13.0 * 186.0 / text_width(&t, 13.0) } else { 13.0 };
            s.text_centered(g, 300.0, 296.0, &t, size, rgb(1.0, 1.0, 1.0));
            s.text_centered(g, 300.0, 312.0, tr("STR_WORLD_ONE_MOMENT"), 11.0, rgb(1.0, 1.0, 1.0));
        }
        g.flush();
    }

    // ---- TRACTS FOR SALE ------------------------------------------------------------------------------------------------

    /// The tract under the pointer, from its bar only (9: the OK tick, -1 nothing): bars in x 15..262, 272..523 and
    /// 538..774, rows of 68 from y 54 to 257 (0x4591e9); the map takes no pointer.
    pub fn land_hit(&self, x: f32, y: f32) -> i32 {
        if (662.0..726.0).contains(&x) && (533.0..597.0).contains(&y) {
            return 9;
        }
        if (54.0..258.0).contains(&y) {
            let row = ((y - 54.0) / 68.0) as i32;
            let col = [(15.0, 262.0), (272.0, 524.0), (538.0, 775.0)].iter().position(|&(l, r)| (l..r).contains(&x));
            if let (Some(col), true) = (col, row < 3) {
                return row + 3 * col as i32;
            }
        }
        -1
    }

    /// The exe's TRACTS FOR SALE screen: the art, the hovered tract lit on the diamond, the course drawn over the tracts
    /// it owns (land for sale lets the diamond's tract squares show), the tract bars with their numbered balls and texts,
    /// the cash reserve, the compass and the OK tick.
    pub fn draw_land(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        let a = &self.info.art;
        if a.buy_land.tex.is_some() {
            s.image(g, &a.buy_land, 0.0, 0.0);
        } else {
            s.fill(g, 0.0, 0.0, 800.0, 600.0, rgb(0.45, 0.45, 0.65));
        }
        let theme = self.exe_theme();
        let hover = self.land_hover;
        // the hovered tract's diamond lit on the map, at the tract's place (tables 0x4ba7a0 / 0x4ba7c4)
        if (0..9).contains(&hover) {
            const AT: [(f32, f32); 9] = [
                (112.0, 392.0),
                (208.0, 344.0),
                (304.0, 296.0),
                (208.0, 440.0),
                (304.0, 392.0),
                (400.0, 344.0),
                (304.0, 488.0),
                (400.0, 440.0),
                (496.0, 392.0),
            ];
            let (x, y) = AT[hover as usize];
            s.image_part(g, &a.land_buttons, x, y, 1.0, 127.0, 192.0, 95.0);
        }
        // the course (0x4587a0 sets 0x822b80 and calls the routing map's routine 0x456be0, which then draws only its tiles,
        // in the routing tab used last, 2 pixels higher), then the holes as on the routing map, at its own points
        self.draw_route_tiles(g, &s, -2.0);
        self.draw_route_marks(g, &s);
        let a = &self.info.art;
        let navy = c15(0x2108);
        // fonts (0x4587a0): the title in 0x821020 (Klepto 24) centred at (400, 16) in black, the
        // tract numbers in 0x821f28 (Manual SSi 16), the rest in 0x821ee8 (Manual SSi 14): the tract texts left at the box
        // plus (4, 2), "Cash Reserve" left at (548, 263) and the cash centred at (720, 264), both black
        use crate::ui::{F_INFO14, F_INFO16, F_INFO_TITLE};
        s.put_centered_fit(g, F_INFO_TITLE, 400.0, 16.0, crate::ui::TITLE_ROOM, tr("STR_TRACT_TITLE"), black_ink());
        for i in 0..9usize {
            let tract = self.tracts[i];
            let (col, row) = (i / 3, i % 3);
            // the tract's number on the map (0x4587a0): while any of its tiles is for sale, in black 0x821f28 centred on x
            // 7 left of and 4 above the routing map's point (0x456b70, baseline 441: 0x822b80 is clear again by then) of its
            // tile (8, 8); that point is only taken while that tile is for sale, else the variables still hold the
            // previous tract's text origin (nothing defined for tract 1, which the port leaves unnumbered then)
            if tract.oob > 0 {
                let (a0, b0) = sg_core::tracts::origin(i);
                let half = sg_core::tracts::side() / 2;
                let (a, b) = (a0 + half, b0 + half);
                let centre_for_sale = self.land.as_ref().is_some_and(|l| l.ty[(a * land::mn() + b) as usize] == land::T_OUT);
                let at = if centre_for_sale {
                    Some(Self::mini(a as f32, b as f32))
                } else if i > 0 {
                    // after a tract for sale the y has moved on two text lines to its price line (the exe adds twice the
                    // face's line height; the port's 17 pitch of the tract texts stands in for it)
                    let p = i - 1;
                    let down = if self.tracts[p].oob > 0 { 34.0 } else { 0.0 };
                    Some(([78.0, 334.0, 600.0][p / 3], 62.0 + 68.0 * (p % 3) as f32 + down))
                } else {
                    None
                };
                if let Some((x, y)) = at {
                    s.put_centered(g, F_INFO16, x - 7.0, y - 4.0, &format!("{}", i + 1), black_ink());
                }
            }
            // the bar's ball (0x4587a0): the yellow ball of the tract under the pointer while it is for sale, the silver ball
            // of a tract with no land left for sale (bought), which also reads "Already purchased."
            let (bx, by) = ([15.0, 272.0, 538.0][col], [54.0, 122.0, 190.0][row]);
            if hover == i as i32 && tract.oob > 0 {
                s.image_part(g, &a.land_buttons, bx, by, 1.0 + 60.0 * i as f32, 1.0, 59.0, 61.0);
            } else if tract.oob == 0 {
                s.image_part(g, &a.land_buttons, bx, by, 1.0 + 60.0 * i as f32, 64.0, 59.0, 61.0);
            }
            let (x0, y0) = ([78.0, 334.0, 600.0][col], 62.0 + 68.0 * row as f32);
            let tx = x0 + 4.0;
            // footage of the original: one sentence, "Buy tract #1, 22 acres of" / "rough, trees, and water", wrapped to 165
            // with 17 between the lines from 1 above the card's text origin (3 above "Already purchased."), the price on the
            // line after it
            let text = sg_core::tracts::describe(&tract, i, theme);
            if tract.oob == 0 {
                s.put(g, F_INFO14, tx, y0 + 2.0, &text, navy);
                continue;
            }
            let lines = wrap_text(&text, 14.0, 165.0);
            for (k, l) in lines.iter().enumerate() {
                s.put(g, F_INFO14, tx, y0 - 1.0 + 17.0 * k as f32, l, navy);
            }
            let price = self.club.extras.land(tract.price as f64 * 100.0) as i64;
            let price = trf("STR_TRACT_PRICE", &[("PRICE", &money(price))]);
            s.put_right(g, F_INFO14, x0 + 165.0, y0 - 1.0 + 17.0 * lines.len() as f32, &price, navy);
        }
        s.put(g, F_INFO14, 548.0, 263.0, tr("STR_TRACT_CASH_RESERVE"), black_ink());
        s.put_centered(g, F_INFO14, 720.0, 264.0, &money(self.econ.cash as i64), black_ink());
        s.image_part(g, &a.land_buttons, 71.0, 533.0, 259.0, 127.0, 72.0, 61.0);
        // the OK tick lit under the pointer (the exe copies " I don't think I'll buy any land." into its text buffer here
        // but never draws it)
        if hover == 9 {
            s.image_part(g, &a.land_buttons, 662.0, 533.0, 194.0, 127.0, 64.0, 64.0);
        }
        g.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_globe_turns_back_from_the_americas() {
        // away from the card it waits, long enough to reach the pin; on the globe it stays; over another card it turns at once
        assert_eq!(turn_west((WEST_STEPS, 0), -1, WEST_WAIT - 1), (WEST_STEPS, WEST_WAIT - 1));
        assert_eq!(turn_west((WEST_STEPS, WEST_WAIT - 1), WORLD_TURN, 1), (WEST_STEPS, 0));
        assert_eq!(turn_west((WEST_STEPS, WEST_WAIT - 1), -1, 1), (WEST_STEPS - 1, WEST_WAIT));
        assert_eq!(turn_west((WEST_STEPS, 0), 3, 1), (WEST_STEPS - 1, WEST_WAIT));
        assert_eq!(turn_west((3, WEST_WAIT), 3, 100), (0, WEST_WAIT));
        // a frame that is no new frame of the exe's changes nothing
        assert_eq!(turn_west((3, WEST_WAIT), 3, 0), (3, WEST_WAIT));
    }

    #[test]
    fn the_globes_pictures_fit() {
        // one size for both sides, or the globe would jump as it turns
        for (east, west) in [
            (&include_bytes!("../assets/world_east.webp")[..], &include_bytes!("../assets/world_west.webp")[..]),
            (include_bytes!("../assets/world_east_free.webp"), include_bytes!("../assets/world_west_free.webp")),
        ] {
            let [e, w] = [east, west].map(|d| sg_core::png::decode_image(d).unwrap());
            assert_eq!((w.w, w.h), (4 * e.w, WEST_STEPS as u32 / 4 * e.h));
        }
    }
}

/// The room of the question over the globe (`draw_property`): its box, 216 pixels round x 126.
const WHERE_ROOM: f32 = 216.0;
/// The room of the legend's last words (after the pin at x 244), as wide as the English "Already purchased" and a little.
const LEGEND_LAST_ROOM: f32 = 110.0;

/// The rooms of a world map card's lines (the port's own, issue #164), from the card's origin: the lit card is 182 x 73
/// from x 2 (the free set's art shows its box from x 28 to 182), the property's circle over its left end and the pin from
/// x 160 to 180 beside the first two lines. Each room is centred on its line's x as the exe places it.
struct CardRoom;

impl CardRoom {
    /// The place's name, centred on x 96 (13 pixels), left of the pin.
    const NAME: f32 = 124.0;
    /// The bonus under it, centred on x 104 (10 pixels), left of the pin.
    const BONUS: f32 = 108.0;
    /// The acres and price (11 pixels) or "Already Purchased." (10 pixels), centred on x 112 in the card's strip, which
    /// ends at about x 175.
    const FOOT: f32 = 118.0;
    /// The lit card's offer, its three lines centred on x 112, 106 and 104: the box from x 32 to 178.
    const OFFER: (f32, f32) = (32.0, 178.0);
}

/// The lit card's offer (the lines' x and baseline from the card's origin, and their text) as the exe draws them in Arial
/// Bold 10 when each fits the box (`CardRoom::OFFER`, centred on its x); else (a translation, issue #164) the lines are read
/// as the one sentence they make and wrapped in the box from the first line's top to the card's foot, a little smaller
/// where it needs (ui.rs fit_in).
fn draw_offer(g: &mut Gfx, s: &Ui, cx: f32, cy: f32, lines: &[(f32, f32, String)], c: [f32; 4]) {
    let f = crate::ui::fnt_for(10.0);
    let (l, r) = CardRoom::OFFER;
    let fits = lines.iter().all(|(x, _, t)| f.width(t) <= 2.0 * (x - l).min(r - x));
    let sentence = lines.iter().map(|(_, _, t)| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let top = cy + lines.first().map_or(37.0, |d| d.1) - f.base();
    let fitted = if fits { None } else { crate::ui::fit_in(f, &sentence, (cx + l, top, r - l, cy + 70.0 - top)) };
    match fitted {
        Some((f, rows)) => rows.iter().for_each(|(t, x, y)| s.put_centered(g, f, *x, *y, t, c)),
        None => lines.iter().for_each(|(x, y, t)| s.text_centered(g, cx + x, cy + y, t, 10.0, c)),
    }
}

/// The exe's black text colour (0x80000000).
fn black_ink() -> [f32; 4] {
    crate::ui::rgb(0.0, 0.0, 0.0)
}
