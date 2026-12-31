//! The Options page (the port's own; docs/PLAYING.md, "Options"): the few choices most players make, on one page, with
//! everything else behind *More options...*. The title menu's Options... button and System Functions' Options... line open
//! it.
//!
//! * **Options**: three cards for how to play (the presets of extras_ui.rs, Original, Original + helpers and OpenSGolf, in
//!   plainer words), then the graphics, what shows outside your land, the screen, the text size, the sound and the mouse
//!   and keys. A choice is in use as soon as it is clicked.
//! * **More options**: a box to type a word in (it opens the search, prefs_search.rs) and eight cards, each opening the
//!   box or page that has that group's options.
//!
//! Nothing here is a setting of its own: each choice sets the settings the other boxes show, in the same places. A mix that
//! is none of the choices lights none of them, and is kept when a choice replaces it, so *My own mix* brings it back.

use crate::app::App;
use crate::controls;
use crate::extras_ui::Preset;
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::popup_ui::{put_dark_shadow, put_edged, PopupKind, OWN_INK, OWN_TEAL, TAB_OFF};
use crate::render::Rect;
use crate::ui::{fit_line, Fnt, Screen as Ui, F_INFO14, F_INFO16, F_MANUAL15, F_MANUAL20};
use sg_core::lang::tr;

/// The boxes drawn here.
pub fn is_options(kind: PopupKind) -> bool {
    matches!(kind, PopupKind::Options | PopupKind::OptionsMore)
}

/// The Graphics row's choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Classic,
    Enhanced,
    Hd,
}

/// The Sound row's choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    On,
    NoTitleTune,
    Off,
}

/// Something to click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A card for how to play.
    Play(Preset),
    /// Back to the player's own mix of extras.
    OwnMix,
    Graphics(Look),
    /// What shows outside the land (extras_ui.rs `beyond_value`).
    Beyond(u8),
    FullScreen(bool),
    /// The text size in percent (textsize.rs).
    Text(u32),
    Sound(Sound),
    /// The controls presets; none: the player's own keys.
    Keys(Option<controls::Preset>),
    Find,
    More,
    /// A card of More options (`GROUPS`).
    Group(usize),
    Back,
    Ok,
}

/// What a card of More options opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    Box(PopupKind),
    /// The Extras box on this page (extras_ui.rs PAGES).
    Page(u8),
}

/// The cards of More options: the text (its note under the key with _NOTE) and what it opens.
pub const GROUPS: [(&str, &str, Opens); 8] = [
    ("STR_OPTIONS_LOOKS", "STR_OPTIONS_LOOKS_NOTE", Opens::Box(PopupKind::PrefsGraphics)),
    ("STR_OPTIONS_BUILD", "STR_OPTIONS_BUILD_NOTE", Opens::Page(1)),
    ("STR_OPTIONS_CHALLENGE", "STR_OPTIONS_CHALLENGE_NOTE", Opens::Page(0)),
    ("STR_OPTIONS_RELAX", "STR_OPTIONS_RELAX_NOTE", Opens::Page(2)),
    ("STR_OPTIONS_HELPERS", "STR_OPTIONS_HELPERS_NOTE", Opens::Box(PopupKind::OptionsHelpers)),
    ("STR_OPTIONS_MOUSE", "STR_OPTIONS_MOUSE_NOTE", Opens::Box(PopupKind::OptionsMouse)),
    ("STR_OPTIONS_FILES", "STR_OPTIONS_FILES_NOTE", Opens::Box(PopupKind::PrefsFiles)),
    ("STR_OPTIONS_HELP", "STR_OPTIONS_HELP_NOTE", Opens::Box(PopupKind::PrefsMore)),
];

