//! Enhanced graphics (docs/ENHANCED.md): an optional, non-original way of drawing the game for today's large and wide
//! screens, without changing any art. Text drawn from the TrueType fonts at the screen's own pixel size, interface art
//! with premultiplied alpha and mipmaps, the HUD held to the window's corners on wide windows, anisotropic filtering and
//! multisampling for the course, a smooth camera (continuous zoom, animated turns, panning with inertia) and the golfers,
//! balls, animals and fly-overs moved smoothly between the simulation's 87 ms ticks.
//!
//! Classic is the default and stays exactly as it is: every hook elsewhere asks one of this module's switches first
//! ([`native_text`], [`smooth_ui`], [`widescreen`], ...), which are all false while the master switch is off, so with
//! Enhanced off none of the new code runs and every frame is the same, pixel for pixel, as before Enhanced existed.
//! Nothing here touches the simulation: saves, the random generator and the game's rules are the same either way (the
//! rules that depend on the zoom read the nearest of the original's three levels, `App::exe_zoom`).
//!
//! Adding an option: give [`Settings`] a field (with `#[serde(default)]` it reads old settings files), add an
//! [`OptionEntry`] to [`OPTIONS`] with a text key in lang/en.txt, and ask for it through a switch like [`smooth_ui`]. The
//! Preferences screen (System Functions, Preferences, *Enhanced graphics...*) lists every entry of [`OPTIONS`] in order.
use crate::app::App;
use crate::gfx::Gfx;
use crate::ui::{rgba, Screen as Ui};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// The settings.json key of the Enhanced settings.
pub const SETTINGS_KEY: &str = "enhanced";

/// The Enhanced settings: the master switch and the options under it. An option only counts while `enabled` is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The master switch (off: Classic).
    pub enabled: bool,
    /// Text rasterised from the TrueType fonts at the screen's pixel size (layout unchanged).
    pub native_text: bool,
    /// Interface and sprite art with premultiplied alpha and mipmaps, colour-keyed art with smoothed outlines (edges.rs):
    /// clean edges at any scale.
    pub smooth_ui: bool,
    /// On windows wider (or taller) than 4:3 the HUD goes to the window's corners and edges; full-screen pages are
    /// framed.
    pub widescreen: bool,
    /// Anisotropic filtering of the course's textures (where the graphics driver offers it).
    pub terrain_filter: bool,
    /// 4x multisampling of the frame (desktop).
    pub msaa: bool,
    /// Continuous zoom, animated quarter turns, panning with inertia.
    pub smooth_camera: bool,
    /// Golfers, balls, animals, carts and fly-overs moved smoothly between the simulation's ticks.
    pub smooth_motion: bool,
    /// Photo mode may be opened (the C key, the camera button; photo.rs).
    pub photo_mode: bool,
    // the shader effects (fx.rs), each read through fx::sync
    /// Pixel-art scaling of magnified sprites and interface pictures (fx.rs).
    pub fx_scaler: bool,
    /// Settings files from before `fx_scaler_mode`: the sharp-bilinear filter was chosen (read, cleared when the filter is
    /// chosen again).
    pub fx_scaler_sharp: bool,
    /// The scaler's filter: 0 sharp bilinear, 1 edge-directed, 2 smooth (fx_smooth.rs).
    pub fx_scaler_mode: u8,
    /// Animated water: reflections, sparkle, shore foam.
    pub fx_water: bool,
    /// Per-pixel terrain light, ambient occlusion and soft relief shadows.
    pub fx_terrain_light: bool,
    /// The art's sprite shadows softened.
    pub fx_sprite_shadows: bool,
    /// A sky instead of black beyond the map.
    pub fx_sky: bool,
    /// Tilt-shift blur towards the screen's top and bottom.
    pub fx_tilt_shift: bool,
    /// Colour grading and vignette, per theme.
    pub fx_grading: bool,
    /// Bloom on the brightest highlights.
    pub fx_bloom: bool,
    /// The effects' quality: 0 low, 1 medium, 2 high.
    pub fx_quality: u8,
    /// Buildings, trees and the like cast shadows along the sun (fx_shadow.rs).
    pub fx_cast_shadows: bool,
    /// A soft fading trail behind balls in flight (fx_ball.rs).
    pub fx_ball_trail: bool,
    /// A puff of sand, a splash ring or a flick of grass where a ball lands (fx_ball.rs).
    pub fx_ball_impacts: bool,
    /// Morning, midday, sunset and dusk light following the game's clock (fx_light.rs).
    pub fx_time_of_day: bool,
    /// Drifting cloud shadows (fx_light.rs).
    pub fx_clouds: bool,
    /// Distance haze towards the top of the screen.
    pub fx_haze: bool,
    /// Light rain and darker light on some days.
    pub fx_rain: bool,
    /// Mist pooling in low ground in the morning.
    pub fx_mist: bool,
    /// Trees, buildings and golfers mirrored in the water, sun glitter, shore lapping (fx_reflect.rs).
    pub fx_reflections: bool,
    /// A wind each day: trees, palms and flags sway (fx_nature.rs).
    pub fx_wind: bool,
    /// Lit windows, lamps and fireflies at dusk (fx_night.rs).
    pub fx_evening_lights: bool,
    /// Spring blossom and autumn colours through the game's year (fx_nature.rs).
    pub fx_seasons: bool,
    /// Wet ground, puddles and rainbows after rain (fx_wet.rs).
    pub fx_after_rain: bool,
    /// Lightning in heavy rain (fx_wet.rs).
    pub fx_lightning: bool,
    /// Heat waves on desert courses: a warm, bleached midday, a heat haze, parched grass (fx_heat.rs).
    pub fx_heat: bool,
    /// Tiny tufts of grass standing up from the rough, swaying in the wind (fx_life.rs).
    pub fx_grass: bool,
    /// Contrast-adaptive sharpening of the finished picture (the composite in fx_glsl.rs).
    pub fx_sharpen: bool,
    /// Snow cover, falling snow and icy ponds early and late in the year (fx_winter.rs).
    pub fx_winter: bool,
    /// A gallery of spectators behind ropes round the last green (and the greens in play) at tournaments (fx_crowd.rs).
    /// Off by default; named apart from the earlier `fx_crowds` (on by default, spectators on the fairways) so settings
    /// saved with that one start with the gallery off.
    pub fx_gallery: bool,
    /// Birds overhead, butterflies over flower beds, autumn leaves falling (fx_life.rs).
    pub fx_life: bool,
    /// How long a day of light lasts: 0 short (a game month), 1 normal (three months), 2 long (six) (fx_light.rs).
    pub fx_day_length: u8,
    /// The water's own options (fx_water.rs): truer colour with depth, painterly waves, the shoreline, caustics, rain rings,
    /// life on the water, ice in the cold snap, spray round fountains and waterfalls.
    pub fx_water_colour: bool,
    pub fx_waves: bool,
    pub fx_shoreline: bool,
    pub fx_caustics: bool,
    pub fx_rain_rings: bool,
    pub fx_water_life: bool,
    pub fx_ice: bool,
    pub fx_spray: bool,
    /// Fix the original game's own bugs (docs/FIXES.md): on by default and, unlike every other option here, in Classic too
    /// (the master switch does not gate it); off plays the original's behaviour, bugs included. Crashes are fixed either way.
    pub fix_original_bugs: bool,
    /// The frame rate cap (framerate.rs CAPS: 30, 60, 120, 144, 240, uncapped). Counts in Classic too.
    pub frame_cap: u8,
    /// V-sync (the window's swap interval, from the next start; browsers always have it). Counts in Classic too.
    pub vsync: bool,
    /// The buildings' windows lit warm from dusk to dawn, with the time of day (fx_night.rs; the port's own).
    pub fx_window_lights: bool,
    /// Sprinklers watering a few fairway, green and tee tiles at dawn, with the time of day (fx_dawn.rs; the port's own).
    pub fx_sprinklers: bool,
    /// Frost on the grass on cold mornings early and late in the year where the theme has a winter, melting by late
    /// morning, with the time of day (fx_nature.rs, the terrain shader; the port's own).
    pub fx_frost: bool,
    /// Pixel-perfect scaling (the port's own): the 800 x 600 picture scaled by whole numbers only, its art sharp
    /// (nearest-neighbour), a border round it. Off by default; counts in Classic too, like the frame rate cap.
    pub pixel_perfect: bool,
    /// A brighter, bluer night with the time of day, so the course stays easy to read after dark (fx_light.rs; the
    /// port's own). Off by default.
    pub fx_bright_night: bool,
    /// Stars, the moon in its phases and now and then a shooting star in the night sky, with the time of day (fx_sky.rs;
    /// the port's own). Off by default.
    pub fx_night_sky: bool,
    /// Fireworks and confetti for the club's big moments: a hole-in-one, a tournament's end, the year's end (fx_fireworks.rs;
    /// the port's own). Off by default.
    pub fx_fireworks: bool,
    /// Mowing stripes along each hole's line on the fairways and tees, a checkerboard on the greens (fx_mow.rs; the
    /// port's own). Off by default.
    pub fx_mowing: bool,
    /// Faint wheel lines behind the buggies on the grass
    /// (fx_tracks.rs; the port's own). Off by default.
    pub fx_tracks: bool,
    /// Storm clouds on the heaviest rain days, fog banks on some mornings, hail in some summer showers and dust devils on
    /// desert afternoons (fx_storm.rs; the port's own). Off by default.
    pub fx_wild_weather: bool,
    /// With Beyond your land's blurred land: cars on the road, a train past the land and the lights of homes and a town
    /// after dark (fx_beyond_life.rs; the port's own). Off by default.
    pub fx_life_beyond: bool,
    /// Trees, buildings and golfers mirrored in the puddles after rain, rippled by the rain (fx_puddles.rs; the port's own). Off by default.
    pub fx_puddle_reflections: bool,
    /// Trees and buildings lit from the sun's side as the day goes on, golden at sunset (fx_relight.rs; the port's own).
    pub fx_sunlit: bool,
    /// Smoke from the chimneys of the buildings on cold mornings and evenings, drifting with the wind (fx_smoke.rs; the port's
    /// own).
    pub fx_chimney_smoke: bool,
    /// Bunkers lit and shaded as bowls by the sun (fx_bunker.rs).
    pub fx_bunkers: bool,
    /// Soft beams of light slanting through the trees and the morning mist at dawn and golden hour (fx_shafts.rs; the port's own). Off by default.
    pub fx_sun_shafts: bool,
    /// A wet sheen and drips on buildings, rocks and carts in and after rain (fx_wet.rs; the port's own). Off by default.
    pub fx_wet_shine: bool,
    /// Golfers hold an umbrella while they walk and wait in the rain (fx_umbrella.rs; the port's own).
    pub fx_umbrellas: bool,
    /// The rain, snow and heat waves the Weather that matters extra plays are drawn while it is on, with *Rain* and *Heat
    /// waves* off too (fx_light.rs `fx_draws_rain`; the port's own).
    pub fx_played_weather: bool,
    /// The course's render resolution (the port's own, render_scale.rs): 0 Auto, 1 100%, 2 75%, 3 50% of the window's
    /// pixels, scaled up to fill it; the interface stays at the window's own. Counts in Classic too, where Auto is 100%.
    pub render_scale: u8,
}

