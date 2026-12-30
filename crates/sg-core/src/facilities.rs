//! Two more buildings, the port's own: the golf academy, which trains the club's pro (and its wilder hitters), and the mini golf,
//! which keeps the golfers' families happy. Neither is in the original. They are offered only on a property a pack added
//! (`data::World`) whose entry says `facilities = true`, since the pack draws them; everywhere else the game is as it was.
//!
//! They work as the original's own buildings do: each opens with a hole (`holes_needed`, going on where the Airstrip left
//! off), costs a price from the building table, is no use until a path joins it to the clubhouse, and can be upgraded once
//! with a Country Club.
//!
//! The golf academy (`K_ACADEMY`):
//! * a great shot of the pro's raises the skill it shows by one more a level;
//! * upgraded, a terrible shot no longer costs any;
//! * at the end of each year the pro takes a lesson for each level, in the weakest skill;
//! * the golfers without the accuracy skill (`Person::kind`), whom the original's pro shop does nothing for, stop there
//!   before they tee off, once a round, pay for a lesson and hit straighter.
//!
//! The mini golf (`K_MINI_GOLF`):
//! * golfers come to the club in a better mood, one better a level (as with the Swim Club);
//! * on their way home they stop for a game, and pay for it;
//! * one who has stormed off the course may calm down there and forgive the club: half of them, all of them once it is
//!   upgraded.

use crate::course::Course;
use crate::geom::UNIT;
use crate::golfer::{flag, Club, Column};
use crate::land::ExeRng;
use crate::lang::{tr, trf};

pub const K_ACADEMY: i32 = 20;
pub const K_MINI_GOLF: i32 = 21;
/// The original's object kinds; the two here come after them.
pub const ORIGINAL_KINDS: usize = 20;
/// Object kinds in all.
pub const KINDS: usize = 22;

/// What a golfer thinks at each (`Club::event`), after `happenings::THOUGHT`.
pub const THOUGHT_ACADEMY: u32 = 0x61;
pub const THOUGHT_MINI_GOLF: u32 = 0x62;

/// Golfer::visits bits: has been there, is on the way there.
pub mod visit {
    pub const ACADEMY: u8 = 1;
    pub const TO_ACADEMY: u8 = 2;
    pub const MINI_GOLF: u8 = 4;
    pub const TO_MINI_GOLF: u8 = 8;
}

/// A golfer's fee, plain and upgraded, in the game's units.
const ACADEMY_FEE: [i32; 2] = [10, 16];
const MINI_GOLF_FEE: [i32; 2] = [5, 9];

/// Whether a kind is one of the two here.
pub fn is_facility(kind: i32) -> bool {
    kind == K_ACADEMY || kind == K_MINI_GOLF
}

/// Whether an object kind is a building that needs a path to the clubhouse to be of use.
pub fn needs_path(kind: i32) -> bool {
    (6..=14).contains(&kind) || is_facility(kind)
}

/// Whether the property in slot `world` offers the two.
pub fn offered(world: Option<usize>) -> bool {
    world.filter(|&w| w >= 16).and_then(crate::data::world_at).is_some_and(|w| w.facilities)
}

/// The hole that opens a kind: the two after the Airstrip's.
pub fn holes_needed(kind: i32) -> i32 {
    if kind == K_MINI_GOLF {
        13
    } else {
        14
    }
}

/// The unlock counter's value (`Club::unlocked`) while a kind is the next to open.
fn slot(kind: i32) -> i32 {
    if kind == K_MINI_GOLF {
        15
    } else {
        16
    }
}

/// Whether a kind is open with the counter at `unlocked` and `holes` holes open. (The holes count by themselves too: a course
/// saved before there were such buildings has had its thirteenth hole already.)
pub fn open(kind: i32, unlocked: i32, holes: usize) -> bool {
    unlocked > slot(kind) || holes as i32 >= holes_needed(kind)
}

/// The picture a message about one of the two shows (`message_by`'s speaker; minus the kind is a pop-up icon's number).
pub fn speaker(kind: i32) -> i32 {
    -100 - kind
}

/// The kind a message's speaker stands for, if it is a building: the original's (-6 to -14) or one of the two here.
pub fn speaker_kind(speaker: i32) -> Option<i32> {
    match -speaker {
        k @ 6..=14 => Some(k),
        k if is_facility(k - 100) => Some(k - 100),
        _ => None,
    }
}

