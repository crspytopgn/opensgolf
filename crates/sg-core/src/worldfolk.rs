//! The people of a world pack (docs/MODDING.md, "World packs"): regulars who live on its property and the property's star pro.
//!
//! `world/golfers.toml` of the pack lists them. A new game on that property takes them in as the original's theme packs bring
//! their characters (*.chr): each regular takes the record of one of the ordinary people, with a face, a biography, sayings
//! and, where the pack has one, a story of their own. The star, the rival, waits in a spare record. Once the course has nine
//! holes and the club is in its second year they challenge the player's pro to a match, by the original's own rules for a
//! famous golfer's match (pro.rs), and come back for another until long after they are beaten; at tournaments they play
//! beside the pro.
//!
//! The people are kept in the club itself, so a saved game needs no pack to open. A club on any other property has none, and
//! then nothing here runs, nothing is drawn from the game's generator and nothing is saved.

use crate::golfer::{face, Club};
use crate::land::ExeRng;
use crate::lang::trf;
use crate::roster::{Person, SAYINGS};
use crate::vips::Pro;
use serde::{Deserialize, Serialize};

/// The spare roster record the rival waits in (the exe's record 82, "Dummy"; the More visitors extra uses 80 and 81).
pub const ROSTER_RIVAL: usize = 82;
/// The ticker's speaker code for the rival away from the course (`Event::Message`).
pub const SPEAKER_RIVAL: i32 = -30;
/// The records regulars take: men from 56 down, women from 72 down (never two with one stock head, `Club::create`).
const MEN: [usize; 6] = [56, 55, 54, 53, 52, 51];
const WOMEN: [usize; 6] = [72, 71, 70, 69, 68, 67];
/// Holes open before the rival comes, the first tick of the second year's challenges (as pro.rs), and the ticks between
/// two of the rival's challenges (a month is 1024): sooner while unbeaten.
const RIVAL_HOLES: i32 = 9;
const RIVAL_FROM: u32 = 0x2000;
const RIVAL_REST: u32 = 5 * 1024;
const RIVAL_REST_BEATEN: u32 = 14 * 1024;
/// The skill points the player's pro takes from the first win over the rival (an accomplishment's).
const RIVAL_POINTS: i32 = 3;
/// The famous golfer table holds 100 rows (vips.rs).
const PRO_ROWS: usize = 100;

/// Names of the twenty dialogue rows in golfers.toml, in the order of `roster::SAYING_CODES`.
pub const SAYING_NAMES: [&str; 20] = [
    "signature",
    "good",
    "easy",
    "hard",
    "very-hard",
    "bad",
    "worse",
    "close-call",
    "tree",
    "water",
    "scenic",
    "ugly",
    "animal",
    "wait",
    "thirsty",
    "drink",
    "hungry",
    "food",
    "tired",
    "bench",
];

/// One person of golfers.toml.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonDef {
    /// Also the name of the picture, world/heads/<id>.png or .webp: 140 x 420 (or up to four times that), three faces
    /// (happy, neutral, upset).
    pub id: String,
    pub name: String,
    pub job: String,
    #[serde(default)]
    pub female: bool,
    #[serde(default = "d_age")]
    pub age: u8,
    #[serde(default)]
    pub married: bool,
    /// The record's trait bits (what stories and the pair's compatibility go by).
    #[serde(default)]
    pub traits: u8,
    /// Skill class bits: 1 Length, 2 Accuracy, 4 Imagination.
    #[serde(default = "d_class")]
    pub class: u8,
    /// Body 0..3 of the gender's four; the outfit's colours, as visitors.toml has them.
    #[serde(default)]
    pub body: u8,
    #[serde(default)]
    pub skin: u8,
    #[serde(default)]
    pub hair: u8,
    #[serde(default)]
    pub shirt: u8,
    #[serde(default)]
    pub pants: u8,
    #[serde(default)]
    pub hat: u8,
    /// The stock head shown when the picture can't be read.
    #[serde(default)]
    pub head: u8,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub sayings: std::collections::BTreeMap<String, String>,
}