impl Settings {
    /// Enhanced off, every option ready for when it is turned on.
    pub const DEFAULT: Settings = Settings {
        enabled: false,
        native_text: true,
        smooth_ui: true,
        widescreen: true,
        terrain_filter: true,
        msaa: true,
        smooth_camera: true,
        smooth_motion: true,
        photo_mode: true,
        fx_scaler: true,
        fx_scaler_sharp: false,
        fx_scaler_mode: 2,
        fx_water: true,
        fx_terrain_light: true,
        fx_sprite_shadows: true,
        fx_sky: true,
        fx_tilt_shift: false,
        fx_grading: true,
        fx_bloom: true,
        fx_quality: 1,
        fx_cast_shadows: true,
        fx_ball_trail: true,
        fx_ball_impacts: true,
        fx_clouds: true,
        fx_haze: true,
        // the dusk lamps, lit windows, sprinklers, stars and sun shafts all need it (Michael, 2026-12-23: on)
        fx_time_of_day: true,
        // two that change the mood most are offered, not on by default
        fx_rain: false,
        fx_mist: false,
        fx_reflections: true,
        fx_wind: true,
        fx_evening_lights: true,
        fx_seasons: true,
        fx_after_rain: true,
        // a strong effect: offered, not on by default
        fx_lightning: false,
        // a strong look like the rain: offered, not on by default
        fx_heat: false,
        fx_grass: true,
        fx_sharpen: true,
        fx_winter: true,
        // offered, not on by default (Michael, 2026-11-28)
        fx_gallery: false,
        fx_life: true,
        fx_day_length: 1,
        fx_water_colour: true,
        fx_waves: true,
        fx_shoreline: true,
        fx_caustics: true,
        fx_rain_rings: true,
        fx_water_life: true,
        fx_ice: true,
        fx_spray: true,
        fix_original_bugs: true,
        frame_cap: crate::framerate::UNCAPPED,
        vsync: true,
        fx_window_lights: true,
        fx_sprinklers: true,
        fx_frost: true,
        // a different look of the whole picture: offered, not on by default
        pixel_perfect: false,
        // a different night than the effects have had: offered, not on by default
        fx_bright_night: false,
        // the port's own of 0.9.18 and later: the quiet ones on (Michael, 2026-12-23), the stronger looks offered
        fx_night_sky: true,
        fx_fireworks: true,
        fx_mowing: false,
        fx_tracks: true,
        fx_wild_weather: false,
        fx_life_beyond: true,
        fx_puddle_reflections: false,
        fx_sunlit: true,
        fx_chimney_smoke: true,
        fx_bunkers: true,
        fx_sun_shafts: true,
        fx_wet_shine: false,
        fx_umbrellas: true,
        fx_played_weather: true,
        render_scale: RENDER_AUTO,
    };
}

impl Settings {
    /// The scaler's filter (0 sharp bilinear, 1 edge-directed, 2 smooth), an older file's sharp-bilinear choice included.
    pub fn scaler_mode(&self) -> u8 {
        if self.fx_scaler_sharp {
            0
        } else {
            self.fx_scaler_mode.min(2)
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::DEFAULT
    }
}

thread_local! {
    static SETTINGS: Cell<Settings> = const { Cell::new(Settings::DEFAULT) };
}

/// The settings in use.
pub fn settings() -> Settings {
    SETTINGS.with(|s| s.get())
}

/// Puts settings in use (not saved; see `App::apply_enhanced`).
pub fn set(s: Settings) {
    SETTINGS.with(|c| c.set(s));
    page_state(s.enabled);
    // the simulation's own fixes follow the same setting (sg_core::fixes)
    sg_core::fixes::set(s.fix_original_bugs);
}

/// Tells the page whether Enhanced is on (web/opensgolf.js: it keeps Enhanced from coming back after the browser lost the
/// game's drawing).
fn page_state(on: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        #[link(wasm_import_module = "env")]
        extern "C" {
            fn sg_enhanced(on: u32);
        }
        // SAFETY: a plain call into the page's script with a number
        unsafe { sg_enhanced(on as u32) };
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

/// A frame was drawn and handed to the window (main.rs draw): the page's watch over the game's drawing hears of it
/// (web/opensgolf.js; issue #55).
pub fn frame_drawn() {
    #[cfg(target_arch = "wasm32")]
    {
        #[link(wasm_import_module = "env")]
        extern "C" {
            fn sg_frame_drawn();
        }
        // SAFETY: a plain call into the page's script, no arguments
        unsafe { sg_frame_drawn() };
    }
}

fn on(f: impl Fn(&Settings) -> bool) -> bool {
    let s = settings();
    s.enabled && f(&s)
}

pub fn native_text() -> bool {
    on(|s| s.native_text)
}
pub fn smooth_ui() -> bool {
    on(|s| s.smooth_ui)
}
/// Colour-keyed art (interface pictures, sprites) with smooth outlines at any size (edges.rs): part of the smooth interface
/// art option.
pub fn smooth_edges() -> bool {
    smooth_ui()
}
pub fn widescreen() -> bool {
    // pixel-perfect scaling keeps the picture 800 x 600 in its border: the HUD stays in it. With Classic graphics the
    // interface extra "the interface at the screen's edges" asks for the same (extras.rs wide_ui).
    let s = settings();
    // Playing upright (extras.rs portrait) needs the interface at the edges of the tall screen too.
    !s.pixel_perfect && ((s.enabled && s.widescreen) || crate::extras::wide_ui() || crate::extras::portrait())
}
pub fn terrain_filter() -> bool {
    on(|s| s.terrain_filter)
}
pub fn msaa() -> bool {
    on(|s| s.msaa)
}
pub fn smooth_camera() -> bool {
    on(|s| s.smooth_camera)
}
pub fn smooth_motion() -> bool {
    on(|s| s.smooth_motion)
}
pub fn photo_mode() -> bool {
    on(|s| s.photo_mode)
}
/// Pixel-perfect scaling (the port's own; ui::view_scale): not under the master switch, so Classic can have it too.
pub fn pixel_perfect() -> bool {
    settings().pixel_perfect
}

/// The render resolution settings (`Settings::render_scale`).
pub const RENDER_AUTO: u8 = 0;
pub const RENDER_100: u8 = 1;
pub const RENDER_75: u8 = 2;
pub const RENDER_50: u8 = 3;

/// The course is never drawn at fewer pixels than this (about 1280 x 720) by Auto or by the frame rate guard: below it
/// the picture turns soft for little gain.
const RENDER_MIN_PIXELS: f32 = 1280.0 * 720.0;

/// Auto lowers the resolution above this many pixels (a bit over 1920 x 1200) on built-in graphics.
const AUTO_FROM_PIXELS: f32 = 2.4e6;

/// The part of the window's width and height the course is drawn at, for a window of `w` x `h` pixels: 1 (all of it),
/// 0.75 or 0.5. Auto: 1 in Classic and on a graphics card of its own; with Enhanced on built-in graphics (or a phone's)
/// on a big screen, the largest of 0.75 and 0.5 that keeps the course at about 1920 x 1200 pixels or fewer. Pixel-perfect
/// scaling keeps every pixel.
pub fn world_scale(w: f32, h: f32) -> f32 {
    let s = settings();
    scale_for(&s, w * h, built_in_graphics())
}

fn scale_for(s: &Settings, pixels: f32, built_in: bool) -> f32 {
    if s.pixel_perfect {
        return 1.0;
    }
    let k = match s.render_scale {
        RENDER_100 => 1.0,
        RENDER_75 => 0.75,
        RENDER_50 => 0.5,
        _ if s.enabled && built_in && pixels > AUTO_FROM_PIXELS => {
            if pixels * 0.5625 > AUTO_FROM_PIXELS {
                0.5
            } else {
                0.75
            }
        }
        _ => 1.0,
    };
    // never below about 720p (a small window keeps its pixels whatever the setting)
    if k < 1.0 && pixels * k * k < RENDER_MIN_PIXELS {
        (RENDER_MIN_PIXELS / pixels.max(1.0)).sqrt().min(1.0)
    } else {
        k
    }
}

/// Whether the graphics chip is one built into the processor (Intel's, AMD's APUs) or a phone's, by the driver's name for it.
fn built_in_graphics() -> bool {
    thread_local! {
        static BUILT_IN: Cell<Option<bool>> = const { Cell::new(None) };
    }
    if cfg!(test) {
        return false;
    }
    BUILT_IN.with(|b| {
        if let Some(v) = b.get() {
            return v;
        }
        let [vendor, renderer, ..] = crate::sysdiag::gl_strings();
        let v = is_built_in(&vendor, &renderer);
        b.set(Some(v));
        v
    })
}

fn is_built_in(vendor: &str, renderer: &str) -> bool {
    let r = renderer.to_ascii_lowercase();
    let v = vendor.to_ascii_lowercase();
    // Intel's own graphics cards (Arc A-series discrete) are not built in; everything else of Intel's is
    let intel = (v.contains("intel") || r.contains("intel")) && !r.contains("arc(tm) a") && !r.contains("arc a");
    // AMD's APUs report "AMD Radeon(TM) Graphics", "Radeon Vega 8 Graphics", "Radeon 780M" and the like; its cards have a
    // model number ("RX 6600")
    let amd_apu = (r.contains("radeon(tm) graphics") || r.contains("radeon graphics") || r.contains("vega"))
        || (r.contains("radeon")
            && (r.contains("680m") || r.contains("760m") || r.contains("780m") || r.contains("880m") || r.contains("890m")));
    // phones and tablets
    let mobile = r.contains("mali") || r.contains("adreno") || r.contains("powervr") || r.contains("videocore");
    intel || amd_apu || mobile
}
/// "Fix original bugs" (docs/FIXES.md): not under the master switch, so Classic gets the fixes too unless it is turned off.
pub fn fix_bugs() -> bool {
    settings().fix_original_bugs
}

/// What a change of an option needs before it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    /// Nothing: the option is read every frame.
    Nothing,
    /// The art is made again (textures carry the option).
    Art,
}

/// The pages of the Enhanced graphics screen (tabs along its top), by text key.
pub const PAGES: [&str; 5] = [
    "STR_ENHANCED_PAGE_DISPLAY",
    "STR_ENHANCED_PAGE_EFFECTS",
    "STR_ENHANCED_PAGE_ATMOSPHERE",
    "STR_ENHANCED_PAGE_WEATHER",
    "STR_ENHANCED_PAGE_WATER",
];
pub const DISPLAY: u8 = 0;
pub const EFFECTS: u8 = 1;
pub const ATMOSPHERE: u8 = 2;
pub const WEATHER: u8 = 3;
pub const WATER: u8 = 4;

/// One line of the Enhanced graphics screen.
pub struct OptionEntry {
    /// The settings.json field (for docs and tests).
    pub key: &'static str,
    /// The line's text key (lang/en.txt); the text starts with a space, as every option line of a pop-up box does. A
    /// setting with choices has a {VALUE} in it.
    pub label: &'static str,
    /// The page (tab) it is on: DISPLAY, EFFECTS, ATMOSPHERE, WEATHER or WATER.
    pub page: u8,
    /// The text keys of a setting's values when it has more than on and off (a click steps to the next); empty for a tick.
    pub choices: &'static [&'static str],
    pub get: fn(&Settings) -> u8,
    pub set: fn(&mut Settings, u8),
    pub reload: Reload,
}

macro_rules! tick {
    ($key:literal, $label:literal, $page:expr, $field:ident, $reload:expr) => {
        OptionEntry {
            key: $key,
            label: $label,
            page: $page,
            choices: &[],
            get: |s| s.$field as u8,
            set: |s, v| s.$field = v != 0,
            reload: $reload,
        }
    };
    ($key:literal, $label:literal, $page:expr, $field:ident) => {
        tick!($key, $label, $page, $field, Reload::Nothing)
    };
}

