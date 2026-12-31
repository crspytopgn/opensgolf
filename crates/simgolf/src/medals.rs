//! World challenges in the game (sg_core::medals; docs/MODDING.md, "World packs"): the goal a world pack sets for its own
//! property, and the medals won.
//!
//! On such a property a page opens before the first hole is built: the challenge, what it needs and the years for gold and
//! silver. Information > World Challenge opens it again with how far the course is, and it comes up by itself when the
//! medal is won. The needs are looked at every game day. The best medal on each property is kept in the save folder and
//! shows on the property's card on the world map. Nothing here runs on the original's own properties, and a game there
//! saves as it did.
//!
//! As the original gives no trophies in a sandbox, neither a sandbox game nor one that used cheats wins a medal; nor does
//! one started on the property's ready-made course (ready_ui.rs).
use crate::app::*;
use crate::extras::{draw_button, wrap};
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::render::Rect;
use crate::ui::{Fnt, Image, Screen as Ui, F_INFO14, F_INFO16, F_MANUAL20, F_MANUAL24};
use serde::{Deserialize, Serialize};
use sg_core::golfer::Hole;
use sg_core::land::{self, Land};
use sg_core::lang::{tr, trf};
use sg_core::medals::{Challenge, Facts, Medal};
use std::collections::BTreeMap;

const BOX: Rect = Rect { x: 96.0, y: 94.0, w: 608.0, h: 400.0 };
/// A medal's cell in the pack's picture, and the small one's in the row under it.
pub const BIG: (f32, f32) = (150.0, 210.0);
pub const SMALL: (f32, f32) = (30.0, 42.0);
const TEXT_X: f32 = BOX.x + 196.0;
const TEXT_W: f32 = BOX.w - 196.0 - 28.0;
/// The best medals, in the save folder.
const MEDALS_FILE: &str = "medals.json";
/// Rounds a par 5 needs before its fun factor counts, and the fun factors Hole Stats calls good, very good and outstanding.
const MIN_ROUNDS: i32 = 20;
const FUN_WORDS: [i32; 3] = [20, 40, 60];

/// What a saved game keeps of its property's challenge.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The property's id.
    pub world: String,
    /// The cash the club came with, which its profit here is counted from.
    pub cash: f64,
    /// SGA tournaments held and won here.
    #[serde(default)]
    pub held: i64,
    #[serde(default)]
    pub won: i64,
    /// The medal won, and the calendar year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medal: Option<(Medal, i32)>,
    /// The difficulty it was won on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
}

/// The page's state (`App::xs`), not saved.
#[derive(Default)]
pub struct State {
    /// Opened by itself for this news, once the course is in view.
    pub due: Option<News>,
    /// What the page says at the top: the news it opened with, else the goal.
    news: Option<News>,
    /// The course as the page shows it, taken when it opens.
    facts: Facts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Start,
    Won,
}

/// The best medal won on a property, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Best {
    pub medal: Medal,
    pub year: i32,
    pub course: String,
    #[serde(default = "moderate")]
    pub difficulty: i32,
}

/// The difficulty of a medal kept before there were four sets of goals: Moderate's was the one there was.
fn moderate() -> i32 {
    1
}

fn best_file() -> std::path::PathBuf {
    save_dir().join(MEDALS_FILE)
}

/// The best medals won in any game, by property id.
pub fn best_medals() -> BTreeMap<String, Best> {
    sg_core::fsutil::read_file(best_file()).and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}

/// Whether `new` replaces what is kept: the one that scores more (`Medal::score`), on the harder difficulty, or won sooner.
fn better(new: &Best, old: Option<&Best>) -> bool {
    let rank = |b: &Best| (b.medal.score(b.difficulty), b.difficulty, -b.year);
    old.is_none_or(|o| rank(new) > rank(o))
}

/// Open par 5s whose fun factor is `fun` or more.
fn par5(h: &Hole, fun: i32) -> bool {
    h.par == 5 && h.tee_shots >= MIN_ROUNDS && sg_core::ratings::hole_stats(h).fun.is_some_and(|f| f >= fun)
}

