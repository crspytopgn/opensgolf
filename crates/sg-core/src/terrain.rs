//! Terrain model. Facts here come from analysis of the original Terrain.dll (see docs/TERRAIN.md). Where the original behaviour is
//! not yet reproduced it is marked APPROXIMATION.
use crate::rng::Rng;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Ids 0..30 are the original's (NUM_TEXTURED_TILES); 31..35 are OUR editor-only ids, see below.
pub const TYPE_COUNT: usize = 36;
/// World units per tile edge (original: 100).
pub const TILE_SIZE: f32 = 100.0;
/// World units per elevation level: Terrain.dll sets a corner to (level x 15.0); the exe never changes that scale
/// (setSplineHeight is not imported).
pub const HEIGHT_STEP: f32 = 15.0;
/// Original ortho near/far: -5000 .. +5000.
pub const DEPTH_RANGE: f32 = 5000.0;

// Tile type ids, in the order the original Terrain constructor registers their names.
// Ids 6, 7, 14, 15, 16, 20, 21 are unnamed in the original (reserved/unused).
pub const TT_TEE: u8 = 0;
pub const TT_PUTTING_GREEN: u8 = 1;
pub const TT_FAIRWAY: u8 = 2;
pub const TT_FIRM_FAIRWAY: u8 = 3;
pub const TT_ROUGH: u8 = 4;
pub const TT_DEEP_ROUGH: u8 = 5;
/// Blended sand bunker (unnamed id 7 in the original, dished like the original).
pub const TT_SAND: u8 = 7;
pub const TT_GRASSY_SAND: u8 = 8;
pub const TT_POT_SAND_BUNKER: u8 = 9;
pub const TT_OVERGROWTH: u8 = 10;
pub const TT_BRUSH: u8 = 11;
pub const TT_ROCK: u8 = 12;
pub const TT_WOODS: u8 = 13;
pub const TT_WATER_SHALLOW: u8 = 17;
pub const TT_MARSH: u8 = 18;
pub const TT_OVERGROWTH2: u8 = 19;
pub const TT_BUILDING: u8 = 22;
pub const TT_WATER_MIDDLE: u8 = 23;
pub const TT_WATER_DEEP: u8 = 24;
pub const TT_WATER_SHALLOW_DESERT: u8 = 25;
pub const TT_TRICKY_GREEN: u8 = 26;
pub const TT_SAND_BUNKER1: u8 = 27;
// NOT original ids. These texture sets ship with the game (Cliff*, Ravine*, FlowerBed*, ZenSand*, GrassBunker*) but the ids and
// rules that use them live in golf.exe, so the editor gives them ids of its own.
pub const TT_CLIFF: u8 = 31;
pub const TT_RAVINE: u8 = 32;
pub const TT_FLOWER_BED: u8 = 33;
pub const TT_ZEN_SAND: u8 = 34;
pub const TT_GRASS_BUNKER: u8 = 35;

const NAMES: [Option<&str>; TYPE_COUNT] = [
    Some("Tee"),
    Some("PuttingGreen"),
    Some("Fairway"),
    Some("FirmFairway"),
    Some("Rough"),
    Some("DeepRough"),
    None,
    None,
    Some("GrassySand"),
    Some("PotSandBunker"),
    Some("Overgrowth"),
    Some("Brush"),
    Some("Rock"),
    Some("Woods"),
    None,
    None,
    None,
    Some("WaterShallow"),
    Some("Marsh"),
    Some("Overgrowth"),
    None,
    None,
    Some("Building"),
    Some("WaterMiddle"),
    Some("WaterDeep"),
    Some("WaterShallowDesert"),
    Some("TrickyGreen"),
    Some("SandBunker1"),
    Some("SandBunker2"),
    Some("SandBunker3"),
    Some("SandBunker4"),
    Some("Cliff"),
    Some("Ravine"),
    Some("FlowerBed"),
    Some("ZenSand"),
    Some("GrassBunker"),
];

/// None for unnamed ids.
pub fn tile_type_name(ty: i32) -> Option<&'static str> {
    if (0..TYPE_COUNT as i32).contains(&ty) {
        NAMES[ty as usize]
    } else {
        None
    }
}

pub fn is_water(ty: i32) -> bool {
    ty == TT_WATER_SHALLOW as i32 || ty == TT_WATER_MIDDLE as i32 || ty == TT_WATER_DEEP as i32 || ty == TT_WATER_SHALLOW_DESERT as i32
}

pub fn is_sand(ty: i32) -> bool {
    ty == TT_SAND as i32 || ty == TT_POT_SAND_BUNKER as i32 || ty == TT_GRASSY_SAND as i32 || ty >= TT_SAND_BUNKER1 as i32
}

/// Texture files for one theme folder (Parkland, Links, Desert, Tropical):
/// `<Name><Set A..E><Variation 0001..0009>.bmp` (files[type][set][variation 0..8], None if missing), 64x64, looked up
/// case-insensitively.
#[derive(Clone, Debug, Default)]
pub struct TextureCatalog {
    pub dir: PathBuf,
    pub files: Vec<Vec<Vec<Option<PathBuf>>>>,
}

impl TextureCatalog {
    pub fn load(theme_dir: &Path) -> Result<TextureCatalog, String> {
        let mut index: HashMap<String, PathBuf> = HashMap::new();
        for p in crate::fsutil::list_dir(theme_dir) {
            if !crate::fsutil::is_dir(&p) {
                if let Some(n) = p.file_name() {
                    index.insert(n.to_string_lossy().to_lowercase(), p.clone());
                }
            }
        }
        if index.is_empty() {
            return Err(format!("cannot read texture folder {}", theme_dir.display()));
        }
        let mut cat = TextureCatalog { dir: theme_dir.to_path_buf(), files: vec![Vec::new(); TYPE_COUNT] };
        let mut found = 0;
        for t in 0..TYPE_COUNT {
            let Some(name) = NAMES[t] else { continue };
            if t == TT_TEE as usize {
                // Terrain.dll's loader (0x1000782d) treats the tees apart: TeeA0001..TeeA0025 are 25 sets of one
                // picture each (the round mark, then the arrows), set k being file k + 1; a tile's variant byte is its set
                for v in 1..=25 {
                    let Some(p) = index.get(&format!("{name}A{v:04}.bmp").to_lowercase()) else { break };
                    cat.files[t].push(vec![Some(p.clone())]);
                    found += 1;
                }
                continue;
            }
            for letter in 'A'..='E' {
                let mut vars = vec![None; 9];
                let mut have = 0;
                for v in 1..=9 {
                    let key = format!("{name}{letter}{v:04}.bmp").to_lowercase();
                    if let Some(p) = index.get(&key) {
                        vars[v - 1] = Some(p.clone());
                        have += 1;
                    }
                }
                if have > 0 {
                    found += have;
                    cat.files[t].push(vars);
                }
            }
        }
        if found == 0 {
            return Err(format!("no terrain textures found in {}", theme_dir.display()));
        }
        Ok(cat)
    }

    /// Best texture for a tile: wraps set/variation into what exists, falls back to similar types.
    pub fn pick(&self, ty: i32, set: i32, variation: i32) -> Option<&PathBuf> {
        // Missing types fall back to something visually close.
        const FALLBACKS: [(u8, u8); 14] = [
            (TT_OVERGROWTH2, TT_OVERGROWTH),
            (TT_WATER_SHALLOW_DESERT, TT_WATER_SHALLOW),
            (TT_TEE, TT_FAIRWAY),
            (TT_TRICKY_GREEN, TT_PUTTING_GREEN),
            (TT_FIRM_FAIRWAY, TT_FAIRWAY),
            (TT_GRASSY_SAND, TT_ROUGH),
            (TT_MARSH, TT_ROUGH),
            (TT_BUILDING, TT_ROCK),
            (TT_OVERGROWTH, TT_BRUSH),
            (TT_BRUSH, TT_ROUGH),
            (TT_WOODS, TT_BRUSH),
            (TT_POT_SAND_BUNKER, TT_GRASSY_SAND),
            (TT_SAND_BUNKER1, TT_POT_SAND_BUNKER),
            (TT_ROUGH, TT_FAIRWAY),
        ];
        let mut ty = ty;
        for _ in 0..6 {
            if ty >= 0 && (ty as usize) < self.files.len() && !self.files[ty as usize].is_empty() {
                let sets = &self.files[ty as usize];
                let vars = &sets[set as usize % sets.len()];
                if let Some(p) = &vars[variation as usize % vars.len()] {
                    return Some(p);
                }
                if let Some(p) = vars.iter().flatten().next() {
                    return Some(p); // variation missing: use the first that exists
                }
            }
            match FALLBACKS.iter().rfind(|f| f.0 as i32 == ty) {
                Some(f) => ty = f.1 as i32,
                None => break,
            }
        }
        None
    }
}

/// `<Theme>Lighting.txt` (Terrain.dll 0x10006dd0, the file picked by theme at 0x10003980): the line after "#AMBIENT", then
/// the one after "#DIFFUSE", then the one after "#SPECULAR", each three numbers 0..255 divided by 255, set as light 0's
/// ambient, diffuse and specular colours. The "#HIGHLIGHT" block after them is never read, by the renderer or the exe.
/// Light 0 is directional (`light_direction`), the material keeps OpenGL's defaults (ambient 0.2, diffuse 0.8) except a
/// white specular with shininess 13, colour material is off and textures modulate the lit colour (the renderer's
/// glTexEnvi call passes the texture target where GL_TEXTURE_ENV belongs, so it is refused and modulation stays): see
/// `Lighting::shade`.
#[derive(Clone, Copy, Debug)]
pub struct Lighting {
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub specular: [f32; 3],
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting { ambient: [0.78; 3], diffuse: [0.94; 3], specular: [1.0; 3] }
    }
}

impl Lighting {
    /// OpenGL's fixed-function colour at a vertex with eye-space unit normal `n`, before the texture: the global ambient
    /// (0.2) and the light's ambient times the material ambient (0.2), the light's diffuse times the material diffuse (0.8)
    /// times n.l, and where n.l > 0 the light's specular times (n.h)^13 with h halfway between l and the viewer at infinity
    /// (0, 0, 1); clamped to 1.
    pub fn shade(&self, n: [f32; 3]) -> [f32; 3] {
        let l = light_direction();
        let d = n[0] * l[0] + n[1] * l[1] + n[2] * l[2];
        let hv = [l[0], l[1], l[2] + 1.0];
        let hl = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
        let nh = ((n[0] * hv[0] + n[1] * hv[1] + n[2] * hv[2]) / hl).max(0.0);
        let mut out = [0.0; 3];
        for k in 0..3 {
            let mut c = 0.2 * 0.2 + 0.2 * self.ambient[k];
            if d > 0.0 {
                c += 0.8 * self.diffuse[k] * d + self.specular[k] * nh.powi(13);
            }
            out[k] = c.min(1.0);
        }
        out
    }
}

/// Light 0's direction in eye space (Terrain.dll 0x10007155..0x10007201, and the same at 0x100035fd): (-0.5, 0.1, -1)
/// turned 40 degrees about x, then 45 degrees about y, then normalised; it is given while the modelview matrix is the
/// identity (the renderer pushes and pops its view around each frame), so it stays fixed to the screen whatever the view.
pub fn light_direction() -> [f32; 3] {
    let (s, c) = 40f32.to_radians().sin_cos();
    let (x, y, z) = (-0.5f32, 0.1f32, -1.0f32);
    let (y, z) = (c * y - s * z, s * y + c * z);
    let (s, c) = 45f32.to_radians().sin_cos();
    let (x, z) = (c * x + s * z, -s * x + c * z);
    let l = (x * x + y * y + z * z).sqrt();
    [x / l, y / l, z / l]
}

