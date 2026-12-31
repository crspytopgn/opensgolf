//! World challenges (docs/MODDING.md, "World packs"): the goal a world pack sets for its own property, with a gold, silver
//! or bronze medal for the year it is reached in.
//!
//! The pack's `world/challenge.toml` has a `[challenge]` table (its name, what it asks and what is said at the start and at
//! the end, and the years for gold and silver) and a `[needs]` table: everything the course must have at the same moment.
//! Bronze has no deadline, so a challenge is never lost. This module reads the file and checks the needs; the game's side
//! (counting, the page, the medals kept) is simgolf's medals.rs.
use crate::lang::{tr, trf};
use serde::{Deserialize, Serialize};

/// Where a world pack keeps it.
pub const FILE: &str = "world/challenge.toml";
/// Its medals' picture (a PNG or a WebP): gold, silver and bronze side by side, and the same small in the row below
/// (docs/MODDING.md).
pub const ART: &str = "world/medals";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub const ALL: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];

    /// What it is worth against another, won on difficulty `d`: the original's Top 10 multiplies a score by d + 1.
    pub fn score(self, d: i32) -> i32 {
        (3 - self.column() as i32) * (d.clamp(0, 3) + 1)
    }

    /// The medal's column in the picture.
    pub fn column(self) -> usize {
        2 - self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Medal::Gold => tr("STR_MEDAL_GOLD"),
            Medal::Silver => tr("STR_MEDAL_SILVER"),
            Medal::Bronze => tr("STR_MEDAL_BRONZE"),
        }
    }
}

/// The `[challenge]` table.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeDef {
    pub name: String,
    /// What it asks, in one line (the world map shows it).
    pub goal: String,
    /// Read before the first hole is built.
    pub brief: String,
    /// Read when the medal is won.
    pub win: String,
    /// The last year on the property, counting from 1, that earns gold, and silver. Any later year earns bronze.
    pub gold: i32,
    pub silver: i32,
}

/// The `[needs]` table: at least this much of each one given.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Needs {
    /// Open holes, their par and their length in yards together.
    pub holes: Option<i64>,
    pub par: Option<i64>,
    pub yards: Option<i64>,
    /// The length of the longest hole.
    pub longest: Option<i64>,
    /// Open par 5 holes golfers rate a fun factor of 20% or more, after 20 rounds.
    pub good_par5s: Option<i64>,
    /// The same at 40% and 60% (Hole Stats' "very good" and "outstanding"), and par 5s as such.
    pub very_good_par5s: Option<i64>,
    pub outstanding_par5s: Option<i64>,
    pub par5s: Option<i64>,
    /// Holes that finish well below their tee, and holes with water, wetlands or rocks between tee and green.
    pub downhill: Option<i64>,
    pub carries: Option<i64>,
    /// Holes the SGA has named a Top 100 hole.
    pub top_holes: Option<i64>,
    /// The status bar's fun and skill ratings.
    pub fun: Option<i64>,
    pub skill: Option<f64>,
    pub members: Option<i64>,
    /// Money made since the club came here.
    pub profit: Option<i64>,
    pub flowers: Option<i64>,
    /// Garden trees (the building panel's).
    pub trees: Option<i64>,
    /// Different landmarks standing, the ones the property began with too.
    pub landmarks: Option<i64>,
    /// Home sites, and those of them celebrities have bought.
    pub homes: Option<i64>,
    pub celebrities: Option<i64>,
    /// SGA tournaments held here, and won here by the player's pro.
    pub held: Option<i64>,
    pub won: Option<i64>,
    /// Buildings that must stand (`data::FREE_BUILDINGS`).
    pub buildings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    #[serde(rename = "challenge")]
    pub def: ChallengeDef,
    /// Moderate's, and every difficulty's without a part of its own.
    pub needs: Needs,
    #[serde(default)]
    pub easy: Option<Level>,
    #[serde(default)]
    pub difficult: Option<Level>,
    #[serde(default)]
    pub impossible: Option<Level>,
}

/// What another difficulty than Moderate asks instead, as the original's own marks rise with the difficulty (the
/// commissioner's rating is x 2, 3, 4, 5 and the skill rating from Difficult up; three accomplishments change there).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub goal: String,
    #[serde(default)]
    pub brief: Option<String>,
    pub needs: Needs,
}

/// What the needs are checked against.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub holes: i64,
    pub par: i64,
    pub yards: i64,
    pub longest: i64,
    pub par5s: i64,
    pub good_par5s: i64,
    pub very_good_par5s: i64,
    pub outstanding_par5s: i64,
    pub downhill: i64,
    pub carries: i64,
    pub top_holes: i64,
    pub fun: i64,
    /// Hundredths.
    pub skill: i64,
    pub members: i64,
    pub profit: i64,
    pub flowers: i64,
    pub trees: i64,
    pub landmarks: i64,
    pub homes: i64,
    pub celebrities: i64,
    pub held: i64,
    pub won: i64,
    /// Kinds of the buildings that stand.
    pub buildings: Vec<i32>,
}

