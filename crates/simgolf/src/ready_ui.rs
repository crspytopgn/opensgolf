//! Ready-made courses: a world pack's finished course for its own property, `world/course.sgs` (docs/MODDING.md, "World
//! packs"), to play straight away.
//!
//! Buying such a property for a new game asks first: the ready-made course, or the empty land as ever. The course comes with
//! its holes, buildings and staff at the property's usual price, and the club starts from there like any new game. A game
//! started so wins no medal of the property's challenge (medals.rs), as the course is not the player's own work. Play a
//! Championship lists the courses too, after the ones the player saved. With no such file nothing here shows.
use crate::app::*;
use crate::extras::{draw_button, wrap};
use crate::files_ui::SaveInfo;
use crate::gfx::Gfx;
use crate::info_ui::c15;
use crate::render::Rect;
use crate::ui::{Screen as Ui, F_INFO14, F_INFO16, F_MANUAL20};
use crate::world_ui::{WORLD_NOTHING, WORLD_READY_EMPTY, WORLD_READY_PLAY};
use sg_core::lang::{tr, trf};
use std::path::{Path, PathBuf};

/// The course's file in a world pack.
pub const FILE: &str = "world/course.sgs";
/// The championship list's name for a pack's course: this folder, the property's id, then the course's name.
const FOLDER: &str = "@ready-made";

const BOX: Rect = Rect::new(130.0, 146.0, 540.0, 304.0);
const MAP: Rect = Rect::new(BOX.x + 20.0, BOX.y + 52.0, 232.0, 232.0);
const TEXT_X: f32 = MAP.x + MAP.w + 20.0;
const TEXT_W: f32 = BOX.x + BOX.w - 20.0 - TEXT_X;
const PLAY: Rect = Rect::new(TEXT_X, BOX.y + 208.0, TEXT_W, 32.0);
const EMPTY: Rect = Rect::new(TEXT_X, BOX.y + 252.0, TEXT_W, 32.0);

/// The world map's question: the property bought, and what its ready-made course is like.
pub struct Ask {
    pub property: usize,
    info: SaveInfo,
    acres: i32,
    /// The part of the map that is the property: its first tile, and the tiles along its longer edge.
    part: (usize, usize, usize),
    /// The holes' greens on the map.
    greens: Vec<(i32, (i32, i32))>,
}

/// The ready-made course of the property `id`, as a saved game.
pub fn course(id: &str) -> Option<Result<SaveGame, String>> {
    let name = format!("{id}/{FILE}");
    sg_core::vfs::world_file(id, FILE).map(|d| read_save_bytes(&d, &name))
}

/// The ready-made courses in the championship's list, by the name shown.
pub fn championship_courses() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = sg_core::data::world_slots()
        .into_iter()
        .filter_map(|p| {
            let id = sg_core::data::property_id(p);
            sg_core::vfs::world_file(&id, FILE)?;
            // (a name with a slash in it would read as a folder)
            let name = sg_core::data::properties()[p].course().replace(['/', '\\'], "-");
            Some(Path::new(FOLDER).join(id.as_str()).join(format!("{name}.{}", crate::champ_ui::COURSE_EXT)))
        })
        .collect();
    v.sort_by_key(|p| crate::files_ui::row_name(p).to_lowercase());
    v
}

/// The course a name of [`championship_courses`] stands for (None: some other file).
pub fn by_path(path: &Path) -> Option<Result<SaveGame, String>> {
    let id = path.strip_prefix(FOLDER).ok()?.parent()?.to_str()?;
    course(id)
}

/// The square of the map that holds the land the club owns, without the sea round an island: its first tile and its edge.
fn property_part(n: usize, ty: &[u8]) -> (usize, usize, usize) {
    let own = |a: usize, b: usize| !matches!(ty[a * n + b], sg_core::land::T_OUT | sg_core::land::T_WATER);
    let across = |f: &dyn Fn(usize, usize) -> bool| {
        let used: Vec<usize> = (0..n).filter(|&i| (0..n).any(|k| f(i, k))).collect();
        (used.first().copied().unwrap_or(0), used.last().map_or(n, |&l| l + 1))
    };
    let ((a0, a1), (b0, b1)) = (across(&|i, k| own(i, k)), across(&|i, k| own(k, i)));
    let edge = (a1 - a0).max(b1 - b0);
    ((a0 + a1).saturating_sub(edge).div_ceil(2).min(n - edge), (b0 + b1).saturating_sub(edge).div_ceil(2).min(n - edge), edge)
}

