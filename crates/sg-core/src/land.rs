//! New-game land, as the publisher's golf.exe builds it (docs/PUBLISHER_EXE_NOTES.md, "Properties and new-game land").
//!
//! A new game first deals the sixteen properties out to sixteen "offer slots" at random. The slot decides the acreage and the
//! price; the property decides the theme, the coast and the relief. Picking a property runs the land generator for its slot:
//! random streaks of trees, a creek, a coastline, scattered ponds and rock patches, wildlife spots, the clubhouse, the
//! property's own landmark or free building, a few obstacles that grow with the difficulty, and finally the land outside the
//! purchased acreage. Everything here follows the exe's rules and its random number generator; the code is our own.
//!
//! Map layout follows the exe: tiles are addressed (a, b) with a the first index, 50 x 50 tiles, and corner heights on a 51 x 51
//! grid. `to_terrain` converts to the port's Terrain (x = a, y = b).

use crate::lang::{tr, trf};
use crate::terrain::Terrain;

/// The map's edge in tiles for the map in play.
#[inline]
pub fn mn() -> i32 {
    crate::mapsize::n()
}

#[inline]
fn nn() -> usize {
    crate::mapsize::tiles()
}

#[inline]
fn hn() -> usize {
    crate::mapsize::corners()
}

/// The corner grid's row pitch (51 on the original's map).
#[inline]
fn hp() -> i32 {
    crate::mapsize::n() + 1
}

/// The exe's random number generator: a 32-bit LCG (x * 1103515245 + 12345), seeded with the Windows millisecond clock times 37.
/// A draw takes bits 16..30 as a fraction of 1 and scales it by the (16-bit) range, truncating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExeRng {
    pub state: u32,
}

impl ExeRng {
    pub fn from_clock(ms: u32) -> Self {
        ExeRng { state: ms.wrapping_mul(37) }
    }
    pub fn below(&mut self, n: i32) -> i32 {
        self.state = self.state.wrapping_mul(0x41c6_4e6d).wrapping_add(0x3039);
        let r = (self.state >> 16) & 0x7fff;
        ((r as f64 / 32768.0) * ((n as u32 & 0xffff) as f64)) as i32
    }
}

/// Height noise: a 16 x 16 grid of random values 0..15 that wraps around, read with bilinear interpolation. The exe fills it once
/// at start-up (drawing 18 x 18 values, of which the 16 x 16 corner is used).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Noise {
    g: [[i32; 17]; 17],
}

impl Noise {
    pub fn new(rng: &mut ExeRng) -> Noise {
        let mut src = [[0i32; 18]; 18];
        for row in src.iter_mut() {
            for v in row.iter_mut() {
                *v = rng.below(16);
            }
        }
        let mut g = [[0i32; 17]; 17];
        for r in 0..16 {
            for c in 0..16 {
                g[r][c] = src[r][c];
            }
            g[r][16] = g[r][0];
        }
        g[16] = g[0];
        Noise { g }
    }

    /// The grid as the exe keeps it (0x838c1c: 19 x 19 signed bytes, row r at r * 19, of which the 17 x 17 corner is read),
    /// as an original saved game holds it (sve.rs). None when the bytes are too few.
    pub fn from_exe_grid(b: &[u8]) -> Option<Noise> {
        if b.len() < 17 * 19 {
            return None;
        }
        let mut g = [[0i32; 17]; 17];
        for (r, row) in g.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = b[r * 19 + c] as i8 as i32;
            }
        }
        Some(Noise { g })
    }

    fn sample(&self, x: i32, y: i32) -> i32 {
        let i = (((x - 0x80) >> 8) & 15) as usize;
        let j = (((y - 0x80) >> 8) & 15) as usize;
        let fx = ((x - 0x80) >> 3) & 31;
        let fy = ((y - 0x80) >> 3) & 31;
        let g = &self.g;
        let s = g[i][j + 1] * (32 - fx) * fy + g[i + 1][j] * (32 - fy) * fx + g[i][j] * (32 - fx) * (32 - fy) + g[i + 1][j + 1] * fy * fx;
        s / 32
    }

    /// Two octaves mixed 6:4, scaled to 0..512.
    pub fn field(&self, a: i32, b: i32) -> i32 {
        let n1 = self.sample(a >> 2, b >> 2);
        let n2 = self.sample((a >> 2) * 2, (b >> 2) * 2);
        let v = (n1 * 6 + n2 * 4) * 7;
        clamp_exe((v / 64) >> 1, 0, 0x200)
    }

    /// The field for a map larger than the original's. The 16 x 16 grid wraps every 128 tiles on hilly land (64 for its
    /// second octave), so hills would visibly repeat; this mixes the field with a second read of the same grid, transposed,
    /// stretched by 7/5 and shifted, whose period does not line up with the first (together they repeat only after 7 x as
    /// far), and stretches the mix back to the field's spread around its mean (131).
    pub fn field_wide(&self, a: i32, b: i32) -> i32 {
        let v1 = self.field(a, b);
        let v2 = self.field(b * 5 / 7 + 0x1d00, a * 5 / 7 + 0x0b80);
        let mean = 131;
        clamp_exe(mean + ((v1 + v2) / 2 - mean) * 4 / 3, 0, 0x200)
    }
}

/// The exe's clamp: below lo gives lo; above hi gives hi only when lo <= hi.
fn clamp_exe(v: i32, lo: i32, hi: i32) -> i32 {
    let v = v.max(lo);
    if v > hi && lo <= hi {
        hi
    } else {
        v
    }
}

/// One of the exe's sixteen property records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropertyRecord {
    /// The place (a text key, see `name`).
    pub name_key: &'static str,
    /// The course's own name (record +0x19), used in the date caption and the messages (a text key, see `course`).
    pub course_key: &'static str,
    /// The property's bonus (a text key, see `bonus`).
    pub bonus_key: &'static str,
    /// Marker position on the world map art.
    pub map_x: i32,
    pub map_y: i32,
    /// Exe theme order: 0 Parkland, 1 Desert, 2 Tropical, 3 Links.
    pub theme: u8,
    /// 0 inland (owned land is a square), 1 coast (the sea runs along one side), 2 island (the land is ringed by water).
    pub coast: u8,
    /// 0 gentle, 1 rolling, 2 hilly.
    pub relief: u8,
}

#[allow(clippy::too_many_arguments)]
const fn rec(
    name: &'static str,
    course: &'static str,
    bonus: &'static str,
    map_x: i32,
    map_y: i32,
    theme: u8,
    coast: u8,
    relief: u8,
) -> PropertyRecord {
    PropertyRecord { name_key: name, course_key: course, bonus_key: bonus, map_x, map_y, theme, coast, relief }
}

impl PropertyRecord {
    /// The place's name.
    pub fn name(&self) -> &'static str {
        crate::lang::text(self.name_key)
    }

    /// The course's own name.
    pub fn course(&self) -> &'static str {
        crate::lang::text(self.course_key)
    }

    /// The property's bonus.
    pub fn bonus(&self) -> &'static str {
        crate::lang::text(self.bonus_key)
    }
}

/// The properties the exe names outside the land generator, by their site id (0x571ff4).
pub const P_LAS_VEGAS: usize = 3;
pub const P_IRELAND: usize = 10;
pub const P_SPAIN: usize = 13;

pub const RECORDS: [PropertyRecord; 16] = [
    rec("STR_PROPERTY_MONTEREY", "STR_COURSE_MONTEREY", "STR_BONUS_MONTEREY", 53, 226, 0, 1, 1),
    rec("STR_PROPERTY_SAN_DIEGO", "STR_COURSE_SAN_DIEGO", "STR_BONUS_SAN_DIEGO", 53, 244, 0, 1, 0),
    rec("STR_PROPERTY_ROCKY_MTNS", "STR_COURSE_ROCKY_MTNS", "STR_BONUS_ROCKY_MTNS", 92, 226, 0, 0, 2),
    rec("STR_PROPERTY_LAS_VEGAS", "STR_COURSE_LAS_VEGAS", "STR_BONUS_LAS_VEGAS", 73, 241, 1, 0, 0),
    rec("STR_PROPERTY_PHOENIX", "STR_COURSE_PHOENIX", "STR_BONUS_PHOENIX", 70, 262, 1, 0, 0),
    rec("STR_PROPERTY_HAWAII", "STR_COURSE_HAWAII", "STR_BONUS_HAWAII", 26, 327, 2, 1, 1),
    rec("STR_PROPERTY_OAHU", "STR_COURSE_OAHU", "STR_BONUS_OAHU", 23, 311, 2, 2, 0),
    rec("STR_PROPERTY_NOVA_SCOTIA", "STR_COURSE_NOVA_SCOTIA", "STR_BONUS_NOVA_SCOTIA", 158, 250, 3, 1, 1),
    rec("STR_PROPERTY_NORTHEAST", "STR_COURSE_NORTHEAST", "STR_BONUS_NORTHEAST", 138, 254, 0, 0, 1),
    rec("STR_PROPERTY_CAROLINA", "STR_COURSE_CAROLINA", "STR_BONUS_CAROLINA", 133, 272, 0, 0, 0),
    rec("STR_PROPERTY_IRELAND", "STR_COURSE_IRELAND", "STR_BONUS_IRELAND", 262, 232, 3, 0, 2),
    rec("STR_PROPERTY_SCOTLAND", "STR_COURSE_SCOTLAND", "STR_BONUS_SCOTLAND", 266, 222, 3, 1, 0),
    rec("STR_PROPERTY_WALES", "STR_COURSE_WALES", "STR_BONUS_WALES", 272, 239, 3, 2, 1),
    rec("STR_PROPERTY_SPAIN", "STR_COURSE_SPAIN", "STR_BONUS_SPAIN", 275, 270, 1, 1, 1),
    rec("STR_PROPERTY_FLORIDA", "STR_COURSE_FLORIDA", "STR_BONUS_FLORIDA", 125, 298, 2, 1, 0),
    rec("STR_PROPERTY_JAMAICA", "STR_COURSE_JAMAICA", "STR_BONUS_JAMAICA", 129, 342, 2, 0, 1),
];

/// Price of an offer slot, in the exe's money units (one unit is 100 of the game's money).
pub const SLOT_PRICE_UNITS: [i32; 16] = [500, 600, 700, 800, 1200, 1500, 2000, 2500, 3000, 4000, 5000, 6000, 7000, 8000, 9000, 10000];

/// One offer slot: which property it holds and the acreage the deal comes with.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Slot {
    pub property: usize,
    pub acres: i32,
}

impl Slot {
    pub fn record(&self) -> &'static PropertyRecord {
        &crate::data::records()[self.property]
    }
}

/// The acreage property `p` comes with in offer slot `i`: (slot + 4) x 10, plus 10 (slots 0..3) or 20 (later slots) for an
/// inland property, minus the same for an island; 250 in a sandbox game. On a larger map (crate::mapsize) the deal grows with
/// the map's area: acres x n^2 / 2500, rounded, so the property is the same share of the map.
pub fn slot_acres(i: i32, p: usize, sandbox: bool) -> i32 {
    if sandbox {
        return crate::mapsize::scale_area(250);
    }
    let bonus = if i > 3 { 20 } else { 10 };
    let base = (i + 4) * 10;
    crate::mapsize::scale_area(match crate::data::records()[p].coast {
        0 => base + bonus,
        2 => base - bonus,
        _ => base,
    })
}

/// Deals the properties out to the sixteen slots. Slots 12..15 (the dearest) get four different themes; slot 0 (the cheapest)
/// always gets a Parkland property; the rest are random. Acres are (slot + 4) x 10, plus 10 (slots 0..3) or 20 (later slots)
/// for an inland property, minus the same for an island; sandbox games get 250 acres everywhere.
pub fn deal_offer(rng: &mut ExeRng, sandbox: bool) -> [Slot; 16] {
    let mut slot: [Option<usize>; 16] = [None; 16];
    let acres_for = |i: i32, p: usize| slot_acres(i, p, sandbox);
    let mut out = [Slot { property: 0, acres: 0 }; 16];
    // Slots 12..15: one property per theme.
    let mut i = 12;
    while i < 16 {
        let p = rng.below(16) as usize;
        if (12..i).any(|j| crate::data::records()[slot[j].unwrap()].theme == crate::data::records()[p].theme) {
            continue;
        }
        slot[i] = Some(p);
        out[i] = Slot { property: p, acres: acres_for(i as i32, p) };
        i += 1;
    }
    // Slots 0..11: properties not dealt yet; slot 0 must be Parkland.
    let mut i = 0;
    while i < 12 {
        let p = rng.below(16) as usize;
        let taken = slot.contains(&Some(p));
        if taken || (i == 0 && crate::data::records()[p].theme != 0) {
            continue;
        }
        slot[i] = Some(p);
        out[i] = Slot { property: p, acres: acres_for(i as i32, p) };
        i += 1;
    }
    out
}

/// Per-type table the exe keeps for its 23 tile types (copied at start-up from a static table in the exe).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeInfo {
    /// The type's name (a text key: `tr(name_key)`).
    pub name_key: &'static str,
    /// Byte +0x22: types with a positive value collapse into class 4 for border drawing in the Desert theme (types 5 and 7 excepted).
    pub desert_group: i8,
    /// Byte +0x24: what a tile of this type adds to the clearing cost of a building footprint.
    pub clear_cost: u8,
    /// Byte +0x25: copied to a per-tile layer whenever a tile is set (its use is not traced yet).
    pub layer: u8,
    /// Byte +0x26: the class handed to Terrain.dll for border drawing (tiles of one class blend).
    pub class: u8,
}

const fn ti(name: &'static str, desert_group: i8, clear_cost: u8, layer: u8, class: u8) -> TypeInfo {
    TypeInfo { name_key: name, desert_group, clear_cost, layer, class }
}

pub const TYPES: [TypeInfo; 23] = [
    ti("STR_TERRAIN_TEES", 0, 0, 2, 0),
    ti("STR_TERRAIN_GREEN", -1, 0, 1, 1),
    ti("STR_TERRAIN_FAIRWAY", 0, 0, 1, 2),
    ti("STR_TERRAIN_FIRM_FAIRWAY", 0, 0, 1, 2),
    ti("STR_TERRAIN_ROUGH", 1, 0, 2, 4),
    ti("STR_TERRAIN_DEEP_ROUGH", 2, 0, 3, 4),
    ti("STR_TERRAIN_MOUND", 2, 0, 3, 4),
    ti("STR_TERRAIN_SAND_TRAP", 3, 0, 4, 7),
    ti("STR_TERRAIN_WASTE_BUNKER", 2, 0, 3, 8),
    ti("STR_TERRAIN_POT_BUNKER", 5, 0, 5, 7),
    ti("STR_TERRAIN_RAVINE", 5, 0, 3, 4),
    ti("STR_TERRAIN_BRUSH", 3, 0, 3, 4),
    ti("STR_TERRAIN_ROCKS", 3, 5, 4, 4),
    ti("STR_TERRAIN_TREE", 4, 5, 4, 13),
    ti("STR_TERRAIN_PINE_TREE", 4, 5, 4, 13),
    ti("STR_TERRAIN_PALM_TREE", 4, 5, 4, 13),
    ti("STR_TERRAIN_ELM_TREE", 4, 10, 4, 13),
    ti("STR_TERRAIN_WATER", 8, 10, 16, 17),
    ti("STR_TERRAIN_WETLANDS", 3, 50, 4, 4),
    ti("STR_TERRAIN_MARSH", 3, 100, 4, 4),
    ti("STR_TERRAIN_OUT_OF_BOUNDS", 8, 0, 12, 18),
    ti("STR_TERRAIN_BUILDING", 4, 0, 4, 18),
    ti("STR_TERRAIN_BUILDING", 4, 0, 4, 18),
];

