//! Ambient life and water in the app: animals, the fly-overs, the ball splash, and the water effects the exe draws on water
//! tiles (shore ripples, rocks and coral, dolphins and fountains on scenic water, waterfalls and their spray where water
//! meets higher water: sg_core::decor::waterfalls). The rules are in sg_core::wildlife; the
//! tile rules for the water effects follow the exe's main frame (docs/PUBLISHER_EXE_NOTES.md, "Wildlife and water").

use crate::app::*;
use sg_core::course::{idx, inside};
use sg_core::terrain::TILE_SIZE;
use sg_core::wildlife::{self, KINDS};

const WATER_PALS: [&str; 4] = ["ParkWater Palette", "DesWater Palette", "TropWater Palette", "LinksWater Palette"];
const RIPPLES: [[&str; 3]; 4] = [
    ["rippleParkA", "rippleParkB", "rippleParkC"],
    ["rippleDesA", "rippleDesB", "rippleDesC"],
    ["waveTropA", "waveTropA", "waveTropA"],
    ["waveLinksA", "waveLinksA", "waveLinksA"],
];
/// Above-surface rocks A, B and the three underwater pieces (the exe's above-surface index 2 lands on underwater A).
const ROCKS: [[&str; 5]; 4] = [
    ["ASparkrockA", "ASparkrockB", "UWparkrockA", "UWparkrockB", "UWparkrockC"],
    ["ASdesrockA", "ASdesrockB", "UWdesrockA", "UWdesrockB", "UWdesrockC"],
    ["AStropsandA", "AStropsandB", "UWtropcoralA", "UWtropcoralB", "UWtropcoralC"],
    ["ASlinksrockA", "ASlinksrockB", "UWlinksrockA", "UWlinksrockB", "UWlinksrockC"],
];
const DOLPHINS: [&str; 4] = ["dolphin", "dolphinDesert", "dolphinTropical", "dolphinLinks"];
const SPRAYS: [&str; 4] = ["waterspray", "Desert_waterspray", "Trop_waterspray", "Links_waterspray"];

/// World units per exe screen pixel at full zoom (an exe tile is 64 pixels wide on screen and 100 world units here).
const PX: f32 = TILE_SIZE / 64.0;

/// The facing (added to the camera's quarter turn) of a four-view animal, bird or sailboat moving along exe heading `h`
/// (0 north, 2 east, ...): the exe asks for view ((camera eighths - h - 2) & 7) / 2 (0x4308b7 for the animals, the bird and
/// sailboat cases of the fly-over loop), i.e. the camera's quarter turn plus floor((-h - 2) / 2). The port used h / 2,
/// which showed a bird flying east side on to the viewer, a blimp a quarter turn off and animals walking backwards.
pub(crate) fn four_view_facing(h: i32) -> i32 {
    (-h - 2).div_euclid(2)
}

impl App {
    fn animal_sprite(&mut self, kind: i32, clip: &str) -> (Option<usize>, Option<usize>) {
        // each clip carries its own colours; the kind palettes the exe also loads are not needed for them
        let _ = kind;
        let body = self.sprite_for(&format!("Animals/{clip}.flc"), false, None);
        let shadow = self.sprite_for(&format!("Animals/{clip}Shadow.flc"), true, None);
        (body, shadow)
    }

    pub(crate) fn frames_of(&self, s: Option<usize>) -> i32 {
        s.map(|s| self.sprites[s].s.frames_per_view).unwrap_or(1)
    }

    /// How many ticks an animal's clip (0 walk, 1 stand, 2 down, 3 loop) of `n` frames lasts: as many, but on a world pack's
    /// property about as many as the original's clip (wildlife::world_steps).
    fn animal_steps(&self, kind: i32, clip: usize, n: i32) -> i32 {
        if self.land.as_ref().is_some_and(|l| l.slot.property >= 16) {
            wildlife::world_steps(kind, clip, n)
        } else {
            n
        }
    }