impl App {
    /// A property bought for a new game: puts the question when the property has a ready-made course. Returns whether it did.
    pub fn ask_ready(&mut self, property: usize) -> bool {
        if property < 16 || self.world_move || self.editor_start {
            return false;
        }
        let s = match course(&sg_core::data::property_id(property)) {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                crate::bugreport::warn(&e);
                return false;
            }
            None => return false,
        };
        let greens = (1..19).filter_map(|h| s.club.holes.get(h as usize).filter(|r| r.par != 0).map(|r| (h, r.pin))).collect();
        let acres = s.land.as_ref().map_or(0, |l| l.slot.acres);
        self.info.world_ready = Some(Ask {
            property,
            acres,
            part: s.land.as_ref().map_or((0, 0, 1), |l| property_part(l.n as usize, &l.ty)),
            greens,
            info: SaveInfo::of(&s),
        });
        self.hover = -1;
        true
    }

    /// What of the question is under the pointer.
    pub fn ready_hit(&self, x: f32, y: f32) -> i32 {
        if PLAY.has(x, y) {
            WORLD_READY_PLAY
        } else if EMPTY.has(x, y) {
            WORLD_READY_EMPTY
        } else if BOX.has(x, y) {
            WORLD_NOTHING
        } else {
            -1
        }
    }

    /// A click while the question is up; one beside the box puts it away.
    pub fn ready_click(&mut self, hit: i32) {
        let Some(property) = self.info.world_ready.as_ref().map(|a| a.property) else { return };
        if hit == WORLD_NOTHING {
            return;
        }
        self.info.world_ready = None;
        if hit == WORLD_READY_PLAY || hit == WORLD_READY_EMPTY {
            self.ready_next =
                (hit == WORLD_READY_PLAY).then(|| course(&sg_core::data::property_id(property))?.ok().map(Box::new)).flatten();
            self.set_off(property);
        }
    }

    /// The course laid by `start_game` on its new land: the holes open, the staff at their posts, the clubhouse's unlocked
    /// buildings, as if the club had just built them.
    pub fn lay_ready(&mut self, s: SaveGame) {
        self.course = s.course;
        self.noise = s.noise;
        self.staff_tiles = s.staff_tiles;
        self.employees = s.employees;
        self.econ.staff = s.econ.staff;
        let (club, from) = (&mut self.club, s.club);
        club.holes = from.holes;
        club.next_hole = from.next_hole;
        club.unlocked = club.unlocked.max(from.unlocked);
        club.types_announced = from.types_announced;
        club.first_post = None;
        self.plan_made_on = None;
        self.sync_course();
        self.xs.kept.ready = true;
    }

    /// The question over the world map.
    pub fn draw_ready(&self, g: &mut Gfx, s: &Ui) {
        let Some(a) = &self.info.world_ready else { return };
        self.draw_info_frame(g, s, BOX.x, BOX.y, BOX.w, BOX.h);
        let (white, yellow, navy) = (c15(0x7fff), c15(0x7ff0), c15(0x0018));
        let name = sg_core::data::properties()[a.property].course();
        s.put_centered_fit(g, F_MANUAL20, BOX.x + BOX.w / 2.0, BOX.y + 16.0, BOX.w - 40.0, name, yellow);
        s.fill(g, MAP.x - 2.0, MAP.y - 2.0, MAP.w + 4.0, MAP.h + 4.0, c15(0x2d6b));
        let (a0, b0, edge) = a.part;
        let c = MAP.w / edge as f32;
        for (b, a_) in (0..edge).flat_map(|b| (0..edge).map(move |a| (b, a))) {
            if let Some(&col) = a.info.map.1.get((b0 + b) * a.info.map.0 + a0 + a_) {
                s.fill(g, MAP.x + c * a_ as f32, MAP.y + c * b as f32, c + 0.5, c + 0.5, col);
            }
        }
        for &(h, (x, y)) in &a.greens {
            let at = |v: i32, from: usize| c * (v as f32 - from as f32 + 0.5);
            s.put_shadowed(g, F_INFO16, MAP.x + at(x, a0), MAP.y + at(y, b0) - 8.0, &h.to_string(), white, true);
        }
        let mut y = MAP.y;
        for l in wrap(F_INFO16, tr("STR_READY_QUESTION"), TEXT_W) {
            s.put(g, F_INFO16, TEXT_X, y, &l, white);
            y += 18.0;
        }
        y += 6.0;
        let facts = [("HOLES", a.info.holes.len() as i32), ("PAR", a.info.par), ("YARDS", a.info.yards), ("ACRES", a.acres)];
        let facts = facts.each_ref().map(|(k, v)| (*k, v as &dyn std::fmt::Display));
        for l in wrap(F_INFO16, &trf("STR_READY_FACTS", &facts), TEXT_W) {
            s.put(g, F_INFO16, TEXT_X, y, &l, navy);
            y += 18.0;
        }
        if self.info.art.worlds.challenge(a.property, self.difficulty).is_some() && !self.sandbox_choice {
            for l in wrap(F_INFO14, tr("STR_READY_NO_MEDAL"), TEXT_W) {
                s.put(g, F_INFO14, TEXT_X, y + 4.0, &l, navy);
                y += 15.0;
            }
        }
        draw_button(g, s, PLAY, tr("STR_READY_PLAY"), true, self.hover == WORLD_READY_PLAY);
        draw_button(g, s, EMPTY, tr("STR_READY_EMPTY"), true, self.hover == WORLD_READY_EMPTY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world packs kept beside the code: each course can be read, has its holes open, belongs to its property and to no
    /// player, and wins no medal.
    #[test]
    fn the_shipped_courses_are_sound() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds");
        let mut n = 0;
        for w in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let at = w.path().display().to_string();
            let Ok(data) = std::fs::read(w.path().join(FILE)) else { continue };
            let s = read_save_bytes(&data, &at).unwrap();
            let toml = std::fs::read_to_string(w.path().join("data/properties.toml")).unwrap();
            let number = toml.lines().find_map(|l| l.strip_prefix("index = ")).and_then(|v| v.trim().parse::<usize>().ok());
            assert_eq!(s.land.as_ref().map(|l| l.slot.property), number, "{at}");
            let info = SaveInfo::of(&s);
            assert_eq!(info.holes.iter().map(|h| h.0).collect::<Vec<_>>(), (1..=9).collect::<Vec<_>>(), "{at}");
            assert!((33..=38).contains(&info.par) && info.yards > 2500, "{at}: par {}, {} yards", info.par, info.yards);
            assert!(s.club.game & sg_core::golfer::game::TOURNAMENT == 0 && s.club.next_hole == 10, "{at}");
            assert!(s.club.roster.is_empty() && s.club.awards == 0 && s.packs.is_none() && s.mods.is_none(), "{at}");
            assert!(s.extras.ready && s.extras.medal.is_none(), "{at}");
            assert!(s.employees.len() > 1 && s.employees.iter().skip(1).all(|e| e.post.is_some()), "{at}");
            n += 1;
        }
        println!("{n} ready-made courses");
    }

    #[test]
    fn only_the_list_s_own_names_stand_for_a_pack_s_course() {
        assert!(by_path(Path::new("Championship/Pebble Beach.sgch")).is_none());
        assert!(by_path(Path::new("Championship/@ready-made/alpine/Edelweiss Valley.sgch")).is_none());
        // (no pack is loaded here)
        assert!(by_path(Path::new("@ready-made/alpine/Edelweiss Valley.sgch")).is_none());
    }

    #[test]
    fn the_map_shows_the_land_the_club_owns() {
        let mut ty = vec![sg_core::land::T_OUT; 2500];
        for a in 7..43 {
            ty[a * 50 + 7..a * 50 + 41].fill(sg_core::land::T_ROUGH);
        }
        assert_eq!(property_part(50, &ty), (7, 6, 36));
        ty.fill(sg_core::land::T_ROUGH);
        assert_eq!(property_part(50, &ty), (0, 0, 50));
    }
}
