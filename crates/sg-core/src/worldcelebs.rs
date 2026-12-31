//! The celebrities of a world pack (docs/MODDING.md, "World packs"): a kind of their own who buy vacation homes on its
//! property beside the original's, by the original's rules (vips.rs `Club::celebrity_home`, celebs.rs).
//!
//! `world/celebrities.toml` of the pack lists them. A new game on that property takes them in, and the club keeps them, so a
//! saved game needs no pack to open: then one of the original's figures walks about their lot. A club on any other property
//! has none, and then nothing here runs, nothing is drawn from the game's generator and nothing is saved.

use crate::golfer::Club;
use crate::land::ExeRng;
use crate::vips::Celebrity;
use serde::{Deserialize, Serialize};

/// The rows of the celebrity table a world's own take. Always the same, whatever the theme's list holds (a home keeps its
/// owner's row, and the list is read from the player's files again each session), past the original's 21 and the last ones
/// the event log can name (five bits, records.rs).
const ROWS: std::ops::Range<usize> = 28..32;
/// The type byte of a row that is not in use (0x55d738 + 0x20 in the exe).
const UNUSED: u8 = 0xff;

/// What a world's celebrity has instead of the original's type.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Own {
    /// What they are ("explorer"), after "International" in the ticker.
    pub title: String,
    /// Their figure: Flics/Celebs/<figure>_SQ, _Walk and _Char.
    pub figure: String,
    /// The sound of the signature action, in Sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// One celebrity of celebrities.toml.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Def {
    name: String,
    title: String,
    figure: String,
    #[serde(default)]
    sound: Option<String>,
    /// The original's type (0..10) who stands in when the art is missing, and that figure's colours.
    #[serde(default = "d_kind")]
    kind: u8,
    #[serde(default)]
    skin: u8,
    #[serde(default)]
    hair: u8,
    #[serde(default)]
    shirt: u8,
    #[serde(default)]
    pants: u8,
}

/// The leading man: the original's plainest figure.
fn d_kind() -> u8 {
    7
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    celebrity: Vec<Def>,
}

/// Reads celebrities.toml.
pub fn parse(text: &str) -> Result<Vec<Celebrity>, String> {
    let f: File = toml::from_str(text).map_err(|e| format!("celebrities.toml: {e}"))?;
    if f.celebrity.len() > ROWS.len() {
        return Err(format!("celebrities.toml: at most {} celebrities", ROWS.len()));
    }
    let mut out = Vec::new();
    for d in f.celebrity {
        let who = &d.name;
        for (what, text) in [("name", &d.name), ("title", &d.title), ("figure", &d.figure)] {
            if text.is_empty() || text.chars().count() > 31 {
                return Err(format!("celebrities.toml: {who}: {what} must have 1 to 31 letters"));
            }
        }
        if !d.figure.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(format!("celebrities.toml: {who}: bad figure \"{}\" (letters, digits and _)", d.figure));
        }
        for (what, v, hi) in [("kind", d.kind, 10), ("skin", d.skin, 3), ("hair", d.hair, 9), ("shirt", d.shirt, 9), ("pants", d.pants, 9)]
        {
            if v > hi {
                return Err(format!("celebrities.toml: {who}: {what} = {v}: must be 0..{hi}"));
            }
        }
        let own = Some(Own { title: d.title, figure: d.figure, sound: d.sound });
        out.push(Celebrity { name: d.name, kind: d.kind, skin: d.skin, hair: d.hair, shirt: d.shirt, pants: d.pants, own });
    }
    Ok(out)
}

impl Club {
    /// The celebrities of property `world` for a new game (`Club::settle`); the last game's leave the table.
    pub(crate) fn settle_celebrities(&mut self, world: Option<&str>) {
        self.world_celebs.clear();
        self.clear_celebrities();
        let Some((id, d)) = world.and_then(|id| Some((id, crate::vfs::world_file(id, "world/celebrities.toml")?))) else { return };
        match parse(&String::from_utf8_lossy(&d)) {
            Ok(c) => self.world_celebs = c,
            Err(e) => eprintln!("{id}: {e}"),
        }
    }

    fn clear_celebrities(&mut self) {
        for c in self.celebrities.iter_mut().filter(|c| c.own.is_some()) {
            *c = Celebrity { kind: UNUSED, ..Default::default() };
        }
        while self.celebrities.last().is_some_and(|c| c.kind == UNUSED) {
            self.celebrities.pop();
        }
    }

    /// Lays the world's celebrities in their rows of the table, which was read from the theme's files: rows between the two
    /// are not in use, as the exe marks them.
    pub(crate) fn lay_celebrities(&mut self) {
        if self.world_celebs.is_empty() {
            return;
        }
        self.clear_celebrities();
        for (row, c) in ROWS.zip(&self.world_celebs) {
            if self.celebrities.len() <= row {
                self.celebrities.resize(row + 1, Celebrity { kind: UNUSED, ..Default::default() });
            }
            self.celebrities[row] = c.clone();
        }
    }

