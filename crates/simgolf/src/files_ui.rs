//! The title's side screens, rebuilt on the game's own art (docs/DECODE_TITLE2.md 1, 2, 4 and 6, docs/DECODE_PICKAPRO.md):
//! Load Previous Game (also the championship course chooser and Pick A Pro, which share its layout and hit circles), Select a
//! Theme Pack and the credits; and the in-game Save dialog (docs/DECODE_MENUS.md 4).
//!
//! Positions, colours, hit circles and rules follow the decodes. The port's own parts: saves are this port's files
//! (`<save dir>/Saved Games/<name>.sgs`, championship courses and pros under `<save dir>/Championship`), so a row's preview reads
//! the port's save instead of the exe's course block; the left panel's oval shows the club emblem of the save's property (the
//! property to emblem table is DERIVED from the art); a mid-game visit does not need the exe's "While Browsing" save because
//! the preview never replaces the game in memory; only the port's own files can be deleted (the exe also deletes files on the
//! disc). Text sizes are ours (the exe's font object is hidden in the decompile).
//!
//! PLACEHOLDER: the OK button's tooltip word (a shared literal under five characters; "Load" here, as the task notes suggest),
//! the delete box's second option ("No, never mind."), the autosave label's punctuation, the Pick A Pro portrait when a pro
//! file carries no picture (a plain disc: the port cannot render faces from the face sprites yet), and which of the three
//! stored portraits Pick A Pro shows (the first).

use crate::app::*;
use crate::gfx::Gfx;
use crate::render::{oct_dist, Rect};
use crate::ui::{load_pcx, load_pcx_alpha, money, rgb, rgba, text_width, Image, Screen as Ui};
use miniquad::KeyCode;
use sg_core::assets::Rgba;
use sg_core::championship::ProFile;
use sg_core::lang::{tr, trf};
use std::path::{Path, PathBuf};

/// What the list screen lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListKind {
    /// Load Previous Game: the saved games.
    #[default]
    Load,
    /// Play a Championship, first step: courses saved for championship play ("Select Championship Course").
    Course,
    /// Play a Championship, second step: Pick A Pro.
    Pro,
}

/// The left panel of a saved game or course: what the exe reads from the previewed save.
#[derive(Clone, Debug, Default)]
pub struct SaveInfo {
    /// The course's map for the Save pictures extra: its side in cells and a colour per cell, rows first.
    pub map: (usize, Vec<[f32; 4]>),
    /// Shared by course code or file (share.rs): the course record is a challenge.
    pub shared: bool,
    /// Cheats were used in the game (the port's Cheats box, cheats_ui.rs): noted, and its record is no challenge.
    pub cheated: bool,
    /// Open holes: number, par, yards.
    pub holes: Vec<(usize, i32, i32)>,
    pub par: i32,
    pub yards: i32,
    pub cash: i64,
    pub fun: i32,
    /// Hundredths of a stroke.
    pub len: i32,
    pub acc: i32,
    pub img: i32,
    pub theme: String,
    pub designer: String,
    pub record: i32,
    pub property: Option<usize>,
}

impl SaveInfo {
    pub fn of(s: &SaveGame) -> SaveInfo {
        let holes: Vec<(usize, i32, i32)> =
            (1..19).filter_map(|h| s.club.holes.get(h).filter(|r| r.par != 0).map(|r| (h, r.par, r.length))).collect();
        let r = &s.club.ratings;
        let theme = if s.theme_pack.is_empty() { "Standard".to_string() } else { s.theme_pack.replace('_', " ") };
        SaveInfo {
            map: course_map(&s.terrain, s.land.as_ref()),
            shared: s.shared,
            cheated: s.club.cheated,
            par: holes.iter().map(|h| h.1).sum(),
            yards: holes.iter().map(|h| h.2).sum(),
            holes,
            cash: s.econ.cash as i64,
            fun: r.fun,
            len: r.len,
            acc: r.acc,
            img: r.img,
            theme,
            designer: s.club.roster.first().map(|p| p.name.clone()).unwrap_or_default(),
            record: s.club.top_rounds[0],
            property: s.land.as_ref().map(|l| l.slot.property),
        }
    }
}

#[derive(Default)]
pub struct FileList {
    pub kind: ListKind,
    pub files: Vec<PathBuf>,
    pub scroll: usize,
    pub sel: Option<usize>,
    /// Opened from a game in progress (System Functions, Shift+L): Cancel goes back to it.
    pub from_game: bool,
    pub info: Option<SaveInfo>,
    /// The pointer is on the paste button (share.rs).
    pub paste_lit: bool,
    /// The pointer is on the Load list's Import (1) or Export (2) button (the Course sharing extra; the port's own).
    pub file_lit: u8,
    /// The browser's file picker is open for Import a save file: its pick is polled each frame.
    pub picking: bool,
    pub pro: Option<ProFile>,
    portrait_px: Option<Rgba>,
    portrait: Option<Image>,
    /// The delete box, with its highlighted option.
    pub confirm: Option<usize>,
    /// 1 "Loading..." is on screen, 2 the load runs on the next frame.
    pub loading: u8,
    /// Play a Championship: the course chosen in the first step.
    pub course: Option<PathBuf>,
    /// The last click on a row: the row and the clock then (`double_click`; the port's own, issue #145).
    pub last_click: Option<(usize, f64)>,
}

/// The most seconds between the two clicks of a double-click on a row (a finger's two taps arrive as two clicks, touch.rs),
/// as the desktops' usual default.
pub const DOUBLE_CLICK_S: f64 = 0.5;

/// Whether a click on `row` at `now` (seconds) makes a double-click with the click before (`last`): the same row, soon
/// enough after (the port's own: a double-click on a save loads it, as selecting it and pressing the tick does; #145).
pub fn double_click(last: Option<(usize, f64)>, row: usize, now: f64) -> bool {
    last.is_some_and(|(r, t)| r == row && now >= t && now - t <= DOUBLE_CLICK_S)
}

pub struct Credits {
    pub lines: Vec<String>,
    /// Clock time of the first frame (negative until drawn), and seconds already run (the test hook starts part way).
    start: f64,
    preroll: f64,
    music: i32,
}

/// The art of the title's side screens, from the disc's Interface folder and game folder.
#[derive(Clone, Copy, Debug, Default)]
pub struct TitleArt {
    pub load: Image,
    pub load_mo: Image,
    pub pickapro: Image,
    pub themes: Image,
    pub themes_mo: Image,
    pub credits: Image,
    pub bink: Image,
    /// parklink.pcx and tropdesert.pcx (with their alpha pictures): the sixteen club emblems.
    pub emblems: [Image; 2],
}

impl TitleArt {
    pub fn load(g: &mut Gfx, app: &App) -> TitleArt {
        let i = |rel: &str| app.game_path(&format!("Interface/{rel}"));
        let alpha = |g: &mut Gfx, n: &str| load_pcx_alpha(g, &i(&format!("{n}.pcx")), &i(&format!("{n}_A.pcx"))).unwrap_or_default();
        TitleArt {
            load: load_pcx(g, &i("Title_LoadGame.pcx"), false, None).unwrap_or_default(),
            load_mo: load_pcx(g, &i("Title_LoadGame_MO.pcx"), true, None).unwrap_or_default(),
            pickapro: load_pcx(g, &i("Title_Pickapro.pcx"), false, None).unwrap_or_default(),
            themes: load_pcx(g, &i("Title_ThemePacks.pcx"), false, None).unwrap_or_default(),
            themes_mo: load_pcx(g, &i("Title_ThemePacks_MO.pcx"), true, None).unwrap_or_default(),
            credits: load_pcx(g, &app.game_path("creditsbckgrd.pcx"), false, None).unwrap_or_default(),
            bink: load_pcx(g, &app.game_path("bink64.pcx"), false, None).unwrap_or_default(),
            emblems: [alpha(g, "parklink"), alpha(g, "tropdesert")],
        }
    }
}

/// The title's side screens and the Save dialog.
#[derive(Default)]
pub struct TitleScreens {
    pub files: Option<FileList>,
    /// Theme Packs: the folders under Themes and which of the five kinds of file each holds.
    pub themes: Vec<(String, [bool; 5])>,
    pub credits: Option<Credits>,
    /// The name being typed in the Save dialog, while it is open.
    pub save_name: Option<String>,
    /// The Save dialog was opened by the retirement question's "I'd like to save this game first.": whether it saves or
    /// is cancelled, the game then quits (the main loop's quit exit runs straight after 0x405b10 returns).
    pub quit_after_save: bool,
    /// Play a Championship was chosen: the difficulty box leads to the course chooser instead of the property chooser.
    pub champ_pending: bool,
    pub art: TitleArt,
    hover_last: i32,
    hover_frames: u32,
}

impl TitleScreens {
    pub fn over_game(&self) -> bool {
        self.files.as_ref().is_some_and(|f| f.from_game)
    }
}

/// Where the Save dialog writes and Load Previous Game reads.
/// settings.json's key for the theme pack chosen last (docs/FIXES.md 17).
const THEME_PACK_KEY: &str = "theme_pack";