/// Where golfer `g` stands at a facility: on the academy's lawn, in front of the building whichever way it faces, or at one
/// of the mini golf's four holes, each at the middle of a side.
fn spot(c: &Course, o: &crate::land::Object, g: usize) -> (i32, i32) {
    let size = c.object_edge(o.kind);
    let (edge, mid) = (size * UNIT, size * UNIT / 2);
    let at = if o.kind == K_ACADEMY {
        crate::objects::turn_in_lot((mid - 430 + 880 * (g as i32 & 1), edge - 560), size, o.dir)
    } else {
        [(edge - 400, mid), (mid, edge - 400), (400, mid), (mid, 400)][g & 3]
    };
    (o.a * UNIT + at.0, o.b * UNIT + at.1)
}

impl Club {
    /// What opening hole `h` adds when the original's buildings are all open: the next of the two here. Moves the counter on.
    pub(crate) fn unlock_facility(&mut self, h: i32) -> Option<String> {
        let kind = [K_MINI_GOLF, K_ACADEMY].into_iter().find(|&k| slot(k) == self.unlocked)?;
        if !offered(self.world) || h < holes_needed(kind) || self.sandbox || self.extras.unlock_all {
            return None;
        }
        self.unlocked += 1;
        let blurb = if kind == K_ACADEMY { "STR_UNLOCK_GOLF_ACADEMY" } else { "STR_UNLOCK_MINI_GOLF" };
        Some(trf("STR_UNLOCK_BUILDING", &[("BUILDING", &crate::land::building_name(kind)), ("WHAT", &tr(blurb))]))
    }

    /// The way to a facility of `kind` for golfer `g`, within `reach` tiles (two more once on the way): the object and where
    /// to stand.
    fn way_to(&mut self, c: &Course, g: usize, kind: i32, reach: i32, going: u8) -> Option<(i32, (i32, i32))> {
        let gg = &self.g[g];
        let reach = if gg.visits & going != 0 { reach + 2 } else { reach };
        let (b, d) = c.nearest(kind, gg.x, gg.y);
        if b < 0 || c.oper_of(kind) == 0 || d >= reach * UNIT {
            self.g[g].visits &= !going;
            return None;
        }
        self.g[g].visits |= going;
        Some((b, spot(c, &c.objects[b as usize], g)))
    }

    /// A golfer without the accuracy skill goes to the academy before the first shot of a hole, once a round.
    pub(crate) fn academy_way(&mut self, c: &Course, g: usize) -> Option<(i32, (i32, i32))> {
        let gg = &self.g[g];
        if gg.visits & visit::ACADEMY != 0 || gg.class & 2 != 0 || gg.kind != 0 || gg.hole >= 19 {
            return None;
        }
        self.way_to(c, g, K_ACADEMY, 5, visit::TO_ACADEMY)
    }

    /// A golfer going home, done or fed up, stops for a game of mini golf.
    pub(crate) fn mini_golf_way(&mut self, c: &Course, g: usize) -> Option<(i32, (i32, i32))> {
        let gg = &mut self.g[g];
        if gg.visits & visit::MINI_GOLF != 0 || gg.kind != 0 || gg.hole != 19 || gg.sx == -1 {
            return None;
        }
        self.way_to(c, g, K_MINI_GOLF, 12, visit::TO_MINI_GOLF)
    }

    /// Golfer `g` arrives at a facility.
    pub(crate) fn at_facility(&mut self, c: &mut Course, rng: &mut ExeRng, g: usize, kind: i32) {
        let at = (self.g[g].x, self.g[g].y);
        let up = (c.level_of(kind) > 1) as usize;
        if kind == K_ACADEMY {
            self.g[g].pause = -16 - rng.below(9);
            self.g[g].visits |= visit::ACADEMY;
            self.event(c, rng, g, THOUGHT_ACADEMY, 0x14);
            self.earn(ACADEMY_FEE[up], Column::FoodDrink, at);
            return;
        }
        // a putt or two, as on the putting green
        self.g[g].pause = -24 - rng.below(9);
        self.g[g].club = 13;
        self.g[g].anim = 0;
        self.g[g].visits |= visit::MINI_GOLF;
        self.earn(MINI_GOLF_FEE[up], Column::FoodDrink, at);
        self.event(c, rng, g, THOUGHT_MINI_GOLF, 0x14);
        if self.g[g].flags & flag::LEAVING != 0 && (up == 1 || rng.below(2) == 0) {
            let gg = &mut self.g[g];
            gg.flags &= !flag::LEAVING;
            gg.mood = gg.mood.max(1);
            gg.momentum = 0;
            self.member_mut(g).gone = 0;
            let text = trf("STR_MSG_MINI_GOLF_CALMS", &[("GOLFER", &self.name(g))]);
            self.message_as(text, g as i32, 1, Some(crate::golfer::face::HAPPY));
        }
    }

