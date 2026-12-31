//! What a property a pack adds can have of its own: a bonus after each of the original's, scenery and a mix of land.
//! (A test program of its own: it installs game data for the whole process.)

use sg_core::data::{self, Data, Tables};
use sg_core::land::{self, flag, ExeRng, Land, Noise, Slot, K_LANDMARK, T_OUT, T_ROUGH, T_WASTE, T_WATER};

const WORLDS: &str = r#"
[[property]]
id = "strewn"
index = 29
name = "Strewn"
course = "Strewn"
bonus = "Barns"
map_x = 100
map_y = 100
theme = "parkland"
coast = "inland"
relief = "gentle"
scattered = ["barn", "sundial"]
spots = 16
scenery = true
[property.land]
streaks = ["brush"]
creek = "waste-bunker"
banks = ["rocks"]
low = "palm-tree"
high = "rocks"

[[property]]
id = "seaside"
index = 30
name = "Seaside"
course = "Seaside"
bonus = "Lighthouses"
map_x = 100
map_y = 100
theme = "parkland"
coast = "coast"
relief = "gentle"
shore = ["lighthouse"]
good_times = true
"#;

fn deal(property: usize, seed: u32, difficulty: i32) -> Land {
    let mut rng = ExeRng::from_clock(5000 + seed * 977);
    let noise = Noise::new(&mut rng);
    let slot = Slot { property, acres: land::slot_acres(0, property, false) };
    land::generate(0, slot, difficulty, false, &mut rng, &noise)
}

fn marks(l: &Land, kinds: &[u8]) -> usize {
    l.objects.iter().filter(|o| o.kind as i32 == K_LANDMARK && kinds.contains(&(o.sub as u8))).count()
}

#[test]
fn a_world_has_its_own_bonus_scenery_and_land() {
    let mut t = Tables::builtin();
    assert_eq!(t.merge("properties", WORLDS), Vec::<String>::new());
    let (d, warnings) = Data::from_tables(&t);
    assert!(warnings.is_empty(), "{warnings:?}");
    data::install(d);
    let id = |n: &str| data::LANDMARK_IDS.iter().position(|i| *i == n).unwrap() as u8;
    let mut dry_streams = 0;
    for seed in 0..30 {
        let difficulty = seed as i32 % 4;
        let l = deal(29, seed, difficulty);
        // at least the first of its landmarks on the club's own land, never more than the original's number
        let n = marks(&l, &[id("barn"), id("sundial")]);
        assert!((1..=(8 - difficulty) as usize).contains(&n), "seed {seed}: {n} landmarks");
        let spots = (0..l.ty.len()).filter(|&i| l.ty[i] == T_ROUGH && l.flags[i] & flag::SPOT != 0).count();
        assert!((1..=16).contains(&spots), "seed {seed}: {spots} spots");
        // no water anywhere, as no part of the mix is water (the dry stream may lie past the owned land)
        assert!(!l.original.contains(&T_WATER), "seed {seed}");
        dry_streams += l.original.contains(&T_WASTE) as i32;

        let sea = deal(30, seed, difficulty);
        assert_eq!(marks(&sea, &[id("lighthouse")]), 2, "seed {seed}");
        assert!(
            sea.objects.iter().filter(|o| o.sub as i32 == id("lighthouse") as i32).all(|o| sea.tile(o.a as i32, o.b as i32) != T_OUT),
            "seed {seed}"
        );
    }
    // (a short stream can be lost under the patches, as in the original)
    assert!(dry_streams >= 25, "{dry_streams} of 30 lands have a dry stream");
    assert!(data::world_at(30).unwrap().good_times && !data::world_at(29).unwrap().good_times);
    // the scenic spots show the world's own scenery, here and only here
    let file = |property: usize, t: u8| {
        let d = sg_core::decor::scenic_spot(t, 0, property, 7, 9);
        sg_core::decor::sprite_file(d[0].sprite, 0).unwrap()
    };
    assert_eq!((file(29, 4), file(29, 12)), ("Scenic/World_Scenery", "Scenic/World_Scenery"));
    assert_eq!(file(29, 18), "Scenic/World_Plant");
    assert_ne!(file(30, 4), "Scenic/World_Scenery");
    // a mix may not use what the player builds
    let bad = WORLDS.replace("creek = \"waste-bunker\"", "creek = \"fairway\"");
    assert!(!Tables::builtin().merge("properties", &bad).is_empty());
}
