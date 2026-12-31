//! The World Tour (docs/MODDING.md, "World packs"): the player's pro goes from world to world and plays each one's star pro
//! (worldfolk.rs) at match play on the star's own course. Whoever beats them all wins the World Tour Trophy.
//!
//! It is Play a Championship's sister: a saved pro, a finished course, nothing earned for a club (championship.rs), and
//! the match is the original's match against a famous golfer (pro.rs), with its stake. A world is on the tour when its pack
//! has a star, a course to play (`world/course.sgs`) and `world/tour.toml`: its place on the route and what the star says at
//! home. The stars grow stronger along the way by the original's own ladder: the famous golfer of match L brings
//! 20 + 5L points of skill (`Club::pro_challenge_check`), and a star's own skills are brought to that sum. There the
//! player's pro grows too between matches, here a saved pro stays as they are, so that is the climb on Impossible; on the
//! easier difficulties it is 2, 3 and 4 points a match (as the original multiplies its other marks, by 2, 3, 4 and 5).
//!
//! This module has the file, the match and its result; the game's side (the page, the tours kept) is simgolf's tour_ui.rs.
use crate::championship::{ProFile, CHAMPIONSHIP};
use crate::course::Course;
use crate::golfer::{face, Club, SLOTS};
use crate::land::ExeRng;
use crate::lang::trf;
use crate::worldfolk::{Rival, ROSTER_RIVAL, SPEAKER_RIVAL};
use serde::{Deserialize, Serialize};

/// Where a world pack keeps its stop and its course.
pub const FILE: &str = "world/tour.toml";
pub const COURSE: &str = "world/course.sgs";
/// The sum of a famous golfer's skills in the original's first match; each further match adds the difficulty + 2.
const FIRST_SUM: i32 = 20;
/// A tour's match is a stop of at most this many.
const STOPS: i32 = 16;

/// world/tour.toml.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// Its place on the route, 1 the first.
    pub stop: i32,
    /// What the star says when the player's pro comes, when they come again after a defeat, and after winning and losing.
    /// PLAYER is the pro's name.
    pub welcome: String,
    pub again: String,
    pub wins: String,
    pub loses: String,
}

impl Stop {
    pub fn parse(text: &str) -> Result<Stop, String> {
        let s: Stop = toml::from_str(text).map_err(|e| format!("{FILE}: {}", crate::data::toml_error(text, &e)))?;
        if !(1..=STOPS).contains(&s.stop) {
            return Err(format!("{FILE}: stop = {}: must be 1 to {STOPS}", s.stop));
        }
        for (k, v) in [("welcome", &s.welcome), ("again", &s.again), ("wins", &s.wins), ("loses", &s.loses)] {
            if v.trim().is_empty() {
                return Err(format!("{FILE}: {k} is empty"));
            }
        }
        Ok(s)
    }
}

/// How a match ended for the player's pro.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Won,
    Lost,
    Tied,
}

/// The match in play, kept in the club (and so in a game saved during it).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    /// The property's id.
    pub world: String,
    /// The stakes won less those lost, in units.
    pub money: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// The player called it off (key N).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// A star's skills for match `n` (from 0) on difficulty `d`: in the proportions of their own, brought to the match's sum.
pub fn skills_at(own: &[u8; 12], n: i32, d: i32) -> [u8; 12] {
    let want = (FIRST_SUM + (d.clamp(0, 3) + 2) * n.max(0)).min(100);
    let mut out = [0u8; 12];
    for _ in 0..want {
        // the next point goes to the skill furthest behind its share; a skill the star lacks comes last
        let k = (0..10).filter(|&k| out[k] < 10).max_by_key(|&k| {
            let share = own[k] as i32 * 1000 / (out[k] as i32 + 1);
            (share, std::cmp::Reverse(k))
        });
        match k {
            Some(k) => out[k] += 1,
            None => break,
        }
    }
    out
}