pub const T_TEE: u8 = 0;
pub const T_GREEN: u8 = 1;
pub const T_ROUGH: u8 = 4;
pub const T_DEEP_ROUGH: u8 = 5;
pub const T_WASTE: u8 = 8;
pub const T_RAVINE: u8 = 10;
pub const T_BRUSH: u8 = 11;
pub const T_ROCKS: u8 = 12;
pub const T_TREE: u8 = 13;
pub const T_PINE: u8 = 14;
pub const T_PALM: u8 = 15;
pub const T_ELM: u8 = 16;
pub const T_WATER: u8 = 17;
pub const T_WETLANDS: u8 = 18;
pub const T_MARSH: u8 = 19;
pub const T_OUT: u8 = 20;
pub const T_HOME_SITE: u8 = 21;
pub const T_BUILDING: u8 = 22;

/// Border class of a tile type as the exe hands it to Terrain.dll, with the Desert override.
///
/// The exe builds the classes it hands over (0x449400, run after the theme is loaded) from the runtime terrain table: byte
/// +0x26 of each type, except that in the Desert every type with a positive byte +0x22 is sent as class 4, deep rough and
/// sand trap excepted. The Desert's theme loader (0x43dbe0) has already set deep rough's class byte to 5 (it writes 5 to
/// 0x578466, record 5 +0x26), so there deep rough, which the Desert draws as its green "Rough", is a class of its own:
/// next to the sandy desert ground, the out-of-bounds land at the map's edge, buildings and landmarks (all class 4 there)
/// it draws the darker grass collar, as the original does, rather than the same-class pieces that show sand round their
/// edges (issue #118). The other themes keep deep rough in class 4 with the rough.
pub fn border_class(ty: u8, desert: bool) -> u8 {
    let Some(t) = crate::data::get().land_types.get(ty as usize) else { return ty };
    if desert && ty == T_DEEP_ROUGH {
        5
    } else if desert && t.desert_group > 0 && ty != 7 {
        4
    } else {
        t.class
    }
}

/// A terrain type's class as the game's own rules read it (golfer thoughts, spectators, stories, weeds): the type table's,
/// but for the desert's deep rough, 5 instead of 4. The exe's theme loader (0x43dbe0) writes that 5 into the table itself
/// (0x578466: the class byte of type 5 in the 0x30-byte rows at 0x578376, the table the game's rules read, e.g. the water
/// test at 0x578376 + type * 0x30 == 0x11), so on a desert course deep rough is no class-4 ground for any of them (#118;
/// the drawing's border classes follow it in [`border_class`]).
pub fn class(ty: u8) -> u8 {
    class_in(ty, NAME_THEME.load(std::sync::atomic::Ordering::Relaxed))
}

/// [`class`] in the exe's theme `theme` (1 is the desert).
pub fn class_in(ty: u8, theme: u8) -> u8 {
    if ty == T_DEEP_ROUGH && theme == 1 {
        5
    } else {
        crate::data::get().land_types.get(ty as usize).map_or(0, |r| r.class)
    }
}

/// The theme whose building names [`building_name`] gives (the exe's theme number: 0 Parkland, 1 Desert, 2 Tropical, 3
/// Links); `NO_THEME` until a theme is loaded, which keeps the table's own names.
static NAME_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(NO_THEME);
const NO_THEME: u8 = 0xff;

/// Sets the theme the building names follow. The exe does this as it loads a theme (the theme loader 0x43dbe0): it
/// copies that theme's names over four entries of its object table, so every screen that names a building from the table
/// (the Add Buildings panel, the hover box, the unlock message, the ledger, Home Values) shows the theme's name.
pub fn set_name_theme(exe_theme: u8) {
    NAME_THEME.store(exe_theme.min(3), std::sync::atomic::Ordering::Relaxed);
}

/// The kinds whose name depends on the theme, and each theme's name for them (EXACT: the strings the theme loader 0x43dbe0 copies
/// over the table's Snack Bar, Swim Club, Marina and Airstrip entries), by the exe's theme number.
const THEMED_KINDS: [i32; 4] = [7, 9, 12, 14];
const THEMED_NAMES: [[&str; 4]; 4] = [
    ["STR_BUILDING_SNACK_BAR", "STR_BUILDING_TENNIS_COURT", "STR_BUILDING_MARINA", "STR_BUILDING_AIRSTRIP"],
    ["STR_BUILDING_SNACK_BAR", "STR_BUILDING_SPA", "STR_BUILDING_HELIPAD", "STR_BUILDING_CASINO"],
    ["STR_BUILDING_SNACK_BAR", "STR_BUILDING_SWIM_CLUB", "STR_BUILDING_MARINA", "STR_BUILDING_THEME_PARK"],
    ["STR_BUILDING_PUB", "STR_BUILDING_STABLE", "STR_BUILDING_CHURCH", "STR_BUILDING_CASTLE"],
];

/// The name of a building or object kind in a theme (the exe's theme number; `NO_THEME` for the table's own names), "" for
/// an unknown kind. A data pack's own name for a kind (docs/MODDING.md) is kept in every theme.
pub fn building_name_in(kind: i32, exe_theme: u8) -> &'static str {
    let Some(b) = crate::data::buildings().get(kind.max(0) as usize).filter(|_| kind >= 0) else { return "" };
    let themed = THEMED_KINDS.iter().position(|&k| k == kind).filter(|_| exe_theme <= 3 && b.0 == BUILDINGS[kind as usize].0);
    match themed {
        Some(i) => tr(THEMED_NAMES[exe_theme as usize][i]),
        None => crate::lang::text(b.0),
    }
}

/// The name of a building or object kind (the data tables' `BUILDINGS`) in the loaded theme, "" for an unknown kind.
pub fn building_name(kind: i32) -> &'static str {
    building_name_in(kind, NAME_THEME.load(std::sync::atomic::Ordering::Relaxed))
}

/// A terrain type's name from the terrain table (crate::course::type_name) in the loaded theme: the theme loader renames some
/// of the table's records (crate::tracts::theme_names: the desert's rough is its desert, its deep rough its rough, its
/// wetlands a canyon...), so every screen that names a terrain type from the table (the undo's label, issue #116) shows the
/// theme's name. "" for an unknown type.
pub fn terrain_name(ty: i32) -> &'static str {
    terrain_name_in(ty, NAME_THEME.load(std::sync::atomic::Ordering::Relaxed))
}

/// A terrain type's name in a theme (the exe's theme number; `NO_THEME` for the table's own names), "" for an unknown type.
pub fn terrain_name_in(ty: i32, theme: u8) -> &'static str {
    u8::try_from(ty)
        .ok()
        .filter(|_| theme <= 3)
        .and_then(|t| crate::tracts::theme_names(t, theme))
        .map_or_else(|| crate::course::type_name(ty), |(one, _)| one)
}

/// Buildings and objects: (name key, footprint edge in tiles, price in money units), by the exe's object kind.
pub const BUILDINGS: [(&str, i32, i32); crate::facilities::KINDS] = [
    ("STR_BUILDING_PATHWAY", 1, 1),
    ("STR_BUILDING_BENCHES", 1, 2),
    ("STR_BUILDING_FLOWER_BED", 1, 5),
    ("STR_BUILDING_BALL_WASHER", 1, 50),
    ("STR_BUILDING_LANDMARK", 1, 15),
    ("STR_BUILDING_HOME_SITE", 2, 10),
    ("STR_BUILDING_PUTTING_GREEN", 3, 100),
    ("STR_BUILDING_SNACK_BAR", 2, 150),
    ("STR_BUILDING_PRO_SHOP", 2, 200),
    ("STR_BUILDING_SWIM_CLUB", 3, 300),
    ("STR_BUILDING_DRIVING_RANGE", 5, 250),
    ("STR_BUILDING_CART_GARAGE", 2, 400),
    ("STR_BUILDING_MARINA", 2, 1000),
    ("STR_BUILDING_RESORT_HOTEL", 4, 2500),
    ("STR_BUILDING_AIRSTRIP", 6, 5000),
    ("STR_BUILDING_CLUBHOUSE", 4, 200),
    ("STR_BUILDING_WILLOW_TREE", 1, 25),
    ("STR_BUILDING_TV_TOWER", 1, 10),
    ("STR_BUILDING_TV_BOOTH", 1, 10),
    ("STR_BUILDING_SCENIC_BRIDGE", 1, 100),
    // the port's own (crate::facilities)
    ("STR_BUILDING_GOLF_ACADEMY", 3, 800),
    ("STR_BUILDING_MINI_GOLF", 3, 600),
];
/// No undo record on a tile.
pub const UNDO_NONE: u8 = 0xff;
pub const K_PATH: i32 = 0;
pub const K_BENCH: i32 = 1;
pub const K_FLOWERS: i32 = 2;
pub const K_WILLOW: i32 = 16;
pub const K_BRIDGE: i32 = 19;
pub const K_TV_TOWER: i32 = 17;
pub const K_TV_BOOTH: i32 = 18;
pub const K_WASHER: i32 = 3;
pub const K_LANDMARK: i32 = 4;
pub const K_HOME_SITE: i32 = 5;
pub const K_PUTTING_GREEN: i32 = 6;
pub const K_DRIVING_RANGE: i32 = 10;
pub const K_SNACK_BAR: i32 = 7;
pub const K_MARINA: i32 = 12;
pub const K_CLUBHOUSE: i32 = 15;

/// Whether a kind keeps a building level, so that building it again upgrades the one standing (EXACT): the kinds from the
/// Putting Green up except the Snack Bar. The exe raises the level table 0x5a8c38 from the records for every kind from 6 but
/// the Snack Bar (the refresh 0x42f340 skips kind 7 at 0x42f41e, and the load zeroes its entry at 0x40fcf7), and the
/// placement only removes the standing buildings of a kind whose level is not 0 (0x41f926). So the Snack Bar's level is
/// always 0: it is never upgraded nor greyed out, every one costs the base price, and any number of them may stand.
pub fn kind_has_levels(kind: i32) -> bool {
    kind >= K_PUTTING_GREEN && kind != K_SNACK_BAR
}

/// Tile flag bits the generator uses.
pub mod flag {
    /// A path is laid on the tile.
    pub const PATH: u16 = 0x20;
    /// The path (or building) is joined to the clubhouse.
    pub const JOINED: u16 = 0x40;
    /// A wildlife or scenery spot.
    pub const SPOT: u16 = 0x100;
    /// Second path style bit, set on alternate tiles around some landmarks.
    pub const PATH_ALT: u16 = 0x200;
    /// Part of a building or object footprint.
    pub const FOOTPRINT: u16 = 0x400;
    /// Creek tiles (cleared again before the generator finishes) and garden borders.
    pub const CREEK: u16 = 0x1000;
    /// Set on the 48th tile of a tree streak.
    pub const STREAK_48: u16 = 0x2000;
    /// Holds a difficulty obstacle.
    pub const OBSTACLE: u16 = 0x8000;
}

/// An object on the map (the exe's 16-byte object record): a building, a landmark or an obstacle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Object {
    pub kind: i32,
    pub a: i32,
    pub b: i32,
    /// Facing 0..3.
    pub dir: u8,
    pub flags: u8,
    /// Landmark look (what the landmark is), for kind 4; building level for kinds 6 and up; a home site's owner.
    pub sub: i32,
    /// A home site's smoothed lot value (+0xc), which sizes the house drawn on it.
    pub val: i32,
}

/// Generated land in the exe's layout.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Land {
    /// The map's edge in tiles (crate::mapsize); absent from saves of the original's size.
    #[serde(default = "original_size", skip_serializing_if = "is_original_size")]
    pub n: i32,
    pub slot_index: usize,
    pub slot: Slot,
    pub difficulty: i32,
    pub ty: Vec<u8>,
    pub flags: Vec<u16>,
    pub layer: Vec<u8>,
    /// Per tile: water depth 0..2 for water, object index (0xff = none) for footprints.
    pub var: Vec<u8>,
    /// Corner heights, 51 x 51, sea level 3, at most 15.
    pub height: Vec<u8>,
    /// The map before the land outside the purchase was marked; buying land restores tiles from here.
    pub original: Vec<u8>,
    pub objects: Vec<Object>,
    /// Clubhouse anchor (its footprint is 4 x 4 tiles from here).
    pub clubhouse: (i32, i32),
    /// Where the first employee starts (one tile in from the clubhouse anchor).
    pub staff_start: (i32, i32),
    /// Map point the exe stores with the clubhouse: (anchor a + 6, anchor b - 4).
    pub view: (i32, i32),
    /// Width of the unowned border.
    pub margin: i32,
    hill: i32,
    /// Per tile undo record (0x5830b8): 0xff none, below 0x7d the tile type before a terrain change, 0x80 | kind for an item
    /// placed on the tile; and the amount (units) an undo gives back (0x59c090).
    pub undo: Vec<u8>,
    pub refund: Vec<i8>,
    /// Growth counter per tile (0x578804; flower beds and willows grow, as weeds do).
    pub growth: Vec<u8>,
}

fn original_size() -> i32 {
    crate::mapsize::ORIGINAL
}

fn is_original_size(n: &i32) -> bool {
    *n == crate::mapsize::ORIGINAL
}

const DX: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
const DY: [i32; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];

fn idx(a: i32, b: i32) -> usize {
    (a * mn() + b) as usize
}

impl Land {
    pub fn tile(&self, a: i32, b: i32) -> u8 {
        self.ty[idx(a, b)]
    }

    /// Tile type at a flat index; reads past the map count as land (the exe reads neighbouring memory there).
    fn ty_at(&self, i: i32) -> u8 {
        if (0..nn() as i32).contains(&i) {
            self.ty[i as usize]
        } else {
            0xff
        }
    }

    fn set_ty(&mut self, i: i32, t: u8) {
        if (0..nn() as i32).contains(&i) {
            self.ty[i as usize] = t;
            self.layer[i as usize] = crate::data::land_type(t).layer;
        }
    }

    fn h(&self, i: i32) -> u8 {
        if (0..hn() as i32).contains(&i) {
            self.height[i as usize]
        } else {
            0
        }
    }

    fn set_h(&mut self, i: i32, v: u8) {
        if (0..hn() as i32).contains(&i) {
            self.height[i as usize] = v;
        }
    }

    fn flags_or(&mut self, i: i32, f: u16) {
        if (0..nn() as i32).contains(&i) {
            self.flags[i as usize] |= f;
        }
    }

    /// 1 for tiles off the map or outside the owned land, else 0.
    fn blocked(&self, a: i32, b: i32) -> bool {
        !(0..mn()).contains(&a) || !(0..mn()).contains(&b) || self.tile(a, b) == T_OUT
    }

    /// Corner height while the land is being made: from the noise, by relief and difficulty. Water corners and corners of
    /// wetlands and marsh sit at sea level.
    fn noise_height(&self, noise: &Noise, a: i32, b: i32) -> u8 {
        if !(0..mn()).contains(&a) || !(0..mn()).contains(&b) {
            return 3;
        }
        let here = self.tile(a, b);
        let next = self.ty_at(idx(a, b) as i32 + mn());
        if here == T_WATER || next == T_WATER || here == T_WETLANDS || here == T_MARSH {
            return 3;
        }
        let rec = self.slot.record();
        let shift = if rec.relief == 2 { 7 } else { 6 };
        let mut n = if crate::mapsize::original() { noise.field(a << shift, b << shift) } else { noise.field_wide(a << shift, b << shift) };
        if rec.theme == 1 && b < 16 {
            n -= (16 - b) * self.hill / 6;
        }
        clamp_exe(n / self.hill + 1, 3 + (self.difficulty != 0) as i32, 15) as u8
    }