    /// What a great shot adds to the pro's skill.
    pub(crate) fn skill_gain(&self, c: &Course) -> i32 {
        1 + c.oper_of(K_ACADEMY).clamp(0, 2)
    }

    /// Whether a terrible shot leaves the pro's skill alone.
    pub(crate) fn skill_kept(&self, c: &Course) -> bool {
        c.oper_of(K_ACADEMY) >= 2
    }

    /// The most a skill of the pro's can be on a course of this rank (0x407e00: 6, 8, 10, then no limit but the scale's ten).
    pub(crate) fn skill_cap(&self) -> i32 {
        (crate::economy::rank((self.next_hole - 1).max(0) as usize) * 2 + 6).min(10)
    }

    /// The academy's lessons at the end of a year: one a level, each a point on the weakest skill the pro has.
    pub(crate) fn academy_year(&mut self, c: &Course) {
        let lessons = c.oper_of(K_ACADEMY).clamp(0, 2);
        if lessons == 0 || self.championship() {
            return;
        }
        let cap = self.skill_cap();
        let mut taught: Vec<usize> = Vec::new();
        for _ in 0..lessons {
            let weakest = (0..12).filter(|&k| (1..cap).contains(&(self.pro_skill[k] as i32))).min_by_key(|&k| self.pro_skill[k]);
            let Some(k) = weakest else { break };
            self.pro_skill[k] += 1;
            // the pro may be out on the course
            if let Some(pro) = usize::try_from(self.gary).ok().and_then(|g| self.g.get_mut(g)) {
                pro.skills[k] = self.pro_skill[k];
            }
            if !taught.contains(&k) {
                taught.push(k);
            }
        }
        if taught.is_empty() {
            return;
        }
        let text: String = taught
            .iter()
            .map(|&k| trf("STR_MSG_ACADEMY_LESSON", &[("SKILL", &crate::pro::exe_skill(k)), ("LEVEL", &self.pro_skill[k])]))
            .collect();
        self.message_by(trf("STR_MSG_ACADEMY_YEAR", &[("LESSONS", &text)]), speaker(K_ACADEMY), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::golfer::{Event, Member};
    use crate::land::Object;

    /// A club and a course with the two standing (at `level`, 1 or 2), joined to the clubhouse.
    fn course(level: i32) -> Course {
        let mut c = Course::default();
        for (kind, a) in [(15, 5), (K_ACADEMY, 20), (K_MINI_GOLF, 30)] {
            c.objects.push(Object { kind, a, b: 20, dir: 0, flags: 0x40, sub: level - 1, val: 0 });
        }
        (c.more_level, c.more_oper) = ([level; 2], [level; 2]);
        c.door = (5, 20);
        c
    }

    fn club() -> Club {
        let mut cl = Club { next_hole: 15, ..Default::default() };
        cl.members = vec![Member::default(); 80];
        cl
    }

    #[test]
    fn the_names_and_ids_agree() {
        for (kind, id) in [(K_ACADEMY, "golf-academy"), (K_MINI_GOLF, "mini-golf")] {
            assert_eq!(crate::data::object_kind(id), Some(kind));
            assert_eq!(crate::data::object_id(kind as usize), id);
            assert!(needs_path(kind) && crate::land::kind_has_levels(kind));
            assert_eq!(speaker_kind(speaker(kind)), Some(kind));
            for level in 0..2 {
                assert_eq!(crate::objects::building_layers(kind, level, 0).len(), 3);
            }
        }
        // (a message's icons, such as the trophy's -20, are no buildings)
        assert_eq!([speaker_kind(-20), speaker_kind(-21), speaker_kind(-1), speaker_kind(3)], [None; 4]);
        assert_eq!(speaker_kind(-14), Some(14));
        assert_eq!(crate::land::BUILDINGS.len(), KINDS);
    }

    #[test]
    fn they_open_after_the_airstrip_and_only_where_offered() {
        // the original's properties never have them
        assert!((0..16).all(|w| !offered(Some(w))) && !offered(None));
        let mut cl = club();
        cl.unlocked = 15;
        assert_eq!(cl.unlock_facility(13), None);
        assert!(!open(K_MINI_GOLF, 15, 12) && open(K_MINI_GOLF, 16, 12) && open(K_MINI_GOLF, 15, 13));
        assert!(!open(K_ACADEMY, 16, 13) && open(K_ACADEMY, 17, 13) && open(K_ACADEMY, 15, 18));
    }

    #[test]
    fn a_course_without_them_is_saved_as_before() {
        let text = serde_json::to_string(&Course::default()).unwrap();
        assert!(!text.contains("more_"));
        assert!(!serde_json::to_string(&crate::golfer::Golfer::default()).unwrap().contains("visits"));
        let c = course(2);
        let back: Course = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!((back.level_of(K_ACADEMY), back.oper_of(K_MINI_GOLF), back.level_of(15)), (2, 2, 0));
    }

    #[test]
    fn the_academy_teaches_the_weakest_skill_each_year() {
        for level in 1..=2 {
            let (c, mut cl) = (course(level), club());
            cl.pro_skill[..4].copy_from_slice(&[5, 0, 2, 7]);
            cl.academy_year(&c);
            assert_eq!(cl.pro_skill[..4], [5, 0, 2 + level as u8, 7], "a skill the pro does not have is not taught");
            assert!(cl.out.iter().any(|e| matches!(e, Event::Message { speaker: s, .. } if *s == speaker(K_ACADEMY))));
            assert_eq!(cl.skill_gain(&c), 1 + level);
            assert_eq!(cl.skill_kept(&c), level == 2);
            // at the most the course's rank allows, there is nothing to teach
            cl.pro_skill = [cl.skill_cap() as u8; 16];
            cl.out.clear();
            cl.academy_year(&c);
            assert!(cl.out.is_empty());
        }
        let mut cl = club();
        cl.pro_skill = [2; 16];
        cl.academy_year(&Course::default());
        assert_eq!(cl.pro_skill, [2; 16]);
        assert_eq!(cl.skill_gain(&Course::default()), 1);
    }

    #[test]
    fn mini_golf_calms_an_angry_golfer() {
        let calmed = |level: i32| {
            let c = course(level);
            (0..200)
                .filter(|&seed| {
                    let (mut c, mut cl) = (c.clone(), club());
                    let g = &mut cl.g[4];
                    (g.hole, g.roster, g.mood, g.x, g.y, g.flags) = (19, 7, -1, 28 << 10, 20 << 10, flag::LEAVING);
                    cl.members[7].gone = 0xff;
                    let (b, at) = cl.mini_golf_way(&c, 4).expect("it is near");
                    assert_eq!(c.objects[b as usize].kind, K_MINI_GOLF);
                    assert!((30 << 10..34 << 10).contains(&at.0) && (20 << 10..24 << 10).contains(&at.1));
                    cl.at_facility(&mut c, &mut ExeRng::from_clock(seed), 4, K_MINI_GOLF);
                    assert!(cl.mini_golf_way(&c, 4).is_none(), "one game is enough");
                    let stays = cl.g[4].flags & flag::LEAVING == 0;
                    assert_eq!(cl.members[7].gone == 0, stays);
                    assert!(!stays || cl.g[4].mood > 0);
                    stays
                })
                .count()
        };
        assert!((70..130).contains(&calmed(1)), "about half");
        assert_eq!(calmed(2), 200);
    }

    #[test]
    fn wild_hitters_go_to_the_academy_once() {
        let (mut c, mut cl) = (course(1), club());
        let g = &mut cl.g[4];
        (g.hole, g.x, g.y, g.class) = (3, 18 << 10, 20 << 10, 5);
        assert!(cl.academy_way(&c, 4).is_some());
        cl.g[4].class = 7;
        assert!(cl.academy_way(&c, 4).is_none(), "an accurate golfer has the pro shop");
        cl.g[4].class = 5;
        cl.at_facility(&mut c, &mut ExeRng::from_clock(1), 4, K_ACADEMY);
        assert!(cl.academy_way(&c, 4).is_none());
        // no use without a path
        c.more_oper = [0; 2];
        c.objects.iter_mut().for_each(|o| o.flags = 0);
        cl.g[4].visits = 0;
        assert!(cl.academy_way(&c, 4).is_none());
    }
}