pub fn parse_lighting(text: &str) -> Lighting {
    let mut out = Lighting::default();
    let grab = |tag: &str, dst: &mut [f32; 3]| {
        if let Some(p) = text.find(tag) {
            let v: Vec<i32> = text[p + tag.len()..].split_whitespace().take(3).map_while(|t| t.parse().ok()).collect();
            if v.len() == 3 {
                *dst = [v[0] as f32 / 255.0, v[1] as f32 / 255.0, v[2] as f32 / 255.0];
            }
        }
    };
    grab("#AMBIENT", &mut out.ambient);
    grab("#DIFFUSE", &mut out.diffuse);
    grab("#SPECULAR", &mut out.specular);
    out
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Terrain {
    pub w: i32,
    pub h: i32,
    /// Per tile, w*h.
    pub ty: Vec<u8>,
    pub variation: Vec<u8>,
    pub set: Vec<u8>,
    /// (w+1)*(h+1) corner elevation levels.
    pub corner: Vec<i8>,
    /// Per tile: 0 none, 1 gravel path, 2 paved path (our own overlay model).
    pub path_kind: Vec<u8>,
    /// Retaining walls: one flag per tile edge (bit 0 north = -z, 1 east, 2 south, 3 west). Terrain.dll's Tile keeps a flag byte
    /// per direction (Tile::getWall/setWall, Tile+0x234 + side); golf.exe decides where they go (0x449540) and the DLL draws
    /// them between the two tiles' own corners (0x1000f7f0, see `tile_corner`). Edits keep the two tiles that share an edge in
    /// step.
    pub wall_mask: Vec<u8>,
    /// Desert theme: shallow water uses the WaterShallowDesert textures.
    pub desert: bool,
    /// Demo walking route, x,z pairs in world units (tee to green).
    pub path: Vec<f32>,
    /// Tile of the demo clubhouse footprint centre, -1 if none.
    pub clubhouse_x: i32,
    pub clubhouse_y: i32,
    /// Clubhouse footprint edge in tiles when it is even: the sprite then stands on the corner between the middle tiles, half a
    /// tile on from (clubhouse_x, clubhouse_y). 0 for the demo course's odd footprint.
    pub clubhouse_size: i32,
    /// The view's quarter turn (0..3), which turns the sand trap pictures (see `texture_type_for`).
    #[serde(skip)]
    pub sand_phase: i32,
    /// The free base set's water: one look in every depth, so all water blends as one surface and only its edge against
    /// land takes the border pieces (in the shallow water's textures, which carry the free set's shore). Off with the
    /// original's textures, which are drawn exactly as Terrain.dll draws them.
    #[serde(skip)]
    pub water_one: bool,
    /// The Shore corners extra (#250): water tiles where a shore ends, turns or closes into a notch draw their shore from
    /// the distance to the land (`shore_mask`, `shore_picture`), where the original's pieces leave open water.
    #[serde(skip)]
    pub shore_corners: bool,
    /// The Curved ground extra (`crate::curves`): the ground's borders are curved, for what is drawn by its type.
    #[serde(skip)]
    pub curved: bool,
    /// With Curved ground, the tiles whose height steps inside them (`crate::steps`).
    #[serde(skip)]
    pub steps: std::collections::HashMap<usize, crate::steps::Step>,
    /// Each tile's own corner levels (north-west, north-east, south-west, south-east), as Terrain.dll keeps them: its vertex
    /// array is 3W x 3H, so tiles share no vertices, and golf.exe raises each tile's corners to the course's corner as the
    /// ground uses it (0x449540: `elevateCorner` (level - 3) times per corner from 0x40bfe0, water left at sea level), so a
    /// flattened tile steps away from its neighbours and the step is closed by a retaining wall. Empty: the shared corners.
    #[serde(skip)]
    pub tile_corner: Vec<[i8; 4]>,
    /// Vertex normals from the tile's own triangles only, as the port shaded the ground before issue #112 (kept for Enhanced
    /// graphics, whose look is tuned to it); off, they take the neighbours' triangles too, as Terrain.dll does
    /// (`vertex_normals`).
    #[serde(skip)]
    pub own_tile_normals: bool,
    /// Per tile, the kind of the building whose lot keeps open ground (a putting green's green, a driving range's rough:
    /// `Land::lots_to`), 0 elsewhere; not saved. With "Fix original bugs" a lot keeps its border against
    /// the same ground painted beside it (`tile_relation`, #128, #139). Empty: none.
    #[serde(skip)]
    pub lot: Vec<u8>,
    /// Per corner, the highest corner level within `PEAK_REACH` tiles, on a map whose hills may stand taller than the
    /// original's (`refresh_peaks`; empty otherwise and until then); not saved. The shading eases the slopes round a
    /// tall hill by it (`soften_tall`).
    #[serde(skip)]
    pub peak: Vec<i8>,
}

/// The highest corner level the land keeps when it is copied into the terrain (`Land::write_area`, `Land::to_terrain`):
/// room for the Giant map's tall hills (`TALL_TOP`).
pub const MAX_LEVEL: i32 = TALL_TOP;
/// The Elevation tools' top on a Giant map (crate::mapsize::GIANT and up): level 50, the exe's 53, instead of 10. The
/// original's size and the Large and Huge maps keep the original's 10 (docs/PLAYING.md, "Course size").
pub const TALL_TOP: i32 = 50;
/// The Area tool's slope round a hill above the original's heights, in levels a tile (`Terrain::spread_tall`): steep, so
/// a +50 peak stands on a foot about 12 tiles out each way (a small, sharp mountain, not a wide mound).
pub const TALL_SLOPE: f32 = 5.0;
/// The exe's corner heights: sea level 3 (our 0), the Elevation tools' range 3..=13, and the cap on a lowered corner of a
/// property that is not hilly (the byte at 0x571ff6 + 46 * site, the relief, is not 2).
pub const EXE_SEA: i32 = 3;
pub const EXE_LOW: i32 = 3;
pub const EXE_HIGH: i32 = 13;
pub const EXE_LOW_CAP: i32 = 10;
/// The Area tool's kernel (0x4c2f68, 5 x 5 shorts): row = x offset + 2, column = y offset + 2. Not symmetric.
pub const AREA_KERNEL: [[i32; 5]; 5] = [[6, 4, 3, 4, 6], [4, 2, 1, 2, 4], [3, 1, 0, 1, 3], [4, 2, 1, 2, 3], [6, 4, 3, 4, 6]];

/// How far round a corner `Terrain::peak` looks, in tiles.
pub const PEAK_REACH: i32 = 6;

/// The Elevation tools' highest exe height on a map `w` tiles wide: 13 (level 10), or 53 (level 50) on a Giant map.
pub fn exe_high_for(w: i32) -> i32 {
    if w >= crate::mapsize::GIANT {
        EXE_SEA + TALL_TOP
    } else {
        EXE_HIGH
    }
}

const DX4: [i32; 4] = [0, 1, 0, -1];
const DY4: [i32; 4] = [-1, 0, 1, 0];

impl Terrain {
    /// The type of ground at `n` x `n` points of every tile, row by row: each tile's own, or with Curved ground what is
    /// drawn at the point.
    pub fn type_map(&self, n: usize) -> Vec<u8> {
        let (w, h) = (self.w.max(1) as usize, self.h.max(1) as usize);
        if self.curved {
            return crate::curves::type_map(|x, y| self.inside(x, y).then(|| self.ty[self.tile_index(x, y)]), w, h, n);
        }
        let t = |x: usize, y: usize| if self.inside(x as i32, y as i32) { self.ty[self.tile_index(x as i32, y as i32)] } else { 20 };
        (0..w * h * n * n).map(|k| t(k % (w * n) / n, k / (w * n) / n)).collect()
    }

    pub fn corner_at(&self, x: i32, y: i32) -> i32 {
        self.corner[(y * (self.w + 1) + x) as usize] as i32
    }
    pub fn tile_index(&self, x: i32, y: i32) -> usize {
        (y * self.w + x) as usize
    }
    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }
    pub fn type_at(&self, x: i32, y: i32) -> i32 {
        if self.inside(x, y) {
            self.ty[self.tile_index(x, y)] as i32
        } else {
            -1
        }
    }
    pub fn path_at(&self, x: i32, y: i32) -> i32 {
        if !self.inside(x, y) || self.path_kind.is_empty() {
            0
        } else {
            self.path_kind[self.tile_index(x, y)] as i32
        }
    }
    pub fn wall_at(&self, x: i32, y: i32, dir: i32) -> bool {
        self.inside(x, y) && !self.wall_mask.is_empty() && (self.wall_mask[self.tile_index(x, y)] >> dir) & 1 != 0
    }

    /// A tile's corner levels (north-west, north-east, south-west, south-east): its own (`tile_corner`) when the course has
    /// set them, else the shared corners.
    pub fn tile_levels(&self, x: i32, y: i32) -> [i32; 4] {
        if self.inside(x, y) && self.tile_corner.len() == self.ty.len() {
            return self.tile_corner[self.tile_index(x, y)].map(|v| v as i32);
        }
        [self.corner_at(x, y), self.corner_at(x + 1, y), self.corner_at(x, y + 1), self.corner_at(x + 1, y + 1)]
    }

    /// The heights of a tile's 3 x 3 vertex patch ([row along z][column along x]): its corners, the edge midpoints and the
    /// centre between them, sand (type 7) dished 13 units like Terrain.dll's `Tile::m1203` (see TERRAIN.md).
    pub fn patch_heights(&self, tx: i32, ty: i32) -> [[f32; 3]; 3] {
        let l = self.tile_levels(tx, ty);
        let c = [[l[0] as f32 * HEIGHT_STEP, l[1] as f32 * HEIGHT_STEP], [l[2] as f32 * HEIGHT_STEP, l[3] as f32 * HEIGHT_STEP]];
        let mut hgt = [[0f32; 3]; 3];
        for (j, row) in hgt.iter_mut().enumerate() {
            for (i, h) in row.iter_mut().enumerate() {
                let (fx, fy) = (i as f32 * 0.5, j as f32 * 0.5);
                *h = (c[0][0] * (1.0 - fx) + c[0][1] * fx) * (1.0 - fy) + (c[1][0] * (1.0 - fx) + c[1][1] * fx) * fy;
            }
        }
        if self.type_at(tx, ty) == 7 {
            let dish = 13.0;
            hgt[1][1] -= dish;
            let sand = |dx: i32, dy: i32| self.type_at(tx + dx, ty + dy) == 7;
            if sand(0, -1) {
                hgt[0][1] -= dish;
            }
            if sand(0, 1) {
                hgt[2][1] -= dish;
            }
            if sand(-1, 0) {
                hgt[1][0] -= dish;
            }
            if sand(1, 0) {
                hgt[1][2] -= dish;
            }
            if sand(0, -1) && sand(-1, 0) && sand(-1, -1) {
                hgt[0][0] -= dish;
            }
            if sand(0, -1) && sand(1, 0) && sand(1, -1) {
                hgt[0][2] -= dish;
            }
            if sand(0, 1) && sand(-1, 0) && sand(-1, 1) {
                hgt[2][0] -= dish;
            }
            if sand(0, 1) && sand(1, 0) && sand(1, 1) {
                hgt[2][2] -= dish;
            }
        }
        hgt
    }

    /// World position of a tile centre.
    pub fn tile_centre(&self, tx: i32, ty: i32) -> (f32, f32) {
        (
            tx as f32 * TILE_SIZE - self.w as f32 * TILE_SIZE * 0.5 + TILE_SIZE * 0.5,
            ty as f32 * TILE_SIZE - self.h as f32 * TILE_SIZE * 0.5 + TILE_SIZE * 0.5,
        )
    }
    /// Tile under a world position (may be outside the map).
    pub fn tile_of(&self, wx: f32, wz: f32) -> (i32, i32) {
        (
            ((wx + self.w as f32 * TILE_SIZE * 0.5) / TILE_SIZE).floor() as i32,
            ((wz + self.h as f32 * TILE_SIZE * 0.5) / TILE_SIZE).floor() as i32,
        )
    }
    /// Nearest tile corner to a world position.
    pub fn corner_of(&self, wx: f32, wz: f32) -> (i32, i32) {
        (
            ((wx + self.w as f32 * TILE_SIZE * 0.5) / TILE_SIZE).round() as i32,
            ((wz + self.h as f32 * TILE_SIZE * 0.5) / TILE_SIZE).round() as i32,
        )
    }

    /// Ground height at a world position (bilinear between corner elevations; ignores sand dishing).
    pub fn height_at(&self, wx: f32, wz: f32) -> f32 {
        let mut fx = (wx + self.w as f32 * TILE_SIZE * 0.5) / TILE_SIZE;
        let mut fz = (wz + self.h as f32 * TILE_SIZE * 0.5) / TILE_SIZE;
        fx = fx.clamp(0.0, self.w as f32 - 0.001);
        fz = fz.clamp(0.0, self.h as f32 - 0.001);
        let (x, y) = (fx as i32, fz as i32);
        let (u, v) = (fx - x as f32, fz - y as f32);
        if let Some(s) = self.steps.get(&self.tile_index(x, y)) {
            return s.height(u, v);
        }
        let c = self.tile_levels(x, y).map(|l| l as f32);
        let a = c[0] * (1.0 - u) + c[1] * u;
        let b = c[2] * (1.0 - u) + c[3] * u;
        (a * (1.0 - v) + b * v) * HEIGHT_STEP
    }

    /// Tile type under a world position, -1 off the map.
    pub fn type_at_world(&self, wx: f32, wz: f32) -> i32 {
        let (x, y) = self.tile_of(wx, wz);
        self.type_at(x, y)
    }

    /// Editing. Water depth is the tile's variation byte (0 shallow, 1 middle, 2 deep) as in the original.
    pub fn paint(&mut self, x: i32, y: i32, ty: i32, vbyte: i32) {
        if !self.inside(x, y) {
            return;
        }
        let i = self.tile_index(x, y);
        self.ty[i] = ty as u8;
        self.variation[i] = vbyte as u8;
        // stable random look
        let h = (x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663) ^ (ty as u32).wrapping_mul(83492791);
        self.set[i] = ((h >> 7) % 5) as u8;
    }

    /// The kind of the building whose lot tile (x, y) is part of (`lot`), 0 for none.
    pub fn lot_at(&self, x: i32, y: i32) -> u8 {
        if self.inside(x, y) {
            self.lot.get(self.tile_index(x, y)).copied().unwrap_or(0)
        } else {
            0
        }
    }

    /// Whether tile (x, y) is part of a putting green's lot.
    pub fn on_putting_green(&self, x: i32, y: i32) -> bool {
        self.lot_at(x, y) == crate::land::K_PUTTING_GREEN as u8
    }

    pub fn set_wall(&mut self, x: i32, y: i32, dir: i32, on: bool) {
        if !self.inside(x, y) {
            return;
        }
        if self.wall_mask.len() != self.ty.len() {
            self.wall_mask = vec![0; self.ty.len()];
        }
        let mut set = |tx: i32, ty: i32, d: i32| {
            if !self.inside(tx, ty) {
                return;
            }
            let i = self.tile_index(tx, ty);
            let m = &mut self.wall_mask[i];
            *m = if on { *m | (1 << d) } else { *m & !(1 << d) };
        };
        set(x, y, dir);
        set(x + DX4[dir as usize], y + DY4[dir as usize], (dir + 2) & 3);
    }

    /// Raises (+) or lowers (-) one corner by `delta` levels, within 0..=10 (the exe's heights 3..13; 0..=50 on a Giant
    /// map, `exe_high_for`). Nothing spreads to
    /// the neighbours: the exe's elevation edits change only the corners they name (see `edit_elevation`), and a step
    /// between two corners is drawn as a wall. Scripted runs and the keyboard's round brush use this.
    pub fn raise_corner(&mut self, cx: i32, cy: i32, delta: i32) {
        if cx < 0 || cy < 0 || cx > self.w || cy > self.h {
            return;
        }
        let i = (cy * (self.w + 1) + cx) as usize;
        self.corner[i] = (self.corner[i] as i32 + delta).clamp(EXE_LOW - EXE_SEA, exe_high_for(self.w) - EXE_SEA) as i8;
    }

    /// The Elevation panel's edits (raise 0x41db46, lower 0x41d997) on corner (cx, cy), the exe's vertex (cx, cy - 1); the
    /// exe's heights are ours plus 3. `tool` 0 changes the corner by one, raising up to 13 and lowering down to 3, but on a
    /// property that is not hilly a lowered corner is also capped at 10. `tool` 1 works on the 2 x 2 block (cx..cx+1,
    /// cy-1..cy) instead: raising adds one to its lowest corners while that is below 13, lowering takes one off its highest
    /// while that is above 3. `tool` 2 is tool 0 followed by a pass over the 5 x 5 corners round it (0x406f20, 0x406f90):
    /// with c the centre's new height and k from `AREA_KERNEL`, raising adds one to every corner below c - k, lowering takes
    /// one off every corner above c + k (no limits there). Nothing else moves. On a Giant map the top is 53 instead of 13
    /// (`exe_high_for`); the lowering cap off hilly land stays.
    pub fn edit_elevation(&mut self, tool: i32, cx: i32, cy: i32, raise: bool, hilly: bool) {
        let w = self.w;
        let high = exe_high_for(w);
        let h = self.h;
        let ok = |x: i32, y: i32| x >= 0 && y >= 0 && x <= w && y <= h;
        let at = |t: &Terrain, x: i32, y: i32| t.corner[(y * (w + 1) + x) as usize] as i32 + EXE_SEA;
        let set = |t: &mut Terrain, x: i32, y: i32, v: i32| t.corner[(y * (w + 1) + x) as usize] = (v - EXE_SEA) as i8;
        if tool == 1 {
            let block: Vec<(i32, i32)> =
                [(cx, cy - 1), (cx + 1, cy - 1), (cx, cy), (cx + 1, cy)].into_iter().filter(|&(x, y)| ok(x, y)).collect();
            if raise {
                let m = block.iter().map(|&(x, y)| at(self, x, y)).fold(99, i32::min);
                for &(x, y) in &block {
                    if at(self, x, y) == m && m < high {
                        set(self, x, y, m + 1);
                    }
                }
            } else {
                let m = block.iter().map(|&(x, y)| at(self, x, y)).fold(0, i32::max);
                for &(x, y) in &block {
                    if at(self, x, y) == m && m > EXE_LOW {
                        set(self, x, y, m - 1);
                    }
                }
            }
            return;
        }
        if !ok(cx, cy) {
            return;
        }
        let v = at(self, cx, cy);
        // the cap applies to the original's heights; a Giant map's taller corner just steps down
        let top = if raise || hilly || v > EXE_HIGH { high } else { EXE_LOW_CAP };
        let c = (v + if raise { 1 } else { -1 }).clamp(EXE_LOW, top);
        set(self, cx, cy, c);
        if tool == 2 {
            for (i, row) in AREA_KERNEL.iter().enumerate() {
                for (j, &k) in row.iter().enumerate() {
                    let (x, y) = (cx + i as i32 - 2, cy + j as i32 - 2);
                    if !ok(x, y) {
                        continue;
                    }
                    let h = at(self, x, y);
                    if raise && h < c - k {
                        set(self, x, y, h + 1);
                    } else if !raise && h > c + k {
                        set(self, x, y, h - 1);
                    }
                }
            }
            if high > EXE_HIGH {
                self.spread_tall(cx, cy, c, raise);
            }
        }
    }

    /// Fills `peak` (on a map whose hills may stand taller than the original's; cleared on any other): each corner's
    /// highest neighbour within `PEAK_REACH` tiles each way.
    pub fn refresh_peaks(&mut self) {
        self.peak.clear();
        if exe_high_for(self.w) <= EXE_HIGH || self.corner.len() != ((self.w + 1) * (self.h + 1)) as usize {
            return;
        }
        let (cw, ch) = ((self.w + 1) as usize, (self.h + 1) as usize);
        let r = PEAK_REACH as usize;
        let mut rows = vec![0i8; cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                let (a, b) = (x.saturating_sub(r), (x + r).min(cw - 1));
                rows[y * cw + x] = (a..=b).map(|i| self.corner[y * cw + i]).max().unwrap_or(0);
            }
        }
        self.peak = vec![0i8; cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                let (a, b) = (y.saturating_sub(r), (y + r).min(ch - 1));
                self.peak[y * cw + x] = (a..=b).map(|j| rows[j * cw + x]).max().unwrap_or(0);
            }
        }
    }

    /// `peak` at a point of the corner grid (corner units), bilinear; 0 when it is empty.
    pub fn peak_at(&self, x: f32, y: f32) -> f32 {
        if self.peak.is_empty() {
            return 0.0;
        }
        let cw = (self.w + 1) as usize;
        let (x0, y0) = ((x.floor().max(0.0) as usize).min(self.w as usize), (y.floor().max(0.0) as usize).min(self.h as usize));
        let (x1, y1) = ((x0 + 1).min(self.w as usize), (y0 + 1).min(self.h as usize));
        let (u, v) = ((x - x0 as f32).clamp(0.0, 1.0), (y - y0 as f32).clamp(0.0, 1.0));
        let p = |i: usize, j: usize| self.peak[j * cw + i] as f32;
        let a = p(x0, y0) + (p(x1, y0) - p(x0, y0)) * u;
        let b = p(x0, y1) + (p(x1, y1) - p(x0, y1)) * u;
        a + (b - a) * v
    }

    /// The Area tool past the original's heights (a Giant map, `exe_high_for`): beyond the 5 x 5 kernel the land follows
    /// in a round slope of `TALL_SLOPE` levels a tile, so a tall hill grows as a smooth cone instead of a spike with a cliff
    /// round it. Raising takes along the corners below c - k (k = slope x distance) only once the centre c is above the
    /// original's top (13); lowering takes down only corners above 13 that stand over c + k. Ground within the original's
    /// heights is never touched, so the tool works as the exe's there.
    fn spread_tall(&mut self, cx: i32, cy: i32, c: i32, raise: bool) {
        if raise && c <= EXE_HIGH {
            return;
        }
        let w = self.w;
        let top = exe_high_for(w);
        let reach = ((top - EXE_LOW) as f32 / TALL_SLOPE).ceil() as i32 + 3;
        for x in (cx - reach).max(0)..=(cx + reach).min(w) {
            for y in (cy - reach).max(0)..=(cy + reach).min(self.h) {
                let (dx, dy) = (x - cx, y - cy);
                if dx.abs() <= 2 && dy.abs() <= 2 {
                    continue;
                }
                // carried on from the kernel's rim (3 levels at 2 tiles) at the slope, so there is no step at its edge
                let k = (3.0 + TALL_SLOPE * (((dx * dx + dy * dy) as f32).sqrt() - 2.0)).round() as i32;
                let i = (y * (w + 1) + x) as usize;
                let h = self.corner[i] as i32 + EXE_SEA;
                if raise && h < c - k {
                    self.corner[i] = (h + 1 - EXE_SEA) as i8;
                } else if !raise && h > EXE_HIGH && h > c + k {
                    self.corner[i] = (h - 1 - EXE_SEA) as i8;
                }
            }
        }
    }

    /// Sets the tile's four corners to their average level (scripted painting of water, greens, tees, buildings; the
    /// port's own tooling).
    pub fn flatten_tile(&mut self, x: i32, y: i32) {
        if !self.inside(x, y) {
            return;
        }
        let mut sum = 0;
        for j in 0..2 {
            for i in 0..2 {
                sum += self.corner_at(x + i, y + j);
            }
        }
        let level = ((sum + 2) / 4) as i8;
        for j in 0..2 {
            for i in 0..2 {
                self.corner[((y + j) * (self.w + 1) + x + i) as usize] = level;
            }
        }
    }

    /// Course file: a small text format, see docs/GAMELOGIC.md.
    pub fn to_course_text(&self) -> String {
        use std::fmt::Write;
        let mut f = String::new();
        let _ = write!(f, "SGCOURSE 1\n{} {}\n", self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = self.tile_index(x, y);
                let _ = write!(f, "{},{},{} ", self.ty[i], self.variation[i], self.set[i]);
            }
            f.push('\n');
        }
        for y in 0..=self.h {
            for x in 0..=self.w {
                let _ = write!(f, "{} ", self.corner_at(x, y));
            }
            f.push('\n');
        }
        if self.path_kind.iter().any(|&k| k != 0) {
            f.push_str("PATHS\n");
            for y in 0..self.h {
                for x in 0..self.w {
                    let _ = write!(f, "{}", self.path_at(x, y));
                }
                f.push('\n');
            }
        }
        if self.wall_mask.iter().any(|&m| m != 0) {
            f.push_str("WALLS\n");
            for y in 0..self.h {
                for x in 0..self.w {
                    let _ = write!(f, "{:X}", self.wall_mask[self.tile_index(x, y)] & 15);
                }
                f.push('\n');
            }
        }
        f
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        if crate::fsutil::write_file(file, self.to_course_text().as_bytes()) {
            Ok(())
        } else {
            Err(format!("cannot write {}", file.display()))
        }
    }

    /// Parses a course file. The golfers' route, the clubhouse and the desert flag are scenery of the demo, not part of the course
    /// file, so they are taken over from `prev`.
    pub fn from_course_text(text: &str, prev: &Terrain) -> Option<Terrain> {
        let mut tok = text.split_whitespace();
        if tok.next()? != "SGCOURSE" || tok.next()?.parse::<i32>().ok()? != 1 {
            return None;
        }
        let w: i32 = tok.next()?.parse().ok()?;
        let h: i32 = tok.next()?.parse().ok()?;
        if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
            return None;
        }
        let n = (w * h) as usize;
        let mut t = Terrain { w, h, ty: vec![0; n], variation: vec![0; n], set: vec![0; n], ..Default::default() };
        t.corner = vec![0; ((w + 1) * (h + 1)) as usize];
        for i in 0..n {
            let mut f = tok.next()?.split(',').map(crate::formats::atoi);
            t.ty[i] = f.next()? as u8;
            t.variation[i] = f.next()? as u8;
            t.set[i] = f.next()? as u8;
        }
        for c in t.corner.iter_mut() {
            *c = tok.next()?.parse::<i32>().ok()? as i8;
        }
        t.path_kind = vec![0; n];
        t.wall_mask = vec![0; n];
        // Optional sections: PATHS, WALLS (one row of digits per tile row).
        while let Some(word) = tok.next() {
            let paths = word == "PATHS";
            if !paths && word != "WALLS" {
                break;
            }
            for y in 0..h {
                let row = tok.next()?.as_bytes();
                if (row.len() as i32) < w {
                    return None;
                }
                for x in 0..w {
                    let v = (row[x as usize] as char).to_digit(16).unwrap_or(0) as u8;
                    let i = (y * w + x) as usize;
                    if paths {
                        t.path_kind[i] = v.min(2);
                    } else {
                        t.wall_mask[i] = v;
                    }
                }
            }
        }
        t.path = prev.path.clone();
        t.clubhouse_x = prev.clubhouse_x;
        t.clubhouse_y = prev.clubhouse_y;
        t.clubhouse_size = prev.clubhouse_size;
        t.desert = prev.desert;
        Some(t)
    }

    pub fn load(file: &Path, prev: &Terrain) -> Result<Terrain, String> {
        let text = crate::fsutil::read_text(file).ok_or_else(|| format!("cannot read {}", file.display()))?;
        Terrain::from_course_text(&text, prev).ok_or_else(|| format!("bad course file {}", file.display()))
    }

    /// A made-up demonstration course (tee, winding fairway, green, bunkers, pond, woods).
    pub fn demo_course(w: i32, h: i32, seed: u32) -> Terrain {
        let n = (w * h) as usize;
        let mut t = Terrain {
            w,
            h,
            ty: vec![TT_ROUGH; n],
            variation: vec![0; n],
            set: vec![0; n],
            corner: vec![0; ((w + 1) * (h + 1)) as usize],
            path_kind: vec![0; n],
            clubhouse_x: -1,
            clubhouse_y: -1,
            clubhouse_size: 0,
            sand_phase: 0,
            water_one: false,
            shore_corners: false,
            curved: false,
            steps: Default::default(),
            ..Default::default()
        };
        let mut rng = Rng::new(if seed != 0 { seed } else { 1 });
        let (wf, hf) = (w as f32, h as f32);
        let disc = |t: &mut Terrain, cx: f32, cy: f32, rx: f32, ry: f32, ty: u8, only_rough: bool| {
            for y in 0..h {
                for x in 0..w {
                    let dx = (x as f32 + 0.5 - cx) / rx;
                    let dy = (y as f32 + 0.5 - cy) / ry;
                    let i = (y * w + x) as usize;
                    if dx * dx + dy * dy <= 1.0 && (!only_rough || t.ty[i] == TT_ROUGH || t.ty[i] == TT_DEEP_ROUGH) {
                        t.ty[i] = ty;
                    }
                }
            }
        };
        // Outer deep rough, then scattered woods and brush.
        for y in 0..h {
            for x in 0..w {
                let edge = x.min(y).min(w - 1 - x).min(h - 1 - y);
                if edge < 2 {
                    t.ty[(y * w + x) as usize] = TT_DEEP_ROUGH;
                }
            }
        }
        for _ in 0..(w * h / 14) {
            let cx = rng.range(w) as f32;
            let cy = rng.range(h) as f32;
            let r = 1.0 + rng.unit() * 2.2;
            let ty = if rng.range(3) == 0 {
                TT_BRUSH
            } else if rng.range(3) == 0 {
                TT_ROCK
            } else {
                TT_WOODS
            };
            disc(&mut t, cx, cy, r, r, ty, true);
        }
        // Fairway along a curve from tee (bottom-left) to green (top-right).
        let (sx, sy, ex, ey) = (5.0f32, (h - 6) as f32, (w - 7) as f32, 6.0f32);
        let curve = |s: f32| (sx + (ex - sx) * s + (s * 3.14159f32 * 1.4).sin() * hf * 0.14, sy + (ey - sy) * s);
        for step in 0..=200 {
            let (cx, cy) = curve(step as f32 / 200.0);
            disc(&mut t, cx, cy, 3.4, 3.4, TT_ROUGH, false);
        }
        for step in 0..=200 {
            let (cx, cy) = curve(step as f32 / 200.0);
            disc(&mut t, cx, cy, 2.3, 2.3, TT_FAIRWAY, false);
            if step % 5 == 0 {
                t.path.push(cx * TILE_SIZE - wf * TILE_SIZE * 0.5);
                t.path.push(cy * TILE_SIZE - hf * TILE_SIZE * 0.5);
            }
            if step % 4 == 0 {
                disc(&mut t, cx, cy, 1.0, 1.0, TT_FIRM_FAIRWAY, false);
            }
        }
        let gcx = ex + (3.14159f32 * 1.4).sin() * hf * 0.14;
        let gcy = ey;
        disc(&mut t, gcx, gcy, 4.6, 4.6, TT_FIRM_FAIRWAY, false);
        disc(&mut t, gcx, gcy, 3.2, 3.2, TT_PUTTING_GREEN, false);
        disc(&mut t, sx, sy, 2.2, 1.6, TT_TEE, false);
        // Clubhouse lot beside the tee: a 5x5 block of Building tiles.
        t.clubhouse_x = sx as i32 + 6;
        t.clubhouse_y = sy as i32 - 3;
        for y in t.clubhouse_y - 2..=t.clubhouse_y + 2 {
            for x in t.clubhouse_x - 2..=t.clubhouse_x + 2 {
                if t.inside(x, y) {
                    let i = t.tile_index(x, y);
                    t.ty[i] = TT_BUILDING;
                }
            }
        }
        // Bunkers beside the green and mid fairway, a pond to one side.
        disc(&mut t, gcx - 4.5, gcy + 2.5, 1.9, 1.3, TT_POT_SAND_BUNKER, false);
        disc(&mut t, gcx + 3.2, gcy + 3.6, 1.6, 1.6, TT_POT_SAND_BUNKER, false);
        disc(&mut t, wf * 0.5 + 3.0, hf * 0.5 - 1.0, 1.7, 1.2, TT_POT_SAND_BUNKER, false);
        disc(&mut t, wf * 0.5 - 2.0, hf * 0.5 + 6.0, 2.3, 1.5, TT_SAND, true); // blended sand bunker (type 7), dished
        let (pcx, pcy) = (wf * 0.30, hf * 0.38);
        disc(&mut t, pcx, pcy, 5.5, 4.2, TT_WATER_SHALLOW, false);
        disc(&mut t, pcx, pcy, 4.2, 3.0, TT_WATER_MIDDLE, false);
        disc(&mut t, pcx, pcy, 2.4, 1.6, TT_WATER_DEEP, false);
        for i in 0..n {
            // Sets A..E are alternative looks of the same terrain, chosen at random per tile (as the original does).
            t.set[i] = rng.range(5) as u8;
            t.variation[i] = 0;
            if t.ty[i] == TT_TEE {
                t.variation[i] = rng.range(5) as u8; // tees use this byte as their set
            }
            // Water is one type; its depth is the tile's variation byte (1 = middle, 2 = deep).
            if t.ty[i] == TT_WATER_MIDDLE {
                t.ty[i] = TT_WATER_SHALLOW;
                t.variation[i] = 1;
            } else if t.ty[i] == TT_WATER_DEEP {
                t.ty[i] = TT_WATER_SHALLOW;
                t.variation[i] = 2;
            }
        }
        // Gentle hills, flattened under water and greens.
        let p1 = rng.unit() * 6.28;
        let p2 = rng.unit() * 6.28;
        for y in 0..=h {
            for x in 0..=w {
                let v =
                    3.2f32 * (x as f32 * 0.17 + p1).sin() + 2.6f32 * (y as f32 * 0.13 + p2).cos() + 2.0f32 * ((x + y) as f32 * 0.09).sin();
                t.corner[(y * (w + 1) + x) as usize] = ((v + 5.0).round() as i32).clamp(0, 12) as i8;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let ty = t.ty[(y * w + x) as usize];
                let flat = ty == TT_WATER_SHALLOW
                    || ty == TT_WATER_MIDDLE
                    || ty == TT_WATER_DEEP
                    || ty == TT_PUTTING_GREEN
                    || ty == TT_TEE
                    || ty == TT_BUILDING;
                if !flat {
                    continue;
                }
                let level = if ty == TT_PUTTING_GREEN || ty == TT_TEE {
                    6
                } else if ty == TT_BUILDING {
                    5
                } else {
                    1
                };
                for dy in 0..=1 {
                    for dx in 0..=1 {
                        t.corner[((y + dy) * (w + 1) + (x + dx)) as usize] = level;
                    }
                }
            }
        }
        t
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
}