    /// After the club's tick: tiles retyped by the player may draw wildlife; the animals and the fly-overs move.
    pub fn wildlife_tick(&mut self) {
        let theme = self.exe_theme();
        for (a, b) in std::mem::take(&mut self.retyped) {
            self.club.wildlife.retyped(&self.course, &mut self.exe_rng, a, b, theme);
        }
        let mut table = [[1i32; 4]; 9];
        for (k, row) in table.iter_mut().enumerate() {
            for (s, n) in row.iter_mut().enumerate() {
                let clip = KINDS[k].clips[s];
                let (body, _) = self.animal_sprite(k as i32, clip);
                *n = self.animal_steps(k as i32, s, self.frames_of(body));
            }
        }
        let frames = move |kind: i32, state: i32| table[kind.clamp(0, 8) as usize][wildlife::clip_index(state)];
        self.club.wildlife_tick(&mut self.course, &mut self.exe_rng, &frames);
        let tick = self.game_tick;
        // test hook for stills of the fly-overs: SG_FLYER="slot,tile x,tile y,heading" keeps that fly-over in the air there
        if let Some(v) =
            std::env::var("SG_FLYER").ok().map(|s| s.split(',').filter_map(|t| t.trim().parse::<i32>().ok()).collect::<Vec<_>>())
        {
            if let [k, a, b, h] = v[..] {
                let f = &mut self.club.wildlife.flyers[k.clamp(0, 3) as usize];
                if !f.active {
                    *f = wildlife::Flyer { kind: k.clamp(0, 3), active: true, x: a << 10, y: b << 10, h: 40, heading: h };
                }
            }
        }
        self.club.flyers_tick(&self.course, &mut self.exe_rng, tick);
        self.happenings_sounds();
        for (slot, (x, y)) in std::mem::take(&mut self.club.wildlife.sounds) {
            let (wx, wz) = self.units_to_world(x, y);
            self.slot_sound(slot, wx, wz);
        }
        let new: Vec<String> = self.club.wildlife.labels.iter().filter(|l| l.3 == 47).map(|l| l.2.clone()).collect();
        for t in new {
            println!("[{:6.1}s] {t}", self.sim_time);
            self.show_toast(&t);
        }
    }