/// At start up, with "Fix the original game's bugs" on: the theme pack chosen last, when its folder is still under Themes
/// (the original went back to Standard each time the game started: docs/FIXES.md 17). Empty is Standard.
pub fn remembered_theme_pack(save_dir: &Path, game_dir: &Path) -> String {
    if !crate::enhanced::fix_bugs() {
        return String::new();
    }
    let v = crate::settings_file::read_in(save_dir);
    v[THEME_PACK_KEY]
        .as_str()
        .filter(|p| !p.is_empty() && !p.contains(['/', '\\', '.']))
        .filter(|p| sg_core::fsutil::is_dir(&sg_core::fsutil::resolve(game_dir, &format!("Themes/{p}"))))
        .unwrap_or_default()
        .to_string()
}

/// Keeps the chosen theme pack in settings.json for the next start (its other keys kept; Standard removes the key).
fn remember_theme_pack(save_dir: &Path, pack: &str) {
    let mut v = crate::settings_file::read_in(save_dir);
    if pack.is_empty() {
        if let Some(o) = v.as_object_mut() {
            o.remove(THEME_PACK_KEY);
        }
    } else {
        v[THEME_PACK_KEY] = serde_json::Value::from(pack);
    }
    crate::settings_file::write_in(save_dir, &v);
}

pub fn saved_games_dir() -> PathBuf {
    save_dir().join("Saved Games")
}

/// 15-bit exe colour to RGBA.
fn c15(v: u32) -> [f32; 4] {
    rgb(((v >> 10) & 31) as f32 / 31.0, ((v >> 5) & 31) as f32 / 31.0, (v & 31) as f32 / 31.0)
}
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// The title screens' fonts by the size asked: the screens' titles in Klepto ITC 24 (0x519a40: Load Previous Game, Pick A
/// Pro, the championship chooser; 0x821020 for the credits), the theme screen's in Klepto 18 (0x51a028), and every other
/// line in Manual SSi 15 (0x51b360, selected after each title).
fn font(size: f32) -> crate::ui::Fnt {
    if size >= 20.0 {
        crate::ui::F_KLEPTO24
    } else if size >= 18.0 {
        crate::ui::F_KLEPTO18
    } else {
        crate::ui::F_MANUAL15
    }
}

/// Text placed by its top, as the exe's calls place it.
fn top(s: &Ui, g: &mut Gfx, x: f32, y: f32, t: &str, size: f32, c: [f32; 4]) {
    s.put(g, font(size), x, y, t, c);
}
fn top_c(s: &Ui, g: &mut Gfx, x: f32, y: f32, t: &str, size: f32, c: [f32; 4]) {
    s.put_centered(g, font(size), x, y, t, c);
}

/// The Course sharing extra's *Paste a course code* button on the championship course list (share.rs).
const PASTE_RECT: Rect = Rect::new(414.0, 520.0, 176.0, 36.0);

/// The Import and export saved games extra's *Import a save file...* and *Export this save...* buttons on Load Previous
/// Game, where the course list has its paste button (the port's own: saved games to and from files the player keeps,
/// issue #49).
const IMPORT_RECT: Rect = Rect::new(414.0, 500.0, 176.0, 28.0);
const EXPORT_RECT: Rect = Rect::new(414.0, 534.0, 176.0, 28.0);

/// Whether Load Previous Game shows the Import and Export buttons: with the Import and export saved games extra (up to
/// 0.4.9 part of Course sharing), where the player can reach the files (not on Android, whose save folder is the app's
/// own).
fn file_buttons(kind: ListKind) -> bool {
    kind == ListKind::Load && crate::extras::save_files() && !cfg!(target_os = "android")
}

/// The Save pictures extra's map of a course: one cell per tile (a cell per 2 x 2 tiles, or more, on large maps), coloured
/// by the tile's terrain, paths over it, and the land the club does not own darker.
fn course_map(t: &sg_core::terrain::Terrain, land: Option<&sg_core::land::Land>) -> (usize, Vec<[f32; 4]>) {
    use sg_core::terrain::*;
    let (w, h) = (t.w.max(1) as usize, t.h.max(1) as usize);
    let step = w.max(h).div_ceil(100);
    let side = w.max(h).div_ceil(step);
    let mut v = vec![[0.0; 4]; side * side];
    for cy in 0..side {
        for cx in 0..side {
            let (x, y) = (cx * step, cy * step);
            if x >= w || y >= h {
                continue;
            }
            let i = y * w + x;
            let ty = t.ty.get(i).copied().unwrap_or(TT_ROUGH);
            let c = match ty {
                _ if t.path_kind.get(i).is_some_and(|&p| p != 0) => [0.85, 0.8, 0.65],
                TT_TEE => [0.45, 0.85, 0.4],
                TT_PUTTING_GREEN | TT_TRICKY_GREEN => [0.5, 0.95, 0.45],
                TT_FAIRWAY | TT_FIRM_FAIRWAY => [0.4, 0.75, 0.3],
                TT_ROUGH => [0.28, 0.55, 0.22],
                TT_DEEP_ROUGH | TT_OVERGROWTH | TT_OVERGROWTH2 | TT_BRUSH | TT_MARSH => [0.22, 0.42, 0.18],
                TT_WOODS => [0.1, 0.3, 0.12],
                TT_SAND | TT_GRASSY_SAND | TT_POT_SAND_BUNKER | TT_SAND_BUNKER1 | TT_ZEN_SAND => [0.93, 0.87, 0.65],
                TT_WATER_SHALLOW | TT_WATER_MIDDLE | TT_WATER_DEEP | TT_WATER_SHALLOW_DESERT => [0.25, 0.45, 0.85],
                TT_BUILDING => [0.75, 0.3, 0.25],
                TT_ROCK | TT_CLIFF | TT_RAVINE => [0.5, 0.48, 0.45],
                TT_FLOWER_BED => [0.9, 0.5, 0.7],
                _ => [0.3, 0.5, 0.25],
            };
            let out = land.is_some_and(|l| l.ty.get(i) == Some(&sg_core::land::T_OUT));
            let k = if out { 0.45 } else { 1.0 };
            v[cy * side + cx] = [c[0] * k, c[1] * k, c[2] * k, 1.0];
        }
    }
    (side, v)
}

/// A row's name: the file name without its extension; names starting with '&' are autosaves (the port's own two older
/// autosaves and the quick save have names of their own, autosave.rs and comfort.rs).
pub fn row_name(p: &Path) -> String {
    // a backup (the Saves newest first extra, backups.rs)
    if let Some((name, n)) = crate::backups::backup_of(p) {
        return trf("STR_FILES_BACKUP", &[("NAME", &name), ("N", &n)]);
    }
    let n = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match n.as_str() {
        "&Latest-2" => return tr("STR_FILES_AUTOSAVE_2").to_string(),
        "&Latest-3" => return tr("STR_FILES_AUTOSAVE_3").to_string(),
        "&Quick" => return tr("STR_FILES_QUICK").to_string(),
        _ => {}
    }
    match n.strip_prefix('&') {
        Some(rest) => trf("STR_FILES_AUTOSAVE", &[("NAME", &rest)]),
        None => n,
    }
}

/// Files of a folder with an extension, without the exe's skipped names, sorted without regard to case.
fn list(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = sg_core::fsutil::list_dir(dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)))
        .filter(|p| p.file_name().map(|n| n.to_string_lossy()).is_some_and(|n| !n.contains("Shadow") && !n.contains("While Browsing")))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    order_autosaves(&mut v);
    v
}

/// The port's own: the kept autosaves (autosave.rs) newest first, together where the first of them sorted
/// ("&Latest-2.sgs" sorts before "&Latest.sgs" by name).
fn order_autosaves(v: &mut Vec<PathBuf>) {
    let at = |p: &PathBuf| p.file_name().and_then(|n| crate::autosave::KEPT.iter().position(|k| n.eq_ignore_ascii_case(*k)));
    let Some(first) = v.iter().position(|p| at(p).is_some()) else { return };
    let mut kept: Vec<PathBuf> = v.iter().filter(|p| at(p).is_some()).cloned().collect();
    kept.sort_by_key(|p| at(p));
    v.retain(|p| at(p).is_none());
    v.splice(first..first, kept);
}

// The list screen's buttons (index = the exe's button number): centre, radius, the art's cut (top-left), its size, tooltip.
const BUTTONS: [(f32, f32, f32, f32, f32, f32, f32); 5] = [
    (633.0, 555.0, 26.0, 600.0, 520.0, 70.0, 70.0),
    (769.0, 556.0, 24.0, 740.0, 530.0, 60.0, 60.0),
    (784.0, 120.0, 20.0, 778.0, 100.0, 22.0, 40.0),
    (784.0, 400.0, 20.0, 778.0, 380.0, 22.0, 40.0),
    (704.0, 555.0, 23.0, 670.0, 520.0, 70.0, 70.0),
];
const OK_TIP: &str = "STR_FILES_LOAD";
const TIPS: [&str; 5] = [OK_TIP, "STR_FILES_CANCEL", "", "", "STR_FILES_DELETE"];
const ROWS: usize = 16;

fn list_hit(vx: f32, vy: f32) -> i32 {
    BUTTONS.iter().position(|b| oct_dist(vx - b.0, vy - b.1) < b.2).map(|i| i as i32).unwrap_or(-1)
}

const THEME_HEADS: [&str; 5] =
    ["STR_THEMES_STORIES", "STR_THEMES_CHARACTERS", "STR_THEMES_CELEBRITIES", "STR_THEMES_PRO_GOLFERS", "STR_THEMES_COURSES"];