/// Whether the straight line from a hole's tee to its pin crosses water, wetlands, a stream or rocks.
fn carries(h: &Hole, l: &Land) -> bool {
    let (dx, dy) = (h.pin.0 - h.back.0, h.pin.1 - h.back.1);
    let n = (dx.abs().max(dy.abs()) * 2).max(1);
    (0..=n).any(|k| {
        let at = |from: i32, d: i32| (from as f32 + d as f32 * k as f32 / n as f32).round() as i32;
        let i = at(h.back.0, dx) * land::mn() + at(h.back.1, dy);
        matches!(l.ty.get(i as usize), Some(&(land::T_WATER | land::T_WETLANDS | land::T_MARSH | land::T_RAVINE | land::T_ROCKS)))
    })
}

impl App {
    /// The id of the property in play and its challenge on this game's difficulty, when a world pack gives it one.
    /// None in Play a Championship and the World Tour: the course is only played there, not built.
    pub fn world_challenge(&self) -> Option<(&str, &Challenge)> {
        if self.club.game & sg_core::championship::CHAMPIONSHIP != 0 {
            return None;
        }
        self.info.art.worlds.challenge(self.land.as_ref()?.slot.property, self.difficulty)
    }

    /// The year on this property, from 1, and the calendar year it began.
    fn medal_year(&self) -> (i32, i32) {
        let came = self.land.as_ref().and_then(|l| self.bought_year(l.slot.property)).unwrap_or(0);
        (self.econ.year_index() as i32 - came + 1, 2001 + came)
    }

    /// Whether this game may win a medal.
    fn medal_counts(&self) -> bool {
        !self.econ.sandbox && !self.club.cheated && self.editor.is_none() && !self.xs.kept.ready
    }

    fn medal_facts(&self) -> Facts {
        let kept = self.xs.kept.medal.clone().unwrap_or_default();
        let holes: Vec<&Hole> = self.club.holes.iter().skip(1).take(18).filter(|h| h.par != 0).collect();
        let count = |f: &dyn Fn(&Hole) -> bool| holes.iter().filter(|h| f(h)).count() as i64;
        let mut f = Facts {
            holes: holes.len() as i64,
            par: holes.iter().map(|h| h.par as i64).sum(),
            yards: holes.iter().map(|h| h.length as i64).sum(),
            longest: holes.iter().map(|h| h.length as i64).max().unwrap_or(0),
            par5s: count(&|h| h.par == 5),
            good_par5s: count(&|h| par5(h, FUN_WORDS[0])),
            very_good_par5s: count(&|h| par5(h, FUN_WORDS[1])),
            outstanding_par5s: count(&|h| par5(h, FUN_WORDS[2])),
            downhill: count(&|h| h.flags & 0x2000 != 0),
            top_holes: count(&|h| h.flags & 3 != 0),
            fun: self.club.ratings.fun as i64,
            skill: self.club.ratings.skill as i64,
            members: self.club.member_count() as i64,
            profit: (self.econ.cash - kept.cash) as i64,
            held: kept.held,
            won: kept.won,
            ..Default::default()
        };
        if let Some(l) = &self.land {
            f.carries = count(&|h| carries(h, l));
            for (&ty, &fl) in l.ty.iter().zip(&l.flags) {
                f.flowers += (fl & 0x1000 != 0 && ty != land::T_OUT) as i64;
                f.trees += (ty == land::T_ELM && fl & 0x100 != 0) as i64;
            }
            let mut landmarks = std::collections::BTreeSet::new();
            for o in &l.objects {
                match o.kind {
                    land::K_LANDMARK => _ = landmarks.insert(o.sub),
                    land::K_HOME_SITE => {
                        f.homes += 1;
                        f.celebrities += (o.sub != 0) as i64;
                    }
                    k if k >= land::K_PUTTING_GREEN => f.buildings.push(k),
                    _ => {}
                }
            }
            f.landmarks = landmarks.len() as i64;
        }
        f
    }