fn d_age() -> u8 {
    30
}
fn d_class() -> u8 {
    7
}

/// The star pro of golfers.toml: a person, ten special skills (tens of percent) and what they say.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RivalDef {
    #[serde(flatten)]
    pub person: PersonDef,
    pub skills: Vec<u8>,
    /// The first challenge; the next ones while unbeaten; the ones after a defeat; the words after winning and losing.
    pub challenge: String,
    pub again: String,
    pub rematch: String,
    pub wins: String,
    pub loses: String,
}

/// world/golfers.toml.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folk {
    #[serde(default)]
    pub golfer: Vec<PersonDef>,
    pub rival: Option<RivalDef>,
}

/// The star pro as the club keeps them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rival {
    /// The row of the famous golfer table they are laid in each session.
    pub row: i32,
    pub pro: Pro,
    pub challenge: String,
    pub again: String,
    pub rematch: String,
    pub wins: String,
    pub loses: String,
    /// Matches played against the player's pro and matches they lost to him, and the tick of the last challenge.
    pub played: i32,
    pub beaten: i32,
    pub last: u32,
}

impl PersonDef {
    fn check(&self) -> Result<(), String> {
        let who = &self.id;
        if self.id.is_empty() || !self.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err(format!("golfers.toml: bad id \"{who}\" (lower case letters, digits and dashes)"));
        }
        // the record's own sizes (roster.rs): 15 letters each, 50 a saying, 500 the biography
        for (what, text, most) in [("name", &self.name, 15), ("job", &self.job, 15), ("bio", &self.bio, 499)] {
            if text.chars().count() > most || (text.is_empty() && what != "bio") {
                return Err(format!("golfers.toml: {who}: {what} must have 1 to {most} letters"));
            }
        }
        for (what, v, hi) in [
            ("body", self.body, 3),
            ("skin", self.skin, 3),
            ("hair", self.hair, 5),
            ("shirt", self.shirt, 9),
            ("pants", self.pants, 9),
            ("hat", self.hat, 9),
            ("head", self.head, 18),
            ("traits", self.traits, 31),
        ] {
            if v > hi {
                return Err(format!("golfers.toml: {who}: {what} = {v}: must be 0..{hi}"));
            }
        }
        if !(1..=7).contains(&self.class) {
            return Err(format!("golfers.toml: {who}: class = {}: must be 1..7", self.class));
        }
        for (k, s) in &self.sayings {
            if !SAYING_NAMES.contains(&k.as_str()) {
                return Err(format!("golfers.toml: {who}: no saying is called \"{k}\""));
            }
            if s.chars().count() > 60 {
                return Err(format!("golfers.toml: {who}: the saying {k} has more than 60 letters"));
            }
        }
        Ok(())
    }

    /// The roster record: body, colours and skill class fixed, as a customised golfer's.
    fn person(&self, world: &str) -> Person {
        let mut sayings = vec![String::new(); SAYINGS];
        for (k, s) in &self.sayings {
            if let Some(row) = SAYING_NAMES.iter().position(|n| n == k) {
                sayings[row] = s.clone();
            }
        }
        Person {
            job: self.job.clone(),
            name: self.name.clone(),
            traits: self.traits,
            b21: if self.female { 0x80 } else { 0 } | if self.married { 0x10 } else { 0x08 } | crate::visitors::age_bits(self.age),
            b23: (self.body & 3) << 4 | self.hat,
            fixed: self.class as i32,
            shirt: self.shirt,
            pants: self.pants,
            alt_skin: self.skin,
            skin: self.skin,
            hair: self.hair,
            head: Some(self.head),
            portrait: Some(format!("{PORTRAIT}{world}/{}", self.id)),
            sayings,
            bio: self.bio.clone(),
        }
    }
}

