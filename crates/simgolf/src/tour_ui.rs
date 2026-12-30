//! The World Tour in the game (sg_core::tour; docs/MODDING.md, "World packs"): the title menu's sign, the page with the
//! route, and the tours kept.
//!
//! It goes as Play a Championship does: the difficulty, Pick A Pro, then the course. Between the two last comes the tour's
//! page: every world's star in the order of the route, those beaten ticked, the next one lit, and the trophy, in the shade
//! until the last of them is beaten. The tick (or a click on a star the pro may play) goes there; after the match the page
//! comes back with the star's words. A star has to be beaten before the next will play; a lost or tied match is played
//! again. Each pro has a tour of their own on each difficulty, kept in the save folder.
//!
//! Whoever leaves the page with the trophy won gets an invitation, once: the worlds of the second pack, which nothing else in
//! the tour speaks of (expansion.rs, `secret_waits`). With it in hand the tour goes on to their stars.
//!
//! **Without at least two worlds that are stops, there is no sign**, and nothing here runs.
use crate::app::*;
use crate::extras::wrap;
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::render::Rect;
use crate::ui::{group, Image, Screen as Ui, F_INFO14, F_INFO16, F_INFO20, F_KLEPTO24, F_MANUAL20, F_MANUAL24};
use serde::{Deserialize, Serialize};
use sg_core::championship::ProFile;
use sg_core::economy::Economy;
use sg_core::golfer::face;
use sg_core::lang::{plural, tr, trf};
use sg_core::tour::{self, Outcome, Stop};

/// The title sign's hover value (after expansion::TITLE_HOVER), and its place: the expansion's own, free once it is here.
pub const TITLE_HOVER: i32 = 17;
use crate::expansion::TITLE_RECT;

/// The tours, in the save folder.
const TOURS_FILE: &str = "worldtour.json";
/// Seconds of play between a match's last putt and the page: the golfers' last words are read on the course.
const AFTER: f64 = 5.0;

const BOX: Rect = Rect { x: 32.0, y: 16.0, w: 736.0, h: 560.0 };
/// The stars, down and then across, and the room of one.
const LIST: (f32, f32) = (BOX.x + 22.0, BOX.y + 54.0);
const CELL: (f32, f32) = (238.0, 54.0);
const ROWS: usize = 8;
const TROPHY: Rect = Rect { x: BOX.x + 512.0, y: BOX.y + 48.0, w: 200.0, h: 300.0 };
const WORDS: Rect = Rect { x: BOX.x + 28.0, y: BOX.y + 474.0, w: 560.0, h: 72.0 };
const BACK: Rect = Rect { x: BOX.x + 616.0, y: BOX.y + 494.0, w: 42.0, h: 42.0 };
const GO: Rect = Rect { x: BOX.x + 670.0, y: BOX.y + 494.0, w: 42.0, h: 42.0 };
const HOVER_BACK: i32 = 100;
const HOVER_GO: i32 = 101;

/// The invitation, its picture's size (the shadow's room round it included), and its two answers.
const LETTER: Rect = Rect { x: 170.0, y: 74.0, w: 460.0, h: 440.0 };
const YES: Rect = Rect { x: LETTER.x + 135.0, y: LETTER.y + 326.0, w: 190.0, h: 30.0 };
const NO: Rect = Rect { x: LETTER.x + 135.0, y: LETTER.y + 366.0, w: 190.0, h: 30.0 };
const HOVER_YES: i32 = 102;
const HOVER_NO: i32 = 103;

/// One stop of the route.
struct Leg {
    /// The property's id and slot.
    id: String,
    slot: usize,
    name: String,
    female: bool,
    portrait: String,
    stop: Stop,
}

/// A pro's tour on one difficulty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Tour {
    pro: String,
    difficulty: i32,
    /// The worlds whose stars are beaten.
    beaten: Vec<String>,
    /// Stakes won less those lost, in money, and the matches it took.
    money: i64,
    matches: i32,
    /// The trophy is won. It stays so when a pack adds stars to beat later.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    won: bool,
    /// The invitation has come.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    invited: bool,
}

