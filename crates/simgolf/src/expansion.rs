//! The expansion (the port's own): one free content pack with a set of new worlds in it (docs/MODDING.md, World packs), and
//! the button that gets it. The button is on the title menu and on the world map of a new game until the player has the
//! expansion. One click downloads the pack, checks it, switches it on and starts the game again; the player never sees the
//! Content screen. A pack that is there but switched off is switched on, and one that is out of date is brought up to date.
//!
//! A newer version is offered as the game's own is (update.rs): with "Check for updates when the game starts" ticked, a box on
//! the title menu says so and has Update now, Skip this version (kept in settings.json as `SKIP_KEY`) and Not now, and "Check
//! for updates" asks about it too. One click updates every one of the packs that is on. The button stays for who said no.
//!
//! The pack is found through a content index (docs/CONTENT_INDEX.md) at an address of its own: `PUBLISHED`, unless the program
//! was built with another (`OPENSGOLF_EXPANSION_URL`), or settings.json's `expansion_url` or for tests `SG_EXPANSION_URL`
//! names one. A package may also carry the download itself, as `expansion/index.json` and the pack beside the program.
//! **With an empty address there is no button**, and nothing in the game speaks of an expansion.
//!
//! The same index has a second pack, the odder worlds (`MORE`), and that one is a secret: nothing names it until the player
//! comes upon it, once the expansion itself is on. There are two ways to it: an island in the shape of a question mark on the world
//! map's new side, and an invitation to whoever wins the World Tour (tour_ui.rs). Switching either off again is the Content
//! screen's.
//!
//! Each of the two may have its pictures at twice the size in a pack of their own (`HD_OF`), for those who want them: once a
//! pack is on and the index lists its HD pictures, the new side of the world map has a button that gets them. They change
//! nothing but how the worlds look, so saves and shared clubs know nothing of them. Not in a browser, which has every pack
//! in its memory.
use crate::app::*;
use crate::content::{self, CAN_RESTART};
use crate::gamefiles::{wrap, Action, Notice};
use crate::gfx::Gfx;
use crate::net::Request;
use crate::render::Rect;
use crate::ui::{rgb, rgba, Image, Screen as Ui};
use sg_core::index::{self, Entry, Index};
use sg_core::lang::{tr, trf};
use sg_core::packs::Version;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// One of the two packs: its id, its name and what its button says while it is not here.
struct Set {
    id: &'static str,
    name: &'static str,
    free: &'static str,
}

const SETS: [Set; 4] = [
    Set { id: "far-flung-fairways", name: "STR_EXPANSION_NAME", free: "STR_EXPANSION_FREE" },
    Set { id: "way-off-course", name: "STR_EXPANSION_MORE_NAME", free: "STR_EXPANSION_MORE_FREE" },
    Set { id: "far-flung-fairways-hd", name: "STR_EXPANSION_HD_NAME", free: "STR_EXPANSION_HD_FREE" },
    Set { id: "way-off-course-hd", name: "STR_EXPANSION_HD_NAME", free: "STR_EXPANSION_HD_FREE" },
];

/// The HD pictures, as (their place in SETS, that of the pack they are for).
const HD_OF: [(usize, usize); 2] = [(2, MAIN), (3, MORE)];

/// The thank-you box: what is ready, that it is free, and the two answers.
fn thanks_lines() -> Vec<String> {
    // (one line, then an empty one: the free set's box has a band behind its first)
    let mut lines = vec![trf("STR_EXPANSION_THANKS_TITLE", &[("NAME", &tr(SETS[MAIN].name))]), String::new()];
    lines.extend(wrap(tr("STR_EXPANSION_WHERE"), 520.0));
    lines.push(String::new());
    lines.extend(wrap(tr("STR_EXPANSION_THANKS"), 520.0));
    lines.push(format!(" {}", tr("STR_EXPANSION_DONATE")));
    lines.push(format!(" {}", tr("STR_EXPANSION_PLAY")));
    lines
}

fn is_hd(set: usize) -> bool {
    HD_OF.iter().any(|&(hd, _)| hd == set)
}

/// Whether this is the id of one of the packs of HD pictures.
pub(crate) fn only_pictures(id: &str) -> bool {
    HD_OF.iter().any(|&(hd, _)| SETS[hd].id == id)
}

/// Whether this is the id of one of them, here or not.
pub(crate) fn is_set(id: &str) -> bool {
    SETS.iter().any(|s| s.id == id)
}

/// What another player's use of a pack calls it: Some(name) for the expansion, Some(None) for the odder worlds, whose name is
/// kept a secret; None for any other pack.
#[cfg_attr(not(feature = "multiplayer"), allow(dead_code))]
pub(crate) fn name_of(id: &str) -> Option<Option<String>> {
    SETS.iter().position(|s| s.id == id).map(|k| (k == MAIN).then(|| tr(SETS[k].name).to_string()))
}

/// Indices into SETS: the expansion, and the odder worlds beside it.
const MAIN: usize = 0;
const MORE: usize = 1;