/// What a portrait from a world pack starts with (`Person::portrait`): "world:<property id>/<person id>".
const PORTRAIT: &str = "world:";

/// The portrait name (`Person::portrait`) of person `id` of property `world`.
pub fn portrait_name(world: &str, id: &str) -> String {
    format!("{PORTRAIT}{world}/{id}")
}

/// Whether `portrait` names a world pack's picture (and not a character file).
pub fn is_world_portrait(portrait: &str) -> bool {
    portrait.starts_with(PORTRAIT)
}

/// A world pack's portrait: 140 x 420 or two to four times that, the key colour clear. None without the pack.
pub fn portrait(portrait: &str) -> Option<crate::assets::Rgba> {
    let (world, id) = portrait.strip_prefix(PORTRAIT)?.split_once('/')?;
    let file = ["png", "webp"].iter().find_map(|e| crate::vfs::world_file(world, &format!("world/heads/{id}.{e}")))?;
    let mut img = crate::png::decode_image(&file)?;
    if img.h != img.w * 3 || !(1..=4).any(|n| img.w == 140 * n) {
        eprintln!("{world}: world/heads/{id}: {} x {}, must be 140 x 420 or 2 to 4 times that", img.w, img.h);
        return None;
    }
    for p in img.px.chunks_exact_mut(4) {
        if p[0] == 255 && p[1] == 0 && p[2] == 255 {
            p[3] = 0;
        }
    }
    Some(img)
}

/// Reads golfers.toml.
pub fn parse(text: &str) -> Result<Folk, String> {
    let f: Folk = toml::from_str(text).map_err(|e| format!("golfers.toml: {e}"))?;
    for p in f.golfer.iter().chain(f.rival.as_ref().map(|r| &r.person)) {
        p.check()?;
    }
    for female in [false, true] {
        if f.golfer.iter().filter(|p| p.female == female).count() > MEN.len() {
            return Err(format!("golfers.toml: at most {} men and {} women", MEN.len(), WOMEN.len()));
        }
    }
    if f.rival.as_ref().is_some_and(|r| r.skills.len() != 10 || r.skills.iter().any(|&s| s > 10)) {
        return Err("golfers.toml: rival: skills must be ten values, each 0..10".into());
    }
    Ok(f)
}

/// The people of the world pack of property `id`, if it has any.
pub fn folk(id: &str) -> Option<Folk> {
    let d = crate::vfs::world_file(id, "world/golfers.toml")?;
    match parse(&String::from_utf8_lossy(&d)) {
        Ok(f) => Some(f),
        Err(e) => {
            eprintln!("{id}: {e}");
            None
        }
    }
}

/// The pack's own story for regular `person`, if any: world/stories/<person id>.txt, written as the game's own stories.
fn story(world: &str, person: &str) -> Option<String> {
    let d = crate::vfs::world_file(world, &format!("world/stories/{person}.txt"))?;
    Some(String::from_utf8_lossy(&d).into_owned())
}