/// The options under the master switch, in the order the Enhanced graphics screen lists them on their pages.
pub const OPTIONS: &[OptionEntry] = &[
    tick!("native_text", "STR_ENHANCED_NATIVE_TEXT", DISPLAY, native_text),
    tick!("smooth_ui", "STR_ENHANCED_SMOOTH_UI", DISPLAY, smooth_ui, Reload::Art),
    tick!("widescreen", "STR_ENHANCED_WIDESCREEN", DISPLAY, widescreen),
    tick!("terrain_filter", "STR_ENHANCED_TERRAIN_FILTER", DISPLAY, terrain_filter, Reload::Art),
    tick!("msaa", "STR_ENHANCED_MSAA", DISPLAY, msaa),
    tick!("smooth_camera", "STR_ENHANCED_SMOOTH_CAMERA", DISPLAY, smooth_camera),
    tick!("smooth_motion", "STR_ENHANCED_SMOOTH_MOTION", DISPLAY, smooth_motion),
    tick!("photo_mode", "STR_ENHANCED_PHOTO_MODE", DISPLAY, photo_mode),
    // "Fix the original game's bugs" (`fix_original_bugs`) is kept with these settings but is a plain Preferences line
    // (Preferences > More, prefs_ui.rs): it is no graphics option and counts in Classic too
    // the port's frame rate settings (framerate.rs): they count with Enhanced graphics off too
    OptionEntry {
        key: "frame_cap",
        label: "STR_ENHANCED_FRAME_CAP",
        page: DISPLAY,
        choices: &[
            "STR_FRAME_CAP_30",
            "STR_FRAME_CAP_60",
            "STR_FRAME_CAP_120",
            "STR_FRAME_CAP_144",
            "STR_FRAME_CAP_240",
            "STR_FRAME_CAP_NONE",
        ],
        get: |s| s.frame_cap.min(crate::framerate::UNCAPPED),
        set: |s, v| s.frame_cap = v.min(crate::framerate::UNCAPPED),
        reload: Reload::Nothing,
    },
    OptionEntry {
        key: "vsync",
        label: if cfg!(target_arch = "wasm32") { "STR_ENHANCED_VSYNC_BROWSER" } else { "STR_ENHANCED_VSYNC" },
        page: DISPLAY,
        choices: &[],
        get: |s| s.vsync as u8,
        // a browser always draws on the display's refresh
        set: |s, v| s.vsync = v != 0 || cfg!(target_arch = "wasm32"),
        reload: Reload::Nothing,
    },
    OptionEntry {
        key: "render_scale",
        label: "STR_ENHANCED_RENDER_SCALE",
        page: DISPLAY,
        choices: &["STR_RENDER_SCALE_AUTO", "STR_RENDER_SCALE_100", "STR_RENDER_SCALE_75", "STR_RENDER_SCALE_50"],
        get: |s| s.render_scale.min(RENDER_50),
        set: |s, v| s.render_scale = v.min(RENDER_50),
        reload: Reload::Nothing,
    },
    tick!("fx_scaler", "STR_ENHANCED_FX_SCALER", EFFECTS, fx_scaler),
    OptionEntry {
        key: "fx_scaler_mode",
        label: "STR_ENHANCED_FX_SCALER_MODE",
        page: EFFECTS,
        choices: &["STR_FX_SCALER_SHARP", "STR_FX_SCALER_EDGE", "STR_FX_SCALER_SMOOTH"],
        get: |s| s.scaler_mode(),
        set: |s, v| {
            s.fx_scaler_mode = v.min(2);
            s.fx_scaler_sharp = false;
        },
        reload: Reload::Nothing,
    },
    tick!("fx_water", "STR_ENHANCED_FX_WATER", EFFECTS, fx_water),
    tick!("fx_terrain_light", "STR_ENHANCED_FX_TERRAIN_LIGHT", EFFECTS, fx_terrain_light),
    tick!("fx_sprite_shadows", "STR_ENHANCED_FX_SPRITE_SHADOWS", EFFECTS, fx_sprite_shadows),
    tick!("fx_cast_shadows", "STR_ENHANCED_FX_CAST_SHADOWS", EFFECTS, fx_cast_shadows),
    tick!("fx_ball_trail", "STR_ENHANCED_FX_BALL_TRAIL", EFFECTS, fx_ball_trail),
    tick!("fx_ball_impacts", "STR_ENHANCED_FX_BALL_IMPACTS", EFFECTS, fx_ball_impacts),
    OptionEntry {
        key: "fx_quality",
        label: "STR_ENHANCED_FX_QUALITY",
        page: EFFECTS,
        choices: &["STR_FX_QUALITY_LOW", "STR_FX_QUALITY_MEDIUM", "STR_FX_QUALITY_HIGH"],
        get: |s| s.fx_quality.min(2),
        set: |s, v| s.fx_quality = v.min(2),
        reload: Reload::Nothing,
    },
    tick!("fx_sky", "STR_ENHANCED_FX_SKY", ATMOSPHERE, fx_sky),
    tick!("fx_time_of_day", "STR_ENHANCED_FX_TIME_OF_DAY", ATMOSPHERE, fx_time_of_day),
    OptionEntry {
        key: "fx_day_length",
        label: "STR_ENHANCED_FX_DAY_LENGTH",
        page: ATMOSPHERE,
        choices: &["STR_FX_DAY_SHORT", "STR_FX_DAY_NORMAL", "STR_FX_DAY_LONG"],
        get: |s| s.fx_day_length.min(2),
        set: |s, v| s.fx_day_length = v.min(2),
        reload: Reload::Nothing,
    },
    tick!("fx_evening_lights", "STR_ENHANCED_FX_EVENING_LIGHTS", ATMOSPHERE, fx_evening_lights),
    tick!("fx_clouds", "STR_ENHANCED_FX_CLOUDS", ATMOSPHERE, fx_clouds),
    tick!("fx_haze", "STR_ENHANCED_FX_HAZE", ATMOSPHERE, fx_haze),
    tick!("fx_reflections", "STR_ENHANCED_FX_REFLECTIONS", ATMOSPHERE, fx_reflections),
    tick!("fx_tilt_shift", "STR_ENHANCED_FX_TILT_SHIFT", ATMOSPHERE, fx_tilt_shift),
    tick!("fx_grading", "STR_ENHANCED_FX_GRADING", ATMOSPHERE, fx_grading),
    tick!("fx_bloom", "STR_ENHANCED_FX_BLOOM", ATMOSPHERE, fx_bloom),
    tick!("fx_rain", "STR_ENHANCED_FX_RAIN", WEATHER, fx_rain),
    // the port's own: what Weather that matters plays is drawn, without the ticks of its own
    tick!("fx_played_weather", "STR_ENHANCED_FX_PLAYED_WEATHER", WEATHER, fx_played_weather),
    tick!("fx_after_rain", "STR_ENHANCED_FX_AFTER_RAIN", WEATHER, fx_after_rain),
    tick!("fx_lightning", "STR_ENHANCED_FX_LIGHTNING", WEATHER, fx_lightning),
    tick!("fx_heat", "STR_ENHANCED_FX_HEAT", WEATHER, fx_heat),
    tick!("fx_grass", "STR_ENHANCED_FX_GRASS", EFFECTS, fx_grass),
    tick!("fx_sharpen", "STR_ENHANCED_FX_SHARPEN", EFFECTS, fx_sharpen),
    tick!("fx_winter", "STR_ENHANCED_FX_WINTER", WEATHER, fx_winter),
    tick!("fx_gallery", "STR_ENHANCED_FX_CROWDS", EFFECTS, fx_gallery),
    tick!("fx_life", "STR_ENHANCED_FX_LIFE", EFFECTS, fx_life),
    tick!("fx_mist", "STR_ENHANCED_FX_MIST", WEATHER, fx_mist),
    tick!("fx_wind", "STR_ENHANCED_FX_WIND", WEATHER, fx_wind),
    tick!("fx_seasons", "STR_ENHANCED_FX_SEASONS", WEATHER, fx_seasons),
    tick!("fx_water_colour", "STR_ENHANCED_FX_WATER_COLOUR", WATER, fx_water_colour),
    tick!("fx_waves", "STR_ENHANCED_FX_WAVES", WATER, fx_waves),
    tick!("fx_shoreline", "STR_ENHANCED_FX_SHORELINE", WATER, fx_shoreline),
    tick!("fx_caustics", "STR_ENHANCED_FX_CAUSTICS", WATER, fx_caustics),
    tick!("fx_rain_rings", "STR_ENHANCED_FX_RAIN_RINGS", WATER, fx_rain_rings),
    tick!("fx_water_life", "STR_ENHANCED_FX_WATER_LIFE", WATER, fx_water_life),
    tick!("fx_ice", "STR_ENHANCED_FX_ICE", WATER, fx_ice),
    tick!("fx_spray", "STR_ENHANCED_FX_SPRAY", WATER, fx_spray),
    // the port's own looks of 0.5: lit windows and dawn sprinklers (with the time of day), winter frost, and pixel-perfect
    // scaling (which counts with Enhanced graphics off too, like the frame rate settings)
    tick!("fx_window_lights", "STR_ENHANCED_FX_WINDOW_LIGHTS", ATMOSPHERE, fx_window_lights),
    tick!("fx_sprinklers", "STR_ENHANCED_FX_SPRINKLERS", ATMOSPHERE, fx_sprinklers),
    tick!("fx_frost", "STR_ENHANCED_FX_FROST", WEATHER, fx_frost),
    // the port's own of 0.8.4: a brighter, bluer night (with the time of day)
    tick!("fx_bright_night", "STR_ENHANCED_FX_BRIGHT_NIGHT", ATMOSPHERE, fx_bright_night),
    // the port's own of 0.9.18: the night sky (with the time of day) and fireworks for big moments
    tick!("fx_night_sky", "STR_ENHANCED_FX_NIGHT_SKY", ATMOSPHERE, fx_night_sky),
    tick!("fx_fireworks", "STR_ENHANCED_FX_FIREWORKS", EFFECTS, fx_fireworks),
    tick!("fx_mowing", "STR_ENHANCED_FX_MOWING", EFFECTS, fx_mowing),
    tick!("fx_tracks", "STR_ENHANCED_FX_TRACKS", EFFECTS, fx_tracks),
    tick!("fx_wild_weather", "STR_ENHANCED_FX_WILD_WEATHER", WEATHER, fx_wild_weather),
    tick!("fx_life_beyond", "STR_ENHANCED_FX_LIFE_BEYOND", EFFECTS, fx_life_beyond),
    tick!("fx_puddle_reflections", "STR_ENHANCED_FX_PUDDLE_REFLECTIONS", WEATHER, fx_puddle_reflections),
    tick!("fx_sunlit", "STR_ENHANCED_FX_SUNLIT", ATMOSPHERE, fx_sunlit),
    tick!("fx_chimney_smoke", "STR_ENHANCED_FX_CHIMNEY_SMOKE", ATMOSPHERE, fx_chimney_smoke),
    tick!("fx_bunkers", "STR_ENHANCED_FX_BUNKERS", ATMOSPHERE, fx_bunkers),
    tick!("fx_sun_shafts", "STR_ENHANCED_FX_SUN_SHAFTS", ATMOSPHERE, fx_sun_shafts),
    tick!("fx_wet_shine", "STR_ENHANCED_FX_WET_SHINE", WEATHER, fx_wet_shine),
    tick!("fx_umbrellas", "STR_ENHANCED_FX_UMBRELLAS", WEATHER, fx_umbrellas),
    tick!("pixel_perfect", "STR_ENHANCED_PIXEL_PERFECT", DISPLAY, pixel_perfect, Reload::Art),
];

// ---- the settings file ------------------------------------------------------------------------------------------------------

/// The options that came on by default after 0.9.28: settings saved before them keep them off.
const ON_SINCE: [&str; 2] = ["fx_bunkers", "fx_umbrellas"];

/// The options that were off by default until 0.9.28 (or came on in it): settings saved before then keep them off.
const ON_FROM_0_9_28: [&str; 8] =
    ["fx_time_of_day", "fx_night_sky", "fx_fireworks", "fx_tracks", "fx_life_beyond", "fx_sun_shafts", "fx_played_weather", "fx_sunlit"];

/// The same for 1.0's.
const ON_FROM_1_0: [&str; 1] = ["fx_chimney_smoke"];

/// The settings saved in settings.json (Enhanced off when there are none).
pub fn saved() -> Settings {
    from_json(&crate::settings_file::read()[SETTINGS_KEY])
}

/// The settings of settings.json's `enhanced` value. An option missing there reads as its default, but for those of
/// `ON_FROM_0_9_28`, `ON_FROM_1_0` and `ON_SINCE`: a player's saved look does not change with an update.
fn from_json(v: &serde_json::Value) -> Settings {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for k in ON_FROM_0_9_28.into_iter().chain(ON_FROM_1_0).chain(ON_SINCE) {
            o.entry(k).or_insert(serde_json::Value::Bool(false));
        }
    }
    serde_json::from_value(v).unwrap_or_default()
}

/// A line about Enhanced graphics for the player's report: the standard output on the desktop, and the console in a
/// browser, where the standard output goes nowhere (issue #55: the guard's lines never reached a player's console).
pub fn say(msg: &str) {
    println!("{msg}");
    #[cfg(target_arch = "wasm32")]
    crate::audio::log_console(msg);
}

