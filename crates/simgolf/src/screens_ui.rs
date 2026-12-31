//! The clubhouse and record screens: SELECT THE NEXT PAIR OF GOLFERS (clubhouse), the golfers list and the golfer card,
//! the Professional Accomplishments board (F10 and after each accomplishment), the year-end report and the Membership
//! Roster (F9). Positions follow the exe's 800 x 600 layouts (docs/PUBLISHER_EXE_NOTES.md, "The clubhouse and the golfer
//! screens"; the golfer card from docs/DECODE_GOLFERCARD.md, DECODE_CARDS2.md, DECODE_CARDS3.md and DECODE_FACES.md); the
//! art is the disc's.

use crate::app::*;
use crate::gfx::Gfx;
use crate::render::Rect;
use crate::ui::{load_pcx, load_pcx_alpha, rgb, rgba, text_width, wrap_text, Image, Screen as Ui};
use sg_core::bodies::{Outfit, Swaps};
use sg_core::golfer::{flag, SLOTS};
use sg_core::lang::{tr, trf};
use std::collections::HashMap;

/// The interface art these screens use.
#[derive(Default)]
pub struct Art {
    pub pair_base: Image,
    pub pair_buttons: Image,
    pub board: Image,
    pub trophy: Image,
    pub tacs: Image,
    pub endo: Image,
    pub roster: Image,
    /// memberRoster_buttons (tier balls, hole icons, arrow hover pieces) and memberRoster_scrollbar (the track).
    pub roster_buttons: Image,
    pub roster_scroll: Image,
    /// GolferStats: the golfer card's plates and its round buttons (with its alpha sheet).
    pub stats: Image,
    /// TransPopups: the translucent dialog frame, the skill rows and pads, the balls (with its alpha sheet).
    pub trans: Image,
    /// s_TransPopups: the masks the translucent fills darken through (the dialog frame's 3 x 3 cuts, the strip's square).
    pub trans_shadow: Image,
    /// PopUpIcons: the five 90 x 80 message icons (trophy, star, book, exclamation, laurel ball).
    pub popup_icons: Image,
    /// The stock heads by gender (0 women, 1 men, as `Person::male_bit`): the 140 x 140 ball portraits and the 90 x 120
    /// expression cells; then the custom portraits found in Heads/ (140 x 420 each), in file name order.
    pub halo: [Image; 2],
    pub expr: [Image; 2],
    pub heads: [Vec<Image>; 2],
    /// The extra expressions of each custom head (`expressions`), in `heads` order; empty for most.
    pub more: [Vec<Expressions>; 2],
    /// Where each custom head's 140 x 420 picture comes from: its file and the picture's offset in it (0 for Heads/*.pcx,
    /// after the *PCXFILE marker in a character file). Saving a character copies it (0x437910).
    pub head_src: [Vec<(std::path::PathBuf, usize)>; 2],
    /// Customise Golfer: the backgrounds (women, men), its buttons, the face picker and the preview window.
    pub cust_bg: [Image; 2],
    pub cg: Image,
    pub head_select: Image,
    pub head_body: Image,
    /// Bodies/Barrel.pcx (60 x 120, cut by 0x445860 into object 0x5787a0): drawn under a child in the preview.
    pub barrel: Image,
    /// InfoButtons (with its alpha sheet): the generic popup's 3 x 3 frame (cuts 0x561810 at (200 + 17 col, 17 row)) and
    /// its checkboxes (cuts 0x561260 at (300 + 50 k, 0), 26 x 26).
    pub info_buttons: Image,
    /// The generic popup's unchosen radio ball: TransPopups' dim ball (400, 300) through the alpha of the lit ball's cell
    /// (300, 300), as 0x46d6e0 pairs colour sprite 0x5678b8[2] with mask 0x56a7b8[0].
    pub radio_dim: Image,
    /// The 60 x 120 body stills (Bodies/*.pcx) by body index 0..8, then their small (child) twins; recoloured on use.
    body_pcx: Vec<Option<Vec<u8>>>,
    bodies: HashMap<(usize, Outfit), Image>,
}

/// A custom head's strips after its own (docs/MODDING.md, "Golfer faces"): 140 x 420 each, three faces.
pub type Expressions = [Option<Image>; 3];

/// The extra strips of the custom head `file` (a name in Heads/): Heads/Expressions/<name>_2.pcx to _4.pcx. The original
/// and older versions read only the .pcx files in Heads/ itself, so they see just the head.
fn expressions(g: &mut Gfx, app: &App, file: &str) -> Expressions {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    [2, 3, 4].map(|n| {
        let p = app.game_path(&format!("Heads/Expressions/{stem}_{n}.pcx"));
        load_pcx(g, &p, true, None).filter(|i| i.w == 140.0 && i.h == 420.0)
    })
}

/// The face a golfer pulls: the original's (0 happy, 1 neutral, 2 upset) and the
/// one of twelve (`Club::expression`) that a face with those pictures shows instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub base: usize,
    pub more: Option<usize>,
}

impl From<usize> for Look {
    fn from(base: usize) -> Look {
        Look { base, more: None }
    }
}

impl App {
    /// The face golfer `gi` pulls now.
    pub fn golfer_face(&self, gi: usize) -> Look {
        Look { base: self.club.attitude(gi) as usize, more: Some(self.club.expression(gi)) }
    }
}

/// Body still files by the exe's body index (0..3 men, 5..8 women, docs/DECODE_CUSTOMISE.md 3.3).
const BODY_FILES: [&str; 9] = ["MalePLS", "MaleKLS", "MalePSS", "MaleSSS", "", "FemalePLS", "FemaleSSS", "FemalePSS", "FemaleSkTT"];

impl Art {
    pub fn load(g: &mut Gfx, app: &App) -> Art {
        let p = |rel: &str| app.game_path(&format!("Interface/{rel}"));
        let plain = |g: &mut Gfx, rel: &str| load_pcx(g, &p(rel), false, None).unwrap_or_default();
        let keyed = |g: &mut Gfx, rel: &str| load_pcx(g, &app.game_path(rel), true, Some(0xf800f8)).unwrap_or_default();
        let alpha = |g: &mut Gfx, rel: &str, a: &str| load_pcx_alpha(g, &p(rel), &p(a)).unwrap_or_default();
        let mut heads: [Vec<Image>; 2] = [Vec::new(), Vec::new()];
        let mut head_src: [Vec<(std::path::PathBuf, usize)>; 2] = [Vec::new(), Vec::new()];
        let mut more: [Vec<Expressions>; 2] = [Vec::new(), Vec::new()];
        let mut files = sg_core::fsutil::list_dir(app.game_path("Heads"));
        files.sort();
        for f in files {
            let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let gender = match name.chars().next() {
                Some('F' | 'f') => 0,
                Some('M' | 'm') => 1,
                _ => continue,
            };
            // the exe takes custom heads until its count reaches 0x48
            if !name.to_ascii_lowercase().ends_with(".pcx") || heads[gender].len() >= 0x48 - 19 {
                continue;
            }
            if let Some(img) = load_pcx(g, &f, true, None).filter(|i| i.w == 140.0 && i.h == 420.0) {
                heads[gender].push(img);
                head_src[gender].push((f.clone(), 0));
                more[gender].push(expressions(g, app, &name));
            }
        }
        let mut body_pcx = Vec::new();
        for suffix in ["", "_sm"] {
            for name in BODY_FILES {
                let path = app.game_path(&format!("Bodies/{name}{suffix}.pcx"));
                body_pcx.push(if name.is_empty() { None } else { sg_core::fsutil::read_file(path) });
            }
        }
        Art {
            pair_base: plain(g, "PairBase.pcx"),
            pair_buttons: load_pcx(g, &p("PairButtons.pcx"), true, None).unwrap_or_default(),
            board: plain(g, "bulletinboard&mantlewood.pcx"),
            trophy: alpha(g, "TROPHYparts.pcx", "TROPHYparts_A.pcx"),
            tacs: alpha(g, "tacs&tees.pcx", "tacs&tees_A.pcx"),
            endo: alpha(g, "infoscreens/ENDoYEAR.pcx", "infoscreens/ENDoYEAR_alpha.pcx"),
            roster: alpha(g, "infoscreens/memberRoster.pcx", "infoscreens/memberRoster_alpha.pcx"),
            roster_buttons: load_pcx(g, &p("infoscreens/memberRoster_buttons.pcx"), true, None).unwrap_or_default(),
            roster_scroll: load_pcx(g, &p("infoscreens/memberRoster_scrollbar.pcx"), true, None).unwrap_or_default(),
            stats: alpha(g, "GolferStats.pcx", "GolferStats_A.pcx"),
            trans: alpha(g, "TransPopups.pcx", "TransPopups_A.pcx"),
            trans_shadow: load_pcx(g, &p("s_TransPopups.pcx"), true, None).unwrap_or_default(),
            popup_icons: alpha(g, "PopUpIcons.pcx", "PopUpIcons_A.pcx"),
            halo: [keyed(g, "Heads/golfballhalopage_female.pcx"), keyed(g, "Heads/golfballhalopage_male .pcx")],
            expr: [keyed(g, "Heads/sim_FEMALE_all_expressionsflat.pcx"), keyed(g, "Heads/sim_MALE_all_expressionsflat.pcx")],
            heads,
            more,
            head_src,
            cust_bg: [plain(g, "CustGolfBckgrnd.pcx"), plain(g, "CustGlfBckMale.pcx")],
            cg: keyed(g, "Interface/CGButtons.pcx"),
            head_select: keyed(g, "Interface/HeadSelect.pcx"),
            head_body: keyed(g, "Interface/HeadBodyBck.pcx"),
            barrel: keyed(g, "Bodies/Barrel.pcx"),
            info_buttons: alpha(g, "InfoButtons.pcx", "InfoButtons_A.pcx"),
            radio_dim: crate::ui::load_pcx_cell(g, &p("TransPopups.pcx"), &p("TransPopups_A.pcx"), (400, 300), (300, 300), 30, 30)
                .unwrap_or_default(),
            body_pcx,
            bodies: HashMap::new(),
        }
    }

    /// The custom head of a character file's embedded portrait (0x437fa0: a head byte of 20 or more takes the next custom
    /// slot of the gender, while there is room below 0x48): its head index, registering the picture on first use.
    pub fn portrait_head(&mut self, g: &mut Gfx, file: &std::path::Path, female: bool) -> Option<u8> {
        let gi = (!female) as usize;
        if let Some(k) = self.head_src[gi].iter().position(|(f, off)| f == file && *off > 0) {
            return Some(19 + k as u8);
        }
        if self.heads[gi].len() >= 0x48 - 19 {
            return None;
        }
        let b = sg_core::fsutil::read_file(file)?;
        let off = b.windows(8).position(|w| w == b"*PCXFILE")? + 8;
        let mut img = sg_core::assets::decode_pcx(&b[off..]).ok().filter(|i| i.w == 140 && i.h == 420)?;
        for p in img.px.as_chunks_mut::<4>().0 {
            if p[0] == 255 && p[1] == 0 && p[2] == 255 {
                p[3] = 0;
            }
        }
        let im = Image { tex: Some(g.texture(&img, false)), w: 140.0, h: 420.0 };
        self.heads[gi].push(im);
        self.more[gi].push(Default::default());
        self.head_src[gi].push((file.to_path_buf(), off));
        Some(18 + self.heads[gi].len() as u8)
    }

    /// The custom head of a world pack's person (sg_core::worldfolk), registering the picture on first use.
    pub fn world_head(&mut self, g: &mut Gfx, portrait: &str, female: bool) -> Option<u8> {
        let gi = (!female) as usize;
        let key = std::path::Path::new(portrait);
        if let Some(k) = self.head_src[gi].iter().position(|(f, _)| f == key) {
            return Some(19 + k as u8);
        }
        if self.heads[gi].len() >= 0x48 - 19 {
            return None;
        }
        let img = sg_core::worldfolk::portrait(portrait)?;
        // (a sharper picture is drawn at the same size)
        let tex = if img.w > 140 { g.texture_hd(&img) } else { g.texture(&img, false) };
        self.heads[gi].push(Image { tex: Some(tex), w: 140.0, h: 420.0 });
        self.more[gi].push(Default::default());
        self.head_src[gi].push((key.to_path_buf(), 0));
        Some(18 + self.heads[gi].len() as u8)
    }

    /// Stock heads plus the custom portraits of a gender (0 women, 1 men): the face picker's count.
    pub fn head_count(&self, gender: usize) -> usize {
        19 + self.heads[gender.min(1)].len()
    }

    /// A body still (body index 0..8, the small twin for a child) in an outfit's colours: the composed golfer palette
    /// (sg_core::bodies) put in place of the file's own, index 255 kept as the transparent key.
    pub fn body(&mut self, g: &mut Gfx, swaps: &Swaps, look: usize, child: bool, o: Outfit) -> Option<Image> {
        let k = (look.min(8) + if child { 9 } else { 0 }, o);
        if let Some(i) = self.bodies.get(&k) {
            return Some(*i);
        }
        let mut d = self.body_pcx.get(k.0)?.clone()?;
        if let Some(mut pal) = swaps.compose(&o) {
            pal[765..768].copy_from_slice(&[255, 0, 255]);
            let n = d.len();
            if n > 768 {
                d[n - 768..].copy_from_slice(&pal);
            }
        }
        let mut img = sg_core::assets::decode_pcx(&d).ok()?;
        for px in img.px.as_chunks_mut::<4>().0 {
            if px[0] >= 248 && px[1] == 0 && px[2] >= 248 {
                px[3] = 0;
            }
        }
        let im = Image { tex: Some(g.texture(&img, false)), w: img.w as f32, h: img.h as f32 };
        self.bodies.insert(k, im);
        Some(im)
    }