    /// Corner height once the game runs: sea level off the map and deep in the unowned land, else the stored height.
    pub fn corner(&self, a: i32, b: i32) -> u8 {
        if !(0..mn()).contains(&a) || !(0..mn()).contains(&b) {
            return 3;
        }
        if self.tile(a, b) == T_OUT && self.blocked(a - 1, b) && self.blocked(a, b + 1) {
            return 3;
        }
        self.height[(a * hp() + b) as usize]
    }

    fn object_at(&self, i: usize) -> Option<&Object> {
        self.objects.get(self.var[i] as usize)
    }

    /// Footprint test for an object of `kind` and edge `size` at (a, b), with a one-tile ring around it. Returns the clearing
    /// cost, or None when the spot is not allowed.
    pub fn fits(&self, a: i32, b: i32, size: i32, kind: i32, theme: u8) -> Option<i32> {
        // A footprint tile keeps its object's index in a byte (0xff: none), so there is room for 255 objects. The exe has no
        // check and would mix the records up past that; a larger map can get there, so the port refuses the 256th.
        if (4..BUILDINGS.len() as i32).contains(&kind) && self.objects_full() {
            return None;
        }
        let mut cost = 0;
        let mut dry_ring = false;
        if size >= -1 {
            for r in -1..=size {
                for c in -1..=size {
                    let (ta, tb) = (a + r, b + c);
                    let i = ta * mn() + tb;
                    let ring = r == -1 || c == -1 || r == size || c == size;
                    if ring {
                        if self.ty_at(i) != T_WATER {
                            dry_ring = true;
                        }
                        continue;
                    }
                    if self.blocked(ta, tb) {
                        return None;
                    }
                    let t = self.ty_at(i);
                    let f = self.flags[i as usize];
                    if kind == K_MARINA && (theme == 0 || theme == 2) && t != T_WATER {
                        return None;
                    }
                    if kind != 0 {
                        if t == T_HOME_SITE || t == 0 || f & 0x8080 != 0 {
                            return None;
                        }
                        if (t == T_BUILDING || f & flag::FOOTPRINT != 0) && self.object_at(i as usize).map(|o| o.kind) != Some(kind) {
                            return None;
                        }
                    }
                    if crate::data::land_type(t).class == 13
                        || t == T_ROCKS
                        || (t == T_WATER && kind != K_MARINA)
                        || t == T_WETLANDS
                        || t == T_MARSH
                    {
                        cost += crate::data::land_type(t).clear_cost as i32;
                    }
                    if f & 0x8000 != 0 {
                        return None;
                    }
                }
            }
            if dry_ring {
                return Some(cost);
            }
        }
        if kind != 0 && kind != 4 {
            return None;
        }
        Some(cost)
    }

    /// Whether the footprint of edge `size` at (a, b) covers a tile of a building or other object already standing. `fits`
    /// lets a lot overlap an object of its own kind (the exe's 0x40db90, for an upgrade moving its building), so the original
    /// also lets a second ball washer or landmark go down on top of the first and charges for it again; "Fix original bugs"
    /// asks this to refuse that when the placing is not an upgrade (docs/FIXES.md 2).
    pub fn covers_object(&self, a: i32, b: i32, size: i32) -> bool {
        (0..size.max(0)).any(|r| {
            (0..size.max(0)).any(|c| {
                let (ta, tb) = (a + r, b + c);
                if !(0..mn()).contains(&ta) || !(0..mn()).contains(&tb) {
                    return false;
                }
                let i = (ta * mn() + tb) as usize;
                (self.ty[i] == T_BUILDING || self.flags[i] & flag::FOOTPRINT != 0) && self.object_at(i).is_some()
            })
        })
    }

    /// Whether the object table has no free record left (255 objects: indices 0..254, 0xff is "none").
    pub fn objects_full(&self) -> bool {
        self.objects.len() >= 0xff && !self.objects.iter().any(|o| o.kind == -1)
    }

    /// Puts down an object: flattens its corners to the anchor's height, turns its tiles into building tiles (a putting green
    /// keeps green tiles, a driving range rough, a marina water) and records it. Returns the object's index.
    pub fn place(&mut self, rng: &mut ExeRng, a: i32, b: i32, kind: i32, fl: i32, theme: u8) -> usize {
        self.place_sized(rng, a, b, kind, fl, theme, (fl == -2) as i32)
    }

    /// Places an object `extra` tiles larger than its kind's edge (an upgraded building is one larger).
    #[allow(clippy::too_many_arguments)]
    pub fn place_sized(&mut self, rng: &mut ExeRng, a: i32, b: i32, kind: i32, fl: i32, theme: u8, extra: i32) -> usize {
        let size = crate::data::buildings()[kind as usize].1 + extra;
        let anchor_h = self.h(a * hp() + b);
        for c in 0..size {
            for k in 0..size {
                if k < size - 1 || c != 0 {
                    self.set_h((c + a) * hp() + b + k, anchor_h);
                }
                let i = (b + k) + (c + a) * mn();
                let mut t = if kind != K_HOME_SITE { T_BUILDING } else { T_HOME_SITE };
                let edge = c != 0 || k != 0;
                if kind == K_PUTTING_GREEN && edge {
                    t = T_GREEN;
                } else if kind == K_DRIVING_RANGE && edge {
                    t = if c == size - 1 { T_DEEP_ROUGH } else { T_ROUGH };
                } else if kind == K_MARINA && (theme == 0 || theme == 2) && edge {
                    t = T_WATER;
                }
                if (0..nn() as i32).contains(&i) {
                    self.ty[i as usize] = t;
                    self.layer[i as usize] = crate::data::land_type(T_BUILDING).layer;
                    let f = self.flags[i as usize] & 0xecff;
                    self.flags[i as usize] = if fl > 0 { f | fl as u16 } else { f };
                    self.var[i as usize] = 0xff;
                }
            }
        }
        if kind == K_DRIVING_RANGE {
            let span = size - 2;
            for mark in [T_GREEN, T_GREEN, T_GREEN, 7] {
                let r1 = rng.below(span);
                let r2 = rng.below(span);
                let i = b + r1 + (r2 + a) * mn() + mn() + 1;
                if (0..nn() as i32).contains(&i) {
                    self.ty[i as usize] = mark;
                }
            }
        } else if kind == K_CLUBHOUSE {
            self.staff_start = (a + 1, b + 1);
        }
        if fl < 0 {
            return 0;
        }
        self.flags_or(a * mn() + b, kind as u16 + 1);
        // The exe reuses the first free object record.
        let n = match self.objects.iter().position(|o| o.kind == -1) {
            Some(i) => {
                self.objects[i] = Object { kind, a, b, dir: 0, flags: 0, sub: 0, val: 0 };
                i
            }
            None => {
                self.objects.push(Object { kind, a, b, dir: 0, flags: 0, sub: 0, val: 0 });
                self.objects.len() - 1
            }
        };
        // The exe marks the lot at the kind's edge plus its level (0x40e360: record edge + level table 0x5a8c38), so an
        // upgrade's outer ring is marked too; the Snack Bar's level stays 0. Marking only the base edge left that ring with
        // no object (0xff), which drew an upgraded putting green's outer ring as tricky green (#249).
        let size = crate::data::buildings()[kind as usize].1 + if kind_has_levels(kind) { extra.clamp(0, 1) } else { 0 };
        self.mark_footprint(n, a, b, size);
        n
    }