/// The marker kept while Enhanced is starting up (issue #55): written when Enhanced is switched on or a run starts with
/// it, removed once the game has drawn [`TRIAL_FRAMES`] frames over at least [`TRIAL_SECS`] seconds with it. A run that
/// freezes or stops in the meantime leaves it behind, and the next start comes up safe ([`safe`]: Classic, no frame rate
/// cap) with a note, so a graphics driver that cannot cope with Enhanced never leaves the player stuck (a reload used to
/// bring the same freeze back). The page's `?classic` writes it too, and so does the page when the browser loses the
/// game's drawing (a WebGL context lost, a frame that stopped with an error, or no frame drawn for seconds), Enhanced on
/// or not (web/opensgolf.js).
///
/// The marker used to go after 60 frames, a quarter of a second on a 240 Hz display: a freeze a moment later (the first
/// click on the title, the first look at the course) found it gone, and every restart came up in Enhanced again.
const TRIAL_FILE: &str = "enhanced_starting";
const TRIAL_FRAMES: u32 = 60;
const TRIAL_SECS: f64 = 20.0;

/// The start-up trial: frames drawn and the time of the first one (None until a frame is drawn).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trial {
    frames: u32,
    since: Option<f64>,
}

impl Trial {
    const NEW: Trial = Trial { frames: 0, since: None };

    /// One more frame drawn at `now` (seconds): true once the trial is over.
    fn frame(&mut self, now: f64) -> bool {
        let since = *self.since.get_or_insert(now);
        self.frames = self.frames.saturating_add(1);
        // a clock that went backwards starts the time again
        if now < since {
            self.since = Some(now);
            return false;
        }
        self.frames >= TRIAL_FRAMES && now - since >= TRIAL_SECS
    }
}

thread_local! {
    static TRIAL: Cell<Option<Trial>> = const { Cell::new(None) };
    static RECOVERED: Cell<bool> = const { Cell::new(false) };
}

fn arm_trial() {
    sg_core::fsutil::write_file(crate::app::save_dir().join(TRIAL_FILE), b"1");
    TRIAL.with(|t| t.set(Some(Trial::NEW)));
}

/// Called once per drawn frame with the time in seconds: after enough frames and seconds with Enhanced on, the start-up
/// marker goes.
pub fn trial_frame(now: f64) {
    TRIAL.with(|t| {
        if let Some(mut trial) = t.get() {
            if trial.frame(now) {
                t.set(None);
                sg_core::fsutil::remove_file(crate::app::save_dir().join(TRIAL_FILE));
            } else {
                t.set(Some(trial));
            }
        }
    });
}

/// The run ends normally (the desktop's quit): a trial still under way passed, so the next start keeps Enhanced. Not in a
/// browser, where the title's exit button is also what a player stuck on a frozen picture clicks (the page takes the marker
/// away itself when the game was drawing well, web/opensgolf.js).
pub fn trial_clean_exit() {
    if !cfg!(target_arch = "wasm32") && TRIAL.with(|t| t.take()).is_some() {
        sg_core::fsutil::remove_file(crate::app::save_dir().join(TRIAL_FILE));
    }
}

/// The frame rate guard (issue #55): with Enhanced on, a graphics chip too slow for an option shows a game that hardly
/// moves (on a laptop's chip in a browser the pixel-art scaler alone costs five times the frame), and one that only just
/// keeps up stutters. When the game draws fewer than [`GUARD_FPS`] frames a second (below the lowest frame rate cap, 30) over [`GUARD_SECS`] seconds, the costliest options go, one step at a time
/// (the scaler's quicker filter, the course at 75% of the pixels, the scaler, multisampling, the course at 50%, the
/// heavier effects, the lighter ones, then Enhanced itself: see [`slower`]), saved and said in the ticker. Not in a window
/// the browser stopped drawing (a hidden tab): a gap of over two seconds between frames starts the count again.
const GUARD_FPS: f64 = 20.0;
const GUARD_SECS: f64 = 4.0;

thread_local! {
    /// (start of the window, frames in it, last frame's time)
    static GUARD: Cell<(f64, u32, f64)> = const { Cell::new((-1.0, 0, -1.0)) };
    /// No judging before this time: the start (art loading), the seconds after a step and the seconds after the player
    /// switches Enhanced on or changes an option (the art and shaders are made again) settle first.
    static GRACE: Cell<f64> = const { Cell::new(-1.0) };
    /// The settings the last frame was judged with: a change starts the grace again.
    static JUDGED: Cell<Option<Settings>> = const { Cell::new(None) };
}

const GUARD_GRACE: f64 = 8.0;

/// The ground was made again this frame: on a Huge or Giant map that takes a while at each touch of a tool, which says
/// nothing about how fast the game draws, so the guard starts its count again.
pub fn guard_restart() {
    GUARD.with(|g| g.set((-1.0, 0, -1.0)));
}

/// Called once per drawn frame with the time in seconds and the drawing's size in pixels: the settings to change to when
/// the game is too slow for the ones in use, and what was turned off (a text key), else None.
pub fn guard_frame(now: f64, size: (f32, f32)) -> Option<(Settings, &'static str)> {
    let s = settings();
    // switched on again, or an option changed (by the player, or by the guard's own last step): the frames while the
    // art and shaders are made again are slow for a moment, which says nothing about the new settings (a player switching
    // Enhanced back on was put back in Classic straight away)
    if JUDGED.with(|j| j.replace(Some(s))).is_some_and(|was| was != s) {
        GUARD.with(|g| g.set((-1.0, 0, -1.0)));
        GRACE.with(|g| g.set(now + GUARD_GRACE));
    }
    if !s.enabled {
        GUARD.with(|g| g.set((-1.0, 0, -1.0)));
        return None;
    }
    // while the HD pack is being made the processor is busy with that, which says nothing about the graphics
    if crate::hd_make::running().is_some() {
        GUARD.with(|g| g.set((-1.0, 0, -1.0)));
        GRACE.with(|g| g.set(now + GUARD_GRACE));
        return None;
    }
    let grace = GRACE.with(|g| {
        if g.get() < 0.0 {
            g.set(now + GUARD_GRACE);
        }
        g.get()
    });
    if now < grace {
        GUARD.with(|g| g.set((-1.0, 0, -1.0)));
        return None;
    }
    let (start, frames, last) = GUARD.with(|g| g.get());
    if start < 0.0 || now - last > 2.0 || now < last {
        GUARD.with(|g| g.set((now, 0, now)));
        return None;
    }
    let frames = frames + 1;
    if now - start < GUARD_SECS {
        GUARD.with(|g| g.set((start, frames, now)));
        return None;
    }
    // the window is over: a new one starts either way
    GUARD.with(|g| g.set((now, 0, now)));
    if frames as f64 / (now - start) >= GUARD_FPS {
        return None;
    }
    GRACE.with(|g| g.set(now + GUARD_GRACE));
    slower(s, MSAA_COUNTS, size.0 * size.1, built_in_graphics())
}

/// Whether the multisampling option changes anything here: a browser never multisamples (hd::msaa_pass), so the guard
/// does not spend a step on it there.
const MSAA_COUNTS: bool = !cfg!(target_arch = "wasm32");

/// The next step down from these settings on a drawing of `pixels` pixels: what to turn off, or Classic itself at the end.
/// Cheapest loss of looks for the most speed first: the Smooth filter reads sixteen texels for each pixel it draws (on a
/// big screen on built-in graphics it alone can cost three quarters of the frame) and its Sharp filter one; drawing the
/// course at 75% of the pixels saves nearly half of the work and still looks sharp on a big screen; at 50% it turns soft,
/// so that waits until the scaler and multisampling are gone.
fn slower(mut s: Settings, msaa_counts: bool, pixels: f32, built_in: bool) -> Option<(Settings, &'static str)> {
    if s.fx_scaler && s.scaler_mode() != 0 {
        s.fx_scaler_mode = 0;
        s.fx_scaler_sharp = false;
        return Some((s, "STR_ENHANCED_SLOW_SCALER_SHARP"));
    }
    // a lower render resolution, when it lowers what is drawn now (a small window keeps its pixels)
    let lower = |s: &Settings, to: u8| {
        let t = Settings { render_scale: to, ..*s };
        (scale_for(&t, pixels, built_in) < scale_for(s, pixels, built_in) - 0.01).then_some(t)
    };
    if let Some(t) = lower(&s, RENDER_75) {
        return Some((t, "STR_ENHANCED_SLOW_RES_75"));
    }
    if s.fx_scaler {
        s.fx_scaler = false;
        return Some((s, "STR_ENHANCED_SLOW_SCALER"));
    }
    if s.msaa && msaa_counts {
        s.msaa = false;
        return Some((s, "STR_ENHANCED_SLOW_MSAA"));
    }
    if let Some(t) = lower(&s, RENDER_50) {
        return Some((t, "STR_ENHANCED_SLOW_RES_50"));
    }
    let heavy = s.fx_cast_shadows || s.fx_reflections || s.fx_bloom || s.fx_grass || s.fx_gallery || s.fx_quality > 0;
    if heavy {
        s.fx_cast_shadows = false;
        s.fx_reflections = false;
        s.fx_bloom = false;
        s.fx_grass = false;
        s.fx_gallery = false;
        s.fx_quality = 0;
        return Some((s, "STR_ENHANCED_SLOW_EFFECTS"));
    }
    // the lighter effects that still draw over every pixel: the post-processing's grading, sharpening and tilt-shift (with
    // them all off the course is no longer drawn offscreen and composited), the per-pixel light, the water shader, the
    // haze, clouds and mist, the puddles' and the night's extras. Smooth motion, the camera and the text stay.
    let light = s.fx_grading
        || s.fx_sharpen
        || s.fx_tilt_shift
        || s.fx_terrain_light
        || s.fx_water
        || s.fx_haze
        || s.fx_clouds
        || s.fx_mist
        || s.fx_sprite_shadows
        || s.fx_puddle_reflections
        || s.fx_sunlit
        || s.fx_bunkers
        || s.fx_sun_shafts
        || s.fx_wet_shine;
    if light {
        s.fx_grading = false;
        s.fx_sharpen = false;
        s.fx_tilt_shift = false;
        s.fx_terrain_light = false;
        s.fx_water = false;
        s.fx_haze = false;
        s.fx_clouds = false;
        s.fx_mist = false;
        s.fx_sprite_shadows = false;
        s.fx_puddle_reflections = false;
        s.fx_sunlit = false;
        s.fx_bunkers = false;
        s.fx_sun_shafts = false;
        s.fx_wet_shine = false;
        return Some((s, "STR_ENHANCED_SLOW_LIGHT"));
    }
    s.enabled = false;
    Some((s, "STR_ENHANCED_SLOW_OFF"))
}

/// True once, when this start turned Enhanced off because the last run stopped while it was starting.
pub fn take_recovered() -> bool {
    RECOVERED.with(|r| r.replace(false))
}

/// Saves the settings into settings.json, keeping its other keys.
pub fn save(s: &Settings) {
    if s.enabled && !saved().enabled {
        arm_trial();
    }
    let mut v = crate::settings_file::read();
    if let Ok(e) = serde_json::to_value(s) {
        v[SETTINGS_KEY] = e;
    }
    crate::settings_file::write(&v);
}

/// The settings a start after a failed one comes up with (the marker left behind): Classic, and the display settings that
/// count in Classic too (the frame rate cap, v-sync) at their defaults. Issue #55: a frame rate cap stopped the browser
/// version's drawing after the first frame (web/opensgolf.js), Classic included, so turning Enhanced off alone left every
/// start frozen on the title.
fn safe(s: Settings) -> Settings {
    Settings { enabled: false, frame_cap: Settings::DEFAULT.frame_cap, vsync: Settings::DEFAULT.vsync, ..s }
}