    /// A ball portrait (0x45c200 in its ball mode): the golf ball piece of TransPopups with the head's 140 x 140 cell on top,
    /// both at (x, y). `e` is the expression (0 happy, 1 neutral, 2 angry, or a `Look`).
    #[allow(clippy::too_many_arguments)]
    pub fn ball_head(&self, g: &mut Gfx, s: &Ui, female: bool, head: u8, e: impl Into<Look>, x: f32, y: f32) {
        s.image_part(g, &self.trans, x, y, 0.0, 300.0, 140.0, 140.0);
        self.halo_cell(g, s, female, head, e, x, y);
    }

    /// The head's 140 x 140 cell alone: a stock head from the halo page, a custom one from its own portrait file.
    #[allow(clippy::too_many_arguments)]
    pub fn halo_cell(&self, g: &mut Gfx, s: &Ui, female: bool, head: u8, e: impl Into<Look>, x: f32, y: f32) {
        self.halo_cell_in(g, s, female, head, e, (x, y, 140.0, 140.0));
    }

    /// `halo_cell` stretched over `dst` (x, y, w, h); a negative width mirrors it about x.
    #[allow(clippy::too_many_arguments)]
    pub fn halo_cell_in(&self, g: &mut Gfx, s: &Ui, female: bool, head: u8, e: impl Into<Look>, dst: (f32, f32, f32, f32)) {
        let gi = (!female) as usize;
        let look = e.into();
        let e = look.base.min(2) as f32;
        // a face pack's extra expression, when the look asks for one and the face has it
        if let Some((strip, row)) = look.more.map(|m| (m / 3, m % 3)) {
            if let Some(more) = (head as usize).checked_sub(19).and_then(|k| self.more[gi].get(k)) {
                // the first strip is the face itself
                let img = if strip == 0 { self.heads[gi].get(head as usize - 19) } else { more.get(strip - 1).and_then(|i| i.as_ref()) };
                if let (true, Some(img)) = (more.iter().any(|i| i.is_some()), img) {
                    s.image_scaled(g, img, dst, (0.0, row as f32 * 140.0, 140.0, 140.0));
                    return;
                }
            }
        }
        if head < 19 {
            let (sx, sy) = ((head / 2) as f32 * 140.0, (head & 1) as f32 * 420.0 + e * 140.0);
            s.image_scaled(g, &self.halo[gi], dst, (sx, sy, 140.0, 140.0));
        } else if let Some(img) = self.heads[gi].get(head as usize - 19) {
            s.image_scaled(g, img, dst, (0.0, e * 140.0, 140.0, 140.0));
        }
    }

    /// A head over its body (0x45c200 mode 1) for person record `p` (roster index `id`, body index `look`): the body still
    /// at (x + 19, y + 76), then the head, a stock head's 90 x 120 expression cell at (x, y - 20) or a custom head's 140
    /// cell at (x - 20, y - 20).
    #[allow(clippy::too_many_arguments)]
    pub fn head_over_body(
        &mut self,
        g: &mut Gfx,
        s: &Ui,
        swaps: &Swaps,
        p: &sg_core::roster::Person,
        o: Outfit,
        id: usize,
        look: usize,
        e: usize,
        x: f32,
        y: f32,
    ) {
        if let Some(b) = self.body(g, swaps, look, p.fixed & 8 != 0, o) {
            s.image(g, &b, x + 19.0, y + 76.0);
        }
        let head = p.head_index(id);
        if head < 19 {
            let (sx, sy) = ((head / 2) as f32 * 100.0, (head & 1) as f32 * 372.0 + [4.0, 128.0, 252.0][e.min(2)]);
            s.image_part(g, &self.expr[p.male_bit() as usize], x, y - 20.0, sx, sy, 90.0, 120.0);
        } else {
            self.halo_cell(g, s, p.female(), head, e, x - 20.0, y - 20.0);
        }
    }

    /// The translucent fill (0x40ca10): 16 x 16 tiles from (x, y) over w x h, each darkening the screen through a mask cut of
    /// s_TransPopups (0x4740f0 with the colour table 0x824148's first part, which halves every channel). The dialog frame
    /// (`frame`) takes the 3 x 3 cuts at (17 col, 17 row) by the tile's place (first, middle, last column and row: the rounded
    /// corners); the ticker strip takes the square at (317, 0) for every tile (object 0x5a5554).
    pub fn trans_fill(&self, g: &mut Gfx, s: &Ui, x: f32, y: f32, w: f32, h: f32, frame: bool) {
        self.shade_fill(g, s, x, y, w, h, frame, 0.5);
    }

    /// `trans_fill` darkening by `a` (1 for the solid black of a frame called with its last argument 1).
    fn shade_fill(&self, g: &mut Gfx, s: &Ui, x: f32, y: f32, w: f32, h: f32, frame: bool, a: f32) {
        let dark = rgba(0.0, 0.0, 0.0, a);
        if self.trans_shadow.tex.is_none() {
            s.fill(g, x, y, w, h, dark);
            return;
        }
        // (a tile that is both first and last takes the last cut, as the exe tests the end second)
        let place = |v: f32, start: f32, end: f32| {
            if v + 16.0 >= end {
                2.0
            } else if v == start {
                0.0
            } else {
                1.0
            }
        };
        let mut tx = x;
        while tx < x + w {
            let mut ty = y;
            while ty < y + h {
                let (sx, sy) = if frame { (17.0 * place(tx, x, x + w), 17.0 * place(ty, y, y + h)) } else { (317.0, 0.0) };
                s.image_part_tint(g, &self.trans_shadow, tx, ty, sx, sy, 16.0, 16.0, dark);
                ty += 16.0;
            }
            tx += 16.0;
        }
    }

    /// The translucent dialog frame (0x40cef0 with TransPopups): a width or height that is not a multiple of 16 grows to the
    /// next 15 mod 16 and the frame moves back by half of what was added; then the fill and the
    /// 3 x 3 border of 16 x 16 pieces (cuts at (17 col, 17 row)): a corner at each end, (w - 17) / 16 top and bottom pieces
    /// from x + 16 when w passes 32, as many side pieces down from y + 16 when h does.
    pub fn trans_frame(&self, g: &mut Gfx, s: &Ui, x: f32, y: f32, w: f32, h: f32) {
        self.frame_box(g, s, x, y, w, h, 0.5);
    }

    /// The same frame filled solid black: the stats cards call 0x40cef0 with a last argument of 1, and footage of the
    /// original shows their inside black over the course and the trophy room alike.
    pub fn solid_frame(&self, g: &mut Gfx, s: &Ui, x: f32, y: f32, w: f32, h: f32) {
        self.frame_box(g, s, x, y, w, h, 1.0);
    }

    fn frame_box(&self, g: &mut Gfx, s: &Ui, x: f32, y: f32, w: f32, h: f32, a: f32) {
        let (x, w) = crate::message_ui::round16(x, w);
        let (y, h) = crate::message_ui::round16(y, h);
        self.shade_fill(g, s, x, y, w, h, true, a);
        if self.trans.tex.is_none() {
            return;
        }
        let t = &self.trans;
        let piece = |g: &mut Gfx, col: usize, row: usize, dx: f32, dy: f32| {
            s.image_part(g, t, dx, dy, 17.0 * col as f32, 17.0 * row as f32, 16.0, 16.0);
        };
        let (r, b) = (x + w - 16.0, y + h - 16.0);
        piece(g, 0, 0, x, y);
        if w - 16.0 > 16.0 {
            for k in 1..=((w as i32 - 17) >> 4) {
                piece(g, 1, 0, x + 16.0 * k as f32, y);
                piece(g, 1, 2, x + 16.0 * k as f32, b);
            }
        }
        if h - 16.0 > 16.0 {
            for k in 1..=((h as i32 - 17) >> 4) {
                piece(g, 0, 1, x, y + 16.0 * k as f32);
                piece(g, 2, 1, r, y + 16.0 * k as f32);
            }
        }
        piece(g, 2, 0, r, y);
        piece(g, 2, 2, r, b);
        piece(g, 0, 2, x, b);
    }
}

/// The golfer card's own state: the story page (0x824144), the button under the pointer and for how many frames, the
/// pointer, and a golfer picked up by Move/Eject Golfer.
#[derive(Clone, Debug, Default)]
pub struct CardUi {
    pub story: bool,
    pub hover: i32,
    pub frames: u32,
    pub mouse: (f32, f32),
    pub held: Option<usize>,
}

/// Take Snapshot's SimFoto (the main frame at 0x4185bb, saved by 0x431d20): a white-bordered photo framed around the golfer
/// and his pair slot, captioned, written to the snapshots folder and held on screen until a click or a key.
#[derive(Clone, Copy, Debug)]
pub struct SimFoto {
    pub slot: usize,
    /// Frames drawn so far (the photo is taken after the golfers' next tick, so their remarks show) and whether the file
    /// has been written.
    pub frames: u32,
    pub saved: bool,
}

/// The great-shot SimFoto (0x407e00) while it is up: the golfer, a bad shot (red border), the message, the framed points'
/// bounds (left, top, right, bottom, before the 40 pixel margin), the shot's ground track and flight on screen, whether it
/// waits for a click (with the message box) or goes after one frame, its date stamp and whether it has been drawn.
#[derive(Clone, Debug)]
pub struct GreatShot {
    pub g: usize,
    pub bad: bool,
    pub text: String,
    pub rect: (i32, i32, i32, i32),
    pub ground: Vec<(i32, i32)>,
    pub air: Vec<(i32, i32)>,
    pub held: bool,
    pub date: String,
    pub shown: bool,
}

/// The golfer's face with the words of a great shot, or of a bad one.
fn shot_face(bad: bool) -> u8 {
    use sg_core::golfer::face;
    if bad {
        face::UPSET
    } else {
        face::HAPPY
    }
}

use crate::hud_ui::MONTH_KEYS as MONTHS;

/// The board's handwritten to-do strips on tacs&tees, one per accomplishment class (cut table 0x4c2d38, x y w h).
const TODO_LABELS: [(f32, f32, f32, f32); 22] = [
    (400.0, 97.0, 135.0, 22.0),
    (400.0, 133.0, 117.0, 21.0),
    (400.0, 168.0, 125.0, 21.0),
    (400.0, 207.0, 124.0, 18.0),
    (400.0, 239.0, 133.0, 20.0),
    (400.0, 273.0, 135.0, 21.0),
    (400.0, 310.0, 137.0, 20.0),
    (400.0, 341.0, 129.0, 25.0),
    (400.0, 381.0, 133.0, 32.0),
    (400.0, 413.0, 110.0, 22.0),
    (400.0, 448.0, 112.0, 24.0),
    (400.0, 480.0, 177.0, 37.0),
    (400.0, 519.0, 160.0, 35.0),
    (400.0, 556.0, 141.0, 31.0),
    (610.0, 97.0, 129.0, 20.0),
    (610.0, 130.0, 180.0, 36.0),
    (610.0, 168.0, 161.0, 36.0),
    (610.0, 202.0, 144.0, 40.0),
    (610.0, 239.0, 144.0, 33.0),
    (610.0, 274.0, 142.0, 38.0),
    (610.0, 307.0, 144.0, 35.0),
    (610.0, 341.0, 155.0, 24.0),
];
/// The easy editions' strips for classes 0, 1 and 4: first dogleg right, dogleg left and par five hole (entries 22..24).
const TODO_ALT: [(f32, f32, f32, f32); 3] = [(610.0, 381.0, 132.0, 20.0), (610.0, 415.0, 126.0, 20.0), (610.0, 450.0, 109.0, 21.0)];
// the exe shows no status text for Platinum
const LEVELS: [&str; 6] = ["", "STR_MEMBER_VISITOR", "STR_MEMBER_MEMBER", "STR_MEMBER_SILVER", "STR_MEMBER_GOLD", ""];

/// The five trait words of the person record's byte +0x20 (pointer table 0x4c2864).
pub const TRAIT_WORDS: [&str; 5] = ["STR_TRAIT_NEAT", "STR_TRAIT_OUTGOING", "STR_TRAIT_ACTIVE", "STR_TRAIT_PLAYFUL", "STR_TRAIT_NICE"];
/// The three skill class words (table 0x4c2858, "length" first).
pub const CLASS_WORDS: [&str; 3] = ["STR_CLASS_LENGTH", "STR_CLASS_ACCURACY", "STR_CLASS_IMAGINATION"];

/// The fonts of the card and the dialogs: heading 0x519928 (Manual SSi Bold 20), body 0x51b360 (Manual SSi Bold 15) and
/// small 0x519fd8 (Arial Bold 10); the sizes pick the faces (see `ui::Fnt`).
pub const LARGE: f32 = crate::ui::F_MANUAL20.px;
pub const BODY: f32 = crate::ui::F_MANUAL15.px;
pub const SMALL: f32 = crate::ui::F_ARIAL10.px;
/// The room of the golfer card's identity lines (the port's own, issue #164), centred on x 420: the plate's middle panel
/// (about x 294 to 542) and its frame, as wide as the widest English line ("This is the best course I've ever played!" in
/// quotes, 256 pixels in Manual SSi 15). A wider line (a translation) is drawn a little smaller or cut.
const CARD_ID_ROOM: f32 = 256.0;
/// The room of a bar's name on the golfer card (issue #164): the bar's 80 pixels and a little either side, centred on x
/// 586 inside the card's right edge.
const CARD_BAR_ROOM: f32 = 86.0;
/// The room of a skill's name in its pill on the pro's skills card and the skills dialog (issue #164): from the name's x,
/// 56 pixels into the 191 pixel pill, to where its round end starts. "High Backspin Shot" is 126 pixels wide.
pub(crate) const SKILL_PILL_ROOM: f32 = 133.0;

