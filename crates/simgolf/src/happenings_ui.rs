//! World events on the screen (sg_core::happenings, docs/MODDING.md "World packs"): the herds, the things in the sky and
//! those that fall as sprites among the course's own, in Classic and Enhanced alike, the colour laid over the course, the
//! shaking ground and the sounds. Drawing only: where everything is follows from the event and the game tick.
use crate::app::*;
use crate::gfx::{Gfx, Mat4, Mode, Uniforms, Vert};
use sg_core::happenings::{defs, Drop, HappeningDef, Now, Spot};
use sg_core::land;
use sg_core::terrain::TILE_SIZE;

/// World units per exe screen pixel at full zoom (as wild_ui.rs).
const PX: f32 = TILE_SIZE / 64.0;

const DX: [f32; 8] = [0.0, 1.0, 1.0, 1.0, 0.0, -1.0, -1.0, -1.0];
const DY: [f32; 8] = [-1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0, -1.0];

impl App {
    /// The event under way on this course, and what the pack says it is.
    fn happening(&self) -> Option<(&Now, &'static HappeningDef)> {
        let now = self.club.happenings.now.as_ref()?;
        Some((now, now.def(self.club.world)?))
    }

    /// Whether the course's property has events (the Cheats box's line).
    pub(crate) fn has_happenings(&self) -> bool {
        self.land.as_ref().is_some_and(|l| !defs(Some(l.slot.property)).is_empty())
    }