impl Club {
    /// Puts the people of property `world` in the club of a new game. `plain` is the roster without them: the records
    /// another world's people held in the game before are given back first.
    pub fn settle(&mut self, world: Option<&str>, before: &[u8], plain: impl FnOnce() -> Vec<Person>) {
        if !before.is_empty() {
            let plain = plain();
            for &r in before {
                if let (Some(p), Some(q)) = (self.roster.get_mut(r as usize), plain.get(r as usize)) {
                    *p = q.clone();
                }
            }
        }
        self.regulars.clear();
        // (a star settled again in the same tables, as a World Tour match does, keeps the row laid already)
        let laid = self.rival.take().filter(|r| r.row >= 0 && self.pros.get(r.row as usize) == Some(&r.pro));
        self.settle_celebrities(world);
        let Some((world, folk)) = world.and_then(|w| folk(w).map(|f| (w, f))) else { return };
        if self.roster.len() <= ROSTER_RIVAL || self.members.len() <= ROSTER_RIVAL {
            return;
        }
        let (mut men, mut women) = (MEN.iter(), WOMEN.iter());
        for d in &folk.golfer {
            let Some(&r) = (if d.female { women.next() } else { men.next() }) else { continue };
            self.roster[r] = d.person(world);
            // they live here: known to the club from the first day
            self.members[r].level = self.members[r].level.max(1);
            self.regulars.push(r as u8);
        }
        if let Some(d) = &folk.rival {
            let p = d.person.person(world);
            let mut skills = [0u8; 12];
            skills[..10].copy_from_slice(&d.skills);
            // the famous golfers' bodies count on through the women's (4 and up)
            let body = d.person.body + if d.person.female { 4 } else { 0 };
            let hat = if d.person.female { d.person.hair } else { d.person.hat };
            let pro = Pro { name: p.name.clone(), body, skin: p.skin, hat, shirt: p.shirt, pants: p.pants, skills };
            self.roster[ROSTER_RIVAL] = p;
            let say = |s: &String| s.clone();
            self.rival = Some(Rival {
                row: laid.filter(|r| r.pro == pro).map_or(-1, |r| r.row),
                pro,
                challenge: say(&d.challenge),
                again: say(&d.again),
                rematch: say(&d.rematch),
                wins: say(&d.wins),
                loses: say(&d.loses),
                ..Default::default()
            });
        }
    }

    /// The records `settle` filled, to give back when the next game starts.
    pub fn world_records(&self) -> Vec<u8> {
        self.regulars.iter().copied().chain(self.rival.is_some().then_some(ROSTER_RIVAL as u8)).collect()
    }

    /// Lays the rival in the famous golfer table and the regulars' own stories in the story table, both read from the
    /// game's files again each session: at the end, or in the last place of a full table.
    pub fn settle_tables(&mut self) {
        self.lay_celebrities();
        if let Some(r) = &mut self.rival {
            if self.pros.get(r.row.max(0) as usize) != Some(&r.pro) || r.row < 0 {
                self.pros.truncate(PRO_ROWS - 1);
                r.row = self.pros.len() as i32;
                self.pros.push(r.pro.clone());
            }
        }
        for (slot, _) in std::mem::take(&mut self.stories.own) {
            // (one of the regulars' own from before; not a table read anew since, whose slot is another story's)
            if let Some(name) = self.stories.slots.get_mut(slot as usize).filter(|n| n.starts_with("World ")) {
                self.stories.texts.remove(&std::mem::take(name));
            }
        }
        for &rec in self.regulars.iter().rev() {
            let Some((world, id)) = self
                .roster
                .get(rec as usize)
                .and_then(|p| p.portrait.as_deref())
                .and_then(|p| p.strip_prefix(PORTRAIT))
                .and_then(|p| p.split_once('/'))
            else {
                continue;
            };
            let Some(text) = story(world, id) else { continue };
            let name = format!("World {id}.txt");
            if let Some(slot) = self.stories.free_slot() {
                self.stories.slots[slot] = name.clone();
                self.stories.texts.insert(name, text);
                self.stories.own.push((slot as i32, rec));
            }
        }
    }

    /// Whether `row` of the famous golfer table is the rival.
    pub fn is_rival(&self, row: i32) -> bool {
        row >= 0 && self.rival.as_ref().is_some_and(|r| r.row == row)
    }

    /// The regular who takes an arrival's place: one arrival in five on a property with regulars.
    pub(crate) fn regular_arrives(&self, rng: &mut ExeRng) -> Option<i32> {
        if self.regulars.is_empty() || rng.below(5) != 0 {
            return None;
        }
        Some(self.regulars[rng.below(self.regulars.len() as i32) as usize] as i32)
    }