/// The rooms of the words of the Membership Roster's legend (the port's own, issue #164), centred on their x: a pill on the
/// art (90 pixels, 45 either side of the word's middle) and a little more, clear of the entry's mark (from 67 to 51 left of
/// the middle) and of the next one's. The member levels' words have more room between their marks ("Silver Member" is 98
/// pixels wide in the free set's face); Photo Opp and Happy Ending sit between the camera and the heart, and the heart and
/// the window's frame by the OK tick.
const ROSTER_LEGEND_ROOMS: [f32; 6] = [100.0, 100.0, 100.0, 100.0, 94.0, 94.0];
/// The legend's pills' height (from y 530, the words' tops at 536 in their middle), for words on two lines.
const ROSTER_PILL_H: f32 = 26.0;

fn black() -> [f32; 4] {
    rgb(0.05, 0.05, 0.1)
}

/// An exe colour word (15-bit RGB, 0RRRRRGGGGGBBBBB).
pub fn c15(v: u32) -> [f32; 4] {
    rgb(((v >> 10) & 31) as f32 / 31.0, ((v >> 5) & 31) as f32 / 31.0, (v & 31) as f32 / 31.0)
}

/// The exe places text by its top; ours draws from the baseline (exact metrics, see `ui::Fnt`).
pub fn top(y: f32, size: f32) -> f32 {
    crate::ui::top(y, size)
}

/// The exe's distance metric (0x467170).
pub fn dist(dx: f32, dy: f32) -> f32 {
    let (a, b) = (dx.abs(), dy.abs());
    if b < a {
        (b + 2.0 * a) / 2.0
    } else {
        (a + 2.0 * b) / 2.0
    }
}

/// Words joined with commas and "and" before the last.
pub fn and_list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [a] => a.to_string(),
        [rest @ .., last] => trf("STR_LIST_AND", &[("LIST", &rest.join(tr("STR_LIST_SEPARATOR"))), ("LAST", &last)]),
    }
}

/// The trait words of a person's trait byte.
pub fn trait_words(traits: u8) -> Vec<&'static str> {
    (0..5).filter(|b| traits & (1 << b) != 0).map(|b| tr(TRAIT_WORDS[b])).collect()
}

/// Good minus bad among a golfer's five newest reactions (0x45c420).
pub fn trend(gg: &sg_core::golfer::Golfer) -> i32 {
    gg.args[..5]
        .iter()
        .map(|&a| match a & 0xc000 {
            0x4000 => 1,
            0xc000 => -1,
            _ => 0,
        })
        .sum()
}