fn theme_hit(vx: f32, vy: f32) -> i32 {
    if oct_dist(vx - 615.0, vy - 555.0) < 26.0 {
        0
    } else if oct_dist(vx - 749.0, vy - 556.0) < 24.0 {
        1
    } else {
        -1
    }
}

/// Pick A Pro's ten skill rows (docs/DECODE_PICKAPRO.md 1).
const PRO_SKILLS: [&str; 10] = [
    "STR_SKILL_POWER_HITTER",
    "STR_SKILL_LONG_DRIVER",
    "STR_SKILL_ACCURATE_DRIVER",
    "STR_SKILL_ACCURATE_IRONS",
    "STR_SKILL_ACCURATE_PUTTER",
    "STR_SKILL_DRAW_SHOT_R_TO_L",
    "STR_SKILL_FADE_SHOT_L_TO_R",
    "STR_SKILL_HIGH_BACKSPIN",
    "STR_SKILL_RECOVERY",
    "STR_SKILL_LUCK",
];

/// Club emblem of each property: (sheet 0 parklink / 1 tropdesert, cut). DERIVED from the art and real screenshots.
pub(crate) const EMBLEM: [(usize, usize); 16] =
    [(0, 1), (1, 4), (0, 3), (1, 3), (1, 0), (1, 7), (1, 6), (0, 0), (0, 7), (0, 2), (0, 6), (0, 4), (0, 5), (1, 2), (1, 5), (1, 1)];

const CONFIRM_TOP: f32 = 100.0;
const CONFIRM_PITCH: f32 = 24.0;

/// The delete box (the generic yes/no popup at (400, 100)): its lines and rectangle.
fn confirm_box(name: &str) -> ([String; 3], (f32, f32, f32, f32)) {
    let lines = [trf("STR_FILES_DELETE_QUESTION", &[("NAME", &name)]), tr("STR_FILES_DELETE_YES").into(), tr("STR_FILES_DELETE_NO").into()];
    let w = lines.iter().map(|l| text_width(l.trim(), 15.0)).fold(0.0, f32::max) + 49.0 + 30.0;
    let h = (lines.len() as f32 * 3.0 + 3.0) * 8.0;
    (lines, (400.0 - w / 2.0, CONFIRM_TOP, w, h))
}

impl App {
    /// Opens Load Previous Game (kind Load), or a championship chooser.
    pub fn open_files(&mut self, kind: ListKind, from_game: bool) {
        let files = match kind {
            ListKind::Load => {
                // the original SimGolf's saved games put in the folder become games of the port's own (share.rs)
                self.import_original_folder();
                let mut v = list(&saved_games_dir(), "sgs");
                // the single save of earlier versions of the port
                if sg_core::fsutil::exists(self.game_file()) {
                    v.push(self.game_file());
                }
                // the Saves newest first extra: by date, then the backups (backups.rs)
                if crate::extras::save_newest() {
                    let dir = saved_games_dir();
                    v = crate::backups::order(v, crate::backups::list(&dir), &crate::backups::index(&dir));
                }
                v
            }
            ListKind::Course => {
                let mut v = list(&self.championship_dir(), crate::champ_ui::COURSE_EXT);
                v.extend(crate::ready_ui::championship_courses());
                v
            }
            ListKind::Pro => {
                let mut v = list(&self.championship_dir(), "pro");
                v.extend(list(&self.game_path("Themes/Championship"), "pro"));
                v
            }
        };
        let course = self.title.files.take().and_then(|f| f.course);
        self.title.files = Some(FileList { kind, files, from_game, course, ..Default::default() });
        self.screen = Screen::Files;
        self.hover = -1;
    }

    /// Picks a theme pack on Select a Theme Pack (empty: Standard) and remembers it for the next start.
    fn choose_theme_pack(&mut self, pack: String) {
        // (unit tests leave the player's settings alone)
        if !cfg!(test) {
            remember_theme_pack(&crate::app::save_dir(), &pack);
        }
        self.theme_pack = pack;
    }