impl Club {
    /// Starts the match of stop `n` (from 0) on the loaded course of property `world`: the chosen pro replaces the
    /// player's, the course is empty but for the two, and they set out from the clubhouse. False when it can't be played.
    #[allow(clippy::too_many_arguments)]
    pub fn start_tour_match(&mut self, c: &Course, rng: &mut ExeRng, pro: &ProFile, world: &str, n: i32, words: &str) -> bool {
        let held = self.world_records();
        let plain = self.roster.clone();
        self.settle(Some(world), &held, || plain);
        self.settle_tables();
        // the regulars stay at home today: nobody else is on the course
        let Some(Rival { row, pro: star, .. }) = self.rival.clone() else { return false };
        if self.par(1) == 0 || row < 0 {
            return false;
        }
        if let Some(p) = self.roster.first_mut() {
            *p = pro.person.clone();
        }
        self.pro_skill = pro.skills;
        self.game = CHAMPIONSHIP | crate::pro::CHALLENGE;
        self.purse = 0;
        self.award_pending = -1;
        self.practice_hole = 0;
        for g in self.g.iter_mut().take(SLOTS) {
            *g = Default::default();
        }
        self.gary = -1;
        self.shot_recs.clear();
        self.wager_level = n + 1;
        self.challenge_pro = row;
        // the star's skills for this match, in the table of this session only
        let own = std::mem::replace(&mut self.pros[row as usize].skills, skills_at(&star.skills, n, self.difficulty));
        let (da, db) = c.door;
        let pos = (da * crate::geom::UNIT + 0x600, db * crate::geom::UNIT + 0x600);
        self.start_pro_round(c, rng, pos, self.holes[1].tee_facing);
        self.pros[row as usize].skills = own;
        if self.gary < 0 {
            return false;
        }
        self.tour = Some(Match { world: world.to_string(), money: 0, outcome: None, off: false });
        self.tour_says(words, face::NEUTRAL);
        true
    }

    fn tour_says(&mut self, words: &str, look: u8) {
        let me = self.roster.first().map(|p| p.name.clone()).unwrap_or_default();
        let star = self.roster.get(ROSTER_RIVAL).map(|p| p.name.clone()).unwrap_or_default();
        self.message_as(trf("STR_RIVAL_SAYS", &[("RIVAL", &star), ("WORDS", &words.replace("PLAYER", &me))]), SPEAKER_RIVAL, 1, Some(look));
    }

    /// The end of a tour's match (`Club::rival_match_over`). The page brings the star's words.
    pub(crate) fn tour_match_over(&mut self, won: Option<bool>) -> bool {
        let Some(t) = &mut self.tour else { return false };
        t.outcome = Some(match won {
            Some(true) => Outcome::Won,
            Some(false) => Outcome::Lost,
            None => Outcome::Tied,
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stars_skills_climb_the_originals_ladder() {
        let own = [4, 5, 5, 5, 5, 3, 4, 5, 4, 4, 0, 0];
        let sum = |s: &[u8; 12]| s.iter().map(|&v| v as i32).sum::<i32>();
        for (n, d) in (0..14).flat_map(|n| (0..4).map(move |d| (n, d))) {
            let s = skills_at(&own, n, d);
            assert_eq!(sum(&s), 20 + (d + 2) * n);
            assert!(s.iter().all(|&v| v <= 10) && s[5] <= s[1], "{s:?}");
        }
        assert_eq!(skills_at(&[0; 12], 40, 3).iter().map(|&v| v as i32).sum::<i32>(), 100);
    }

    /// The worlds kept beside the code, where this checkout has them: every one is a stop and says all four things, and the route has no gap, with the
    /// first download alone or with both.
    #[test]
    fn the_shipped_worlds_make_one_route() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Ok(packs) = std::fs::read_to_string(root.join("tools/expansion/packs.toml")) else { return };
        let packs: toml::Table = packs.parse().unwrap();
        let mut stops: Vec<i32> = Vec::new();
        for pack in packs["pack"].as_array().unwrap() {
            for w in pack["worlds"].as_array().unwrap() {
                let file = root.join("worlds").join(w.as_str().unwrap()).join(FILE);
                let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file:?}: {e}"));
                stops.push(Stop::parse(&text).unwrap().stop);
            }
            stops.sort();
            assert_eq!(stops, (1..=stops.len() as i32).collect::<Vec<_>>());
        }
    }

    #[test]
    fn mistakes_are_told() {
        let ok = "stop = 3\nwelcome = \"a\"\nagain = \"b\"\nwins = \"c\"\nloses = \"d\"\n";
        assert_eq!(Stop::parse(ok).unwrap().stop, 3);
        assert!(Stop::parse(&ok.replace("= 3", "= 0")).unwrap_err().contains("1 to 16"));
        assert!(Stop::parse(&ok.replace("\"b\"", "\"\"")).unwrap_err().contains("again is empty"));
        assert!(Stop::parse(&ok.replace("wins", "win")).is_err());
    }
}
