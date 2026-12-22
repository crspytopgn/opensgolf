//! Compare with the original (the port's own; docs/PLAYING.md, "Compare with the original"): one key (Shift+F7 unless
//! moved in Change keys) or a three-finger tap on a touch screen shows the course the way the original game draws it, and
//! the same key again brings back the player's own look. It is only a peek: nothing is saved, and the player's choices
//! come back exactly as they were.
//!
//! What flips is the look alone: Enhanced graphics' master switch (with it every shader effect, the smooth camera and the
//! rest of Enhanced) and the interface extras that only change how things are drawn ([`LOOK`]). The game's rules stay as they
//! are: the gameplay extras (sg_core::extras) and "Fix original bugs" do not change in the middle of a game, so a
//! multiplayer game or the weekly challenge plays on the same as before. HD art, pixel-perfect scaling, the frame rate cap
//! and v-sync are display settings and stay too.
//!
//! Anything that could save settings while the original's look shows (Preferences, the Extras box, the pause menu, another
//! screen) first brings the player's look back ([`App::compare_frame`]), so the peek can never be saved by mistake.
use crate::app::{App, Screen};
use crate::gfx::Gfx;
use crate::ui::Image;
use std::cell::Cell;

/// The player's own look, kept while the original's shows.
#[derive(Clone, Copy)]
struct Kept {
    enh: crate::enhanced::Settings,
    ui: crate::extras::Settings,
    /// The camera past the original's (More zoom and tilt) comes back with it.
    tilt: f32,
    zoom: f32,
}

thread_local! {
    static KEPT: Cell<Option<Kept>> = const { Cell::new(None) };
}

/// Whether the original's look shows now (a peek is under way).
pub fn active() -> bool {
    KEPT.with(|k| k.get().is_some())
}

/// The interface extras that change only how the game looks, off in the original's look. The rest (screens, keys, what a
/// click does, autosave) stay: they change nothing on the screen until they are used. The wide interface stays too: it is on
/// for every new player, and the HUD jumping to the middle would only get in the way of comparing the course.
fn original_ui(mut ui: crate::extras::Settings) -> crate::extras::Settings {
    ui.dark_menus = false;
    ui.camera_more = false;
    ui.shore_corners = false;
    ui.high_ground = false;
    ui.sky_beyond = false;
    ui.land_beyond = false;
    ui.clear_histograph = false;
    ui.expressive_faces = false;
    ui
}

/// Enhanced graphics as the original draws: Classic, the bug fixes and the display settings kept.
fn original_enh(mut e: crate::enhanced::Settings) -> crate::enhanced::Settings {
    e.enabled = false;
    e
}

/// Whether the player's look differs from the original's at all (nothing to compare when it does not).
pub fn differs(enh: &crate::enhanced::Settings, ui: &crate::extras::Settings) -> bool {
    original_enh(*enh) != *enh || original_ui(*ui) != *ui
}

/// The interface extras that [`original_ui`] turns off, as the Keyboard and guide pages list them (tests keep it honest).
#[cfg(test)]
const LOOK: &[&str] = &[
    "STR_EXTRAS_DARK_MENUS",
    "STR_EXTRAS_CAMERA_MORE",
    "STR_EXTRAS_SHORE_CORNERS",
    "STR_EXTRAS_HIGH_GROUND",
    "STR_EXTRAS_SKY_BEYOND",
    "STR_EXTRAS_LAND_BEYOND",
    "STR_EXTRAS_CLEAR_HISTOGRAPH",
    "STR_EXTRAS_EXPRESSIVE_FACES",
];

impl App {
    /// The compare key or the three-finger tap: the original's look, or back to the player's. Returns true when the caller
    /// has to load the interface art again (main.rs load_art), as after a change in Preferences.
    pub fn toggle_compare(&mut self, g: &mut Gfx) -> bool {
        if let Some(k) = KEPT.with(|c| c.take()) {
            let reload = self.compare_put(g, k.enh, k.ui);
            self.tilt = k.tilt;
            self.zoom = k.zoom;
            self.compare_until = self.clock + 1.5;
            self.ui_sound(0x18);
            return reload;
        }
        let (enh, ui) = (crate::enhanced::settings(), crate::extras::settings());
        if !differs(&enh, &ui) {
            // already the original's look: say so rather than seem to do nothing
            self.compare_until = self.clock + 2.5;
            self.compare_same = true;
            return false;
        }
        KEPT.with(|c| c.set(Some(Kept { enh, ui, tilt: self.tilt, zoom: self.zoom })));
        self.compare_same = false;
        self.ui_sound(0x18);
        self.compare_put(g, original_enh(enh), original_ui(ui))
    }

    /// Puts a look in use without saving it.
    fn compare_put(&mut self, g: &mut Gfx, enh: crate::enhanced::Settings, ui: crate::extras::Settings) -> bool {
        // both looks' textures kept from now on, so that every press after the first switches at once (gfx.rs)
        crate::gfx::keep_textures();
        crate::extras::set(ui);
        self.apply_enhanced_unsaved(g, enh)
    }

    /// Once a frame: the player's look back before anything could save settings or leave the course (a box, another
    /// screen). Returns true when the interface art has to be loaded again.
    pub fn compare_frame(&mut self, g: &mut Gfx) -> bool {
        if !active() {
            return false;
        }
        if self.screen == Screen::Play && self.popup.is_none() && self.prefs_stack.is_empty() {
            return false;
        }
        self.toggle_compare(g)
    }