    /// Each game tick (scenario_ui.rs `scenario_tick`): the challenge starts with the game, and is looked at once a day.
    pub fn medal_tick(&mut self, tick: u32) {
        let Some((id, _)) = self.world_challenge() else { return };
        if self.xs.kept.medal.as_ref().is_none_or(|k| k.world != id) {
            let kept = Kept { world: id.to_string(), cash: self.econ.cash, ..Default::default() };
            self.xs.kept.medal = Some(kept);
            // (a scripted run's stills are of the course)
            self.xs.medals.due = (self.medal_counts() && !crate::gamefiles::headless()).then_some(News::Start);
        }
        // test hook: SG_MEDAL_LOG=1 prints the course's figures each month
        if tick & 0x3ff == 0 && std::env::var_os("SG_MEDAL_LOG").is_some() {
            println!("medal facts: year {} {:?}", self.medal_year().0, self.medal_facts());
        }
        if tick & 31 == 0 {
            self.medal_check();
        }
    }

    fn medal_check(&mut self) {
        if !self.medal_counts() || self.xs.kept.medal.as_ref().is_none_or(|k| k.medal.is_some()) {
            return;
        }
        let facts = self.medal_facts();
        let (n, came) = self.medal_year();
        let Some((id, c)) = self.world_challenge() else { return };
        if !c.met(&facts) {
            return;
        }
        let (id, medal, year) = (id.to_string(), c.medal_in(n), came + n - 1);
        println!("[{:6.1}s] world challenge: {medal:?} on {id} in year {n} ({year})", self.sim_time);
        if let Some(k) = self.xs.kept.medal.as_mut() {
            k.medal = Some((medal, year));
            k.level = Some(self.difficulty);
        }
        self.xs.medals.due = Some(News::Won);
        let mut all = best_medals();
        let new = Best { medal, year: n, course: self.course_name.clone(), difficulty: self.difficulty };
        if better(&new, all.get(&id)) {
            all.insert(id, new);
            if let Ok(d) = serde_json::to_vec(&all) {
                sg_core::fsutil::write_file(best_file(), &d);
            }
        }
    }

    /// Each frame with the course in view: the page that is due opens.
    pub fn medal_page_due(&mut self) {
        if self.xs.medals.due.is_some() && self.screen == Screen::Play && self.card.is_none() && self.club.award_pending < 0 {
            let news = self.xs.medals.due.take();
            self.open_medal(news);
        }
    }

    /// An SGA tournament over (tourney_after_tick).
    pub fn medal_tournament(&mut self, won: bool) {
        if let Some(k) = self.xs.kept.medal.as_mut() {
            k.held += 1;
            k.won += won as i64;
        }
    }

    pub fn open_medal(&mut self, news: Option<News>) {
        if self.world_challenge().is_none() {
            return;
        }
        self.xs.medals.facts = self.medal_facts();
        self.xs.medals.news = news;
        self.screen = Screen::Medal;
        self.hover = -1;
        if news == Some(News::Won) {
            self.ui_sound(0x38);
            self.screen_jingle(0x7e, Screen::Medal);
        }
    }