/// At start up, before any art is loaded: the saved settings, with the master switch from `--enhanced` or
/// `--classic-render` for this run when given (not saved).
pub fn init(force: Option<bool>) {
    // the options as they were before the game found itself too slow, put there to be used once
    let again = crate::app::save_dir().join("enhanced_again.json");
    if let Some(a) = std::fs::read_to_string(&again).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()) {
        sg_core::fsutil::remove_file(&again);
        save(&a);
        // (saving it switched on leaves the start-up marker, which is this start's own)
        sg_core::fsutil::remove_file(&crate::app::save_dir().join(TRIAL_FILE));
    }
    let mut s = saved();
    let trial = crate::app::save_dir().join(TRIAL_FILE);
    if force != Some(true) && sg_core::fsutil::exists(&trial) {
        // the last run stopped while Enhanced was starting, or stopped drawing: safe settings, saved, and the player is told
        sg_core::fsutil::remove_file(&trial);
        let safe = safe(s);
        if safe != s {
            s = safe;
            save(&s);
            RECOVERED.with(|r| r.set(true));
            say("Enhanced graphics: switched off with the frame rate cap, the last run stopped while starting");
        }
    } else if s.enabled && force != Some(false) {
        arm_trial();
    }
    if let Some(on) = force {
        s.enabled = on;
    }
    // test hook (docs/FIXES.md): SG_ORIGINAL_BUGS=1 turns "Fix original bugs" off for this run (not saved), for stills
    if std::env::var_os("SG_ORIGINAL_BUGS").is_some() {
        s.fix_original_bugs = false;
    }
    set(s);
    crate::fx::sync(&s);
    if s.enabled {
        let on: Vec<&str> = OPTIONS.iter().filter(|o| (o.get)(&s) != 0).map(|o| o.key).collect();
        say(&format!("Enhanced graphics: on ({})", on.join(", ")));
    }
}

// ---- the Preferences screen -------------------------------------------------------------------------------------------------

/// The options on a page, in order.
pub fn page_options(page: u8) -> impl Iterator<Item = &'static OptionEntry> {
    OPTIONS.iter().filter(move |o| o.page == page)
}

/// The most option lines a page has (every page's box is made this tall, so the box keeps its size when the tab changes).
fn most_options() -> usize {
    (0..PAGES.len() as u8).map(|p| page_options(p).count()).max().unwrap_or(0)
}

/// An option's line as shown: its text, with the current value of a setting with choices.
/// The text key of what an option does, by its settings key (the launcher's Features tab and the web site's feature guide,
/// guide.rs; the box itself has no room for descriptions). Every option has one (guide.rs's test).
pub fn desc_key(key: &str) -> Option<&'static str> {
    Some(match key {
        "native_text" => "STR_ENHANCED_DESC_NATIVE_TEXT",
        "smooth_ui" => "STR_ENHANCED_DESC_SMOOTH_UI",
        "widescreen" => "STR_ENHANCED_DESC_WIDESCREEN",
        "terrain_filter" => "STR_ENHANCED_DESC_TERRAIN_FILTER",
        "msaa" => "STR_ENHANCED_DESC_MSAA",
        "smooth_camera" => "STR_ENHANCED_DESC_SMOOTH_CAMERA",
        "smooth_motion" => "STR_ENHANCED_DESC_SMOOTH_MOTION",
        "photo_mode" => "STR_ENHANCED_DESC_PHOTO_MODE",
        "frame_cap" => "STR_ENHANCED_DESC_FRAME_CAP",
        "vsync" => "STR_ENHANCED_DESC_VSYNC",
        "render_scale" => "STR_ENHANCED_DESC_RENDER_SCALE",
        "pixel_perfect" => "STR_ENHANCED_DESC_PIXEL_PERFECT",
        "fx_scaler" => "STR_ENHANCED_DESC_FX_SCALER",
        "fx_scaler_mode" => "STR_ENHANCED_DESC_FX_SCALER_MODE",
        "fx_water" => "STR_ENHANCED_DESC_FX_WATER",
        "fx_terrain_light" => "STR_ENHANCED_DESC_FX_TERRAIN_LIGHT",
        "fx_sprite_shadows" => "STR_ENHANCED_DESC_FX_SPRITE_SHADOWS",
        "fx_cast_shadows" => "STR_ENHANCED_DESC_FX_CAST_SHADOWS",
        "fx_ball_trail" => "STR_ENHANCED_DESC_FX_BALL_TRAIL",
        "fx_ball_impacts" => "STR_ENHANCED_DESC_FX_BALL_IMPACTS",
        "fx_quality" => "STR_ENHANCED_DESC_FX_QUALITY",
        "fx_grass" => "STR_ENHANCED_DESC_FX_GRASS",
        "fx_sharpen" => "STR_ENHANCED_DESC_FX_SHARPEN",
        "fx_gallery" => "STR_ENHANCED_DESC_FX_CROWDS",
        "fx_life" => "STR_ENHANCED_DESC_FX_LIFE",
        "fx_sky" => "STR_ENHANCED_DESC_FX_SKY",
        "fx_time_of_day" => "STR_ENHANCED_DESC_FX_TIME_OF_DAY",
        "fx_day_length" => "STR_ENHANCED_DESC_FX_DAY_LENGTH",
        "fx_evening_lights" => "STR_ENHANCED_DESC_FX_EVENING_LIGHTS",
        "fx_window_lights" => "STR_ENHANCED_DESC_FX_WINDOW_LIGHTS",
        "fx_sprinklers" => "STR_ENHANCED_DESC_FX_SPRINKLERS",
        "fx_clouds" => "STR_ENHANCED_DESC_FX_CLOUDS",
        "fx_haze" => "STR_ENHANCED_DESC_FX_HAZE",
        "fx_reflections" => "STR_ENHANCED_DESC_FX_REFLECTIONS",
        "fx_tilt_shift" => "STR_ENHANCED_DESC_FX_TILT_SHIFT",
        "fx_grading" => "STR_ENHANCED_DESC_FX_GRADING",
        "fx_bloom" => "STR_ENHANCED_DESC_FX_BLOOM",
        "fx_rain" => "STR_ENHANCED_DESC_FX_RAIN",
        "fx_after_rain" => "STR_ENHANCED_DESC_FX_AFTER_RAIN",
        "fx_lightning" => "STR_ENHANCED_DESC_FX_LIGHTNING",
        "fx_heat" => "STR_ENHANCED_DESC_FX_HEAT",
        "fx_winter" => "STR_ENHANCED_DESC_FX_WINTER",
        "fx_frost" => "STR_ENHANCED_DESC_FX_FROST",
        "fx_bright_night" => "STR_ENHANCED_DESC_FX_BRIGHT_NIGHT",
        "fx_night_sky" => "STR_ENHANCED_DESC_FX_NIGHT_SKY",
        "fx_fireworks" => "STR_ENHANCED_DESC_FX_FIREWORKS",
        "fx_mowing" => "STR_ENHANCED_DESC_FX_MOWING",
        "fx_tracks" => "STR_ENHANCED_DESC_FX_TRACKS",
        "fx_wild_weather" => "STR_ENHANCED_DESC_FX_WILD_WEATHER",
        "fx_life_beyond" => "STR_ENHANCED_DESC_FX_LIFE_BEYOND",
        "fx_puddle_reflections" => "STR_ENHANCED_DESC_FX_PUDDLE_REFLECTIONS",
        "fx_sunlit" => "STR_ENHANCED_DESC_FX_SUNLIT",
        "fx_chimney_smoke" => "STR_ENHANCED_DESC_FX_CHIMNEY_SMOKE",
        "fx_bunkers" => "STR_ENHANCED_DESC_FX_BUNKERS",
        "fx_sun_shafts" => "STR_ENHANCED_DESC_FX_SUN_SHAFTS",
        "fx_wet_shine" => "STR_ENHANCED_DESC_FX_WET_SHINE",
        "fx_umbrellas" => "STR_ENHANCED_DESC_FX_UMBRELLAS",
        "fx_played_weather" => "STR_ENHANCED_DESC_FX_PLAYED_WEATHER",
        "fx_mist" => "STR_ENHANCED_DESC_FX_MIST",
        "fx_wind" => "STR_ENHANCED_DESC_FX_WIND",
        "fx_seasons" => "STR_ENHANCED_DESC_FX_SEASONS",
        "fx_water_colour" => "STR_ENHANCED_DESC_FX_WATER_COLOUR",
        "fx_waves" => "STR_ENHANCED_DESC_FX_WAVES",
        "fx_shoreline" => "STR_ENHANCED_DESC_FX_SHORELINE",
        "fx_caustics" => "STR_ENHANCED_DESC_FX_CAUSTICS",
        "fx_rain_rings" => "STR_ENHANCED_DESC_FX_RAIN_RINGS",
        "fx_water_life" => "STR_ENHANCED_DESC_FX_WATER_LIFE",
        "fx_ice" => "STR_ENHANCED_DESC_FX_ICE",
        "fx_spray" => "STR_ENHANCED_DESC_FX_SPRAY",
        _ => return None,
    })
}

pub fn option_line(o: &OptionEntry, s: &Settings) -> String {
    use sg_core::lang::{tr, trf};
    match o.choices.get((o.get)(s) as usize) {
        Some(v) => trf(o.label, &[("VALUE", &tr(v))]),
        None => tr(o.label).to_string(),
    }
}

/// Heading lines of the box above the options: the title, then two empty lines the page tabs are drawn on.
pub const TAB_LINES: usize = 2;

/// The lines of a page of the Enhanced graphics box: the heading, room for the tabs and the banner that says graphics never
/// change play (popup_ui draws them), the master switch, then the page's options, padded with empty lines to the longest
/// page.
pub fn popup_lines(page: u8, s: &Settings) -> Vec<String> {
    use sg_core::lang::tr;
    let mut v = vec![tr("STR_ENHANCED_TITLE").to_string()];
    v.extend((0..TAB_LINES + crate::popup_ui::BANNER_LINES).map(|_| String::new()));
    v.push(tr("STR_ENHANCED_MASTER").to_string());
    v.extend(page_options(page).map(|o| option_line(o, s)));
    let n = 1 + TAB_LINES + crate::popup_ui::BANNER_LINES + 1 + most_options();
    while v.len() < n {
        v.push(String::new());
    }
    v
}

/// The widest line of every page (the box keeps one width whatever the page).
pub fn popup_widest(s: &Settings) -> f32 {
    let f = crate::popup_ui::CHOICE_FONT;
    let lines = (0..PAGES.len() as u8).flat_map(|p| popup_lines(p, s)).map(|l| f.width(&l).round()).fold(0.0, f32::max);
    // wide enough for every tab to hold its name with some room (the tabs share the box's width equally)
    let tab = PAGES.iter().map(|k| f.width(sg_core::lang::tr(k))).fold(0.0, f32::max) + 24.0;
    let banner = crate::popup_ui::BANNER_FONT.width(sg_core::lang::tr("STR_ENHANCED_BANNER")) + 24.0;
    lines.max(tab * PAGES.len() as f32).max(banner)
}

/// The box's ticks on a page: bit 0 the master switch, bit 1 + i the page's option i.
pub fn popup_checks(page: u8, s: &Settings) -> u32 {
    page_options(page).enumerate().fold(s.enabled as u32, |m, (i, o)| m | (((o.get)(s) != 0) as u32) << (i + 1))
}

/// The page's lines that are settings with choices, drawn without a tick box (bit 1 + i).
pub fn popup_plain(page: u8) -> u32 {
    page_options(page).enumerate().filter(|(_, o)| !o.choices.is_empty()).fold(0, |m, (i, _)| m | 1 << (i + 1))
}

/// A click on option `k` of a page (0 the master switch): a tick is flipped, a setting with choices steps to the next.
pub fn toggle(page: u8, k: usize, s: &mut Settings) {
    if k == 0 {
        s.enabled = !s.enabled;
        return;
    }
    if let Some(o) = page_options(page).nth(k - 1) {
        let v = (o.get)(s);
        let n = o.choices.len().max(2) as u8;
        (o.set)(s, (v + 1) % n);
    }
}

impl App {
    /// The player's choice from the Enhanced graphics screen: puts the settings in use, saves them, and makes the art
    /// again when an option the textures carry changed. Returns true when the caller has to load the interface art again
    /// (main.rs, load_art).
    pub fn apply_enhanced(&mut self, g: &mut Gfx, new: Settings) -> bool {
        if new != settings() {
            save(&new);
        }
        self.apply_enhanced_unsaved(g, new)
    }