/// The cards for how to play.
pub const CARDS: [(Preset, &str, &str); 3] = [
    (Preset::Original, "STR_OPTIONS_ORIGINAL", "STR_OPTIONS_ORIGINAL_NOTE"),
    (Preset::Helpers, "STR_OPTIONS_RECOMMENDED", "STR_OPTIONS_RECOMMENDED_NOTE"),
    (Preset::OpenSGolf, "STR_OPTIONS_NEW", "STR_OPTIONS_NEW_NOTE"),
];

/// The settings as in use.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub preset: Preset,
    /// There is a mix of the player's own to go back to.
    pub own_mix: bool,
    pub look: Look,
    /// HD art is there to choose.
    pub hd: bool,
    pub beyond: u8,
    /// Whether the window is full screen (none where there is no window to change).
    pub full: Option<bool>,
    pub text: u32,
    pub sound: Sound,
    pub keys: Option<controls::Preset>,
    /// There are keys of the player's own to go back to.
    pub own_keys: bool,
}

impl Model {
    /// The choice is the one in use.
    pub fn chosen(&self, i: Item) -> bool {
        match i {
            Item::Play(p) => self.preset == p,
            Item::OwnMix => self.preset == Preset::Custom,
            Item::Graphics(l) => self.look == l,
            Item::Beyond(v) => self.beyond == v,
            Item::FullScreen(on) => self.full == Some(on),
            Item::Text(p) => self.text == p,
            Item::Sound(v) => self.sound == v,
            Item::Keys(p) => self.keys == p,
            Item::Ok => true,
            _ => false,
        }
    }

    /// The rows under "What people change most": the name and its choices.
    fn rows(&self) -> Vec<(&'static str, Vec<Item>)> {
        use controls::Preset as Keys;
        let mut v = vec![
            ("STR_OPTIONS_GRAPHICS", vec![Item::Graphics(Look::Classic), Item::Graphics(Look::Enhanced)]),
            ("STR_OPTIONS_BEYOND", (0..3).map(Item::Beyond).collect()),
        ];
        if self.hd {
            v[0].1.push(Item::Graphics(Look::Hd));
        }
        if self.full.is_some() {
            v.push(("STR_OPTIONS_SCREEN", vec![Item::FullScreen(true), Item::FullScreen(false)]));
        }
        v.push(("STR_OPTIONS_TEXT", crate::textsize::SIZES.map(Item::Text).to_vec()));
        v.push(("STR_OPTIONS_SOUND", [Sound::On, Sound::NoTitleTune, Sound::Off].map(Item::Sound).to_vec()));
        let mut keys = vec![Item::Keys(Some(Keys::Original)), Item::Keys(Some(Keys::Modern))];
        if self.own_keys {
            keys.push(Item::Keys(None));
        }
        v.push(("STR_OPTIONS_KEYS", keys));
        v
    }
}

/// An item's words (a card's title).
fn label(i: Item) -> &'static str {
    tr(match i {
        Item::Play(p) => CARDS.iter().find(|c| c.0 == p).map_or("STR_OPTIONS_OWN_MIX", |c| c.1),
        Item::OwnMix => "STR_OPTIONS_OWN_MIX",
        Item::Graphics(Look::Classic) => "STR_LAUNCHER_CLASSIC",
        Item::Graphics(Look::Enhanced) => "STR_LAUNCHER_ENHANCED",
        Item::Graphics(Look::Hd) => "STR_LAUNCHER_HD",
        Item::Beyond(0) => "STR_OPTIONS_BLACK",
        Item::Beyond(1) => "STR_OPTIONS_SKY",
        Item::Beyond(_) => "STR_OPTIONS_LAND",
        Item::FullScreen(true) => "STR_OPTIONS_FULL",
        Item::FullScreen(false) => "STR_OPTIONS_WINDOW",
        Item::Text(100) => "STR_OPTIONS_TEXT_NORMAL",
        Item::Text(125) => "STR_OPTIONS_TEXT_BIGGER",
        Item::Text(_) => "STR_OPTIONS_TEXT_BIGGEST",
        Item::Sound(Sound::On) => "STR_LAUNCHER_ON",
        Item::Sound(Sound::NoTitleTune) => "STR_OPTIONS_NO_TUNE",
        Item::Sound(Sound::Off) => "STR_LAUNCHER_OFF",
        Item::Keys(Some(controls::Preset::Original)) => "STR_OPTIONS_KEYS_ORIGINAL",
        Item::Keys(Some(controls::Preset::Modern)) => "STR_OPTIONS_KEYS_MODERN",
        Item::Keys(None) => "STR_OPTIONS_KEYS_OWN",
        Item::Find => "STR_OPTIONS_FIND",
        Item::More => "STR_OPTIONS_MORE",
        Item::Group(k) => GROUPS[k].0,
        Item::Back => "STR_OPTIONS_BACK",
        Item::Ok => "STR_OK",
    })
}