    /// Rebuilds the ambient props: animals, fly-overs, the splash, and the water effects (their frames follow the tick).
    pub fn update_ambient_props(&mut self) {
        self.props.retain(|p| !p.ambient);
        if self.land.is_none() {
            return;
        }
        let theme = self.exe_theme().min(3) as usize;
        let tick = self.game_tick as i32;
        let mut add: Vec<Prop> = Vec::new();
        // animals
        let animals = self.club.wildlife.animals.clone();
        if self.club.wildlife.enabled {
            for (ai, a) in animals.iter().enumerate().filter(|(_, a)| a.kind >= 0) {
                let (body, shadow) = self.animal_sprite(a.kind, a.clip());
                let n = self.frames_of(body);
                let (x, z) = self.units_to_world(a.x, a.y);
                let lift = if a.t < 0 { -(wildlife::DROP[(a.t + 20).clamp(0, 19) as usize] * 4) as f32 * PX } else { 0.0 };
                const DX: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];
                const DY: [f32; 8] = [-1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0];
                let k = (a.heading & 7) as usize;
                add.push(Prop {
                    x,
                    z,
                    body,
                    shadow,
                    frame: a.shown_frame(n, self.animal_steps(a.kind, wildlife::clip_index(a.state), n)),
                    heading: DY[k].atan2(DX[k]).to_degrees(),
                    facing: four_view_facing(a.heading),
                    scale: a.scale() as f32 / 4.0,
                    lift,
                    track: 0x4000_0000 | ai as u32,
                    ..Default::default()
                });
            }
        }
        // fly-overs
        for (fi, f) in self.club.wildlife.flyers.into_iter().enumerate() {
            if !f.active || self.course.oob(f.x >> 10, f.y >> 10) {
                continue;
            }
            let (x, z) = self.units_to_world(f.x, f.y);
            let (file, shadow, lift, frame) = match f.kind {
                wildlife::BALLOON => ("Scenic/hotair01".to_string(), Some("Scenic/hotair01Shadow"), (f.h - 22) as f32 * PX, 0),
                wildlife::BLIMP => ("Scenic/blimpFXS".to_string(), Some("Scenic/blimpFXSShadow"), (f.h - 32) as f32 * PX, 0),
                wildlife::SAILBOAT => (format!("Scenic/{}", wildlife::SAILBOATS[theme]), None, 0.0, tick / 2),
                _ => {
                    let bird = wildlife::BIRDS[theme];
                    let flap = tick % 48 < 2 * 8;
                    (format!("Scenic/{bird}_{}", if flap { "Fidget" } else { "SQ" }), None, 0.0, tick)
                }
            };
            let body = self.sprite_for(&format!("{file}.flc"), false, None);
            let shadow = shadow.and_then(|s| self.sprite_for(&format!("{s}.flc"), true, None));
            let n = self.frames_of(body);
            const DX: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];
            const DY: [f32; 8] = [-1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0];
            let k = (f.heading & 7) as usize;
            // the views the exe's fly-over loop (0x430360, after the animals) asks for: the blimp always its view
            // (camera quarter - 2), side on to its flight along +x; the balloon a view fixed by its row, whatever the camera;
            // birds and sailboats the animals' rule (four_view_facing)
            let (facing, view) = match f.kind {
                wildlife::BLIMP => (-2, None),
                wildlife::BALLOON => (0, Some((f.y >> 10) & 3)),
                _ => (four_view_facing(f.heading), None),
            };
            add.push(Prop {
                x,
                z,
                body,
                shadow,
                frame: frame.rem_euclid(n.max(1)),
                heading: DY[k].atan2(DX[k]).to_degrees(),
                facing,
                view,
                lift,
                track: 0x5000_0000 | fi as u32,
                level: f.kind == wildlife::BLIMP,
                ..Default::default()
            });
        }
        // Enhanced graphics' life on the course (fx_life.rs): now and then the theme's bird of prey wheels over the course in
        // ones and twos, the original's own sprite and wingbeat; drawing only, the fly-over slots are not touched
        if crate::fx::active() && crate::fx::settings().life {
            for (i, (mx, my, k)) in self.fx_soarers().into_iter().enumerate() {
                let (x, z) = self.units_to_world(mx, my);
                let bird = wildlife::BIRDS[theme];
                let t = tick + 13 * i as i32;
                let flap = t.rem_euclid(48) < 2 * 8;
                let body = self.sprite_for(&format!("Scenic/{bird}_{}.flc", if flap { "Fidget" } else { "SQ" }), false, None);
                let n = self.frames_of(body);
                const DX: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];
                const DY: [f32; 8] = [-1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0];
                add.push(Prop {
                    x,
                    z,
                    body,
                    frame: t.rem_euclid(n.max(1)),
                    heading: DY[k].atan2(DX[k]).to_degrees(),
                    facing: four_view_facing(k as i32),
                    track: 0x5100_0000 | i as u32,
                    ..Default::default()
                });
            }
        }
        // a world event's herds, flights and what falls (happenings_ui.rs)
        add.extend(self.happening_props());
        // Enhanced graphics' tournament crowds (fx_crowd.rs)
        if crate::fx::active() && crate::fx::settings().crowds {
            add.extend(self.fx_spectators());
        }
        // the splash
        if let Some((sx, sy, n)) = self.club.wildlife.splash {
            let body = self.sprite_for("Scenic/Splash.flc", false, None);
            let (x, z) = self.units_to_world(sx, sy);
            add.push(Prop { x, z, body, frame: n, ..Default::default() });
        }
        // water effects
        let depth = &self.water_depth;
        if depth.len() == (sg_core::course::n() * sg_core::course::n()) as usize {
            let water = |a: i32, b: i32| inside(a, b) && self.course.ty[idx(a, b)] == sg_core::course::t::WATER;
            let wpal = format!("Water/{}.pcx", WATER_PALS[theme]);
            let mut items: Vec<(i32, i32, String, i32, i32, bool)> = Vec::new();
            for a in 0..sg_core::course::n() {
                for b in 0..sg_core::course::n() {
                    let i = idx(a, b);
                    if depth[i] == 255 {
                        continue;
                    }
                    // shore ripples on the +b shore, two tiles in three
                    if water(a, b - 1)
                        && water(a - 1, b)
                        && water(a + 1, b)
                        && !water(a, b + 1)
                        && depth.get(idx(a, b - 1)).is_some_and(|&d| d != 0)
                        && (a + b) % 3 != 0
                    {
                        let f = RIPPLES[theme][((a + 2 * b) % 3) as usize];
                        let facing = if theme >= 2 { 1 } else { 3 };
                        items.push((a, b, format!("Water/{f}"), tick + 7 * a, facing, true));
                    }
                    // rocks and coral in shallow, flat water
                    if water(a + 1, b) && water(a, b + 1) && water(a + 1, b + 1) && depth[i] <= 1 {
                        let mut id = -1;
                        if ((a - b) * 3) & 7 == 0 {
                            id = (a + b) % 3;
                        }
                        if (b * b + 3 * a) % 13 == 0 {
                            id = 2 + (a + b) % 3;
                        }
                        if id >= 0 {
                            let f = ROCKS[theme][id as usize];
                            items.push((a, b, format!("Water/{f}"), tick, (a - b + 1).rem_euclid(4), true));
                        }
                    }
                    // scenic water: dolphins in open water, else a fountain (a rock in the desert)
                    if self.course.flags[i] & sg_core::course::f::SCENIC != 0 && self.course.flags[i] & sg_core::course::f::PATH == 0 {
                        let ty = self.course.ty[i];
                        if ty == sg_core::course::t::WATER && depth[i] != 0 {
                            let c = (tick + 7 * a + 3 * b) & 63;
                            if c < 15 {
                                items.push((
                                    a,
                                    b,
                                    format!("Scenic/{}", DOLPHINS[theme]),
                                    c,
                                    (((tick + 7 * a + 3 * b) >> 6) + a + b) & 3,
                                    false,
                                ));
                            }
                        } else if ty == sg_core::course::t::WATER {
                            if theme == 1 {
                                items.push((a, b, "Scenic/Desert Water Rock".to_string(), 0, (a - 2 * b) & 3, false));
                            } else {
                                items.push((a, b, format!("Scenic/{}", SPRAYS[theme]), tick, 0, false));
                            }
                        }
                    }
                }
            }
            for (a, b, file, frame, facing, flat) in items {
                let body = self.sprite_for(&format!("{file}.flc"), false, if flat { Some(&wpal) } else { None });
                let n = self.frames_of(body);
                let (x, z) = self.terrain.tile_centre(a, b);
                add.push(Prop { x, z, body, frame: frame.rem_euclid(n.max(1)), facing, flat, in_water: flat, ..Default::default() });
            }
            // waterfalls and their spray where water meets higher water, laid out at the exe zoom nearest the port's and
            // scaled to it; the exe draws them straight onto the frame in its tile loop (0x4628d0, not the sprite queue), so
            // they go with the ground overlays, under every sorted sprite
            let rot = 2 * ((self.rot / 90.0).round() as i32).rem_euclid(4);
            let ez = self.exe_zoom();
            // (a camera that eases or stands between the levels takes the closest one's, so that no fall jumps or goes missing
            // as it zooms)
            let z = if ez >= 3.0 || self.air_scale().is_some() {
                4
            } else if ez >= 1.5 {
                2
            } else {
                1
            };
            // (by the camera's own zoom: the nearest level's put them off the water at the smooth camera's in-between zooms
            // and past the original's closest)
            let k = self.view_zoom() / ZOOM_UNIT / z as f32;
            let fit = self.falls_fit(theme as u8, &wpal);
            self.falls_fitted = fit;
            for a in 0..sg_core::course::n() {
                for b in 0..sg_core::course::n() {
                    if self.calm_sea(a, b) {
                        continue;
                    }
                    let falls = sg_core::decor::waterfalls(&self.course, a, b, rot, z);
                    if fit {
                        self.fitted_falls(&falls, (a, b), rot, theme as u8, &wpal, tick, &mut add);
                        // (their spray stays where the original puts it, on the pool)
                    }
                    for f in falls {
                        if fit && matches!(f.sprite, 0x237 | 0x238) {
                            continue;
                        }
                        let Some(file) = sg_core::decor::fall_file(f.sprite, theme as u8) else { continue };
                        let body = self.sprite_for(&format!("{file}.flc"), false, Some(&wpal));
                        let n = self.frames_of(body);
                        let (x, z) = self.terrain.tile_centre(a, b);
                        add.push(Prop {
                            x,
                            z,
                            body,
                            frame: (7 * a + tick).rem_euclid(n.max(1)),
                            view: Some(f.view),
                            shift: (f.dx as f32 * k, f.dy as f32 * k),
                            flat: true,
                            ..Default::default()
                        });
                    }
                }
            }
        }
        for mut p in add {
            p.ambient = true;
            if p.body.is_some() {
                self.props.push(p);
            }
        }
    }
}