    /// [`App::apply_enhanced`] without saving: the settings are put in use for now (compare.rs, the original's look for a
    /// moment).
    pub fn apply_enhanced_unsaved(&mut self, g: &mut Gfx, new: Settings) -> bool {
        let old = settings();
        if new == old {
            return false;
        }
        set(new);
        // the water's heights follow "Fix original bugs" (docs/FIXES.md 1)
        if old.fix_original_bugs != new.fix_original_bugs {
            self.rebuild_batches(g);
        }
        // the shader effects follow their ticks (what the terrain's meshes depend on is rebuilt)
        self.fx_set(crate::fx::from_enhanced(&new));
        let art = |s: &Settings| {
            let mut k: Vec<bool> = OPTIONS.iter().filter(|o| o.reload == Reload::Art).map(|o| s.enabled && (o.get)(s) != 0).collect();
            k.push(s.enabled);
            // pixel-perfect scaling's sharp art counts in Classic too
            k.push(s.pixel_perfect);
            k
        };
        if art(&old) == art(&new) {
            return false;
        }
        self.reload_textures(g);
        true
    }

    /// Drops the course's and the sprites' textures so they are made again with the current settings (the interface art is
    /// loaded again by the caller).
    pub fn reload_textures(&mut self, g: &mut Gfx) {
        crate::hd::free_tracked(g);
        // Compare with the original (compare.rs): the course's textures of each look kept, swapped instead of read again
        let old = std::mem::take(&mut self.textures);
        if crate::gfx::keeping_textures() {
            let want = crate::compare::active();
            if let Some((original, map)) = self.compare_tex.replace((!want, old)) {
                if original == want {
                    self.textures = map;
                }
            }
        } else {
            for t in old.into_values().flatten() {
                g.ctx.delete_texture(t);
            }
        }
        self.forget_high_art(g);
        self.rebuild_batches(g);
        for s in self.sprites.iter_mut() {
            for t in s.tex.iter_mut().filter_map(Option::take) {
                g.ctx.delete_texture(t);
            }
        }
        for (_, t) in self.red_tex.drain() {
            g.ctx.delete_texture(t);
        }
        for (_, t) in self.outfit_tex.drain() {
            g.ctx.delete_texture(t);
        }
        self.forget_atlas(g);
    }
}

// ---- widescreen: the HUD at the window's edges ------------------------------------------------------------------------------