/// The golfer card's five bars: the label (the first is the string at 0x4d2120, "Fun") and the dark (unfilled) width; a long
/// dark part is bad in every row.
fn bars(gg: &sg_core::golfer::Golfer) -> [(&'static str, i32); 5] {
    [
        (tr("STR_CARD_FUN"), ((8 - gg.mood) * 10).clamp(0, 80)),
        (tr("STR_CARD_ATTITUDE"), ((4 - trend(gg)) * 10).clamp(0, 80)),
        (tr("STR_CARD_ENERGY"), (gg.fatigue / 4).clamp(0, 80)),
        (tr("STR_CARD_HUNGER"), (gg.hunger * 5 / 2).clamp(0, 80)),
        (tr("STR_CARD_THIRST"), (gg.thirst * 5 / 2).clamp(0, 80)),
    ]
}

/// A card button: id, GolferStats button row, icon top-left and hit centre.
type CardButton = (i32, usize, f32, f32, f32, f32);
/// The card's buttons in the single layout, then on the story page.
const CARD_BUTTONS: [[CardButton; 5]; 2] = [
    [
        (0, 0, 293.0, 237.0, 318.0, 262.0),
        (1, 2, 358.0, 237.0, 383.0, 262.0),
        (2, 3, 423.0, 237.0, 448.0, 262.0),
        (3, 4, 488.0, 237.0, 513.0, 262.0),
        (4, 5, 570.0, 237.0, 595.0, 262.0),
    ],
    [
        (0, 0, 269.0, 270.0, 294.0, 287.0),
        (5, 6, 334.0, 272.0, 359.0, 287.0),
        (2, 8, 399.0, 272.0, 424.0, 287.0),
        (3, 7, 464.0, 272.0, 489.0, 287.0),
        (4, 9, 526.0, 272.0, 545.0, 287.0),
    ],
];

/// The story page's first text line, and the lowest a line may reach before it runs into the round buttons.
const STORY_TOP: f32 = 182.0;
const STORY_END: f32 = 269.0;
/// The height of a story line, and how far the page may grow downwards for a long story: its buttons and the Profile
/// button under them stay clear of the dock's panels.
const STORY_LINE: f32 = 9.0;
const STORY_GROW: f32 = 144.0;

/// One exchange of a story: the hole, then the opening line and the reply, each with whether the card's golfer says it.
struct Exchange {
    hole: usize,
    says: [(String, bool); 2],
}

/// The story page's lines (x, y, text, said by the card's golfer) and how much taller than the art's page it is.
#[derive(Debug, Default, PartialEq)]
struct StoryPage {
    lines: Vec<(f32, f32, String, bool)>,
    grow: f32,
}

/// Lays out a story as the original does, stepping right 10 pixels a hole. The original's page holds only a short one (the
/// rest ran under the round buttons and off the page), so a longer one steps right by half as much, counted from its
/// first exchange, and then the page grows as far as `STORY_GROW`. Past that the oldest exchanges are left out.
fn layout_story(mut told: &[Exchange], wrap: impl Fn(&str, f32) -> Vec<String>) -> StoryPage {
    let lay = |told: &[Exchange], first: usize, step: f32| {
        let mut lines = Vec::new();
        let mut y = STORY_TOP;
        for e in told {
            let x = 248.0 + step * (e.hole - first) as f32;
            for (text, mine) in &e.says {
                // a line that would run under the partner's portrait goes on to the next
                for l in wrap(text, 548.0 - x) {
                    lines.push((x, y, l, *mine));
                    y += STORY_LINE;
                }
            }
            y += 1.0;
        }
        let end = lines.last().map_or(STORY_TOP, |l| l.1 + STORY_LINE);
        StoryPage { lines, grow: (end - STORY_END).max(0.0) }
    };
    let page = lay(told, 1, 10.0);
    if page.grow == 0.0 {
        return page;
    }
    loop {
        let page = lay(told, told[0].hole, 5.0);
        if page.grow <= STORY_GROW || told.len() < 2 {
            return page;
        }
        told = &told[1..];
    }
}

impl App {
    // ---- the clubhouse pair screen ------------------------------------------------------------------------------------

    /// Clicking the clubhouse opens the pair screen (not in a tournament, once a hole is open).
    pub fn open_pair_screen(&mut self) -> bool {
        if self.club.game & sg_core::golfer::game::TOURNAMENT != 0 || self.club.next_hole < 2 {
            return false;
        }
        self.pair_picks.clear();
        self.screen = Screen::Pair;
        self.hover = -1;
        true
    }

    /// The cell under the pointer: x from 6 to the frame width plus 335, y from 50 down (the exe's lower bound tests the
    /// width, so in effect there is none).
    fn pair_cell(vx: f32, vy: f32) -> i32 {
        if vx < 6.0 || vy < 50.0 || vx >= 329.0 + 335.0 {
            return -1;
        }
        let col = ((vx - 6.0) / 334.0) as i32;
        let row = ((vy - 50.0) / 136.0) as i32;
        row * 2 + col
    }

    pub fn pair_pointer(&mut self, vx: f32, vy: f32) {
        self.hover = Self::pair_cell(vx, vy);
    }

    pub fn pair_click(&mut self, vx: f32, vy: f32) {
        let list = self.club.waiting();
        let k = Self::pair_cell(vx, vy);
        if k >= 0 && (k as usize) < list.len() {
            let s = list[k as usize];
            if let Some(i) = self.pair_picks.iter().position(|&p| p == s) {
                self.pair_picks.remove(i);
            } else if self.pair_picks.len() < 2 {
                self.pair_picks.push(s);
            } else {
                self.ui_sound(0x18);
            }
            return;
        }
        if k >= 0 {
            // an empty cell
            self.ui_sound(0x18);
            return;
        }
        // a click outside the cells (or a key) closes the screen
        self.close_pair_screen();
    }

    pub fn close_pair_screen(&mut self) {
        self.screen = Screen::Play;
        let picks = std::mem::take(&mut self.pair_picks);
        if picks.is_empty() {
            return;
        }
        if picks.len() != 2 || !self.act(sg_core::action::Action::Pair { a: picks[0], b: picks[1] }) {
            self.ui_sound(0x18);
        }
    }

    pub fn draw_pair_screen(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        if self.art.pair_base.tex.is_some() {
            s.image(g, &self.art.pair_base, 0.0, 0.0);
        } else {
            s.fill(g, 0.0, 0.0, 800.0, 600.0, rgba(0.1, 0.1, 0.2, 0.95));
        }
        // fonts (0x459850): the title in 0x821020, the name in 0x821f08, the rest in 0x821ee8
        use crate::ui::{F_INFO14, F_INFO20, F_INFO_TITLE};
        s.put_centered_fit(g, F_INFO_TITLE, 338.0, 14.0, crate::ui::TITLE_ROOM, tr("STR_PAIR_TITLE"), black());
        let list = self.club.waiting();
        // the picked golfers' faces (0x459850): neutral, or with two picked happy when they share more than three of the
        // five traits and angry when they share fewer than two
        let mut expr = 1;
        if let [a, b] = self.pair_picks[..] {
            let t = |s: usize| self.club.roster.get(self.club.g[s].roster.max(0) as usize).map(|p| p.traits).unwrap_or(0);
            let same = 5 - ((t(a) ^ t(b)) & 0x1f).count_ones();
            if same < 2 {
                expr = 2;
            }
            if same > 3 {
                expr = 0;
            }
        }
        for (k, &slot) in list.iter().enumerate() {
            let bx = if k & 1 == 1 { 329.0 } else { 0.0 };
            let y = 50.0 + 136.0 * (k / 2) as f32;
            let picked = self.pair_picks.contains(&slot);
            let hovered = self.hover == k as i32;
            let src = if picked {
                272.0
            } else if hovered {
                136.0
            } else {
                0.0
            };
            if self.art.pair_buttons.tex.is_some() {
                s.image_part(g, &self.art.pair_buttons, bx + 6.0, y, 0.0, src, 329.0, 136.0);
            } else {
                s.fill(g, bx + 6.0, y, 325.0, 132.0, if picked { rgba(0.8, 0.7, 0.2, 0.6) } else { rgba(0.2, 0.2, 0.5, 0.8) });
            }
            // a hovered card's head and words sit a pixel higher than its plate
            let y = if hovered && !picked { y - 1.0 } else { y };
            let id = self.club.g[slot].roster.max(0) as usize;
            let p = self.club.roster.get(id).cloned().unwrap_or_default();
            // the head on the card's ball: a picked golfer's at full strength in the pair's expression, the others neutral at
            // 70 %
            let (k, row) = if picked { (1.0, expr) } else { (0.7, 1) };
            let gi = p.male_bit() as usize;
            let head = p.head_index(id);
            if head < 19 {
                let (sx, sy) = ((head / 2) as f32 * 140.0, (head & 1) as f32 * 420.0 + 140.0 * row as f32);
                s.image_part_tint(g, &self.art.halo[gi], bx, y + 4.0, sx, sy, 140.0, 140.0, rgb(k, k, k));
            } else if let Some(img) = self.art.heads[gi].get(head as usize - 19) {
                s.image_part_tint(g, img, bx, y + 4.0, 0.0, 140.0 * row as f32, 140.0, 140.0, rgb(k, k, k));
            }
            s.put_centered(g, F_INFO20, bx + 214.0, y + 9.0, &self.club.name(slot), black());
            s.put_centered(g, F_INFO14, bx + 262.0, y + 40.0, &p.job, black());
            s.put_centered(g, F_INFO14, bx + 262.0, y + 72.0, &trf("STR_PAIR_AGE", &[("AGE", &self.club.age(slot))]), black());
            s.put_centered(g, F_INFO14, bx + 262.0, y + 104.0, self.club.marital(slot), black());
            // the person's traits, one a line, centred on the card's height
            let words = trait_words(p.traits);
            let y0 = y + 36.0 + 9.0 * (5 - words.len()) as f32;
            for (i, w) in words.iter().enumerate() {
                s.put(g, F_INFO14, bx + 146.0, y0 + 18.0 * i as f32, w, black());
            }
        }
        g.flush();
    }

    // ---- golfers list and golfer card ---------------------------------------------------------------------------------

    /// Golfers listed in the golfers panel: on a hole, or partners of golfers on a hole; newest first.
    pub fn listed_golfers(&self) -> Vec<usize> {
        let c = &self.club;
        (0..SLOTS)
            .map(|i| (c.last_created - i as i32 + SLOTS as i32).rem_euclid(SLOTS as i32) as usize)
            .filter(|&g| {
                let p = c.g[g].partner;
                c.g[g].hole > 0 || (p >= 0 && (p as usize) < SLOTS && c.g[p as usize].partner == g as i32 && c.g[p as usize].hole > 0)
            })
            .collect()
    }

    pub fn golfer_cell(vx: f32, vy: f32) -> Option<usize> {
        if !(236.0..236.0 + 4.0 * 140.0).contains(&vx) || !(470.0..470.0 + 4.0 * 26.0).contains(&vy) {
            return None;
        }
        Some(((vx - 236.0) / 140.0) as usize * 4 + ((vy - 470.0) / 26.0) as usize)
    }

    pub fn golfers_click(&mut self, vx: f32, vy: f32) -> bool {
        if Rect::new(700.0, 572.0, 90.0, 20.0).has(vx, vy) {
            self.golfer_page += 16;
            if self.golfer_page >= self.listed_golfers().len() {
                self.golfer_page = 0;
            }
            return true;
        }
        let Some(k) = Self::golfer_cell(vx, vy) else { return false };
        let list = self.listed_golfers();
        if let Some(&g) = list.get(self.golfer_page + k) {
            let (x, z) = self.units_to_world(self.club.g[g].x, self.club.g[g].y);
            self.cam_x = x;
            self.cam_z = z;
            self.card = Some(g);
        }
        true
    }

    pub fn draw_golfers_panel(&self, g: &mut Gfx, s: &Ui) {
        let list = self.listed_golfers();
        s.text(g, 236.0, 466.0, &trf("STR_PLAIN_GOLFERS_ON_COURSE", &[("COUNT", &list.len())]), 13.0, rgb(1.0, 1.0, 0.7));
        for (k, &gi) in list.iter().skip(self.golfer_page).take(16).enumerate() {
            let x = 236.0 + 140.0 * (k / 4) as f32;
            let y = 470.0 + 26.0 * (k % 4) as f32;
            let gg = &self.club.g[gi];
            let mut c = rgb(1.0, 1.0, 1.0);
            if gg.fatigue > 160 {
                c = rgb(0.6, 0.6, 0.6);
            }
            if gg.thirst > 16 {
                c = rgb(0.5, 0.6, 1.0);
            }
            if gg.hunger > 16 {
                c = rgb(0.9, 0.5, 0.4);
            }
            if gg.flags & 0x2000_0000 != 0 {
                c = rgb(1.0, 0.3, 0.3);
            }
            let hole = if gg.hole > 0 && gg.hole < 19 { format!("{}", gg.hole) } else { "-".into() };
            if gi & 1 == 1 {
                s.fill(g, x, y + 2.0, 20.0, 20.0, rgba(0.3, 0.3, 0.6, 0.8));
                s.text_centered(g, x + 10.0, y + 17.0, &hole, 12.0, rgb(1.0, 1.0, 0.8));
            }
            if gg.hole > 0 {
                s.text(g, x + 24.0, y + 17.0, &self.club.vip_name(gi), 13.0, c);
                let m = (gg.mood + 2).clamp(1, 10);
                let face = rgb(1.0 - m as f32 / 12.0, 0.3 + m as f32 / 14.0, 0.25);
                s.fill(g, x + 118.0, y + 6.0, 14.0, 14.0, face);
                s.text_centered(g, x + 125.0, y + 18.0, &format!("{}", gg.mood), 10.0, black());
            }
        }
        if list.len() > 16 {
            s.text(g, 700.0, 586.0, tr("STR_PLAIN_NEXT_PAGE"), 12.0, rgb(1.0, 1.0, 0.7));
        }
    }

    /// The card's buttons as drawn now: (id, row, icon x, icon y, hit x, hit y), without the hidden ones.
    fn card_buttons(&self, gi: usize) -> Vec<CardButton> {
        let gg = &self.club.g[gi];
        let story = gg.story != -1;
        let page = story && self.card_ui.story;
        let p = (gg.partner.clamp(0, SLOTS as i32 - 1)) as usize;
        // the story page's buttons go down with its lower edge
        let grow = self.story_grow(gi);
        CARD_BUTTONS[page as usize]
            .iter()
            .map(|b| (b.0, b.1, b.2, b.3 + grow, b.4, b.5 + grow))
            .filter(|b| match b.0 {
                3 => story,
                5 => !(gg.story_step == 4 && self.club.g[p].story_step == 4),
                _ => true,
            })
            .collect()
    }

    fn card_hit(&self, gi: usize, vx: f32, vy: f32) -> i32 {
        self.card_buttons(gi).iter().find(|b| dist(vx - b.4, vy - b.5) < 25.0).map(|b| b.0).unwrap_or(-1)
    }

    /// The golfer card over the course (0x45c560), redrawn every frame while it is open. Its identity lines keep to
    /// `CARD_ID_ROOM` and the bars' names to `CARD_BAR_ROOM` (issue #164).
    pub fn draw_card(&mut self, g: &mut Gfx, s: &Ui) {
        let Some(gi) = self.card else { return };
        let h = self.club.g[gi].hole;
        if h == 0 || h == -1 {
            // the golfer has gone home or is back in the clubhouse
            self.card = None;
            return;
        }
        // the hover id must stay for 7 frames before its tooltip shows (the exe's frames, counted on the clock)
        let (mx, my) = self.card_ui.mouse;
        let hover = self.card_hit(gi, mx, my);
        if hover != self.card_ui.hover {
            self.card_ui.hover = hover;
            self.card_ui.frames = 0;
        } else {
            self.card_ui.frames = self.card_ui.frames.saturating_add(self.exe_steps);
        }
        let gg = self.club.g[gi].clone();
        let id = gg.roster.max(0) as usize;
        let p = self.club.roster.get(id).cloned().unwrap_or_default();
        let finished = h == 0x13;
        let page = gg.story != -1 && self.card_ui.story;
        // a pro, a VIP or the player's pro shows the read-only skills card first
        if gg.kind != 0 {
            self.draw_skill_card(g, s, gi);
        }
        // the course seen through the card's window, darkened by half (s_GolferStats), then the plate
        let art = &self.art;
        if art.stats.tex.is_some() {
            if !page {
                s.fill(g, 245.0, 168.0, 384.0, 76.0, rgba(0.0, 0.0, 0.0, 0.5));
            }
            s.image_part(g, &art.stats, 236.0, 26.0, 64.0, 33.0, 402.0, 244.0);
            if page {
                // a page grown for a long story (`layout_story`) stretches a plain band across its middle
                let grow = self.story_grow(gi);
                if grow == 0.0 {
                    s.image_part(g, &art.stats, 236.0, 165.0, 64.0, 300.0, 402.0, 138.0);
                } else {
                    s.image_part(g, &art.stats, 236.0, 165.0, 64.0, 300.0, 402.0, 60.0);
                    s.image_scaled(g, &art.stats, (236.0, 225.0, 402.0, 20.0 + grow), (64.0, 360.0, 402.0, 20.0));
                    s.image_part(g, &art.stats, 236.0, 245.0 + grow, 64.0, 380.0, 402.0, 58.0);
                }
            }
        } else {
            s.fill(g, 236.0, 26.0, 402.0, 244.0, rgba(0.92, 0.9, 0.82, 0.95));
        }
        art.ball_head(g, s, p.female(), p.head_index(id), self.golfer_face(gi), 172.0, -2.0);
        // the identity lines, centred on x 420
        let teal = c15(0x0210);
        let name = if p.job.is_empty() {
            self.club.vip_name(gi)
        } else {
            trf("STR_CARD_NAME_JOB", &[("GOLFER", &self.club.vip_name(gi)), ("JOB", &p.job)])
        };
        // the card's art cannot grow: with bigger text (textsize.rs) each line takes what fits beside the face and the bars,
        // and the 13 to 16 pixel rows between them cap the body lines at 125%; a line wider than the room (a translation,
        // issue #164) is drawn a little smaller or cut (ui.rs fit_line)
        let id_line = |g: &mut Gfx, y: f32, t: &str, size: f32, cap: f32, c| {
            let big = crate::textsize::fit_px(size, cap, t, CARD_ID_ROOM);
            let (f, t, dy) = crate::ui::fit_line(crate::ui::fnt_for(big), t, CARD_ID_ROOM);
            s.put_centered(g, f, 420.0, y - ((big - size) / 2.0).floor() + dy, &t, c);
        };
        id_line(g, 40.0, &name, LARGE, 1.5, teal);
        let marital = trf("STR_CARD_MARITAL_AGE", &[("MARITAL", &self.club.marital(gi)), ("AGE", &self.club.age(gi))]);
        id_line(g, 62.0, &marital, BODY, 1.2, teal);
        id_line(g, 75.0, &and_list(&trait_words(p.traits)), BODY, 1.2, teal);
        let opinion = sg_core::thoughts::course_opinion(gg.mood, 0);
        id_line(g, 91.0, &trf("STR_CARD_OPINION", &[("OPINION", &opinion)]), BODY, 1.2, c15(0x4210));
        let likes: Vec<&str> = (0..3).filter(|b| gg.class & (1 << b) != 0).map(|b| tr(CLASS_WORDS[b])).collect();
        id_line(g, 105.0, &likes.join(tr("STR_LIST_SEPARATOR")), BODY, 1.2, teal);
        // the five bars: the bright full length, then the dark part from the right end
        for (i, (label, w)) in bars(&gg).iter().enumerate() {
            let y = 44.0 + 16.0 * i as f32;
            s.text_centered_fit(g, 586.0, top(y, SMALL), CARD_BAR_ROOM, label, SMALL, black());
            let bad = *w > 40;
            s.fill(g, 546.0, y + 10.0, 80.0, 4.0, c15(if bad { 0x7d08 } else { 0x23e8 }));
            s.fill(g, 626.0 - *w as f32, y + 10.0, *w as f32, 4.0, c15(if bad { 0x6000 } else { 0x1284 }));
        }
        // the scorecard: hole numbers, strokes coloured against par, the hole in progress in grey, the total
        let mut total = 0;
        // a golfer on Course B (the Second course extra, sg_core::second): its pars, and a B before the hole numbers
        let on_b = gg.course_b && self.club.course_b.is_some();
        if on_b {
            s.text_centered(g, 248.0, top(132.0, SMALL), tr("STR_COURSE_B_HOLE").replace("{HOLE}", "").trim(), SMALL, black());
        }
        for hole in 1..19 {
            let x = 266.0 + 18.0 * (hole - 1) as f32;
            s.text_centered(g, x, top(132.0, SMALL), &format!("{hole}"), SMALL, black());
            let (k, c) = if hole as i32 == h && gg.strokes > 0 {
                (gg.strokes, c15(0x4210))
            } else {
                let k = gg.card[hole] as i32;
                let par = self.club.course_holes(on_b).get(hole).map_or(0, |r| r.par);
                let c = if par == 0 {
                    black()
                } else if k < par - 1 {
                    c15(0x7ff0)
                } else if k < par {
                    c15(0x7d08)
                } else if k > par + 1 {
                    c15(0x4010)
                } else if k > par {
                    c15(0x211f)
                } else {
                    black()
                };
                (k, c)
            };
            if k > 0 {
                total += k;
                s.text_centered(g, x, top(148.0, LARGE), &format!("{k}"), LARGE, c);
            }
        }
        s.text_centered(g, 598.0, top(148.0, LARGE), &format!("{total}"), LARGE, black());
        if page {
            self.draw_story_page(g, s, gi);
        } else {
            self.draw_card_thoughts(g, s, gi, finished);
        }
        // the round buttons: normal, or the next tile of the row when hovered
        let art = &self.art;
        for (bid, row, ix, iy, _, _) in self.card_buttons(gi) {
            let sx = if bid == hover { 600.0 } else { 500.0 };
            s.image_part(g, &art.stats, ix, iy, sx, 50.0 * row as f32, 57.0, 50.0);
        }
        if page {
            self.draw_story_partner(g, s, gi);
        }
        // OpenSGolf extras (extras.rs): the Profile button under the card, to the golfer's profile page
        if let Some(r) = self.card_profile_button(gi) {
            let (px, py) = self.card_ui.mouse;
            crate::extras::draw_button(g, s, r, tr("STR_CARD_PROFILE"), true, r.has(px, py));
        }
        // OpenSGolf extras (scorecard_ui.rs): the round so far on the Player panel's scorecard, under the card
        self.draw_live_scorecard(g, s, gi);
        if hover >= 0 && self.card_ui.frames >= 7 {
            let tip = match hover {
                0 => tr("STR_CARD_CUSTOMIZE"),
                1 => tr("STR_CARD_MOVE_EJECT"),
                2 => tr("STR_CARD_SNAPSHOT"),
                3 if page => tr("STR_CARD_COMMENTS"),
                3 => tr("STR_CARD_VIEW_STORY"),
                5 => tr("STR_CARD_NEXT_CHAPTER"),
                _ => "",
            };
            tooltip(g, s, mx, my, tip);
        }
    }

    /// The golfer's latest thoughts in the card's window, oldest at the top (x 248, from y 170, 13 apart); a golfer who has
    /// finished shows the older ones too, the bad ones only.
    fn draw_card_thoughts(&self, g: &mut Gfx, s: &Ui, gi: usize, finished: bool) {
        let gg = &self.club.g[gi];
        let mut y = 170.0;
        let first = if finished { 9 } else { 4 };
        for i in (0..=first).rev() {
            let id = gg.thoughts[i];
            if id == 0 || y > 240.0 {
                continue;
            }
            let c = match gg.args[i] & 0xc000 {
                0x4000 => c15(0x23e8),
                0xc000 => c15(0x7d08),
                _ => c15(0x6318),
            };
            if finished && gg.args[i] & 0xc000 != 0xc000 {
                continue;
            }
            let (text, size, c) = if id == 0x32 {
                // a story line: magenta, small font
                let scene = (gg.args[i] & 15) as i32;
                let choice = ((gg.args[i] >> 4) & 15) as i32;
                let owner = gg.flags & flag::STORY != 0;
                let t = self.club.stories.line(gg.story, scene, choice, owner).trim().to_string();
                (t.replacen("PARTNER", &self.club.name(gi ^ 1), 1).replacen("MYNAME", &self.club.name(gi), 1), SMALL, c15(0x7c1f))
            } else {
                let line = self.club.thought(&self.course, id as u32, (gg.args[i] & 0x3fff) as i32, gi);
                let t = if line.partner { trf("STR_CARD_OPINION", &[("OPINION", &line.text)]) } else { line.text };
                (t, BODY, c)
            };
            if text.is_empty() {
                continue;
            }
            // a line wider than the window goes on to the next; with bigger text (textsize.rs) at most 125% here, so the
            // window still shows four lines and none runs onto the buttons
            let k = crate::textsize::k(1.25);
            let size = crate::textsize::sized(size, k);
            for l in wrap_text(&text, size, 380.0) {
                if if k > 1.0 { y + size <= 246.0 } else { y <= 240.0 } {
                    s.text(g, 248.0, top(y, size), &l, size, c);
                }
                y += (13.0 * k).round();
            }
        }
    }

    /// The laid-out story of golfer `gi`'s pair so far: each hole's opening line and reply.
    fn story_page(&self, gi: usize) -> StoryPage {
        let gg = &self.club.g[gi];
        let p = (gg.partner.clamp(0, SLOTS as i32 - 1)) as usize;
        let owner = if gg.flags & flag::STORY != 0 { gi } else { p };
        let other = if owner == gi { p } else { gi };
        let mut told = Vec::new();
        for hole in 1..=gg.hole.clamp(0, 18) as usize {
            let stored = self.club.g[other].hole_mood[hole] as i32;
            let scene = self.club.g[owner].story_hole[hole] as i32;
            if stored == 0 || scene == 0 {
                continue;
            }
            let choice = (stored >> 3).clamp(0, scene);
            let says = [(owner, true), (other, false)].map(|(who, opener)| {
                let t = self.club.stories.line(gg.story, scene, choice, opener).trim().to_string();
                (t.replacen("PARTNER", &self.club.name(who ^ 1), 1).replacen("MYNAME", &self.club.name(who), 1), who == gi)
            });
            told.push(Exchange { hole, says });
        }
        layout_story(&told, |t, w| wrap_text(t, SMALL, w))
    }

    /// How much taller than the art the card's story page is now (0 when it is not shown).
    pub fn story_grow(&self, gi: usize) -> f32 {
        if self.card_ui.story && self.club.g[gi].story != -1 {
            self.story_page(gi).grow
        } else {
            0.0
        }
    }

    /// The partner's portrait on the right of the story page. It goes over the round buttons: each button's cell carries a
    /// piece of the page's lower edge, and the last one's cut a square out of the ball.
    fn draw_story_partner(&self, g: &mut Gfx, s: &Ui, gi: usize) {
        let p = (self.club.g[gi].partner.clamp(0, SLOTS as i32 - 1)) as usize;
        let pid = self.club.g[p].roster.max(0) as usize;
        let pp = self.club.roster.get(pid).cloned().unwrap_or_default();
        self.art.ball_head(g, s, pp.female(), pp.head_index(pid), self.golfer_face(p), 552.0, 176.0);
    }

    /// The story page (View Story): the title with the two names over a rule, then the story so far (`layout_story`), the
    /// card's golfer in magenta, the other in grey. The port draws the title and lines 3 pixels lower (the rule 4) than the
    /// original, whose title runs into the page's top edge.
    fn draw_story_page(&self, g: &mut Gfx, s: &Ui, gi: usize) {
        let gg = &self.club.g[gi];
        let p = (gg.partner.clamp(0, SLOTS as i32 - 1)) as usize;
        let title = self.club.stories.title(gg.story);
        let title = title.strip_prefix(' ').unwrap_or(&title);
        let head = trf("STR_CARD_STORY_HEAD", &[("STORY", &title), ("GOLFER", &self.club.name(gi)), ("PARTNER", &self.club.name(p))]);
        s.text_centered(g, 428.0, top(170.0, SMALL), &head, SMALL, c15(0x03ff));
        s.fill(g, 328.0, 179.0, 200.0, 1.0, c15(0x0210));
        for (x, y, l, mine) in &self.story_page(gi).lines {
            s.text(g, *x, top(*y, SMALL), l, SMALL, c15(if *mine { 0x7c1f } else { 0x4210 }));
        }
    }

    /// The read-only skills card of a pro or a VIP (0x45f0f0 with no points, x offset -50): a narrow frame at (28, 50), the
    /// name, and the ten skill rows, value on the row's oval and name on its bar, grey when the skill is not had.
    fn draw_skill_card(&self, g: &mut Gfx, s: &Ui, gi: usize) {
        let gg = &self.club.g[gi];
        self.art.solid_frame(g, s, 28.0, 50.0, 208.0, 316.0);
        s.text_centered(g, 160.0, top(58.0, LARGE), &self.club.vip_name(gi), LARGE, rgb(1.0, 1.0, 1.0));
        for r in 0..10 {
            let y = 90.0 + 24.0 * r as f32;
            s.image_part(g, &self.art.trans, 32.0, y, 32.0, 100.0, 191.0, 24.0);
            let v = gg.skills[r];
            if v != 0 {
                s.text(g, 37.0, top(y + 7.0, BODY), &skill_value(v), BODY, black());
            }
            // a name too long for its pill (a translation, issue #164): a little smaller or cut (ui.rs fit_line)
            let c = if v != 0 { black() } else { c15(0x4210) };
            s.text_fit(g, 88.0, top(y + 7.0, BODY), SKILL_PILL_ROOM, sg_core::pro::skill_label(r), BODY, c);
        }
    }

    /// The extras' Profile button under the card (none with the People extra off).
    pub fn card_profile_button(&self, gi: usize) -> Option<Rect> {
        if !crate::extras::people() || self.club.g[gi].roster < 0 {
            return None;
        }
        let page = self.club.g[gi].story != -1 && self.card_ui.story;
        Some(Rect::new(560.0, if page { 326.0 + self.story_grow(gi) } else { 290.0 }, 70.0, 14.0))
    }

    /// Where the pointer is, for the card's buttons.
    pub fn card_pointer(&mut self, vx: f32, vy: f32) {
        self.card_ui.mouse = (vx, vy);
    }

    /// A click while the card is open: its buttons, or anywhere on it (kept open). A click elsewhere goes on to the course.
    pub fn card_click(&mut self, vx: f32, vy: f32) -> bool {
        let Some(gi) = self.card else { return false };
        if self.card_profile_button(gi).is_some_and(|r| r.has(vx, vy)) {
            let r = self.club.g[gi].roster;
            self.open_profile(r);
            return true;
        }
        let hit = self.card_hit(gi, vx, vy);
        let p = (self.club.g[gi].partner.clamp(0, SLOTS as i32 - 1)) as usize;
        match hit {
            // Customize (0x41ea4f): the editor on the golfer's own person record, for any golfer; afterwards the golfer
            // takes the record's age and marital byte
            0 => self.open_customise(gi),
            1 => {
                // Move/Eject Golfer (0x41ea32): the golfer is held; the next left click on the course puts him down on that
                // tile, on the clubhouse sends him home (see `golfer_click`), any other click lets go
                self.hold_golfer(gi);
            }
            2 => {
                // Take Snapshot (0x41e722): the SimFoto of the golfer and the pair slot; the view goes to the golfer when he
                // is off screen, and both say something now (thought timer 1)
                self.card = None;
                if self.screen_of(self.club.g[gi].x, self.club.g[gi].y).is_none() {
                    let (x, z) = self.units_to_world(self.club.g[gi].x, self.club.g[gi].y);
                    self.cam_x = x;
                    self.cam_z = z;
                }
                self.act(sg_core::action::Action::Snapshot { golfer: gi });
                self.simfoto = Some(SimFoto { slot: gi, frames: 0, saved: false });
            }
            3 => self.card_ui.story = !self.card_ui.story,
            4 => self.card = None,
            5 => {
                // Next Chapter: the replier's random reply, then a forced story beat (sg_core::stories::next_chapter)
                let _ = p;
                self.act(sg_core::action::Action::Chapter { golfer: gi });
                self.card = None;
            }
            _ => {
                let bottom = if self.card_ui.story { 322.0 + self.story_grow(gi) } else { 287.0 };
                return Rect::new(236.0, 26.0, 402.0, bottom - 26.0).has(vx, vy)
                    || (self.club.g[gi].kind != 0 && Rect::new(28.0, 50.0, 208.0, 316.0).has(vx, vy))
                    || self.live_card_rect().is_some_and(|r| r.has(vx, vy));
            }
        }
        true
    }

    /// The card's Move/Eject pressed: the golfer is in the player's hand until a click puts him down. The original shows him
    /// at the pointer (cursor_ui.rs `draw_golfer_held`); the line that says what to click is the port's own.
    pub(crate) fn hold_golfer(&mut self, gi: usize) {
        self.card = None;
        self.moving_employee = None;
        self.card_ui.held = Some(gi);
        if self.golfer_held() {
            self.show_toast(&trf("STR_TOAST_GOLFER_HELD", &[("GOLFER", &self.club.name(gi))]));
        }
    }

    /// Whether the card's Move/Eject holds a golfer; one who has left the course meanwhile is let go.
    pub(crate) fn golfer_held(&mut self) -> bool {
        if self.card_ui.held.is_some_and(|gi| !(1..=19).contains(&self.club.g[gi].hole)) {
            self.card_ui.held = None;
        }
        self.card_ui.held.is_some()
    }

    /// The held golfer put down on a tile by a click. On land the club does not own the original's error sounds and he stays
    /// in the hand (0x41e521).
    pub(crate) fn golfer_put_down(&mut self, t: (i32, i32), clubhouse: bool) {
        let Some(gi) = self.card_ui.held else { return };
        if self.course.oob(t.0, t.1) {
            self.ui_sound(0x18);
            return;
        }
        let (x, z) = self.terrain.tile_centre(t.0, t.1);
        let name = self.club.name(gi);
        if self.golfer_click(x, z, clubhouse) && clubhouse {
            self.show_toast(&trf("STR_TOAST_GOLFER_SENT_HOME", &[("GOLFER", &name)]));
        }
    }

    /// A left click on the course while no tool is busy: a golfer held by Move/Eject is put down there; otherwise the
    /// nearest golfer within reach opens the card, or the pair screen when he is waiting in the clubhouse.
    pub fn golfer_click(&mut self, wx: f32, wz: f32, clubhouse: bool) -> bool {
        // a golfer put down is an action (replay.rs): where, in map units, is what it holds
        if self.rec.depth_zero() && self.card_ui.held.is_some() {
            let k = sg_core::terrain::TILE_SIZE / sg_core::staff::UNIT as f32;
            let ux = ((wx + self.terrain.w as f32 * sg_core::terrain::TILE_SIZE * 0.5) / k) as i32;
            let uy = ((wz + self.terrain.h as f32 * sg_core::terrain::TILE_SIZE * 0.5) / k) as i32;
            let unit = sg_core::staff::UNIT;
            let (x, y) = (ux.div_euclid(unit) * unit + unit / 2, uy.div_euclid(unit) * unit + unit / 2);
            let golfer = self.card_ui.held.take().unwrap_or(0);
            return self.act(sg_core::action::Action::DropGolfer { golfer, x, y, clubhouse });
        }
        if let Some(gi) = self.card_ui.held.take() {
            // the exe puts the golfer on the centre of the clicked tile (+0x9e cleared); dropped on the clubhouse he goes
            // home: hole 19, no strokes, mood 0, and an ordinary golfer's membership record marks the hole quit and the
            // member gone for good (outside sandbox play)
            let k = sg_core::terrain::TILE_SIZE / sg_core::staff::UNIT as f32;
            let ux = ((wx + self.terrain.w as f32 * sg_core::terrain::TILE_SIZE * 0.5) / k) as i32;
            let uy = ((wz + self.terrain.h as f32 * sg_core::terrain::TILE_SIZE * 0.5) / k) as i32;
            let unit = sg_core::staff::UNIT;
            let sandbox = self.econ.sandbox;
            let gg = &mut self.club.g[gi];
            gg.x = ux.div_euclid(unit) * unit + unit / 2;
            gg.y = uy.div_euclid(unit) * unit + unit / 2;
            if clubhouse {
                let (id, hole) = (gg.roster.max(0) as usize, gg.hole.clamp(0, 18) as usize);
                let ordinary = gg.kind == 0;
                gg.hole = 19;
                gg.bx = 0;
                gg.strokes = 0;
                gg.mood = 0;
                gg.flags = (gg.flags & !flag::MAY_CART) | flag::LEAVING;
                if !sandbox && ordinary {
                    if let Some(m) = self.club.members.get_mut(id) {
                        m.holes[hole] |= 4;
                        m.gone = 0xff;
                    }
                }
            }
            return true;
        }
        let mut best = (70.0f32, None);
        for gi in 0..SLOTS {
            let h = self.club.g[gi].hole;
            if h == 0 {
                continue;
            }
            let (x, z) = self.units_to_world(self.club.g[gi].x, self.club.g[gi].y);
            let d = (x - wx).hypot(z - wz);
            if d < best.0 {
                best = (d, Some(gi));
            }
        }
        let Some(gi) = best.1 else { return false };
        if self.club.g[gi].hole == -1 {
            return self.open_pair_screen();
        }
        if self.card != Some(gi) {
            self.card_ui = CardUi { mouse: self.card_ui.mouse, ..Default::default() };
        }
        self.card = Some(gi);
        true
    }

    // ---- SimFoto -------------------------------------------------------------------------------------------------------

    /// The SimFoto's inner rectangle (left, top, right, bottom): the screen points of the golfer and his pair slot, widened
    /// to at least 240 x 200 about their middle, grown by 16 and kept within (16..700, 16..500) for the top left and
    /// (100..784, 100..584) for the bottom right. None while the golfer is off screen.
    pub fn simfoto_rect(&self, f: &SimFoto) -> Option<(i32, i32, i32, i32)> {
        let gg = &self.club.g[f.slot];
        let a = self.screen_of(gg.x, gg.y)?;
        let pg = &self.club.g[f.slot ^ 1];
        let b = self.screen_of(pg.x, pg.y).unwrap_or(a);
        let (mut l, mut r) = (a.0.min(b.0) as i32, a.0.max(b.0) as i32);
        let (mut t, mut bt) = (a.1.min(b.1) as i32, a.1.max(b.1) as i32);
        if r - l < 240 {
            let d = (240 - (r - l)) / 2;
            l -= d;
            r += d;
        }
        if bt - t < 200 {
            let d = (200 - (bt - t)) / 2;
            t -= d;
            bt += d;
        }
        Some(((l - 16).clamp(16, 700), (t - 16).clamp(16, 500), (r + 16).clamp(100, 784), (bt + 16).clamp(100, 584)))
    }

    /// The SimFoto's date stamp: month, day and year joined by apostrophes (month (tick >> 10 & 7) + 3, day as the board's).
    pub fn simfoto_date(&self) -> String {
        let t = self.date();
        format!("{}'{}'{}", ((t & 0x1fff) >> 10) + 3, (((t & 0x3ff) * 30) >> 10) + 1, 2001 + self.econ.year_index())
    }

    /// The SimFoto over the course: the white border, the black frame line, "Happy Ending!" over a story pair whose last
    /// chapter is being told, "SimFoto" in the bottom border and the date stamp inside the lower right corner.
    pub fn draw_simfoto(&mut self, g: &mut Gfx, s: &Ui) {
        let Some(mut f) = self.simfoto else { return };
        f.frames += 1;
        self.simfoto = Some(f);
        if f.frames < 2 {
            return;
        }
        let Some((l, t, r, b)) = self.simfoto_rect(&f) else {
            // the golfer never came on screen: nothing to take
            self.simfoto = None;
            return;
        };
        let (l, t, r, b) = (l as f32, t as f32, r as f32, b as f32);
        let white = c15(0x7fff);
        s.fill(g, l - 16.0, t - 16.0, r - l + 32.0, 16.0, white);
        s.fill(g, l - 16.0, t - 16.0, 16.0, b - t + 32.0, white);
        s.fill(g, l - 16.0, b, r - l + 32.0, 16.0, white);
        s.fill(g, r, t - 16.0, 16.0, b - t + 32.0, white);
        let ink = rgb(0.0, 0.0, 0.0);
        s.fill(g, l, t, r - l, 1.0, ink);
        s.fill(g, l, b, r - l, 1.0, ink);
        s.fill(g, l, t, 1.0, b - t, ink);
        s.fill(g, r, t, 1.0, b - t + 1.0, ink);
        let gg = &self.club.g[f.slot];
        if gg.story_step == 4 && gg.thought == 0x32 {
            s.text_centered(g, (l + r) / 2.0, top(t + 4.0, LARGE), tr("STR_SIMFOTO_HAPPY_ENDING"), LARGE, c15(0x7ff0));
        }
        s.text_centered(g, (l + r) / 2.0, top(b + 4.0, BODY), tr("STR_SIMFOTO"), BODY, c15(0x6318));
        // footage of the original shows the date stamp with the shadowed call's dark red one pixel below (ui::SHADOW_1)
        let date = self.simfoto_date();
        s.text(g, r - 80.0, top(b - 16.0, BODY) + 1.0, &date, BODY, crate::ui::SHADOW_1);
        s.text(g, r - 80.0, top(b - 16.0, BODY), &date, BODY, c15(0x7ff0));
    }

    /// A click or a key while the SimFoto is held lets it go.
    pub fn simfoto_dismiss(&mut self) -> bool {
        if self.simfoto.is_some_and(|f| f.saved) {
            self.simfoto = None;
            return true;
        }
        false
    }

    // ---- the great-shot SimFoto (0x407e00) -------------------------------------------------------------------------

    /// A remarkable shot from the club (`Event::GreatShot`), as 0x407e00 shows it. The photo frames the golfer, the partner
    /// and the shot's points as they stand on screen (the golfers' recorded screen points, the ball's points lifted by
    /// height * 5 * zoom / 4 / 16), 40 pixels round them; it needs the golfers on screen, the box's left and top at least
    /// 56 (a point above or left of the screen's edge spoils it), its right at most 760 and its bottom at most 560. Without
    /// it the player's pro's message goes to the ticker with the shutter sound (0x95), and an ordinary golfer's is not told
    /// (one off screen still has the photo noted on the hole). With it the photo is taken (sound 0x95), with the message
    /// box for the player's pro, or for anyone while the pro is not out, the Preferences' "Show snapshots of great shots."
    /// is on and nobody has had one on this hole; that photo waits for a click or a key, another is gone after one frame.
    pub fn great_shot_event(&mut self, g: usize, partner: usize, text: String, bad: bool, pts: &[(i32, i32, i32)]) {
        let pro = g as i32 == self.club.gary;
        let (gs, ps) = ((self.club.g[g].sx, self.club.g[g].sy), (self.club.g[partner].sx, self.club.g[partner].sy));
        if gs.0 < 1 || gs.1 < 1 || ps.0 < 1 || ps.1 < 1 || self.great_shot.is_some() {
            if pro {
                self.post_message_as(&text, 1, g as i32, Some(shot_face(bad)));
                self.ui_sound(0x95);
            } else {
                self.club.great_shot_noted(g);
            }
            return;
        }
        let (mut l, mut r) = (gs.0.min(ps.0), gs.0.max(ps.0));
        let (mut t, mut b) = (gs.1.min(ps.1), gs.1.max(ps.1));
        let zoom = self.exe_zoom().round() as i32;
        let (mut ground, mut air) = (Vec::new(), Vec::new());
        for &(x, y, z) in pts {
            let Some((sx, sy)) = self.screen_of(x, y) else { continue };
            let (sx, sy) = (sx as i32, sy as i32);
            ground.push((sx, sy + 1));
            let lift = (z * sg_core::course::HEIGHT_STEP_PX * zoom / 4) / 16;
            let ay = sy - lift;
            air.push((sx, ay));
            l = l.min(sx);
            r = r.max(sx);
            t = t.min(ay);
            b = b.max(ay);
        }
        let mut ok = true;
        for v in [&mut l, &mut t] {
            if *v < 0x38 {
                if *v < 0 {
                    ok = false;
                } else {
                    *v = 0x38;
                }
            }
        }
        if r > 0x2f8 || b > 0x230 {
            ok = false;
        }
        if !ok {
            if pro {
                self.post_message_as(&text, 1, g as i32, Some(shot_face(bad)));
                self.ui_sound(0x95);
            }
            return;
        }
        let first = self.show_snapshots && self.club.first_great_shot(self.club.g[g].hole);
        let mut held = pro || (first && self.club.gary == -1);
        // the Nothing stops fast play extra: a photo that would wait for a click is gone after a frame, its words on the
        // ticker
        if held && self.fast_play_on() {
            held = false;
            self.post_message_as(&text, 1, g as i32, Some(shot_face(bad)));
        }
        self.ui_sound(0x95);
        println!("[{:6.1}s] great shot (photo {l},{t} to {r},{b}): {text}", self.sim_time);
        self.great_shot = Some(GreatShot { g, bad, text, rect: (l, t, r, b), ground, air, held, date: self.simfoto_date(), shown: false });
    }

    /// The great-shot SimFoto over the course (drawn in place of the HUD, as footage of the original shows: the frozen frame
    /// has the course, the golfers' names and words, and none of the panels). In the exe's order: the shot's ground track
    /// in black one pixel down and its flight in white (Terrain::drawLine, 2 wide, alpha 7 tenths), the message box at
    /// (150, top - 192) (its frame at (170, top - 156)), or below the photo at y = clamp(bottom + 40, 0, 450) when the top
    /// is above 192; then the border 16 wide (white, or 0x7d08 red for a bad shot) round the inner box (left - 40, top - 40)
    /// to (right + 40, bottom + 40), the black line on that box, "SimFoto" centred under it at bottom + 44 in 0x6318 and
    /// the date month'day'year from (right - 40, bottom + 24) in 0x7ff0 with the shadowed call's dark red below.
    pub fn draw_great_shot(&mut self, g: &mut Gfx, s: &Ui) {
        let Some(gs) = self.great_shot.as_mut() else { return };
        gs.shown = true;
        let gs = gs.clone();
        let (l, t, r, b) = gs.rect;
        let a = 0.7;
        for (pts, col) in [(&gs.ground, [0.0, 0.0, 0.0, a]), (&gs.air, [1.0, 1.0, 1.0, a])] {
            for w in pts.windows(2) {
                s.line(g, w[0].0 as f32, w[0].1 as f32, w[1].0 as f32, w[1].1 as f32, 2.0, col);
            }
        }
        if gs.held {
            let y = if t < 0xc0 { (b + 0x28).clamp(0, 0x1c2) } else { t - 0xc0 };
            let look = self.message_look(gs.g as i32, Some(shot_face(gs.bad)));
            self.message_box(g, s, 150.0, y as f32, -2, &gs.text, gs.g as i32, look);
        }
        let (il, it, ir, ib) = ((l - 40) as f32, (t - 40) as f32, (r + 40) as f32, (b + 40) as f32);
        let frame = if gs.bad { c15(0x7d08) } else { c15(0x7fff) };
        let w = ir - il + 32.0;
        s.fill(g, il - 16.0, it - 16.0, w, 16.0, frame);
        s.fill(g, il - 16.0, it, 16.0, ib - it, frame);
        s.fill(g, ir, it, 16.0, ib - it, frame);
        s.fill(g, il - 16.0, ib, w, 16.0, frame);
        let ink = rgb(0.0, 0.0, 0.0);
        s.fill(g, il, it, ir - il + 1.0, 1.0, ink);
        s.fill(g, il, it, 1.0, ib - it + 1.0, ink);
        s.fill(g, il, ib, ir - il + 1.0, 1.0, ink);
        s.fill(g, ir, it, 1.0, ib - it + 1.0, ink);
        s.text_centered(g, ((ir + il) / 2.0).trunc(), top(ib + 4.0, BODY), tr("STR_SIMFOTO"), BODY, c15(0x6318));
        s.text(g, ir - 80.0, top(ib - 16.0, BODY) + 1.0, &gs.date, BODY, crate::ui::SHADOW_1);
        s.text(g, ir - 80.0, top(ib - 16.0, BODY), &gs.date, BODY, c15(0x7ff0));
    }

    /// The --screen greatshot test hook, once the golfers' screen points are known: the player's pro (or the first golfer
    /// on screen with the partner) is given a great shot and its SimFoto (sg_core's `great_shot_test`).
    pub fn test_great_shot_now(&mut self) {
        let on = |a: &App, g: usize| a.club.g[g].sx > 0 && a.club.g[g].sy > 0 && (1..=18).contains(&a.club.g[g].hole);
        let pick = (0..SLOTS)
            .filter(|&g| on(self, g) && on(self, self.club.g[g].partner.clamp(0, SLOTS as i32 - 1) as usize))
            .min_by_key(|&g| (g as i32 != self.club.gary) as i32);
        let Some(g) = pick else {
            println!("greatshot: no golfer pair on screen");
            return;
        };
        self.club.great_shot_test(&self.course, &mut self.exe_rng, g);
        let events: Vec<_> = self.club.out.drain(..).collect();
        for e in events {
            if let sg_core::golfer::Event::GreatShot { g, partner, text, bad, pts } = e {
                // SG_GREATSHOT_TEXT replaces the message (to set a footage frame's words beside the port's)
                let text = std::env::var("SG_GREATSHOT_TEXT").unwrap_or(text);
                self.great_shot_event(g, partner, text, bad, &pts);
            } else {
                self.club.out.push(e);
            }
        }
    }

    /// After a frame: a photo that does not wait is let go once drawn. The port's own: a photo that cannot be drawn (the
    /// interface hidden with u, the showcase fly-over, Enhanced graphics' photo mode) is let go at once, as if clicked
    /// away (the player's pro's words go to the ticker instead), since a held photo nobody can see would hold the whole
    /// game, every golfer standing where he is, with nothing on screen to say why.
    pub fn great_shot_frame(&mut self) {
        let unseen = !self.ui_ok || self.hud_hidden() || self.photo.is_some();
        let Some(gs) = self.great_shot.as_ref() else { return };
        if gs.shown && !gs.held {
            self.great_shot_release();
        } else if !gs.shown && unseen && self.screen == crate::app::Screen::Play {
            if gs.held && gs.g as i32 == self.club.gary {
                let (text, g, bad) = (gs.text.clone(), gs.g as i32, gs.bad);
                self.post_message_as(&text, 1, g, Some(shot_face(bad)));
            }
            self.great_shot_release();
        }
    }

    /// A click or a key lets the held photo go (0x45c0c0).
    pub fn great_shot_dismiss(&mut self) -> bool {
        if self.great_shot.as_ref().is_some_and(|gs| gs.held && gs.shown) {
            self.great_shot_release();
            return true;
        }
        self.great_shot.is_some()
    }

    pub(crate) fn great_shot_release(&mut self) {
        // the photo let go goes on with the game: an action (replay.rs)
        if self.rec.depth_zero() {
            if self.great_shot.is_some() {
                self.act(sg_core::action::Action::GreatShotDone);
            }
            return;
        }
        let Some(gs) = self.great_shot.take() else { return };
        self.club.great_shot_after(&mut self.course, &mut self.exe_rng, gs.g, gs.bad);
    }

    // ---- the accomplishments board ------------------------------------------------------------------------------------

    /// After the club's tick: the board opens twenty frames after an accomplishment (0x46e810).
    pub fn board_tick(&mut self) {
        // every accomplishment recorded has its snapshot taken, also those earned together with another
        self.snapshot_due.append(&mut self.club.award_snaps);
        if self.club.award_pending < 0 {
            return;
        }
        self.club.award_frames += 1;
        // the board waits until the course view is showing (another screen open would otherwise lose it)
        if self.club.award_frames > 19 && (!self.ui_ok || self.screen == Screen::Play) {
            let id = self.club.award_pending as usize;
            println!("[{:6.1}s] accomplishment: {}", self.sim_time, self.club.award_title(id));
            self.club.award_pending = -1;
            if self.ui_ok {
                self.ui_sound(0x38);
                self.screen = Screen::Board;
            }
        }
    }

    pub fn draw_board(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        if self.art.board.tex.is_some() {
            s.image(g, &self.art.board, 0.0, 0.0);
        } else {
            s.fill(g, 0.0, 0.0, 800.0, 600.0, rgb(0.35, 0.22, 0.12));
        }
        let mut earned: Vec<(usize, sg_core::records::Earned)> =
            self.club.earned.iter().enumerate().filter_map(|(i, e)| e.clone().map(|e| (i, e))).collect();
        // the board reloads the snapshot files (taken in another session, or before a saved game was loaded); one that
        // cannot be read is remembered as missing
        for (id, _) in &earned {
            if !self.snapshots.contains_key(id) {
                let file = self.snapshot_dir().join(format!("accomp{id}.png"));
                let tex = sg_core::fsutil::read_file(&file).and_then(|b| sg_core::png::decode_png(&b)).map(|img| g.texture(&img, false));
                self.snapshots.insert(*id, crate::ui::Image { tex, w: 200.0, h: 160.0 });
            }
        }
        earned.sort_by_key(|(_, e)| e.tick);
        let n = earned.len() as f32;
        // the easy editions' plaques and labels for classes 0, 1 and 4 (first dogleg right, dogleg left, par 5 hole)
        let alt = |id: usize| if self.club.difficulty < 2 { [0, 1, 4].iter().position(|&a| a == id) } else { None };
        let tacs = &self.art.tacs;
        let has_tacs = tacs.tex.is_some();
        // photos, oldest first, alternating sides and climbing 14 pixels each: the frame, the snapshot, the pin and the
        // caption (Arial Bold 10, 0x519fd8, blue)
        for (k, (id, e)) in earned.iter().enumerate() {
            let x = 20.0 + if k % 2 == 1 { 515.0 } else { 0.0 } + ((35 * k) % 50) as f32;
            let y = 443.0 - 14.0 * k as f32;
            if has_tacs {
                s.image_part(g, tacs, x - 7.0, y - 173.0, 63.0, 251.0, 229.0, 209.0);
            }
            if let Some(img) = self.snapshots.get(id).filter(|i| i.tex.is_some()) {
                s.image_part(g, img, x, y - 166.0, 0.0, 0.0, 200.0, 160.0);
            } else {
                // opaque, so the card under it does not show through
                s.fill(g, x, y - 166.0, 200.0, 160.0, rgb(0.25, 0.4, 0.25));
                s.text_centered(g, x + 100.0, y - 90.0, self.club.award_title(*id), 12.0, rgb(1.0, 1.0, 0.85));
            }
            // the pin (EXACT, 0x46ed33): colour cut 8 + (k + 1) mod 3 of TacksandArrow (cuts 0x53c830, column x 100 and
            // the colour rows y 0 grey, 50 yellow, 100 red), so the oldest photo's pin is yellow, then red, then grey, as
            // footage of the original shows; its mask is TacksandArrow_A cut 8 (100, 0) whatever the colour, within
            // 14 / 255 of each cell's own mask, so each cell is drawn with its own
            let tk = &self.info.art.tacks;
            if tk.tex.is_some() {
                let row = ((k + 1) % 3) as f32;
                s.image_part(g, tk, x + 100.0, y - 179.0, 100.0, 50.0 * row, 20.0, 24.0);
            }
            let day = (e.tick & 0x3ff) * 30 / 1024 + 1;
            let month = tr(MONTHS[((e.tick >> 10) & 7) as usize]);
            let year = 2001 + (e.tick >> 13);
            // the exe's caption: course, two spaces, day month year
            crate::ui::set_face(Some(crate::ui::Face::Arial));
            s.text(
                g,
                x,
                top(y, 10.0),
                &trf("STR_BOARD_CAPTION", &[("COURSE", &e.course), ("DAY", &day), ("MONTH", &month), ("YEAR", &year)]),
                10.0,
                c15(0x2108),
            );
            crate::ui::set_face(Some(crate::ui::Face::Info));
        }
        // the Clubhouse Notes pad and on it the first three accomplishments still to do, each its handwritten strip from
        // tacs&tees; strip j sits at (616 + o / 2, 400 + o), o growing by the strip's height less 4
        if has_tacs {
            s.image_part(g, tacs, 600.0, 350.0, 58.0, 49.0, 207.0, 178.0);
            let mut o = 0.0;
            for id in (0..22).filter(|&i| self.club.earned.get(i).is_none_or(Option::is_none)).take(3) {
                let (sx, sy, w, h) = match alt(id) {
                    Some(a) => TODO_ALT[a],
                    None => TODO_LABELS[id],
                };
                s.image_part(g, tacs, 616.0 + (o / 2.0f32).floor(), 400.0 + o, sx, sy, w, h);
                o += h - 4.0;
            }
        } else {
            let todo: Vec<usize> = (0..22).filter(|&i| self.club.earned.get(i).is_none_or(Option::is_none)).take(3).collect();
            for (j, id) in todo.iter().enumerate() {
                s.text(g, 616.0, 420.0 + 28.0 * j as f32, self.club.award_title(*id), 11.0, rgb(0.6, 0.0, 0.0));
            }
        }
        let tr = &self.art.trophy;
        if tr.tex.is_some() {
            // the two clubs on the mantle, the tee and ball at the lower left and the tick at the lower right
            s.image_part(g, tr, 519.0, 395.0, 510.0, 13.0, 132.0, 162.0);
            s.image_part(g, tr, 177.0, 395.0, 649.0, 13.0, 130.0, 163.0);
        }
        if has_tacs {
            s.image_part(g, tacs, 51.0, 482.0, 51.0, 482.0, 184.0, 80.0);
            s.image_part(g, tacs, 732.0, 511.0, 732.0, 511.0, 53.0, 52.0);
        }
        // the trophy: rim, cap strips, plaques (newest on top, the lower cap under it), cup body and foot; it rises 14
        // pixels per accomplishment
        if tr.tex.is_some() {
            s.image_part(g, tr, 284.0, 304.0 - 14.0 * n, 276.0, 292.0, 257.0, 47.0);
            s.image_part(g, tr, 288.0, 339.0 - 14.0 * n, 9.0, 116.0, 248.0, 30.0);
            s.image_part(g, tr, 288.0, 335.0 - 14.0 * n, 9.0, 116.0, 248.0, 30.0);
            let mut y = 349.0 - 14.0 * n;
            for (k, (id, _)) in earned.iter().rev().enumerate() {
                let (sx, sy, h) = match alt(*id) {
                    Some(a) => (282.0, 186.0 + 35.0 * a as f32, 30.0),
                    None if *id <= 10 => (9.0, 221.0 + 35.0 * *id as f32, 29.0),
                    None => (547.0, 221.0 + 35.0 * (*id - 11) as f32, 29.0),
                };
                s.image_part(g, tr, 288.0, y, sx, sy, 248.0, h);
                y += 14.0;
                if k == 0 {
                    s.image_part(g, tr, 288.0, y, 9.0, 186.0, 248.0, 19.0);
                    y += 2.0;
                }
            }
            s.image_part(g, tr, 288.0, 351.0, 283.0, 357.0, 248.0, 146.0);
            s.image_part(g, tr, 313.0, 484.0, 317.0, 490.0, 183.0, 52.0);
        } else {
            for (k, (id, _)) in earned.iter().rev().enumerate() {
                s.text_centered(g, 400.0, 340.0 - 16.0 * k as f32, self.club.award_title(*id), 13.0, rgb(1.0, 0.9, 0.4));
            }
        }
        g.flush();
    }

    // ---- the year-end report ------------------------------------------------------------------------------------------

    pub fn open_year_end(&mut self) {
        self.year_end_tick = self.club.date();
        // OpenSGolf extras (year_ui.rs): the year in numbers marks the year's end, and its page comes after this one
        self.year_mark();
        self.xs.year_page = false;
        // the Nothing stops fast play extra: the report waits for normal speed (app.rs club_tick)
        self.year_end_due = self.fast_play_on();
        if !self.year_end_due {
            self.show_year_end();
        }
    }

    /// The year-end report's screen over the course (the report of the year `year_end_tick` ended).
    pub fn show_year_end(&mut self) {
        if self.ui_ok && self.screen == Screen::Play {
            self.screen = Screen::YearEnd;
            self.screen_jingle(0x7f, Screen::YearEnd);
        }
    }

    pub fn draw_year_end(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        // footage of the original: the course under the report keeps about 0.72 of its brightness (the exe's 0.25 dim of the
        // info screens), and the dock, the name plate and the rating pills are gone while the report is up (draw_hud)
        crate::info_ui::dim(g, &s);
        if self.xs.year_page && crate::extras::year_summary() {
            self.draw_year_summary(g, &s);
            g.flush();
            return;
        }
        let e = &self.art.endo;
        let has = e.tex.is_some();
        if has {
            s.image_part(g, e, 187.0, 40.0, 187.0, 40.0, 429.0, 176.0);
        } else {
            s.fill(g, 187.0, 40.0, 429.0, 176.0, rgb(0.9, 0.88, 0.8));
        }
        // EXACT (0x44cff0): 2000 + the year index (0x5a6d3c, ticks >> 13) of the tick the report opened at
        let tick = self.year_end_tick;
        let year = 2000 + (tick >> 13);
        // fonts (0x44cff0): the title in 0x821020 (Klepto 24) centred at (406, 55), the rest in
        // 0x821ee8 (Manual SSi 14): the column heads centred at 465 and 566 with tops at 93, the rows' sentences centred on
        // 301 and their figures right aligned on 500 and 601, tops 115 + 20 k, "Highlights" centred at (404, 200) and each
        // highlight 2 below its strip
        use crate::ui::{F_INFO14, F_INFO_TITLE};
        // "END of  YEAR: " + year (footage of the original shows the colon and the wide gaps)
        s.put_centered_fit(g, F_INFO_TITLE, 406.0, 55.0, crate::ui::TITLE_ROOM, &trf("STR_YEAREND_TITLE", &[("YEAR", &year)]), black());
        s.put_centered(g, F_INFO14, 465.0, 93.0, tr("STR_YEAREND_THIS_YEAR"), black());
        s.put_centered(g, F_INFO14, 566.0, 93.0, tr("STR_YEAREND_LAST_YEAR"), black());
        let m = ((tick >> 10) % 500) as usize;
        let p = (m + 500 - 8) % 500;
        let h = &self.club.history;
        let get = |i: usize, k: usize| h.get(i).map(|r| r[k]).unwrap_or(0);
        let rows = ["STR_YEAREND_CASH", "STR_YEAREND_FUN", "STR_YEAREND_SKILL", "STR_YEAREND_MEMBERSHIP"];
        for (k, subject) in rows.iter().enumerate() {
            let y = 125.0 + 20.0 * k as f32;
            let (a, b) = (get(p, k), get(m, k));
            let word = match b.cmp(&a) {
                std::cmp::Ordering::Greater => tr("STR_YEAREND_INCREASED"),
                std::cmp::Ordering::Less => tr("STR_YEAREND_DECREASED"),
                _ => tr("STR_YEAREND_NOT_CHANGED"),
            };
            let fmt = |v: i32| match k {
                0 => digits(v as i64 * 100),
                2 => format!("{}.{:02}", v / 100, (v % 100).abs()),
                _ => format!("{v}"),
            };
            // kept inside the panel's left edge (187) and clear of the This Year figures: a little smaller when the face is
            // wider than the original's (the free set's) or the words longer (a translation)
            s.text_centered_fit(g, 301.0, y, 216.0, &trf(subject, &[("CHANGE", &word)]), 14.0, black());
            let c = match b.cmp(&a) {
                // the exe's dark green 0x1284 (footage of the original: about (50, 156, 18) on the strokes)
                std::cmp::Ordering::Greater => crate::info_ui::c15(0x1284),
                std::cmp::Ordering::Less => rgb(0.8, 0.15, 0.1),
                _ => black(),
            };
            let (la, lb) = (fmt(a), fmt(b));
            s.text(g, 500.0 - text_width(&lb, 14.0), y, &lb, 14.0, c);
            s.text(g, 601.0 - text_width(&la, 14.0), y, &la, 14.0, black());
        }
        s.put_centered(g, F_INFO14, 404.0, 200.0, tr("STR_YEAREND_HIGHLIGHTS"), black());
        let mut y = 216.0;
        for k in 0..9 {
            let i = (p + k) % 500;
            let v = self.club.event_log.get(i).copied().unwrap_or(0);
            if v == 0 {
                continue;
            }
            let t = self.club.event_text(v);
            if t.is_empty() {
                continue;
            }
            if has {
                s.image_part(g, e, 187.0, y, 187.0, 291.0, 429.0, 15.0);
            } else {
                s.fill(g, 187.0, y, 429.0, 15.0, rgb(0.9, 0.88, 0.8));
            }
            s.text_centered(
                g,
                404.0,
                y + 12.0,
                &trf("STR_YEAREND_HIGHLIGHT", &[("MONTH", &tr(MONTHS[k.min(7)])), ("EVENT", &t)]),
                14.0,
                black(),
            );
            y += 15.0;
        }
        for l in self.year_notice.lines() {
            if has {
                s.image_part(g, e, 187.0, y, 187.0, 291.0, 429.0, 15.0);
            }
            s.text_centered(g, 404.0, y + 12.0, l, 14.0, rgb(0.8, 0.1, 0.1));
            y += 15.0;
        }
        if has {
            // the bottom piece carries a dark gold tick, which the exe covers with the OkStates cut: blue, lit under the
            // pointer (footage of the original: blue at (550, y + 8) with the pointer away from it)
            s.image_part(g, e, 187.0, y, 187.0, 374.0, 429.0, 55.0);
            self.ok_tick(g, &s, 550.0, y + 8.0, false);
        } else {
            s.text_centered(g, 404.0, y + 34.0, tr("STR_OK"), 16.0, black());
        }
        g.flush();
    }

    // ---- the membership roster (0x454c50) ---------------------------------------------------------------------------

    /// The members listed: every record that has played a round, by name as the exe's strcmp minimum search orders them
    /// (byte order, so capitals first; of equal names the later record comes first).
    pub fn roster_rows(&self) -> Vec<usize> {
        let name = |r: usize| self.club.roster.get(r).map(|p| p.name.as_str()).unwrap_or("");
        let mut rows: Vec<usize> = (0..self.club.members.len()).filter(|&r| self.club.members[r].rounds != 0).collect();
        rows.sort_by(|&a, &b| name(a).as_bytes().cmp(name(b).as_bytes()).then(b.cmp(&a)));
        rows
    }

    /// The roster's live spots: 0 the OK tick (732..775, 548..591), 1 the up arrow and 2 the down arrow of the scroll
    /// column (767..784, 80..116 and 490..526), -1 elsewhere.
    pub fn roster_spot(vx: f32, vy: f32) -> i32 {
        let (x, y) = (vx.floor() as i32, vy.floor() as i32);
        if (732..=775).contains(&x) && (548..=591).contains(&y) {
            0
        } else if (767..=784).contains(&x) && (80..=116).contains(&y) {
            1
        } else if (767..=784).contains(&x) && (490..=526).contains(&y) {
            2
        } else {
            -1
        }
    }

    /// A click on the roster: a left click on the tick closes it, on an arrow scrolls by up to three rows (never past the
    /// last full page), anywhere else does nothing; a right click closes it, as a key does.
    pub fn roster_click(&mut self, vx: f32, vy: f32, right: bool) {
        if right {
            return self.close_info();
        }
        let n = self.roster_rows().len().max(1) as i32;
        let off = self.roster_offset as i32;
        match Self::roster_spot(vx, vy) {
            0 => self.close_info(),
            1 if off > 0 => self.roster_offset = (off - off.clamp(1, 3)) as usize,
            2 if off < n - 22 => self.roster_offset = (off + (n - off - 22).clamp(1, 3)) as usize,
            _ => {}
        }
    }

    pub fn draw_roster(&mut self, g: &mut Gfx) {
        let s = Ui::new(self.draw_w, self.draw_h);
        self.view = s.view;
        crate::info_ui::dim(g, &s);
        if self.art.roster.tex.is_some() {
            s.image(g, &self.art.roster, 0.0, 0.0);
        } else {
            s.fill(g, 0.0, 0.0, 800.0, 600.0, rgba(0.9, 0.88, 0.8, 0.97));
        }
        // the title in the large face (0x821020), the rest in the body face (0x821ee8); all text black; the exe's y are tops
        let ink = c15(0);
        s.text(g, 212.0, top(19.0, 24.0), tr("STR_ROSTER_TITLE"), 24.0, ink);
        let row = |y: f32| top(y, 14.0);
        s.text(g, 33.0, row(60.0), tr("STR_ROSTER_MEMBER"), 14.0, ink);
        for (x, t) in
            [(170.0, tr("STR_ROSTER_LOW")), (209.0, tr("STR_ROSTER_HCP")), (249.0, tr("STR_ROSTER_RNDS")), (320.0, tr("STR_ROSTER_STATUS"))]
        {
            s.text_centered(g, x, row(60.0), t, 14.0, ink);
        }
        // the hole numbers centred in 19 pixel cells, 21 apart
        for h in 1..19 {
            s.text_centered(g, 381.0 + 21.0 * (h - 1) as f32 + 9.5, row(60.0), &format!("{h}"), 14.0, ink);
        }
        let rows = self.roster_rows();
        let n = rows.len().max(1);
        let off = self.roster_offset.min(rows.len().saturating_sub(22));
        self.roster_offset = off;
        let bt = &self.art.roster_buttons;
        let has_bt = bt.tex.is_some();
        // the scroll track and its thumb, only with more than a page of members
        if rows.len() > 22 {
            if self.art.roster_scroll.tex.is_some() {
                s.image(g, &self.art.roster_scroll, 767.0, 80.0);
            }
            let ty = (off * 364 / n) as f32;
            let th = (364.0 - ty).min((8008 / n) as f32);
            s.fill(g, 773.0, 122.0 + ty, 6.0, th, c15(0x7fff));
        }
        for (k, &r) in rows.iter().skip(off).take(22).enumerate() {
            let m = &self.club.members[r];
            let y = 89.0 + 20.0 * k as f32;
            let name = self.club.roster.get(r).map(|p| p.name.clone()).unwrap_or_default();
            s.text(g, 28.0, row(y), &name, 14.0, ink);
            // status: the level bits, -1 for a member who resigned for good
            let status = if m.gone == 0xff { -1 } else { (m.level & 7) as i32 };
            if status != 1 && has_bt {
                // navy (Member and no level), silver, gold (and above), red (resigned)
                let ball = match status {
                    -1 => 3,
                    3 => 1,
                    s if s > 3 => 2,
                    _ => 0,
                };
                s.image_part(g, bt, 122.0, y - 4.0, 46.0 + 20.0 * ball as f32, 1.0, 19.0, 18.0);
            }
            let dash = |v: i32| if v <= 0 { "-".to_string() } else { v.to_string() };
            s.text_centered(g, 170.0, row(y), &dash(m.best as i32), 14.0, ink);
            s.text(g, 209.0, row(y), &dash(m.avg as i32), 14.0, ink);
            s.text(g, 249.0, row(y), &dash(m.rounds), 14.0, ink);
            // per hole: the camera (bit 0, story scene) or else the heart (bit 1, happy ending), and the red ball where the
            // member quit (bit 2); odd holes take the cut for the darker checker cell (y 20), even holes the lighter (y 1)
            for h in 1..19 {
                let b = m.holes[h];
                let x = 381.0 + 21.0 * (h - 1) as f32;
                let cy = if h % 2 == 1 { 20.0 } else { 1.0 };
                if b & 3 != 0 && has_bt {
                    let cx = if b & 1 != 0 { 126.0 } else { 146.0 };
                    s.image_part(g, bt, x, y - 4.0, cx, cy, 19.0, 18.0);
                }
                if b & 4 != 0 && has_bt {
                    s.image_part(g, bt, x, y - 4.0, 106.0, cy, 19.0, 18.0);
                }
            }
            let text = match status {
                -1 => tr("STR_MEMBER_RESIGNED"),
                1..=4 => tr(LEVELS[status as usize]),
                _ => "",
            };
            if !text.is_empty() {
                s.text_centered(g, 320.0, row(y), text, 14.0, ink);
            }
        }
        for (k, (x, t)) in [
            (82.0, tr("STR_MEMBER_MEMBER")),
            (208.0, tr("STR_MEMBER_SILVER")),
            (326.0, tr("STR_MEMBER_GOLD")),
            (450.0, tr("STR_MEMBER_RESIGNED")),
            (573.0, tr("STR_ROSTER_PHOTO_OPP")),
            (693.0, tr("STR_ROSTER_HAPPY_ENDING")),
        ]
        .into_iter()
        .enumerate()
        {
            // words wider than their pill (a translation, issue #164): a little smaller, else on two lines in the pill (26
            // pixels high round the words' middle), else cut, clear of the marks beside them (ui.rs fit_in)
            let w = ROSTER_LEGEND_ROOMS[k];
            match crate::ui::fit_in(crate::ui::fnt_for(14.0), t, (x - w / 2.0, 530.0, w, ROSTER_PILL_H)) {
                None => s.text_centered(g, x, row(536.0), t, 14.0, ink),
                Some((f, lines)) => {
                    for (l, cx, ty) in lines {
                        s.put_centered(g, f, cx, ty, &l, ink);
                    }
                }
            }
        }
        // the OK tick and, under the pointer, the arrow's lit piece
        self.ok_tick(g, &s, 732.0, 548.0, false);
        let (px, py) = self.info.pointer;
        if has_bt {
            match Self::roster_spot(px, py) {
                1 => s.image_part(g, bt, 767.0, 80.0, 166.0, 1.0, 18.0, 37.0),
                2 => s.image_part(g, bt, 767.0, 490.0, 185.0, 1.0, 18.0, 37.0),
                _ => {}
            }
        }
        g.flush();
    }
}

/// A skill's value as the skill cards print it: "+10%" to "+90%", "100%" at ten points.
pub fn skill_value(v: u8) -> String {
    format!("{}{}%", if v < 10 { "+" } else { "" }, v as i32 * 10)
}

/// The generic hover label (0x432620) at the pointer itself (the card reads the pointer with 0x47ab50 and passes it as
/// is): see `panels_ui::tip_bar`.
pub fn tooltip(g: &mut Gfx, s: &Ui, mx: f32, my: f32, t: &str) {
    if t.is_empty() {
        return;
    }
    crate::panels_ui::tip_bar(g, s, t, mx, my + 5.0);
}

/// Money as the info screens print it: digits with thousands commas, no currency sign.
pub fn digits(v: i64) -> String {
    format!("{}{}", if v < 0 { "-" } else { "" }, crate::ui::group(v.unsigned_abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_story_keeps_clear_of_the_cards_buttons() {
        // letters 5 pixels wide, broken anywhere
        let wrap = |t: &str, w: f32| -> Vec<String> {
            t.as_bytes().chunks((w / 5.0) as usize).map(|c| String::from_utf8_lossy(c).into_owned()).collect()
        };
        let told = |holes: std::ops::RangeInclusive<usize>, len: usize| -> Vec<Exchange> {
            holes.map(|hole| Exchange { hole, says: [("a".repeat(len), true), ("b".repeat(len), false)] }).collect()
        };
        let end = |p: &StoryPage| p.lines.last().unwrap().1 + STORY_LINE;
        // a short one: the original's page and steps
        let p = layout_story(&told(1..=4, 30), wrap);
        assert_eq!((p.lines.len(), p.grow, p.lines[2].0), (8, 0.0, 258.0));
        assert!(end(&p) <= STORY_END);
        // one with wrapped lines: all of it shows and the page grows to hold it
        let p = layout_story(&told(1..=5, 70), wrap);
        assert_eq!((p.lines.len(), p.lines[4].0), (20, 253.0));
        assert!(p.grow > 0.0 && end(&p) == STORY_END + p.grow);
        // longer than the page can grow: the newest lines stay
        let p = layout_story(&told(1..=18, 70), wrap);
        assert!(p.grow <= STORY_GROW);
        assert_eq!((p.lines[0].0, p.lines.last().unwrap().0), (248.0, 273.0));
        assert_eq!(layout_story(&[], wrap), StoryPage::default());
    }

    #[test]
    fn card_words_and_values() {
        assert_eq!(and_list(&["a"]), "a");
        assert_eq!(and_list(&["a", "b", "c"]), "a, b and c");
        assert_eq!(trait_words(0x15), vec!["Neat", "Active", "Nice"]);
        assert_eq!(skill_value(5), "+50%");
        assert_eq!(skill_value(10), "100%");
        assert_eq!(dist(10.0, 4.0), 12.0);
        assert_eq!(dist(4.0, 10.0), 12.0);
        let mut g = sg_core::golfer::Golfer::default();
        g.args[..6].copy_from_slice(&[0x4001, 0xc002, 0x4003, 0x8004, 0x4005, 0xc000]);
        assert_eq!(trend(&g), 2);
        g.mood = 10;
        assert_eq!(bars(&g)[0].1, 0);
        g.mood = -3;
        assert_eq!(bars(&g)[0].1, 80);
        assert_eq!(bars(&g)[1].1, 20);
    }
}