impl App {
    /// Whether the waterfalls are drawn on the very steps they pour over: in Enhanced graphics, and in a world pack that
    /// brings its own. The original's stand as pictures of two heights, whatever the step.
    fn falls_fit(&mut self, theme: u8, pal: &str) -> bool {
        crate::fx::active()
            || sg_core::decor::fall_file(0x237, theme)
                .and_then(|file| self.sprite_for(&format!("{file}.flc"), false, Some(pal)))
                .is_some_and(|si| self.sprites[si].world)
    }

    /// The falls of water tile (a, b), each stretched over its step from the upper water to the lower.
    fn fitted_falls(
        &mut self,
        falls: &[sg_core::decor::Fall],
        (a, b): (i32, i32),
        rot: i32,
        theme: u8,
        pal: &str,
        tick: i32,
        add: &mut Vec<Prop>,
    ) {
        for f in falls {
            // one towards the camera goes with its spray, so that the lowest steps, which the original gives a spray only,
            // have their water too
            let (sprite, tall) = match (f.sprite, f.view) {
                (0x23b, _) => (0x237, false),
                (0x23c, _) => (0x238, true),
                (0x237, 2 | 3) => (0x237, false),
                _ => continue,
            };
            let across = sg_core::decor::fall_across(a, b, rot, f.view);
            let level = |app: &App, (a, b): (i32, i32)| {
                let (x, z) = app.terrain.tile_centre(a, b);
                [x, app.terrain.height_at(x, z), z]
            };
            let (own, other) = (level(self, (a, b)), level(self, across));
            let (upper, lower) = (own[1].max(other[1]), own[1].min(other[1]));
            if upper - lower < 0.5 {
                continue;
            }
            // half the edge between the two tiles, towards the screen's right
            let (dx, dz) = ((other[0] - own[0]) * 0.5, (other[2] - own[2]) * 0.5);
            let side = if dz * self.mv[0] - dx * self.mv[8] >= 0.0 { 1.0 } else { -1.0 };
            let (lip, foot, drop) = match (f.view, tall) {
                // away from the camera only the crest shows, at its own size (an art pixel of height is a fifth of a step)
                (2 | 3, _) => (-13.0, -8.0, sg_core::terrain::HEIGHT_STEP),
                (_, false) => (-14.0, 1.0, upper - lower),
                (_, true) => (-33.0, 4.0, upper - lower),
            };
            let fit = crate::app::FallFit {
                mid: [own[0] + dx, upper, own[2] + dz],
                along: [dz * side, -dx * side],
                drop,
                lip,
                foot,
                down: f.view & 1 == 0,
            };
            let Some(file) = sg_core::decor::fall_file(sprite, theme) else { continue };
            let body = self.sprite_for(&format!("{file}.flc"), false, Some(pal));
            let n = self.frames_of(body);
            add.push(Prop {
                x: own[0],
                z: own[2],
                body,
                frame: (7 * a + tick).rem_euclid(n.max(1)),
                view: Some(f.view),
                flat: true,
                fall: Some(fit),
                ..Default::default()
            });
        }
    }