    /// The story a pair with a regular in it plays, and whose it is: the regular's own, half the time.
    pub(crate) fn regular_story(&self, rng: &mut ExeRng, p1: usize, p2: usize) -> Option<(i32, usize)> {
        if self.stories.own.is_empty() {
            return None;
        }
        let (g, s) = [p1, p2]
            .into_iter()
            .find_map(|g| self.stories.own.iter().find(|&&(_, rec)| rec as i32 == self.g[g].roster).map(|&(s, _)| (g, s)))?;
        let playing = self.g.iter().take(crate::golfer::SLOTS).any(|o| o.hole > 0 && o.story == s);
        (rng.below(2) == 0 && !playing).then_some((s, g))
    }

    /// Whether golfer `g` still has the last hole of a match with a world's star to play: the other holed it in one, before
    /// `g` teed off, and has gone in. (The exe sends whoever is left home, and the match is never settled; a famous golfer's
    /// is left so. A World Tour match would keep the player on an empty course for good.)
    pub(crate) fn star_match_open(&self, g: usize) -> bool {
        let p = self.g[g].partner.clamp(0, crate::golfer::SLOTS as i32 - 1) as usize;
        let h = self.g[g].hole;
        let star = [g, p].into_iter().any(|k| self.g[k].kind == 0x20 && self.is_rival(self.g[k].famous));
        star && self.game & crate::golfer::game::TOURNAMENT == 0
            && self.g[g].class & 0xf0 != 0
            && self.g[p].class & 0xf0 != 0
            && (1..=18).contains(&h)
            && self.par(h + 1) == 0
            && self.g[p].card[h as usize] != 0
            && self.g[g].card[h as usize] == 0
    }

    /// The rival's challenge, looked at before a famous golfer's (`Club::pro_challenge_check`): true when it came.
    pub(crate) fn rival_challenge(&mut self) -> bool {
        let Some(r) = &self.rival else { return false };
        let rest = if r.beaten > 0 { RIVAL_REST_BEATEN } else { RIVAL_REST };
        if r.row < 0 || self.par(RIVAL_HOLES) == 0 || self.tick <= RIVAL_FROM || (r.last != 0 && self.tick < r.last.saturating_add(rest)) {
            return false;
        }
        self.call_rival();
        true
    }

    /// The rival challenges now: their words, the wager in the original's sentence, and the match waits on the pro's panel.
    pub fn call_rival(&mut self) {
        let Some(r) = &mut self.rival else { return };
        r.last = self.tick.max(1);
        let words = if r.beaten > 0 {
            &r.rematch
        } else if r.played > 0 {
            &r.again
        } else {
            &r.challenge
        };
        let (row, l) = (r.row, self.wager_level);
        let me = self.roster.first().map(|p| p.name.clone()).unwrap_or_default();
        let text = trf(
            "STR_RIVAL_CHALLENGE",
            &[
                ("RIVAL", &r.pro.name),
                ("WORDS", &words.replace("PLAYER", &me)),
                ("HOLE_MONEY", &((5 * l + 5) * 400)),
                ("MATCH_MONEY", &((5 * l + 5) * 800)),
                ("PRO", &me),
            ],
        );
        self.message_as(text, SPEAKER_RIVAL, 1, Some(face::NEUTRAL));
        self.game |= crate::pro::CHALLENGE;
        self.sound(0x26, None);
        self.wager_level = l + 1;
        self.challenge_pro = row;
    }