/// One of the 8 triangles of a tile (2 per 50x50 quadrant of the 3x3 patch). Each triangle carries its own texture: the original
/// picks texture variation 1..9 per triangle from how the tile's neighbours differ from it (see docs/TERRAIN.md, "Edge blending").
#[derive(Clone, Copy, Debug)]
pub struct TileTri {
    /// Texture type id (may differ from the tile type: water depth, bunker style...).
    pub tex_type: i32,
    /// Random per-tile look, wraps into the sets that exist (A..E).
    pub set: i32,
    /// 0..8 -> file suffix 0001..0009.
    pub variation: i32,
    /// The Shore corners extra: when not 0, the tile's `shore_mask`, and the triangle is drawn with that tile's
    /// `shore_picture` in place of `tex_type` and `variation`.
    pub shore: u16,
    pub v: [Vertex; 3],
}

/// Terrain "class" used to decide where borders are drawn: tiles of the same class blend seamlessly. For the game's tile types
/// 0..22 this is the table golf.exe hands to Terrain.dll at start-up (`land::border_class`, with its Desert rule); the editor-only
/// ids above 22 are grouped with the type they look like.
pub fn type_class(ty: i32, desert: bool) -> i32 {
    match ty {
        0..=22 => crate::land::border_class(ty as u8, desert) as i32,
        23..=25 => crate::land::border_class(17, desert) as i32,
        26 => 1,
        27..=30 | 34 | 35 => 7,
        _ => 100 + ty,
    }
}