    pub fn draw_medal(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        crate::info_ui::dim(g, &s);
        self.draw_info_frame(g, &s, BOX.x, BOX.y, BOX.w, BOX.h);
        let Some((_, c)) = self.world_challenge() else { return g.flush() };
        let property = self.land.as_ref().map_or(0, |l| l.slot.property);
        let (white, yellow, navy, green) = (c15(0x7fff), c15(0x7ff0), c15(0x0018), c15(0x0180));
        let won = self.xs.kept.medal.as_ref().and_then(|k| k.medal);
        let news = self.xs.medals.news;
        let (n, came) = self.medal_year();
        let aim = won.map_or(c.medal_in(n), |w| w.0);
        let last = |m: Medal| match m {
            Medal::Gold => came + c.def.gold - 1,
            _ => came + c.def.silver - 1,
        };

        s.put_shadowed(g, F_MANUAL24, 400.0, BOX.y + 16.0, &c.def.name, yellow, true);
        // the medal won, or the one still to be had in the shade
        let light = if won.is_some() { [1.0; 4] } else { [0.0, 0.0, 0.1, 0.45] };
        let art = self.info.art.worlds.medals(property);
        let (mx, my) = (BOX.x + 24.0, BOX.y + 58.0);
        if let Some(a) = art {
            s.image_part_tint(g, a, mx, my, BIG.0 * aim.column() as f32, 0.0, BIG.0, BIG.1, light);
        }
        let mid = mx + BIG.0 / 2.0;
        if let Some((m, year)) = won {
            s.put_centered(g, F_MANUAL20, mid, my + BIG.1 + 10.0, m.name(), yellow);
            let level = self.xs.kept.medal.as_ref().and_then(|k| k.level).unwrap_or(self.difficulty);
            let when = trf("STR_MEDAL_WHEN", &[("YEAR", &year), ("DIFFICULTY", &tr(level_key(level)))]);
            s.put_centered(g, F_INFO16, mid, my + BIG.1 + 34.0, &when, white);
        } else {
            s.put_centered(g, F_INFO16, mid, my + BIG.1 + 14.0, tr(level_key(self.difficulty)), white);
        }

        // what is said, then the needs
        let text = match news {
            Some(News::Start) => &c.def.brief,
            Some(News::Won) => &c.def.win,
            None => &c.def.goal,
        };
        let mut y = BOX.y + 60.0;
        y = paragraph(g, &s, F_INFO16, y, text, white) + 10.0;
        if news == Some(News::Start) {
            y = paragraph(g, &s, F_INFO16, y, &c.def.goal, yellow) + 10.0;
        }
        for r in c.rows(&self.xs.medals.facts) {
            let met = r.met || won.is_some();
            if met && self.art.info_buttons.tex.is_some() {
                s.image_part(g, &self.art.info_buttons, TEXT_X - 4.0, y - 6.0, 350.0, 0.0, 26.0, 26.0);
            }
            let room = TEXT_W - 30.0 - F_INFO14.width(&r.value) - 12.0;
            s.put_fit(g, F_INFO14, TEXT_X + 26.0, y, room, &r.label, if met { green } else { navy });
            s.put_right(g, F_INFO14, TEXT_X + TEXT_W, y, &r.value, if met { green } else { navy });
            y += 22.0;
        }

        // the three medals and their years
        let foot = BOX.y + BOX.h - 62.0;
        for (i, m) in Medal::ALL.into_iter().enumerate() {
            let x = BOX.x + 24.0 + 164.0 * i as f32;
            if let Some(a) = art {
                small_medal(g, &s, a, m, x, foot);
            }
            let when = if m == Medal::Bronze { tr("STR_MEDAL_ANY_YEAR").into() } else { trf("STR_MEDAL_BY", &[("YEAR", &last(m))]) };
            // a medal out of reach by now is grey
            let c = if won.is_none() && m > aim { c15(0x4210) } else { navy };
            s.put_fit(g, F_INFO14, x + 36.0, foot + 6.0, 122.0, m.name(), c);
            s.put_fit(g, F_INFO14, x + 36.0, foot + 22.0, 122.0, &when, c);
        }
        if !self.medal_counts() && won.is_none() {
            let why = if self.xs.kept.ready { "STR_MEDAL_NOT_READY_MADE" } else { "STR_MEDAL_NOT_HERE" };
            s.put_fit(g, F_INFO14, BOX.x + 24.0, foot - 20.0, BOX.w - 48.0, tr(why), c15(0x5800));
        }
        let r = Rect::new(BOX.x + BOX.w - 70.0, BOX.y + BOX.h - 62.0, 50.0, 50.0);
        if self.art.trans.tex.is_some() {
            s.image_part(g, &self.art.trans, r.x, r.y, 350.0, 140.0, 50.0, 50.0);
        } else {
            draw_button(g, &s, r, "OK", true, false);
        }
        g.flush();
    }