    /// The glints on the water (0x411574), drawn straight onto the frame in the tile loop: at the closest zoom, on each water
    /// tile on the screen that wins a 2 in 3 toss every frame, k = (tick / 2 - 9 y - 11 x) & 31 picks a 5 frame twinkle out of
    /// every 64 frames, one pixel on the line through the tile's centre, (tick + 17 y) % (8 * zoom) pixels from the tile's
    /// left (the centre less 8 * zoom), grey, light grey, white, light grey, grey. Drawn before the
    /// sprites, as the tile loop draws them before the queue.
    pub fn draw_water_glints(&mut self, g: &mut crate::gfx::Gfx) {
        const COLOURS: [u32; 5] = [0x4210, 0x6318, 0x7fff, 0x6318, 0x4210];
        if self.screen != Screen::Play || self.terrain.ty.is_empty() {
            return;
        }
        let s = crate::ui::Screen::new(self.draw_w, self.draw_h);
        let ez = self.exe_zoom().round() as i32;
        // with a camera that stands between the original's levels or past them they are the size the art is, and come up
        // gradually as it nears (the original's own views: a whole pixel, at the closest zoom only)
        let (size, seen) = match self.air_scale() {
            Some(_) => (self.art_scale(), ((self.art_scale() - 0.6) / 0.4).clamp(0.0, 1.0)),
            None => (1.0, if ez < 4 { 0.0 } else { 1.0 }),
        };
        let tick = self.game_tick as i32;
        for x in 0..self.terrain.w {
            for y in 0..self.terrain.h {
                if self.terrain.type_at(x, y) != sg_core::course::t::WATER as i32 {
                    continue;
                }
                let Some((sx, sy)) = self.tile_on_screen(x, y) else { continue };
                if self.behind_land(x, y) > sg_core::terrain::HEIGHT_STEP {
                    continue;
                }
                if self.look_rng.below(3) == 0 || seen <= 0.0 {
                    continue;
                }
                let k = (tick / 2 - 9 * y - 11 * x) & 31;
                if k < 5 {
                    const W: i32 = 32; // 8 * zoom, at the closest
                    let px = (sx - W as f32 * size).floor() + ((tick + 17 * y) % W) as f32 * size;
                    let mut c = crate::info_ui::c15(COLOURS[k as usize]);
                    c[3] *= seen;
                    s.fill(g, px, sy.floor(), size, size, c);
                }
            }
        }
    }