/// Relation of a tile to a neighbour: 0 same, 1 different class, 2 same class but different type. Out-of-map neighbours count as 0.
/// Water depth (tile.variation 0/1/2) takes part, as in the original.
pub fn tile_relation(t: &Terrain, x: i32, y: i32, nx: i32, ny: i32) -> i32 {
    if !t.inside(nx, ny) {
        return 0;
    }
    let (me, nb) = (t.tile_index(x, y), t.tile_index(nx, ny));
    let (mt, nt) = (t.ty[me], t.ty[nb]);
    if t.water_one && mt == TT_WATER_SHALLOW {
        return if nt == TT_WATER_SHALLOW { 0 } else { 1 };
    }
    if mt == TT_WATER_SHALLOW {
        let level = t.variation[me];
        let nl = if nt == TT_WATER_SHALLOW { t.variation[nb] } else { 0 };
        if level == 0 && nt != TT_WATER_SHALLOW {
            return 1;
        }
        if nl == level {
            return 0;
        }
        return if level == 0 || (level == 1 && nl == 2) { 2 } else { 1 };
    }
    if type_class(mt as i32, t.desert) != type_class(nt as i32, t.desert) {
        return 1;
    }
    // the exe blends a putting green into a green painted beside it (#128), a driving range into rough (#139); fixed, a
    // building's lot keeps its border
    if crate::fixes::on() && t.lot_at(x, y) != t.lot_at(nx, ny) {
        return 1;
    }
    if mt != nt {
        2
    } else {
        0
    }
}

/// Variation 0..8 chosen from the relations (a, b, c) of a triangle: its two adjacent edge neighbours and the diagonal one.
/// Direct port of the original lookup (Tile::m1028 + m1262).
pub fn blend_variation(a: i32, b: i32, c: i32) -> i32 {
    const RAW: [u8; 71] = [
        0, 0, 0, 1, 2, 3, 4, 3, 9, 9, 0, 9, 0, 9, 2, 9, 4, 9, 9, 9, 0, 0, 9, 9, 2, 3, 9, 9, 9, 9, 5, 9, 9, 9, 2, 9, 9, 9, 9, 9, 6, 6, 6, 1,
        9, 9, 9, 9, 9, 9, 7, 9, 7, 9, 9, 9, 9, 9, 9, 9, 8, 6, 9, 9, 9, 9, 9, 9, 9, 9, 7,
    ];
    const MAP: [u8; 10] = [0, 2, 4, 3, 1, 6, 8, 7, 5, 0];
    let r = |v: i32, one: i32, two: i32| {
        if v == 1 {
            one
        } else if v == 2 {
            two
        } else {
            0
        }
    };
    let code = r(a, 4, 40) + r(b, 1, 10) + r(c, 2, 20);
    MAP[RAW[code as usize] as usize] as i32
}

/// With `water_one` (the free set): every water tile in the shallow water's textures, whatever its depth.
fn water_one_type(t: &Terrain, tile_type: i32) -> Option<i32> {
    (t.water_one && tile_type == TT_WATER_SHALLOW as i32).then_some(if t.desert {
        TT_WATER_SHALLOW_DESERT as i32
    } else {
        TT_WATER_SHALLOW as i32
    })
}

/// The edge (0 north, 1 east, 2 south, 3 west) each triangle record holds half of (`TILE_TRIS`).
const EDGE_OF_REC: [usize; 8] = [3, 0, 0, 1, 3, 2, 2, 1];

/// Desert theme, water tile: which of its edges meet a tee, green, fairway or sand (types 0, 1, 2, 3, 7, 8, 9). Tile::m1096
/// (0x10013670) sets a flag per edge neighbour when the theme (0x10070a0c) is 1, the Desert (its lighting file, 0x1000399d),
/// the tile's type is 17 and the neighbour passes Tile::m1311 (0x100155b0, that list of types); it then hands both of that
/// edge's triangles to m116d as type 25, WaterShallowDesert, whose pictures have a grass shore. The rest of the water keeps
/// the Desert's WaterShallow, whose shore is sand (issue #161). Off with the free base set's one-look water (`water_one`).
fn desert_grass_edges(t: &Terrain, tx: i32, ty: i32) -> [bool; 4] {
    let mut out = [false; 4];
    if !t.desert || t.water_one || t.ty[t.tile_index(tx, ty)] != TT_WATER_SHALLOW {
        return out;
    }
    for (d, o) in out.iter_mut().enumerate() {
        let (nx, ny) = (tx + DX4[d], ty + DY4[d]);
        *o = t.inside(nx, ny) && matches!(t.ty[t.tile_index(nx, ny)], 0 | 1 | 2 | 3 | 7 | 8 | 9);
    }
    out
}