/// One need as the page shows it: its words, how far it is and whether it is met.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub met: bool,
}

impl Challenge {
    pub fn parse(text: &str) -> Result<Challenge, String> {
        let c: Challenge = toml::from_str(text).map_err(|e| format!("{FILE}: {}", crate::data::toml_error(text, &e)))?;
        for (d, part) in ["easy: ", "", "difficult: ", "impossible: "].iter().enumerate() {
            c.at(d as i32).check().map_err(|e| format!("{FILE}: {part}{e}"))?;
        }
        Ok(c)
    }

    /// The challenge as difficulty `d` (0 Easy to 3 Impossible) asks it.
    pub fn at(&self, d: i32) -> Challenge {
        let mut c = Challenge { easy: None, difficult: None, impossible: None, ..self.clone() };
        let level = match d {
            0 => &self.easy,
            2 => &self.difficult,
            3 => &self.impossible,
            _ => &None,
        };
        if let Some(l) = level {
            c.def.goal = l.goal.clone();
            c.needs = l.needs.clone();
            if let Some(b) = &l.brief {
                c.def.brief = b.clone();
            }
        }
        c
    }

    fn check(&self) -> Result<(), String> {
        let d = &self.def;
        for (k, v) in [("name", &d.name), ("goal", &d.goal), ("brief", &d.brief), ("win", &d.win)] {
            if v.trim().is_empty() {
                return Err(format!("{k} is empty"));
            }
        }
        if !(1 <= d.gold && d.gold < d.silver && d.silver <= 100) {
            return Err(format!("gold = {}, silver = {}: years on the property, gold's the earlier", d.gold, d.silver));
        }
        if self.needs == Needs::default() {
            return Err("[needs] asks for nothing".into());
        }
        if let Some(b) = self.needs.buildings.iter().find(|b| building(b).is_none()) {
            return Err(format!("[needs]: no building \"{b}\"; there are {}", crate::data::FREE_BUILDINGS.map(|f| f.0).join(", ")));
        }
        if self.needs.holes.is_some_and(|h| !(1..=18).contains(&h)) {
            return Err("[needs]: holes: 1 to 18".into());
        }
        Ok(())
    }

    /// The needs and how they stand, in the page's order.
    pub fn rows(&self, f: &Facts) -> Vec<Row> {
        let n = &self.needs;
        let group = |v: i64| crate::economy::money_digits(v);
        let mut out = Vec::new();
        for (want, have, key) in [
            (n.holes, f.holes, "STR_MEDAL_NEED_HOLES"),
            (n.par, f.par, "STR_MEDAL_NEED_PAR"),
            (n.yards, f.yards, "STR_MEDAL_NEED_YARDS"),
            (n.longest, f.longest, "STR_MEDAL_NEED_LONGEST"),
            (n.par5s, f.par5s, "STR_MEDAL_NEED_ANY_PAR5S"),
            (n.good_par5s, f.good_par5s, "STR_MEDAL_NEED_PAR5S"),
            (n.very_good_par5s, f.very_good_par5s, "STR_MEDAL_NEED_VERY_GOOD_PAR5S"),
            (n.outstanding_par5s, f.outstanding_par5s, "STR_MEDAL_NEED_OUTSTANDING_PAR5S"),
            (n.downhill, f.downhill, "STR_MEDAL_NEED_DOWNHILL"),
            (n.carries, f.carries, "STR_MEDAL_NEED_CARRIES"),
            (n.top_holes, f.top_holes, "STR_MEDAL_NEED_TOP_HOLES"),
            (n.fun, f.fun, "STR_MEDAL_NEED_FUN"),
            (n.members, f.members, "STR_MEDAL_NEED_MEMBERS"),
            (n.flowers, f.flowers, "STR_MEDAL_NEED_FLOWERS"),
            (n.trees, f.trees, "STR_MEDAL_NEED_TREES"),
            (n.landmarks, f.landmarks, "STR_MEDAL_NEED_LANDMARKS"),
            (n.homes, f.homes, "STR_MEDAL_NEED_HOMES"),
            (n.celebrities, f.celebrities, "STR_MEDAL_NEED_CELEBRITIES"),
            (n.held, f.held, "STR_MEDAL_NEED_HELD"),
            (n.won, f.won, "STR_MEDAL_NEED_WON"),
        ] {
            if let Some(want) = want {
                let value = trf("STR_MEDAL_OF", &[("HAVE", &group(have)), ("WANT", &group(want))]);
                out.push(Row { label: tr(key).into(), value, met: have >= want });
            }
        }
        if let Some(want) = n.skill {
            let have = format!("{}.{:02}", f.skill / 100, f.skill % 100);
            let value = trf("STR_MEDAL_OF", &[("HAVE", &have), ("WANT", &format!("{want:.2}"))]);
            out.push(Row { label: tr("STR_MEDAL_NEED_SKILL").into(), value, met: f.skill >= (want * 100.0).round() as i64 });
        }
        if let Some(want) = n.profit {
            let value = trf("STR_MEDAL_MONEY_OF", &[("HAVE", &group(f.profit.max(0))), ("WANT", &group(want))]);
            out.push(Row { label: tr("STR_MEDAL_NEED_PROFIT").into(), value, met: f.profit >= want });
        }
        for kind in n.buildings.iter().filter_map(|b| building(b)) {
            let met = f.buildings.contains(&kind);
            let value = tr(if met { "STR_MEDAL_BUILT" } else { "STR_MEDAL_NOT_BUILT" }).into();
            out.push(Row { label: crate::land::building_name(kind).trim().to_string(), value, met });
        }
        out
    }