/// The page (`App::tour`).
#[derive(Default)]
pub struct State {
    /// World Tour was chosen on the title: the difficulty box and Pick A Pro lead to the page.
    pub pending: bool,
    legs: std::cell::OnceCell<Vec<Leg>>,
    trophy: std::cell::OnceCell<Image>,
    pro: Option<ProFile>,
    tour: Tour,
    /// The match just played: its leg, how it ended and whether it counted.
    news: Option<(usize, Outcome, bool)>,
    /// Off to a leg, and the frames its message has been up.
    go: Option<(usize, u8)>,
    /// `App::sim_time` when the match in play was over.
    over: Option<f64>,
    hover: i32,
    /// The invitation is open over the page.
    letter: bool,
    paper: std::cell::OnceCell<Image>,
}

fn tours_file() -> std::path::PathBuf {
    save_dir().join(TOURS_FILE)
}

fn tours() -> Vec<Tour> {
    sg_core::fsutil::read_file(tours_file()).and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// Puts `t` in the place of the same pro's tour on the same difficulty.
fn keep(all: &mut Vec<Tour>, t: &Tour) {
    all.retain(|o| (&o.pro, o.difficulty) != (&t.pro, t.difficulty));
    all.push(t.clone());
}

/// The route: every world with a stop, a star and a course, by the stops' numbers.
fn route() -> Vec<Leg> {
    let mut legs: Vec<Leg> = sg_core::data::world_slots()
        .into_iter()
        .filter_map(|slot| {
            let id = sg_core::data::property_id(slot);
            let text = sg_core::vfs::world_file(&id, tour::FILE)?;
            let stop = Stop::parse(&String::from_utf8_lossy(&text)).map_err(|e| crate::bugreport::warn(&format!("{id}: {e}"))).ok()?;
            course_file(&id)?;
            let star = sg_core::worldfolk::folk(&id)?.rival?.person;
            let portrait = sg_core::worldfolk::portrait_name(&id, &star.id);
            Some(Leg { slot, name: star.name, female: star.female, portrait, stop, id })
        })
        .collect();
    legs.sort_by_key(|l| (l.stop.stop, l.slot));
    legs
}

/// The world's own course. (Test hook: SG_TOUR_COURSE=FILE is every world's.)
fn course_file(id: &str) -> Option<Vec<u8>> {
    match std::env::var_os("SG_TOUR_COURSE") {
        Some(f) => std::fs::read(f).ok(),
        None => sg_core::vfs::world_file(id, tour::COURSE),
    }
}

/// The place of leg `k` on the page.
fn cell(k: usize, legs: usize) -> Rect {
    let rows = legs.div_ceil(2).clamp(1, ROWS);
    // (seven rows have a little air between them, eight just fit)
    let step = (416.0 / rows as f32).min(CELL.1 + 6.0);
    Rect::new(LIST.0 + (k / rows) as f32 * CELL.0, LIST.1 + (k % rows) as f32 * step, CELL.0 - 6.0, step.min(CELL.1))
}

impl App {
    fn legs(&self) -> &[Leg] {
        self.tour.legs.get_or_init(route)
    }

    /// The first leg whose star is not beaten; None once the trophy is won.
    fn next_leg(&self) -> Option<usize> {
        self.legs().iter().position(|l| !self.tour.tour.beaten.contains(&l.id))
    }

    /// Whether leg `k` may be played: the next one, and for the fun of it any whose star is beaten.
    fn may_play(&self, k: usize) -> bool {
        self.next_leg() == Some(k) || self.legs().get(k).is_some_and(|l| self.tour.tour.beaten.contains(&l.id))
    }

    /// The title sign's place. Not while the expansion's own button is there (an update waits).
    pub fn tour_button(&self) -> Option<Rect> {
        (self.screen == Screen::Menu && self.expansion_button().is_none() && self.legs().len() > 1).then_some(TITLE_RECT)
    }

    pub fn draw_tour_button(&self, g: &mut Gfx, s: &Ui) {
        if let Some(r) = self.tour_button() {
            let note = trf("STR_TOUR_SIGN", &[("COUNT", &self.legs().len())]);
            self.draw_globe_sign(g, s, r, self.hover == TITLE_HOVER, tr("STR_TOUR_TITLE"), &note, 0x6318);
        }
    }

    /// Pick A Pro's tick on the way to the tour: the page, with this pro's tour as far as it is.
    pub fn open_tour(&mut self, pro: ProFile) {
        let new = Tour { pro: pro.person.name.clone(), difficulty: self.difficulty, ..Default::default() };
        let old = tours().into_iter().find(|t| (&t.pro, t.difficulty) == (&new.pro, new.difficulty));
        self.tour.tour = old.unwrap_or(new);
        self.tour.pro = Some(pro);
        self.tour.news = None;
        self.show_tour();
    }

    fn show_tour(&mut self) {
        self.tour.go = None;
        self.tour.letter = false;
        self.tour.over = None;
        self.tour.hover = -1;
        self.hover = -1;
        self.screen = Screen::Tour;
    }

    /// Loads leg `k`'s course and sends the two out: as `start_championship`, on the world's own property.
    fn start_leg(&mut self, g: &mut Gfx, k: usize) -> Result<(), String> {
        let Some(pro) = self.tour.pro.clone() else { return Ok(()) };
        let Some(l) = self.legs().get(k) else { return Ok(()) };
        let (id, slot) = (l.id.clone(), l.slot);
        let again = self.tour.news.is_some_and(|(n, ..)| n == k) || self.tour.tour.beaten.contains(&id);
        let words = if again { l.stop.again.clone() } else { l.stop.welcome.clone() };
        let diff = self.difficulty;
        let mut save = read_save_bytes(&course_file(&id).ok_or_else(|| id.clone())?, tour::COURSE)?;
        if let Some(land) = &mut save.land {
            land.slot.property = slot;
        }
        #[cfg(feature = "multiplayer")]
        self.club_leave_for_load();
        // the luck of a saved game comes with it: here every match has its own
        let luck = self.exe_rng;
        self.load_save(g, save)?;
        self.exe_rng = luck;
        self.difficulty = diff;
        self.club.difficulty = diff;
        // (enough to lose every hole of the last stop: the board has no word to say on a match's stakes)
        self.econ.cash = 5000.0 * Economy::UNIT;
        self.econ.sandbox = false;
        self.game_tick = 0x2c00;
        self.econ.tick = 0x2c00;
        self.club.tick = 0x2c00;
        self.club.cal = Default::default();
        if !self.club.start_tour_match(&self.course, &mut self.exe_rng, &pro, &id, k as i32, &words) {
            return Err(id);
        }
        self.register_portraits(g);
        self.show_player_panel();
        self.edit = false;
        self.screen = Screen::Play;
        // (the course opens on the clubhouse the two set out from)
        if let Some(me) = self.club.g.get(self.club.gary as usize) {
            self.look_at((me.x, me.y));
        }
        println!("world tour: {} plays stop {} ({id}) on {}", pro.person.name, k + 1, self.course_name);
        Ok(())
    }

    /// After the club's tick: the match over (or called off with N), the page comes back.
    pub fn tour_after_tick(&mut self) {
        let Some(m) = &self.club.tour else { return };
        // (the pro may hole out first: the match is over when the star has too)
        if m.outcome.is_none() && !m.off {
            return;
        }
        let over = *self.tour.over.get_or_insert(self.sim_time);
        if m.outcome.is_some() && self.sim_time - over < AFTER || self.screen != Screen::Play {
            return;
        }
        let Some(m) = self.club.tour.take() else { return };
        // (a match saved and loaded brings its pro and tour with it)
        self.open_tour(self.club.pro_file());
        self.club.game = 0;
        self.panel = 0;
        let (Some(outcome), Some(k)) = (m.outcome, self.legs().iter().position(|l| l.id == m.world)) else { return };
        let counts = !self.club.cheated;
        let first = !self.tour.tour.beaten.contains(&m.world);
        println!("[{:6.1}s] world tour: stop {}: {outcome:?}", self.sim_time, k + 1);
        // a match played again with a star already beaten is for the fun of it
        if counts && first {
            let t = &mut self.tour.tour;
            t.matches += 1;
            t.money += m.money as i64 * Economy::UNIT as i64;
            if outcome == Outcome::Won {
                t.beaten.push(m.world);
            }
            self.tour.tour.won |= self.next_leg().is_none();
            self.keep_tour();
        }
        self.tour.news = Some((k, outcome, counts));
        if outcome == Outcome::Won && counts && first && self.next_leg().is_none() {
            self.ui_sound(0x38);
            self.screen_jingle(0x7e, Screen::Tour);
        } else {
            self.ui_sound(if outcome == Outcome::Won { 0x2f } else { 0x30 });
        }
    }

    fn keep_tour(&self) {
        let mut all = tours();
        keep(&mut all, &self.tour.tour);
        if let Ok(d) = serde_json::to_vec(&all) {
            sg_core::fsutil::write_file(tours_file(), &d);
        }
    }

    /// Test hook, --screen tour: SG_TOUR=N[,won|lost|tied] has the first N stars beaten (nothing is kept) and the last
    /// match played, or the next, ended so.
    pub fn test_tour(&mut self) {
        let v = std::env::var("SG_TOUR").unwrap_or_default();
        let (n, end) = v.split_once(',').unwrap_or((&v, ""));
        let n: usize = n.parse().unwrap_or(0);
        self.open_tour(self.club.pro_file());
        self.tour.tour.beaten = self.legs().iter().take(n).map(|l| l.id.clone()).collect();
        self.tour.tour.matches = n as i32;
        self.tour.tour.money = (1..=n as i64).map(|k| k * 6000).sum();
        self.tour.news = match end {
            "won" => Some((n.saturating_sub(1), Outcome::Won, true)),
            "lost" => Some((n, Outcome::Lost, true)),
            "tied" => Some((n, Outcome::Tied, true)),
            _ => None,
        };
    }

    /// Test hook, after --screen tour: SG_TOUR_PLAY=N is off to stop N before the run's time is played.
    pub fn test_tour_play(&mut self, g: &mut Gfx) {
        if let Some(k) = std::env::var("SG_TOUR_PLAY").ok().and_then(|v| v.parse::<usize>().ok()) {
            if let Err(e) = self.start_leg(g, k.saturating_sub(1)) {
                eprintln!("error: {e}");
            }
        }
    }

    fn tour_hit(&self, x: f32, y: f32) -> i32 {
        if self.tour.letter {
            return match () {
                _ if YES.has(x, y) => HOVER_YES,
                _ if NO.has(x, y) => HOVER_NO,
                _ => -1,
            };
        }
        if BACK.has(x, y) {
            return HOVER_BACK;
        }
        if GO.has(x, y) {
            return HOVER_GO;
        }
        let n = self.legs().len();
        (0..n).find(|&k| cell(k, n).has(x, y) && self.may_play(k)).map_or(-1, |k| k as i32)
    }

    pub fn tour_pointer(&mut self, x: f32, y: f32, click: bool) {
        if self.tour.go.is_some() {
            return;
        }
        self.tour.hover = self.tour_hit(x, y);
        if click {
            match self.tour.hover {
                HOVER_BACK => self.tour_leave(),
                HOVER_GO => self.tour_go(self.next_leg()),
                HOVER_YES => self.answer_letter(true),
                HOVER_NO => self.answer_letter(false),
                k if k >= 0 => self.tour_go(Some(k as usize)),
                _ => {}
            }
        }
    }

    pub fn tour_key(&mut self, k: miniquad::KeyCode) {
        use miniquad::KeyCode;
        if self.tour.go.is_some() {
            return;
        }
        let enter = matches!(k, KeyCode::Enter | KeyCode::KpEnter | KeyCode::Space);
        if self.tour.letter {
            if enter || k == KeyCode::Escape {
                self.answer_letter(enter);
            }
            return;
        }
        match k {
            KeyCode::Escape => self.tour_leave(),
            _ if enter => self.tour_go(self.next_leg()),
            _ => {}
        }
    }

    /// Back to the title, by way of the invitation when it is due.
    fn tour_leave(&mut self) {
        if self.tour.tour.won && !self.tour.tour.invited && self.secret_waits() {
            self.tour.tour.invited = true;
            self.keep_tour();
            self.tour.letter = true;
            self.tour.hover = -1;
            return self.ui_sound(0x2f);
        }
        self.tour_close();
    }

    /// The invitation's answer. After a no the way there is still on the world map.
    fn answer_letter(&mut self, yes: bool) {
        self.tour.letter = false;
        self.tour_close();
        if yes {
            self.secret_go();
        }
    }

    fn tour_close(&mut self) {
        self.ui_sound(0x18);
        self.tour.pro = None;
        self.screen = Screen::Menu;
        self.hover = -1;
    }

    /// Off to a leg; with the trophy won there is no next one, and the tick only closes the page.
    fn tour_go(&mut self, k: Option<usize>) {
        match k {
            Some(k) => {
                self.ui_sound(0x18);
                self.tour.go = Some((k, 0));
            }
            None => self.tour_leave(),
        }
    }

    /// The page, over the title picture.
    pub fn draw_tour(&mut self, g: &mut Gfx) {
        if let Some((k, n)) = self.tour.go {
            if n >= 2 {
                self.tour.go = None;
                if let Err(e) = self.start_leg(g, k) {
                    self.club.tour = None;
                    self.show_toast(&trf("STR_TOAST_COULD_NOT_LOAD_COURSE", &[("ERROR", &e)]));
                    self.screen = Screen::Menu;
                    self.draw_menu(g);
                }
                return;
            }
            self.tour.go = Some((k, n + 1));
        }
        self.draw_menu(g);
        crate::ui::set_face(None);
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        s.fill(g, -400.0, -400.0, 1600.0, 1400.0, crate::ui::rgba(0.0, 0.0, 0.0, 0.45));
        self.draw_info_frame(g, &s, BOX.x, BOX.y, BOX.w, BOX.h);
        let (white, yellow, navy, green) = (c15(0x7fff), c15(0x7ff0), c15(0x0018), c15(0x0180));
        s.put_shadowed(g, F_MANUAL24, 400.0, BOX.y + 14.0, tr("STR_TOUR_TITLE"), yellow, true);

        // the stars
        let _ = self.legs();
        let legs = self.tour.legs.take().unwrap_or_default();
        let next = legs.iter().position(|l| !self.tour.tour.beaten.contains(&l.id));
        for (k, l) in legs.iter().enumerate() {
            let r = cell(k, legs.len());
            let beaten = self.tour.tour.beaten.contains(&l.id);
            let lit =
                self.tour.hover == k as i32 || (next == Some(k) && self.tour.hover < 0) || (next == Some(k) && self.tour.hover == HOVER_GO);
            if lit {
                s.fill(g, r.x, r.y, r.w, r.h, crate::ui::rgba(1.0, 1.0, 0.75, 0.55));
            }
            // the golf ball portrait of the original's messages, at half its size
            let ball = (r.x + 2.0, r.y - 1.0, 56.0, 56.0);
            s.image_scaled(g, &self.art.trans, ball, (0.0, 300.0, 140.0, 140.0));
            let head = self.art.world_head(g, &l.portrait, l.female).unwrap_or((l.slot % 19) as u8);
            self.art.halo_cell_in(g, &s, l.female, head, if beaten { face::UPSET } else { face::NEUTRAL } as usize, ball);
            let c = if beaten {
                green
            } else if next == Some(k) {
                navy
            } else {
                c15(0x318c)
            };
            let room = r.w - 64.0 - if beaten { 26.0 } else { 4.0 };
            s.put_fit(g, F_INFO16, r.x + 62.0, r.y + 9.0, room, &l.name, c);
            let place = trf("STR_TOUR_PLACE", &[("NUMBER", &(k + 1)), ("PLACE", &(sg_core::data::records()[l.slot].name()))]);
            s.put_fit(g, F_INFO14, r.x + 62.0, r.y + 28.0, room, &place, c);
            if beaten && self.art.info_buttons.tex.is_some() {
                s.image_part(g, &self.art.info_buttons, r.x + r.w - 28.0, r.y + 13.0, 350.0, 0.0, 26.0, 26.0);
            }
        }

        // the trophy and how the tour goes
        let won = next.is_none() || self.tour.tour.won;
        let trophy = self.tour.trophy.get_or_init(|| {
            let img = sg_core::png::decode_image(include_bytes!("../assets/world_tour_trophy.webp"));
            img.map(|i| Image { tex: Some(g.texture_hd(&i)), w: i.w as f32, h: i.h as f32 }).unwrap_or_default()
        });
        let light = if won { [1.0; 4] } else { [0.0, 0.0, 0.1, 0.45] };
        s.image_scaled_tint(g, trophy, (TROPHY.x, TROPHY.y, TROPHY.w, TROPHY.h), (0.0, 0.0, trophy.w, trophy.h), light);
        let mid = TROPHY.x + TROPHY.w / 2.0;
        let t = &self.tour.tour;
        let beaten = legs.iter().filter(|l| t.beaten.contains(&l.id)).count();
        let money = format!("{}§{}", if t.money < 0 { "-" } else { "" }, group(t.money.unsigned_abs()));
        let mut y = TROPHY.y + TROPHY.h + 8.0;
        s.put_centered_fit(g, F_MANUAL20, mid, y, TROPHY.w, &t.pro, yellow);
        y += 28.0;
        for line in [
            tr(crate::medals::level_key(t.difficulty)).to_string(),
            trf("STR_TOUR_BEATEN", &[("COUNT", &beaten), ("ALL", &legs.len())]),
            trf(plural(t.matches as i64, "STR_TOUR_MATCH", "STR_TOUR_MATCHES"), &[("COUNT", &t.matches)]),
            trf("STR_TOUR_WINNINGS", &[("MONEY", &money)]),
        ] {
            s.put_centered_fit(g, F_INFO16, mid, y, TROPHY.w, &line, white);
            y += 19.0;
        }

        // what is said: the star after a match, else where the road goes on
        let star = |k: usize, words: &str| {
            let words = words.replace("PLAYER", &t.pro);
            trf("STR_RIVAL_SAYS", &[("RIVAL", &legs[k].name), ("WORDS", &words)])
        };
        let mut said = Vec::new();
        match self.tour.news {
            Some((k, Outcome::Won, _)) => said.push((star(k, &legs[k].stop.loses), white)),
            Some((k, Outcome::Lost, _)) => said.push((star(k, &legs[k].stop.wins), white)),
            Some((k, Outcome::Tied, _)) => said.push((trf("STR_TOUR_TIED", &[("PRO", &t.pro), ("RIVAL", &legs[k].name)]), white)),
            None => {}
        }
        if self.tour.news.is_some_and(|(.., counts)| !counts) {
            said.push((tr("STR_TOUR_CHEATED").to_string(), c15(0x5800)));
        }
        said.push(match next {
            None => (trf("STR_TOUR_WON", &[("PRO", &t.pro)]), yellow),
            Some(k) => {
                let r = &sg_core::data::records()[legs[k].slot];
                let at =
                    [("RIVAL", &legs[k].name as &dyn std::fmt::Display), ("PLACE", &r.name()), ("STAKE", &group((k as u64 + 1) * 2000))];
                (trf("STR_TOUR_NEXT", &at), navy)
            }
        });
        let mut y = WORDS.y;
        for (text, c) in &said {
            for l in wrap(F_INFO16, text, WORDS.w) {
                s.put(g, F_INFO16, WORDS.x, y, &l, *c);
                y += 18.0;
            }
        }
        self.tour.legs = legs.into();

        // the original's round buttons: the arrow back and the tick
        for (r, code, sx, sy, label) in [(BACK, HOVER_BACK, 450.0, 190.0, "<"), (GO, HOVER_GO, 300.0, 140.0, "OK")] {
            let lit = self.tour.hover == code;
            if self.art.trans.tex.is_some() {
                s.image_part(g, &self.art.trans, r.x, r.y, sx + if lit { 50.0 } else { 0.0 }, sy, r.w, r.h);
            } else {
                crate::extras::draw_button(g, &s, r, label, true, lit);
            }
        }
        if let Some((k, _)) = self.tour.go {
            let place = self.legs().get(k).map(|l| sg_core::data::records()[l.slot].name().to_string()).unwrap_or_default();
            self.draw_info_frame(g, &s, 272.0, 256.0, 256.0, 64.0);
            s.put_centered_fit(g, F_MANUAL20, 400.0, 268.0, 240.0, &trf("STR_WORLD_OFF_TO", &[("PLACE", &place)]), yellow);
            s.put_centered(g, F_INFO14, 400.0, 296.0, tr("STR_WORLD_ONE_MOMENT"), white);
        }
        if self.tour.letter {
            self.draw_letter(g, &s);
        }
        g.flush();
    }

    /// The invitation, over the page.
    fn draw_letter(&self, g: &mut Gfx, s: &Ui) {
        let paper = self.tour.paper.get_or_init(|| {
            let img = sg_core::png::decode_image(include_bytes!("../assets/invitation.webp"));
            img.map(|i| Image { tex: Some(g.texture_hd(&i)), w: i.w as f32, h: i.h as f32 }).unwrap_or_default()
        });
        s.fill(g, -400.0, -400.0, 1600.0, 1400.0, crate::ui::rgba(0.0, 0.0, 0.05, 0.5));
        s.image_scaled_tint(g, paper, (LETTER.x, LETTER.y, LETTER.w, LETTER.h), (0.0, 0.0, paper.w, paper.h), [1.0; 4]);
        let (ink, mid) = (crate::ui::rgb(0.2, 0.12, 0.3), LETTER.x + LETTER.w / 2.0);
        let to = trf("STR_INVITE_TO", &[("PRO", &self.tour.tour.pro)]);
        s.put_centered_fit(g, F_KLEPTO24, mid, LETTER.y + 44.0, 250.0, &to, ink);
        let mut y = LETTER.y + 86.0;
        for key in ["STR_INVITE_1", "STR_INVITE_2", "STR_INVITE_3"] {
            for l in wrap(F_INFO16, tr(key), 340.0) {
                s.put_centered(g, F_INFO16, mid, y, &l, ink);
                y += 18.0;
            }
            y += 8.0;
        }
        s.put_centered_fit(g, F_KLEPTO24, mid, y + 2.0, 300.0, tr("STR_INVITE_FROM"), crate::ui::rgb(0.55, 0.06, 0.1));
        for (r, code, f, key) in [(YES, HOVER_YES, F_INFO20, "STR_INVITE_YES"), (NO, HOVER_NO, F_INFO16, "STR_INVITE_NO")] {
            let lit = self.tour.hover == code;
            s.fill(g, r.x, r.y, r.w, r.h, crate::ui::rgb(0.55, 0.42, 0.25));
            let paper = if lit { crate::ui::rgb(1.0, 0.99, 0.82) } else { crate::ui::rgb(0.97, 0.93, 0.8) };
            s.fill(g, r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, paper);
            let c = if lit { crate::ui::rgb(0.75, 0.05, 0.1) } else { ink };
            s.put_centered_fit(g, f, r.x + r.w / 2.0, r.y + (r.h - f.px) / 2.0, r.w - 8.0, tr(key), c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pro_has_one_tour_on_each_difficulty() {
        let t = |pro: &str, difficulty, beaten: &[&str]| Tour {
            pro: pro.into(),
            difficulty,
            beaten: beaten.iter().map(|b| b.to_string()).collect(),
            ..Default::default()
        };
        let mut all = vec![t("Gary", 0, &["a"]), t("Gary", 1, &[]), t("Joe", 0, &[])];
        keep(&mut all, &t("Gary", 0, &["a", "b"]));
        assert_eq!(all.len(), 3);
        assert_eq!(all.iter().find(|t| t.pro == "Gary" && t.difficulty == 0).unwrap().beaten.len(), 2);
    }

    /// A tour won before there were invitations is due one; one that came is not forgotten.
    #[test]
    fn the_invitation_comes_once() {
        let old: Tour = serde_json::from_str(r#"{"pro":"Gary","difficulty":0,"beaten":[],"money":0,"matches":0,"won":true}"#).unwrap();
        assert!(old.won && !old.invited);
        let new = Tour { invited: true, ..old };
        let back: Tour = serde_json::from_slice(&serde_json::to_vec(&new).unwrap()).unwrap();
        assert_eq!(back, new);
    }

    #[test]
    fn the_page_has_room_for_every_world() {
        for n in 2..=16 {
            for k in 0..n {
                let r = cell(k, n);
                assert!(r.x + r.w <= TROPHY.x && r.y + r.h <= WORDS.y, "{n} stops: {k} {r:?}");
                for j in 0..k {
                    let q = cell(j, n);
                    assert!(r.x >= q.x + q.w || r.y >= q.y + q.h || q.y >= r.y + r.h, "{n} stops: {j} meets {k}");
                }
            }
        }
    }

    /// A match on a real course, both played by the game, ends with a result whoever holes out last, and the page comes.
    #[test]
    fn a_match_ends_and_the_page_comes_back() {
        let toml = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/golfers.toml")).unwrap();
        let zip = std::sync::Arc::new(
            sg_core::zip::Zip::open(sg_core::zip::write(&[("gfx/x.pcx", b"x"), ("world/golfers.toml", &toml)])).unwrap(),
        );
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/playcount.sgs")).unwrap();
        for seed in 0..4 {
            let mut a = App::with_clock(std::path::PathBuf::new(), 4242);
            a.load_save_into(None, read_save_bytes(&data, "test").unwrap(), false).unwrap();
            // (a new App mounts its own packs, here none)
            let source = sg_core::vfs::Source::Zip { zip: zip.clone(), prefix: String::new() };
            let layer = sg_core::vfs::Layer::new("egypt", std::sync::Arc::new(source)).for_world(Some("ancient-egypt".into()));
            sg_core::vfs::mount(&std::env::temp_dir().join("sg-tour"), vec![layer]);
            // no game files here: a roster of nobodies
            a.club.roster.resize(100, Default::default());
            a.club.members.resize(100, Default::default());
            (0..seed * 7).for_each(|_| _ = a.exe_rng.below(100));
            a.auto_aim = 1;
            (a.game_tick, a.club.tick, a.econ.tick) = (0x2c00, 0x2c00, 0x2c00);
            let mut pro = a.club.pro_file();
            pro.skills[..10].fill(2);
            let c = a.course.clone();
            assert!(a.club.start_tour_match(&c, &mut a.exe_rng, &pro, "ancient-egypt", 0, "Hello."));
            let end = a.game_tick + 16000;
            while a.game_tick < end && a.club.tour.as_ref().is_some_and(|t| t.outcome.is_none()) {
                a.step_game(sg_core::flight::TICK_MS / 1000.0 + 1e-4);
                let out = a.club.g.iter().take(sg_core::golfer::SLOTS).filter(|g| g.hole > 0).count();
                assert!(out <= 2, "the course is theirs alone");
            }
            assert!(a.club.tour.as_ref().unwrap().outcome.is_some(), "seed {seed}");
            a.sim_time += AFTER + 1.0;
            a.step_game(sg_core::flight::TICK_MS / 1000.0 + 1e-4);
            a.sim_time += AFTER + 1.0;
            a.step_game(sg_core::flight::TICK_MS / 1000.0 + 1e-4);
            assert!(a.screen == Screen::Tour && a.club.tour.is_none() && a.tour.tour.pro == a.pro_name());
        }
        sg_core::vfs::unmount();
    }
}