/// The Shore corners extra (#250): what a shallow water tile at sea level meets, for `shore_picture`, or 0 where the
/// original's pieces stay. Two bits per neighbour, in the order north, east, south, west, north-west, north-east,
/// south-west, south-east: 1 land, 2 land taking the Desert's grass shore (the types `desert_grass_edges` gives it), 0
/// water. A corner counts only when both edges beside it are water. Zero unless the tile meets land and every other
/// neighbour is the same shallow water (a tile beside deeper water keeps the original's depth blending), and with the
/// free base set's one-look water, whose shore pieces are drawn to other shapes.
///
/// The original's blend table (`blend_variation`) has no piece for water meeting land only at a corner, none for a notch
/// with land on three sides, and cuts the shore along an edge off on the diagonal where it ends, so an island's corners
/// and notches show open water; `shore_picture` draws the whole tile's shore from the distance to the land instead.
pub fn shore_mask(t: &Terrain, tx: i32, ty: i32) -> u16 {
    let me = t.tile_index(tx, ty);
    if !t.shore_corners || t.water_one || t.ty[me] != TT_WATER_SHALLOW || t.variation[me] != 0 {
        return 0;
    }
    const AT: [(i32, i32); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    let mut rel = [0; 8];
    for (k, &(dx, dy)) in AT.iter().enumerate() {
        rel[k] = tile_relation(t, tx, ty, tx + dx, ty + dy);
        if rel[k] == 2 {
            return 0;
        }
    }
    // a corner's two edges: north-west N and W, north-east N and E, south-west S and W, south-east S and E
    const SIDES: [(usize, usize); 4] = [(0, 3), (0, 1), (2, 3), (2, 1)];
    let mut mask = 0u16;
    for (k, &(dx, dy)) in AT.iter().enumerate() {
        let land = rel[k] == 1 && (k < 4 || (rel[SIDES[k - 4].0] == 0 && rel[SIDES[k - 4].1] == 0));
        if land {
            let grass = t.desert && matches!(t.ty[t.tile_index(tx + dx, ty + dy)], 0 | 1 | 2 | 3 | 7 | 8 | 9);
            mask |= (1 + grass as u16) << (2 * k);
        }
    }
    // a tile whose land is all one straight edge keeps the original's pieces, which draw that alone well; the tiles where
    // a shore ends, turns or closes in take the picture
    let edges = (0..4).filter(|&k| mask >> (2 * k) & 3 != 0).count();
    let corners = (4..8).filter(|&k| mask >> (2 * k) & 3 != 0).count();
    let ends = (0..4).any(|k| {
        // a lone land edge whose shore stops at one of its ends: the next tile along it has water on that side
        mask >> (2 * k) & 3 != 0 && {
            let (dx, dy) = AT[k];
            let (ax, ay) = (dy.abs(), dx.abs());
            [1, -1].iter().any(|&s| {
                let (nx, ny) = (tx + ax * s, ty + ay * s);
                t.inside(nx, ny) && tile_relation(t, tx, ty, nx + dx, ny + dy) != 1 && tile_relation(t, tx, ty, nx, ny) == 0
            })
        }
    });
    if mask == 0 || (edges == 1 && corners == 0 && !ends) {
        return 0;
    }
    mask
}

/// Where `shore_picture`'s band fades from the frame into open water, as depths in tiles: the frame's sand ends at about a
/// fifth of a tile.
const SHORE_FADE: (f32, f32) = (0.2, 0.45);

/// The Shore corners extra's picture of a water tile by its `shore_mask`, made from the water type's own pictures: open
/// water (`water`, variation 1) and the shore frame (variation 2, shore along all four edges), `frame` for the water's own
/// shore and `grass_frame` for the Desert's grass shore. Each point takes the shore of the nearest land: along a land edge
/// the frame's band at the same depth from that edge, round a land corner a quarter circle of the same band turning from
/// one edge's to the other's, so the shore runs on round corners and into notches. The band is taken from the middle half of
/// the frame's edges at its own scale, mirrored back and forth so neighbouring tiles meet and the picture keeps the frame's
/// sharpness (stretching it blurred the shore, #254); round a corner it runs along the arc. Past the sand the band fades
/// into open water by half a tile from all land: the frame's inside is murky shallow water, which filled a one-tile-wide
/// channel (#254).
pub fn shore_picture(
    water: &crate::assets::Rgba,
    frame: &crate::assets::Rgba,
    grass_frame: &crate::assets::Rgba,
    mask: u16,
) -> crate::assets::Rgba {
    let (w, h) = (frame.w as usize, frame.h as usize);
    let at = |img: &crate::assets::Rgba, u: f32, v: f32| -> [f32; 4] {
        let x = ((u * img.w as f32) as usize).min(img.w as usize - 1);
        let y = ((v * img.h as f32) as usize).min(img.h as usize - 1);
        let i = (y * img.w as usize + x) * 4;
        [img.px[i] as f32, img.px[i + 1] as f32, img.px[i + 2] as f32, img.px[i + 3] as f32]
    };
    // the band along edge `dir` (0 north, 1 east, 2 south, 3 west) at `depth` (0..0.5 of a tile), `s` along the edge
    let strip = |img: &crate::assets::Rgba, dir: usize, depth: f32, s: f32| match dir {
        0 => at(img, s, depth),
        2 => at(img, s, 1.0 - depth),
        3 => at(img, depth, s),
        _ => at(img, 1.0 - depth, s),
    };
    // a position along an edge, mirrored back and forth over the middle half of the frame's edge (0.25..0.75) at 1:1, so
    // the frame's own ends, where its shore turns, are never used, and both ends of every tile land on 0.5
    let fold = |p: f32| {
        let t = (p - 0.25).rem_euclid(1.0);
        if t < 0.5 {
            0.25 + t
        } else {
            1.25 - t
        }
    };
    // how much of the frame shows at a depth: all of its sand, then fading into open water by half a tile
    let shore = |d: f32| {
        let t = ((d - SHORE_FADE.0) / (SHORE_FADE.1 - SHORE_FADE.0)).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    };
    let kind = |k: usize| (mask >> (2 * k) & 3) as u8;
    let mut out = crate::assets::Rgba::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            // (distance, colour) of the nearest land
            let mut best: Option<(f32, [f32; 4])> = None;
            let mut offer = |d: f32, c: &dyn Fn() -> [f32; 4]| {
                if d < 0.5 && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, c()));
                }
            };
            for dir in 0..4 {
                let g = kind(dir);
                if g == 0 {
                    continue;
                }
                let img = if g == 2 { grass_frame } else { frame };
                let (d, along) = match dir {
                    0 => (v, u),
                    2 => (1.0 - v, u),
                    3 => (u, v),
                    _ => (1.0 - u, v),
                };
                offer(d, &|| strip(img, dir, d, fold(along)));
            }
            // corners: north-west, north-east, south-west, south-east, each with its vertical and horizontal edge
            for (c, (cu, cv, ev, eh)) in [(0.0, 0.0, 0, 3), (1.0, 0.0, 0, 1), (0.0, 1.0, 2, 3), (1.0, 1.0, 2, 1)].into_iter().enumerate() {
                let g = kind(4 + c);
                if g == 0 {
                    continue;
                }
                let img = if g == 2 { grass_frame } else { frame };
                let (dx, dy) = ((u - cu).abs(), (v - cv).abs());
                let d = dx.hypot(dy);
                offer(d, &|| {
                    // along the vertical edge's neighbour the band runs along the horizontal edge's line, and the other way
                    let k = dy.atan2(dx) / std::f32::consts::FRAC_PI_2;
                    let along = fold(0.5 + k * d * std::f32::consts::FRAC_PI_2);
                    let a = strip(img, eh, d, along);
                    let b = strip(img, ev, d, along);
                    std::array::from_fn(|i| a[i] * (1.0 - k) + b[i] * k)
                });
            }
            let open = at(water, u, v);
            let c = match best {
                Some((d, c)) => {
                    let k = shore(d);
                    std::array::from_fn(|i| c[i] * k + open[i] * (1.0 - k))
                }
                None => open,
            };
            let i = (y * w + x) * 4;
            for (o, v) in out.px[i..i + 4].iter_mut().zip(c) {
                *o = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// The texture type a whole tile of type `tile_type` with variation byte `vbyte` shows as its plain picture (water by its
/// depth, the free set's one water look, trees as the ground under them): for a tile's colour as a whole (the Beyond your
/// land extra's blurred land, simgolf beyond.rs).
pub fn plain_texture_type(t: &Terrain, tile_type: i32, vbyte: i32) -> i32 {
    water_one_type(t, tile_type).unwrap_or_else(|| texture_type_for(tile_type, vbyte, tile_type, 0))
}

/// Texture type the original picks for a tile type (Tile::m116d, 0x10012ec0): it switches on the tile's own type, so a water
/// tile's depth turns `param` into WaterMiddle or WaterDeep whatever `param` is; shallow water keeps `param` (WaterShallow,
/// or WaterShallowDesert for the triangles `desert_grass_edges` swaps).
fn texture_type_for(tile_type: i32, vbyte: i32, param: i32, phase: i32) -> i32 {
    match tile_type {
        1 => {
            if vbyte & 0x80 != 0 {
                TT_TRICKY_GREEN as i32
            } else {
                param
            }
        }
        6 | 21 => TT_ROUGH as i32,
        // Terrain.dll picks the sand picture as (variation & 3) - phase, the phase being the view's quarter turn: the exe
        // hands it the view as 0, 90, 180 or -90 degrees (0x4498a0) and the DLL's setter (0x1000adc0) maps those to 0..3
        // (TERRAIN.md)
        7 => TT_SAND_BUNKER1 as i32 + ((vbyte & 3) - phase).rem_euclid(4),
        13..=16 => 13,
        17 => match vbyte {
            1 => TT_WATER_MIDDLE as i32,
            2 => TT_WATER_DEEP as i32,
            _ => param,
        },
        22 => {
            if (0x40..0x48).contains(&vbyte) {
                TT_ROUGH as i32
            } else {
                param
            }
        }
        _ => param,
    }
}

/// A vertex's texture coordinates (top-down) under view quarter turn `phase`, as Terrain.dll's table at 0x10063ca0 has them
/// (its bottom-up coordinates turned a quarter per phase).
pub fn view_uv(u: f32, v: f32, phase: i32) -> (f32, f32) {
    match phase.rem_euclid(4) {
        1 => (v, 1.0 - u),
        2 => (1.0 - u, 1.0 - v),
        3 => (1.0 - v, u),
        _ => (u, v),
    }
}

/// The 8 triangles of a tile as (row, column) points of its 3 x 3 patch, in Terrain.dll's record order (quadrants NW, NE, SW,
/// SE, two each). The tile is a fan of eight triangles round its centre, each holding half of one tile edge (the edge its
/// blend variation belongs to), so every quadrant is split along the diagonal from the tile corner to the centre: NW and SE
/// along one diagonal, NE and SW along the other.
const TILE_TRIS: [[(usize, usize); 3]; 8] = [
    [(0, 0), (1, 0), (1, 1)],
    [(0, 0), (1, 1), (0, 1)],
    // NE: corner (0,2); first the north half edge, then the east one
    [(0, 1), (1, 1), (0, 2)],
    [(1, 1), (1, 2), (0, 2)],
    // SW: corner (2,0); first the west half edge, then the south one
    [(1, 0), (2, 0), (1, 1)],
    [(2, 0), (2, 1), (1, 1)],
    [(1, 1), (2, 1), (2, 2)],
    [(1, 1), (2, 2), (1, 2)],
];

/// The unit face normals of a tile's 8 triangles (`TILE_TRIS` order) from its own patch heights, turned to face up
/// (Terrain.dll 0x10011d60: the cross product of the triangle's two edges, normalised).
fn tile_face_normals(t: &Terrain, tx: i32, ty: i32) -> [[f32; 3]; 8] {
    let hgt = t.patch_heights(tx, ty);
    let half = TILE_SIZE * 0.5;
    let p = |(j, k): (usize, usize)| [k as f32 * half, hgt[j][k], j as f32 * half];
    let mut out = [[0f32, 1.0, 0.0]; 8];
    for (o, ix) in out.iter_mut().zip(&TILE_TRIS) {
        let (a, b, c) = (p(ix[0]), p(ix[1]), p(ix[2]));
        let (ux, uy, uz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let (vx, vy, vz) = (c[0] - a[0], c[1] - a[1], c[2] - a[2]);
        let mut n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 0.0 {
            n = n.map(|c| c / len);
        }
        if n[1] < 0.0 {
            n = n.map(|c| -c);
        }
        *o = n;
    }
    out
}

/// The normals of tile (tx, ty)'s 3 x 3 vertex patch ([row][column]): at each point the sum of the unit face normals of the
/// triangles that meet it, normalised. Terrain.dll (Tile::calcNormals 0x10012cf0: the centre from the tile's 8 triangles;
/// 0x10011ef0 once per corner: the corner and its edge midpoints from the tile's triangles and those of the neighbours on
/// that side, the diagonal one included, where they exist) takes every triangle on the map that meets the point, so an edge
/// midpoint sums 4 triangles and a corner 8, each neighbour's from its own vertices. With `own_tile_normals` (Enhanced
/// graphics; the port's earlier shading) only the tile's own triangles count.
pub fn vertex_normals(t: &Terrain, tx: i32, ty: i32) -> [[[f32; 3]; 3]; 3] {
    let reach = if t.own_tile_normals { 0 } else { 1 };
    let mut sum = [[[0f32; 3]; 3]; 3];
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let (nx, ny) = (tx + dx, ty + dy);
            if !t.inside(nx, ny) {
                continue;
            }
            let faces = tile_face_normals(t, nx, ny);
            for (n, ix) in faces.iter().zip(&TILE_TRIS) {
                for &(j, k) in ix {
                    // the point in this tile's patch, if it is one
                    let (pj, pk) = (j as i32 + 2 * dy, k as i32 + 2 * dx);
                    if (0..3).contains(&pj) && (0..3).contains(&pk) {
                        let s = &mut sum[pj as usize][pk as usize];
                        for c in 0..3 {
                            s[c] += n[c];
                        }
                    }
                }
            }
        }
    }
    for n in sum.iter_mut().flatten() {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        *n = if len > 0.0 { n.map(|c| c / len) } else { [0.0, 1.0, 0.0] };
    }
    sum
}