/// The title button's hover value (after extras_ui::TITLE_HOVER).
pub const TITLE_HOVER: i32 = 16;

/// The button on the title menu: the bare ground between the logo and Play a Championship.
pub const TITLE_RECT: Rect = Rect::new(298.0, 390.0, 208.0, 76.0);
/// And on the world map: under the question, over the globe's upper left.
const WORLD_RECT: Rect = Rect::new(8.0, 52.0, 208.0, 76.0);
/// The way to the odder worlds: an island on the new side of the globe that is on no other map, in the ocean east of the
/// Philippines among real ones. Its shores make a question mark. Its middle on the original's globe, its picture's size there,
/// and how far from the middle a click (or a finger) still finds it.
pub const ISLAND: (f32, f32) = (351.0, 300.0);
const ISLAND_SIZE: (f32, f32) = (15.5, 20.0);
const ISLAND_REACH: f32 = 15.0;

/// The address of the index the pack is in, by settings.json's key and by the tests' variable.
const ADDRESS_KEY: &str = "expansion_url";
const ADDRESS_ENV: &str = "SG_EXPANSION_URL";
/// Where it is published: the `expansion` branch of the content repository. A page can
/// only read the packs from there, and the program gets them from that repository's releases, which have no limit on size.
const PUBLISHED: &str = if cfg!(target_arch = "wasm32") {
    "https://raw.githubusercontent.com/crspytopgn/opensgolf-content/expansion/web/index.json"
} else {
    "https://raw.githubusercontent.com/crspytopgn/opensgolf-content/expansion/index.json"
};
/// The index lists one pack: a few hundred bytes.
const MAX_INDEX: u64 = 1 << 20;

/// settings.json's key for the box that thanks the player who has just got the expansion, and says that it is free and that
/// they may donate what they like: true while it waits for the title menu, false once it has shown. It shows once, ever.
const THANKS_KEY: &str = "expansion_thanks";

/// settings.json's key for the versions the player chose to skip ("Skip this version"), by pack.
const SKIP_KEY: &str = "expansion_skip";

/// Set for the program started again on the new pack: the world map opens on the new worlds' side.
const NEW_ENV: &str = "OPENSGOLF_EXPANSION_NEW";

fn address() -> String {
    std::env::var(ADDRESS_ENV)
        .ok()
        .or_else(|| crate::settings_file::read()[ADDRESS_KEY].as_str().map(str::to_string))
        .or_else(|| option_env!("OPENSGOLF_EXPANSION_URL").map(str::to_string))
        .or_else(|| {
            let f = std::env::current_exe().ok()?.parent()?.join("expansion").join("index.json");
            f.is_file().then(|| format!("file://{}", f.display()))
        })
        .unwrap_or_else(|| PUBLISHED.to_string())
        .trim()
        .to_string()
}

#[derive(Default)]
pub struct State {
    /// The index's address, read once.
    address: std::cell::OnceCell<String>,
    plate: std::cell::OnceCell<Image>,
    job: Option<Job>,
    /// The pack the button was for (an index into SETS), and what is still to be got after the one on its way.
    set: usize,
    rest: Vec<Entry>,
    /// The quiet look for newer versions (once a session, when a pack is on), and what it found.
    check: Option<Request>,
    checked: bool,
    newer: [bool; SETS.len()],
    /// The newer versions of the packs that are on, as (their place in SETS, the index's entry).
    offers: Vec<(usize, Entry)>,
    /// They are to be offered in a box, once the title menu has room for it.
    ask: bool,
    /// What is on its way brings packs that are on up to date.
    updating: bool,
    /// The packs the index lists, as that look found it.
    listed: [bool; SETS.len()],
    /// The island on the world map, and how far it is lit, 0 to 1.
    island: std::cell::OnceCell<Image>,
    glow: f32,
    /// The thank-you box was looked at this session.
    thanked: bool,
}

/// Getting the pack, step by step.
enum Job {
    /// Reading the index.
    Index(Request),
    /// Downloading the pack.
    Pack(Request, Box<Entry>),
    /// Checking it and writing it into the save folder.
    Install(Receiver<Result<PathBuf, String>>),
}

impl State {
    fn address(&self) -> &str {
        self.address.get_or_init(address)
    }
}

/// The entry of pack `id` in an index's bytes.
fn entry(data: &[u8], id: &str) -> Result<Entry, String> {
    let (idx, problems) = Index::parse(data)?;
    let missing = || problems.first().cloned().unwrap_or_else(|| format!("{id} is not in the list"));
    idx.packs.into_iter().find(|e| e.id == id).ok_or_else(missing)
}

/// Whether the player is to be asked about these newer versions: unless each was skipped (or a newer one was).
fn worth_asking(offers: &[(usize, Entry)], skipped: &serde_json::Value) -> bool {
    offers.iter().any(|(set, e)| {
        let skip = skipped[SETS[*set].id].as_str().and_then(|v| Version::parse(v).ok());
        match (Version::parse(&e.version), skip) {
            (Ok(new), Some(skip)) => new > skip,
            _ => true,
        }
    })
}

