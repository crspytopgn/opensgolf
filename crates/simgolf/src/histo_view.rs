//! OpenSGolf extras: the easier-to-read Histograph (extras.rs `clear_histograph`). The F3 page keeps its art, its scales,
//! its colours and its fonts; on it:
//!
//! - the legend's four labels are buttons: Skill, Cash and Fun hide or show their line, Event steps the events through all,
//!   big ones only, just dots and none (a right click steps back);
//! - the event labels are laid out so that none sits on another, each in the row that covers the fewest lines, on a pale
//!   ground so the line behind them stays readable; a label with no room left becomes a dot;
//! - a run of holes opened (or rated top 100 or top 18) one after another shares one label, "Holes 6 to 18 opened.";
//! - big events (a tournament, a match won, the CEO, a celebrity's home) get a cup and bigger letters;
//! - a tab of buttons over the page's top right shows the last 1, 5, 10, 25 or 50 years or all of them, the months
//!   spread over the whole width (the original squeezes a young club into the left edge);
//! - the month under the pointer (or a tapped one) shows its date, values and event in a box, and the year starts are
//!   marked along the bottom;
//! - the scales fit the months on show (`Scales`), so no line runs off the top: the exe keeps fun and members at fixed
//!   heights and picks the skill and cash scales from today's figures, so a club whose fun passes 25.00, whose skill
//!   once passed today's scale, whose cash was once far above today's or with more than 112 members drew those lines
//!   past the plot's top, where its clip rectangle cut them away.
//!
//! With the extra off the page is drawn exactly as before (reports_ui.rs `draw_histograph`).
use crate::app::*;
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::render::Rect;
use crate::ui::{rgb, rgba, Screen as Ui, F_ARIAL10, F_INFO14};
use sg_core::lang::{tr, trf};
use sg_core::records::log;

/// The time-range buttons' months, as they stand left to right: 1, 5, 10, 25 and 50 years of eight months, then all (0).
/// The game keeps 500 months (62 years), so All shows at most those.
pub const RANGES: [u32; 6] = [8, 40, 80, 200, 400, 0];
/// The months the game keeps (records.rs `record_history`).
const KEPT: u32 = 500;

/// The plot: the exe's clip rectangle (0x475b20: 106, 72, 598 x 450) and the baseline the heights stand on.
const CLIP: (i32, i32, i32, i32) = (0x6a, 0x48, 0x6a + 0x256, 0x48 + 0x1c2);
const BASE: i32 = 0x209;
const LEFT: f32 = 108.0;
const RIGHT: f32 = 702.0;

/// The legend's four buttons on the art (the coloured ball and the pill after it, labels centred on 177, 332, 488, 644).
const LEGEND: [Rect; 4] = [
    Rect::new(100.0, 534.0, 134.0, 26.0),
    Rect::new(256.0, 534.0, 133.0, 26.0),
    Rect::new(412.0, 534.0, 133.0, 26.0),
    Rect::new(568.0, 534.0, 133.0, 26.0),
];
const LEGEND_X: [f32; 4] = [177.0, 332.0, 488.0, 644.0];
const BALL_X: [f32; 4] = [110.0, 266.0, 422.0, 578.0];

/// The tab over the page's top right that holds the time-range buttons, and the buttons in it.
const TAB: Rect = Rect::new(598.0, 12.0, 168.0, 41.0);
fn range_button(i: usize) -> Rect {
    Rect::new(604.0 + 26.5 * i as f32, 19.0, 25.0, 20.0)
}

/// The art's colours: the panel, its light top edge, its dark outline, the pills' lavender and the title's cream.
const PANEL: [f32; 4] = [148.0 / 255.0, 150.0 / 255.0, 198.0 / 255.0, 1.0];
const PANEL_LIGHT: [f32; 4] = [203.0 / 255.0, 204.0 / 255.0, 228.0 / 255.0, 1.0];
const OUTLINE: [f32; 4] = [40.0 / 255.0, 46.0 / 255.0, 82.0 / 255.0, 1.0];
const PILL: [f32; 4] = [191.0 / 255.0, 193.0 / 255.0, 251.0 / 255.0, 1.0];
const PILL_HOVER: [f32; 4] = [215.0 / 255.0, 217.0 / 255.0, 1.0, 1.0];
const CREAM: [f32; 4] = [1.0, 247.0 / 255.0, 231.0 / 255.0, 1.0];

/// What the events show: all of them, labels for the big ones only (dots for the rest), dots only, nothing.
/// The legend's fourth button says it: the teal line is the members, the dots and labels the events.
pub const EVENT_KEYS: [&str; 4] = ["STR_HISTO_EVENTS_ALL", "STR_HISTO_EVENTS_BIG", "STR_HISTO_EVENTS_DOTS", "STR_HISTO_EVENTS_OFF"];

/// The settings.json key of the choices kept between games (`Saved`).
const SETTINGS_KEY: &str = "histograph";

/// The page's choices: the range (months, 0 for all), the lines hidden (skill, cash, fun) and the events' mode
/// (`EVENT_KEYS`) are kept in settings.json; a zoomed span of months, a tapped or stepped month and a drag under way are not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub range: u32,
    pub hidden: [bool; 3],
    pub events: u8,
    pub cursor: Option<u32>,
    /// A span of months dragged out on the plot (first, last), shown in place of the range until a range button or a
    /// right click on the plot.
    pub zoom: Option<(u32, u32)>,
    /// The month a press on the plot started on (a drag zooms, a press that stays put taps a month).
    pub drag: Option<u32>,
    /// The pointer where the keys last moved the month: the keys' month shows until the pointer moves.
    pub key_at: Option<(f32, f32)>,
    /// The kept choices have been read from settings.json.
    pub loaded: bool,
}

/// The choices kept between games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Saved {
    pub range: u32,
    pub hidden: [bool; 3],
    pub events: u8,
}

fn settings_path() -> std::path::PathBuf {
    crate::app::save_dir().join(crate::hd::SETTINGS_FILE)
}