    /// Water depth: every water tile starts deep (2); next to land it is shallow (0); next to shallow water it is middling (1).
    fn water_depth(&mut self) {
        for i in 0..nn() {
            if crate::data::land_type(self.ty[i]).class == 17 {
                self.var[i] = 2;
            }
        }
        loop {
            let mut changed = false;
            for a in 0..mn() {
                for b in 0..mn() {
                    let i = idx(a, b);
                    if crate::data::land_type(self.ty[i]).class != 17 {
                        continue;
                    }
                    let mut v = self.var[i];
                    for k in 0..8 {
                        let (na, nb) = (a + DX[k], b + DY[k]);
                        if self.blocked(na, nb) {
                            continue;
                        }
                        let j = idx(na, nb);
                        if crate::data::land_type(self.ty[j]).class != 17 {
                            v = 0;
                        }
                        if self.var[j] == 0 && v != 0 {
                            v = 1;
                        }
                    }
                    if v != self.var[i] {
                        self.var[i] = v;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// Takes away what was put down on land that the owned area then cut off (`cut`): the exe draws the landmarks, obstacles and
    /// their paths anywhere on the map and marks the land it does not own only at the end (0x4720e8), so an island property
    /// could start with a landmark and its garden standing out in the sea, and every property with obstacles past its edge
    /// (issue #144). A coastal property's sea edge is made out of bounds before the patches (ponds, wetlands), whose walks
    /// can turn it back into land past the map's edge. With "Fix original bugs" an object reaching a cut tile is removed and
    /// the cut tiles are out of bounds (sea round an island) again, with no paths or marks; the draws are the same, so the
    /// rest of the map is the exe's.
    fn clear_cut(&mut self, cut: &[bool]) {
        for i in 0..self.objects.len() {
            let o = self.objects[i];
            if o.kind < 0 || o.kind == K_CLUBHOUSE {
                continue;
            }
            let s = self.footprint_size(&o).max(1);
            let off = (0..s)
                .any(|r| (0..s).any(|c| !(0..mn()).contains(&(o.a + r)) || !(0..mn()).contains(&(o.b + c)) || cut[idx(o.a + r, o.b + c)]));
            if off {
                self.remove_object(i);
                // its corners, flattened to its anchor's height, go back to the ground round it (the commonest height on
                // the ring just outside), so no step is left under the sea
                let ring = |a: i32, b: i32| (0..=mn()).contains(&a) && (0..=mn()).contains(&b);
                let mut count = [0u32; 256];
                for r in -1..=s + 1 {
                    for c in -1..=s + 1 {
                        let edge = r == -1 || c == -1 || r == s + 1 || c == s + 1;
                        if edge && ring(o.a + r, o.b + c) {
                            count[self.h((o.a + r) * hp() + o.b + c) as usize] += 1;
                        }
                    }
                }
                if let Some(level) = (0..256).filter(|&v| count[v] > 0).max_by_key(|&v| (count[v], std::cmp::Reverse(v))) {
                    for r in 0..=s {
                        for c in 0..=s {
                            if ring(o.a + r, o.b + c) {
                                self.set_h((o.a + r) * hp() + o.b + c, level as u8);
                            }
                        }
                    }
                }
            }
        }
        let island = self.slot.record().coast == 2;
        for i in (0..cut.len()).filter(|&i| cut[i]) {
            // back to the cut tile's own type (the removal leaves rough), without paths, spots, borders, obstacles or an
            // object's mark
            let t = if island { T_WATER } else { T_OUT };
            if self.ty[i] != t {
                self.ty[i] = t;
                self.layer[i] = crate::data::land_type(t).layer;
            }
            self.flags[i] &=
                !(0x1f | flag::PATH | flag::JOINED | flag::SPOT | flag::PATH_ALT | flag::FOOTPRINT | flag::CREEK | flag::OBSTACLE);
        }
    }

    /// Marks a tile as outside the owned land: out of bounds, or water around an island.
    fn unown(&mut self, a: i32, b: i32) {
        let i = idx(a, b);
        if self.slot.record().coast != 2 {
            self.ty[i] = T_OUT;
        } else {
            self.ty[i] = T_WATER;
            self.flags[i] &= 0xfcdf;
        }
    }
}

/// The width of the unowned border round a property's owned square: a square of side 2r where 4r^2 tiles are about
/// acres x 10. (The exe keeps the acres in a byte; a larger map's deal can be bigger.)
fn owned_margin(slot: &Slot, size: i32) -> i32 {
    let acres = if crate::mapsize::original() { slot.acres & 0xff } else { slot.acres };
    let mut r = size / 2;
    let mut m = 0;
    loop {
        m += 1;
        r -= 1;
        if acres * 10 >= r * r * 4 {
            break;
        }
    }
    m
}

/// A step that visits all of 0..n once, each stop far from the last few: the number nearest n's golden section that shares no
/// factor with it.
fn spread_stride(n: i32) -> i32 {
    let gcd = |mut a: i32, mut b: i32| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    (n * 618 / 1000..n).find(|&s| gcd(s, n) == 1).unwrap_or(1)
}

/// Upper bound on retries in the generator's "draw until it fits" loops; the exe loops without a bound.
const TRIES: i32 = 100_000;

/// Builds the land for an offer slot, as the exe does when a property is bought.
pub fn generate(slot_index: usize, slot: Slot, difficulty: i32, sandbox: bool, rng: &mut ExeRng, noise: &Noise) -> Land {
    let rec = *slot.record();
    let theme = rec.theme;
    let prop = slot.property as i32;
    let desert = theme == 1;
    let si = slot_index as i32;

    // Height scale: bigger means flatter.
    let mut hill = [48, 32, 16][rec.relief.min(2) as usize];
    match si / 4 {
        0 => hill += hill / 2,
        1 => hill += hill / 4,
        3 => hill -= hill / 4,
        _ => {}
    }
    if sandbox {
        hill += 16;
    }
    // Ground: rough; the dearer slots start from deep rough or brush (rocks in the desert).
    let mut base = T_ROUGH;
    if !sandbox {
        if si > 7 {
            base = if desert { T_ROCKS } else { T_DEEP_ROUGH };
        }
        if si > 11 {
            base = if desert { T_ROCKS } else { T_BRUSH };
        }
    }
    let mut land = Land {
        n: mn(),
        slot_index,
        slot,
        difficulty,
        ty: vec![base; nn()],
        flags: vec![0; nn()],
        layer: vec![crate::data::land_type(base).layer; nn()],
        var: vec![0; nn()],
        height: vec![0; hn()],
        original: Vec::new(),
        objects: Vec::new(),
        clubhouse: (-1, -1),
        staff_start: (-1, -1),
        view: (-1, -1),
        margin: 0,
        hill,
        undo: vec![UNDO_NONE; nn()],
        refund: vec![0; nn()],
        growth: vec![0; nn()],
    };

    // A property a pack added may bring a mix of its own (data.rs `Ground`); what it leaves out stays the theme's.
    let own_ground = crate::data::world_at(prop as usize).map(|w| &w.ground);

    // Streaks of trees (and rocks, brush or deep rough, by theme), each a random walk. Up to 1250 tiles in all. A larger map
    // runs the exe's pass once per original map's worth of area (rounds = n^2 / 2500, rounded), so the woods keep their density
    // and their streak lengths.
    let size = mn();
    for _round in 0..crate::mapsize::scale_area(1).max(1) {
        let mut limit = 5000;
        let mut total = 0;
        let mut n = 0;
        loop {
            let mut a = rng.below(size);
            let mut b = rng.below(size);
            let odd = n & 1 == 1;
            let t: u8 = match theme {
                0 => {
                    if prop == 9 || b >= size / 2 {
                        T_PINE
                    } else {
                        T_TREE
                    }
                }
                1 => {
                    if odd {
                        T_ROCKS
                    } else {
                        T_PINE
                    }
                }
                2 => {
                    if !odd {
                        T_PINE
                    } else if n & 2 != 0 {
                        T_TREE
                    } else {
                        T_ROCKS
                    }
                }
                _ => {
                    if odd {
                        T_BRUSH
                    } else {
                        T_DEEP_ROUGH
                    }
                }
            };
            let t = match own_ground {
                Some(g) if !g.streaks.is_empty() => g.streaks[n as usize % g.streaks.len()],
                _ => t,
            };
            let mut len = 0;
            loop {
                if a < 0 || b < 0 || a >= size || b >= size || len >= limit / 128 {
                    break;
                }
                let i = idx(a, b);
                len += 1;
                land.ty[i] = t;
                if len == 48 {
                    land.flags[i] |= flag::STREAK_48;
                }
                land.layer[i] = crate::data::land_type(t).layer;
                if rng.below(64) == 0 {
                    land.flags[i] |= flag::SPOT;
                } else {
                    land.flags[i] &= !flag::SPOT;
                }
                a += rng.below(3) - 1;
                b += rng.below(3) - 1;
                if a < 0 {
                    break;
                }
            }
            total += len;
            if total > 1250 {
                break;
            }
            limit += 2500;
            n += 1;
            if limit >= 45000 {
                break;
            }
        }
    }

    // A creek from the far edge (b = 49) that runs downhill, with banks of waste bunker or rocks (ravine in the desert). A larger
    // map gets one creek per original map's edge (n / 50 of them), each starting in its own share of the far edge at
    // share * k + share / 3 + random(16 * share / 50).
    let creeks = (size / crate::mapsize::ORIGINAL).max(1);
    for k in 0..if rec.coast != 2 { creeks } else { 0 } {
        let share = size / creeks;
        let creek_t = own_ground.and_then(|g| g.creek).unwrap_or(if desert { T_BRUSH } else { T_WATER });
        let mut a = share * k + share / 3 + rng.below(16 * share / crate::mapsize::ORIGINAL);
        let mut b = size - 1;
        let mut prev_dir: i32 = 0;
        let mut dir: i32 = 0;
        while (0..mn()).contains(&a) {
            let i = a * mn() + b;
            land.set_ty(i, creek_t);
            land.flags[i as usize] = land.flags[i as usize] & 0xfeff | flag::CREEK;
            if rng.below(64) == 0 {
                land.flags_or(i, flag::SPOT);
            }
            let mut nb = b + 1;
            let mut best = 999;
            let side = a + if rng.below(2) != 0 { 1 } else { -1 };
            let bank = side * mn() + b + 1;
            let mut na = side;
            if land.ty_at(bank) != T_WATER && land.noise_height(noise, side, b + 1) == 3 {
                let v = match own_ground {
                    Some(g) if !g.banks.is_empty() => g.banks[(side + b + 1) as usize % g.banks.len()],
                    _ if desert => T_RAVINE,
                    _ => (!((side + b + 1) * 2) & 4 | 8) as u8,
                };
                land.set_ty(bank, v);
            }
            let mut d: i32 = -2;
            while d < 3 {
                let k = (d & 7) as usize;
                let ca = DX[k] + a;
                let cb = DY[k] + b;
                let hgt = noise.field(ca * 0x80, cb * 0x80);
                if hgt < best {
                    dir = d;
                    na = ca;
                    best = hgt;
                    nb = cb;
                }
                d += 2;
            }
            if dir == -prev_dir {
                nb = b - 1;
                na = a;
            }
            prev_dir = dir;
            if land.ty_at(na * mn() + nb) == T_WATER || nb < 0 {
                break;
            }
            a = na;
            b = nb;
        }
    }

    // The sea along the b = 0 side of a coastal property, 2..12 tiles wide; the first tile of each row is out of bounds.
    // A larger map's sea is wider in proportion (5, 2 and 12 scaled by n / 50).
    if rec.coast == 1 {
        let (w0, w_min, w_max) = (crate::mapsize::scale(5), crate::mapsize::scale(2), crate::mapsize::scale(12));
        let mut w = w0;
        for a in 0..mn() {
            for b in 0..w {
                let i = idx(a, b);
                if land.ty[i] != T_WATER {
                    let t = if theme == 4 { T_ROCKS } else { T_WATER };
                    land.ty[i] = t;
                    land.layer[i] = crate::data::land_type(t).layer;
                    land.flags[i] &= !flag::SPOT;
                    if b == w - 1 && rng.below(16) == 0 {
                        land.flags[i] |= flag::SPOT;
                    }
                }
                if b == 0 {
                    land.ty[idx(a, 0)] = T_OUT;
                }
            }
            w += rng.below(5) - 2;
            if w < w_min {
                w = w_min;
            } else if w > w_max {
                w -= 1;
            }
        }
    }

    for f in land.flags.iter_mut() {
        *f &= !flag::CREEK;
    }
    for a in 0..hp() {
        for b in 0..hp() {
            let v = land.noise_height(noise, a, b);
            land.height[(a * hp() + b) as usize] = v;
        }
    }

    // 24 patches on a 4 x 6 grid: ponds in the low ground, rocks (or sand, by theme) on the hills; the first is a wetland, and
    // on the harder difficulties more of them are.
    // A larger map has (4 x n / 50) x (6 x n / 50) of them on the same pitch of n / 4 per column (the original's 4 x 6, at
    // 12.5 tiles apart); as in the exe, the last rows start past the far edge and spill into the next column's first tiles.
    // (A property a pack added rounds 4 x n / 50 to the nearest, so that it has room for all it is sure of below.)
    let world = crate::data::world_at(prop as usize);
    let cols = match world {
        Some(_) => (size * 4 + crate::mapsize::ORIGINAL / 2) / crate::mapsize::ORIGINAL,
        None => crate::mapsize::scale(4).max(4),
    };
    let sure = world.map_or((0, 0), |w| (w.ponds, w.wetlands));
    let (mut ponds, mut wetlands) = sure;
    let margin = owned_margin(&slot, size) + 2;
    let patches = cols * cols * 3 / 2;
    // On a larger map such a property's patches are dealt all over the grid, not row by row, and it asks for its ponds and
    // wetlands afresh with every 24 patches, an original map's worth: so they grow with the land and lie all over it.
    let larger = world.is_some() && !crate::mapsize::original();
    let stride = if larger { spread_stride(patches) } else { 1 };
    for k in 0..patches {
        let n = k * stride % patches;
        if larger && k % 24 == 0 {
            (ponds, wetlands) = sure;
        }
        let mut a = rng.below(4) + 4 + (n % cols) * size / cols;
        let mut b = rng.below(4) + 4 + (n / cols * size) / cols;
        let high = land.h(b + a * hp()) > 3;
        let mut t: u8 = match theme {
            0 => {
                if high {
                    T_ROCKS
                } else {
                    T_WATER
                }
            }
            1 => {
                if high {
                    T_ROCKS
                } else {
                    T_PALM
                }
            }
            2 => {
                if high {
                    T_PALM
                } else {
                    T_WATER
                }
            }
            _ => {
                if high {
                    T_PALM
                } else {
                    T_ROCKS
                }
            }
        };
        if let Some(own) = own_ground.and_then(|g| if high { g.high } else { g.low }) {
            t = own;
        }
        if (difficulty > 1 && rng.below(8 / (difficulty - 1)) == 0) || n == 0 {
            t = T_WETLANDS;
        }
        if prop == 2 && (t == T_WASTE || t == T_WETLANDS) {
            t = T_ROCKS;
        }
        // a property a pack added is sure of its ponds: the first patches well inside the land the club owns
        let inside = (margin..size - margin).contains(&a) && (margin..size - margin).contains(&b);
        // (one patch of the 24 is the wetlands' turn, or many ponds could leave them no room)
        let turn = larger && k % 24 == 12 && wetlands > 0;
        if ponds > 0 && n > 0 && inside && !turn && land.h(b + a * hp()) <= 6 {
            ponds -= 1;
            t = T_WATER;
        } else if wetlands > 0 && n > 0 && inside && (turn || t != T_WATER) {
            wetlands -= 1;
            t = T_WETLANDS;
        }
        let mut count = 0;
        loop {
            let i = b + a * mn();
            let protected = (0..nn() as i32).contains(&i) && land.flags[i as usize] & flag::CREEK != 0;
            if !protected {
                if (0..nn() as i32).contains(&i) {
                    land.ty[i as usize] = t;
                }
                if rng.below(8) == 0 && t == T_WETLANDS {
                    land.flags_or(i, flag::SPOT);
                }
                if (0..nn() as i32).contains(&i) {
                    land.layer[i as usize] = crate::data::land_type(land.ty[i as usize]).layer;
                }
                if t == T_WATER {
                    land.set_h(b + a * hp(), 3);
                }
            }
            if rng.below(2) == 0 {
                b += if rng.below(2) != 0 { 1 } else { -1 };
            } else {
                a += if rng.below(2) != 0 { 1 } else { -1 };
            }
            if !((0..size).contains(&a) && (0..size).contains(&b)) {
                break;
            }
            count += 1;
            if count >= 5 && rng.below(16) == 0 {
                break;
            }
        }
    }

    // Sixteen spots that the next step clears again (the draws still happen), then elm trees become plain trees.
    for _ in 0..16 {
        let r1 = rng.below(size - 8);
        let r2 = rng.below(size - 8);
        land.flags_or(r1 + r2 * size + 4 * size + 4, flag::SPOT);
    }
    for i in 0..nn() {
        land.flags[i] &= !flag::SPOT;
        if land.ty[i] == T_ELM {
            land.ty[i] = T_TREE;
        }
    }

    // Wildlife spots: (4 - difficulty) x 9, not on buildings, rough, wetlands, ravine/brush, or water near the b = 0 edge.
    let skip = if desert { T_BRUSH } else { T_RAVINE };
    let mut placed = 0;
    let mut tries = 0;
    while placed < crate::mapsize::scale_area((4 - difficulty) * 9) && tries < TRIES {
        tries += 1;
        let a = rng.below(size - 4) + 2;
        let b = rng.below(size - 4) + 2;
        if land.blocked(a, b) {
            continue;
        }
        let i = idx(a, b);
        let t = land.ty[i];
        if t != T_HOME_SITE && t != T_BUILDING && t != T_ROUGH && t != T_WETLANDS && t != skip && (t != T_WATER || b > 6) {
            land.flags[i] |= flag::SPOT;
            placed += 1;
        }
    }

    // Around water and wetlands, a tile edge whose two corners are both above sea level is pulled down (from 4) or nudged.
    const RA: [i32; 5] = [0, 1, 1, 0, 0];
    const RB: [i32; 5] = [-1, -1, 0, 0, -1];
    for a in 0..hp() {
        for b in 0..hp() {
            let t = land.ty_at(a * mn() + b);
            if t != T_WATER && t != T_WETLANDS {
                continue;
            }
            for k in 0..4 {
                let va = RA[k] + a;
                let vb = RB[k] + b;
                if !((0..mn()).contains(&va) && (0..mn()).contains(&vb)) {
                    continue;
                }
                let nbr = land.ty_at(b + DY[2 * k] + (DX[2 * k] + a) * mn());
                if nbr == T_WATER {
                    continue;
                }
                let vi = va * hp() + vb;
                let v = land.h(vi);
                let w = land.h((RA[k + 1] + a) * hp() + RB[k + 1] + b);
                if v > 3 && v == w {
                    if v == 4 {
                        land.set_h(vi, 3);
                    } else {
                        let up = rng.below(2) != 0;
                        land.set_h(vi, if up { v + 1 } else { v - 1 });
                    }
                }
            }
        }
    }

    // The clubhouse: a random spot in the middle of the map on plain ground where its 4 x 4 footprint fits (anchor 15..31 on the
    // original's map; a larger map moves that window to its middle).
    let csize = crate::data::buildings()[K_CLUBHOUSE as usize].1;
    let mid = (size - crate::mapsize::ORIGINAL) / 2;
    let (mut ca, mut cb, mut ra, mut rb);
    let mut tries = 0;
    loop {
        loop {
            ra = rng.below(17);
            ca = ra + 15 + mid;
            rb = rng.below(17);
            cb = rb + 15 + mid;
            tries += 1;
            if land.ty[idx(ca, cb)] == base || tries > TRIES {
                break;
            }
        }
        if land.fits(ca, cb, csize, K_CLUBHOUSE, theme).is_some() || tries > TRIES {
            break;
        }
    }
    let club = land.place(rng, ca, cb, K_CLUBHOUSE, 0x60, theme);
    land.objects[club].flags |= 0x40;
    land.view = (ca + 6, cb - 4);
    land.clubhouse = (ca, cb);
    let ci = idx(ca, cb);
    land.flags[ci] &= !flag::PATH;

    // The property's own feature.
    let free_building = match prop {
        2 => Some(0xd),
        4 => Some(9),
        9 => Some(6),
        11 => Some(0xe),
        14 => Some(8),
        _ => crate::data::world_at(prop as usize).and_then(|w| w.building),
    };
    match prop {
        0 | 10 => {
            let mut count = 0;
            let mut tries = 0;
            while count < crate::mapsize::scale_area(16) && tries < TRIES {
                tries += 1;
                let a = rng.below(size - 4) + 2;
                let b = rng.below(size - 4) + 2;
                if land.blocked(a, b) {
                    continue;
                }
                let i = idx(a, b);
                let t = land.ty[i];
                if t != T_HOME_SITE && t != T_BUILDING && t != T_WATER && land.flags[i] & flag::FOOTPRINT == 0 {
                    land.flags[i] |= flag::SPOT;
                    if prop == 0 {
                        land.ty[i] = T_BRUSH;
                    } else {
                        land.ty[i] = T_ROUGH;
                    }
                    count += 1;
                }
            }
        }
        1 => {
            for _ in 0..crate::mapsize::scale_area((8 - difficulty).max(0)) {
                let mut i;
                let mut tries = 0;
                loop {
                    let r1 = rng.below(crate::mapsize::scale(30));
                    let r2 = rng.below(crate::mapsize::scale(30));
                    i = r2 + (r1 + crate::mapsize::scale(10)) * size;
                    tries += 1;
                    if land.ty[i as usize] == T_WATER || tries > TRIES {
                        break;
                    }
                }
                land.flags[i as usize] |= flag::SPOT;
            }
        }
        5 | 6 | 8 | 12 | 13 | 15 => {
            let mut tries = 0;
            loop {
                let r1 = rng.below(size - 10);
                let r2 = rng.below(size - 10);
                tries += 1;
                if land.fits(r1 + 3, r2 + 3, 5, K_CLUBHOUSE, theme).is_some() || tries > TRIES {
                    break;
                }
            }
            for n in 0..crate::mapsize::scale_area((8 - difficulty).max(0)) {
                rng.below(7);
                rng.below(7);
                let r1 = rng.below(size - 10);
                let a = r1 + 5;
                let r2 = rng.below(size - 10);
                let b = r2 + 5;
                if land.fits(r1 + 4, r2 + 4, 3, 7, theme).is_none() || land.ty[idx(a, b)] == T_WATER {
                    continue;
                }
                landmark(&mut land, rng, prop, n, a, b, theme);
            }
        }
        7 => {
            for n in 0..2 {
                let r = rng.below(10);
                let a = if n == 0 { size / 2 - r } else { size / 2 + r };
                let mut b = 0;
                while (land.ty[idx(a, b)] == T_WATER || land.ty[idx(a, b)] == T_OUT) && b < size - 2 {
                    b += 1;
                }
                let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
                land.objects[o].sub = if rng.below(2) != 0 { 7 } else { 13 };
                let hi = (b + a * hp()) as usize;
                land.height[hi] = land.height[hi].wrapping_add(2);
            }
        }
        16.. => {
            if let Some(w) = crate::data::world_at(prop as usize) {
                world_bonus(&mut land, rng, w, difficulty, &slot, theme);
            }
        }
        _ => {}
    }
    if let Some(kind) = free_building {
        // Beside the clubhouse, with a short path to it.
        // (the exe writes these from the anchor less 15: ra + 14, rb + 19 and so on)
        // The exe asks whether the tile past that side is off the land, but it marks the land it does not own only at the
        // end (0x4720e8, after the clubhouse at 0x471618), so on a small property the building could stand past the owned
        // edge, over the cliff (#125). With "Fix original bugs" the side is the one whose 4 x 4 lot is all on the land
        // that will be owned (the same draws, so the rest of the map is the exe's).
        let past = if crate::fixes::on() && rec.coast != 2 {
            let m = owned_margin(&slot, size);
            let lo = if rec.coast == 0 { m } else { 0 };
            let owned = |a: i32, b: i32| (m..size - m).contains(&a) && (lo..size - m).contains(&b);
            let fits = |b0: i32| (0..4).all(|r| (0..4).all(|c| owned(ca - 1 + r, b0 + c)));
            !fits(cb + 4) && fits(cb - 5)
        } else {
            land.blocked(ca, cb + 5)
        };
        if !past {
            land.place(rng, ca - 1, cb + 4, kind, 0, theme);
            for k in 2..=4 {
                land.flags_or(ci as i32 + k, flag::PATH);
            }
        } else {
            land.place(rng, ca - 1, cb - 5, kind, 0, theme);
            for k in 1..=3 {
                land.flags_or(ci as i32 - k, flag::PATH);
            }
        }
        if prop == 4 || prop == 3 {
            let (mut a, mut b);
            let mut tries = 0;
            loop {
                a = rng.below(size - 10) + 5;
                b = rng.below(size - 10) + 5;
                tries += 1;
                if land.fits(a, b, 2, 4, theme).is_some() || tries > TRIES {
                    break;
                }
            }
            let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
            land.objects[o].sub = 0xe;
        }
    }

    // Obstacles, one per difficulty step (per original map's worth of area on a larger map), on plain ground; ringed with brush
    // in the desert.
    for _ in 0..crate::mapsize::scale_area(difficulty.max(0)) {
        let (mut a, mut b, mut i);
        let mut tries = 0;
        loop {
            a = rng.below(size - 11) + 5;
            b = rng.below(size - 11) + 5;
            i = idx(a, b);
            tries += 1;
            if land.ty[i] == base || tries > TRIES {
                break;
            }
        }
        let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
        land.objects[o].sub = match theme {
            0 => 0x10,
            1 => 0x12,
            _ => 0x11,
        };
        let dir = rng.below(4) as u8;
        land.flags[i] |= flag::OBSTACLE;
        land.objects[o].dir = dir;
        if desert {
            for k in 0..8 {
                let i = b + DY[k] + (DX[k] + a) * mn();
                if (0..nn() as i32).contains(&i) {
                    land.ty[i as usize] = T_BRUSH;
                }
            }
        }
    }

    // The owned land: a square of side 2r where 4r^2 tiles are about acres x 10; the rest is out of bounds. (The exe keeps the
    // acres in a byte; a larger map's deal can be bigger.)
    let m = owned_margin(&slot, size);
    land.margin = m;
    land.original = land.ty.clone();
    let mut cut = vec![false; nn()];
    let mut unown = |land: &mut Land, a: i32, b: i32| {
        land.unown(a, b);
        cut[idx(a, b)] = true;
    };
    if rec.coast != 2 {
        for i in 0..m {
            for j in 0..mn() {
                unown(&mut land, i, j);
                if rec.coast == 0 {
                    unown(&mut land, j, i);
                }
                unown(&mut land, j, size - 1 - i);
                unown(&mut land, size - 1 - i, j);
            }
        }
    } else {
        for row in 0..mn() {
            let s = rng.below(3);
            // (8 and 11 shape the island's cut corners; they scale with the map)
            let w = clamp_exe((row - size / 2).abs(), crate::mapsize::scale(8), size) + (m - 1) - crate::mapsize::scale(11) + s;
            for j in 0..w.max(0) {
                if j >= mn() {
                    break;
                }
                unown(&mut land, j, row);
                unown(&mut land, row, j);
                unown(&mut land, row, size - 1 - j);
                unown(&mut land, size - 1 - j, row);
            }
        }
    }
    if crate::fixes::on() {
        if rec.coast == 1 {
            // the sea's first tile in each row was made out of bounds before the patches, whose walks can turn it back into a
            // wetland or a pond past the map's edge
            for a in 0..mn() {
                cut[idx(a, 0)] = true;
                land.original[idx(a, 0)] = T_OUT;
            }
        }
        land.clear_cut(&cut);
    }
    land.water_depth();
    land
}

/// The bonus of a property a pack added, each part after one of the original's.
fn world_bonus(land: &mut Land, rng: &mut ExeRng, w: &crate::data::World, difficulty: i32, slot: &Slot, theme: u8) {
    let size = mn();
    let m = owned_margin(slot, size).max(2) + 1;
    let (ca, cb) = land.clubhouse;
    let near = crate::mapsize::scale(9);
    // where a landmark can stand within sight of the clubhouse, on the land the club owns
    let by_the_clubhouse = |land: &Land, rng: &mut ExeRng| {
        (0..TRIES).find_map(|n| {
            let far = near + n / 64;
            let a = (ca + rng.below(2 * far + 1) - far).clamp(m, size - 1 - m);
            let b = (cb + rng.below(2 * far + 1) - far).clamp(m, size - 1 - m);
            (land.fits(a - 1, b - 1, 3, K_CLUBHOUSE, theme).is_some() && land.ty[idx(a, b)] != T_WATER).then_some((a, b))
        })
    };
    for &kind in &w.landmarks {
        if let Some((a, b)) = by_the_clubhouse(land, rng) {
            let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
            land.objects[o].sub = kind as _;
        }
    }
    // (8 - difficulty) landmarks anywhere on the map, every other one ringed with a path and benches, as Jamaica's and the
    // Northeast's. The first is on the club's own land, which on a small property the original's can all miss.
    if !w.scattered.is_empty() {
        for n in 0..crate::mapsize::scale_area((8 - difficulty).max(0)) {
            let at = if n == 0 {
                by_the_clubhouse(land, rng)
            } else {
                let a = rng.below(size - 10) + 5;
                let b = rng.below(size - 10) + 5;
                (land.fits(a - 1, b - 1, 3, K_CLUBHOUSE, theme).is_some() && land.ty[idx(a, b)] != T_WATER).then_some((a, b))
            };
            let Some((a, b)) = at else { continue };
            let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
            land.objects[o].sub = w.scattered[n as usize % w.scattered.len()] as _;
            land.objects[o].dir = rng.below(4) as u8;
            if n & 1 == 0 {
                for k in 0..8 {
                    let i = idx(a + DX[k], b + DY[k]);
                    if land.ty[i] != T_BUILDING && land.ty[i] != T_WATER {
                        land.ty[i] = T_DEEP_ROUGH;
                        land.flags[i] |= ((k as u16 & 1) << 9) | flag::PATH;
                    }
                }
            }
        }
    }
    // Two by the sea, either side of the middle, each on ground raised two steps (as Nova Scotia's lighthouses).
    if !w.shore.is_empty() {
        for n in 0..2 {
            let r = rng.below(10);
            let a = if n == 0 { size / 2 - r } else { size / 2 + r.max(1) };
            let sea = |land: &Land, b: i32| matches!(land.ty[idx(a, b)], T_WATER | T_OUT);
            let Some(b) = (0..size - m).find(|&b| !sea(land, b) && land.fits(a, b, 1, K_LANDMARK, theme).is_some()) else { continue };
            let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
            land.objects[o].sub = w.shore[n as usize % w.shore.len()] as _;
            let hi = (b + a * hp()) as usize;
            land.height[hi] = land.height[hi].wrapping_add(2);
        }
    }
    // Spots of its own scenery on rough, as Ireland's pots of gold.
    let mut count = 0;
    let mut tries = 0;
    while count < crate::mapsize::scale_area(w.spots as i32) && tries < TRIES {
        tries += 1;
        let a = rng.below(size - 4) + 2;
        let b = rng.below(size - 4) + 2;
        let i = idx(a, b);
        let t = land.ty[i];
        if !land.blocked(a, b) && ![T_HOME_SITE, T_BUILDING, T_WATER].contains(&t) && land.flags[i] & flag::FOOTPRINT == 0 {
            land.flags[i] |= flag::SPOT;
            land.ty[i] = T_ROUGH;
            count += 1;
        }
    }
}

/// A property landmark, placed (8 - difficulty) times for Hawaii, Oahu, Northeast, Wales, Spain and Jamaica.
fn landmark(land: &mut Land, rng: &mut ExeRng, prop: i32, n: i32, a: i32, b: i32, theme: u8) {
    if prop == 5 {
        // Waterfall: a small pool stepped into the hillside.
        let i = idx(a, b);
        land.ty[i] = T_WATER;
        land.set_h(b + a * hp() + hp() - 1, 6);
        rng.below(4);
        for k in 0..8 {
            let ka = DX[k] + a;
            let kb = DY[k] + b;
            let ti = ka * mn() + kb;
            let corner = kb + ka * hp();
            match k {
                0 | 6 => {
                    land.ty[ti as usize] = T_WATER;
                    land.set_h(corner + hp() - 1, 6);
                }
                1 | 7 => {
                    land.ty[ti as usize] = T_DEEP_ROUGH;
                    land.set_h(corner + hp() - 1, 6);
                }
                2 => {
                    land.ty[ti as usize] = T_WATER;
                    land.set_h(corner + hp() - 1, 3);
                }
                _ => {
                    if rng.below(2) != 0 {
                        land.ty[ti as usize] = T_WATER;
                    }
                    land.set_h(corner - 1, 3);
                }
            }
        }
        return;
    }
    if prop == 15 || prop == 12 || prop == 8 {
        let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
        land.objects[o].sub = 0xb;
        if prop == 8 {
            land.objects[o].sub = if rng.below(2) != 0 { 6 } else { 2 };
        } else if prop == 12 {
            land.objects[o].sub = 3;
        }
        land.objects[o].dir = rng.below(4) as u8;
        for k in 0..8 {
            let i = DY[k] + (DX[k] + a) * mn() + b;
            let t = land.ty_at(i);
            if t == T_BUILDING || t == T_WATER {
                continue;
            }
            if n & 1 == 0 {
                land.ty[i as usize] = T_DEEP_ROUGH;
                land.flags[i as usize] |= ((k as u16 & 1) << 9) | flag::PATH;
            } else {
                land.ty[i as usize] = if prop == 12 { T_ROCKS } else { T_ROUGH };
                if prop == 15 {
                    land.ty[i as usize] = T_WATER;
                } else if k == 0 {
                    let v = b + a * hp();
                    for d in [0, hp(), -1, hp() - 1] {
                        let hv = land.h(v + d);
                        land.set_h(v + d, hv.wrapping_add(2));
                    }
                }
            }
        }
    }
    if prop == 13 {
        let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
        land.objects[o].sub = 1;
        land.objects[o].dir = rng.below(4) as u8;
        for k in 0..8 {
            let t = land.ty_at(b + DY[k] + (DX[k] + a) * mn());
            if t != 0xff && crate::data::land_type(t).class == 13 {
                land.objects[o].sub = 10;
            }
            if t == T_WATER {
                land.objects[o].sub = 9;
                break;
            }
        }
        for k in 0..8 {
            let s = land.objects[o].sub;
            let i = DY[k] + (DX[k] + a) * mn() + b;
            if !(0..nn() as i32).contains(&i) {
                continue;
            }
            let iu = i as usize;
            if s == 1 {
                land.flags[iu] |= flag::SPOT;
                land.ty[iu] = T_BRUSH;
            }
            if s == 3 && land.ty[iu] == T_ROUGH {
                land.ty[iu] = T_RAVINE;
            }
            if s == 9 && land.ty[iu] == T_ROUGH && rng.below(3) == 0 {
                land.flags[iu] |= flag::SPOT;
            }
        }
    } else if prop == 6 {
        let o = land.place(rng, a, b, K_LANDMARK, 0, theme);
        land.objects[o].sub = if n & 1 == 0 { 8 } else { 12 };
        land.objects[o].dir = rng.below(4) as u8;
        for k in 0..8 {
            let i = DY[k] + (DX[k] + a) * mn() + b;
            if !(0..nn() as i32).contains(&i) {
                continue;
            }
            if n & 1 == 0 {
                if land.ty[i as usize] != T_WATER {
                    land.flags[i as usize] |= ((k as u16 & 1) << 9) | flag::PATH;
                }
            } else {
                land.flags[i as usize] |= flag::CREEK;
            }
        }
    }
}

impl Land {
    /// Land for a course that was not generated (the demo course, a loaded course file): the terrain's tiles, paths and heights,
    /// no objects. Slot 0 of a Parkland property stands in for the deal.
    /// Land whose arrays are all filled in afterwards by whoever builds it (an original saved game, sve.rs): rough
    /// everywhere, sea-level corners, no objects, at the map size in play.
    pub fn blank(slot_index: usize, slot: Slot, difficulty: i32) -> Land {
        Land {
            n: mn(),
            slot_index,
            slot,
            difficulty,
            ty: vec![T_ROUGH; nn()],
            flags: vec![0; nn()],
            layer: vec![crate::data::land_type(T_ROUGH).layer; nn()],
            var: vec![0; nn()],
            height: vec![3; hn()],
            original: vec![T_ROUGH; nn()],
            objects: Vec::new(),
            clubhouse: (-1, -1),
            staff_start: (-1, -1),
            view: (-1, -1),
            margin: 0,
            hill: 48,
            undo: vec![UNDO_NONE; nn()],
            refund: vec![0; nn()],
            growth: vec![0; nn()],
        }
    }

    pub fn from_terrain(t: &Terrain, theme: u8) -> Land {
        let property = crate::data::records().iter().position(|r| r.theme == theme).unwrap_or(0);
        let mut land = Land {
            n: mn(),
            slot_index: 0,
            slot: Slot { property, acres: 250 },
            difficulty: 1,
            ty: vec![T_ROUGH; nn()],
            flags: vec![0; nn()],
            layer: vec![crate::data::land_type(T_ROUGH).layer; nn()],
            var: vec![0; nn()],
            height: vec![3; hn()],
            original: Vec::new(),
            objects: Vec::new(),
            clubhouse: (-1, -1),
            staff_start: (-1, -1),
            view: (-1, -1),
            margin: 0,
            hill: 48,
            undo: vec![UNDO_NONE; nn()],
            refund: vec![0; nn()],
            growth: vec![0; nn()],
        };
        land.sync_from_terrain(t);
        land.original = land.ty.clone();
        land
    }

    /// Gives the terrain's greens the land's variant byte, whose bit 0x80 draws them as tricky greens. Games saved before the
    /// green brush's Tab reached the terrain have their tricky greens only in the land.
    /// Marks the tiles of the lots that keep open ground in the terrain (`Terrain::lot`): putting greens and driving ranges.
    /// (A marina's water stays one with the lake it stands in.)
    pub fn lots_to(&self, t: &mut Terrain) {
        t.lot = vec![0; t.ty.len()];
        for o in self.objects.iter().filter(|o| o.kind == K_PUTTING_GREEN || o.kind == K_DRIVING_RANGE) {
            let s = self.footprint_size(o);
            for a in o.a..o.a + s {
                for b in o.b..o.b + s {
                    if t.inside(a, b) {
                        let i = t.tile_index(a, b);
                        t.lot[i] = o.kind as u8;
                    }
                }
            }
        }
    }

    pub fn green_looks_to(&self, t: &mut Terrain) {
        for a in 0..mn().min(t.w) {
            for b in 0..mn().min(t.h) {
                let (i, o) = (idx(a, b), t.tile_index(a, b));
                if self.ty[i] == T_GREEN && t.ty[o] == T_GREEN {
                    t.variation[o] = self.var[i];
                }
            }
        }
        self.lots_to(t);
    }

    /// Takes the player's terrain edits (tile types, paths, corner heights) into the land, keeping objects and their footprints.
    pub fn sync_from_terrain(&mut self, t: &Terrain) {
        for a in 0..mn().min(t.w) {
            for b in 0..mn().min(t.h) {
                let i = idx(a, b);
                let o = t.tile_index(a, b);
                let mut ty = t.ty[o];
                // Editor-only and texture ids map back to the game type they stand for.
                ty = match ty {
                    23..=25 => T_WATER,
                    26 => T_GREEN,
                    27..=30 | 34 | 35 => 7,
                    31..=33 => T_ROUGH,
                    v => v,
                };
                let footprint = self.flags[i] & flag::FOOTPRINT != 0;
                if !footprint {
                    self.ty[i] = ty;
                    self.layer[i] = crate::data::land_type(ty).layer;
                }
                if t.path_kind.get(o).copied().unwrap_or(0) != 0 {
                    self.flags[i] |= flag::PATH;
                } else if !footprint {
                    self.flags[i] &= !flag::PATH;
                }
            }
        }
        for a in 0..=mn().min(t.w) {
            for b in 0..mn().min(t.h) {
                // Our corner (cx, cy) is the exe's vertex (cx, cy - 1).
                let v = t.corner[((b + 1) * (t.w + 1) + a) as usize] as i32 + 3;
                if a < hp() {
                    self.height[(a * hp() + b) as usize] = v.clamp(0, 255) as u8;
                }
            }
        }
    }

    /// Writes the land's tiles and corner heights inside a rectangle back to the port's terrain (after placing or removing an
    /// object).
    pub fn write_area(&self, t: &mut Terrain, a0: i32, b0: i32, a1: i32, b1: i32) {
        for a in a0.max(0)..=a1.min(mn() - 1).min(t.w - 1) {
            for b in b0.max(0)..=b1.min(mn() - 1).min(t.h - 1) {
                let o = t.tile_index(a, b);
                t.ty[o] = self.ty[idx(a, b)];
                if t.ty[o] == T_WATER {
                    t.variation[o] = 0;
                } else if t.ty[o] == T_GREEN {
                    // (as `green_looks_to` has it, so a putting green looks the same once saved and loaded)
                    t.variation[o] = self.var[idx(a, b)];
                }
            }
        }
        for cx in a0.max(0)..=(a1 + 1).min(t.w) {
            for cy in b0.max(0)..=(b1 + 1).min(t.h) {
                let v = self.corner(cx, cy - 1) as i32 - 3;
                t.corner[(cy * (t.w + 1) + cx) as usize] = v.clamp(0, crate::terrain::MAX_LEVEL) as i8;
            }
        }
        self.lots_to(t);
    }

    /// Marks an object's lot: each tile keeps the object's index and the footprint flag.
    fn mark_footprint(&mut self, n: usize, a: i32, b: i32, size: i32) {
        for r in 0..size {
            for c in 0..size {
                let i = (a + r) * mn() + b + c;
                if (0..nn() as i32).contains(&i) {
                    self.var[i as usize] = n as u8;
                    self.flags[i as usize] = self.flags[i as usize] & 0xfeff | flag::FOOTPRINT;
                }
            }
        }
    }

    /// Games saved before #249 have their upgraded buildings' outer ring unmarked (no object, 0xff): marks the ring tiles
    /// that still have no object.
    pub fn mark_upgrade_rings(&mut self) {
        for n in 0..self.objects.len() {
            let o = self.objects[n];
            if !kind_has_levels(o.kind) || o.sub < 1 {
                continue;
            }
            let s = self.footprint_size(&o);
            for r in 0..s {
                for c in 0..s {
                    let i = (o.a + r) * mn() + o.b + c;
                    if (0..nn() as i32).contains(&i) && self.var[i as usize] == 0xff {
                        self.var[i as usize] = n as u8;
                        self.flags[i as usize] = self.flags[i as usize] & 0xfeff | flag::FOOTPRINT;
                    }
                }
            }
        }
    }

    /// Edge of an object's footprint in tiles as the exe counts it for lookup and removal: an upgraded building (kinds 6 and
    /// up) is one larger, except the Snack Bar, which is placed larger but looked up at its base size (its outer ring is then
    /// neither found by clicks nor cleared on removal, as in the exe).
    pub fn footprint_size(&self, o: &Object) -> i32 {
        let edge = crate::data::buildings().get(o.kind as usize).map(|b| b.1).unwrap_or(1);
        if o.kind > 5 && o.kind != K_SNACK_BAR {
            edge + o.sub.clamp(0, 1)
        } else {
            edge
        }
    }

    /// The quarter turns a putting green's or driving range's lot is laid out turned by (`turn_lot`): which corner of its
    /// footprint holds the building tile, from the anchor corner on as `crate::objects::turn_tile` turns it. The original
    /// always lays these lots with the building on the anchor tile (0); only the Rotate extra turns them.
    pub fn lot_turn(&self, o: &Object) -> u8 {
        if o.kind != K_PUTTING_GREEN && o.kind != K_DRIVING_RANGE {
            return 0;
        }
        let s = self.footprint_size(o);
        (0..4u8)
            .find(|&r| {
                let (i, j) = crate::objects::turn_tile((0, 0), s, r);
                let (ta, tb) = (o.a + i, o.b + j);
                (0..mn()).contains(&ta) && (0..mn()).contains(&tb) && self.ty[(ta * mn() + tb) as usize] == T_BUILDING
            })
            .unwrap_or(0)
    }

    /// The Rotate extra's turn of a putting green's or driving range's lot `quarters` quarter turns about its middle: the
    /// tiles of its footprint (their type and variant) move round, so the hut or shop stands in another corner and the range
    /// plays the other way. The object keeps its anchor (the footprint's corner), so everything that finds it by its
    /// footprint is unchanged; its drawing follows `lot_turn`.
    pub fn turn_lot(&mut self, i: usize, quarters: u8) {
        let Some(o) = self.objects.get(i).copied() else { return };
        if (o.kind != K_PUTTING_GREEN && o.kind != K_DRIVING_RANGE) || quarters & 3 == 0 {
            return;
        }
        let s = self.footprint_size(&o);
        if o.a < 0 || o.b < 0 || o.a + s > mn() || o.b + s > mn() {
            return;
        }
        let at = |i: i32, j: i32| ((o.a + i) * mn() + o.b + j) as usize;
        let (ty, var) = (self.ty.clone(), self.var.clone());
        for i in 0..s {
            for j in 0..s {
                let (ti, tj) = crate::objects::turn_tile((i, j), s, quarters);
                self.ty[at(ti, tj)] = ty[at(i, j)];
                self.var[at(ti, tj)] = var[at(i, j)];
            }
        }
    }

    /// Removes an object as the exe does: its record is freed and its tiles go back to rough (deep rough on the dearer slots;
    /// water under a Marina in Parkland and Tropical), without paths.
    pub fn remove_object(&mut self, i: usize) {
        let Some(o) = self.objects.get(i).copied() else { return };
        if o.kind < 0 {
            return;
        }
        let size = self.footprint_size(&o);
        let theme = self.slot.record().theme;
        self.objects[i].kind = -1;
        let ai = idx(o.a, o.b);
        self.flags[ai] &= 0xfde0;
        for r in 0..size {
            for c in 0..size {
                let t = (o.a + r) * mn() + o.b + c;
                if !(0..nn() as i32).contains(&t) {
                    continue;
                }
                let ty = if o.kind == K_MARINA && (theme == 0 || theme == 2) {
                    T_WATER
                } else if self.slot_index > 11 {
                    T_DEEP_ROUGH
                } else {
                    T_ROUGH
                };
                let tu = t as usize;
                self.flags[tu] &= 0xfbdf;
                self.ty[tu] = ty;
                self.layer[tu] = crate::data::land_type(ty).layer;
                self.var[tu] = 0;
            }
        }
    }

    /// Objects joined to the clubhouse: a flood from the clubhouse footprint over path and footprint tiles (the exe's flag 0x40,
    /// which makes a building operational).
    pub fn joined_objects(&self) -> Vec<bool> {
        let seen = self.joined_tiles();
        self.objects
            .iter()
            .map(|o| {
                let s = self.footprint_size(o);
                o.kind >= 0
                    && (0..s).any(|r| {
                        (0..s).any(|c| (0..mn()).contains(&(o.a + r)) && (0..mn()).contains(&(o.b + c)) && seen[idx(o.a + r, o.b + c)])
                    })
            })
            .collect()
    }

    /// The tiles the clubhouse flood reaches (the exe's tile flag 0x40): path and footprint tiles joined to the clubhouse's
    /// footprint, 4-adjacent, a tee, green or fairway tile passing nothing on. The terrain renderer lays each path with this
    /// flag (layPath's third argument, wrapper 0x44a410), so a path off the flood is drawn as an unjoined one.
    pub fn joined_tiles(&self) -> Vec<bool> {
        let mut seen = vec![false; nn()];
        let mut stack = Vec::new();
        for o in &self.objects {
            if o.kind == K_CLUBHOUSE {
                let s = self.footprint_size(o);
                for r in 0..s {
                    for c in 0..s {
                        let (a, b) = (o.a + r, o.b + c);
                        if (0..mn()).contains(&a)
                            && (0..mn()).contains(&b)
                            && !seen[idx(a, b)]
                            && self.flags[idx(a, b)] & (flag::PATH | flag::FOOTPRINT) != 0
                        {
                            seen[idx(a, b)] = true;
                            stack.push((a, b));
                        }
                    }
                }
            }
        }
        while let Some((a, b)) = stack.pop() {
            // A marked tile passes the flood on only when its type isn't tee, green or fairway (types 0..3).
            if self.ty[idx(a, b)] <= 3 {
                continue;
            }
            for k in [0usize, 2, 4, 6] {
                let (na, nb) = (a + DX[k], b + DY[k]);
                if !(0..mn()).contains(&na) || !(0..mn()).contains(&nb) {
                    continue;
                }
                let i = idx(na, nb);
                if !seen[i] && self.flags[i] & (flag::PATH | flag::FOOTPRINT) != 0 {
                    seen[i] = true;
                    stack.push((na, nb));
                }
            }
        }
        seen
    }
}

/// Which building kinds a course has unlocked: kinds 0..5 from the start, then one more each time a hole is completed (holes
/// 2..5 unlock the Putting Green, Snack Bar, Pro Shop and Swim Club; 7..9 the Driving Range, Cart Garage and Marina; 11 and 12
/// the Resort Hotel and Airstrip). Holes 6, 10 and 18 raise the course rank instead. Sandbox games have 17 kinds.
pub fn unlocked_kinds(holes: usize, sandbox: bool) -> i32 {
    if sandbox {
        return 17;
    }
    let mut unlocked = 6;
    for n in 1..=holes as i32 {
        if n != 6 && n != 10 && n > unlocked - 5 && unlocked <= 14 {
            unlocked += 1;
        }
    }
    unlocked
}

/// The port's theme index (0 Parkland, 1 Links, 2 Desert, 3 Tropical) for an exe theme.
pub const fn port_theme(exe_theme: u8) -> usize {
    let t = if exe_theme > 3 { 3 } else { exe_theme };
    [0, 2, 3, 1][t as usize]
}

impl Land {
    /// Converts to the port's Terrain: tile (a, b) becomes (x, y) = (a, b); corner heights become levels above sea level; water
    /// depth goes into the variation byte; paths become gravel paths.
    pub fn to_terrain(&self) -> Terrain {
        let (w, h) = (mn(), mn());
        let mut t = Terrain {
            w,
            h,
            ty: vec![0; nn()],
            variation: vec![0; nn()],
            set: vec![0; nn()],
            corner: vec![0; ((w + 1) * (h + 1)) as usize],
            path_kind: vec![0; nn()],
            wall_mask: vec![0; nn()],
            desert: self.slot.record().theme == 1,
            path: Vec::new(),
            clubhouse_x: -1,
            clubhouse_y: -1,
            clubhouse_size: 0,
            sand_phase: 0,
            water_one: false,
            shore_corners: false,
            curved: false,
            steps: Default::default(),
            tile_corner: Vec::new(),
            own_tile_normals: false,
            lot: Vec::new(),
            peak: Vec::new(),
        };
        let mut seed = crate::rng::Rng::new(0x9e37_79b9 ^ self.slot.property as u32);
        for a in 0..mn() {
            for b in 0..mn() {
                let i = idx(a, b);
                let o = t.tile_index(a, b);
                t.ty[o] = self.ty[i];
                t.set[o] = seed.range(5) as u8;
                // water keeps its depth in this byte, a green its tricky bit (0x80, Terrain.dll's TrickyGreen textures)
                if self.ty[i] == T_WATER || self.ty[i] == T_GREEN {
                    t.variation[o] = self.var[i];
                }
                let building = self.ty[i] == T_BUILDING || self.ty[i] == T_HOME_SITE;
                if self.flags[i] & flag::PATH != 0 && !building {
                    t.path_kind[o] = 1;
                }
            }
        }
        for cy in 0..=h {
            for cx in 0..=w {
                let v = self.corner(cx, cy - 1) as i32 - 3;
                t.corner[(cy * (w + 1) + cx) as usize] = v.clamp(0, crate::terrain::MAX_LEVEL) as i8;
            }
        }
        self.lots_to(&mut t);
        // The clubhouse sprite stands in the middle of its 4 x 4 footprint.
        t.clubhouse_x = self.clubhouse.0 + 2;
        t.clubhouse_y = self.clubhouse.1 + 2;
        t.clubhouse_size = crate::data::buildings()[K_CLUBHOUSE as usize].1;
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deserts_deep_rough_is_no_class_4_ground_for_the_rules() {
        // the exe's theme loader writes 5 over deep rough's class on the desert only (0x578466)
        assert_eq!(class_in(T_DEEP_ROUGH, 1), 5);
        for theme in [0, 2, 3, NO_THEME] {
            assert_eq!(class_in(T_DEEP_ROUGH, theme), 4, "theme {theme}");
        }
        // every other type keeps its table class in the desert
        for ty in 0..23u8 {
            if ty != T_DEEP_ROUGH {
                assert_eq!(class_in(ty, 1), class_in(ty, 0), "type {ty}");
            }
        }
    }

    #[test]
    fn desert_deep_rough_borders_as_a_class_of_its_own() {
        // the Desert: deep rough (its green "Rough") is class 5, so it shows the grass collar against the desert ground, the
        // map's edge and buildings (issue #118)
        assert_eq!(border_class(T_DEEP_ROUGH, true), 5);
        for ty in [T_ROUGH, T_OUT, T_HOME_SITE, T_BUILDING, T_BRUSH] {
            assert_eq!(border_class(ty, true), 4, "type {ty}");
        }
        assert_eq!(border_class(7, true), 7);
        assert_eq!(border_class(T_GREEN, true), 1);
        // the other themes: the table's own classes
        assert_eq!(border_class(T_DEEP_ROUGH, false), 4);
        assert_eq!(border_class(T_ROUGH, false), 4);
        assert_eq!(border_class(T_BUILDING, false), 18);
        assert_eq!(border_class(T_OUT, false), 18);
    }

    #[test]
    fn rng_matches_the_exe_formula() {
        let mut r = ExeRng { state: 1 };
        // state = 1 * 1103515245 + 12345 = 1103527590; bits 16..30 = 16838; 16838 / 32768 * 100 = 51.38
        assert_eq!(r.below(100), 51);
        assert_eq!(r.state, 1_103_527_590);
    }

    #[test]
    fn offer_is_a_permutation_with_the_exe_rules() {
        for seed in 0..50u32 {
            let mut rng = ExeRng::from_clock(seed * 7919);
            let offer = deal_offer(&mut rng, false);
            let mut seen = [false; 16];
            for s in &offer {
                assert!(!seen[s.property]);
                seen[s.property] = true;
            }
            assert_eq!(RECORDS[offer[0].property].theme, 0);
            let mut themes: Vec<u8> = offer[12..].iter().map(|s| s.record().theme).collect();
            themes.sort();
            assert_eq!(themes, vec![0, 1, 2, 3]);
        }
    }

    #[test]
    fn acres_follow_slot_and_coast() {
        let mut rng = ExeRng::from_clock(1234);
        let offer = deal_offer(&mut rng, false);
        for (i, s) in offer.iter().enumerate() {
            let base = (i as i32 + 4) * 10;
            let bonus = if i > 3 { 20 } else { 10 };
            let want = match s.record().coast {
                0 => base + bonus,
                2 => base - bonus,
                _ => base,
            };
            assert_eq!(s.acres, want);
        }
    }

    #[test]
    fn every_property_generates() {
        for p in 0..16 {
            for d in 0..4 {
                let mut rng = ExeRng::from_clock(1000 + p as u32 * 31 + d as u32);
                let noise = Noise::new(&mut rng);
                let slot = Slot { property: p, acres: 120 };
                let land = generate(7, slot, d, false, &mut rng, &noise);
                let (a, b) = land.clubhouse;
                assert!((15..32).contains(&a) && (15..32).contains(&b));
                assert_eq!(land.tile(a, b), T_BUILDING);
                assert!(land.objects[0].kind == K_CLUBHOUSE);
                assert!(land.height.iter().all(|&h| h <= 17));
                let t = land.to_terrain();
                assert_eq!(t.ty.len(), 2500);
            }
        }
    }

    #[test]
    fn nothing_stands_past_the_owned_land() {
        // issue #144: the landmarks and obstacles are drawn anywhere on the map and the land outside the property is cut away
        // only at the end, so an island could start with a landmark and its garden out in the sea; with "Fix original bugs"
        // they go, and the rest of the map is the exe's
        let make = |p: usize, c: u32| {
            let mut rng = ExeRng::from_clock(c);
            let noise = Noise::new(&mut rng);
            let land = generate(7, Slot { property: p, acres: slot_acres(7, p, false) }, 1, false, &mut rng, &noise);
            (land, rng)
        };
        let mut gone = 0;
        let mut edge = 0;
        for p in [6, 12, 5, 14, 15] {
            for c in 0..40 {
                let (exe, exe_rng) = make(p, c * 977 + 5);
                crate::fixes::set(true);
                let (fixed, fixed_rng) = make(p, c * 977 + 5);
                crate::fixes::set(false);
                assert_eq!(exe_rng.state, fixed_rng.state, "the same draws");
                // nothing stands on the cut land: out of bounds, or the sea round an island (a marina's edge is its own water)
                for o in fixed.objects.iter().filter(|o| o.kind >= 0 && o.kind != K_MARINA) {
                    let s = fixed.footprint_size(o).max(1);
                    for r in 0..s {
                        for k in 0..s {
                            let (a, b) = (o.a + r, o.b + k);
                            assert!(
                                fixed.in_play(a, b) && fixed.tile(a, b) != T_WATER,
                                "property {p} clock {c}: kind {} at {a},{b}",
                                o.kind
                            );
                        }
                    }
                }
                gone += exe.objects.iter().filter(|o| o.kind >= 0).count() - fixed.objects.iter().filter(|o| o.kind >= 0).count();
                // a coastal property's sea edge stays out of bounds (the reporter's Florida had a wetland past it)
                if crate::data::records()[p].coast == 1 {
                    assert!((0..mn()).all(|a| fixed.tile(a, 0) == T_OUT), "property {p} clock {c}");
                    edge += (0..mn()).filter(|&a| exe.tile(a, 0) != T_OUT).count();
                }
                // the land is the exe's but for what stood on the cut tiles
                for i in 0..nn() {
                    if exe.flags[i] & flag::FOOTPRINT == 0 && (crate::data::records()[p].coast != 1 || i % mn() as usize != 0) {
                        assert_eq!(exe.ty[i], fixed.ty[i], "property {p} clock {c}: tile {i}");
                    }
                }
            }
        }
        assert!(gone > 0, "some objects stood past the edge");
        assert!(edge > 0, "some patches reached the sea's edge");
    }

    #[test]
    fn unlocks_follow_holes() {
        assert_eq!(unlocked_kinds(1, false), 6);
        assert_eq!(unlocked_kinds(2, false), 7);
        assert_eq!(unlocked_kinds(5, false), 10);
        assert_eq!(unlocked_kinds(6, false), 10);
        assert_eq!(unlocked_kinds(9, false), 13);
        assert_eq!(unlocked_kinds(12, false), 15);
        assert_eq!(unlocked_kinds(18, false), 15);
    }

    /// #125: on a small property the free building beside the clubhouse (Jurassic Springs' kind 13) could stand past the
    /// owned edge, as in the exe; with "Fix original bugs" it takes the other side, and nothing else of the map changes.
    #[test]
    fn free_building_stays_on_the_owned_land() {
        let slot = Slot { property: 2, acres: 50 };
        let (mut over, mut moved) = (0, 0);
        for seed in 0..200 {
            let make = |fix: bool| {
                crate::fixes::set(fix);
                let mut rng = ExeRng::from_clock(seed);
                let noise = Noise::new(&mut rng);
                generate(0, slot, 0, false, &mut rng, &noise)
            };
            let (exe, fixed) = (make(false), make(true));
            crate::fixes::set(false);
            let out = |l: &Land| {
                let o = l.objects.iter().find(|o| o.kind == 0xd).unwrap();
                (0..4).any(|r| (0..4).any(|c| l.tile(o.a + r, o.b + c) == T_OUT))
            };
            over += out(&exe) as i32;
            assert!(!out(&fixed), "seed {seed}");
            if exe.objects.iter().zip(&fixed.objects).any(|(x, y)| (x.a, x.b) != (y.a, y.b)) {
                moved += 1;
                assert!(out(&exe), "seed {seed}: moved a building that was on the land");
            }
            assert_eq!(exe.objects.len(), fixed.objects.len());
        }
        assert!(over > 0 && moved == over, "{over} {moved}");
    }

    #[test]
    fn owned_square_matches_acres() {
        // 120 acres: margin m is the first count with 1200 >= 4 (25 - m)^2, i.e. 25 - m <= 17, m = 8.
        let mut rng = ExeRng::from_clock(42);
        let noise = Noise::new(&mut rng);
        let land = generate(5, Slot { property: 9, acres: 120 }, 1, false, &mut rng, &noise);
        assert_eq!(land.margin, 8);
        assert_eq!(land.tile(0, 25), T_OUT);
        assert_eq!(land.tile(7, 25), T_OUT);
        assert_ne!(land.tile(8, 25), T_OUT);
        assert_eq!(land.tile(49 - 7, 25), T_OUT);
    }
}

/// What undoing a tile did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// Nothing could be undone (out of the property or a permanent obstacle).
    Refused,
    /// An item or change was taken back; the amount (units) is given back.
    Refund(i32),
    /// A building stands here: the exe asks before demolishing it, and never refunds it.
    Building(usize),
}

impl Land {
    /// Whether a tile belongs to the property (not out of bounds).
    pub fn in_play(&self, a: i32, b: i32) -> bool {
        (0..mn()).contains(&a) && (0..mn()).contains(&b) && self.ty[idx(a, b)] != T_OUT
    }

    /// Price of an item placed on one tile (path, bench, flower bed, willow, scenic bridge), or a reason it cannot go there.
    /// Paths pay half the clearing; willows and bridges cost a flat amount (main frame building tool, 0x41f34e).
    pub fn tile_item_cost(&self, a: i32, b: i32, kind: i32, theme: u8) -> Result<i32, &'static str> {
        if !self.in_play(a, b) {
            return Err("");
        }
        let Some(mut clear) = self.fits(a, b, 1, kind, theme) else { return Err(tr("STR_ERROR_CANT_BUILD_THERE")) };
        if kind == K_PATH {
            clear /= 2;
        }
        let i = idx(a, b);
        let f = self.flags[i];
        Ok(match kind {
            K_PATH if f & flag::PATH != 0 => 0,
            K_BENCH if f & 0x200 != 0 => 0,
            K_BENCH if ![0, 2, 4, 6].iter().any(|&d| self.bench_ok(a, b, d)) => return Err(tr("STR_ERROR_CANT_BUILD_BENCH")),
            K_FLOWERS if f & 0x1000 != 0 => 0,
            K_WILLOW => 25,
            K_BRIDGE if self.ty[i] != T_WATER => return Err(tr("STR_ERROR_CANT_BUILD_BRIDGE")),
            K_BRIDGE => 100,
            _ => crate::data::buildings()[kind as usize].2 + clear,
        })
    }

    /// Can a bench at (a, b) face heading d (0x407400): both tiles playable rough-or-worse ground, the neighbour in the property and
    /// free of paths and scenery.
    pub fn bench_ok(&self, a: i32, b: i32, d: i32) -> bool {
        if !(0..mn()).contains(&a) || !(0..mn()).contains(&b) {
            return false;
        }
        let ty = self.ty[idx(a, b)];
        if crate::data::land_type(ty).desert_group <= 0 || ty == T_BUILDING || ty == T_HOME_SITE {
            return false;
        }
        let (na, nb) = (a + DX[d as usize & 7], b + DY[d as usize & 7]);
        if !self.in_play(na, nb) {
            return false;
        }
        let j = idx(na, nb);
        self.flags[j] & 0x120 == 0 && crate::data::land_type(self.ty[j]).desert_group > 0
    }

    /// Puts an item on one tile as the exe's building tool does (paths, benches, flower beds, willows, scenic bridges), recording
    /// the undo. `variant` picks the look (bench 0..4, flowers 0..3, willow 0..6, bridge 0..7). Returns the units charged.
    pub fn place_tile_item(&mut self, a: i32, b: i32, kind: i32, variant: i32, theme: u8) -> Result<i32, &'static str> {
        let cost = self.tile_item_cost(a, b, kind, theme)?;
        let i = idx(a, b);
        match kind {
            K_PATH => {
                if self.flags[i] & flag::PATH == 0 {
                    self.flags[i] |= flag::PATH;
                    if self.ty[i] == T_WATER {
                        self.flags[i] &= !flag::SPOT;
                    }
                    for d in [0usize, 2, 4, 6] {
                        let (na, nb) = (a + DX[d], b + DY[d]);
                        if !(0..mn()).contains(&na) || !(0..mn()).contains(&nb) {
                            continue;
                        }
                        let j = idx(na, nb);
                        if (self.ty[j] == T_BUILDING || self.ty[j] == T_HOME_SITE)
                            && self.objects.get(self.var[j] as usize).map(|o| o.kind >= 6).unwrap_or(false)
                        {
                            self.flags[j] |= flag::PATH;
                        }
                    }
                    self.undo[i] = 0x80;
                    self.refund[i] = cost as i8;
                }
            }
            K_BENCH => {
                if self.flags[i] & 0x200 == 0 {
                    self.flags[i] = (self.flags[i] & !0x1000) | 0x220;
                    self.var[i] = (variant % 5) as u8;
                    self.undo[i] = 0x81;
                    self.refund[i] = cost as i8;
                }
            }
            K_FLOWERS => {
                if self.flags[i] & 0x1000 != 0 {
                    self.var[i] = variant as u8;
                } else {
                    self.flags[i] |= 0x5000;
                    self.growth[i] = 0;
                    self.flags[i] &= !(0x0100 | 0x0200 | 0x0800);
                    self.var[i] = variant as u8;
                    self.ty[i] = T_ROUGH;
                    self.layer[i] = crate::data::land_type(T_ROUGH).layer;
                    self.undo[i] = 0x82;
                    self.refund[i] = cost as i8;
                }
            }
            K_WILLOW => {
                self.ty[i] = T_ELM;
                self.layer[i] = crate::data::land_type(T_ELM).layer;
                self.growth[i] = 0;
                self.var[i] = (variant + 1) as u8;
                self.flags[i] = (self.flags[i] & !0x1800) | 0x4100;
                self.undo[i] = 0x90;
                self.refund[i] = 25;
            }
            K_BRIDGE => {
                self.flags[i] = (self.flags[i] & 0xe7f8) | (variant & 7) as u16 | 0x120;
                self.undo[i] = 0x93;
                self.refund[i] = 100;
            }
            _ => return Err(""),
        }
        Ok(cost)
    }

    /// Takes back what was done on a tile (the exe's right-click undo, 0x40a4e0).
    /// The object whose footprint covers a tile.
    pub fn object_on(&self, a: i32, b: i32) -> Option<usize> {
        if !(0..mn()).contains(&a) || !(0..mn()).contains(&b) || self.flags[idx(a, b)] & flag::FOOTPRINT == 0 {
            return None;
        }
        self.objects.iter().position(|o| {
            let s = self.footprint_size(o);
            o.kind >= 0 && (o.a..o.a + s).contains(&a) && (o.b..o.b + s).contains(&b)
        })
    }

    /// Records a terrain change for undo (0x41fee2): the tile's old type and the amount to give back. The exe keeps the
    /// amount in a signed byte, so very dear changes wrap (marsh to water, 150, gives back -106).
    pub fn record_paint(&mut self, a: i32, b: i32, old: u8, cost: i32) {
        if (0..mn()).contains(&a) && (0..mn()).contains(&b) {
            let i = idx(a, b);
            self.undo[i] = old;
            self.refund[i] = cost as i8;
        }
    }

    /// What the undo tool names under the pointer (0x40a160): the label and whether a right click would undo something there
    /// (the exe draws it green then, white otherwise). An object is demolished; an undo record removes the item placed or
    /// resets the terrain painted; without a record the label only names the bench, path or flower bed on the tile.
    pub fn undo_label(&self, a: i32, b: i32) -> (String, bool) {
        if !self.in_play(a, b) {
            return (tr("STR_UNDO_OUT_OF_BOUNDS").into(), false);
        }
        let i = idx(a, b);
        let f = self.flags[i];
        if f & flag::OBSTACLE != 0 {
            return (tr("STR_UNDO_PERMANENT").into(), false);
        }
        if let Some(o) = self.object_on(a, b) {
            let name = building_name(self.objects[o].kind);
            return (trf("STR_UNDO_DEMOLISH", &[("BUILDING", &name)]), true);
        }
        let code = self.undo[i];
        if code != UNDO_NONE && code & 0x80 != 0 {
            let s = match code & 0x7f {
                0 => tr("STR_UNDO_REMOVE_PATH"),
                1 => tr("STR_UNDO_REMOVE_BENCH"),
                0x10 => tr("STR_UNDO_REMOVE_SCENIC_TREE"),
                0x13 => tr("STR_UNDO_REMOVE_SCENIC_BRIDGE"),
                _ => tr("STR_UNDO_REMOVE_FLOWERS"),
            };
            return (s.into(), true);
        }
        if code < 0x7d {
            return (trf("STR_UNDO_RESET_TO", &[("TERRAIN", &terrain_name(code as i32))]), true);
        }
        let s = if f & 0x200 != 0 {
            tr("STR_UNDO_REMOVE_BENCH")
        } else if f & flag::PATH != 0 {
            tr("STR_UNDO_REMOVE_PATH")
        } else if f & 0x1000 != 0 {
            tr("STR_UNDO_REMOVE_FLOWERS")
        } else {
            ""
        };
        (s.into(), false)
    }

    pub fn undo_tile(&mut self, a: i32, b: i32) -> Undone {
        if !self.in_play(a, b) {
            return Undone::Refused;
        }
        let i = idx(a, b);
        self.flags[i] &= !0x100;
        if self.flags[i] & 0x8000 != 0 {
            return Undone::Refused;
        }
        let on_object = self.flags[i] & flag::FOOTPRINT != 0;
        if on_object {
            if let Some(o) = self.objects.iter().position(|o| {
                let s = self.footprint_size(o);
                o.kind >= 0 && (o.a..o.a + s).contains(&a) && (o.b..o.b + s).contains(&b)
            }) {
                return Undone::Building(o);
            }
        }
        let code = self.undo[i];
        if code == UNDO_NONE {
            let f = self.flags[i];
            if f & 0x200 != 0 {
                self.flags[i] &= !0x200;
            } else if f & flag::PATH != 0 {
                self.flags[i] &= !flag::PATH;
            } else if f & 0x1000 != 0 {
                self.flags[i] &= !0x1000;
            }
            return Undone::Refund(0);
        }
        if code < 0x7d {
            self.ty[i] = code;
            self.layer[i] = crate::data::land_type(code).layer;
        } else {
            match code & 0x7f {
                0x10 => {
                    self.ty[i] = T_ROUGH;
                    self.layer[i] = crate::data::land_type(T_ROUGH).layer;
                }
                0x13 | 0 => self.flags[i] &= !flag::PATH,
                1 => self.flags[i] &= !0x200,
                _ => {
                    if self.flags[i] & 0x1000 != 0 {
                        self.flags[i] &= !0x1000;
                    } else {
                        self.flags[i] &= !0x1220;
                    }
                }
            }
        }
        let r = self.refund[i] as i32;
        self.undo[i] = UNDO_NONE;
        self.refund[i] = 0;
        Undone::Refund(r)
    }
}

#[cfg(test)]
mod tile_item_tests {
    use super::*;
    use crate::terrain::Terrain;

    fn rough_land() -> Land {
        let t = Terrain {
            w: mn(),
            h: mn(),
            ty: vec![T_ROUGH; nn()],
            variation: vec![0; nn()],
            set: vec![0; nn()],
            corner: vec![0; ((mn() + 1) * (mn() + 1)) as usize],
            path_kind: vec![0; nn()],
            wall_mask: vec![0; nn()],
            desert: false,
            path: Vec::new(),
            clubhouse_x: -1,
            clubhouse_y: -1,
            clubhouse_size: 0,
            sand_phase: 0,
            water_one: false,
            shore_corners: false,
            curved: false,
            steps: Default::default(),
            tile_corner: Vec::new(),
            own_tile_normals: false,
            lot: Vec::new(),
            peak: Vec::new(),
        };
        Land::from_terrain(&t, 0)
    }

    /// #249: an upgraded putting green's outer ring belongs to it (not 0xff, which drew the ring as tricky green), and old
    /// saves get the ring marked when loaded.
    #[test]
    fn upgraded_putting_green_marks_its_ring() {
        let mut l = rough_land();
        let mut rng = ExeRng::from_clock(1);
        let n = l.place_sized(&mut rng, 10, 10, K_PUTTING_GREEN, 0, 0, 1);
        l.objects[n].sub = 1;
        for (a, b) in [(13, 10), (10, 13), (13, 13), (12, 12)] {
            assert_eq!(l.var[idx(a, b)], n as u8, "tile ({a}, {b})");
            assert_ne!(l.flags[idx(a, b)] & flag::FOOTPRINT, 0);
        }
        let mut t = l.to_terrain();
        l.green_looks_to(&mut t);
        assert_eq!(t.variation[t.tile_index(13, 13)] & 0x80, 0, "not tricky");
        // a game saved with the ring unmarked
        for k in 0..4 {
            l.var[idx(13, 10 + k)] = 0xff;
            l.var[idx(10 + k, 13)] = 0xff;
        }
        l.mark_upgrade_rings();
        assert_eq!(l.var[idx(13, 13)], n as u8);
        assert_eq!(l.var[idx(10, 13)], n as u8);
    }

    /// The Rotate extra turns a driving range's or putting green's whole lot: the building tile goes round the corners,
    /// the far edge of the range with it, and four turns bring the lot back as laid.
    #[test]
    fn turned_lots_go_round() {
        let mut l = rough_land();
        let mut rng = ExeRng::from_clock(1);
        let n = l.place(&mut rng, 10, 10, K_DRIVING_RANGE, 0, 0);
        let laid = l.ty.clone();
        let o = l.objects[n];
        assert_eq!(l.lot_turn(&o), 0);
        assert_eq!(l.ty[idx(14, 12)], T_DEEP_ROUGH);
        l.turn_lot(n, 1);
        assert_eq!(l.lot_turn(&o), 1);
        assert_eq!(l.ty[idx(10, 14)], T_BUILDING);
        // the far edge (a = 14) is now the row b = 10
        assert!((10..15).all(|a| l.ty[idx(a, 10)] == T_DEEP_ROUGH));
        l.turn_lot(n, 2);
        assert_eq!(l.lot_turn(&o), 3);
        l.turn_lot(n, 1);
        assert_eq!(l.ty, laid);
        // the record keeps its anchor and its footprint
        assert_eq!((l.objects[n].a, l.objects[n].b), (10, 10));
        assert!((0..5).all(|k| l.var[idx(10 + k, 14 - k)] == n as u8));
        // the pieces' places turn the same way as the tiles
        for (t, s) in [((0, 0), 5), ((1, 3), 5), ((2, 1), 4)] {
            for q in 0..4 {
                let (i, j) = crate::objects::turn_tile(t, s, q);
                let p = crate::objects::turn_in_lot((t.0 * 1024 + 512, t.1 * 1024 + 512), s, q);
                assert_eq!(p, (i * 1024 + 512, j * 1024 + 512));
            }
        }
        // other kinds never turn their tiles
        let c = l.place(&mut rng, 20, 20, K_SNACK_BAR, 0, 0);
        let before = l.ty.clone();
        l.turn_lot(c, 1);
        assert_eq!(l.ty, before);
    }

    /// A putting green placed in a game (`write_area`) has the same grass as after a save is loaded (`green_looks_to`).
    #[test]
    fn a_putting_green_keeps_its_grass_when_loaded() {
        let mut rng = ExeRng::from_clock(1);
        let mut l = rough_land();
        l.place(&mut rng, 10, 10, K_PUTTING_GREEN, 0, 0);
        let mut placed = l.to_terrain();
        placed.variation.iter_mut().for_each(|v| *v = 77);
        l.write_area(&mut placed, 0, 0, 49, 49);
        let mut loaded = l.to_terrain();
        l.green_looks_to(&mut loaded);
        let greens: Vec<usize> = (0..placed.ty.len()).filter(|&o| placed.ty[o] == T_GREEN).collect();
        assert!(!greens.is_empty());
        for o in greens {
            assert_eq!(placed.variation[o], loaded.variation[o], "tile {o}");
        }
    }

    /// #128: a green painted beside a putting green blends into it as in the exe; with "Fix original bugs" the putting
    /// green keeps its border.
    #[test]
    fn putting_green_keeps_its_border() {
        let mut l = rough_land();
        let mut rng = ExeRng::from_clock(1);
        l.place(&mut rng, 10, 10, K_PUTTING_GREEN, 0, 0);
        l.ty[idx(13, 11)] = T_GREEN;
        let t = l.to_terrain();
        assert!(t.on_putting_green(12, 11) && !t.on_putting_green(13, 11));
        crate::fixes::set(false);
        assert_eq!(crate::terrain::tile_relation(&t, 12, 11, 13, 11), 0);
        crate::fixes::set(true);
        assert_eq!(crate::terrain::tile_relation(&t, 12, 11, 13, 11), 1);
        assert_eq!(crate::terrain::tile_relation(&t, 11, 11, 12, 11), 0, "inside the putting green");
        crate::fixes::set(false);
    }

    /// #139: rough painted beside a driving range blends into its rough as in the exe; fixed, the range keeps its border.
    #[test]
    fn driving_range_keeps_its_border() {
        let mut l = rough_land();
        let mut rng = ExeRng::from_clock(1);
        l.place(&mut rng, 10, 10, K_DRIVING_RANGE, 0, 0);
        let s = l.footprint_size(l.objects.last().unwrap());
        let (a, b) = (10 + s, 12);
        l.ty[idx(a, b)] = T_ROUGH;
        let inner = l.ty[idx(a - 1, b)];
        let t = l.to_terrain();
        assert_eq!(t.lot_at(a - 1, b), K_DRIVING_RANGE as u8);
        assert_eq!(t.lot_at(a, b), 0);
        crate::fixes::set(false);
        let off = crate::terrain::tile_relation(&t, a - 1, b, a, b);
        crate::fixes::set(true);
        assert_eq!(crate::terrain::tile_relation(&t, a - 1, b, a, b), 1, "the range's {inner} against painted rough");
        crate::fixes::set(false);
        assert_ne!(off, 1, "the exe blends them");
    }

    /// Issue #69: a tricky green (variant byte 0xff, 0x420561) keeps its byte on the way to the terrain, where bit 0x80
    /// selects the TrickyGreen textures, including in games saved before the terrain carried it.
    #[test]
    fn tricky_greens_reach_the_terrain() {
        let mut l = rough_land();
        let (i, j) = (idx(12, 14), idx(13, 14));
        l.ty[i] = T_GREEN;
        l.ty[j] = T_GREEN;
        l.var[i] = 0xff;
        l.var[j] = 0;
        let mut t = l.to_terrain();
        assert_eq!(t.variation[t.tile_index(12, 14)], 0xff);
        assert_eq!(t.variation[t.tile_index(13, 14)], 0);
        let o = t.tile_index(12, 14);
        t.variation[o] = 0;
        l.green_looks_to(&mut t);
        assert_eq!(t.variation[o], 0xff);
    }

    #[test]
    fn benches_flowers_and_undo() {
        let mut l = rough_land();
        assert_eq!(l.place_tile_item(10, 10, K_BENCH, 3, 0), Ok(2));
        assert_eq!(l.flags[idx(10, 10)] & 0x220, 0x220);
        // A second bench on the same tile is free and changes nothing.
        assert_eq!(l.place_tile_item(10, 10, K_BENCH, 1, 0), Ok(0));
        assert_eq!(l.undo_tile(10, 10), Undone::Refund(2));
        assert_eq!(l.flags[idx(10, 10)] & 0x200, 0);
        // Benches need rough-or-worse ground with a free neighbour: none on fairway.
        l.ty[idx(20, 20)] = 2;
        assert!(l.place_tile_item(20, 20, K_BENCH, 0, 0).is_err());
        // A flower bed turns the tile to rough and grows; willows cost a flat 25 and become elms.
        assert_eq!(l.place_tile_item(12, 12, K_FLOWERS, 0, 0), Ok(5));
        assert_eq!(l.flags[idx(12, 12)] & 0x5000, 0x5000);
        assert_eq!(l.place_tile_item(14, 14, K_WILLOW, 2, 0), Ok(25));
        assert_eq!(l.ty[idx(14, 14)], T_ELM);
        assert_eq!(l.undo_tile(14, 14), Undone::Refund(25));
        assert_eq!(l.ty[idx(14, 14)], T_ROUGH);
        // Bridges only on water.
        assert!(l.place_tile_item(16, 16, K_BRIDGE, 0, 0).is_err());
    }

    #[test]
    fn paths_join_buildings_but_stop_on_fairway() {
        let mut l = rough_land();
        l.objects.clear();
        let put = |l: &mut Land, kind: i32, a: i32, b: i32| {
            let o = Object { kind, a, b, dir: 0, flags: 0, sub: 0, val: 0 };
            let s = l.footprint_size(&o);
            for r in 0..s {
                for c in 0..s {
                    l.flags[idx(a + r, b + c)] |= flag::FOOTPRINT;
                }
            }
            l.objects.push(o);
        };
        put(&mut l, K_CLUBHOUSE, 10, 10);
        put(&mut l, K_SNACK_BAR, 20, 10);
        for a in 14..20 {
            l.flags[idx(a, 10)] |= flag::PATH;
        }
        assert_eq!(l.joined_objects(), vec![true, true]);
        // A fairway tile on the path still gets marked but passes nothing on.
        l.ty[idx(16, 10)] = 2;
        assert_eq!(l.joined_objects(), vec![true, false]);
    }

    #[test]
    fn snack_bars_have_no_level_and_golfers_take_the_nearest() {
        // the Snack Bar is the one building from the Putting Green up without levels (0x42f41e, 0x40fce9, 0x41f926)
        assert!(!kind_has_levels(K_SNACK_BAR));
        for k in [K_PUTTING_GREEN, 8, 9, K_DRIVING_RANGE, 11, K_MARINA, 13, 14] {
            assert!(kind_has_levels(k), "kind {k}");
        }
        for k in 0..K_PUTTING_GREEN {
            assert!(!kind_has_levels(k), "kind {k}");
        }
        let mut l = rough_land();
        l.objects.clear();
        let put = |l: &mut Land, kind: i32, a: i32, b: i32| {
            l.objects.push(Object { kind, a, b, dir: 0, flags: 0, sub: 0, val: 0 });
        };
        put(&mut l, K_CLUBHOUSE, 10, 10);
        put(&mut l, K_SNACK_BAR, 20, 10);
        put(&mut l, K_SNACK_BAR, 30, 30);
        put(&mut l, K_SNACK_BAR, 5, 35);
        put(&mut l, 8, 40, 10);
        let mut c = crate::course::Course::default();
        c.sync(&l, true);
        // several Snack Bars leave its level at 0, a Pro Shop has level 1
        assert_eq!((c.level[K_SNACK_BAR as usize], c.oper[K_SNACK_BAR as usize]), (0, 0));
        assert_eq!(c.level[8], 1);
        // a hungry golfer is sent to the nearest one (0x40ddb0), wherever it stands
        let at = |a: i32, b: i32| (a * 1024 + 512, b * 1024 + 512);
        for (tile, want) in [((21, 12), 1), ((29, 28), 2), ((6, 33), 3)] {
            let (x, y) = at(tile.0, tile.1);
            assert_eq!(c.nearest(K_SNACK_BAR, x, y).0, want, "from {tile:?}");
        }
    }
}

#[cfg(test)]
mod building_name_tests {
    use super::*;

    /// Issue #110: the four themed kinds take the loaded theme's names (the exe's theme switch), every other kind keeps its
    /// own, and with no theme loaded the table's names stand.
    #[test]
    fn themed_names_follow_the_theme() {
        let names = |t: u8| THEMED_KINDS.map(|k| building_name_in(k, t));
        assert_eq!(names(0), ["Snack Bar", "Tennis Court", "Marina", "Airstrip"]);
        assert_eq!(names(1), ["Snack Bar", "Spa", "Helipad", "Casino"]);
        assert_eq!(names(2), ["Snack Bar", "Swim Club", "Marina", "Theme Park"]);
        assert_eq!(names(3), ["Pub", "Stable", "Church", "Castle"]);
        assert_eq!(names(NO_THEME), ["Snack Bar", "Swim Club", "Marina", "Airstrip"]);
        for t in [0, 1, 2, 3, NO_THEME] {
            assert_eq!(building_name_in(K_CLUBHOUSE, t), "Clubhouse");
            assert_eq!(building_name_in(6, t), "Putting Green");
            assert_eq!(building_name_in(13, t), "Resort Hotel");
            assert_eq!(building_name_in(-1, t), "");
            assert_eq!(building_name_in(99, t), "");
        }
    }

    /// Issue #116: the undo's "Reset to" names the terrain as the theme does (the desert's canyon, desert and rough, not
    /// wetlands, rough and deep rough), and with no theme loaded the table's names stand.
    #[test]
    fn terrain_names_follow_the_theme() {
        let names = |t: u8| [4, 5, 10, 11, 18].map(|ty| terrain_name_in(ty, t));
        assert_eq!(names(1), ["desert", "rough", "brush", "ravine", "canyon"]);
        assert_eq!(names(0), ["rough", "deep rough", "stream", "brush", "wetlands"]);
        assert_eq!(names(3), ["rough", "deep rough", "burn", "gorse", "wetlands"]);
        assert_eq!(names(NO_THEME), ["rough", "deep rough", "ravine", "brush", "wetlands"]);
        for t in [0, 1, 2, 3, NO_THEME] {
            assert_eq!(terrain_name_in(9, t), "pot bunker");
            assert_eq!(terrain_name_in(-1, t), "");
            assert_eq!(terrain_name_in(300, t), "");
        }
    }
}