    /// Select a Theme Pack (0x4725b0): the folders under Themes, without names holding a dot and without Championship.
    pub fn open_themes(&mut self) {
        let root = self.game_path("Themes");
        let mut v: Vec<(String, [bool; 5])> = sg_core::fsutil::list_dir(&root)
            .into_iter()
            .filter(|p| sg_core::fsutil::is_dir(p))
            .filter_map(|p| {
                let n = p.file_name()?.to_string_lossy().into_owned();
                if n.contains('.') || n.eq_ignore_ascii_case("Championship") {
                    return None;
                }
                let files: Vec<String> = sg_core::fsutil::list_dir(&p)
                    .iter()
                    .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().to_lowercase()))
                    .collect();
                let ext = |e: &str| files.iter().any(|f| f.ends_with(e));
                let has = |n: &str| files.iter().any(|f| f == n);
                Some((n, [ext(".txt"), ext(".chr"), has("celebrities.dta"), has("progolfers.dta"), ext(".cse")]))
            })
            .collect();
        v.sort_by_key(|t| t.0.to_lowercase());
        self.title.themes = v;
        self.screen = Screen::Themes;
        self.hover = -1;
    }

    /// The credits (0x44b9c0): the lines of credits.txt after "#CREDITS" up to the next '#' line.
    pub fn open_credits(&mut self) {
        let text = sg_core::fsutil::read_file(self.game_path("credits.txt")).map(|d| sg_core::formats::latin1(&d)).unwrap_or_default();
        let lines: Vec<String> = text
            .lines()
            .map(|l| l.trim_end().to_string())
            .skip_while(|l| l != "#CREDITS")
            .skip(1)
            .take_while(|l| !l.starts_with('#'))
            .take(512)
            .collect();
        if let Some(m) = self.mixer.clone() {
            if self.title_music >= 0 {
                m.fade_out(self.title_music, 500);
            }
        }
        // DERIVED: credit.wav is registered by the exe but its trigger is not found; it plays with the screen
        let music = self.snd("Music/Credit.wav", 0.8, false);
        self.title.credits = Some(Credits { lines, start: -1.0, preroll: 0.0, music });
        self.screen = Screen::Credits;
        self.hover = -1;
    }

    fn close_credits(&mut self) {
        if let Some(c) = self.title.credits.take() {
            if let (Some(m), true) = (&self.mixer, c.music >= 0) {
                m.fade_out(c.music, 500);
            }
        }
        self.screen = Screen::Menu;
        self.hover = -1;
    }

    /// The --screen test hook for these screens (`in_game`: over a game in progress). Returns false for other names.
    pub fn test_title_screen(&mut self, name: &str, in_game: bool) -> bool {
        match name {
            "load" => self.open_files(ListKind::Load, in_game),
            "champ" => self.open_files(ListKind::Course, false),
            "pickapro" => self.open_files(ListKind::Pro, false),
            "themes" => self.open_themes(),
            "credits" => {
                self.open_credits();
                if let Some(c) = self.title.credits.as_mut() {
                    c.preroll = 12.0;
                }
            }
            "save" => self.open_save(),
            _ => return false,
        }
        // SG_HOVER, and SG_SELECT picks a row, for stills of the hover art, tooltips and the left panel
        if let Some(h) = std::env::var("SG_HOVER").ok().and_then(|v| v.parse().ok()) {
            self.hover = h;
            self.title.hover_last = h;
            self.title.hover_frames = 30;
        }
        if let Some(r) = std::env::var("SG_SELECT").ok().and_then(|v| v.parse::<usize>().ok()) {
            self.select_row(r);
        }
        // SG_CONFIRM opens the delete box over the selected row
        if let Some(f) = self.title.files.as_mut().filter(|f| f.sel.is_some() && std::env::var_os("SG_CONFIRM").is_some()) {
            f.confirm = Some(0);
        }
        true
    }

    /// Chooses a row and loads it, as a click on it and the tick do (backups.rs's Continue).
    pub fn files_select_and_load(&mut self, row: usize) {
        self.select_row(row);
        if let Some(f) = self.title.files.as_mut().filter(|f| f.sel == Some(row)) {
            f.loading = 1;
        }
    }

    fn select_row(&mut self, row: usize) {
        let Some(f) = self.title.files.as_mut() else { return };
        if row >= f.files.len() {
            f.sel = None;
            f.info = None;
            f.pro = None;
            return;
        }
        f.sel = Some(row);
        let path = f.files[row].clone();
        match f.kind {
            ListKind::Load | ListKind::Course => f.info = read_save(&path).ok().map(|s| SaveInfo::of(&s)),
            ListKind::Pro => {
                let bytes = sg_core::fsutil::read_file(&path);
                f.pro = bytes.as_deref().and_then(sg_core::championship::parse_pro);
                // a head byte of 20 or more is the file's own portrait (0x437fa0)
                let rel = path.strip_prefix(&self.game_dir).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                if let Some(p) = f.pro.as_mut().filter(|p| p.person.head_index(0) > 0x13) {
                    p.person.portrait = Some(rel);
                }
                f.portrait_px = bytes.and_then(|b| sg_core::formats::parse_character(&b).ok()).and_then(|c| c.portraits.into_iter().next());
                // the portraits' background is the art's magenta key
                if let Some(px) = f.portrait_px.as_mut() {
                    for p in px.px.as_chunks_mut::<4>().0 {
                        if p[0] == 255 && p[1] == 0 && p[2] == 255 {
                            p[3] = 0;
                        }
                    }
                }
                f.portrait = None;
            }
        }
    }

    fn files_cancel(&mut self) {
        let from_game = self.title.over_game();
        self.title.files = None;
        self.screen = if from_game { Screen::Play } else { Screen::Menu };
        self.hover = -1;
    }

    /// The OK button's work, a frame after "Loading..." went up.
    fn files_ok(&mut self, g: &mut Gfx) {
        let Some(f) = self.title.files.as_mut() else { return };
        let Some(path) = f.sel.and_then(|i| f.files.get(i)).cloned() else { return self.files_cancel() };
        let (kind, course, pro) = (f.kind, f.course.clone(), f.pro.clone());
        match kind {
            // a game saved with other content packs asks first (content_profiles.rs)
            ListKind::Load if self.save_packs_question(&path) => {
                if let Some(f) = self.title.files.as_mut() {
                    f.loading = 0;
                }
            }
            ListKind::Load => match self.load_game(g, &path) {
                Ok(()) => {
                    println!("loaded game {}", path.display());
                    self.title.files = None;
                }
                Err(e) => {
                    if let Some(f) = self.title.files.as_mut() {
                        f.loading = 0;
                    }
                    self.show_toast(&trf("STR_TOAST_COULD_NOT_LOAD_GAME", &[("ERROR", &e)]));
                }
            },
            ListKind::Course => {
                if let Some(f) = self.title.files.as_mut() {
                    f.course = Some(path);
                }
                self.open_files(ListKind::Pro, false);
            }
            ListKind::Pro => {
                self.title.files = None;
                self.screen = Screen::Menu;
                if std::mem::take(&mut self.tour.pending) {
                    if let Some(pro) = pro {
                        self.open_tour(pro);
                    }
                } else if let (Some(course), Some(pro)) = (course, pro) {
                    if let Err(e) = self.start_championship(g, &course, &pro) {
                        self.show_toast(&trf("STR_TOAST_COULD_NOT_LOAD_COURSE", &[("ERROR", &e)]));
                        self.screen = Screen::Menu;
                    }
                }
            }
        }
    }

    /// Pointer over the side screens: hover lights the buttons, a click acts.
    pub fn title_pointer(&mut self, vx: f32, vy: f32, click: bool) {
        match self.screen {
            Screen::Files => self.files_pointer(vx, vy, click),
            Screen::Themes => self.themes_pointer(vx, vy, click),
            Screen::Credits if click => self.close_credits(),
            _ => {}
        }
    }

    pub fn title_key(&mut self, k: KeyCode) {
        match self.screen {
            Screen::Files => {
                let Some(f) = self.title.files.as_mut() else { return };
                if f.loading != 0 {
                    return;
                }
                if let Some(o) = f.confirm.as_mut() {
                    match k {
                        KeyCode::Up | KeyCode::Down => *o ^= 1,
                        KeyCode::Enter | KeyCode::KpEnter | KeyCode::Space => {
                            let yes = *o == 0;
                            self.confirm_done(yes);
                        }
                        KeyCode::Escape => f.confirm = None,
                        _ => {}
                    }
                } else if k == KeyCode::Escape {
                    self.files_cancel();
                }
            }
            // a key leaves Theme Packs with the Standard pack
            Screen::Themes => {
                self.choose_theme_pack(String::new());
                self.screen = Screen::Menu;
                self.hover = -1;
            }
            Screen::Credits => self.close_credits(),
            _ => {}
        }
    }

    fn confirm_done(&mut self, yes: bool) {
        let Some(f) = self.title.files.as_mut() else { return };
        f.confirm = None;
        let (kind, from_game, course) = (f.kind, f.from_game, f.course.clone());
        let Some(path) = f.sel.and_then(|i| f.files.get(i)).cloned() else { return };
        if !yes {
            return;
        }
        // only the port's own files: the original's disc files are left alone
        let ours = path.parent().is_some_and(|d| d == saved_games_dir() || d == self.championship_dir()) || path == self.game_file();
        if !ours || !sg_core::fsutil::remove_file(&path) {
            self.ui_sound(0x18);
            return;
        }
        self.open_files(kind, from_game);
        if let Some(f) = self.title.files.as_mut() {
            f.course = course;
        }
    }

    fn files_pointer(&mut self, vx: f32, vy: f32, click: bool) {
        let Some(f) = self.title.files.as_mut() else { return };
        if f.loading != 0 {
            return;
        }
        if let Some(o) = f.confirm.as_mut() {
            let name = f.sel.and_then(|i| f.files.get(i)).map(|p| row_name(p)).unwrap_or_default();
            let (_, (x, y, w, _)) = confirm_box(&name);
            let row = |k: usize| y + 26.0 + CONFIRM_PITCH * (k + 1) as f32;
            let hit = (0..2).find(|&k| vx >= x && vx < x + w && vy >= row(k) - 17.0 && vy < row(k) - 17.0 + CONFIRM_PITCH);
            if let Some(k) = hit {
                *o = k;
            }
            if click {
                match hit {
                    Some(k) => self.confirm_done(k == 0),
                    None => f.confirm = None,
                }
            }
            return;
        }
        // the Course sharing extra's paste button on the championship course list (share.rs)
        if f.kind == ListKind::Course && crate::extras::sharing() && PASTE_RECT.has(vx, vy) {
            f.paste_lit = true;
            if click {
                self.paste_course();
            }
            return;
        }
        f.paste_lit = false;
        // the Course sharing extra's Import and Export buttons on Load Previous Game
        f.file_lit = 0;
        if file_buttons(f.kind) && (IMPORT_RECT.has(vx, vy) || EXPORT_RECT.has(vx, vy)) {
            let import = IMPORT_RECT.has(vx, vy);
            let sel = f.sel.and_then(|i| f.files.get(i)).cloned();
            if import || sel.is_some() {
                f.file_lit = if import { 1 } else { 2 };
            }
            self.hover = -1;
            if click {
                match sel {
                    _ if import => self.pick_save_file(),
                    Some(p) => self.export_save_file(&p),
                    None => {}
                }
            }
            return;
        }
        let hit = list_hit(vx, vy);
        self.hover = hit;
        if !click {
            return;
        }
        let n = f.files.len();
        match hit {
            0 if f.sel.is_some() => {
                f.loading = 1;
            }
            0 | 1 => self.files_cancel(),
            2 => f.scroll = f.scroll.saturating_sub(4),
            3 => f.scroll = (f.scroll + 4).min(n.saturating_sub(ROWS)),
            4 if f.sel.is_some() => f.confirm = Some(0),
            4 => {}
            _ if vx > 320.0 && vy > 115.0 => {
                let row = ((vy - 116.0) / 16.0) as usize + f.scroll;
                let now = crate::app::now();
                let again = double_click(f.last_click, row, now) && row < n;
                f.last_click = if again { None } else { Some((row, now)) };
                self.select_row(row);
                // a double-click (or a finger's double tap) on a row: what the tick does with it selected (#145)
                if let Some(f) = self.title.files.as_mut().filter(|f| again && f.sel == Some(row)) {
                    f.loading = 1;
                }
            }
            _ => {}
        }
    }

    fn themes_pointer(&mut self, vx: f32, vy: f32, click: bool) {
        let hit = theme_hit(vx, vy);
        self.hover = hit;
        if !click {
            return;
        }
        match hit {
            0 => self.screen = Screen::Menu,
            1 => {
                self.choose_theme_pack(String::new());
                self.screen = Screen::Menu;
            }
            _ => {
                let row = ((vy - 91.0) / 32.0).floor() as i32;
                if vy >= 91.0 && vx > 72.0 && vx < 752.0 && row >= 0 {
                    if let Some((folder, _)) = self.title.themes.get(row as usize) {
                        let folder = folder.clone();
                        self.choose_theme_pack(folder);
                    }
                }
            }
        }
        if self.screen == Screen::Menu {
            self.hover = -1;
        }
    }

    /// Draws Load Previous Game, Theme Packs or the credits.
    pub fn draw_title_screen(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        if self.hover == self.title.hover_last {
            // the exe's frames, counted on the clock (exe_steps), not ours
            self.title.hover_frames = self.title.hover_frames.saturating_add(self.exe_steps);
        } else {
            self.title.hover_last = self.hover;
            self.title.hover_frames = 0;
        }
        match self.screen {
            Screen::Files => self.draw_files(g, &s),
            Screen::Themes => self.draw_themes(g, &s),
            Screen::Credits => self.draw_credits(g, &s),
            _ => {}
        }
        g.flush();
    }

    fn draw_files(&mut self, g: &mut Gfx, s: &Ui) {
        let Some(mut f) = self.title.files.take() else { return };
        if let Some(px) = f.portrait_px.take() {
            if let Some(old) = f.portrait.and_then(|i| i.tex) {
                g.ctx.delete_texture(old);
            }
            f.portrait = Some(Image { tex: Some(g.texture(&px, false)), w: px.w as f32, h: px.h as f32 });
        }
        let art = self.title.art;
        let pro = f.kind == ListKind::Pro;
        s.image(g, if pro { &art.pickapro } else { &art.load }, 0.0, 0.0);
        let sel = f.sel.filter(|&i| i < f.files.len());
        if sel.is_none() {
            // OK and Delete greyed
            s.image_part(g, &art.load_mo, 600.0, 520.0, 600.0, 435.0, 70.0, 70.0);
            s.image_part(g, &art.load_mo, 670.0, 520.0, 670.0, 435.0, 70.0, 70.0);
        }
        if let Some(b) = BUTTONS.get(self.hover.max(0) as usize).filter(|_| self.hover >= 0 && f.confirm.is_none()) {
            if sel.is_some() || !matches!(self.hover, 0 | 4) {
                s.image_part(g, &art.load_mo, b.3, b.4, b.3, b.4, b.5, b.6);
            }
        }
        let title = match f.kind {
            ListKind::Load => tr("STR_FILES_LOAD_TITLE"),
            ListKind::Course => tr("STR_FILES_CHAMP_TITLE"),
            ListKind::Pro => tr("STR_FILES_PRO_TITLE"),
        };
        // a longer title (a translation) is fitted over the list, on the free set to its plate (ui.rs fit_line; issue #164)
        let room = if self.on_free_set() { 340.0 } else { crate::ui::TITLE_ROOM };
        s.put_centered_fit(g, font(24.0), 504.0, 42.0, room, title, BLACK);
        let n = f.files.len();
        // the Saves newest first extra: how long ago each was saved, at the row's right (backups.rs)
        let ages = crate::extras::save_newest() && f.kind == ListKind::Load;
        let idx = if ages { crate::backups::index(&saved_games_dir()) } else { Default::default() };
        let now = miniquad::date::now();
        for r in 0..ROWS.min(n.saturating_sub(f.scroll)) {
            let i = f.scroll + r;
            let y = 116.0 + 16.0 * r as f32;
            let on = sel == Some(i);
            if on {
                s.fill(g, 310.0, y - 1.0, 456.0, 15.0, c15(if pro { 0x1284 } else { 0x7b20 }));
            }
            // a name longer than the row (a long save name, or a translated autosave's) is fitted (ui.rs fit_line)
            let ink = if on && pro { WHITE } else { BLACK };
            match ages.then(|| crate::backups::saved_at(&f.files[i], &idx)).flatten() {
                Some(t) => {
                    s.put_fit(g, font(13.0), 320.0, y, 320.0, &row_name(&f.files[i]), ink);
                    s.put_right(g, font(12.0), 760.0, y + 1.0, &crate::backups::age_words(now, t), if on { ink } else { c15(0x4210) });
                }
                None => s.put_fit(g, font(13.0), 320.0, y, 440.0, &row_name(&f.files[i]), ink),
            }
        }
        if n > f.scroll + ROWS {
            top(s, g, 320.0, 372.0, tr("STR_FILES_MORE"), 13.0, BLACK);
        }
        if n == 0 && f.kind == ListKind::Course {
            // the port's hint: no course ships with the game (wrapped to the list's width, which ends at the scroll bar)
            for (i, l) in crate::extras::wrap(font(13.0), tr("STR_FILES_NO_CHAMP_COURSE"), 440.0).iter().take(2).enumerate() {
                top(s, g, 320.0, 116.0 + 16.0 * i as f32, l, 13.0, c15(0x4210));
            }
        }
        if n > 0 {
            let h = (16.0 * 228.0 / n as f32).clamp(4.0, 228.0);
            s.fill(g, 781.0, 147.0 + f.scroll as f32 * 228.0 / n as f32, 6.0, h, WHITE);
        }
        if sel.is_some() {
            if pro {
                self.draw_pro_panel(g, s, &f);
            } else if let Some(info) = &f.info {
                self.draw_save_panel(g, s, info);
            }
        }
        // a button's word after the pointer rests on it for 30 frames
        if self.title.hover_frames >= 30 && f.confirm.is_none() {
            if let (Some(b), Some(tip)) = (BUTTONS.get(self.hover.max(0) as usize), TIPS.get(self.hover.max(0) as usize)) {
                let tip = if pro && self.hover == 0 { tr("STR_OK") } else { tr(tip) };
                if self.hover >= 0 && !tip.is_empty() && (sel.is_some() || !matches!(self.hover, 0 | 4)) {
                    s.fill(g, b.3 + 6.0, b.4 + 14.0, 48.0, 16.0, rgba(0.08, 0.08, 0.12, 0.9));
                    top_c(s, g, b.3 + 30.0, b.4 + 16.0, tip, 11.0, WHITE);
                }
            }
        }
        if f.loading != 0 {
            if pro {
                top(s, g, 388.0, 472.0, tr("STR_FILES_LOADING"), 14.0, WHITE);
            } else {
                top(s, g, 550.0, 456.0, tr("STR_FILES_LOADING"), 14.0, c15(0x7b20));
            }
        }
        if let (Some(o), Some(i)) = (f.confirm, sel) {
            let (lines, (x, y, w, h)) = confirm_box(&row_name(&f.files[i]));
            let free = crate::glass_ui::active();
            if free {
                crate::glass_ui::dialog(g, s, x, y, w, h, 34.0);
            } else {
                s.fill(g, x - 3.0, y - 3.0, w + 6.0, h + 6.0, rgba(0.55, 0.55, 0.85, 0.95));
                s.fill(g, x, y, w, h, rgba(0.92, 0.92, 1.0, 0.97));
            }
            for (k, l) in lines.iter().enumerate() {
                let ly = y + 26.0 + CONFIRM_PITCH * k as f32;
                if k == 0 {
                    let ink = if free { crate::glass_ui::HEAD } else { rgb(0.15, 0.1, 0.4) };
                    s.text_centered(g, x + w / 2.0, ly, l, 16.0, ink);
                } else {
                    if k - 1 == o {
                        if free {
                            crate::glass_ui::capsule(g, s, x + 8.0, ly - 17.0, w - 16.0, CONFIRM_PITCH - 2.0, [1.0, 0.86, 0.38, 1.0]);
                        } else {
                            s.fill(g, x + 8.0, ly - 17.0, w - 16.0, CONFIRM_PITCH - 2.0, rgba(0.98, 0.85, 0.2, 0.9));
                        }
                    }
                    s.text(g, x + 36.0, ly, l.trim(), 15.0, rgb(0.08, 0.08, 0.25));
                }
            }
        }
        if file_buttons(f.kind) {
            for (k, r, label) in [(1, IMPORT_RECT, "STR_FILES_IMPORT_SAVE"), (2, EXPORT_RECT, "STR_FILES_EXPORT_SAVE")] {
                let on = k == 1 || sel.is_some();
                if crate::glass_ui::active() {
                    crate::glass_ui::button(g, s, r.x, r.y, r.w, r.h, on, f.file_lit == k);
                } else {
                    let fill = if f.file_lit == k { rgba(0.15, 0.2, 0.45, 0.95) } else { rgba(0.08, 0.1, 0.3, 0.85) };
                    s.fill(g, r.x, r.y, r.w, r.h, fill);
                }
                let ink = match (on, crate::glass_ui::active()) {
                    (true, true) => crate::glass_ui::INK,
                    (false, true) => crate::glass_ui::DIM_INK,
                    (true, false) => rgb(1.0, 1.0, 1.0),
                    (false, false) => rgb(0.5, 0.5, 0.6),
                };
                s.text_centered(g, r.x + r.w / 2.0, r.y + 19.0, tr(label), 14.0, ink);
            }
        }
        if f.kind == ListKind::Course && crate::extras::sharing() {
            let r = PASTE_RECT;
            if crate::glass_ui::active() {
                crate::glass_ui::button(g, s, r.x, r.y, r.w, r.h, true, f.paste_lit);
            } else {
                s.fill(g, r.x, r.y, r.w, r.h, if f.paste_lit { rgba(0.15, 0.2, 0.45, 0.95) } else { rgba(0.08, 0.1, 0.3, 0.85) });
            }
            let ink = if crate::glass_ui::active() { crate::glass_ui::INK } else { rgb(1.0, 1.0, 1.0) };
            s.text_centered(g, r.x + r.w / 2.0, r.y + 24.0, tr("STR_FILES_PASTE_CODE"), 15.0, ink);
        }
        // what Import, Export or the paste button have to say: this screen has no ticker (only with the port's buttons on
        // it, so the original's screen is unchanged)
        if (file_buttons(f.kind) || f.kind == ListKind::Course && crate::extras::sharing() || self.sve_toast)
            && !self.toast.is_empty()
            && self.clock < self.toast_until
        {
            draw_note(g, s, &self.toast);
        }
        let go = f.loading == 2;
        if f.loading == 1 {
            f.loading = 2;
        }
        let picking = f.picking;
        self.title.files = Some(f);
        if picking {
            self.poll_save_pick();
        }
        if go {
            self.files_ok(g);
        }
    }

    /// Load Previous Game's *Import a save file...*: the system's file picker (desktop) or the page's (browser), for a
    /// saved game (.sgs), a shared course (.sgch), a text file with a course code, or the original's top10.sve and saved
    /// games (.sve); what is
    /// picked goes where a file dropped on the window goes (share.rs). Test hook: SG_PICK_SAVE=FILE picks FILE.
    pub fn pick_save_file(&mut self) {
        if let Some(p) = std::env::var_os("SG_PICK_SAVE") {
            return self.import_save_path(Path::new(&p));
        }
        #[cfg(all(feature = "picker", not(any(target_arch = "wasm32", target_os = "android"))))]
        {
            let picked = rfd::FileDialog::new()
                .set_title(tr("STR_FILES_PICK_SAVE_TITLE"))
                .add_filter("OpenSGolf", &["sgs", "sgch", "txt", "sve", "SGS", "SGCH", "TXT", "SVE"])
                .pick_file();
            if let Some(p) = picked {
                self.import_save_path(&p);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            // SAFETY: a plain call into the page's script, no arguments (web/opensgolf.js)
            unsafe { crate::editor::web::sg_pick_save() };
            if let Some(f) = self.title.files.as_mut() {
                f.picking = true;
            }
        }
        #[cfg(target_os = "android")]
        {
            // Android's own picker (android.rs), answered later in poll_save_pick
            if crate::android::pick_save_file() {
                if let Some(f) = self.title.files.as_mut() {
                    f.picking = true;
                }
            }
        }
        #[cfg(not(any(feature = "picker", target_arch = "wasm32", target_os = "android")))]
        {
            // no picker in this build: the player copies the file into the folder
            self.show_toast(&trf("STR_TOAST_SAVE_FOLDER", &[("FOLDER", &saved_games_dir().display())]));
        }
    }

    /// Each frame while the browser's picker is open: a file it has read (web/opensgolf.js keeps it under picked/). On
    /// Android: the file its picker copied (android.rs), told apart by its bytes, as Android does not say its name.
    fn poll_save_pick(&mut self) {
        #[cfg(target_os = "android")]
        {
            let state = crate::android::import_state();
            let (what, arg) = state.split_once(':').unwrap_or((state.as_str(), ""));
            let dest = crate::android::picked_save_path();
            if what == "picking" || what == "copying" || (what == "zip" && Path::new(arg) != dest) {
                return;
            }
            if let Some(f) = self.title.files.as_mut() {
                f.picking = false;
            }
            if what == "zip" {
                if let Some(b) = sg_core::fsutil::read_file(&dest) {
                    sg_core::fsutil::remove_file(&dest);
                    self.import_unnamed(&b);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut buf = [0u8; 512];
            // SAFETY: the page writes at most buf.len() bytes of the picked file's name into buf
            let n = unsafe { crate::editor::web::sg_pick_poll(buf.as_mut_ptr(), buf.len()) };
            if n >= 0 {
                if let Some(f) = self.title.files.as_mut() {
                    f.picking = false;
                }
                let name = String::from_utf8_lossy(&buf[..n as usize]).to_string();
                self.import_save_path(&Path::new("picked").join(name));
            }
        }
    }

    fn import_save_path(&mut self, path: &Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match sg_core::fsutil::read_file(path) {
            Some(b) => self.import_dropped(&name, &b),
            None => {
                self.ui_sound(0x18);
                self.show_toast(&trf("STR_ERROR_FILE_NOT_FOUND", &[("FILE", &path.display())]));
            }
        }
    }

    /// Load Previous Game's *Export this save...*: a copy of the selected save where the player chooses (desktop), or a
    /// download (browser). Test hook: SG_EXPORT_SAVE=FILE writes the copy to FILE.
    pub fn export_save_file(&mut self, path: &Path) {
        let Some(bytes) = sg_core::fsutil::read_file(path) else {
            self.ui_sound(0x18);
            return self.show_toast(&trf("STR_ERROR_FILE_NOT_FOUND", &[("FILE", &path.display())]));
        };
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "game.sgs".into());
        // an autosave's '&' is no name for a file kept elsewhere
        let file = file.trim_start_matches('&').to_string();
        let name = row_name(path);
        let to: Option<PathBuf> = if let Some(p) = std::env::var_os("SG_EXPORT_SAVE") {
            Some(PathBuf::from(p))
        } else if cfg!(target_arch = "wasm32") {
            // the page hands a file under download/ to the browser as a download (web/opensgolf.js)
            Some(Path::new("download").join(&file))
        } else {
            self.export_target(&file)
        };
        let Some(to) = to else { return };
        if !sg_core::fsutil::write_file(&to, &bytes) {
            return self.show_toast(&trf("STR_ERROR_COULD_NOT_WRITE", &[("FILE", &to.display())]));
        }
        println!("exported {} to {}", path.display(), to.display());
        let shown = if cfg!(target_arch = "wasm32") { file } else { to.display().to_string() };
        self.show_toast(&trf("STR_TOAST_SAVE_EXPORTED", &[("NAME", &name), ("FILE", &shown)]));
    }

    /// Where Export this save writes on the desktop: the system's save dialog; without one (a build without the picker,
    /// Android) nothing is written and the toast says where the save is.
    fn export_target(&mut self, file: &str) -> Option<PathBuf> {
        #[cfg(all(feature = "picker", not(any(target_arch = "wasm32", target_os = "android"))))]
        {
            let _ = &self;
            rfd::FileDialog::new().set_title(tr("STR_FILES_EXPORT_TITLE")).set_file_name(file).add_filter("OpenSGolf", &["sgs"]).save_file()
        }
        #[cfg(not(all(feature = "picker", not(any(target_arch = "wasm32", target_os = "android")))))]
        {
            let _ = file;
            self.show_toast(&trf("STR_TOAST_SAVE_FOLDER", &[("FOLDER", &saved_games_dir().display())]));
            None
        }
    }

    /// Load Previous Game's left panel (docs/DECODE_PICKAPRO.md 3).
    fn draw_save_panel(&self, g: &mut Gfx, s: &Ui, i: &SaveInfo) {
        let art = &self.title.art;
        if let Some(&(sheet, cut)) = i.property.and_then(|p| EMBLEM.get(p)) {
            let sy = if sheet == 0 { 396.0 } else { 481.0 };
            s.image_part(g, &art.emblems[sheet], 84.0, 32.0, 4.0 + 88.0 * cut as f32, sy, 80.0, 80.0);
        } else if let Some(e) = i.property.and_then(|p| self.info.art.worlds.emblem(p)) {
            s.image_part(g, e, 84.0, 32.0, 0.0, 0.0, e.w, e.h);
        }
        let (grey, label, fun, skill) = (c15(0x4210), c15(0x2108), c15(0x1284), c15(0x0210));
        const X: [f32; 3] = [66.0, 125.0, 184.0];
        let head = [tr("STR_FILES_HOLES"), tr("STR_FILES_PAR"), tr("STR_FILES_YARDS")];
        let vals = [i.holes.len().to_string(), i.par.to_string(), i.yards.to_string()];
        for k in 0..3 {
            top_c(s, g, X[k], 124.0, head[k], 12.0, grey);
            top_c(s, g, X[k], 146.0, &vals[k], 13.0, BLACK);
        }
        top_c(s, g, 75.0, 169.0, tr("STR_FILES_CASH"), 12.0, label);
        top_c(s, g, 161.0, 169.0, &money(i.cash), 13.0, BLACK);
        let hund = |v: i32| format!("{}{}.{:02}", if v < 0 { "-" } else { "" }, v.abs() / 100, v.abs() % 100);
        let rows = [
            (tr("STR_FILES_FUN_RATING"), i.fun.to_string(), fun),
            (tr("STR_FILES_LENGTH_SKILL"), hund(i.len), skill),
            (tr("STR_FILES_ACCURACY_SKILL"), hund(i.acc), skill),
            (tr("STR_FILES_IMAGINATION"), hund(i.img), skill),
        ];
        for (k, (l, v, c)) in rows.iter().enumerate() {
            let y = 192.0 + 18.0 * k as f32;
            top(s, g, 48.0, y, l, 12.0, label);
            top_c(s, g, 184.0, y, v, 13.0, *c);
        }
        for (k, h) in [tr("STR_FILES_HOLE"), tr("STR_FILES_PAR"), tr("STR_FILES_YARDS")].iter().enumerate() {
            top_c(s, g, X[k], 270.0, h, 12.0, grey);
        }
        for (r, &(h, par, yards)) in i.holes.iter().enumerate() {
            let y = 286.0 + 17.0 * r as f32;
            for (k, v) in [h as i32, par, yards].iter().enumerate() {
                top_c(s, g, X[k], y, &v.to_string(), 13.0, BLACK);
            }
        }
        // the Save pictures extra: the course's map under the list, left of the theme panel
        if crate::extras::save_pictures() && i.map.0 > 0 {
            let (n, (x, y, size)) = (i.map.0, (304.0, 492.0, 100.0));
            let c = size / n as f32;
            s.fill(g, x - 2.0, y - 2.0, size + 4.0, size + 4.0, rgba(0.2, 0.2, 0.3, 0.9));
            for (k, col) in i.map.1.iter().enumerate() {
                if col[3] > 0.0 {
                    s.fill(g, x + c * (k % n) as f32, y + c * (k / n) as f32, c + 0.5, c + 0.5, *col);
                }
            }
        }
        if i.cheated {
            // the port's Cheats box (cheats_ui.rs) was used in this game: a note at the right of the theme's line
            let t = tr("STR_FILES_CHEATED");
            top(s, g, 756.0 - text_width(t, 13.0), 442.0, t, 13.0, rgb(1.0, 0.55, 0.45));
        }
        top(s, g, 388.0, 442.0, &trf("STR_FILES_THEME", &[("THEME", &i.theme)]), 13.0, WHITE);
        // (a world pack's ready-made course names nobody)
        if !i.designer.is_empty() {
            top(s, g, 388.0, 458.0, &trf("STR_FILES_DESIGNED_BY", &[("DESIGNER", &i.designer)]), 13.0, WHITE);
        }
        if i.record > 0 && i.shared && !i.cheated {
            // the Course sharing extra: the sharer's record is the one to beat (share.rs)
            let t = trf("STR_FILES_CHALLENGE", &[("DESIGNER", &i.designer), ("SCORE", &i.record)]);
            top(s, g, 388.0, 474.0, &t, 13.0, rgb(1.0, 0.9, 0.4));
        } else if i.record > 0 {
            // the port keeps the best rounds but not who played them
            top(s, g, 388.0, 474.0, &trf("STR_FILES_COURSE_RECORD", &[("SCORE", &i.record)]), 13.0, WHITE);
        }
    }

    /// Pick A Pro's left panel (docs/DECODE_PICKAPRO.md 1).
    fn draw_pro_panel(&self, g: &mut Gfx, s: &Ui, f: &FileList) {
        let Some(p) = &f.pro else { return };
        match f.portrait {
            Some(im) => s.image(g, &im, 69.0, 61.0),
            None => {
                // PLACEHOLDER: no picture in the file and no face renderer yet; the art's golf ball shows through
                top_c(s, g, 139.0, 124.0, &p.person.name, 14.0, c15(0x4210));
            }
        }
        top(s, g, 56.0, 255.0, &trf("STR_FILES_PRO_SKILLS", &[("PRO", &p.person.name)]), 13.0, BLACK);
        let teal = c15(0x0210);
        for (k, name) in PRO_SKILLS.iter().enumerate() {
            let y = 279.0 + 24.0 * k as f32;
            top(s, g, 94.0, y, tr(name), 12.0, teal);
            // "+" then skill*10 then "%", centred on 59
            top_c(s, g, 59.0, y, &format!("+{}%", p.skills[k] as i32 * 10), 12.0, teal);
        }
        top(s, g, 56.0, 544.0, tr("STR_FILES_SIGNATURE_SAYING"), 13.0, BLACK);
        // the file's own line, else its head's stock line (0x469b00 with event 0x3e)
        let say = p
            .sayings
            .first()
            .filter(|t| !t.is_empty())
            .cloned()
            .unwrap_or_else(|| sg_core::thoughts::signature_saying(p.person.head_index(0), p.person.female()).into());
        top(s, g, 36.0, 562.0, &trf("STR_CARD_OPINION", &[("OPINION", &say)]), 13.0, WHITE);
    }

    /// Select a Theme Pack (docs/DECODE_TITLE2.md 4).
    fn draw_themes(&mut self, g: &mut Gfx, s: &Ui) {
        let art = self.title.art;
        s.image(g, &art.themes, 0.0, 0.0);
        top(s, g, 78.0, 34.0, tr("STR_THEMES_TITLE"), 18.0, BLACK);
        for (k, h) in THEME_HEADS.iter().enumerate() {
            top_c(s, g, 346.0 + 90.0 * k as f32, if k % 2 == 1 { 37.0 } else { 62.0 }, tr(h), 12.0, BLACK);
        }
        let current = self.pack_label();
        for (i, (folder, has)) in self.title.themes.iter().take(13).enumerate() {
            let y = 92.0 + 32.0 * i as f32;
            let label = folder.replace('_', " ");
            let cur = label.eq_ignore_ascii_case(&current);
            if cur {
                s.image_part(g, &art.themes_mo, 72.0, y, 1.0, 33.0, 221.0, 31.0);
            }
            top(s, g, 73.0, y + 11.0, &label, 14.0, if cur { BLACK } else { c15(0x4210) });
            for k in 0..5 {
                let x = 346.0 + 90.0 * k as f32 - 43.0;
                if cur {
                    s.image_part(g, &art.themes_mo, x, y, if has[k] { 89.0 } else { 1.0 }, 1.0, 87.0, 31.0);
                } else if has[k] {
                    s.image_part(g, &art.themes_mo, x, y, 177.0, 1.0, 87.0, 31.0);
                }
            }
        }
        match self.hover {
            0 => s.image_part(g, &art.themes_mo, 581.0, 520.0, 265.0, 1.0, 71.0, 80.0),
            1 => s.image_part(g, &art.themes_mo, 726.0, 533.0, 337.0, 1.0, 48.0, 49.0),
            _ => {}
        }
    }

    /// The credits (docs/DECODE_TITLE2.md 6): the lines rise from the bottom at one pixel per 30 ms.
    fn draw_credits(&mut self, g: &mut Gfx, s: &Ui) {
        let art = self.title.art;
        let clock = self.clock;
        let Some(c) = self.title.credits.as_mut() else { return };
        if c.start < 0.0 {
            c.start = clock - c.preroll;
        }
        s.image(g, &art.credits, 0.0, 0.0);
        // 0x44b9c0: white Klepto ITC 24 (0x821020) with no shadow, one font line (0x477580) apart, left at 50
        const SIZE: f32 = 24.0;
        let pitch = crate::ui::F_INFO_TITLE.line();
        let y0 = 600.0 - ((clock - c.start) * 1000.0 / 30.0) as f32;
        for (i, l) in c.lines.iter().enumerate() {
            let y = y0 + pitch * i as f32;
            if !(-70.0..610.0).contains(&y) {
                continue;
            }
            if l.starts_with('$') {
                // DERIVED: the "$bink" line draws the logo centred
                s.image(g, &art.bink, 368.0, y);
                continue;
            }
            top(s, g, 50.0, y, l, SIZE, WHITE);
        }
        if y0 <= -(pitch * c.lines.len() as f32 + 150.0) {
            self.close_credits();
        }
    }

    /// System Functions, Save the current game (0x405b10): a name prompt over the stopped game.
    pub fn open_save(&mut self) {
        // the course editor saves scenarios from its own box (editor.rs)
        if self.editor.is_some() {
            return self.open_editor_box();
        }
        self.title.save_name = Some(self.course_name.clone());
    }

    /// A key while the Save dialog is open: Enter saves to Saved Games/<name>.sgs (an invalid name is refused with the
    /// error sound), Esc cancels, Backspace deletes. Returns false when the dialog is not open.
    pub fn save_key(&mut self, k: KeyCode) -> bool {
        let Some(name) = self.title.save_name.as_mut() else { return false };
        match k {
            KeyCode::Escape => {
                self.title.save_name = None;
                if std::mem::take(&mut self.title.quit_after_save) {
                    self.end_career();
                }
            }
            KeyCode::Backspace => {
                name.pop();
            }
            KeyCode::Enter | KeyCode::KpEnter => {
                let n = name.trim().to_string();
                if n.is_empty() || n.starts_with('.') || n.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
                    self.ui_sound(0x18);
                    return true;
                }
                let path = saved_games_dir().join(format!("{n}.sgs"));
                self.title.save_name = None;
                match self.save_game(&path) {
                    Ok(()) => {
                        println!("saved game {}", path.display());
                        self.post_message(tr("STR_MSG_GAME_SAVED"), 1, -4); // the exe says it with the club emblem
                    }
                    Err(e) => self.show_toast(&trf("STR_TOAST_COULD_NOT_SAVE", &[("ERROR", &e)])),
                }
                if std::mem::take(&mut self.title.quit_after_save) {
                    self.end_career();
                }
            }
            // the port's own: the game as a scenario pack (docs/MODDING.md 5)
            KeyCode::Tab => self.save_dialog_export(),
            _ => {}
        }
        true
    }

    /// The Save dialog's Export as scenario: the game, under the name typed, as a scenario pack in the packs folder.
    fn save_dialog_export(&mut self) {
        let Some(name) = self.title.save_name.take() else { return };
        let n = name.trim().to_string();
        let name = if n.is_empty() { self.course_name.clone() } else { n };
        let keep = std::mem::replace(&mut self.course_name, name);
        self.export_scenario();
        self.course_name = keep;
        if std::mem::take(&mut self.title.quit_after_save) {
            self.end_career();
        }
    }

    /// A click while the Save dialog is open: its Save, Cancel and Export as scenario buttons (the port's own: Save and
    /// Cancel are Enter and Esc, for a tablet with no keyboard, issue #45). Returns false when the dialog is not open.
    pub fn save_dialog_click(&mut self, x: f32, y: f32) -> bool {
        if self.title.save_name.is_none() {
            return false;
        }
        if save_ok_button().has(x, y) {
            self.save_key(KeyCode::Enter);
        } else if save_cancel_button().has(x, y) {
            self.save_key(KeyCode::Escape);
        } else if save_export_button().has(x, y) {
            self.save_dialog_export();
        }
        true
    }

    pub fn save_char(&mut self, c: char) {
        if let Some(name) = self.title.save_name.as_mut() {
            if !c.is_control() && name.chars().count() < 32 {
                name.push(c);
            }
        }
    }

    pub fn draw_save_dialog(&self, g: &mut Gfx) {
        let Some(name) = &self.title.save_name else { return };
        let s = Ui::new(self.draw_w, self.draw_h);
        let head = tr("STR_SAVE_PROMPT");
        let w = (text_width(head, 17.0) + 60.0).max(360.0);
        // (the port's Save / Cancel and Export as scenario buttons make it 60 taller than the original's)
        let (x, y, h) = (400.0 - w / 2.0, 240.0, 150.0);
        let free = crate::glass_ui::active();
        if free {
            crate::glass_ui::dialog(g, &s, x, y, w, h, 34.0);
            s.text_centered(g, 400.0, y + 26.0, head, 17.0, crate::glass_ui::HEAD);
            crate::glass_ui::field(g, &s, x + 20.0, y + 42.0, w - 40.0, 28.0);
        } else {
            s.fill(g, x - 3.0, y - 3.0, w + 6.0, h + 6.0, rgba(0.55, 0.55, 0.85, 0.95));
            s.fill(g, x, y, w, h, rgba(0.92, 0.92, 1.0, 0.97));
            s.text_centered(g, 400.0, y + 28.0, head, 17.0, rgb(0.15, 0.1, 0.4));
            s.fill(g, x + 20.0, y + 42.0, w - 40.0, 28.0, WHITE);
        }
        let caret = if (self.clock * 2.0) as i64 % 2 == 0 { "|" } else { "" };
        s.text(g, x + 26.0, y + 62.0, &format!("{name}{caret}"), 16.0, rgb(0.05, 0.05, 0.2));
        let (px, py) = self.info.pointer;
        for (b, label) in [
            (save_ok_button(), "STR_SAVE_OK"),
            (save_cancel_button(), "STR_SAVE_CANCEL"),
            (save_export_button(), "STR_SAVE_EXPORT_SCENARIO"),
        ] {
            if free {
                let lit = b.has(px, py);
                crate::glass_ui::button(g, &s, b.x, b.y - 1.0, b.w, b.h + 2.0, true, lit);
                s.text_centered(g, b.x + b.w / 2.0, b.y + 16.0, tr(label), 13.0, crate::glass_ui::INK);
                continue;
            }
            s.fill(g, b.x, b.y, b.w, b.h, if b.has(px, py) { rgba(0.85, 0.85, 1.0, 1.0) } else { rgba(0.66, 0.66, 0.84, 1.0) });
            s.text_centered(g, b.x + b.w / 2.0, b.y + 16.0, tr(label), 13.0, rgb(0.15, 0.1, 0.4));
        }
        g.flush();
    }
}