    /// The end of a match with the rival in slot `g`: `won` by the player's pro, lost, or neither.
    pub(crate) fn rival_match_over(&mut self, g: usize, won: Option<bool>) {
        if self.g[g].kind != 0x20 || !self.is_rival(self.g[g].famous) {
            return;
        }
        if self.tour_match_over(won) {
            return;
        }
        let me = self.roster.first().map(|p| p.name.clone()).unwrap_or_default();
        let Some(r) = &mut self.rival else { return };
        r.played += 1;
        r.beaten += (won == Some(true)) as i32;
        let first = won == Some(true) && r.beaten == 1;
        let (name, words) = (r.pro.name.clone(), if won == Some(true) { r.loses.clone() } else { r.wins.clone() });
        if won.is_none() {
            return;
        }
        let words = words.replace("PLAYER", &me);
        let said = [("RIVAL", &name as &dyn std::fmt::Display), ("WORDS", &words), ("PRO", &me), ("POINTS", &RIVAL_POINTS)];
        let text = trf(if first { "STR_RIVAL_BEATEN" } else { "STR_RIVAL_SAYS" }, &said);
        if first {
            self.skill_points += RIVAL_POINTS;
        }
        self.message_as(text, SPEAKER_RIVAL, 1, Some(if won == Some(true) { face::UPSET } else { face::HAPPY }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::fallback;

    const TOML: &str = r#"
[[golfer]]
id = "ann"
name = "Ann Lee"
job = "Gardener"
female = true
age = 65
bio = "Talks to moss."
[golfer.sayings]
good = "The moss approves."

[[golfer]]
id = "bo"
name = "Bo Reed"
job = "Porter"

[rival]
id = "star"
name = "Star Swift"
job = "Golf Pro"
skills = [3, 3, 3, 3, 3, 3, 3, 3, 3, 3]
challenge = "Hello, PLAYER."
again = "Again, PLAYER?"
rematch = "I want another go."
wins = "Too easy."
loses = "Well played, PLAYER."
"#;

    /// Mounts a world pack with TOML as property "garden" (the vfs is global: under its test lock).
    fn with_pack<T>(f: impl FnOnce() -> T) -> T {
        let _l = crate::vfs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let files: &[(&str, &[u8])] = &[
            ("gfx/x.pcx", b"x"),
            ("world/golfers.toml", TOML.as_bytes()),
            ("world/stories/ann.txt", b" Moss\nOne?\n Yes\nTwo?\n Yes\nThree?\n Yes\nFour?\n Yes\n"),
        ];
        let layer = crate::vfs::tests::layer("garden", files).for_world(Some("garden".into()));
        crate::vfs::mount(&std::env::temp_dir().join("sg-worldfolk"), vec![layer]);
        let r = f();
        crate::vfs::unmount();
        r
    }

    fn club() -> Club {
        let mut c = Club::new(fallback());
        c.pros = vec![Pro { name: "Joe".into(), skills: [2; 12], ..Default::default() }; 3];
        c.stories.slots = vec![String::new(); 100];
        c.settle(Some("garden"), &[], fallback);
        c.settle_tables();
        c
    }

    #[test]
    fn a_new_game_takes_the_worlds_people_in_and_gives_the_records_back() {
        with_pack(|| {
            let mut c = club();
            assert_eq!(c.regulars, [72, 56]);
            let ann = &c.roster[72];
            assert!(ann.female() && ann.saying(1) == Some("The moss approves.") && ann.bio == "Talks to moss.");
            assert_eq!(ann.portrait.as_deref(), Some("world:garden/ann"));
            assert_eq!((c.members[72].level, c.members[56].level), (1, 1));
            assert_eq!(c.roster[ROSTER_RIVAL].name, "Star Swift");
            assert!(c.is_rival(3) && c.pros[3].name == "Star Swift" && c.pros.len() == 4);
            // laid only once, and again after the tables are read anew
            c.settle_tables();
            assert_eq!(c.pros.len(), 4);
            c.pros.truncate(3);
            c.settle_tables();
            assert!(c.is_rival(3) && c.pros.len() == 4);
            // settled again (a World Tour match), nobody is there twice: a match saved then loads as it was
            let was = (c.pros.clone(), c.stories.slots.clone(), c.stories.own.clone());
            c.settle(Some("garden"), &[], fallback);
            c.settle_tables();
            assert!(was == (c.pros.clone(), c.stories.slots.clone(), c.stories.own.clone()) && c.is_rival(3));
            assert_eq!(c.stories.own.len(), 1);
            let (slot, rec) = c.stories.own[0];
            assert_eq!((rec, c.stories.line(slot, 1, 0, true).as_str()), (72, "One?"));
            // the next game elsewhere has the ordinary people back
            let held = c.world_records();
            c.settle(None, &held, fallback);
            assert!(c.regulars.is_empty() && c.rival.is_none());
            assert_eq!((c.roster[72].name.as_str(), c.roster[ROSTER_RIVAL].name.as_str()), ("Brenda", "J.Doe"));
        });
    }

    #[test]
    fn the_games_own_people_come_more_often_than_the_worlds() {
        let text = TOML.replace("[rival]", "[[golfer]]\nid = \"cy\"\nname = \"Cy Dale\"\njob = \"Baker\"\n\n[rival]");
        let _l = crate::vfs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let layer = crate::vfs::tests::layer("garden", &[("gfx/x.pcx", b"x"), ("world/golfers.toml", text.as_bytes())]);
        crate::vfs::mount(&std::env::temp_dir().join("sg-worldfolk-mix"), vec![layer.for_world(Some("garden".into()))]);
        let (mut own, mut all) = (0, 0);
        for seed in 1..=8 {
            let (mut c, mut cl) = crate::golfer::tests::test_course();
            let mut rng = ExeRng { state: seed };
            cl.roster = fallback();
            cl.stories.slots = vec![String::new(); 100];
            cl.new_game(&mut rng);
            cl.settle(Some("garden"), &[], fallback);
            assert_eq!(cl.regulars.len(), 3);
            let (mut seen, mut others) = (cl.create_counter, std::collections::BTreeSet::new());
            for t in 1..6000 {
                cl.tick(&mut c, &mut rng, t);
                if cl.create_counter != seen {
                    seen = cl.create_counter;
                    let r = cl.g[cl.last_created as usize].roster;
                    all += 1;
                    if cl.regulars.contains(&(r as u8)) {
                        own += 1;
                    } else {
                        others.insert(r);
                    }
                }
            }
            assert!(others.len() >= 6, "seed {seed}: only {} of the game's own people came", others.len());
        }
        crate::vfs::unmount();
        assert!(own * 10 >= all && own * 3 <= all, "{own} of {all} arrivals are the world's");
    }

    #[test]
    fn a_full_table_gives_the_rival_its_last_row() {
        with_pack(|| {
            let mut c = Club::new(fallback());
            c.pros = vec![Pro::default(); 100];
            c.settle(Some("garden"), &[], fallback);
            c.settle_tables();
            assert!(c.pros.len() == 100 && c.is_rival(99));
        });
    }

    #[test]
    fn a_hole_in_one_on_the_last_hole_leaves_the_star_to_finish() {
        with_pack(|| {
            let (mut c, mut cl) = crate::golfer::tests::test_course();
            cl.stories.slots = vec![String::new(); 100];
            cl.settle(Some("garden"), &[], fallback);
            cl.settle_tables();
            (2..=18).for_each(|h| cl.holes[h].par = 0);
            let row = cl.rival.as_ref().unwrap().row;
            // the player's pro (3) holed out in one and has gone in; the star (2) waits by the tee
            for (g, card) in [(2, 0), (3, 1)] {
                cl.g[g].partner = 5 - g as i32;
                (cl.g[g].class, cl.g[g].kind, cl.g[g].famous) = (0x47, 0x20 + 4 * (g as u8 - 2), row);
                cl.g[g].card[1] = card;
            }
            cl.g[2].hole = 1;
            assert!(cl.star_match_open(2));
            let mut rng = crate::land::ExeRng { state: 1 };
            cl.tour = Some(crate::tour::Match { world: "garden".into(), money: 0, outcome: None, off: false });
            cl.tick(&mut c, &mut rng, 1);
            assert_eq!(cl.g[2].hole, 1, "stays to play it");
            cl.g[2].strokes = 3;
            cl.hole_end(&mut c, &mut rng, 2);
            assert_eq!(cl.tour.as_ref().unwrap().outcome, Some(crate::tour::Outcome::Won));
            // called off instead (no score of the pro's on the hole), the star goes home as ever
            (cl.g[3].card[1], cl.g[2].card[1]) = (0, 0);
            assert!(!cl.star_match_open(2));
        });
    }

    #[test]
    fn the_rival_challenges_comes_back_and_owns_up_when_beaten() {
        with_pack(|| {
            let mut c = club();
            c.tick = 0x2001;
            assert!(!c.rival_challenge(), "nine holes first");
            (1..=9).for_each(|h| c.holes[h].par = 4);
            assert!(c.rival_challenge());
            assert!(c.challenge_pro == 3 && c.game & crate::pro::CHALLENGE != 0 && c.wager_level == 1);
            let said = |c: &mut Club| {
                c.out
                    .drain(..)
                    .filter_map(|e| if let crate::golfer::Event::Message { text, .. } = e { Some(text) } else { None })
                    .collect::<String>()
            };
            assert!(said(&mut c).contains("Hello, Gary Golf."));
            c.tick += 1024;
            assert!(!c.rival_challenge(), "rests in between");
            // lost, then won
            (c.g[2].kind, c.g[2].famous) = (0x20, 3);
            c.rival_match_over(2, Some(false));
            assert!(said(&mut c).contains("Too easy."));
            c.tick += RIVAL_REST;
            assert!(c.rival_challenge());
            assert!(said(&mut c).contains("Again, Gary Golf?"));
            let points = c.skill_points;
            c.rival_match_over(2, Some(true));
            let r = c.rival.clone().unwrap();
            assert_eq!((r.played, r.beaten, c.skill_points), (2, 1, points + RIVAL_POINTS));
            assert!(said(&mut c).contains("Well played, Gary Golf."));
            c.tick += RIVAL_REST;
            assert!(!c.rival_challenge(), "a beaten rival rests longer");
            c.tick += RIVAL_REST_BEATEN;
            assert!(c.rival_challenge());
            assert!(said(&mut c).contains("another go"));
            // another famous golfer's match is not the rival's
            c.g[2].famous = 1;
            c.rival_match_over(2, Some(true));
            assert_eq!(c.rival.unwrap().played, 2);
        });
    }

    #[test]
    fn a_club_elsewhere_saves_nothing_new() {
        let s = serde_json::to_string(&Club::new(fallback())).unwrap();
        assert!(!s.contains("\"rival\"") && !s.contains("\"regulars\"") && !s.contains("\"own\""));
    }

    /// The world packs kept beside the code: everybody in them can be read, with a story of four scenes for one of the regulars.
    #[test]
    fn the_shipped_worlds_people_are_sound() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds");
        for w in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(text) = std::fs::read_to_string(w.path().join("world/golfers.toml")) else { continue };
            let at = w.path().display().to_string();
            let f = parse(&text).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert!(f.golfer.len() == 3 && f.rival.is_some(), "{at}");
            for s in std::fs::read_dir(w.path().join("world/stories")).unwrap().flatten() {
                let id = s.path().file_stem().unwrap().to_string_lossy().into_owned();
                assert!(f.golfer.iter().any(|g| g.id == id), "{at}: whose story is {id}?");
                let text = std::fs::read_to_string(s.path()).unwrap();
                let mut st = crate::stories::Stories { slots: vec![id.clone()], ..Default::default() };
                st.texts.insert(id.clone(), text);
                assert!((1..=4).all(|n| !st.line(0, n, 0, true).is_empty() && !st.line(0, n, n, false).is_empty()), "{at}: {id}");
            }
        }
    }

    #[test]
    fn mistakes_are_told() {
        for (from, to, want) in [
            ("\"Ann Lee\"", "\"Ann Lee of the Hills\"", "name"),
            ("good =", "goood =", "goood"),
            ("skills = [3, ", "skills = [", "ten values"),
            ("id = \"bo\"", "id = \"Bo\"", "bad id"),
        ] {
            let e = parse(&TOML.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(want), "{e}");
        }
    }
}