    /// The world's own who comes to look at a home site: every second visitor there is one of them, unless they have a home
    /// here already (there are so few that they would buy half the lots). None on a property without any, and nothing is drawn
    /// from the generator then.
    pub(crate) fn world_celebrity(&self, rng: &mut ExeRng) -> Option<i32> {
        if self.world_celebs.is_empty() || rng.below(2) != 0 {
            return None;
        }
        let row = ROWS.start + rng.below(self.world_celebs.len().min(ROWS.len()) as i32) as usize;
        let here = self.residents.iter().any(|r| r.owner == row as i32 + 1);
        (!here && self.celebrities.get(row).is_some_and(|c| c.own.is_some())).then_some(row as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::golfer::Event;

    const TOML: &str = r#"
[[celebrity]]
name = "Sir Digby Sands"
title = "explorer"
figure = "Explorer_M"
sound = "Celebs/Explorer.wav"

[[celebrity]]
name = "Flora Dunes"
title = "explorer"
figure = "Explorer_F"
kind = 8
"#;

    fn stars(n: usize) -> Vec<Celebrity> {
        (0..n).map(|i| Celebrity { name: format!("Star {i}"), kind: (i % 11) as u8, ..Default::default() }).collect()
    }

    fn club() -> Club {
        let mut c = Club { celebrities: stars(21), world_celebs: parse(TOML).unwrap(), ..Default::default() };
        c.settle_tables();
        c
    }

    #[test]
    fn they_buy_homes_beside_the_originals() {
        let mut rng = ExeRng::from_clock(7);
        let (mut theirs, mut others) = (0, 0);
        for _ in 0..200 {
            let mut c = club();
            // the original's price: not a cent under it
            assert_eq!(c.celebrity_home(&mut rng, 400 * (c.difficulty + 2), 0, (10, 10)), None);
            let sub = c.celebrity_home(&mut rng, 1_000_000, 0, (10, 10)).unwrap();
            let who = c.celebrities[sub as usize - 1].clone();
            assert!(who.kind != UNUSED && c.residents.len() == 1 && c.residents[0].owner == sub && c.celeb_homes == 1);
            let said = c.out.iter().find_map(|e| if let Event::Message { text, .. } = e { Some(text.clone()) } else { None }).unwrap();
            assert!(said.contains(&who.name) && said.contains(who.title()), "{said}");
            // the year-end report names them too
            assert!(c.event_text(crate::records::log::CELEB | (sub - 1) as u16).contains(&who.name));
            if who.own.is_some() {
                assert!(said.contains("explorer") && c.residents[0].kind == who.kind as i32);
                theirs += 1;
            } else {
                others += 1;
            }
        }
        assert!(theirs > 70 && others > 70, "{theirs} {others}");
        // each of them buys one, then the rest are the game's own
        let mut c = club();
        for b in 0..20 {
            c.celebrity_home(&mut rng, 1_000_000, 0, (10, 2 * b)).unwrap();
        }
        for row in ROWS.start..ROWS.start + 2 {
            assert_eq!(c.residents.iter().filter(|r| r.owner == row as i32 + 1).count(), 1);
        }
        assert_eq!(c.residents.len(), 20);
    }

    #[test]
    fn their_rows_stay_whatever_the_themes_list_holds() {
        let mut c = club();
        assert_eq!((c.celebrities.len(), c.celebrities[28].name.as_str()), (30, "Sir Digby Sands"));
        assert_eq!(c.celebrities[21].kind, UNUSED);
        // a loaded game with other files: shorter and longer lists
        for n in [5, 22, 60] {
            let mut d: Club = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
            assert_eq!(d.world_celebs, c.world_celebs);
            d.celebrities = stars(n);
            d.settle_tables();
            d.settle_tables();
            assert_eq!((d.celebrities.len(), d.celebrities[29].name.as_str()), (n.max(30), "Flora Dunes"));
        }
        // the next game elsewhere has the ordinary list
        c.settle(None, &[], Vec::new);
        assert!(c.world_celebs.is_empty() && c.celebrities.len() == 21);
        assert!(!serde_json::to_string(&c).unwrap().contains("\"own\"") && !serde_json::to_string(&c).unwrap().contains("world_celebs"));
    }

    #[test]
    fn a_club_elsewhere_draws_as_before() {
        let mut c = Club { celebrities: stars(21), ..Default::default() };
        let (mut a, mut b) = (ExeRng::from_clock(3), ExeRng::from_clock(3));
        let want = loop {
            let r = a.below(100);
            if r < 21 {
                break r;
            }
        };
        assert_eq!(c.celebrity_home(&mut b, 1_000_000, 0, (4, 4)), Some(want + 1));
    }

    #[test]
    fn mistakes_are_told() {
        for (from, to, want) in [
            ("\"Explorer_M\"", "\"../x\"", "figure"),
            ("kind = 8", "kind = 11", "kind"),
            ("title = \"explorer\"", "", "title"),
            ("kind = 8", "sort = 8", "sort"),
        ] {
            let e = parse(&TOML.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(want), "{e}");
        }
    }

    /// The world packs kept beside the code: each has two celebrities of one kind, with all their art and their sound.
    #[test]
    fn the_shipped_worlds_celebrities_are_sound() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds");
        for w in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|w| w.path()).filter(|w| w.is_dir()) {
            let at = w.display().to_string();
            let text = std::fs::read_to_string(w.join("world/celebrities.toml")).unwrap_or_else(|e| panic!("{at}: {e}"));
            let c = parse(&text).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert!(c.len() == 2 && c[0].title() == c[1].title(), "{at}");
            for o in c.iter().filter_map(|c| c.own.as_ref()) {
                for part in ["SQ", "Walk", "Char"].iter().flat_map(|a| [format!("{a}"), format!("{a}Shadow")]) {
                    for e in ["png", "json"] {
                        let f = w.join(format!("gfx/Flics/Celebs/{}_{part}.{e}", o.figure));
                        assert!(f.is_file(), "{} is missing", f.display());
                    }
                }
                let sound = o.sound.as_ref().unwrap().replace(".wav", ".ogg");
                assert!(w.join("sfx/Sounds").join(&sound).is_file(), "{at}: {sound} is missing");
            }
        }
    }
}