    pub fn met(&self, f: &Facts) -> bool {
        self.rows(f).iter().all(|r| r.met)
    }

    /// The medal the `year`th year on the property earns (1 the first).
    pub fn medal_in(&self, year: i32) -> Medal {
        if year <= self.def.gold {
            Medal::Gold
        } else if year <= self.def.silver {
            Medal::Silver
        } else {
            Medal::Bronze
        }
    }
}

fn building(id: &str) -> Option<i32> {
    crate::data::object_kind(id).filter(|&k| crate::facilities::needs_path(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
[challenge]
name = "The Midnight Open"
goal = "Win a tournament on nine holes."
brief = "The sun never sets."
win = "What a night!"
gold = 4
silver = 7

[needs]
holes = 9
won = 1
skill = 6.5
buildings = ["marina"]
"#;

    #[test]
    fn reads_a_challenge_and_says_what_is_wrong_with_one() {
        let c = Challenge::parse(EXAMPLE).unwrap();
        assert_eq!((c.def.gold, c.needs.holes, c.needs.members), (4, Some(9), None));
        let bad = |from: &str, to: &str| Challenge::parse(&EXAMPLE.replace(from, to)).unwrap_err();
        assert!(bad("marina", "castle").contains("castle"));
        assert!(bad("silver = 7", "silver = 4").contains("silver"));
        assert!(bad("won = 1", "wins = 1").contains("wins"));
        assert!(bad("holes = 9", "holes = 19").contains("holes"));
        assert!(bad("What a night!", " ").contains("win"));
        assert!(Challenge::parse(&EXAMPLE[..EXAMPLE.find("\nholes").unwrap()]).unwrap_err().contains("nothing"));
    }

    #[test]
    fn a_difficulty_may_ask_for_more() {
        let hard = "\n[impossible]\ngoal = \"Win on all eighteen.\"\nneeds = { holes = 18, won = 1 }\n";
        let c = Challenge::parse(&format!("{EXAMPLE}{hard}")).unwrap();
        assert_eq!([0, 1, 2, 3].map(|d| c.at(d).needs.holes), [Some(9), Some(9), Some(9), Some(18)]);
        assert_eq!((c.at(3).def.goal.as_str(), c.at(3).needs.skill), ("Win on all eighteen.", None));
        assert_eq!(c.at(3).def.brief, c.def.brief);
        let e = Challenge::parse(&format!("{EXAMPLE}{}", hard.replace("18", "19"))).unwrap_err();
        assert!(e.contains("impossible"), "{e}");
    }

    #[test]
    fn every_need_must_hold_at_once() {
        let c = Challenge::parse(EXAMPLE).unwrap();
        let mut f = Facts { holes: 9, won: 1, skill: 650, buildings: vec![12], ..Default::default() };
        assert!(c.met(&f));
        assert_eq!(c.rows(&f).len(), 4);
        f.skill = 649;
        assert!(!c.met(&f));
        f = Facts { skill: 900, buildings: vec![], ..f };
        assert!(!c.met(&f), "the marina is gone");
    }

    #[test]
    fn the_year_decides_the_medal() {
        let c = Challenge::parse(EXAMPLE).unwrap();
        assert_eq!([1, 4, 5, 7, 8, 90].map(|y| c.medal_in(y)), {
            use Medal::*;
            [Gold, Gold, Silver, Silver, Bronze, Bronze]
        });
        assert_eq!(Medal::ALL.map(Medal::column), [0, 1, 2]);
        assert!(Medal::Gold > Medal::Silver && Medal::Silver > Medal::Bronze);
    }

    /// The packs in `worlds/`, where this checkout has them: each has a challenge that reads, and its medals.
    #[test]
    fn every_world_in_the_repository_has_a_challenge() {
        let Ok(worlds) = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../worlds")) else { return };
        for w in worlds.flatten().map(|e| e.path()).filter(|p| p.join("pack.toml").exists()) {
            let text = std::fs::read_to_string(w.join(FILE)).unwrap_or_else(|e| panic!("{}: {e}", w.display()));
            let c = Challenge::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", w.display()));
            assert!(c.easy.is_some() && c.difficult.is_some() && c.impossible.is_some(), "{}: a part each", w.display());
            assert!(["png", "webp"].iter().any(|e| w.join(ART).with_extension(e).exists()), "{} has no medals", w.display());
        }
    }
}