/// Bytes as whole megabytes, at least 1.
fn mb(n: u64) -> u64 {
    ((n + (1 << 19)) >> 20).max(1)
}

/// Runs `f` beside the game (in a browser, which has no threads here, at once).
fn beside<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let run = move || _ = tx.send(f());
    #[cfg(target_arch = "wasm32")]
    run();
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(e) = std::thread::Builder::new().name(crate::net::NET_THREAD.into()).spawn(run) {
        crate::bugreport::warn(&format!("expansion: {e}"));
    }
    rx
}

/// Opens the browser's page again, once the page has kept the packs (web/opensgolf.js sg_reload_kept).
pub fn reload() {
    #[cfg(target_arch = "wasm32")]
    {
        #[link(wasm_import_module = "env")]
        extern "C" {
            fn sg_reload_kept();
        }
        // SAFETY: a plain call into the page's script, no arguments
        unsafe { sg_reload_kept() };
    }
}

impl App {
    /// The installed version of a pack, when there is one.
    fn set_installed(&self, set: usize) -> Option<Version> {
        self.content.found.packs.iter().find(|p| p.manifest.id == SETS[set].id).map(|p| p.manifest.version())
    }

    /// Whether the game is playing with a pack.
    fn set_on(&self, set: usize) -> bool {
        self.content.loaded.iter().any(|id| id == SETS[set].id)
    }

    /// Whether the game is playing with the expansion.
    pub fn expansion_on(&self) -> bool {
        self.set_on(MAIN)
    }

    /// Whether a property is one of the expansion's worlds, the game playing with it.
    pub(crate) fn expansion_world(&self, property: usize) -> bool {
        self.expansion_on()
            && sg_core::data::world_at(property).is_some_and(|w| {
                let pack = self.content.found.packs.iter().find(|p| p.manifest.id == SETS[MAIN].id);
                pack.is_some_and(|p| p.parts().iter().any(|part| part.world.as_ref() == Some(&w.id)))
            })
    }

    /// The expansion's name while the title menu has the button that gets it (or switches it on).
    #[cfg_attr(not(feature = "multiplayer"), allow(dead_code))]
    pub fn expansion_to_get(&self) -> Option<String> {
        (content::FIND_MORE && !self.expansion_on() && !self.expansion.address().is_empty()).then(|| tr(SETS[MAIN].name).to_string())
    }

    /// The HD pictures to be got (or switched on): the first pack of them whose worlds are on.
    fn hd_offer(&self) -> Option<usize> {
        let open = |&&(hd, of): &&(usize, usize)| {
            self.set_on(of) && !self.set_on(hd) && (self.expansion.listed[hd] || self.set_installed(hd).is_some())
        };
        HD_OF.iter().find(open).map(|&(hd, _)| hd).filter(|_| !cfg!(target_arch = "wasm32"))
    }

    /// The pack the button on the screen in view is for, and its place; None when there is nothing to get. Not while a club
    /// moves (F6): the game in progress would be lost in the restart.
    fn expansion_offer(&self) -> Option<(usize, Rect)> {
        if !content::FIND_MORE || self.world_move || self.expansion.address().is_empty() {
            return None;
        }
        let newer = |set: usize| self.set_on(set) && self.expansion.newer[set];
        let on = self.expansion_on();
        let set = if !on || newer(MAIN) {
            MAIN
        } else if let Some(set) = (MORE..SETS.len()).find(|&s| newer(s)) {
            set
        } else if let Some(hd) = self.hd_offer().filter(|_| self.screen == Screen::Property && self.info.world_east) {
            hd
        } else {
            return None;
        };
        match self.screen {
            Screen::Menu => Some((set, TITLE_RECT)),
            Screen::Property => Some((set, WORLD_RECT)),
            _ => None,
        }
    }

    /// The button's place on the screen in view.
    pub fn expansion_button(&self) -> Option<Rect> {
        self.expansion_offer().map(|(_, r)| r)
    }

    /// Whether the odder worlds are there to be found: the expansion is on and they are not.
    pub fn secret_waits(&self) -> bool {
        content::FIND_MORE && self.expansion_on() && !self.set_on(MORE) && !self.expansion.address().is_empty()
    }

    /// The island's place on the world map; None when it is not there (nor while a club moves, as the button, nor while the
    /// globe is turned to the Americas).
    pub fn secret_mark(&self) -> Option<Rect> {
        let here = self.screen == Screen::Property && self.info.world_east && self.info.world_west == 0 && !self.world_move;
        (here && self.secret_waits()).then(|| {
            let (x, y, _) = self.globe_place(ISLAND);
            Rect::new(x - ISLAND_REACH, y - ISLAND_REACH, 2.0 * ISLAND_REACH, 2.0 * ISLAND_REACH)
        })
    }