/// A note over the bottom of the list screens, on one line or, when too long for the screen, on two broken at a space.
fn draw_note(g: &mut Gfx, s: &Ui, text: &str) {
    const SIZE: f32 = 15.0;
    let lines = note_lines(text, |t| text_width(t, SIZE), 760.0);
    let w = lines.iter().map(|l| text_width(l, SIZE)).fold(0.0, f32::max) + 24.0;
    let h = 8.0 + 20.0 * lines.len() as f32;
    let y = 594.0 - h;
    if crate::glass_ui::active() {
        crate::glass_ui::capsule(g, s, 400.0 - w / 2.0 - 8.0, y, w + 16.0, h, [0.12, 0.18, 0.45, 1.0]);
    } else {
        s.fill(g, 400.0 - w / 2.0, y, w, h, rgba(0.1, 0.1, 0.3, 0.92));
    }
    for (k, l) in lines.iter().enumerate() {
        s.text_centered(g, 400.0, y + 19.0 + 20.0 * k as f32, l, SIZE, rgb(1.0, 1.0, 0.8));
    }
}

/// `text` as one line, or two broken at the space nearest the middle when it is wider than `max`.
fn note_lines(text: &str, width: impl Fn(&str) -> f32, max: f32) -> Vec<String> {
    if width(text) <= max {
        return vec![text.to_string()];
    }
    let mid = text.len() / 2;
    let at = text.char_indices().filter(|&(_, c)| c == ' ').map(|(i, _)| i).min_by_key(|&i| i.abs_diff(mid));
    match at {
        Some(i) => vec![text[..i].to_string(), text[i + 1..].to_string()],
        None => vec![text.to_string()],
    }
}