    /// The screen point of a tile's centre while the tile is on the screen (0x42f940: up to 64 pixels past the sides, 42
    /// past the top and bottom).
    /// The port's window may show more than the 800 x 600 screen (a wider or taller window shows more of the course), so the
    /// test takes the window's visible area, never less than the 800 x 600: without that the bank rocks, glints and flower
    /// bed colours were missing towards the sides of a wide window (docs/FIXES.md 6).
    pub(crate) fn tile_on_screen(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        let (wx, wz) = self.terrain.tile_centre(x, y);
        let v = self.view;
        let (l, t) = ((-v.ox / v.scale).min(0.0), (-v.oy / v.scale).min(0.0));
        let (r, b) = (((self.draw_w - v.ox) / v.scale).max(800.0), ((self.draw_h - v.oy) / v.scale).max(600.0));
        self.screen_of_world(wx, wz).filter(|&(sx, sy)| (l - 64.0..r + 64.0).contains(&sx) && (t - 42.0..b + 42.0).contains(&sy))
    }

    /// Whether water tile (a, b) is open sea on a pack's own world, where no falls or bank rocks stand (sg_core::decor::at_sea;
    /// the original's own islands keep theirs).
    pub(crate) fn calm_sea(&self, a: i32, b: i32) -> bool {
        self.land.as_ref().is_some_and(|l| sg_core::data::world_at(l.slot.property).is_some()) && sg_core::decor::at_sea(&self.course, a, b)
    }