    /// Draws the island: as much a part of the globe as the others, with a little light round it under the pointer.
    pub fn draw_secret_mark(&mut self, g: &mut Gfx, s: &Ui) {
        let Some(r) = self.secret_mark() else {
            self.expansion.glow = 0.0;
            return;
        };
        let step = 0.08 * self.exe_steps as f32;
        let glow = self.expansion.glow + if self.hover == crate::world_ui::WORLD_SECRET { step } else { -step };
        self.expansion.glow = glow.clamp(0.0, 1.0);
        let sheet = self.expansion.island.get_or_init(|| {
            let img = sg_core::png::decode_image(include_bytes!("../assets/island.webp"));
            img.map(|i| Image { tex: Some(g.texture_hd(&i)), w: i.w as f32, h: i.h as f32 }).unwrap_or_default()
        });
        let (cx, cy, scale) = self.globe_place(ISLAND);
        debug_assert!(r.has(cx, cy));
        let (w, h) = (ISLAND_SIZE.0 * scale, ISLAND_SIZE.1 * scale);
        let cell = sheet.w / 3.0;
        for (k, a) in [(2, 0.8 * self.expansion.glow), (self.on_free_set() as i32, 1.0)] {
            let part = (k as f32 * cell, 0.0, cell, sheet.h);
            s.image_scaled_tint(g, sheet, (cx - w / 2.0, cy - h / 2.0, w, h), part, [1.0, 1.0, 1.0, a]);
        }
    }

    /// The island clicked: what is out there, and whether to go.
    pub fn secret_click(&mut self) {
        if self.expansion.job.is_some() || !self.secret_waits() {
            return;
        }
        self.ui_sound(0x18);
        self.hover = -1;
        self.expansion.set = MORE;
        let mut lines = vec![tr("STR_SECRET_TITLE").to_string()];
        lines.extend(wrap(tr("STR_SECRET_ASK"), 480.0));
        lines.push(format!(" {}", tr("STR_SECRET_GO")));
        lines.push(format!(" {}", tr("STR_SECRET_STAY")));
        self.notice = Some(Notice { lines, confirm: Some(Action::Expansion), alt: None, sel: None });
    }

    /// Gets the odder worlds (the invitation's yes).
    pub fn secret_go(&mut self) {
        if self.secret_waits() {
            self.expansion_get(MORE);
        }
    }

    /// The first time the expansion is got: the thank-you box is due once the game is on it. Kept in settings.json, for the game
    /// starts again in between (on Android and in a browser with nothing else to tell it). True when it is.
    fn expansion_thanks_later(&self) -> bool {
        let mut v = crate::settings_file::read();
        if self.expansion.set == MAIN && v[THANKS_KEY].is_null() {
            if !v.is_object() {
                v = serde_json::json!({});
            }
            v[THANKS_KEY] = true.into();
            crate::settings_file::write(&v);
        }
        self.expansion.set == MAIN && v[THANKS_KEY] == true
    }

    /// On the title menu, once: the new worlds are ready, they are free, and the page to donate on for whoever would like to.
    fn expansion_thank(&mut self) {
        if self.expansion.thanked || self.screen != Screen::Menu || !self.expansion_on() || self.other_box_up() {
            return;
        }
        self.expansion.thanked = true;
        let mut v = crate::settings_file::read();
        if v[THANKS_KEY] != true {
            return;
        }
        v[THANKS_KEY] = false.into();
        crate::settings_file::write(&v);
        self.notice = Some(Notice { lines: thanks_lines(), confirm: Some(Action::ExpansionDonate), alt: None, sel: Some(1) });
    }

    /// Whether the pack is on its way (a scripted still waits for it).
    pub fn expansion_busy(&self) -> bool {
        self.expansion.job.is_some() || self.expansion.check.is_some()
    }

    /// Draws the button: the title menu's kind of sign, the free set's with the free graphics.
    pub fn draw_expansion_button(&self, g: &mut Gfx, s: &Ui) {
        let Some((set, r)) = self.expansion_offer() else { return };
        let lit = self.hover == if self.screen == Screen::Menu { TITLE_HOVER } else { crate::world_ui::WORLD_EXPANSION };
        let note = if self.expansion.newer[set] {
            tr("STR_EXPANSION_UPDATE")
        } else if self.set_installed(set).is_some() {
            tr("STR_EXPANSION_SWITCH_ON")
        } else {
            tr(SETS[set].free)
        };
        self.draw_globe_sign(g, s, r, lit, tr(SETS[set].name), note, 0x2108);
    }