fn settings_json() -> serde_json::Value {
    sg_core::fsutil::read_file(settings_path())
        .and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}))
}

/// The kept choices (none saved: all years, every line, all events). A range that is not a button's reads as All.
pub fn saved(v: &serde_json::Value) -> Saved {
    let mut s: Saved = serde_json::from_value(v[SETTINGS_KEY].clone()).unwrap_or_default();
    if !RANGES.contains(&s.range) {
        s.range = 0;
    }
    s.events = s.events.min(EVENT_KEYS.len() as u8 - 1);
    s
}

fn save(st: &State) {
    let mut v = settings_json();
    if let Ok(c) = serde_json::to_value(Saved { range: st.range, hidden: st.hidden, events: st.events }) {
        v[SETTINGS_KEY] = c;
    }
    if let Ok(t) = serde_json::to_string_pretty(&v) {
        sg_core::fsutil::write_file(settings_path(), t.as_bytes());
    }
}

/// A place as English writes it: 2nd, 3rd, 11th, 21st (the endings are text keys).
pub fn ordinal(n: i32) -> String {
    let key = match (n % 10, n % 100) {
        (_, 11..=13) => "STR_HISTO_ORD_TH",
        (1, _) => "STR_HISTO_ORD_ST",
        (2, _) => "STR_HISTO_ORD_ND",
        (3, _) => "STR_HISTO_ORD_RD",
        _ => "STR_HISTO_ORD_TH",
    };
    trf(key, &[("N", &n)])
}

/// One label on the plot: the months it stands for (one, or a run of holes), its text and whether it is a big event.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub months: Vec<u32>,
    pub text: String,
    pub big: bool,
}

/// Whether a log entry's kind is a big event: a tournament place, a match won, the CEO joining, a celebrity's home.
pub fn is_big(v: u16) -> bool {
    matches!(v & 0xffe0, log::TOURNAMENT | log::MATCH | log::CEO | log::CELEB)
}

/// Hole numbers as runs: "6 to 13, 15, 17" (two in a row are listed, three or more make a run).
pub fn hole_runs(holes: &[i32]) -> String {
    let mut h = holes.to_vec();
    h.sort_unstable();
    h.dedup();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < h.len() {
        let mut j = i;
        while j + 1 < h.len() && h[j + 1] == h[j] + 1 {
            j += 1;
        }
        if j >= i + 2 {
            parts.push(trf("STR_HISTO_HOLE_RUN", &[("FIRST", &h[i]), ("LAST", &h[j])]));
        } else {
            parts.extend(h[i..=j].iter().map(|v| v.to_string()));
        }
        i = j + 1;
    }
    parts.join(", ")
}

/// The labels for the events of months `first..=last` (`text` gives an entry's words, empty when it shows nothing): holes
/// opened, rated top 100 or rated top 18 one after another (no other event between, at most three months apart) share one.
pub fn marks(log: &[u16], first: u32, last: u32, text: impl Fn(u16) -> String) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    // the last mark's kind and holes, while it can still take more
    let mut run: Option<(u16, Vec<i32>)> = None;
    for m in first..=last {
        let v = log.get((m % KEPT) as usize).copied().unwrap_or(0);
        if v == 0 {
            continue;
        }
        let t = text(v);
        if t.is_empty() {
            continue;
        }
        let ty = v & 0xffe0;
        let groups = matches!(ty, log::HOLE | log::TOP100 | log::TOP18);
        if let (true, Some((rty, holes)), Some(prev)) = (groups, run.as_mut(), out.last_mut()) {
            if *rty == ty && m - prev.months.last().copied().unwrap_or(m) <= 3 {
                holes.push((v & 0x1f) as i32);
                prev.months.push(m);
                let key = match ty {
                    log::HOLE => "STR_HISTO_HOLES_OPENED",
                    log::TOP100 => "STR_HISTO_HOLES_TOP_100",
                    _ => "STR_HISTO_HOLES_TOP_18",
                };
                prev.text = trf(key, &[("HOLES", &hole_runs(holes))]);
                continue;
            }
        }
        run = groups.then(|| (ty, vec![(v & 0x1f) as i32]));
        out.push(Mark { months: vec![m], text: t, big: is_big(v) });
    }
    out
}

/// Whether (x, y) is on the plot.
fn in_plot(x: f32, y: f32) -> bool {
    let (x0, y0, x1, y1) = CLIP;
    x >= x0 as f32 && x < x1 as f32 && y >= y0 as f32 && y < y1 as f32
}

/// A box on the plot (x, y, w, h).
type Bx = (f32, f32, f32, f32);

fn overlaps(a: Bx, b: Bx) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Places labels of sizes `sizes` (w, h) anchored at `anchors` (x, y of the event on the plot), in order: each beside its
/// stalk (to the right, or to the left at the right edge), in the row free of the labels before it that covers the fewest
/// line points (`cover` counts them for a box), the nearer to just above its event the better. None where no row is free.
pub fn place(sizes: &[(f32, f32)], anchors: &[(f32, f32)], top: f32, bottom: f32, cover: impl Fn(Bx) -> usize) -> Vec<Option<Bx>> {
    let mut placed: Vec<Bx> = Vec::new();
    let mut out = Vec::new();
    for (&(w, h), &(ax, ay)) in sizes.iter().zip(anchors) {
        let x = if ax + 5.0 + w <= RIGHT { ax + 5.0 } else { (ax - 5.0 - w).max(LEFT) };
        let mut best: Option<(f32, Bx)> = None;
        let mut y = top;
        while y + h <= bottom {
            let b = (x, y, w, h);
            if !placed.iter().any(|&p| overlaps(p, (b.0 - 2.0, b.1 - 1.0, b.2 + 4.0, b.3 + 2.0))) {
                let score = cover(b) as f32 * 1000.0 + (y + h * 0.5 - (ay - 24.0)).abs();
                if best.is_none_or(|(s, _)| score < s) {
                    best = Some((score, b));
                }
            }
            y += 3.0;
        }
        if let Some((_, b)) = best {
            placed.push(b);
        }
        out.push(best.map(|(_, b)| b));
    }
    out
}