    /// On the world map, the challenge of the property under the pointer, below the pins (where a sandbox has its boxes).
    pub fn draw_map_challenge(&self, g: &mut Gfx, s: &Ui, property: usize) {
        let Some((id, c)) = self.info.art.worlds.challenge(property, self.difficulty) else { return };
        let r = MAP_BOX;
        self.draw_info_frame(g, s, r.x, r.y, r.w, r.h);
        let (white, navy) = (c15(0x7fff), c15(0x0018));
        let best = self.info.best_medals.get(id);
        let mut w = r.w - 24.0;
        if let (Some(b), Some(a)) = (best, self.info.art.worlds.medals(property)) {
            small_medal(g, s, a, b.medal, r.x + r.w - 54.0, r.y + 9.0);
            let level = tr(level_key(b.difficulty));
            s.put_centered(g, F_INFO14, r.x + r.w - 39.0, r.y + 56.0, level, white);
            w -= 56.0;
        }
        s.put_fit(g, F_INFO16, r.x + 12.0, r.y + 10.0, w, &c.def.name, white);
        for (i, l) in wrap(F_INFO14, &c.def.goal, w).iter().take(3).enumerate() {
            s.put(g, F_INFO14, r.x + 12.0, r.y + 30.0 + 15.0 * i as f32, l, navy);
        }
    }
}

/// The map's box for the challenge.
const MAP_BOX: Rect = Rect::new(14.0, 446.0, 344.0, 86.0);

/// Draws `t` wrapped in the page's text column from `y`; returns the y below it.
fn paragraph(g: &mut Gfx, s: &Ui, f: Fnt, y: f32, t: &str, c: [f32; 4]) -> f32 {
    let rows = wrap(f, t, TEXT_W);
    for (i, l) in rows.iter().enumerate() {
        s.put(g, f, TEXT_X, y + 18.0 * i as f32, l, c);
    }
    y + 18.0 * rows.len() as f32
}

/// A difficulty's name.
pub fn level_key(d: i32) -> &'static str {
    ["STR_DIFFICULTY_EASY", "STR_DIFFICULTY_MODERATE", "STR_DIFFICULTY_DIFFICULT", "STR_DIFFICULTY_IMPOSSIBLE"][d.clamp(0, 3) as usize]
}

/// The small medal `m` of a pack's picture.
pub fn small_medal(g: &mut Gfx, s: &Ui, art: &Image, m: Medal, x: f32, y: f32) {
    s.image_part(g, art, x, y, SMALL.0 * m.column() as f32, BIG.1, SMALL.0, SMALL.1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_medal_that_scores_more_is_kept() {
        let b = |medal, difficulty, year| Best { medal, year, course: String::new(), difficulty };
        assert!(better(&b(Medal::Bronze, 0, 12), None));
        assert!(better(&b(Medal::Gold, 1, 5), Some(&b(Medal::Silver, 1, 4))));
        assert!(better(&b(Medal::Gold, 1, 3), Some(&b(Medal::Gold, 1, 5))));
        assert!(!better(&b(Medal::Gold, 1, 5), Some(&b(Medal::Gold, 1, 5))));
        // 2 x 4 beats 3 x 2, 1 x 2 does not beat 3 x 1, and at 3 each the harder one stays
        assert!(better(&b(Medal::Silver, 3, 9), Some(&b(Medal::Gold, 1, 2))));
        assert!(!better(&b(Medal::Bronze, 1, 9), Some(&b(Medal::Gold, 0, 2))));
        assert!(better(&b(Medal::Bronze, 2, 9), Some(&b(Medal::Gold, 0, 2))));
        let old: Best = serde_json::from_str(r#"{"medal":"gold","year":2,"course":"A"}"#).unwrap();
        assert_eq!(old.difficulty, 1);
    }

    #[test]
    fn a_game_without_a_challenge_saves_as_before() {
        assert!(crate::extras::Kept::default().is_empty());
        assert_eq!(serde_json::to_string(&crate::extras::Kept::default()).unwrap(), "{}");
        let kept = crate::extras::Kept { medal: Some(Kept::default()), ..Default::default() };
        assert!(!kept.is_empty());
    }
}