    /// The sign with the globe, plain or lit, and its two lines (the World Tour's too, tour_ui.rs).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_globe_sign(&self, g: &mut Gfx, s: &Ui, r: Rect, lit: bool, title: &str, note: &str, ink: u32) {
        let plate = self.expansion.plate.get_or_init(|| {
            let img = sg_core::png::decode_image(include_bytes!("../assets/expansion_plate.webp"));
            img.map(|i| Image { tex: Some(g.texture_hd(&i)), w: i.w as f32, h: i.h as f32 }).unwrap_or_default()
        });
        let free = self.on_free_set();
        let row = (2 * free as i32 + lit as i32) as f32;
        let h = plate.h / 4.0;
        s.image_scaled_tint(g, plate, (r.x, r.y, r.w, r.h), (0.0, row * h, plate.w, h), [1.0; 4]);
        use crate::ui::{Face, Fnt};
        let font = |px| Fnt { face: Face::Klepto, px };
        // (a long name goes on the free set's wider letters at the note's size, whole)
        let long = free && font(18.0).width(title) > 126.0;
        let (name, small) = (font(if long { 14.0 } else { 18.0 }), font(14.0));
        for (f, y, room, text) in [(name, 23.0, 126.0, title), (small, 41.0, 130.0, note)] {
            if free {
                let x = r.x + 125.0;
                s.put_centered_fit(g, f, x + 1.0, r.y + y + 1.5, room, text, rgba(0.45, 0.2, 0.02, 0.85));
                s.put_centered_fit(g, f, x, r.y + y, room, text, rgb(1.0, 1.0, 1.0));
            } else {
                s.put_centered_fit(g, f, r.x + 92.0, r.y + y, room, text, crate::info_ui::c15(ink));
            }
        }
    }

    /// The button on the screen in view.
    pub fn expansion_click(&mut self) {
        if let Some((set, _)) = self.expansion_offer() {
            self.expansion_get(set);
        }
    }

    /// Yes in a box of this file's: Try again, or the island's.
    pub fn expansion_yes(&mut self) {
        self.expansion_get(self.expansion.set);
    }

    /// Gets a pack, or only switches it on when it is already here and up to date.
    fn expansion_get(&mut self, set: usize) {
        if self.expansion.job.is_some() {
            return;
        }
        self.expansion.set = set;
        self.expansion.ask = false;
        self.expansion.updating = self.set_on(set);
        self.hover = -1;
        if self.set_installed(set).is_some() && !self.set_on(set) {
            return self.expansion_start();
        }
        let url = self.expansion.address().to_string();
        self.expansion.job = Some(Job::Index(crate::net::get(&url, MAX_INDEX)));
    }

    /// Whether the index's entry is newer than the pack that is here.
    fn out_of_date(&self, set: usize, e: &Entry) -> bool {
        Version::parse(&e.version).is_ok_and(|v| self.set_installed(set).is_some_and(|have| v > have))
    }

    /// What one click gets out of an index: the button's pack first, and with it any other that is on and out of date.
    fn expansion_wanted(&self, index: &[u8]) -> Result<Vec<Entry>, String> {
        let mut all = vec![entry(index, SETS[self.expansion.set].id)?];
        if self.expansion.updating && !self.out_of_date(self.expansion.set, &all[0]) {
            all.clear();
        }
        for set in (0..SETS.len()).filter(|&s| s != self.expansion.set && self.set_on(s)) {
            all.extend(entry(index, SETS[set].id).ok().filter(|e| self.out_of_date(set, e)));
        }
        if self.expansion.updating {
            return Ok(all);
        }
        // the HD pictures of all the worlds there are come with one click
        for &(hd, of) in HD_OF.iter().filter(|&&(hd, _)| is_hd(self.expansion.set) && hd != self.expansion.set) {
            if self.set_on(of) && self.set_installed(hd).is_none() {
                all.extend(entry(index, SETS[hd].id).ok());
            }
        }
        Ok(all)
    }

    /// Starts the download of the next pack of `rest`; None when all are here.
    fn expansion_next(&mut self) -> Option<Job> {
        if self.expansion.rest.is_empty() {
            return None;
        }
        let e = self.expansion.rest.remove(0);
        let url = index::resolve_url(self.expansion.address(), &e.url);
        println!("expansion: downloading {} {} from {url}", e.id, e.version);
        Some(Job::Pack(crate::net::get(&url, e.size.min(index::MAX_PACK_SIZE)), Box::new(e)))
    }

    /// Cancel: the download stops, and nothing is kept of it.
    pub fn expansion_stop(&mut self) {
        if !matches!(self.expansion.job, Some(Job::Install(_))) {
            self.expansion.job = None;
            self.expansion.rest.clear();
        }
    }

    /// Each frame: how far it is, in the game's box, and the next step once one is done.
    pub fn poll_expansion(&mut self) {
        self.expansion_look_for_newer();
        self.expansion_thank();
        self.expansion_ask();
        let Some(job) = self.expansion.job.as_mut() else { return };
        // the next step: a job, or None for the next pack
        let next = match job {
            Job::Index(r) => match r.poll() {
                None => None,
                Some(r) => Some(r.and_then(|d| self.expansion_wanted(&d)).map(|all| {
                    self.expansion.rest = all;
                    None
                })),
            },
            Job::Pack(r, e) => r.poll().map(|r| {
                r.map(|data| {
                    let e = e.clone();
                    Some(Job::Install(beside(move || {
                        let found = sg_core::packs::discover(&content::pack_dirs());
                        index::install(&e, &data, &save_dir().join("packs"), &found)
                    })))
                })
            }),
            Job::Install(rx) => match rx.try_recv() {
                Ok(r) => Some(r.map(|p| {
                    println!("expansion: installed as {}", p.display());
                    None
                })),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("the installation stopped".into())),
            },
        };
        match next {
            None => {}
            Some(Ok(Some(j))) => self.expansion.job = Some(j),
            Some(Ok(None)) => match self.expansion_next() {
                Some(j) => self.expansion.job = Some(j),
                None => return self.expansion_start(),
            },
            Some(Err(e)) => return self.expansion_failed(&e),
        }
        self.expansion_progress();
    }

    /// The box while it is on its way. It gives way to any other box, and comes back when it was clicked away.
    fn expansion_progress(&mut self) {
        let installing = if is_hd(self.expansion.set) { "STR_EXPANSION_HD_INSTALLING" } else { "STR_EXPANSION_INSTALLING" };
        let (text, stop) = match &self.expansion.job {
            Some(Job::Index(_)) => (trf("STR_EXPANSION_ASKING", &[("NAME", &tr(SETS[self.expansion.set].name))]), true),
            Some(Job::Pack(r, e)) => {
                let of = mb(e.size);
                let text = match r.done() {
                    Some(n) => trf("STR_EXPANSION_DOWNLOADING", &[("NAME", &e.name), ("DONE", &mb(n).min(of)), ("TOTAL", &of)]),
                    None => trf("STR_EXPANSION_DOWNLOADING_ALL", &[("NAME", &e.name), ("TOTAL", &of)]),
                };
                (text, true)
            }
            Some(Job::Install(_)) => (tr(installing).to_string(), false),
            None => return,
        };
        let mut lines = wrap(&text, 560.0);
        if stop {
            lines.push(format!(" {}", tr("STR_EXPANSION_CANCEL")));
        }
        let ours = |n: &Notice| n.confirm == Some(Action::ExpansionStop) || n.lines.first().is_some_and(|l| tr(installing).starts_with(l));
        match &self.notice {
            Some(n) if !ours(n) || n.lines == lines => {}
            old => {
                let sel = old.as_ref().and_then(|n| n.sel);
                self.notice = Some(Notice { lines, confirm: stop.then_some(Action::ExpansionStop), alt: None, sel });
            }
        }
    }

    /// Switches the button's pack on and starts the game again on it.
    fn expansion_start(&mut self) {
        self.expansion.job = None;
        self.notice = None;
        self.content.rediscover();
        let set = &SETS[self.expansion.set];
        if !self.content_switch_on(set.id) {
            return self.expansion_failed("the pack was not found after it was installed");
        }
        let hd = is_hd(self.expansion.set);
        if hd {
            for &(hd, of) in &HD_OF {
                if self.set_on(of) && self.set_installed(hd).is_some() {
                    self.content_switch_on(SETS[hd].id);
                }
            }
        }
        self.expansion.newer = Default::default();
        self.expansion.offers.clear();
        let updated = std::mem::take(&mut self.expansion.updating);
        let name = [("NAME", &tr(set.name) as &dyn std::fmt::Display)];
        let thanks = self.expansion_thanks_later();
        if CAN_RESTART {
            self.release_audio();
            // (an update takes the player nowhere new)
            if !updated {
                std::env::set_var(NEW_ENV, "1");
            }
            let note = match self.set_installed(self.expansion.set) {
                // (the thank-you box says that it is ready)
                _ if thanks => String::new(),
                Some(v) if updated => trf("STR_EXPANSION_UPDATED", &[name[0], ("VERSION", &v)]),
                _ => trf(if hd { "STR_EXPANSION_HD_READY" } else { "STR_EXPANSION_READY" }, &name),
            };
            let e = crate::gamefiles::restart_with(&note, None, &[]);
            std::env::remove_var(NEW_ENV);
            eprintln!("restart: {e}");
        }
        #[cfg(target_os = "android")]
        crate::android::restart();
        if cfg!(target_arch = "wasm32") {
            let mut lines = wrap(&trf("STR_EXPANSION_RELOAD", &name), 560.0);
            lines.push(format!(" {}", tr("STR_EXPANSION_RELOAD_NOW")));
            lines.push(format!(" {}", tr("STR_GAME_FILES_NOT_NOW")));
            self.notice = Some(Notice { lines, confirm: Some(Action::ExpansionReload), alt: None, sel: Some(0) });
            return;
        }
        self.show_notice(&trf(if hd { "STR_EXPANSION_HD_RESTART" } else { "STR_EXPANSION_RESTART" }, &name));
    }

    /// The program was started again on the new pack: the world map opens on the globe's other side, once.
    /// True when it was (the launcher stays away then: the player is on the way to the new worlds).
    pub fn expansion_after_restart(&mut self) -> bool {
        let new = std::env::var_os(NEW_ENV).is_some_and(|v| !v.is_empty());
        if new {
            std::env::remove_var(NEW_ENV);
            self.info.world_east = self.expansion_on();
        }
        new
    }

    fn expansion_failed(&mut self, why: &str) {
        crate::bugreport::warn(&format!("expansion: {why}"));
        self.expansion.job = None;
        self.expansion.rest.clear();
        // the address is not news to the player (net.rs puts it first)
        let why = why.split_once(": ").filter(|(url, _)| url.contains("://")).map_or(why, |(_, w)| w);
        let why = if why.starts_with("the checksum") { tr("STR_EXPANSION_DAMAGED") } else { why };
        let mut lines = wrap(&trf("STR_EXPANSION_FAILED", &[("NAME", &tr(SETS[self.expansion.set].name)), ("ERROR", &why)]), 560.0);
        lines.push(format!(" {}", tr("STR_EXPANSION_TRY_AGAIN")));
        lines.push(format!(" {}", tr("STR_GAME_FILES_NOT_NOW")));
        self.notice = Some(Notice { lines, confirm: Some(Action::Expansion), alt: None, sel: Some(0) });
    }

    /// On the title menu of a game that has the expansion: whether there is a newer one, asked once and without a word when
    /// it cannot be told. What it finds is offered in a box while the player has the start up check ticked.
    fn expansion_look_for_newer(&mut self) {
        if !self.expansion.checked && self.screen == Screen::Menu {
            self.expansion.checked = true;
            self.expansion_check();
            self.expansion.ask = crate::extras::update_check();
        }
        let Some(r) = self.expansion.check.as_mut().and_then(|r| r.poll()) else { return };
        self.expansion.check = None;
        self.expansion.offers.clear();
        for set in 0..SETS.len() {
            self.expansion.listed[set] = r.as_ref().is_ok_and(|d| entry(d, SETS[set].id).is_ok());
            if !self.set_on(set) {
                continue;
            }
            match r.as_ref().map_err(|e| e.clone()).and_then(|d| entry(d, SETS[set].id)) {
                Ok(e) => {
                    self.expansion.newer[set] = self.out_of_date(set, &e);
                    if self.expansion.newer[set] {
                        println!("expansion: {} {} is out", e.id, e.version);
                        self.expansion.offers.push((set, e));
                    }
                }
                Err(e) => crate::bugreport::warn(&format!("expansion (is there a newer one): {e}")),
            }
        }
    }

    /// Asks the index which versions there are (also with "Check for updates", update.rs), once at a time.
    pub fn expansion_check(&mut self) {
        let url = self.expansion.address().to_string();
        if self.expansion_on() && content::FIND_MORE && !url.is_empty() && !self.expansion_busy() {
            self.expansion.check = Some(crate::net::get(&url, MAX_INDEX));
        }
    }

    /// Whether that answer is still on its way.
    pub fn expansion_checking(&self) -> bool {
        self.expansion.check.is_some()
    }

    /// The start up check's box, once the title menu is there and no other box is (the game's own update comes first).
    fn expansion_ask(&mut self) {
        let wait = self.expansion_busy() || self.update_busy() || self.notice.is_some() || self.popup.is_some();
        if !self.expansion.ask || self.screen != Screen::Menu || wait {
            return;
        }
        self.expansion.ask = false;
        if worth_asking(&self.expansion.offers, &crate::settings_file::read()[SKIP_KEY]) {
            self.expansion_offer_update(true);
        }
    }

    /// The box that says a newer version is out; false when there is none. `auto` for the start up check, whose box can skip
    /// the version. In the middle of a game it only says where to get it, as the game starts again on it.
    pub fn expansion_offer_update(&mut self, auto: bool) -> bool {
        let Some((set, e)) = self.expansion.offers.first() else { return false };
        let (set, current) = (*set, self.set_installed(*set).map(|v| v.to_string()).unwrap_or_default());
        let size = mb(self.expansion.offers.iter().map(|(_, e)| e.size).sum());
        let said =
            [("NAME", &tr(SETS[set].name) as &dyn std::fmt::Display), ("VERSION", &e.version), ("CURRENT", &current), ("SIZE", &size)];
        // (one line, then an empty one: the free set's box has a band behind its first)
        let mut lines = vec![trf("STR_EXPANSION_NEWER", &said), String::new()];
        self.expansion.ask = false;
        if self.screen != Screen::Menu {
            lines.extend(wrap(tr("STR_EXPANSION_NEWER_TITLE"), 560.0));
            self.notice = Some(Notice { lines, confirm: None, alt: None, sel: None });
            return true;
        }
        lines.extend(wrap(&trf("STR_EXPANSION_NEWER_SIZE", &said), 520.0));
        self.expansion.set = set;
        lines.push(format!(" {}", tr("STR_UPDATE_NOW")));
        if auto {
            lines.push(format!(" {}", tr("STR_UPDATE_SKIP")));
        }
        lines.push(format!(" {}", tr("STR_GAME_FILES_NOT_NOW")));
        self.notice = Some(Notice { lines, confirm: Some(Action::Expansion), alt: auto.then_some(Action::ExpansionSkip), sel: Some(0) });
        true
    }

    /// "Skip this version": these versions are not offered at start again. The button stays.
    pub fn expansion_skip(&mut self) {
        let mut v = crate::settings_file::read();
        if !v.is_object() {
            v = serde_json::json!({});
        }
        if !v[SKIP_KEY].is_object() {
            v[SKIP_KEY] = serde_json::json!({});
        }
        for (_, e) in &self.expansion.offers {
            println!("expansion: skipping {} {}", e.id, e.version);
            v[SKIP_KEY][&e.id] = e.version.clone().into();
        }
        crate::settings_file::write(&v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_index_must_list_the_expansion() {
        let list = |id: &str, size: u64| {
            format!(
                r#"{{"packs":[{{"id":"{id}","name":"N","version":"1.2","kind":"mod","licence":"CC0-1.0","url":"a.zip","sha256":"{}","size":{size}}}]}}"#,
                "0".repeat(64)
            )
        };
        let id = SETS[MAIN].id;
        assert_eq!(entry(list(id, 9).as_bytes(), id).unwrap().version, "1.2");
        assert!(entry(list(id, 9).as_bytes(), SETS[MORE].id).unwrap_err().contains(SETS[MORE].id));
        assert!(entry(list(id, 0).as_bytes(), id).unwrap_err().contains("size"), "the entry's own problem is told");
        assert!(entry(b"<html>", id).is_err());
    }

    #[test]
    fn a_skipped_version_is_not_asked_about_again() {
        let offer = |set: usize, version: &str| {
            let text = format!(
                r#"{{"packs":[{{"id":"{}","name":"N","version":"{version}","kind":"mod","licence":"CC0-1.0","url":"a.zip","sha256":"{}","size":9}}]}}"#,
                SETS[set].id,
                "0".repeat(64)
            );
            (set, entry(text.as_bytes(), SETS[set].id).unwrap())
        };
        let none = serde_json::Value::Null;
        let skip = serde_json::json!({ SETS[MAIN].id: "1.0.1" });
        assert!(!worth_asking(&[], &none));
        assert!(worth_asking(&[offer(MAIN, "1.0.1")], &none));
        assert!(!worth_asking(&[offer(MAIN, "1.0.1")], &skip));
        assert!(worth_asking(&[offer(MAIN, "1.0.2")], &skip));
        assert!(worth_asking(&[offer(MAIN, "1.0.1"), offer(2, "1.0.1")], &skip), "the HD pictures were not skipped");
        assert!(worth_asking(&[offer(MAIN, "1.0.1")], &serde_json::json!({ SETS[MAIN].id: "garbage" })));
    }

    /// The island is on the globe, and no world's pin is so near that one takes the other's clicks.
    #[test]
    fn the_island_is_clear_of_the_pins() {
        let (gx, gy, r) = crate::world_ui::GLOBE;
        assert!((ISLAND.0 - gx).hypot(ISLAND.1 - gy) + ISLAND_SIZE.1 / 2.0 < r - 5.0);
        let worlds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../worlds");
        // the worlds are a download of their own: without them beside the code there are no pins to check
        let Ok(dirs) = std::fs::read_dir(worlds) else { return };
        let mut seen = 0;
        for w in dirs.flatten() {
            let Ok(text) = std::fs::read_to_string(w.path().join("data/properties.toml")) else { continue };
            let at = |key: &str| {
                text.lines()
                    .find_map(|l| l.trim().strip_prefix(key)?.trim().strip_prefix('=')?.split('#').next()?.trim().parse::<f32>().ok())
            };
            let (Some(x), Some(y)) = (at("map_x"), at("map_y")) else { continue };
            seen += 1;
            assert!((x - ISLAND.0).hypot(y - ISLAND.1) > 30.0 + ISLAND_REACH, "{:?}", w.path());
        }
        assert!(seen >= 10, "{seen}");
    }

    #[test]
    fn hd_pictures_go_with_their_worlds() {
        for (hd, of) in HD_OF {
            assert_eq!(SETS[hd].id, format!("{}-hd", SETS[of].id));
            assert!(only_pictures(SETS[hd].id) && !only_pictures(SETS[of].id));
        }
    }

    #[test]
    fn the_thank_you_box_says_it_is_free_and_has_two_answers() {
        let l = thanks_lines();
        let options: Vec<_> = l.iter().filter(|s| s.starts_with(' ')).map(|s| s.trim()).collect();
        assert_eq!(options, [tr("STR_EXPANSION_DONATE"), tr("STR_EXPANSION_PLAY")]);
        assert!(l.join(" ").contains("free"));
    }

    #[test]
    fn megabytes_are_whole() {
        assert_eq!([mb(1), mb(3 << 20), mb((3 << 20) + (700 << 10))], [1, 3, 4]);
    }
}