/// A pill (the art's scale and legend shape): a dark edge round a fill, its ends round.
fn pill(g: &mut Gfx, s: &Ui, r: Rect, fill: [f32; 4]) {
    let span = |g: &mut Gfx, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]| {
        let rad = h * 0.5;
        for k in 0..h as i32 {
            let dy = k as f32 + 0.5 - rad;
            let inset = (rad - (rad * rad - dy * dy).max(0.0).sqrt()).round();
            s.fill(g, x + inset, y + k as f32, w - 2.0 * inset, 1.0, c);
        }
    };
    span(g, r.x, r.y, r.w, r.h, OUTLINE);
    span(g, r.x + 1.5, r.y + 1.5, r.w - 3.0, r.h - 3.0, fill);
}

/// The cup by a big event's label: gold with a dark edge, 12 by 12 from (x, y).
fn cup(g: &mut Gfx, s: &Ui, x: f32, y: f32) {
    let parts: [(f32, f32, f32, f32); 9] = [
        (1.0, 0.0, 10.0, 1.0),
        (2.0, 1.0, 8.0, 4.0),
        (3.0, 5.0, 6.0, 1.0),
        (4.0, 6.0, 4.0, 1.0),
        (5.0, 7.0, 2.0, 2.0),
        (3.0, 9.0, 6.0, 2.0),
        (0.0, 1.0, 1.0, 3.0),
        (11.0, 1.0, 1.0, 3.0),
        (1.0, 3.0, 1.0, 1.0),
    ];
    for &(px, py, w, h) in &parts {
        s.fill(g, x + px - 1.0, y + py - 1.0, w + 2.0, h + 2.0, rgb(0.35, 0.22, 0.0));
    }
    for &(px, py, w, h) in parts.iter().chain(&[(10.0, 3.0, 1.0, 1.0)]) {
        s.fill(g, x + px, y + py, w, h, rgb(1.0, 0.80, 0.15));
    }
    s.fill(g, x + 3.0, y + 1.0, 1.0, 3.0, rgb(1.0, 0.97, 0.7));
}

/// The steps a scale divides by, the exe's cash steps (1, 2, 4, 10, 20, 40, 80) carried on.
const STEPS: [i32; 13] = [1, 2, 4, 10, 20, 40, 80, 200, 400, 800, 2000, 4000, 8000];

/// The smallest step that brings `v` to the plot's top or below: the heights (reports_ui.rs `squash`) reach 450, the
/// plot's height, at 2500.
pub fn fit_div(v: i32) -> i32 {
    STEPS.into_iter().find(|&d| v.saturating_abs() / d <= 2500).unwrap_or(STEPS[STEPS.len() - 1])
}

/// The divisors the lines are drawn with: the left scale's (skill and fun both, so the scale reads true for both), the
/// right scale's (cash) and the members'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scales {
    pub left: i32,
    pub cash: i32,
    pub members: i32,
}

/// The scales that hold every month's figures (cash, fun, skill, members) of `rows`: skill and fun only where shown.
pub fn fit_scales(rows: impl Iterator<Item = [i32; 4]>, skill: bool, fun: bool) -> Scales {
    let (mut left, mut cash, mut members) = (0, 0, 0);
    for r in rows {
        if skill {
            left = left.max(r[2]);
        }
        if fun {
            left = left.max(r[1]);
        }
        cash = cash.max(r[0].saturating_abs());
        members = members.max(r[3]);
    }
    // four pixels a member up to 112, then two, one, a half and so on
    let members = [1, 2, 4, 8, 16, 32, 64].into_iter().find(|&d| 4 * members / d <= 450).unwrap_or(64);
    Scales { left: fit_div(left), cash: fit_div(cash), members }
}

/// The part of the segment (x0, y0)-(x1, y1) between heights `top` and `bottom`, if any.
fn clip_y(x0: f32, y0: f32, x1: f32, y1: f32, top: f32, bottom: f32) -> Option<(f32, f32, f32, f32)> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let dy = y1 - y0;
    for (p, q) in [(-dy, y0 - top), (dy, bottom - y0)] {
        if p.abs() < 1e-6 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 <= t1).then_some((x0 + (x1 - x0) * t0, y0 + dy * t0, x0 + (x1 - x0) * t1, y0 + dy * t1))
}

impl App {
    /// The months on show: the first and the last (this month), from the range picked and the months kept.
    fn histo_months(&self) -> (u32, u32) {
        let last = self.club.date() >> 10;
        let oldest = last.saturating_sub(KEPT - 2).max(1);
        if let Some((a, b)) = self.xs.histo.zoom {
            let (a, b) = (a.max(oldest), b.min(last));
            if a < b {
                return (a, b);
            }
        }
        let r = self.xs.histo.range;
        let first = if r == 0 { oldest } else { last.saturating_sub(r - 1).max(oldest) };
        (first, last.max(first))
    }

    /// Month `m`'s x on the plot, the months spread over its width.
    fn histo_x(m: u32, first: u32, last: u32) -> f32 {
        if last == first {
            LEFT
        } else {
            LEFT + (m - first) as f32 * (RIGHT - LEFT) / (last - first) as f32
        }
    }

    /// The month under x on the plot.
    fn histo_month_at(x: f32, first: u32, last: u32) -> u32 {
        if last == first {
            return first;
        }
        let f = (x - LEFT) / (RIGHT - LEFT) * (last - first) as f32;
        (first as f32 + f.round()).clamp(first as f32, last as f32) as u32
    }