    /// Before the club's tick: where the course is. The test hook `SG_EVENT=ID[,AGE]` starts that event as if it had begun
    /// AGE ticks ago (`SG_EVENT_SEED` picks other ways across the course).
    pub(crate) fn happenings_before_tick(&mut self) {
        self.club.world = self.land.as_ref().map(|l| l.slot.property);
        let hook = std::env::var("SG_EVENT").ok().filter(|_| self.club.happenings.now.is_none() && self.club.happenings.year == 0);
        let Some(hook) = hook else { return };
        let (id, age) = hook.split_once(',').unwrap_or((&hook, "0"));
        let Some(i) = defs(self.club.world).iter().position(|d| d.id == id) else { return };
        let seed = std::env::var("SG_EVENT_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        self.club.tick = self.game_tick.wrapping_add(seed);
        if self.club.happen(&self.course, i) {
            self.club.happenings.year = u32::MAX;
            if let Some(n) = self.club.happenings.now.as_mut() {
                n.start = self.game_tick.wrapping_sub(age.parse().unwrap_or(0));
            }
            // where to look (tiles)
            if let Some((now, d)) = self.happening() {
                for (h, herd) in d.herd.iter().enumerate() {
                    let at = (0..herd.count * herd.lines).filter_map(|k| now.creature(d, h, k, self.game_tick));
                    let at: Vec<String> = at.map(|s| format!("{},{}", s.x >> 10, s.y >> 10)).collect();
                    println!("event: {} at {}", herd.sprite, at.join(" "));
                }
            }
        }
        self.club.tick = self.game_tick;
    }

    /// After the club's tick: the event's sounds.
    pub(crate) fn happenings_sounds(&mut self) {
        let Some((now, d)) = self.happening() else { return };
        let (age, left) = (now.age(self.game_tick), now.ticks);
        let Some(s) = &d.sound else { return };
        // (none started so late that it would go on over the quiet course)
        let every = now.sound_every(d);
        if age == 1 || (every > 0 && age % every == 1 && age + every / 2 < left) {
            self.snd(s, 0.7, false);
        }
    }

    fn event_sprite(&mut self, name: &str) -> (Option<usize>, Option<usize>) {
        (self.sprite_for(&format!("{name}.flc"), false, None), self.sprite_for(&format!("{name}Shadow.flc"), true, None))
    }

    /// One of a herd or a flight as a prop.
    fn event_prop(&self, s: Spot, sprite: (Option<usize>, Option<usize>), frame: u32, lift: f32, scale: f32, track: u32) -> Prop {
        let (x, z) = self.units_to_world(s.x, s.y);
        let k = (s.heading & 7) as usize;
        Prop {
            x,
            z,
            body: sprite.0,
            shadow: sprite.1,
            frame: (frame % self.frames_of(sprite.0).max(1) as u32) as i32,
            heading: DY[k].atan2(DX[k]).to_degrees(),
            facing: crate::wild_ui::four_view_facing(s.heading),
            lift: lift * PX,
            scale,
            track,
            fade: 1.0 - s.shown,
            ..Default::default()
        }
    }

    /// The event's props for this moment (wild_ui.rs adds them to the ambient ones, rebuilt every update).
    pub(crate) fn happening_props(&mut self) -> Vec<Prop> {
        let mut add = Vec::new();
        let Some((now, d)) = self.happening() else { return add };
        let now = now.clone();
        let tick = self.game_tick;
        let age = now.age(tick);
        for (h, herd) in d.herd.iter().enumerate() {
            let sprite = self.event_sprite(&herd.sprite);
            for k in 0..herd.count * herd.lines {
                if let Some(s) = now.creature(d, h, k, tick) {
                    let track = 0x5200_0000 | (h as u32) << 12 | k;
                    add.push(self.event_prop(s, sprite, age / herd.anim.max(1) * herd.stride.max(1) + 3 * k, herd.lift, herd.scale, track));
                }
            }
        }
        for (f, fl) in d.flight.iter().enumerate() {
            let sprite = self.event_sprite(&fl.sprite);
            for k in 0..fl.count {
                if let Some(s) = now.flyer(d, f, k, tick) {
                    let track = 0x5300_0000 | (f as u32) << 12 | k;
                    let mut p = self.event_prop(s, sprite, age / fl.anim.max(1) + k, fl.height, fl.scale, track);
                    p.level = true;
                    add.push(p);
                }
            }
        }
        for (f, fl) in d.fall.iter().enumerate() {
            let (body, shadow) = self.event_sprite(&fl.sprite);
            let Some(b) = body else { continue };
            let (frames, views) = (self.frames_of(body).max(1) as u32, self.sprites[b].s.views.max(1) as u32);
            let lands = fl.lands.as_ref().and_then(|l| self.sprite_for(&format!("{l}.flc"), false, None));
            let land_frames = lands.map_or(0, |l| self.frames_of(Some(l)).max(1) as u32);
            let mut drops: Vec<Drop> = Vec::new();
            let course = &self.course;
            now.drops(d, f, tick, frames * fl.anim.max(1), land_frames, |p| {
                // (over the property only, not in the dark past its edge: a cloud along the ground is wide, so all of it)
                let r = if fl.speed == 0.0 && fl.height < 60.0 { 1 } else { 0 };
                let at = (p.x.floor() as i32, p.y.floor() as i32);
                if (-r..=r).all(|a| (-r..=r).all(|b| !course.oob(at.0 + a, at.1 + b))) {
                    drops.push(p);
                }
            });
            let mut landed = false;
            for p in drops {
                let (ux, uy) = ((p.x * 1024.0) as i32, (p.y * 1024.0) as i32);
                let (x, z) = self.units_to_world(ux, uy);
                // well off the screen: nothing to draw
                let Some((sx, sy)) = self.screen_of_world(x, z) else { continue };
                let up = p.up * self.view_zoom() / ZOOM_UNIT / 4.0;
                if !(-160.0..960.0).contains(&sx) || !(-160.0..800.0).contains(&(sy - up)) && !(-160.0..800.0).contains(&sy) {
                    continue;
                }
                if p.landed.is_none_or(|t| t < fl.rest) {
                    add.push(Prop {
                        x,
                        z,
                        body,
                        shadow: shadow.filter(|_| fl.speed != 0.0),
                        frame: if p.landed.is_some() { 0 } else { (p.age / fl.anim.max(1) % frames) as i32 },
                        view: Some((p.kind % views) as i32),
                        lift: p.up * PX,
                        scale: fl.scale,
                        track: 0x5400_0000 | (f as u32) << 20 | (p.track & 0xf_ffff),
                        ..Default::default()
                    });
                }
                if let (Some(l), Some(t)) = (lands, p.landed) {
                    if t < land_frames {
                        add.push(Prop { x, z, body: Some(l), frame: t as i32, ..Default::default() });
                    }
                    landed |= t == 0 && (0.0..800.0).contains(&sx) && (0.0..600.0).contains(&sy);
                }
            }
            // (one every few seconds: with a hundred in the air it would never stop)
            if let (true, Some(s), true) = (landed, &fl.sound, tick.wrapping_sub(self.happening_heard) >= 50) {
                self.happening_heard = tick;
                self.snd(s, 0.45, false);
            }
        }
        for st in &d.stand {
            let sprite = self.event_sprite(&st.sprite);
            let places: Vec<(i32, i32, i32)> = self
                .land
                .as_ref()
                .map(|l| {
                    let kind = sg_core::data::LANDMARK_IDS.iter().position(|i| *i == st.at);
                    l.objects
                        .iter()
                        .filter(|o| match kind {
                            Some(k) => o.kind == land::K_LANDMARK && o.sub == k as i32,
                            None => o.kind == land::K_CLUBHOUSE,
                        })
                        .map(|o| (o.a, o.b, l.footprint_size(o)))
                        .collect()
                })
                .unwrap_or_default();
            for (a, b, size) in places {
                let (x0, z0) = self.terrain.tile_centre(a, b);
                let mid = (size - 1) as f32 * 0.5 * TILE_SIZE;
                // a little nearer the viewer than the landmark, to be drawn over it
                let near = (self.mv[2] * 0.02 * TILE_SIZE, self.mv[10] * 0.02 * TILE_SIZE);
                let frame = (age / st.anim.max(1)) as i32 % self.frames_of(sprite.0).max(1);
                add.push(Prop {
                    x: x0 + mid + near.0,
                    z: z0 + mid + near.1,
                    body: sprite.0,
                    shadow: sprite.1,
                    frame,
                    lift: st.lift * PX,
                    scale: st.scale,
                    ..Default::default()
                });
            }
        }
        add
    }

    /// How far the ground's shaking moves the camera (world units).
    pub(crate) fn happening_shake(&self) -> (f32, f32) {
        let Some((now, d)) = self.happening().filter(|(_, d)| d.shake > 0.0) else { return (0.0, 0.0) };
        if self.screen != Screen::Play {
            return (0.0, 0.0);
        }
        let k = d.shake * PX * now.strength(self.game_tick);
        let t = self.game_tick;
        // now and then, not all the time: a third of the time it is still
        let on = if t % 96 < 56 { ((t % 96) as f32 / 56.0 * std::f32::consts::PI).sin() } else { 0.0 };
        let s = |m: u32| (sg_core::weather::unit(sg_core::weather::hash(&[t, m])) - 0.5) * 2.0;
        (s(1) * k * on, s(2) * k * on)
    }

    /// The event's colour over the course, under the interface.
    pub(crate) fn draw_happening_tint(&self, g: &mut Gfx) {
        let Some((now, d)) = self.happening() else { return };
        let Some(c) = d.tint else { return };
        let a = d.tint_strength as f32 / 100.0 * now.strength(self.game_tick);
        if a <= 0.0 {
            return;
        }
        let col = [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a];
        let u = Uniforms::flat(&Mat4::identity(), &Mat4::identity());
        let v = |x: f32, y: f32| Vert::new(x, y, 0.0, 0.0, 0.0).col(col);
        g.quad(Mode::Flat, None, &u, [v(-1.0, 1.0), v(1.0, 1.0), v(1.0, -1.0), v(-1.0, -1.0)]);
    }
}