    /// The rocks on the water banks (sg_core::decor::bank_rocks), cuts of cliffs01.pcx stood upright at their points beside
    /// each water tile's centre, at the scale the exe's queue gives them (zoom / 4). The exe queues them (0x462a30) with the
    /// other sprites, which are drawn in the order of their points' height on the screen, so each rock comes with the depth
    /// key `draw_props` sorts the props by: its tile centre's, moved along the ground by the rock's screen offset.
    pub(crate) fn bank_rock_quads(&self) -> Vec<(f32, [crate::gfx::Vert; 6])> {
        use crate::gfx::Vert;
        let mut out = Vec::new();
        if self.cliffs.tex.is_none() {
            return out;
        }
        let (sw, sh) = (self.cliffs.w, self.cliffs.h);
        let rot = 2 * ((self.rot / 90.0).round() as i32).rem_euclid(4);
        let theme = self.exe_theme();
        let mv = self.mv;
        let (rx, ry, rz, ux, uy, uz) = (mv[0], mv[4], mv[8], mv[1], mv[5], mv[9]);
        let vscale = crate::ui::view_scale(self.draw_w, self.draw_h);
        // world units per 800 x 600 pixel, times the queue's scale. The zoom is the camera's own, not the nearest of the
        // original's levels (exe_zoom): with the smooth camera's in-between zooms, or past the original's closest with More
        // zoom and tilt, the rocks were drawn at another level's size and stood off the banks, over the grass or the water
        let k = self.upp * vscale * (self.view_zoom() / ZOOM_UNIT) / 4.0;
        // tilted (More zoom and tilt, views.rs Warp): the rock's place by the tile's centre moves with the ground, the rock
        // stands up from it like a wall
        let warp = self.sprite_warp();
        let fx = crate::fx::active();
        // a step along the ground towards the viewer: how far it moves the depth key per unit it moves the point down the
        // screen (the props' key is the eye depth of their ground point)
        let (gx, gz) = (mv[2], mv[10]);
        let down = -(mv[1] * gx + mv[9] * gz);
        let key_per_down = if down.abs() > 1e-6 { (gx * gx + gz * gz) / down } else { 0.0 };
        for a in 0..sg_core::course::n() {
            for b in 0..sg_core::course::n() {
                let i = idx(a, b);
                if self.course.ty[i] != sg_core::course::t::WATER || self.course.walls[i] == 0 || self.tile_on_screen(a, b).is_none() {
                    continue;
                }
                if self.calm_sea(a, b) {
                    continue;
                }
                let (cx, cz) = self.terrain.tile_centre(a, b);
                let cy = self.terrain.height_at(cx, cz);
                let centre_key = mv[2] * cx + mv[6] * cy + mv[10] * cz;
                let hidden = self.behind_land(a, b);
                // Enhanced graphics only: the time of day, rain and clouds tint them like the other pre-lit pictures
                // (fx_light.rs); untinted they shone white in a storm or at dusk
                let tint = if fx { self.fx_sprite_tint(cx, cz, false) } else { None };
                // the rock at the tile's back corner stands half before a waterfall that comes in on one side of it: with the
                // falls on their steps it stands beside the water, along the bank on the other side
                let aside = if self.falls_fitted {
                    let falls = sg_core::decor::waterfalls(&self.course, a, b, rot, 4);
                    let pours = |view: i32| falls.iter().any(|f| matches!(f.sprite, 0x23b | 0x23c) && f.view == view);
                    pours(1) as i32 - pours(0) as i32
                } else {
                    0
                };
                for mut r in sg_core::decor::bank_rocks(&self.course, a, b, rot, theme) {
                    if aside != 0 && (r.dx, r.dy) == (0, -20) {
                        // (no bank there, only more water: no rock)
                        let (na, nb) = sg_core::decor::fall_across(a, b, rot, if aside > 0 { 0 } else { 1 });
                        if self.course.ty_at(na, nb) == sg_core::course::t::WATER {
                            continue;
                        }
                        (r.dx, r.dy) = (16 * aside, -10);
                    }
                    let (x, y, w, h) = r.sheet;
                    // behind a cliff's top, more than half of it hidden
                    let hidden = if hidden > 0.0 && down.abs() > 1e-6 {
                        let (ox, oy) = (r.dx as f32 * k, r.dy as f32 * k / down);
                        hidden.max(self.behind_from([cx + rx * ox + gx * oy, cy, cz + rz * ox + gz * oy])) * uy
                    } else {
                        0.0
                    };
                    if hidden > 8.0 && hidden > (r.ay - r.dy) as f32 * k - h as f32 * k * 0.5 {
                        continue;
                    }
                    let (l, t) = ((r.dx - r.ax) as f32, (r.dy - r.ay) as f32);
                    let corner = |px: f32, py: f32, tu: f32, tv: f32| {
                        // up the screen: to the rock's foot as ground, from there as a height (below it as ground)
                        let up = py - r.dy as f32;
                        let up = if up < 0.0 { up * warp.height } else { up * warp.ground };
                        let (ox, oy) = (px * k, -(r.dy as f32 * warp.ground + up) * k);
                        let v = Vert::new(cx + rx * ox + ux * oy, cy + ry * ox + uy * oy, cz + rz * ox + uz * oy, tu / sw, tv / sh);
                        match tint {
                            Some(t) => v.col(t),
                            None => v,
                        }
                    };
                    // half a texel in, so the filtering does not reach the green frame round each cut
                    let (x0, y0, x1, y1) = (x as f32 + 0.5, y as f32 + 0.5, (x + w) as f32 - 0.5, (y + h) as f32 - 0.5);
                    let (w, h) = (w as f32, h as f32);
                    let p = corner(l, t, x0, y0);
                    let q = corner(l + w, t, x1, y0);
                    let r2 = corner(l + w, t + h, x1, y1);
                    let s = corner(l, t + h, x0, y1);
                    out.push((centre_key + r.dy as f32 * k * key_per_down, [p, q, r2, p, r2, s]));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fall_reaches_from_the_upper_water_to_the_lower() {
        for (down, drop) in [(true, 15.0), (false, 90.0)] {
            let f = crate::app::FallFit { mid: [500.0, 60.0, 300.0], along: [50.0, 0.0], drop, lip: -14.0, foot: 1.0, down };
            let tilt = if down { 10.0 } else { -10.0 };
            for side in [-1.0f32, 0.0, 1.0] {
                // the lip lies along the step's edge at the upper water, the foot right under it at the lower
                assert_eq!(f.at(16.0 * side, -14.0 + tilt * side), [500.0 + 50.0 * side, 60.0, 300.0]);
                assert_eq!(f.at(16.0 * side, 1.0 + tilt * side), [500.0 + 50.0 * side, 60.0 - drop, 300.0]);
            }
        }
    }
}