    /// A click or tap on the page: a range button, a legend button or a month on the plot. False for anywhere else, which
    /// closes the page as the original's click does.
    pub fn histo_click(&mut self, x: f32, y: f32, right: bool) -> bool {
        self.histo_load();
        let st = &mut self.xs.histo;
        for (i, &r) in RANGES.iter().enumerate() {
            if range_button(i).has(x, y) {
                st.range = r;
                st.zoom = None;
                st.cursor = None;
                save(st);
                return true;
            }
        }
        for (i, r) in LEGEND.iter().enumerate() {
            if r.has(x, y) {
                if i < 3 {
                    st.hidden[i] = !st.hidden[i];
                } else {
                    let n = EVENT_KEYS.len() as u8;
                    st.events = (st.events + if right { n - 1 } else { 1 }) % n;
                }
                save(st);
                return true;
            }
        }
        if TAB.has(x, y) {
            return true;
        }
        if in_plot(x, y) {
            if right {
                // a right click on the plot leaves a zoomed span for the range again
                st.zoom = None;
                st.cursor = None;
            } else {
                let (first, last) = self.histo_months();
                self.xs.histo.drag = Some(Self::histo_month_at(x, first, last));
            }
            return true;
        }
        false
    }

    /// The left button let go: a press on the plot that moved two months or more zooms to the months it crossed, one that
    /// stayed put taps its month (again: lets it go). False when no press on the plot was under way.
    pub fn histo_release(&mut self, x: f32, _y: f32) -> bool {
        let Some(a) = self.xs.histo.drag.take() else { return false };
        let (first, last) = self.histo_months();
        let b = Self::histo_month_at(x.clamp(LEFT, RIGHT), first, last);
        let st = &mut self.xs.histo;
        if a.abs_diff(b) >= 2 {
            st.zoom = Some((a.min(b), a.max(b)));
            st.cursor = None;
        } else {
            st.cursor = if st.cursor == Some(a) { None } else { Some(a) };
        }
        st.key_at = None;
        true
    }

    /// The page's keys: Left and Right step the month shown (from this month), Home and End go to the first and the last,
    /// 1 to 6 pick a range (1, 5, 10, 25, 50 years, All). False for any other key, which closes the page as before.
    pub fn histo_key(&mut self, k: miniquad::KeyCode) -> bool {
        use miniquad::KeyCode as K;
        self.histo_load();
        let (first, last) = self.histo_months();
        let pointer = self.info.pointer;
        let st = &mut self.xs.histo;
        let now = st.cursor.filter(|&c| c >= first && c <= last);
        let ranges = [K::Key1, K::Key2, K::Key3, K::Key4, K::Key5, K::Key6];
        if let Some(i) = ranges.iter().position(|&r| r == k) {
            st.range = RANGES[i];
            st.zoom = None;
            st.cursor = None;
            save(st);
            return true;
        }
        let m = match k {
            K::Left => now.map_or(last, |c| c.saturating_sub(1).max(first)),
            K::Right => now.map_or(last, |c| (c + 1).min(last)),
            K::Home => first,
            K::End => last,
            _ => return false,
        };
        st.cursor = Some(m);
        st.key_at = Some(pointer);
        true
    }

    /// Reads the kept choices once (the SG_HISTO_VIEW test hook sets them instead).
    fn histo_load(&mut self) {
        if !self.xs.histo.loaded {
            let s = saved(&settings_json());
            let st = &mut self.xs.histo;
            (st.range, st.hidden, st.events, st.loaded) = (s.range, s.hidden, s.events, true);
        }
    }

    /// A log entry's words on this page: a tournament won says so, a place is 2nd, 3rd and so on; the rest as the game
    /// words them.
    fn histo_event_text(&self, v: u16) -> String {
        let place = (v & 0x1f) as i32;
        if v & 0xffe0 == log::TOURNAMENT && place > 0 {
            let pro = self.club.roster.first().map(|p| p.name.as_str()).unwrap_or(tr("STR_LOG_GARY_GOLF"));
            if place == 1 {
                return trf("STR_HISTO_TOURNAMENT_WON", &[("PRO", &pro)]);
            }
            return trf("STR_HISTO_TOURNAMENT_PLACE", &[("PRO", &pro), ("PLACE", &ordinal(place))]);
        }
        self.club.event_text(v)
    }

    /// The scales that fit the months on show (the page's scales are drawn with them).
    pub fn histo_scales(&mut self) -> Scales {
        self.histo_load();
        let (first, last) = self.histo_months();
        let h = &self.club.history;
        let rows = (first..=last).map(|m| h.get((m % KEPT) as usize).copied().unwrap_or([0; 4]));
        fit_scales(rows, !self.xs.histo.hidden[0], !self.xs.histo.hidden[2])
    }