/// The note under a card's title.
fn note(i: Item) -> Option<&'static str> {
    match i {
        Item::Play(p) => CARDS.iter().find(|c| c.0 == p).map(|c| tr(c.2)),
        Item::Group(k) => Some(tr(GROUPS[k].1)),
        _ => None,
    }
}

/// Where everything of a page goes, in the interface's 800 x 600 pixels.
#[derive(Clone, Debug)]
pub struct Layout {
    pub frame: Rect,
    /// The text's size: Preferences' text size, less where the page would leave the screen.
    pub k: f32,
    pub items: Vec<(Item, Rect)>,
    /// The headings over the parts, and the rows' names with a rule over each.
    heads: Vec<(f32, &'static str)>,
    names: Vec<(Rect, &'static str)>,
}

/// The most of the screen's height a page takes.
const MOST_H: f32 = 588.0;
/// Space inside the page's edge.
const PAD: f32 = 22.0;
/// The title's row.
const TITLE_H: f32 = 40.0;

/// A page laid out at the player's text size, or the biggest at which it fits the screen.
pub fn layout(kind: PopupKind, m: &Model) -> Layout {
    let mut k = m.text as f32 / 100.0;
    loop {
        let l = layout_at(kind, m, k);
        if l.frame.h <= MOST_H || k <= 1.0 {
            return l;
        }
        k -= 0.01;
    }
}

/// The lines a card's note takes and the card's height for the tallest of `notes`.
fn card_h(notes: impl Iterator<Item = &'static str>, w: f32, k: f32) -> f32 {
    let f = F_INFO14.scaled(k);
    let lines = notes.map(|n| crate::extras::wrap(f, n, w - 2.0 * CARD_PAD).len()).max().unwrap_or(1);
    (32.0 * k + lines as f32 * f.line() + 8.0).round()
}

const CARD_PAD: f32 = 11.0;

fn layout_at(kind: PopupKind, m: &Model, k: f32) -> Layout {
    let w = (700.0 * k).min(764.0);
    let x = ((800.0 - w) / 2.0).round();
    let (x0, x1) = (x + PAD, x + w - PAD);
    let px = |v: f32| (v * k).round();
    let mut y = px(TITLE_H);
    let mut l = Layout { frame: Rect::new(x, 0.0, w, 0.0), k, items: Vec::new(), heads: Vec::new(), names: Vec::new() };
    let button_h = px(30.0);
    // a button as wide as its words
    let bw = |i: Item| (F_INFO16.scaled(k).width(label(i)) + 32.0 * k).round().max(px(72.0));
    let gap = 10.0;
    if kind == PopupKind::Options {
        l.heads.push((y, "STR_OPTIONS_HOW"));
        if m.own_mix {
            let r = Rect::new(x1 - bw(Item::OwnMix), y - px(3.0), bw(Item::OwnMix), px(22.0));
            l.items.push((Item::OwnMix, r));
        }
        y += px(24.0);
        let cw = ((x1 - x0 - 2.0 * gap) / 3.0).floor();
        let h = card_h(CARDS.iter().map(|c| tr(c.2)), cw, k);
        for (i, c) in CARDS.iter().enumerate() {
            l.items.push((Item::Play(c.0), Rect::new(x0 + i as f32 * (cw + gap), y, cw, h)));
        }
        y += h + px(14.0);
        l.heads.push((y, "STR_OPTIONS_MOST"));
        y += px(26.0);
        let (row, seg, sh) = (px(35.0), px(105.0), px(24.0));
        for (name, choices) in m.rows() {
            let n = choices.len() as f32;
            l.names.push((Rect::new(x0, y, x1 - x0 - n * seg, row), name));
            for (i, c) in choices.into_iter().enumerate() {
                let r = Rect::new(x1 - (n - i as f32) * seg, y + ((row - sh) / 2.0).round(), seg - 1.0, sh);
                l.items.push((c, r));
            }
            y += row;
        }
        y += px(10.0);
        let mut bx = x0;
        for i in [Item::Find, Item::More] {
            l.items.push((i, Rect::new(bx, y, bw(i), button_h)));
            bx += bw(i) + gap;
        }
    } else {
        l.items.push((Item::Find, Rect::new(x0, y, x1 - x0, px(32.0))));
        y += px(32.0) + gap;
        let cw = ((x1 - x0 - gap) / 2.0).floor();
        let h = card_h(GROUPS.iter().map(|g| tr(g.1)), cw, k);
        for i in 0..GROUPS.len() {
            let r = Rect::new(x0 + (i % 2) as f32 * (cw + gap), y + (i / 2) as f32 * (h + gap), cw, h);
            l.items.push((Item::Group(i), r));
        }
        y += GROUPS.len().div_ceil(2) as f32 * (h + gap) + 2.0;
        l.items.push((Item::Back, Rect::new(x0, y, bw(Item::Back), button_h)));
    }
    l.items.push((Item::Ok, Rect::new(x1 - bw(Item::Ok), y, bw(Item::Ok), button_h)));
    let h = y + button_h + PAD - 4.0;
    let top = ((600.0 - h) / 2.0).round().max(4.0);
    l.frame = Rect::new(x, top, w, h);
    let down = |r: &mut Rect| r.y += top;
    l.items.iter_mut().for_each(|i| down(&mut i.1));
    l.names.iter_mut().for_each(|n| down(&mut n.0));
    l.heads.iter_mut().for_each(|h| h.0 += top);
    l
}

impl Layout {
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.items.iter().position(|i| i.1.has(x, y))
    }

    /// The item an arrow key moves to from `sel` (none: the first): the nearest that way, and where there is none, it stays.
    pub fn step(&self, sel: Option<usize>, dx: i32, dy: i32) -> Option<usize> {
        let Some(from) = sel.and_then(|k| self.items.get(k)).map(|i| i.1) else { return Some(0) };
        let c = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let (fx, fy) = c(&from);
        let score = |r: &Rect| {
            let (x, y) = c(r);
            // how far along the arrow and how far to its side
            let (on, off) = if dx != 0 { ((x - fx) * dx as f32, (y - fy).abs()) } else { ((y - fy) * dy as f32, (x - fx).abs()) };
            // left and right keep to the row
            (on > 4.0 && (dx == 0 || off < from.h.max(r.h) / 2.0)).then_some(if dx != 0 { on } else { on * 4.0 + off })
        };
        self.items
            .iter()
            .enumerate()
            .filter_map(|(k, i)| score(&i.1).map(|s| (k, s)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
            .or(sel)
    }
}

impl App {
    /// The settings the Options page shows, as they are in use.
    pub fn options_model(&self) -> Model {
        let ui = crate::extras::settings();
        let preset = Preset::of(&self.extras_shown(), &ui);
        let own = crate::extras_ui::custom_mix().is_some_and(|(e, u)| Preset::of(&e, &u) == Preset::Custom);
        let keys = controls::preset_shown(&controls::preset_values_now());
        Model {
            preset,
            own_mix: own || preset == Preset::Custom,
            look: if self.hd.enabled {
                Look::Hd
            } else if crate::enhanced::settings().enabled {
                Look::Enhanced
            } else {
                Look::Classic
            },
            hd: self.hd.enabled || (!self.on_free_set() && self.hd_remove_offer()),
            beyond: crate::extras_ui::beyond_value(&ui),
            full: cfg!(not(any(target_arch = "wasm32", target_os = "android"))).then_some(self.full_screen),
            text: crate::textsize::pct(),
            sound: if self.mute {
                Sound::Off
            } else if crate::extras::title_music() {
                Sound::On
            } else {
                Sound::NoTitleTune
            },
            keys,
            own_keys: keys.is_none() || controls::own_values().is_some(),
        }
    }

    /// The Options page or More options as it stands now.
    pub fn options_layout(&self, kind: PopupKind) -> Layout {
        layout(kind, &self.options_model())
    }

    /// Draws the page, `sel` the item under the pointer or picked by the keys.
    pub fn draw_options(&self, g: &mut Gfx, s: &Ui, kind: PopupKind, sel: Option<usize>) {
        let m = self.options_model();
        let l = layout(kind, &m);
        let (k, free, r) = (l.k, self.on_free_set(), l.frame);
        self.draw_info_frame(g, s, r.x, r.y, r.w, r.h);
        let ink = if free { crate::glass_ui::INK } else { c15(OWN_INK) };
        let title = tr(if kind == PopupKind::Options { "STR_OPTIONS_TITLE" } else { "STR_OPTIONS_MORE_TITLE" });
        let tf = F_MANUAL20.scaled(k);
        let ty = r.y + (10.0 * k).round();
        if free {
            crate::glass_ui::header(g, s, r.x + 3.0, r.y + 3.0, r.w - 6.0, (32.0 * k).round(), [0.24, 0.33, 0.78, 1.0]);
            s.put_shadowed(g, tf, r.x + r.w / 2.0, ty, title, c15(0x7ff0), true);
        } else {
            put_edged(g, s, tf, r.x + r.w / 2.0, ty, title, c15(0x7ff0));
        }
        let hf = F_INFO16.scaled(k);
        for &(y, t) in &l.heads {
            s.put(g, hf, r.x + PAD + 2.0, y, tr(t), if free { ink } else { c15(OWN_TEAL) });
        }
        for (r, t) in &l.names {
            s.fill(g, r.x, r.y, l.frame.w - 2.0 * PAD, 1.0, if free { [0.0, 0.0, 0.3, 0.2] } else { c15(0x3dd4) });
            let (f, t, dy) = fit_line(hf, tr(t), r.w - 8.0);
            s.put(g, f, r.x + 2.0, middle(r, hf) + dy, &t, ink);
        }
        for (i, (item, r)) in l.items.iter().enumerate() {
            draw_item(g, s, *item, r, k, free, kind, m.chosen(*item), sel == Some(i));
        }
    }
}

/// The top of a line of text in the middle of `r`.
fn middle(r: &Rect, f: Fnt) -> f32 {
    r.y + ((r.h - f.px) / 2.0).round()
}

/// One card, choice or button: the one in use in dark ink on a pale ground inside a white edge, the others white on dark;
/// the one pointed at has a pale yellow edge.
#[allow(clippy::too_many_arguments)]
fn draw_item(g: &mut Gfx, s: &Ui, i: Item, r: &Rect, k: f32, free: bool, kind: PopupKind, on: bool, lit: bool) {
    // the search's words on More options are typed in a white field
    let field = i == Item::Find && kind == PopupKind::OptionsMore;
    let command = matches!(i, Item::Find | Item::More | Item::Back);
    let card = note(i);
    if free {
        let tint = match (field, on, command) {
            (true, ..) => [1.0, 1.0, 1.0, 1.0],
            (_, true, _) => [1.0, 0.86, 0.38, 1.0],
            (_, _, true) => [0.2, 0.3, 0.6, 1.0],
            _ => [0.28, 0.36, 0.78, 1.0],
        };
        if card.is_some() {
            // the panel's own blue brought up to the chips' gold
            let tint = if on { [2.05, 1.55, 0.45, 1.0] } else { [0.62, 0.68, 0.98, 1.0] };
            crate::glass_ui::card(g, s, r.x, r.y, r.w, r.h, tint);
            if lit {
                crate::glass_ui::card(g, s, r.x, r.y, r.w, r.h, [1.0, 1.0, 1.0, 0.25]);
            }
        } else {
            crate::glass_ui::capsule(g, s, r.x, r.y, r.w, r.h, tint);
            if lit {
                crate::glass_ui::ring(g, s, r.x, r.y, r.w, r.h, [1.0, 1.0, 1.0, 0.95]);
            }
        }
    } else {
        let edge = if lit { Some(0x7ff0) } else { (on || command).then_some(0x7fff) };
        let t = if on || lit { 2.0 } else { 1.0 };
        if let Some(e) = edge {
            s.fill(g, r.x - t, r.y - t, r.w + 2.0 * t, r.h + 2.0 * t, if field && !lit { c15(COMMAND) } else { c15(e) });
        }
        s.fill(
            g,
            r.x,
            r.y,
            r.w,
            r.h,
            c15(match (field, on, command) {
                (true, ..) => 0x7fff,
                (_, true, _) => 0x5ade,
                (_, _, true) => COMMAND,
                _ => TAB_OFF,
            }),
        );
    }
    let dark = on || field;
    let ink = if free { crate::glass_ui::INK } else { c15(OWN_INK) };
    let put = |g: &mut Gfx, f: Fnt, x: f32, y: f32, t: &str| {
        if dark {
            s.put(g, f, x, y, t, ink);
        } else {
            put_dark_shadow(g, s, f, x, y, t, c15(0x7fff), false);
        }
    };
    if let Some(n) = card {
        let w = r.w - 2.0 * CARD_PAD;
        let (f, t, dy) = fit_line(F_MANUAL20.scaled(k * 0.9), label(i), w);
        put(g, f, r.x + CARD_PAD, r.y + (7.0 * k).round() + dy, &t);
        let f = F_INFO14.scaled(k);
        for (j, line) in crate::extras::wrap(f, n, w).iter().enumerate() {
            put(g, f, r.x + CARD_PAD, r.y + (30.0 * k).round() + j as f32 * f.line(), line);
        }
        return;
    }
    if field {
        let f = F_INFO16.scaled(k);
        let (f, t, dy) = fit_line(f, tr("STR_OPTIONS_FIND_HINT"), r.w - 24.0);
        s.put(g, f, r.x + 12.0, middle(r, f) + dy, &t, [0.35, 0.35, 0.42, 1.0]);
        return;
    }
    let base = if command || i == Item::Ok { F_INFO16 } else { F_MANUAL15 }.scaled(k);
    let (f, t, dy) = fit_line(base, label(i), r.w - 8.0);
    put(g, f, r.x + ((r.w - f.width(&t)) / 2.0).floor(), middle(r, base) + dy, &t);
}

/// The ground of the buttons that open something: the deep navy of the title menu's own buttons.
const COMMAND: u32 = 0x192d;

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model {
            preset: Preset::Helpers,
            own_mix: true,
            look: Look::Enhanced,
            hd: true,
            beyond: 0,
            full: Some(false),
            text: 100,
            sound: Sound::On,
            keys: None,
            own_keys: true,
        }
    }

    const KINDS: [PopupKind; 2] = [PopupKind::Options, PopupKind::OptionsMore];

    #[test]
    fn both_pages_fit_the_screen_at_every_text_size() {
        for text in crate::textsize::SIZES {
            for kind in KINDS {
                let l = layout(kind, &Model { text, ..model() });
                let f = l.frame;
                assert!(f.x >= 8.0 && f.x + f.w <= 792.0 && f.y >= 4.0 && f.y + f.h <= 597.0, "{kind:?} at {text}: {f:?}");
                assert!(text == 100 || l.k > 1.1, "{kind:?} at {text}: only {}", l.k);
                for (n, (i, r)) in l.items.iter().enumerate() {
                    assert!(r.x >= f.x && r.x + r.w <= f.x + f.w && r.y >= f.y && r.y + r.h <= f.y + f.h, "{i:?} leaves the page");
                    // no two overlap, so each takes its own clicks
                    for (j, o) in &l.items[n + 1..] {
                        assert!(r.x + r.w <= o.x || o.x + o.w <= r.x || r.y + r.h <= o.y || o.y + o.h <= r.y, "{i:?} and {j:?} at {text}");
                    }
                    assert_eq!(l.at(r.x + r.w / 2.0, r.y + r.h / 2.0), Some(n));
                }
            }
        }
    }

    #[test]
    fn every_text_is_there() {
        for kind in KINDS {
            for (i, _) in layout(kind, &model()).items {
                assert!(!label(i).starts_with("STR"), "{i:?}");
                assert!(note(i).is_none_or(|n| !n.starts_with("STR")), "{i:?}");
            }
        }
    }

    #[test]
    fn a_choice_that_is_not_there_is_not_offered() {
        let m = Model { own_mix: false, own_keys: false, hd: false, full: None, ..model() };
        let items: Vec<Item> = layout(PopupKind::Options, &m).items.into_iter().map(|i| i.0).collect();
        for i in [Item::OwnMix, Item::Keys(None), Item::Graphics(Look::Hd), Item::FullScreen(true)] {
            assert!(!items.contains(&i), "{i:?}");
        }
        assert!(items.contains(&Item::Beyond(2)));
    }

    #[test]
    fn a_mix_of_the_players_own_lights_no_card() {
        let m = Model { preset: Preset::Custom, ..model() };
        assert!(CARDS.iter().all(|c| !m.chosen(Item::Play(c.0))));
        assert!(m.chosen(Item::OwnMix) && m.chosen(Item::Keys(None)));
    }

    #[test]
    fn the_arrow_keys_reach_everything() {
        for kind in KINDS {
            let l = layout(kind, &model());
            assert_eq!(l.step(None, 0, 1), Some(0));
            let mut seen = vec![0];
            let mut at = 0;
            while at < seen.len() {
                for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    let n = l.step(Some(seen[at]), dx, dy).unwrap();
                    if !seen.contains(&n) {
                        seen.push(n);
                    }
                }
                at += 1;
            }
            assert_eq!(seen.len(), l.items.len(), "{kind:?}");
        }
    }

    #[test]
    fn more_options_leads_to_every_page_and_box() {
        use crate::prefs_ui::{items, Ctx, Line};
        let mut pages = Vec::new();
        for (_, _, o) in GROUPS {
            match o {
                Opens::Page(p) => pages.push(p),
                Opens::Box(k) => {
                    pages.extend(items(k, &Ctx::default()).iter().filter_map(|l| if let Line::Page(p) = l { Some(*p) } else { None }))
                }
            }
        }
        pages.sort();
        assert_eq!(pages, (0..crate::extras_ui::PAGES.len() as u8).collect::<Vec<_>>(), "each Extras page once");
        let boxes = [PopupKind::PrefsGraphics, PopupKind::PrefsFiles, PopupKind::PrefsMore];
        assert!(boxes.iter().all(|&b| GROUPS.iter().any(|g| g.2 == Opens::Box(b))));
    }
}