/// The Save dialog's Save and Cancel buttons (the port's own, as Enter and Esc).
fn save_ok_button() -> Rect {
    Rect::new(290.0, 324.0, 105.0, 24.0)
}
fn save_cancel_button() -> Rect {
    Rect::new(405.0, 324.0, 105.0, 24.0)
}

/// The Save dialog's Export as scenario button (the port's own).
fn save_export_button() -> Rect {
    Rect::new(280.0, 356.0, 240.0, 22.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosave_rows() {
        assert_eq!(row_name(Path::new("Saved Games/&Year 2002.sgs")), "autosave (Year 2002)");
        assert_eq!(row_name(Path::new("Saved Games/My Club.sgs")), "My Club");
        assert_eq!(row_name(Path::new("Saved Games/&Latest.sgs")), "autosave (Latest)");
        assert_eq!(row_name(Path::new("Saved Games/&Latest-2.sgs")), "autosave (Latest, one before)");
        assert_eq!(row_name(Path::new("Saved Games/&Quick.sgs")), "quick save");
    }

    #[test]
    fn kept_autosaves_newest_first() {
        let mut v: Vec<PathBuf> =
            ["&Latest-2.sgs", "&Latest-3.sgs", "&Latest.sgs", "&Quick.sgs", "Club.sgs"].iter().map(PathBuf::from).collect();
        order_autosaves(&mut v);
        let names: Vec<_> = v.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["&Latest.sgs", "&Latest-2.sgs", "&Latest-3.sgs", "&Quick.sgs", "Club.sgs"]);
        // a list without them is left alone
        let mut w: Vec<PathBuf> = ["&Year 2002.sgs", "Club.sgs"].iter().map(PathBuf::from).collect();
        let before = w.clone();
        order_autosaves(&mut w);
        assert_eq!(w, before);
    }

    #[test]
    fn a_theme_folder_of_the_player_s_own_can_be_chosen() {
        let dir = std::env::temp_dir().join(format!("opensgolf-own-theme-{}", std::process::id()));
        for f in ["Standard", "My_Theme", "Championship"] {
            std::fs::create_dir_all(dir.join("Themes").join(f)).unwrap();
        }
        std::fs::write(dir.join("Themes/My_Theme/Story.txt"), b"x").unwrap();
        let mut app = App::with_clock(dir.clone(), 1);
        app.open_themes();
        let names: Vec<&str> = app.title.themes.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(names, ["My_Theme", "Standard"]);
        // a click on its row picks it, and the title screen and the game use its folder
        app.themes_pointer(400.0, 91.0 + 10.0, true);
        assert_eq!(app.theme_pack, "My_Theme");
        assert_eq!(app.pack_folder(), "My_Theme");
        assert_eq!(app.pack_label(), "My Theme");
        // a key leaves with Standard
        app.theme_pack.clear();
        assert_eq!(app.pack_folder(), "Standard");
        // the choice is kept for the next start, beside settings.json's other keys, while its folder is there
        let save = dir.join("save");
        std::fs::create_dir_all(&save).unwrap();
        std::fs::write(save.join(crate::hd::SETTINGS_FILE), br#"{"wasd": true}"#).unwrap();
        remember_theme_pack(&save, "My_Theme");
        assert_eq!(remembered_theme_pack(&save, &dir), "My_Theme");
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(save.join(crate::hd::SETTINGS_FILE)).unwrap()).unwrap();
        assert_eq!(kept["wasd"], true);
        std::fs::remove_dir_all(dir.join("Themes/My_Theme")).unwrap();
        assert_eq!(remembered_theme_pack(&save, &dir), "");
        // Standard takes the key away
        remember_theme_pack(&save, "");
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(save.join(crate::hd::SETTINGS_FILE)).unwrap()).unwrap();
        assert!(kept.get(THEME_PACK_KEY).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_buttons() {
        assert_eq!(list_hit(633.0, 555.0), 0);
        assert_eq!(list_hit(769.0, 556.0), 1);
        assert_eq!(list_hit(784.0, 120.0), 2);
        assert_eq!(list_hit(784.0, 400.0), 3);
        assert_eq!(list_hit(704.0, 555.0), 4);
        assert_eq!(list_hit(400.0, 300.0), -1);
    }

    #[test]
    fn import_export_buttons_clear_of_the_art() {
        // inside neither the exe's hit circles, the save pictures map (304..404) nor each other
        for r in [IMPORT_RECT, EXPORT_RECT] {
            for (x, y) in [(r.x, r.y), (r.x + r.w - 1.0, r.y), (r.x, r.y + r.h - 1.0), (r.x + r.w - 1.0, r.y + r.h - 1.0)] {
                assert_eq!(list_hit(x, y), -1);
            }
            assert!(r.x > 404.0 && r.y + r.h <= 600.0);
        }
        const { assert!(IMPORT_RECT.y + IMPORT_RECT.h <= EXPORT_RECT.y) };
    }

    #[test]
    fn a_double_click_is_two_clicks_on_one_row_close_together() {
        // the first click only selects
        assert!(!double_click(None, 3, 10.0));
        // the same row again in time: a double-click
        assert!(double_click(Some((3, 10.0)), 3, 10.3));
        assert!(double_click(Some((3, 10.0)), 3, 10.0 + DOUBLE_CLICK_S));
        // too slow, another row, or a clock gone back: two single clicks
        assert!(!double_click(Some((3, 10.0)), 3, 10.0 + DOUBLE_CLICK_S + 0.01));
        assert!(!double_click(Some((3, 10.0)), 4, 10.2));
        assert!(!double_click(Some((3, 10.0)), 3, 9.0));
    }

    #[test]
    fn long_notes_break_in_two() {
        let w = |t: &str| t.len() as f32;
        assert_eq!(note_lines("short", w, 10.0), ["short"]);
        assert_eq!(note_lines("one two three four", w, 10.0), ["one two", "three four"]);
        assert_eq!(note_lines("nospaceshere", w, 5.0), ["nospaceshere"]);
    }
}