/// Where a piece of the 800 x 600 interface goes on a window of another shape (Enhanced widescreen only; Classic keeps
/// everything in the centred 800 x 600).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // every edge is offered, not every one is used yet
pub enum Anchor {
    Centre,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Anchor {
    /// How far (in 800 x 600 units) the anchor moves the interface, for the window's visible area `ext` (left, top, right,
    /// bottom in the same units; the centred 800 x 600 is 0, 0, 800, 600).
    pub fn shift(self, ext: (f32, f32, f32, f32)) -> (f32, f32) {
        use Anchor::*;
        let (l, t, r, b) = ext;
        let x = match self {
            Left | TopLeft | BottomLeft => l,
            Right | TopRight | BottomRight => r - 800.0,
            _ => 0.0,
        };
        let y = match self {
            Top | TopLeft | TopRight => t,
            Bottom | BottomLeft | BottomRight => b - 600.0,
            _ => 0.0,
        };
        (x, y)
    }
}

/// A rectangle drawn this frame (in 800 x 600 units as it shows on the window) and the shift it was drawn with.
#[derive(Clone, Copy, Debug)]
struct Region {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    dx: f32,
    dy: f32,
}

thread_local! {
    /// The interface rectangles of the frame being drawn and of the last whole frame, in drawing order.
    static REGIONS: RefCell<(Vec<Region>, Vec<Region>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Starts a frame's list of interface rectangles.
pub fn begin_frame() {
    REGIONS.with(|r| r.borrow_mut().0.clear());
}

/// Ends a frame: its rectangles become the ones the pointer is tested against until the next frame ends.
pub fn end_frame() {
    REGIONS.with(|r| {
        let mut r = r.borrow_mut();
        let (cur, last) = &mut *r;
        std::mem::swap(cur, last);
    });
}

/// Remembers an interface rectangle drawn with a shift (widescreen only).
pub fn record(x0: f32, y0: f32, x1: f32, y1: f32, shift: (f32, f32)) {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    REGIONS.with(|r| {
        let v = &mut r.borrow_mut().0;
        // a run of pieces with the same shift that touch is kept as one rectangle (a panel's many cuts)
        if let Some(l) = v.last_mut() {
            if l.dx == shift.0 && l.dy == shift.1 && x0 >= l.x0 && x1 <= l.x1 && y0 >= l.y0 && y1 <= l.y1 {
                return;
            }
        }
        if v.len() < 20000 {
            v.push(Region { x0, y0, x1, y1, dx: shift.0, dy: shift.1 });
        }
    });
}

/// The 800 x 600 point a pointer at (vx, vy) (centred 800 x 600 units) means: under a piece of the interface drawn at a
/// window edge, the point in that piece's own layout; elsewhere the point itself. The topmost piece (drawn last) wins. A
/// point on the place a moved piece left (its rectangle in the centred layout) is no point of the interface: the course
/// shows there, so it comes back far off the screen, and the piece's buttons are not under it (#130: right of the build
/// panel moved to the left edge, the pointer lit and picked the tree buttons of the panel's centred place).
pub fn unshift(vx: f32, vy: f32) -> (f32, f32) {
    REGIONS.with(|r| {
        let r = r.borrow();
        if let Some(g) = r.1.iter().rev().find(|g| vx >= g.x0 && vx < g.x1 && vy >= g.y0 && vy < g.y1) {
            return (vx - g.dx, vy - g.dy);
        }
        let left =
            |g: &&Region| (g.dx != 0.0 || g.dy != 0.0) && vx >= g.x0 - g.dx && vx < g.x1 - g.dx && vy >= g.y0 - g.dy && vy < g.y1 - g.dy;
        if r.1.iter().any(|g| left(&g)) {
            return (-10_000.0, -10_000.0);
        }
        (vx, vy)
    })
}

/// The frame round a full-screen 800 x 600 page on a wider (or taller) window: a dark green gradient in the bars (over the
/// course, translucent so the course shows dimly through) and a soft shadow along the page's edges.
pub fn backdrop(g: &mut Gfx, s: &Ui, over_world: bool) {
    let (l, t, r, b) = s.extent();
    if l > -0.5 && t > -0.5 && r < 800.5 && b < 600.5 {
        return;
    }
    let a = if over_world { 0.86 } else { 1.0 };
    let top = rgba(0.09, 0.15, 0.11, a);
    let bottom = rgba(0.02, 0.04, 0.03, a);
    let mut bar = |x: f32, y: f32, w: f32, h: f32| {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        // the gradient runs down the whole window
        let k0 = (y - t) / (b - t).max(1.0);
        let k1 = (y + h - t) / (b - t).max(1.0);
        let mix = |k: f32| {
            let mut c = [0.0; 4];
            for i in 0..4 {
                c[i] = top[i] + (bottom[i] - top[i]) * k;
            }
            c
        };
        s.gradient(g, x, y, w, h, mix(k0), mix(k1));
    };
    bar(l, t, -l, b - t);
    bar(800.0, t, r - 800.0, b - t);
    bar(0.0, t, 800.0, -t);
    bar(0.0, 600.0, 800.0, b - 600.0);
    // the page's shadow: 16 units fading out from its edges
    for i in 0..8 {
        let k = i as f32 * 2.0;
        let c = rgba(0.0, 0.0, 0.0, 0.07 * (8 - i) as f32 / 8.0 * a);
        if l < -0.5 {
            s.fill(g, -k - 2.0, 0.0, 2.0, 600.0, c);
            s.fill(g, 800.0 + k, 0.0, 2.0, 600.0, c);
        }
        if t < -0.5 {
            s.fill(g, 0.0, -k - 2.0, 800.0, 2.0, c);
            s.fill(g, 0.0, 600.0 + k, 800.0, 2.0, c);
        }
    }
}

// ---- the smooth camera and smooth motion ------------------------------------------------------------------------------------

/// Where a golfer, animal or fly-over was at the last two simulation ticks.
#[derive(Clone, Copy, Debug)]
struct Track {
    prev: [f32; 3],
    cur: [f32; 3],
    seen: u32,
}

/// The App's Enhanced state: the camera as shown, and the positions of the moving things at the last two ticks.
#[derive(Default)]
pub struct EnhState {
    /// The zoom as shown (eases towards `App::zoom`); 0 until the first frame.
    pub view_zoom: f32,
    /// The tilt as shown (eases towards `App::tilt`, views.rs).
    pub view_tilt: f32,
    /// Each building frame's base across its picture, for the tilt (views.rs `base_edges`), by sprite and frame.
    pub base_edges: HashMap<(usize, usize), Vec<crate::views::Column>>,
    /// Degrees still to turn to reach `App::rot` (an animated quarter turn).
    pub rot_left: f32,
    /// The pan still to make (right, up in world units) from an arrow key.
    pub pan_left: (f32, f32),
    /// The drag's speed (right, up in world units per second), carried on after the button is let go.
    pub pan_vel: (f32, f32),
    pub dragging: bool,
    /// Zoom towards the pointer (views.rs): the drawable pixel whose ground keeps its place while the zoom eases.
    pub zoom_anchor: Option<(f32, f32)>,
    last_drag: f64,
    last_frame: f64,
    /// The tick the tracks were taken at.
    tick: u32,
    tracks: HashMap<u32, Track>,
    balls: Vec<Option<Track>>,
}

/// Seconds for an eased move to get about two thirds of the way.
const EASE: f32 = 0.09;

fn ease(dt: f32) -> f32 {
    1.0 - (-dt / EASE).exp()
}

impl App {
    /// Whether the camera eases: with the smooth camera, and always in photo mode (photo.rs).
    pub(crate) fn smooth_cam(&self) -> bool {
        smooth_camera() || self.photo.is_some()
    }

    /// The zoom the course is drawn at: the eased one with the smooth camera, else the zoom itself.
    pub fn view_zoom(&self) -> f32 {
        if self.smooth_cam() && self.enh.view_zoom > 0.0 {
            self.enh.view_zoom
        } else {
            self.zoom
        }
    }

    /// The camera's turn as drawn (degrees): part way through an animated quarter turn with the smooth camera.
    pub fn view_rot(&self) -> f32 {
        if self.smooth_cam() {
            self.rot - self.enh.rot_left
        } else {
            self.rot
        }
    }

    /// Moves the shown camera towards the real one, once a frame (smooth camera only).
    pub fn camera_frame(&mut self, now: f64) {
        let dt = if self.enh.last_frame > 0.0 { (now - self.enh.last_frame).clamp(0.0, 0.1) as f32 } else { 0.0 };
        self.enh.last_frame = now;
        // a camera past the original's comes back once it may no longer be (More zoom and tilt off, views.rs)
        self.keep_camera_in_range();
        if !self.smooth_cam() {
            self.enh.view_tilt = self.tilt;
            self.enh.view_zoom = self.zoom;
            self.enh.rot_left = 0.0;
            self.enh.pan_left = (0.0, 0.0);
            self.enh.pan_vel = (0.0, 0.0);
            self.enh.zoom_anchor = None;
            return;
        }
        let k = ease(dt);
        // zoom: eased in log space, so each doubling takes the same time
        if self.enh.view_zoom <= 0.0 {
            self.enh.view_zoom = self.zoom;
        }
        let (a, b) = (self.enh.view_zoom.ln(), self.zoom.ln());
        let from = self.enh.view_zoom;
        self.enh.view_zoom = if (a - b).abs() < 1e-3 { self.zoom } else { (a + (b - a) * k).exp() };
        self.zoom_anchor_frame(from, self.enh.view_zoom);
        // the tilt (views.rs)
        let t = self.enh.view_tilt;
        self.enh.view_tilt = if (self.tilt - t).abs() < 0.02 { self.tilt } else { t + (self.tilt - t) * k };
        // the turn
        self.enh.rot_left -= self.enh.rot_left * k;
        if self.enh.rot_left.abs() < 0.05 {
            self.enh.rot_left = 0.0;
        }
        // an arrow key's scroll
        let (pr, pu) = self.enh.pan_left;
        if pr != 0.0 || pu != 0.0 {
            let (sr, su) = (pr * k, pu * k);
            self.pan(sr, su);
            self.enh.pan_left = (pr - sr, pu - su);
            if (pr - sr).hypot(pu - su) < 0.05 {
                self.pan(pr - sr, pu - su);
                self.enh.pan_left = (0.0, 0.0);
            }
        }
        // the drag's inertia, once let go
        if !self.enh.dragging {
            let (vr, vu) = self.enh.pan_vel;
            if vr != 0.0 || vu != 0.0 {
                self.pan(vr * dt, vu * dt);
                let f = (-dt * 4.0).exp();
                self.enh.pan_vel = (vr * f, vu * f);
                if self.enh.pan_vel.0.hypot(self.enh.pan_vel.1) < 2.0 {
                    self.enh.pan_vel = (0.0, 0.0);
                }
            }
        }
    }

    /// A drag of the course by (right, up) world units: panned at once, its speed kept for the inertia.
    pub fn drag_pan(&mut self, right: f32, up: f32, now: f64) {
        self.pan(right, up);
        if !self.smooth_cam() {
            return;
        }
        let dt = (now - self.enh.last_drag).max(1e-3) as f32;
        self.enh.last_drag = now;
        if dt > 0.1 {
            self.enh.pan_vel = (0.0, 0.0);
            return;
        }
        let v = (right / dt, up / dt);
        // smoothed over the last few motion events
        self.enh.pan_vel = (self.enh.pan_vel.0 * 0.5 + v.0 * 0.5, self.enh.pan_vel.1 * 0.5 + v.1 * 0.5);
    }

    /// The drag starts (true) or ends (false); a drag that stopped before it ended carries no inertia.
    pub fn drag_state(&mut self, down: bool, now: f64) {
        self.enh.dragging = down;
        if down || now - self.enh.last_drag > 0.08 {
            self.enh.pan_vel = (0.0, 0.0);
        }
    }

    /// An arrow key's scroll: eased with the smooth camera, at once otherwise.
    pub fn key_pan(&mut self, right: f32, up: f32) {
        if self.smooth_cam() {
            self.enh.pan_left.0 += right;
            self.enh.pan_left.1 += up;
        } else {
            self.pan(right, up);
        }
    }

    /// A quarter turn has just been made: the shown camera starts from where it was.
    pub fn turned(&mut self, degrees: f32) {
        if self.smooth_cam() {
            // the short way round
            self.enh.rot_left = (self.enh.rot_left + degrees + 180.0).rem_euclid(360.0) - 180.0;
        }
    }

    /// The mouse wheel or a pinch with the smooth camera: the zoom moves continuously between the original's closest and
    /// farthest levels (a wheel notch is a quarter of a doubling); with More zoom and tilt and in photo mode further both
    /// ways (views.rs zoom_range).
    pub fn zoom_by(&mut self, doublings: f32) {
        let (lo, hi) = self.zoom_range();
        self.zoom = (self.zoom * doublings.exp2()).clamp(lo, hi);
    }

    /// The simulation advanced: the positions at this tick become the newest of the two kept (smooth motion only). Called
    /// after `update_props` has pointed the props at the simulation.
    pub fn track_motion(&mut self) {
        // (the walk camera always eases the balls: seen from the ground a ball's flight stepping tick by tick judders)
        if !smooth_motion() && self.ear.is_none() {
            self.enh.tracks.clear();
            self.enh.balls.clear();
            return;
        }
        let tick = self.game_tick;
        let advanced = tick != self.enh.tick;
        self.enh.tick = tick;
        // a jump of more than two tiles in a tick is a move to a new place, not a walk
        let far = 2.0 * sg_core::terrain::TILE_SIZE;
        let mut seen = HashMap::with_capacity(self.enh.tracks.len());
        for p in &self.props {
            let Some(key) = track_key(p) else { continue };
            if p.hidden {
                continue;
            }
            let now = [p.x, p.z, p.lift];
            let t = match self.enh.tracks.get(&key) {
                Some(t) if advanced => {
                    let jump = (now[0] - t.cur[0]).hypot(now[1] - t.cur[1]);
                    Track { prev: if jump > far { now } else { t.cur }, cur: now, seen: tick }
                }
                Some(t) => Track { cur: now, ..*t },
                None => Track { prev: now, cur: now, seen: tick },
            };
            seen.insert(key, t);
        }
        self.enh.tracks = seen;
        // the balls, by golfer (in the simulation's units: x, y along the ground and the height)
        // (the golfers' only: not the hole tool's trial golfer past them, render.rs draw_balls)
        let n = self.club.g.len().min(sg_core::golfer::SLOTS);
        self.enh.balls.resize(n, None);
        for i in 0..n {
            let gl = &self.club.g[i];
            if gl.bx == 0 || gl.hole <= 0 || gl.hole >= 19 {
                self.enh.balls[i] = None;
                continue;
            }
            let now = [gl.bx as f32, gl.by as f32, gl.bz as f32];
            self.enh.balls[i] = Some(match self.enh.balls[i] {
                Some(t) if advanced => {
                    let jump = (now[0] - t.cur[0]).hypot(now[1] - t.cur[1]);
                    Track { prev: if jump > 8.0 * 1024.0 { now } else { t.cur }, cur: now, seen: tick }
                }
                Some(t) => Track { cur: now, ..t },
                None => Track { prev: now, cur: now, seen: tick },
            });
        }
    }

    /// How far the simulation is between its last tick and the next (0 to 1).
    pub(crate) fn tick_fraction(&self) -> f32 {
        let tick_s = sg_core::flight::TICK_MS as f64 / 1000.0;
        (self.tick_acc / tick_s).clamp(0.0, 1.0) as f32
    }

    /// Where a prop is drawn: between its places at the last two ticks with smooth motion, else where it is.
    pub fn shown_at(&self, p: &crate::app::Prop) -> (f32, f32, f32) {
        if smooth_motion() {
            if let Some(t) = track_key(p).and_then(|k| self.enh.tracks.get(&k)) {
                let f = self.tick_fraction();
                let l = |i: usize| t.prev[i] + (t.cur[i] - t.prev[i]) * f;
                return (l(0), l(1), l(2));
            }
        }
        (p.x, p.z, p.lift)
    }

    /// Where golfer `i`'s ball is drawn, in the simulation's units (x, y, height).
    pub fn shown_ball(&self, i: usize) -> Option<(f32, f32, f32)> {
        let t = self.enh.balls.get(i).copied().flatten().filter(|_| smooth_motion() || self.ear.is_some())?;
        let f = self.tick_fraction();
        let l = |k: usize| t.prev[k] + (t.cur[k] - t.prev[k]) * f;
        let _ = t.seen;
        Some((l(0), l(1), l(2)))
    }
}

/// The identity a moving prop keeps from tick to tick: its golfer, employee, resident, or the ambient animal or fly-over
/// it was made for.
fn track_key(p: &crate::app::Prop) -> Option<u32> {
    if let Some(g) = p.golfer {
        Some(0x1000_0000 | g as u32)
    } else if let Some(e) = p.employee {
        Some(0x2000_0000 | e as u32)
    } else if let Some(r) = p.resident {
        Some(0x3000_0000 | r as u32)
    } else if p.track != 0 {
        Some(p.track)
    } else {
        None
    }
}

// ---- texture filtering ------------------------------------------------------------------------------------------------------

/// Turns on anisotropic filtering (up to 8x) for a mipmapped texture where the driver has GL_EXT_texture_filter_anisotropic
/// (or OpenGL 4.6). Skipped in browsers and on phones, and wherever the driver does not know the setting.
pub fn anisotropy(g: &mut Gfx, tex: miniquad::TextureId) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
    {
        use miniquad::gl;
        const TEXTURE_2D: u32 = 0x0DE1;
        const TEXTURE_BINDING_2D: u32 = 0x8069;
        const MAX_ANISOTROPY: u32 = 0x84FE;
        const MAX_MAX_ANISOTROPY: u32 = 0x84FF;
        thread_local! {
            static MAX: Cell<i32> = const { Cell::new(-1) };
        }
        #[allow(irrefutable_let_patterns)]
        let miniquad::RawId::OpenGl(id) = (unsafe { g.ctx.texture_raw_id(tex) }) else {
            return;
        };
        unsafe {
            let mut max = MAX.with(|m| m.get());
            if max < 0 {
                while gl::glGetError() != 0 {}
                let mut v = 0;
                gl::glGetIntegerv(MAX_MAX_ANISOTROPY, &mut v);
                max = if gl::glGetError() == 0 { v } else { 0 };
                MAX.with(|m| m.set(max));
                if max > 1 {
                    println!("Enhanced graphics: anisotropic filtering {}x", max.min(8));
                }
            }
            if max <= 1 {
                return;
            }
            // miniquad keeps track of the bound texture: put back what was bound
            let mut prev = 0;
            gl::glGetIntegerv(TEXTURE_BINDING_2D, &mut prev);
            gl::glBindTexture(TEXTURE_2D, id);
            gl::glTexParameterf(TEXTURE_2D, MAX_ANISOTROPY, max.min(8) as f32);
            gl::glBindTexture(TEXTURE_2D, prev as u32);
        }
    }
    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
    let _ = (g, tex);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #130: the build panel drawn 300 units left of its place; a pointer on the place it left hits none of its buttons,
    /// one on the panel as drawn is in the panel's own layout, and the rest of the screen is itself.
    #[test]
    fn a_moved_piece_leaves_no_buttons_behind() {
        begin_frame();
        record(-74.0, 452.0, 496.0, 600.0, (-300.0, 0.0));
        record(0.0, 0.0, 100.0, 40.0, (0.0, 0.0));
        end_frame();
        assert_eq!(unshift(400.0, 500.0), (700.0, 500.0), "on the panel as drawn");
        assert_eq!(unshift(750.0, 550.0), (-10_000.0, -10_000.0), "where the panel's trees would be");
        assert_eq!(unshift(50.0, 20.0), (50.0, 20.0), "a piece in its own place");
        assert_eq!(unshift(400.0, 200.0), (400.0, 200.0), "the course");
        begin_frame();
        end_frame();
    }

    #[test]
    fn pages_toggle() {
        let mut s = Settings::DEFAULT;
        s.msaa = false;
        // every option is on one page, and its tick is the bit the box shows
        for p in 0..PAGES.len() as u8 {
            for (i, o) in page_options(p).enumerate() {
                let before = (o.get)(&s);
                toggle(p, i + 1, &mut s);
                assert_ne!((o.get)(&s), before, "{}", o.key);
                if o.choices.is_empty() {
                    assert_eq!(popup_checks(p, &s) >> (i + 1) & 1, ((o.get)(&s) != 0) as u32);
                }
            }
            assert_eq!(popup_lines(p, &s).len(), popup_lines(0, &s).len());
        }
        toggle(ATMOSPHERE, 0, &mut s);
        assert!(s.enabled);
        // quality steps round its three values
        let q = page_options(EFFECTS).position(|o| o.key == "fx_quality").unwrap() + 1;
        let mut t = Settings::DEFAULT;
        for want in [2, 0, 1] {
            toggle(EFFECTS, q, &mut t);
            assert_eq!(t.fx_quality, want);
        }
    }

    #[test]
    fn off_means_every_option_off() {
        set(Settings::DEFAULT);
        assert!(!native_text() && !smooth_ui() && !widescreen() && !terrain_filter() && !msaa());
        assert!(!smooth_camera() && !smooth_motion());
        // the bug fixes are not under the master switch
        assert!(fix_bugs());
    }

    #[test]
    fn anchors_reach_the_edges() {
        // 16:9 at 1920 x 1080: the visible area is 133.3 units wider each side
        let ext = (-133.0, 0.0, 933.0, 600.0);
        assert_eq!(Anchor::TopLeft.shift(ext), (-133.0, 0.0));
        assert_eq!(Anchor::BottomRight.shift(ext), (133.0, 0.0));
        assert_eq!(Anchor::Top.shift(ext), (0.0, 0.0));
    }

    #[test]
    fn pixel_perfect_scales_by_whole_numbers() {
        use crate::ui::view_scale;
        set(Settings::DEFAULT);
        // off (the default): the fraction that fits, as Classic always scaled
        assert_eq!(view_scale(1280.0, 800.0), 800.0 / 600.0);
        assert_eq!(view_scale(3840.0, 2160.0), 3.6);
        // on, Classic too: the largest whole number that fits; a small window still shrinks
        set(Settings { pixel_perfect: true, ..Settings::DEFAULT });
        assert_eq!(view_scale(800.0, 600.0), 1.0);
        assert_eq!(view_scale(1280.0, 800.0), 1.0);
        assert_eq!(view_scale(1920.0, 1080.0), 1.0);
        assert_eq!(view_scale(1600.0, 1200.0), 2.0);
        assert_eq!(view_scale(3840.0, 2160.0), 3.0);
        assert_eq!(view_scale(640.0, 480.0), 0.8);
        // the picture's corner on a whole pixel, and Enhanced widescreen kept off
        let v = crate::ui::Screen::new(1281.0, 801.0).view;
        assert_eq!((v.ox, v.oy), (240.0, 100.0));
        set(Settings { pixel_perfect: true, enabled: true, ..Settings::DEFAULT });
        assert!(!widescreen());
        set(Settings::DEFAULT);
    }

    #[test]
    fn option_keys_are_settings_fields() {
        let v = serde_json::to_value(Settings::DEFAULT).unwrap();
        for o in OPTIONS {
            assert!(v.get(o.key).is_some(), "{}", o.key);
        }
        // the bug fixes are kept here but shown in Preferences > More (prefs_ui.rs)
        assert!(v.get("fix_original_bugs").is_some() && !OPTIONS.iter().any(|o| o.key == "fix_original_bugs"));
    }

    #[test]
    fn safe_start_resets_classic_display_settings() {
        // issue #55: a start after a failed one comes up in Classic without a frame rate cap; the effects picked are kept
        let s = Settings { enabled: true, frame_cap: 1, vsync: false, fx_rain: true, fix_original_bugs: false, ..Settings::DEFAULT };
        let r = safe(s);
        assert!(!r.enabled);
        assert_eq!(crate::framerate::CAPS[r.frame_cap as usize], 0);
        assert!(r.vsync);
        assert!(r.fx_rain && !r.fix_original_bugs);
        assert_eq!(safe(Settings::DEFAULT), Settings::DEFAULT);
    }

    #[test]
    fn old_settings_files_read() {
        let s: Settings = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(s.enabled && s.native_text);
        // a new player gets every default; a look saved before 0.9.28 stays as it was, and a choice made since is kept
        assert_eq!(from_json(&serde_json::Value::Null), Settings::DEFAULT);
        let on = |s: &Settings| {
            let v = serde_json::to_value(s).unwrap();
            ON_FROM_0_9_28.map(|k| v[k].as_bool().unwrap())
        };
        assert_eq!(on(&Settings::DEFAULT), [true; 8]);
        let old = from_json(&serde_json::json!({ "enabled": true, "fx_time_of_day": true }));
        assert!(old.enabled && old.fx_water);
        assert_eq!(on(&old), [true, false, false, false, false, false, false, false]);
        assert!(Settings::DEFAULT.fx_chimney_smoke && !old.fx_chimney_smoke);
        assert_eq!(from_json(&serde_json::to_value(Settings::DEFAULT).unwrap()), Settings::DEFAULT);
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn the_guard_steps_down_and_ends_in_classic() {
        let steps = |pixels: f32, built_in: bool| {
            let mut s = Settings { enabled: true, ..Settings::DEFAULT };
            let mut steps = Vec::new();
            while let Some((n, what)) = slower(s, true, pixels, built_in) {
                steps.push(what);
                s = n;
                if !s.enabled {
                    break;
                }
            }
            steps
        };
        // a 1080p window: 75%, later about 720p (the lowest the course is drawn at) instead of 50%
        assert_eq!(
            steps(1920.0 * 1080.0, false),
            [
                "STR_ENHANCED_SLOW_SCALER_SHARP",
                "STR_ENHANCED_SLOW_RES_75",
                "STR_ENHANCED_SLOW_SCALER",
                "STR_ENHANCED_SLOW_MSAA",
                "STR_ENHANCED_SLOW_RES_50",
                "STR_ENHANCED_SLOW_EFFECTS",
                "STR_ENHANCED_SLOW_LIGHT",
                "STR_ENHANCED_SLOW_OFF"
            ]
        );
        // a 2560 x 1600 laptop screen: 75%, later 50%
        assert_eq!(
            steps(2560.0 * 1600.0, false),
            [
                "STR_ENHANCED_SLOW_SCALER_SHARP",
                "STR_ENHANCED_SLOW_RES_75",
                "STR_ENHANCED_SLOW_SCALER",
                "STR_ENHANCED_SLOW_MSAA",
                "STR_ENHANCED_SLOW_RES_50",
                "STR_ENHANCED_SLOW_EFFECTS",
                "STR_ENHANCED_SLOW_LIGHT",
                "STR_ENHANCED_SLOW_OFF"
            ]
        );
        // the same screen on built-in graphics: Auto already draws at 75%, so only 50% is left to step to
        assert_eq!(steps(2560.0 * 1600.0, true)[1..3], ["STR_ENHANCED_SLOW_SCALER", "STR_ENHANCED_SLOW_MSAA"]);
        assert!(steps(2560.0 * 1600.0, true).contains(&"STR_ENHANCED_SLOW_RES_50"));
        // an 800 x 600 window: no resolution steps at all
        assert!(!steps(800.0 * 600.0, false).iter().any(|s| s.contains("_RES_")));
    }

    #[test]
    fn auto_lowers_the_resolution_only_on_big_screens_with_built_in_graphics() {
        let on = Settings { enabled: true, ..Settings::DEFAULT };
        let big = 2560.0 * 1600.0;
        assert_eq!(scale_for(&on, big, true), 0.75);
        assert_eq!(scale_for(&on, big, false), 1.0);
        assert_eq!(scale_for(&on, 1920.0 * 1080.0, true), 1.0);
        assert_eq!(scale_for(&on, 3840.0 * 2160.0, true), 0.5);
        // Classic: Auto keeps every pixel; a chosen 75% counts there too
        let classic = Settings { enabled: false, ..on };
        assert_eq!(scale_for(&classic, big, true), 1.0);
        assert_eq!(scale_for(&Settings { render_scale: RENDER_75, ..classic }, big, false), 0.75);
        // never below about 720p
        let k = scale_for(&Settings { render_scale: RENDER_50, ..on }, 1920.0 * 1080.0, false);
        assert!((k * k * 1920.0 * 1080.0 - RENDER_MIN_PIXELS).abs() < 1.0);
        // pixel-perfect scaling keeps every pixel
        assert_eq!(scale_for(&Settings { render_scale: RENDER_50, pixel_perfect: true, ..on }, big, false), 1.0);
    }

    #[test]
    fn built_in_graphics_by_name() {
        assert!(is_built_in("Intel", "Intel(R) Iris(R) Xe Graphics"));
        assert!(is_built_in("Intel", "Intel(R) UHD Graphics 620"));
        assert!(!is_built_in("Intel", "Intel(R) Arc(TM) A770 Graphics"));
        assert!(is_built_in("ATI Technologies Inc.", "AMD Radeon(TM) Graphics"));
        assert!(is_built_in("ATI Technologies Inc.", "AMD Radeon 780M Graphics"));
        assert!(!is_built_in("ATI Technologies Inc.", "AMD Radeon RX 6600"));
        assert!(!is_built_in("NVIDIA Corporation", "NVIDIA GeForce RTX 3060 Laptop GPU/PCIe/SSE2"));
        assert!(is_built_in("ARM", "Mali-G78"));
        assert!(is_built_in("Qualcomm", "Adreno (TM) 650"));
    }

    #[test]
    fn the_guard_skips_multisampling_where_it_does_nothing() {
        // a browser never multisamples: the scaler, then the effects
        let s = Settings { enabled: true, fx_scaler: false, msaa: true, ..Default::default() };
        let px = 800.0 * 600.0;
        assert_eq!(slower(s, false, px, false).map(|r| r.1), Some("STR_ENHANCED_SLOW_EFFECTS"));
        assert_eq!(slower(s, true, px, false).map(|r| r.1), Some("STR_ENHANCED_SLOW_MSAA"));
    }

    #[test]
    fn the_start_up_trial_needs_frames_and_seconds() {
        // 240 frames a second: 60 frames is a quarter of a second, not enough (issue #55)
        let mut t = Trial::NEW;
        let mut now = 100.0;
        for _ in 0..240 * 19 {
            assert!(!t.frame(now));
            now += 1.0 / 240.0;
        }
        now += 1.5;
        assert!(t.frame(now));
        // two frames a second for a minute: the seconds are there, the frames too after 30 s
        let mut t = Trial::NEW;
        let mut done = None;
        for i in 0..120 {
            if t.frame(i as f64 * 0.5) {
                done = done.or(Some(i));
            }
        }
        assert_eq!(done, Some(59));
        // a clock that jumps back starts the time again
        let mut t = Trial::NEW;
        for i in 0..100 {
            t.frame(50.0 + i as f64);
        }
        assert!(!t.frame(10.0));
        assert!(!t.frame(29.0));
        assert!(t.frame(30.0));
    }

    #[test]
    fn a_smooth_game_or_a_hidden_tab_changes_nothing() {
        set(Settings { enabled: true, fx_scaler: true, ..Default::default() });
        // the start's grace: slow frames while the art loads count for nothing
        let mut t = 100.0;
        for _ in 0..7 {
            assert!(guard_frame(t, (800.0, 600.0)).is_none());
            t += 1.0;
        }
        // 30 frames a second for five seconds
        t += 2.0;
        for _ in 0..150 {
            assert!(guard_frame(t, (800.0, 600.0)).is_none());
            t += 1.0 / 30.0;
        }
        // a hidden tab: no frames for a minute, then smooth again
        t += 60.0;
        for _ in 0..150 {
            assert!(guard_frame(t, (800.0, 600.0)).is_none());
            t += 1.0 / 30.0;
        }
        // fifteen frames a second (under the guard's twenty): the scaler's quicker filter after the window
        let mut hit = None;
        for _ in 0..90 {
            t += 1.0 / 15.0;
            hit = hit.or(guard_frame(t, (800.0, 600.0)));
        }
        assert_eq!(hit.map(|h| h.1), Some("STR_ENHANCED_SLOW_SCALER_SHARP"));
        set(Settings::default());
    }

    #[test]
    fn switching_enhanced_on_again_gets_its_own_grace() {
        set(Settings { enabled: true, fx_scaler: true, ..Default::default() });
        // the start's grace, then a smooth game
        let mut t = 100.0;
        while t < 120.0 {
            assert!(guard_frame(t, (800.0, 600.0)).is_none());
            t += 1.0 / 30.0;
        }
        // switched off, then on again: five frames a second for the next seven seconds while the art is made again
        set(Settings { enabled: false, fx_scaler: true, ..Default::default() });
        assert!(guard_frame(t, (800.0, 600.0)).is_none());
        t += 1.0 / 30.0;
        set(Settings { enabled: true, fx_scaler: true, ..Default::default() });
        let end = t + 7.0;
        while t < end {
            assert!(guard_frame(t, (800.0, 600.0)).is_none());
            t += 0.2;
        }
        // still slow once it has settled: the guard steps down as before
        let mut hit = None;
        for _ in 0..80 {
            t += 0.2;
            hit = hit.or(guard_frame(t, (800.0, 600.0)));
        }
        assert_eq!(hit.map(|h| h.1), Some("STR_ENHANCED_SLOW_SCALER_SHARP"));
        set(Settings::default());
    }
}