/// Appends the 8 triangles of tile (tx,ty). Tile = 3x3 vertex patch (corners, edge midpoints, centre), 50 units apart; quadrants
/// split along their NW-SE diagonal; UVs 0, 0.5, 1. Sand (type 7) tiles are dished 13 units like the original. World X/Z are
/// centred on the map: x = tx*100 - w*50.
pub fn build_tile_triangles(t: &Terrain, tx: i32, ty: i32, out: &mut Vec<TileTri>) {
    let me = t.tile_index(tx, ty);
    let (ttype, vbyte, set) = (t.ty[me] as i32, t.variation[me] as i32, t.set[me] as i32);

    // Heights of the 3x3 patch: bilinear between the tile's corner elevations, sand tiles dished.
    let hgt = t.patch_heights(tx, ty);
    let ox = tx as f32 * TILE_SIZE - t.w as f32 * TILE_SIZE * 0.5;
    let oz = ty as f32 * TILE_SIZE - t.h as f32 * TILE_SIZE * 0.5;
    // Terrain.dll takes each vertex's texture coordinates from a table by the view's quarter turn (0x10063ca0, phase
    // 0x10070a14 at 0x1000e833), so its pictures turn with the view; the port does so for the tees only, whose arrows the exe
    // picks by the view (decor::tee_arrow) and would otherwise point the wrong way once the view is turned
    let phase = if ttype == TT_TEE as i32 { t.sand_phase } else { 0 };
    let vtx = |j: usize, k: usize| {
        let (u, v) = view_uv(k as f32 * 0.5, j as f32 * 0.5, phase);
        Vertex { x: ox + k as f32 * TILE_SIZE * 0.5, y: hgt[j][k], z: oz + j as f32 * TILE_SIZE * 0.5, u, v, nx: 0.0, ny: 1.0, nz: 0.0 }
    };

    // Variation per triangle record (rec = 2*quadrant + {0,1}; quadrants NW, NE, SW, SE).
    let mut var = [0i32; 8];
    if ttype == TT_TEE as i32 || ttype == TT_POT_SAND_BUNKER as i32 {
        // One flat texture; pot bunkers are always the rounded piece.
        var = [if ttype == TT_TEE as i32 { 0 } else { 3 }; 8];
    } else {
        let rel = |dx: i32, dy: i32| tile_relation(t, tx, ty, tx + dx, ty + dy);
        let (n, s, w, e) = (rel(0, -1), rel(0, 1), rel(-1, 0), rel(1, 0));
        let (nw, ne, sw, se) = (rel(-1, -1), rel(1, -1), rel(-1, 1), rel(1, 1));
        // Original triangle index -> (a, b, c), and -> record.
        let abc = [[n, e, ne], [e, n, ne], [e, s, se], [s, e, se], [s, w, sw], [w, s, sw], [w, n, nw], [n, w, nw]];
        const REC_OF: [usize; 8] = [2, 3, 7, 6, 5, 4, 0, 1];
        let tex_type = water_one_type(t, ttype).unwrap_or_else(|| texture_type_for(ttype, vbyte, ttype, t.sand_phase));
        for i in 0..8 {
            let mut v = blend_variation(abc[i][0], abc[i][1], abc[i][2]);
            if (tex_type == TT_ROUGH as i32 || ttype == 7 || tex_type == TT_FAIRWAY as i32) && v > 4 {
                v = 0;
            }
            var[REC_OF[i]] = v;
        }
    }
    let tex_type = if ttype == TT_TEE as i32 || ttype == TT_POT_SAND_BUNKER as i32 {
        ttype
    } else {
        water_one_type(t, ttype).unwrap_or_else(|| texture_type_for(ttype, vbyte, ttype, t.sand_phase))
    };
    let use_set = if ttype == TT_TEE as i32 { vbyte } else { set };
    let grass_edge = desert_grass_edges(t, tx, ty);
    let shore = shore_mask(t, tx, ty);
    type Tri = ([Vertex; 3], [(usize, usize); 3], usize);
    let mut tris_all: Vec<Tri> = Vec::with_capacity(8);
    for (r, ix) in TILE_TRIS.iter().enumerate() {
        tris_all.push(([vtx(ix[0].0, ix[0].1), vtx(ix[1].0, ix[1].1), vtx(ix[2].0, ix[2].1)], *ix, r));
    }
    // Terrain.dll keeps a 3 x 3 vertex patch per tile (the global vertex array is 3W x 3H, so tiles share no vertices) with
    // one normal per vertex: the sum of the unit face normals of every triangle on the map that meets that point, its own
    // tile's and the neighbours' (Tile::calcNormals 0x10012cf0 and its corner pass 0x10011ef0), normalised. So a slope is
    // shaded smoothly across tile edges too (issue #112). Enhanced graphics keeps the port's earlier per-tile sums
    // (`own_tile_normals`).
    let normals = vertex_normals(t, tx, ty);
    let tall = exe_high_for(t.w) > EXE_HIGH;
    if tall && shore == 0 && var == [0; 8] {
        let (nx, ny) = steep_repeat(t, tx, ty);
        if nx * ny > 1 {
            repeat_picture(
                t,
                (tx, ty),
                (nx, ny),
                &hgt,
                &normals,
                TileTri { tex_type, set: use_set, variation: 0, shore, v: tris_all[0].0 },
                out,
            );
            return;
        }
    }
    for (tri, ix, r) in tris_all {
        let tex_type =
            if grass_edge[EDGE_OF_REC[r]] { texture_type_for(ttype, vbyte, TT_WATER_SHALLOW_DESERT as i32, 0) } else { tex_type };
        let mut tt = TileTri { tex_type, set: use_set, variation: var[r], shore, v: tri };
        if shore != 0 {
            tt.tex_type = TT_WATER_SHALLOW as i32;
        }
        for (v, &(j, k)) in tt.v.iter_mut().zip(&ix) {
            (v.nx, v.ny, v.nz) = (normals[j][k][0], normals[j][k][1], normals[j][k][2]);
            if tall {
                let near = t.peak_at(tx as f32 + k as f32 * 0.5, ty as f32 + j as f32 * 0.5);
                (v.nx, v.ny, v.nz) = soften_tall(near.max(v.y / HEIGHT_STEP), [v.nx, v.ny, v.nz]);
            }
        }
        out.push(tt);
    }
}

/// The steepest face the original's heights can make: 10 levels up in one tile, its picture drawn out to 1.8 times its length.
const EXE_STRETCH: f32 = 1.81;

/// How many times a plain tile's picture goes across it, west to east and north to south: once, as Terrain.dll draws it, up to
/// the steepest face of the original. On a Giant map a tile can climb much further, and one picture drawn over all of it would
/// be long streaks; there it repeats, so that the ground keeps the grain it has everywhere else.
pub fn steep_repeat(t: &Terrain, tx: i32, ty: i32) -> (i32, i32) {
    if exe_high_for(t.w) <= EXE_HIGH || !matches!(t.type_at(tx, ty), 2..=6 | 8 | 11..=16) {
        return (1, 1);
    }
    let l = t.tile_levels(tx, ty).map(|v| v as f32 * HEIGHT_STEP / TILE_SIZE);
    let times = |a: f32, b: f32| {
        let long = (1.0 + a.abs().max(b.abs()).powi(2)).sqrt();
        if long > EXE_STRETCH {
            long.round() as i32
        } else {
            1
        }
    };
    (times(l[1] - l[0], l[3] - l[2]), times(l[2] - l[0], l[3] - l[1]))
}

/// A steep plain tile with its picture `times` across it: cells of half a picture, two triangles each, on the same surface.
fn repeat_picture(
    t: &Terrain,
    (tx, ty): (i32, i32),
    times: (i32, i32),
    hgt: &[[f32; 3]; 3],
    normals: &[[[f32; 3]; 3]; 3],
    like: TileTri,
    out: &mut Vec<TileTri>,
) {
    let (nx, ny) = (times.0 * 2, times.1 * 2);
    let (ox, oz) = (tx as f32 * TILE_SIZE - t.w as f32 * TILE_SIZE * 0.5, ty as f32 * TILE_SIZE - t.h as f32 * TILE_SIZE * 0.5);
    // cell (i, j)'s corner (a, b) of it
    let vtx = |i: i32, j: i32, a: i32, b: i32| {
        let (fx, fy) = ((i + a) as f32 / nx as f32, (j + b) as f32 / ny as f32);
        let (k, r) = (((fx * 2.0) as usize).min(1), ((fy * 2.0) as usize).min(1));
        let (u, v) = (fx * 2.0 - k as f32, fy * 2.0 - r as f32);
        let mix = |p: &dyn Fn(usize, usize) -> f32| {
            (p(r, k) * (1.0 - u) + p(r, k + 1) * u) * (1.0 - v) + (p(r + 1, k) * (1.0 - u) + p(r + 1, k + 1) * u) * v
        };
        let y = mix(&|r, k| hgt[r][k]);
        let n: [f32; 3] = std::array::from_fn(|c| mix(&|r, k| normals[r][k][c]));
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let near = t.peak_at(tx as f32 + fx, ty as f32 + fy);
        let (nx, ny, nz) = soften_tall(near.max(y / HEIGHT_STEP), n.map(|c| c / l));
        let (u, v) = ((i % 2 + a) as f32 * 0.5, (j % 2 + b) as f32 * 0.5);
        Vertex { x: ox + fx * TILE_SIZE, y, z: oz + fy * TILE_SIZE, u, v, nx, ny, nz }
    };
    for j in 0..ny {
        for i in 0..nx {
            let c = [vtx(i, j, 0, 0), vtx(i, j, 1, 0), vtx(i, j, 0, 1), vtx(i, j, 1, 1)];
            out.push(TileTri { v: [c[0], c[2], c[3]], ..like });
            out.push(TileTri { v: [c[0], c[3], c[1]], ..like });
        }
    }
}