    /// The label while the original's look shows ("Original look: Shift+F7 for yours"), and for a moment after the
    /// player's comes back ("Your look"), or when there was nothing to compare. Top middle, under the Paused line.
    pub fn draw_compare(&self, g: &mut Gfx, s: &crate::ui::Screen) {
        use sg_core::lang::{tr, trf};
        // on a touch screen the three-finger tap, which is all a phone has
        let key = if self.xs.touched { tr("STR_COMPARE_TOUCH").to_string() } else { crate::controls::key_label("compare") };
        let t = if active() {
            trf("STR_COMPARE_ORIGINAL", &[("KEY", &key)])
        } else if self.clock < self.compare_until {
            if self.compare_same {
                tr("STR_COMPARE_SAME").to_string()
            } else {
                tr("STR_COMPARE_YOURS").to_string()
            }
        } else {
            return;
        };
        s.put_shadowed(g, crate::ui::F_MANUAL15, 400.0, 38.0, &t, crate::ui::rgb(1.0, 1.0, 0.75), true);
    }
}

/// The interface art of the other look (main.rs load_art), kept while the compare key is in use so that each press after
/// the first swaps it in at once instead of reading and decoding every picture again. Its textures stay alive (gfx.rs
/// `KeptTextures`). Any other load of the art (Preferences, a theme, HD) drops it.
#[derive(Default)]
pub struct ArtSet {
    /// Made for the original's look (or the player's own).
    original: bool,
    title_base: Image,
    title_un: Image,
    title_mo: Image,
    title_mo_parts: Vec<Image>,
    world_base: Image,
    diff_base: Image,
    diff_mo: Image,
    hud_art: Image,
    report_art: Image,
    dock_art: Image,
    theme_icons: [Image; 4],
    tool_tiles: [Image; 4],
    cliffs: Image,
    art: crate::screens_ui::Art,
    reports: crate::reports_ui::ReportArt,
    panel_art: crate::panels_ui::PanelArt,
    title_art: crate::files_ui::TitleArt,
    hud: crate::hud_ui::HudArt,
    info_art: crate::info_ui::InfoArt,
}

impl ArtSet {
    /// Trades this set's art with the game's.
    fn swap(&mut self, app: &mut App) {
        use std::mem::swap;
        swap(&mut self.title_base, &mut app.title_base);
        swap(&mut self.title_un, &mut app.title_un);
        swap(&mut self.title_mo, &mut app.title_mo);
        swap(&mut self.title_mo_parts, &mut app.title_mo_parts);
        swap(&mut self.world_base, &mut app.world_base);
        swap(&mut self.diff_base, &mut app.diff_base);
        swap(&mut self.diff_mo, &mut app.diff_mo);
        swap(&mut self.hud_art, &mut app.hud_art);
        swap(&mut self.report_art, &mut app.report_art);
        swap(&mut self.dock_art, &mut app.dock_art);
        swap(&mut self.theme_icons, &mut app.theme_icons);
        swap(&mut self.tool_tiles, &mut app.tool_tiles);
        swap(&mut self.cliffs, &mut app.cliffs);
        swap(&mut self.art, &mut app.art);
        swap(&mut self.reports, &mut app.reports);
        swap(&mut self.panel_art, &mut app.panel_art);
        swap(&mut self.title_art, &mut app.title.art);
        swap(&mut self.hud, &mut app.hud);
        swap(&mut self.info_art, &mut app.info.art);
    }
}

impl App {
    /// The interface art for the look just put in use (after [`App::toggle_compare`] asked for it): the kept set when it is
    /// that look's, otherwise loaded (`load`, main.rs load_art) with the art in use kept for the next press.
    pub fn compare_art(&mut self, g: &mut Gfx, load: fn(&mut App, &mut Gfx) -> bool) {
        let original = active();
        match self.compare_art.take() {
            Some(mut set) if set.original == original => {
                set.swap(self);
                set.original = !original;
                self.compare_art = Some(set);
                self.register_portraits(g);
            }
            _ => {
                let mut set = Box::new(ArtSet { original: !original, ..ArtSet::default() });
                set.swap(self);
                // the course's textures just kept (enhanced.rs reload_textures) stay kept through the load
                let tex = self.compare_tex.take();
                self.ui_ok &= load(self, g);
                self.compare_art = Some(set);
                self.compare_tex = tex;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_look_keeps_the_rules_and_display() {
        let mut e = crate::enhanced::Settings::DEFAULT;
        e.enabled = true;
        e.fix_original_bugs = false;
        e.frame_cap = 3;
        e.pixel_perfect = true;
        let o = original_enh(e);
        assert!(!o.enabled);
        assert_eq!((o.fix_original_bugs, o.frame_cap, o.pixel_perfect), (false, 3, true));
    }

    #[test]
    fn only_look_extras_flip() {
        let all = crate::extras::Settings::from_bits(u64::MAX >> (64 - crate::extras::UI_KEYS.len()));
        let o = original_ui(all);
        let (a, b) = (all.bits(), o.bits());
        let flipped: Vec<&str> =
            (0..crate::extras::UI_KEYS.len()).filter(|&i| (a ^ b) & 1 << i != 0).map(|i| crate::extras::UI_KEYS[i]).collect();
        assert_eq!(flipped, LOOK);
    }

    #[test]
    fn nothing_to_compare_with_the_original() {
        let (e, u) = (crate::enhanced::Settings::DEFAULT, crate::extras::Settings::ALL_OFF);
        assert!(!differs(&e, &u));
        assert!(differs(&crate::enhanced::Settings { enabled: true, ..e }, &u));
        assert!(differs(&e, &crate::extras::Settings { land_beyond: true, ..u }));
    }
}