    /// The plot, the legend's buttons and the range tab, on the page the original's code has drawn (art, title, scales
    /// from `histo_scales`).
    pub fn draw_histograph_clear(&mut self, g: &mut Gfx, s: &Ui, sc: Scales) {
        self.histo_load();
        let st = self.xs.histo;
        let (px, py) = self.info.pointer;
        let (first, last) = self.histo_months();
        let (top, bottom) = (CLIP.1 as f32, (CLIP.3 - 1) as f32);
        let h = &self.club.history;
        let sample = |m: u32| h.get((m % KEPT) as usize).copied().unwrap_or([0; 4]);
        let height = |m: u32, k: usize| -> f32 {
            let r = sample(m);
            let v = match k {
                0 => crate::reports_ui::squash(r[2] / sc.left, false),
                1 => crate::reports_ui::squash(r[0] / sc.cash, true),
                2 => crate::reports_ui::squash(r[1] / sc.left, false),
                _ => 4 * r[3] / sc.members,
            };
            (BASE - v) as f32
        };
        let events = st.events;
        // the year starts along the bottom: a tick each, and the year where there is room (every 1, 2, 5, 10 or 25 years)
        let per_year = 8.0 * (RIGHT - LEFT) / (last - first).max(1) as f32;
        let every = [1u32, 2, 5, 10, 25, 50].into_iter().find(|&e| per_year * e as f32 >= 34.0).unwrap_or(100);
        for m in first..=last {
            if m & 7 != 0 {
                continue;
            }
            let x = Self::histo_x(m, first, last).round();
            let year = m >> 3;
            s.fill(g, x, BASE as f32 - 3.0, 1.0, 4.0, rgba(0.0, 0.0, 0.0, 0.45));
            if year % every == 0 {
                let t = (2001 + year).to_string();
                let w = F_ARIAL10.width(&t);
                let lx = (x - w / 2.0).clamp(LEFT, RIGHT - w);
                s.put(g, F_ARIAL10, lx, BASE as f32 - 15.0, &t, rgba(0.0, 0.0, 0.0, 0.5));
            }
        }
        // a zoomed span says how to leave it
        if st.zoom.is_some() {
            let t = tr("STR_HISTO_ZOOMED");
            s.put_centered(g, F_ARIAL10, (LEFT + RIGHT) * 0.5, BASE as f32 - 30.0, t, rgba(0.0, 0.0, 0.0, 0.5));
        }
        // the lines, two pixels wide: skill purple, cash black (red below nothing), fun green, members teal (with the events)
        let cols = [c15(0x4010), crate::ui::rgb(0.0, 0.0, 0.0), c15(0x03e0), c15(0x0210)];
        let shown = [!st.hidden[0], !st.hidden[1], !st.hidden[2], true];
        for k in (0..4).rev() {
            if !shown[k] {
                continue;
            }
            for m in first.max(1)..=last {
                if m == first && first > 1 {
                    continue;
                }
                let m0 = m.saturating_sub(1).max(first.saturating_sub(1));
                let x0 = if m == first { LEFT } else { Self::histo_x(m0, first, last) };
                let y0 = if m == first { BASE as f32 } else { height(m0, k) };
                let (x1, y1) = (Self::histo_x(m, first, last), height(m, k));
                let c = if k == 1 && sample(m)[0] < 0 { c15(0x7d08) } else { cols[k] };
                if let Some((a, b, c2, d)) = clip_y(x0, y0, x1, y1, top, bottom) {
                    s.line(g, a, b, c2, d, 2.0, c);
                }
            }
        }
        // the events: dots on the skill line (or the baseline with it hidden), labels laid out clear of each other
        if events != 3 {
            let marks = marks(&self.club.event_log, first, last, |v| self.histo_event_text(v));
            let anchor_y = |m: u32| if shown[0] { height(m, 0).clamp(top, bottom) } else { bottom };
            let labelled: Vec<usize> = (0..marks.len()).filter(|&i| events == 0 || events == 1 && marks[i].big).collect();
            let font = |big: bool| if big { F_INFO14 } else { F_ARIAL10 };
            let sizes: Vec<(f32, f32)> = labelled
                .iter()
                .map(|&i| {
                    let mk = &marks[i];
                    let w = font(mk.big).width(&mk.text) + if mk.big { 22.0 } else { 6.0 };
                    (w.min(RIGHT - LEFT), if mk.big { 18.0 } else { 13.0 })
                })
                .collect();
            let anchors: Vec<(f32, f32)> = labelled
                .iter()
                .map(|&i| {
                    let m = marks[i].months[0];
                    (Self::histo_x(m, first, last), anchor_y(m))
                })
                .collect();
            // how many points of the lines on show fall in a box (every third pixel across it)
            let cover = |b: Bx| -> usize {
                let mut n = 0;
                let mut x = b.0;
                while x < b.0 + b.2 {
                    let m = Self::histo_month_at(x, first, last);
                    for k in (0..4).filter(|&k| shown[k]) {
                        let y = height(m, k);
                        if y >= b.1 - 2.0 && y <= b.1 + b.3 + 2.0 {
                            n += 1;
                        }
                    }
                    x += 3.0;
                }
                n
            };
            let boxes = place(&sizes, &anchors, top + 3.0, bottom - 16.0, cover);
            let teal = c15(0x0210);
            let stalk = rgba(0.0, 0.85, 0.85, 0.8);
            // the stalks first, then every dot, then the labels over them
            for (j, &i) in labelled.iter().enumerate() {
                let Some(b) = boxes[j] else { continue };
                let (ax, ay) = anchors[j];
                let mid = (b.1 + b.3 * 0.5).round();
                let (ax, ay) = (ax.round(), ay.round());
                s.fill(g, ax, mid.min(ay), 1.0, (ay - mid).abs(), stalk);
                let (ex0, ex1) = if b.0 > ax { (ax, b.0) } else { (b.0 + b.2, ax) };
                s.fill(g, ex0, mid, ex1 - ex0 + 1.0, 1.0, stalk);
                // a run's other months: the stalk's line carried on along them under the label
                let mk = &marks[i];
                if mk.months.len() > 1 {
                    let xl = Self::histo_x(*mk.months.last().unwrap(), first, last).round();
                    for &m in &mk.months[1..] {
                        let x = Self::histo_x(m, first, last).round();
                        let y = anchor_y(m).round();
                        s.fill(g, x, (b.1 + b.3).min(y), 1.0, (y - b.1 - b.3).abs(), rgba(0.0, 0.85, 0.85, 0.35));
                    }
                    s.fill(g, ax, (b.1 + b.3).round(), xl - ax + 1.0, 1.0, rgba(0.0, 0.85, 0.85, 0.5));
                }
            }
            for mk in &marks {
                for &m in &mk.months {
                    let (x, y) = (Self::histo_x(m, first, last).round(), anchor_y(m).round());
                    if mk.big {
                        s.fill(g, x - 3.0, y - 3.0, 7.0, 7.0, rgb(0.35, 0.22, 0.0));
                        s.fill(g, x - 2.0, y - 2.0, 5.0, 5.0, rgb(1.0, 0.80, 0.15));
                    } else {
                        s.fill(g, x - 3.0, y - 3.0, 7.0, 7.0, rgba(0.984, 0.969, 0.933, 0.9));
                        s.fill(g, x - 2.0, y - 2.0, 5.0, 5.0, teal);
                    }
                }
            }
            for (j, &i) in labelled.iter().enumerate() {
                let Some(b) = boxes[j] else { continue };
                let mk = &marks[i];
                if mk.big {
                    s.fill(g, b.0, b.1, b.2, b.3, rgba(0.35, 0.22, 0.0, 0.85));
                    s.fill(g, b.0 + 1.0, b.1 + 1.0, b.2 - 2.0, b.3 - 2.0, rgb(1.0, 0.96, 0.78));
                    cup(g, s, b.0 + 4.0, b.1 + 3.0);
                    s.put(g, F_INFO14, b.0 + 19.0, b.1 + 1.0, &mk.text, rgb(0.30, 0.18, 0.0));
                } else {
                    s.fill(g, b.0, b.1, b.2, b.3, rgba(0.984, 0.969, 0.933, 0.88));
                    s.put(g, F_ARIAL10, b.0 + 3.0, b.1 + 1.0, &mk.text, teal);
                }
            }
        }
        // the month under the pointer (a nearby event's month first), else a tapped one: a guide and its values in a box
        // (the keys' month while the pointer stays where it was; a drag under way shades the months it crosses)
        if let Some(a) = st.drag.filter(|_| in_plot(px, py)) {
            let (x0, x1) = (Self::histo_x(a, first, last), px.clamp(LEFT, RIGHT));
            s.fill(g, x0.min(x1), top, (x1 - x0).abs().max(1.0), bottom - top, rgba(0.0, 0.0, 0.4, 0.12));
        }
        let over = in_plot(px, py) && st.key_at != Some((px, py)) && st.drag.is_none();
        let at = if over {
            let m = Self::histo_month_at(px, first, last);
            let near = (m.saturating_sub(3)..=m + 3)
                .filter(|&e| e >= first && e <= last && events != 3)
                .filter(|&e| self.club.event_log.get((e % KEPT) as usize).is_some_and(|&v| v != 0))
                .map(|e| (e, (Self::histo_x(e, first, last) - px).abs()))
                .filter(|&(_, d)| d <= 5.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            Some(near.map_or(m, |n| n.0))
        } else {
            st.cursor.filter(|&c| c >= first && c <= last)
        };
        if let Some(m) = at {
            let x = Self::histo_x(m, first, last).round();
            s.fill(g, x, top, 1.0, bottom - top, rgba(0.0, 0.0, 0.3, 0.35));
            let r = sample(m);
            let date =
                trf("STR_GRAPHS_MONTH", &[("MONTH", &tr(crate::hud_ui::MONTH_KEYS[(m & 7) as usize])), ("YEAR", &(2001 + (m >> 3)))]);
            let mut lines: Vec<(String, [f32; 4])> = vec![(date, c15(0))];
            if shown[0] {
                lines.push((trf("STR_HISTO_SKILL", &[("VALUE", &crate::info_ui::hundredths(r[2]))]), cols[0]));
            }
            if shown[1] {
                let v = format!("\u{a7}{}", crate::screens_ui::digits(r[0] as i64 * 100));
                lines.push((trf("STR_HISTO_CASH", &[("VALUE", &v)]), if r[0] < 0 { c15(0x6000) } else { cols[1] }));
            }
            if shown[2] {
                // in hundredths, as the left scale reads it
                lines.push((trf("STR_HISTO_FUN", &[("VALUE", &crate::info_ui::hundredths(r[1]))]), c15(0x01e0)));
            }
            if shown[3] {
                lines.push((trf("STR_HISTO_MEMBERS", &[("VALUE", &r[3])]), cols[3]));
                let v = self.club.event_log.get((m % KEPT) as usize).copied().filter(|_| events != 3).unwrap_or(0);
                let t = if v != 0 { self.histo_event_text(v) } else { String::new() };
                if !t.is_empty() {
                    lines.push((t, if is_big(v) { rgb(0.45, 0.28, 0.0) } else { cols[3] }));
                }
            }
            let w = lines.iter().map(|l| F_INFO14.width(&l.0)).fold(0.0, f32::max) + 16.0;
            let bh = 16.0 * lines.len() as f32 + 8.0;
            let bx = if x + 12.0 + w < RIGHT { x + 12.0 } else { (x - 12.0 - w).max(LEFT) };
            let by = if over { (py - bh * 0.5).clamp(top + 2.0, bottom - bh - 2.0) } else { top + 4.0 };
            // the box: the reports' navy edge on the pale yellow of the game's tooltips
            s.fill(g, bx - 1.0, by - 1.0, w + 2.0, bh + 2.0, c15(0x0018));
            s.fill(g, bx, by, w, bh, rgb(1.0, 1.0, 0.86));
            for (k, (t, c)) in lines.iter().enumerate() {
                s.put(g, F_INFO14, bx + 8.0, by + 4.0 + 16.0 * k as f32, t, *c);
            }
        }
        // the legend's buttons: a hidden line's ball greyed and its label grey; the Event button says what it shows
        for k in 0..4 {
            let r = LEGEND[k];
            let off = !shown[k];
            let t = if k == 3 {
                tr(EVENT_KEYS[events as usize])
            } else {
                [tr("STR_HISTOGRAPH_SKILL"), tr("STR_HISTOGRAPH_CASH"), tr("STR_HISTOGRAPH_FUN")][k]
            };
            let hover = r.has(px, py);
            let pr = Rect::new(BALL_X[k] + 16.0, 538.0, LEGEND_X[k] + 51.0 - BALL_X[k] - 16.0, 19.0);
            if hover {
                pill(g, s, pr, PILL_HOVER);
            }
            let ink = if off { rgba(0.0, 0.0, 0.0, 0.4) } else { c15(0) };
            // a label wider than its pill ("Members & big events") steps down until it fits, its middle kept on the row's
            let mut f = crate::textsize::fit(F_INFO14, 1.5, t, 96.0);
            while f.width(t) > 98.0 && f.px > 9.0 {
                f.px -= 0.5;
            }
            s.put_centered(g, f, LEGEND_X[k], 542.0 + ((14.0 - f.px) * 0.5).max(0.0).floor(), t, ink);
            if off {
                // the ball under a veil of the panel's colour, crossed
                let (bx, by) = (BALL_X[k], 547.0);
                for dy in -6..=6 {
                    let half = ((42.25 - (dy * dy) as f32).max(0.0)).sqrt().round();
                    s.fill(g, bx - half, by + dy as f32, 2.0 * half, 1.0, rgba(PANEL[0], PANEL[1], PANEL[2], 0.8));
                }
                s.line(g, bx - 5.0, by - 5.0, bx + 5.0, by + 5.0, 1.5, OUTLINE);
            }
        }
        // the range tab over the page's top right: the panel's colour and edge, a button a range
        let t = TAB;
        s.fill(g, t.x + 3.0, t.y, t.w - 6.0, 1.0, OUTLINE);
        s.fill(g, t.x + 1.0, t.y + 1.0, 2.0, 1.0, OUTLINE);
        s.fill(g, t.x + t.w - 3.0, t.y + 1.0, 2.0, 1.0, OUTLINE);
        s.fill(g, t.x, t.y + 3.0, 1.0, t.h - 3.0, OUTLINE);
        s.fill(g, t.x + t.w - 1.0, t.y + 3.0, 1.0, t.h - 3.0, OUTLINE);
        s.fill(g, t.x + 1.0, t.y + 2.0, 1.0, 1.0, OUTLINE);
        s.fill(g, t.x + t.w - 2.0, t.y + 2.0, 1.0, 1.0, OUTLINE);
        s.fill(g, t.x + 3.0, t.y + 1.0, t.w - 6.0, 2.0, PANEL_LIGHT);
        s.fill(g, t.x + 1.0, t.y + 3.0, t.w - 2.0, t.h - 3.0, PANEL);
        s.fill(g, t.x + 1.0, t.y + 3.0, 1.0, t.h - 6.0, PANEL_LIGHT);
        let have = last - (self.club.date() >> 10).saturating_sub(KEPT - 2).max(1) + 1;
        for (i, &r) in RANGES.iter().enumerate() {
            let b = range_button(i);
            let on = st.range == r && st.zoom.is_none();
            // a range longer than the club's history shows what All shows
            let useful = r == 0 || r < have;
            let fill = if on {
                CREAM
            } else if b.has(px, py) && useful {
                PILL_HOVER
            } else {
                PILL
            };
            pill(g, s, b, fill);
            let label = if r == 0 { tr("STR_HISTO_ALL").to_string() } else { trf("STR_HISTO_YEARS_SHORT", &[("COUNT", &(r / 8))]) };
            let ink = if useful || on { c15(0) } else { rgba(0.0, 0.0, 0.0, 0.35) };
            let f = crate::textsize::fit(F_ARIAL10, 1.0, &label, b.w - 4.0);
            s.put_centered(g, f, b.x + b.w * 0.5, b.y + 4.0, &label, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: u16) -> String {
        let (ty, a) = (v & 0xffe0, v & 0x1f);
        match ty {
            log::HOLE => format!("Hole {a} opened."),
            log::TOP100 => format!("Hole {a} rated top 100."),
            log::TOURNAMENT => format!("Gary places {a} in tournament."),
            log::BUILT => "Spa built.".into(),
            _ => String::new(),
        }
    }

    #[test]
    fn hole_runs_list_pairs_and_join_runs() {
        assert_eq!(hole_runs(&[6, 7, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18]), "6 to 13, 15 to 18");
        assert_eq!(hole_runs(&[3, 4]), "3, 4");
        assert_eq!(hole_runs(&[9, 2, 2, 5]), "2, 5, 9");
    }

    #[test]
    fn runs_of_holes_share_a_label() {
        let mut lg = vec![0u16; 500];
        for (m, h) in [(3, 6), (4, 7), (6, 8), (7, 9)] {
            lg[m] = log::HOLE | h;
        }
        lg[8] = log::BUILT | 1;
        lg[9] = log::HOLE | 10;
        lg[20] = log::HOLE | 11;
        lg[21] = log::TOURNAMENT | 1;
        lg[22] = 0x1e0; // an entry that shows nothing
        let m = marks(&lg, 1, 30, text);
        assert_eq!(m.len(), 5);
        assert_eq!(m[0].text, "Holes 6 to 9 opened.");
        assert_eq!(m[0].months, [3, 4, 6, 7]);
        assert_eq!(m[1].text, "Spa built.");
        assert_eq!(m[2].text, "Hole 10 opened.", "a run ends at another event");
        assert_eq!(m[3].text, "Hole 11 opened.", "and more than three months apart");
        assert!(m[4].big && !m[0].big);
    }

    #[test]
    fn labels_never_overlap_and_crowded_ones_drop() {
        let sizes = vec![(120.0, 13.0); 60];
        let anchors: Vec<(f32, f32)> = (0..60).map(|i| (200.0 + i as f32, 400.0)).collect();
        let b = place(&sizes, &anchors, 75.0, 505.0, |_| 0);
        let placed: Vec<Bx> = b.iter().flatten().copied().collect();
        for (i, a) in placed.iter().enumerate() {
            for c in &placed[i + 1..] {
                assert!(!overlaps(*a, *c));
            }
        }
        assert!(placed.len() >= 25 && placed.len() < 60, "{} placed", placed.len());
        // a label at the right edge goes to the left of its stalk
        let b = place(&[(100.0, 13.0)], &[(690.0, 300.0)], 75.0, 505.0, |_| 0);
        assert!(b[0].unwrap().0 + 100.0 <= 690.0);
    }

    #[test]
    fn places_read_as_english_writes_them() {
        let o: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101].iter().map(|&n| ordinal(n)).collect();
        assert_eq!(o, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "101st"]);
    }

    #[test]
    fn kept_choices_read_back_and_odd_ones_fall_back() {
        assert_eq!(saved(&serde_json::json!({})), Saved::default());
        let v = serde_json::json!({ "histograph": { "range": 80, "hidden": [false, true, false], "events": 2 } });
        assert_eq!(saved(&v), Saved { range: 80, hidden: [false, true, false], events: 2 });
        let v = serde_json::json!({ "histograph": { "range": 77, "events": 9 } });
        assert_eq!(saved(&v), Saved { range: 0, hidden: [false; 3], events: 3 });
    }

    #[test]
    fn scales_fit_every_month_on_show() {
        // the screenshot's club: skill 58.96, fun 29.81, 74 members; today's cash small, once large
        let rows = [[100, 2981, 5896, 74], [-30000, 100, 100, 3], [500, 0, 0, 0]];
        let sc = fit_scales(rows.into_iter(), true, true);
        assert_eq!(sc, Scales { left: 4, cash: 20, members: 1 });
        for r in rows {
            for v in [r[2] / sc.left, r[1] / sc.left, r[0].abs() / sc.cash] {
                assert!(crate::reports_ui::squash(v, false) <= 450);
            }
            assert!(4 * r[3] / sc.members <= 450);
        }
        // fun hidden: the skill alone sets the left scale; a small club keeps the exe's scales
        assert_eq!(fit_scales(rows.into_iter(), true, false).left, 4);
        assert_eq!(fit_scales([[2400, 2500, 2500, 112]].into_iter(), true, true), Scales { left: 1, cash: 1, members: 1 });
        assert_eq!(fit_scales([[0, 0, 0, 300]].into_iter(), true, true).members, 4);
        assert_eq!(fit_div(i32::MIN), 8000);
    }

    #[test]
    fn segments_clip_to_the_plot() {
        assert_eq!(clip_y(0.0, 0.0, 10.0, 100.0, 50.0, 200.0), Some((5.0, 50.0, 10.0, 100.0)));
        assert_eq!(clip_y(0.0, 0.0, 10.0, 10.0, 50.0, 200.0), None);
    }
}

/// The SG_HISTO_DEMO=2 test hook (main.rs): 41 years of a club whose skill and fun climb past the page's top (skill
/// 58.96, fun 29.81 at the end), a month with every hole shut (both ratings at nothing) and 74 members falling away at
/// the end; cash grows past what today's figure scales to, then is spent.
pub fn demo_over(club: &mut sg_core::golfer::Club) {
    let months = 332u32;
    club.tick = club.cal.lag.wrapping_add(months << 10).wrapping_add(300);
    club.history = vec![[0; 4]; KEPT as usize];
    club.event_log = vec![0; KEPT as usize];
    for m in 1..=months {
        let f = m as f32;
        let wave = (f * 0.5).sin();
        let (skill, fun) = if m == 232 {
            (0.0, 0.0)
        } else if m < 232 {
            ((15.0 * f).min(2600.0 + 3.0 * f) + wave * 60.0, (12.0 * f).min(2400.0 + 1.0 * f) + wave * 90.0)
        } else {
            let k = ((f - 232.0) / 30.0).min(1.0);
            (2900.0 + 3000.0 * k + wave * 40.0, 2600.0 + 400.0 * k + wave * 80.0)
        };
        let cash = if m < 300 { 200 * m as i32 } else { 60000 - 1800 * (m as i32 - 300) };
        let members = if m < 300 { (m as i32 / 4).min(74) } else { 74 - (m as i32 - 300) * 2 };
        club.history[m as usize] = [cash, fun as i32, skill as i32, members.max(0)];
    }
    let last = club.history[months as usize];
    (club.cash, club.ratings.skill) = (last[0], last[2]);
    for (i, h) in (1..=18u16).enumerate() {
        club.event_log[2 + 3 * i] = log::HOLE | h;
    }
    club.event_log[240] = log::TOURNAMENT | 1;
}

/// The SG_HISTO_DEMO test hook (main.rs): 19 years of a busy made-up club, holes opening one after another, ratings,
/// buildings, a match, a tournament and the CEO, for stills of the page.
pub fn demo(club: &mut sg_core::golfer::Club) {
    let months = 152u32;
    club.tick = club.cal.lag.wrapping_add(months << 10).wrapping_add(300);
    club.history = vec![[0; 4]; KEPT as usize];
    club.event_log = vec![0; KEPT as usize];
    let mut cash = 300i32;
    for m in 1..=months {
        let f = m as f32;
        let skill = (60.0 * f).min(1500.0 + 4.0 * f) as i32 + ((f * 0.7).sin() * 60.0) as i32;
        let fun = ((f * 18.0).min(2100.0) + (f * 0.4).sin() * 120.0) as i32;
        cash += if m < 40 { -12 + (m as i32 % 5) * 6 } else { 30 + (m as i32 / 3) };
        let members = (m as i32 / 4).min(30);
        club.history[m as usize] = [cash, fun, skill, members];
    }
    let mut put = |m: u32, v: u16| club.event_log[m as usize] = v;
    for (i, h) in (1..=18u16).enumerate() {
        put(2 + i as u32 + (i as u32 / 6), log::HOLE | h);
    }
    for (i, h) in [3u16, 5, 7, 8, 12, 2, 16].iter().enumerate() {
        put(30 + 4 * i as u32, log::TOP100 | h);
    }
    put(28, log::BUILT | 3);
    put(48, log::MATCH);
    put(56, log::BUILT | 5);
    for (i, h) in [4u16, 9, 13, 6].iter().enumerate() {
        put(60 + 3 * i as u32, log::TOP18 | h);
    }
    put(75, log::TOURNAMENT | 1);
    put(82, log::LAND);
    put(90, log::CEO);
    put(97, log::HEIRESS | 2);
    for (i, h) in [10u16, 11, 12, 13, 14, 15].iter().enumerate() {
        put(105 + i as u32, log::HOLE | h);
    }
    put(118, log::TOURNAMENT | 2);
    put(126, log::MATCH | 1);
    put(133, log::BUILT | 8);
    for (i, h) in [1u16, 2, 3].iter().enumerate() {
        put(140 + 2 * i as u32, log::TOP18 | h);
    }
    put(149, log::TOURNAMENT | 1);
}