/// How a retaining wall's or the property's cliff's one picture goes down a face taller than the original's `most` (map units):
/// pieces from the top, each (the share of the way down where it starts and ends, the picture's v there). The picture's own top
/// and foot (its grass) stay at the ends, and the stone or planks between them (`body`, v from and to) go over the rest again
/// and again, there and back, so that no joint shows. One whole picture up to `most`, as Terrain.dll draws it.
pub fn face_pieces(tall: f32, most: f32, body: (f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    if tall <= most {
        return vec![(0.0, 1.0, 0.0, 1.0)];
    }
    // an even number of turns, to come back to where the foot follows on: as many as leave the picture nearest its own size
    let long = |n: i32| 1.0 + n as f32 * (body.1 - body.0);
    let off = |n: i32| (tall / TILE_SIZE / long(n)).ln().abs();
    let n = (0..).step_by(2).find(|&n| off(n) <= off(n + 2)).unwrap_or(0);
    let (mut at, mut out) = (0.0, Vec::new());
    let mut piece = |from: f32, to: f32| {
        let end = at + (to - from).abs() / long(n);
        out.push((at, end, from, to));
        at = end;
    };
    piece(0.0, body.1);
    for i in 0..n {
        let (from, to) = if i % 2 == 0 { (body.1, body.0) } else { body };
        piece(from, to);
    }
    piece(body.1, 1.0);
    out
}

/// The shading of a tall hill on a Giant map: the light comes from a fixed direction, so a tall hill's far side went
/// almost black and hid its shape. Where the ground or the hill round it (`Terrain::peak`, within six tiles) stands from
/// +10 to +20 above sea level (`level`), the slope's tilt is eased by up to two thirds towards straight up, so both sides keep
/// their light and dark but neither goes flat black or washed out. Ground with nothing above +10 near it is shaded exactly
/// as before. Returns the unit normal.
pub fn soften_tall(level: f32, n: [f32; 3]) -> (f32, f32, f32) {
    let u = ((level - (EXE_HIGH - EXE_SEA) as f32) / 10.0).clamp(0.0, 1.0);
    if u <= 0.0 {
        return (n[0], n[1], n[2]);
    }
    let k = 1.0 - 0.65 * u * u * (3.0 - 2.0 * u);
    let (x, z) = (n[0] * k, n[2] * k);
    let l = (x * x + n[1] * n[1] + z * z).sqrt().max(1e-6);
    (x / l, n[1] / l, z / l)
}

/// A path tile's neighbours with a path, as Terrain.dll's tile path draw (0x100108f0) adds them up from the neighbours' path
/// flag (Tile+0x208): north (y - 1) 1, south 2, east (x + 1) 4, west 8.
pub fn path_mask(n: bool, s: bool, e: bool, w: bool) -> u8 {
    n as u8 | (s as u8) << 1 | (e as u8) << 2 | (w as u8) << 3
}

/// The centre of a path tile, by its `path_mask`: what Terrain.dll draws on each of the four triangles between the tile's
/// centre and two edge midpoints, north-west, north-east, south-west and south-east in that order (the jump table of
/// 0x100116d0, after the tile's arms: an arm per neighbour, a third of the tile wide, from the centre to the edge, in
/// `Path.tga`). 0 draws nothing there, 2 the triangle of `PathInside.tga` (the filled corner between two arms), 3 that of
/// `PathCurve.tga` (the round edge: four of them give a lone tile its round dot, two the round end of a path, one the outside
/// of a bend). A straight run's centre (masks 3 and 12) is all arm. `PathCap.tga` is loaded but never drawn.
pub fn path_centre(mask: u8) -> [u8; 4] {
    const T: [[u8; 4]; 16] = [
        [3, 3, 3, 3], // alone
        [0, 0, 3, 3], // N: an end
        [3, 3, 0, 0], // S
        [0, 0, 0, 0], // N S: straight
        [3, 0, 3, 0], // E
        [0, 2, 3, 0], // N E: a bend
        [3, 0, 0, 2], // S E
        [0, 2, 0, 2], // N S E: a T
        [0, 3, 0, 3], // W
        [2, 0, 0, 3], // N W
        [0, 3, 2, 0], // S W
        [2, 0, 2, 0], // N S W
        [0, 0, 0, 0], // E W: straight
        [2, 2, 0, 0], // N E W
        [0, 0, 2, 2], // S E W
        [2, 2, 2, 2], // a crossing
    ];
    T[mask as usize & 15]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(n: i32) -> Terrain {
        let c = ((n + 1) * (n + 1)) as usize;
        Terrain { w: n, h: n, corner: vec![0; c], ..Default::default() }
    }

    #[test]
    fn only_a_giant_map_builds_past_level_ten() {
        for (n, top) in [(50, 10), (74, 10), (98, 10), (crate::mapsize::GIANT, TALL_TOP), (200, TALL_TOP)] {
            let mut t = flat(n);
            for _ in 0..80 {
                t.edit_elevation(0, 5, 5, true, false);
            }
            assert_eq!(t.corner_at(5, 5), top, "single point, edge {n}");
            for _ in 0..80 {
                t.edit_elevation(1, 10, 10, true, false);
            }
            assert!(t.corner.iter().all(|&c| c as i32 <= top));
            assert_eq!(t.corner_at(10, 10), top, "2 x 2, edge {n}");
            t.raise_corner(20, 20, 99);
            assert_eq!(t.corner_at(20, 20), top, "keyboard brush, edge {n}");
        }
    }

    #[test]
    fn the_area_tool_grows_a_round_hill_on_giant() {
        let mut t = flat(crate::mapsize::GIANT);
        for _ in 0..60 {
            t.edit_elevation(2, 64, 64, true, false);
        }
        assert_eq!(t.corner_at(64, 64), TALL_TOP);
        // a round cone: the same height at the same distance each way, and no step steeper than the slope plus one
        assert_eq!(t.corner_at(64 + 6, 64), t.corner_at(64, 64 - 6));
        assert_eq!(t.corner_at(64 + 3, 64 + 4), t.corner_at(64 + 5, 64));
        for x in 60..90 {
            assert!((t.corner_at(x, 64) - t.corner_at(x + 1, 64)).abs() <= 6, "step at {x}");
        }
        // small: flat ground again 11 tiles out
        assert_eq!(t.corner_at(64 + 13, 64), 0);
        // on the original's map the area tool is the exe's: nothing past the 5 x 5 kernel moves
        let mut o = flat(50);
        for _ in 0..30 {
            o.edit_elevation(2, 25, 25, true, false);
        }
        assert_eq!(o.corner_at(25, 25), 10);
        assert_eq!(o.corner_at(28, 25), 0);
    }

    #[test]
    fn a_steep_face_repeats_its_picture_only_past_the_originals_heights() {
        let tri = |w: i32, up: i32| {
            let mut t = flat(w);
            let n = (w * w) as usize;
            (t.ty, t.variation, t.set) = (vec![TT_ROUGH; n], vec![0; n], vec![0; n]);
            for y in 0..=w {
                for x in 31..=w {
                    t.corner[(y * (w + 1) + x) as usize] = up as i8;
                }
            }
            let mut v = Vec::new();
            build_tile_triangles(&t, 30, 30, &mut v);
            (steep_repeat(&t, 30, 30), v)
        };
        // 10 levels in one tile, the original's most: one picture on eight triangles; and always so off the Giant map
        assert_eq!((tri(crate::mapsize::GIANT, 10).0, tri(crate::mapsize::GIANT, 10).1.len()), ((1, 1), 8));
        assert_eq!(tri(74, 40).1.len(), 8);
        let (times, v) = tri(crate::mapsize::GIANT, 40);
        assert_eq!((times, v.len()), ((6, 1), 6 * 2 * 2 * 2));
        // it is the same face: from foot to top, and every point on the slope between
        let x0 = v.iter().flat_map(|t| &t.v).map(|p| p.x).fold(f32::MAX, f32::min);
        for p in v.iter().flat_map(|t| &t.v) {
            assert!((p.y - (p.x - x0) / TILE_SIZE * 40.0 * HEIGHT_STEP).abs() < 0.01);
            assert!((0.0..=1.0).contains(&p.u) && (0.0..=1.0).contains(&p.v));
        }
    }

    #[test]
    fn a_tall_wall_is_covered_once_from_top_to_foot() {
        assert_eq!(face_pieces(150.0, 150.0, (0.1, 0.8)), vec![(0.0, 1.0, 0.0, 1.0)]);
        for tall in [165.0, 195.0, 300.0, 750.0] {
            let p = face_pieces(tall, 150.0, (0.1, 0.8));
            assert_eq!((p[0].0, p[0].2), (0.0, 0.0));
            let last = p[p.len() - 1];
            assert!((last.1 - 1.0).abs() < 1e-5 && last.3 == 1.0);
            for w in p.windows(2) {
                assert!((w[0].1 - w[1].0).abs() < 1e-5 && w[0].3 == w[1].2, "{tall}: {w:?}");
            }
            // the picture keeps near its own size all the way down
            for q in &p {
                let size = (q.1 - q.0) * tall / ((q.3 - q.2).abs() * TILE_SIZE);
                assert!((0.6..1.7).contains(&size), "{tall}: {q:?} at {size}");
            }
        }
    }

    #[test]
    fn tall_ground_is_shaded_softer_only_above_ten() {
        let n = [0.6f32, 0.8, 0.0];
        assert_eq!(soften_tall(10.0, n), (0.6, 0.8, 0.0));
        let (x, y, _) = soften_tall(40.0, n);
        assert!(x < 0.4 && y > 0.9);
    }

    #[test]
    fn peaks_reach_six_tiles_and_only_on_giant() {
        let mut t = flat(crate::mapsize::GIANT);
        t.raise_corner(40, 40, 30);
        t.refresh_peaks();
        assert_eq!(t.peak_at(46.0, 34.0), 30.0);
        assert_eq!(t.peak_at(47.0, 40.0), 0.0);
        let mut o = flat(98);
        o.raise_corner(40, 40, 10);
        o.refresh_peaks();
        assert!(o.peak.is_empty());
    }

    #[test]
    fn lowering_a_tall_corner_steps_down_one_level() {
        // off hilly land the original caps a lowered corner at its level 7; a Giant map's taller corner just steps down
        let mut t = flat(crate::mapsize::GIANT);
        t.raise_corner(5, 5, 40);
        t.edit_elevation(0, 5, 5, false, false);
        assert_eq!(t.corner_at(5, 5), 39);
        let mut o = flat(50);
        o.raise_corner(5, 5, 10);
        o.edit_elevation(0, 5, 5, false, false);
        assert_eq!(o.corner_at(5, 5), EXE_LOW_CAP - EXE_SEA, "the original's cap is kept");
    }

    #[test]
    fn path_pieces_follow_the_neighbours() {
        // a lone tile is the round dot, all curve
        assert_eq!(path_centre(path_mask(false, false, false, false)), [3; 4]);
        // straight runs: arms only, no round piece
        assert_eq!(path_centre(path_mask(true, true, false, false)), [0; 4]);
        assert_eq!(path_centre(path_mask(false, false, true, true)), [0; 4]);
        // the end of a run going north: rounded on the south side only
        assert_eq!(path_centre(path_mask(true, false, false, false)), [0, 0, 3, 3]);
        // a bend north to east: the inside corner filled, the outside (south-west) rounded
        assert_eq!(path_centre(path_mask(true, false, true, false)), [0, 2, 3, 0]);
        // a bend south to west
        assert_eq!(path_centre(path_mask(false, true, false, true)), [0, 3, 2, 0]);
        // a T (north, south and east): the two inside corners on the east filled, nothing round
        assert_eq!(path_centre(path_mask(true, true, true, false)), [0, 2, 0, 2]);
        assert_eq!(path_centre(15), [2; 4]);
        // the round piece shows only on a side with no neighbour, the filled corner only between two
        for m in 0..16u8 {
            let c = path_centre(m);
            let (n, s, e, w) = (m & 1 != 0, m & 2 != 0, m & 4 != 0, m & 8 != 0);
            for (q, (v, h)) in [(n, w), (n, e), (s, w), (s, e)].into_iter().enumerate() {
                let want = match (v, h) {
                    (true, true) => 2,
                    (false, false) => 3,
                    _ => 0,
                };
                assert_eq!(c[q], want, "mask {m} quadrant {q}");
            }
        }
    }

    /// #250: a lake with an island; the tiles round its corners and notches take the shore picture, a straight shore's
    /// middle keeps the original's pieces, and nothing changes with the extra off or the free set's water.
    #[test]
    fn shore_corners_round_an_island() {
        // a fairway island in a 7 x 5 lake: a row of three at y = 1 and a notch below its middle, (2, 2) and (4, 2) land
        let lake = |on: bool| {
            let mut t =
                Terrain { w: 7, h: 5, ty: vec![TT_WATER_SHALLOW; 35], variation: vec![0; 35], set: vec![0; 35], ..Default::default() };
            t.corner = vec![0; 48];
            t.path_kind = vec![0; 35];
            t.wall_mask = vec![0; 35];
            t.desert = true;
            for (x, y) in [(2, 1), (3, 1), (4, 1), (2, 2), (4, 2)] {
                t.ty[y * 7 + x] = TT_FAIRWAY;
            }
            t.shore_corners = on;
            t
        };
        let t = lake(true);
        let k = |n: usize| 2u16 << (2 * n);
        // the outside corner at (1, 0): only its south-east corner meets land
        assert_eq!(shore_mask(&t, 1, 0), k(7));
        // the notch (3, 2): land north, east and west, grass shore
        assert_eq!(shore_mask(&t, 3, 2), k(0) | k(1) | k(3));
        // the middle of the island's north shore (3, 0) keeps the original's pieces; its ends (2, 0) and (4, 0) do not
        assert_eq!(shore_mask(&t, 3, 0), 0);
        assert_eq!(shore_mask(&t, 2, 0), k(2));
        let mut out = Vec::new();
        build_tile_triangles(&t, 3, 2, &mut out);
        assert!(out.iter().all(|tri| tri.shore == k(0) | k(1) | k(3)));
        // off, and with the free set's water, nothing changes
        assert_eq!(shore_mask(&lake(false), 3, 2), 0);
        let mut free = lake(true);
        free.water_one = true;
        assert_eq!(shore_mask(&free, 1, 0), 0);
    }

    /// The picture takes the frame's band along a land edge, rounds a land corner, and is open water past half a tile.
    #[test]
    fn shore_picture_follows_the_land() {
        let solid = |c: u8| crate::assets::Rgba { w: 8, h: 8, px: vec![c; 8 * 8 * 4] };
        let mut frame = solid(100);
        // the frame's shore: bright in the outer ring
        for y in 0..8 {
            for x in 0..8 {
                if x == 0 || y == 0 || x == 7 || y == 7 {
                    let k = (y * 8 + x) * 4;
                    frame.px[k..k + 4].fill(250);
                }
            }
        }
        let px = |p: &crate::assets::Rgba, x: usize, y: usize| p.px[(y * 8 + x) * 4];
        // land north: shore along the top row, water at the bottom
        let north = shore_picture(&solid(20), &frame, &frame, 1);
        assert_eq!((px(&north, 3, 0), px(&north, 3, 7)), (250, 20));
        // land at the south-east corner only: shore in that corner, water at the others
        let corner = shore_picture(&solid(20), &frame, &frame, 1 << 14);
        assert_eq!((px(&corner, 7, 7), px(&corner, 0, 0)), (250, 20));
    }

    /// #254: a one-tile-wide channel is open water down its middle, and the shore keeps the frame's own scale.
    #[test]
    fn shore_picture_channel_and_sharpness() {
        let (w, h) = (16usize, 16usize);
        let open = crate::assets::Rgba { w: 16, h: 16, px: vec![20; w * h * 4] };
        // a frame whose top row has a different value in every column
        let mut frame = crate::assets::Rgba { w: 16, h: 16, px: vec![100; w * h * 4] };
        for x in 0..w {
            frame.px[x * 4..x * 4 + 4].fill(10 * x as u8);
        }
        let px = |p: &crate::assets::Rgba, x: usize, y: usize| p.px[(y * w + x) * 4];
        // land north and south
        let channel = shore_picture(&open, &frame, &frame, 1 | 1 << 4);
        assert_eq!(px(&channel, 8, 7), 20, "open water down the middle");
        assert_eq!(px(&channel, 8, 8), 20);
        // along the north edge, the middle half of the tile is the frame's own top row, pixel for pixel
        for x in 4..12 {
            assert_eq!(px(&channel, x, 0), px(&frame, x, 0));
        }
    }

    #[test]
    fn desert_water_takes_the_grass_shore_only_where_it_meets_grass_or_sand() {
        // a pond tile with a fairway north, desert ground (rough) east, a sand trap south and rock west (issue #161)
        let pond = |desert: bool, depth: u8| {
            let mut t = Terrain { w: 3, h: 3, ty: vec![TT_ROUGH; 9], variation: vec![0; 9], set: vec![0; 9], ..Default::default() };
            t.corner = vec![0; 16];
            t.path_kind = vec![0; 9];
            t.wall_mask = vec![0; 9];
            t.desert = desert;
            t.ty[4] = TT_WATER_SHALLOW;
            t.variation[4] = depth;
            t.ty[1] = TT_FAIRWAY;
            t.ty[7] = TT_SAND;
            t.ty[3] = TT_ROCK;
            let mut out = Vec::new();
            build_tile_triangles(&t, 1, 1, &mut out);
            out.iter().map(|tri| tri.tex_type).collect::<Vec<_>>()
        };
        let want = |shore: i32, other: i32| EDGE_OF_REC.iter().map(|&e| if e == 0 || e == 2 { shore } else { other }).collect::<Vec<_>>();
        let (sh, desert_sh) = (TT_WATER_SHALLOW as i32, TT_WATER_SHALLOW_DESERT as i32);
        assert_eq!(pond(true, 0), want(desert_sh, sh));
        // other themes, and water with depth (m116d turns any type on a deep tile into its depth), keep their own pictures
        assert_eq!(pond(false, 0), vec![sh; 8]);
        assert_eq!(pond(true, 2), vec![TT_WATER_DEEP as i32; 8]);
        // each record's edge is the one its blend variation reads first (the `abc` table's a)
        assert_eq!(EDGE_OF_REC.iter().filter(|&&e| e == 0).count(), 2);
    }

    #[test]
    fn view_turns_the_picture_a_quarter_per_phase() {
        // Terrain.dll's table (bottom-up there): under phase 1 the vertex that showed the picture's top-left shows its
        // bottom-left
        assert_eq!(view_uv(0.0, 0.0, 0), (0.0, 0.0));
        assert_eq!(view_uv(0.0, 0.0, 1), (0.0, 1.0));
        assert_eq!(view_uv(0.0, 0.0, 2), (1.0, 1.0));
        assert_eq!(view_uv(0.0, 0.0, 3), (1.0, 0.0));
        assert_eq!(view_uv(0.5, 0.5, 3), (0.5, 0.5));
        // four quarters come round again
        let mut p = (0.5, 0.0);
        for _ in 0..4 {
            p = view_uv(p.0, p.1, 1);
        }
        assert_eq!(p, (0.5, 0.0));
    }

    #[test]
    fn tiles_keep_their_own_corners() {
        let mut t = Terrain::demo_course(4, 4, 1);
        t.ty.iter_mut().for_each(|v| *v = TT_ROUGH);
        t.corner.iter_mut().for_each(|c| *c = 1);
        // shared corners while the course has not set any
        assert_eq!(t.tile_levels(1, 1), [1, 1, 1, 1]);
        // tile (1, 1) flattened two steps up: its patch and the ground under it follow, the neighbour keeps the shared corners
        t.tile_corner = vec![[1; 4]; 16];
        t.tile_corner[5] = [3; 4];
        assert_eq!(t.patch_heights(1, 1), [[3.0 * HEIGHT_STEP; 3]; 3]);
        let (cx, cz) = t.tile_centre(1, 1);
        assert_eq!(t.height_at(cx, cz), 3.0 * HEIGHT_STEP);
        let (nx, nz) = t.tile_centre(2, 1);
        assert_eq!(t.height_at(nx, nz), HEIGHT_STEP);
        // a slope: the edge midpoints and the centre are the averages of the corners
        t.tile_corner[10] = [0, 2, 0, 2];
        assert_eq!(t.patch_heights(2, 2)[1], [0.0, HEIGHT_STEP, 2.0 * HEIGHT_STEP]);
    }

    #[test]
    fn blend_lookup_matches_original_table() {
        assert_eq!(blend_variation(0, 0, 0), 0);
        // a different class: code 4 -> raw 2 -> variation 4; b alone: code 1 -> raw 0 -> 0; all three: code 7 -> raw 3 -> 3.
        assert_eq!(blend_variation(1, 0, 0), 4);
        assert_eq!(blend_variation(0, 1, 0), 0);
        assert_eq!(blend_variation(1, 1, 1), 3);
        assert_eq!(blend_variation(2, 2, 2), 7);
    }

    #[test]
    fn course_text_roundtrip() {
        let mut t = Terrain::demo_course(12, 10, 3);
        t.path_kind[5] = 2;
        t.set_wall(2, 2, 1, true);
        let back = Terrain::from_course_text(&t.to_course_text(), &t).unwrap();
        assert_eq!(back.ty, t.ty);
        assert_eq!(back.corner, t.corner);
        assert_eq!(back.path_kind, t.path_kind);
        assert_eq!(back.wall_mask, t.wall_mask);
        assert!(back.wall_at(3, 2, 3));
    }

    #[test]
    fn exe_light() {
        let l = light_direction();
        assert!((l[0] + 0.7570).abs() < 1e-3 && (l[1] - 0.6409).abs() < 1e-3 && (l[2] + 0.1271).abs() < 1e-3, "{l:?}");
        let park = parse_lighting("#AMBIENT\r\n200 200 180\r\n#DIFFUSE\r\n240 240 240\r\n#SPECULAR\r\n255 255 245\r\n#HIGHLIGHT\r\nx0x");
        // facing away from the light: the ambient terms only
        let back = park.shade([-l[0], -l[1], -l[2]]);
        assert!((back[0] - (0.04 + 0.2 * 200.0 / 255.0)).abs() < 1e-5);
        // facing it: ambient and full diffuse; the light is almost square to the viewer, so the highlight adds little
        let full = 0.04 + 0.2 * 200.0 / 255.0 + 0.8 * 240.0 / 255.0;
        let lit = park.shade(l);
        assert!(lit[0] > full && lit[0] < full + 0.01, "{lit:?}");
        // flat ground at the 800 x 600 view's pitch (38.68 degrees): about 0.56
        let (s, c) = 38.682186f32.to_radians().sin_cos();
        let ground = park.shade([0.0, c, s]);
        assert!((ground[0] - 0.56).abs() < 0.02, "{ground:?}");
    }

    #[test]
    fn elevation_edits_as_the_exe() {
        let mut t = Terrain::demo_course(8, 8, 1);
        t.corner.iter_mut().for_each(|c| *c = 2); // the exe's height 5 everywhere
                                                  // a vertex: one step, nothing spreads
        t.edit_elevation(0, 4, 4, true, false);
        assert_eq!((t.corner_at(4, 4), t.corner_at(3, 4), t.corner_at(5, 4)), (3, 2, 2));
        // raising stops at 13 (ours 10); lowering on land that is not hilly is capped at 10 (ours 7)
        t.corner[(4 * 9 + 4) as usize] = 10;
        t.edit_elevation(0, 4, 4, true, false);
        assert_eq!(t.corner_at(4, 4), 10);
        t.edit_elevation(0, 4, 4, false, false);
        assert_eq!(t.corner_at(4, 4), 7);
        t.corner[(4 * 9 + 4) as usize] = 10;
        t.edit_elevation(0, 4, 4, false, true);
        assert_eq!(t.corner_at(4, 4), 9);
        // the 2 x 2 block: its lowest corners go up together
        t.corner.iter_mut().for_each(|c| *c = 2);
        t.corner[(3 * 9 + 5) as usize] = 4;
        t.edit_elevation(1, 4, 4, true, false);
        assert_eq!([t.corner_at(4, 3), t.corner_at(5, 3), t.corner_at(4, 4), t.corner_at(5, 4)], [3, 4, 3, 3]);
        t.edit_elevation(1, 4, 4, false, false);
        assert_eq!([t.corner_at(4, 3), t.corner_at(5, 3), t.corner_at(4, 4), t.corner_at(5, 4)], [3, 3, 3, 3]);
        // the area: corners further below the new centre than the kernel allows come up one
        t.corner.iter_mut().for_each(|c| *c = 0);
        for _ in 0..4 {
            t.edit_elevation(2, 4, 4, true, false);
        }
        assert_eq!(t.corner_at(4, 4), 4);
        assert_eq!(t.corner_at(5, 4), 3, "kernel 1 next to the centre");
        assert_eq!(t.corner_at(6, 6), 0, "kernel 6 in the corner");
        assert_eq!(t.corner_at(6, 4), 1, "kernel 3 two corners out");
        // the exe's kernel is not symmetric: 3 at (+1, +2) but 4 at (+1, -2)
        assert_eq!((t.corner_at(5, 6), t.corner_at(5, 2)), (1, 0));
    }

    #[test]
    fn tile_has_eight_triangles() {
        let t = Terrain::demo_course(10, 10, 9);
        let mut v = Vec::new();
        build_tile_triangles(&t, 4, 4, &mut v);
        assert_eq!(v.len(), 8);
        assert!(v.iter().all(|tri| tri.v.iter().all(|p| p.ny >= 0.0)));
    }

    /// Issue #112: Terrain.dll sums the face normals of every triangle that meets a vertex, the neighbours' too, so the
    /// vertices two tiles share get the same normal and a hill is shaded smoothly across tile edges, not in hard tiles.
    #[test]
    fn vertex_normals_are_smooth_across_tiles() {
        let mut t = Terrain::demo_course(10, 10, 9);
        t.ty.iter_mut().for_each(|v| *v = TT_ROUGH);
        t.corner.iter_mut().for_each(|c| *c = 0);
        // a hill top at corner (5, 5): every tile round it has one raised corner
        t.raise_corner(5, 5, 3);
        let n = |t: &Terrain, x: i32, y: i32, j: usize, k: usize| vertex_normals(t, x, y)[j][k];
        let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-5);
        // the hill top, as the four tiles meeting there have it: straight up
        for (x, y, j, k) in [(4, 4, 2, 2), (5, 4, 2, 0), (4, 5, 0, 2), (5, 5, 0, 0)] {
            assert!(close(n(&t, x, y, j, k), [0.0, 1.0, 0.0]), "{x},{y}: {:?}", n(&t, x, y, j, k));
        }
        // the edge midpoint between tiles (4, 4) and (5, 4), and the corner (5, 4) the four tiles share
        assert!(close(n(&t, 4, 4, 1, 2), n(&t, 5, 4, 1, 0)));
        for (x, y, j, k) in [(4, 3, 2, 2), (5, 3, 2, 0), (4, 4, 0, 2), (5, 4, 0, 0)] {
            assert!(close(n(&t, x, y, j, k), n(&t, 5, 4, 0, 0)));
        }
        // a corner sums the unit normals of the eight triangles round it
        let mut sum = [0f32; 3];
        for (x, y, j, k) in [(4, 4, 2, 2), (5, 4, 2, 0), (4, 5, 0, 2), (5, 5, 0, 0)] {
            for (f, ix) in tile_face_normals(&t, x, y).iter().zip(&TILE_TRIS) {
                if ix.contains(&(j, k)) {
                    (0..3).for_each(|c| sum[c] += f[c]);
                }
            }
        }
        assert!(sum[1] > 7.0 && sum[1] < 8.0);
        // the port's earlier per-tile normals (Enhanced graphics): a tile sees only its own slope there
        t.own_tile_normals = true;
        assert!(!close(n(&t, 5, 5, 0, 0), [0.0, 1.0, 0.0]));
        assert!(!close(n(&t, 4, 4, 1, 2), n(&t, 5, 4, 1, 0)));
        // and build_tile_triangles hands the vertices these normals
        t.own_tile_normals = false;
        let mut v = Vec::new();
        build_tile_triangles(&t, 5, 5, &mut v);
        let top = v[0].v[0];
        assert!(close([top.nx, top.ny, top.nz], [0.0, 1.0, 0.0]));
    }

    /// Flat ground keeps the straight-up normal with either rule (Classic pixels on flat land do not change).
    #[test]
    fn flat_ground_normals_point_up() {
        let mut t = Terrain::demo_course(10, 10, 9);
        t.corner.iter_mut().for_each(|c| *c = 0);
        t.ty.iter_mut().for_each(|v| *v = TT_ROUGH);
        for own in [false, true] {
            t.own_tile_normals = own;
            assert!(vertex_normals(&t, 3, 3).iter().flatten().all(|n| *n == [0.0, 1.0, 0.0]));
        }
    }
}
