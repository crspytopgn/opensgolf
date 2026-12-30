//! A property a pack adds, on every course size: the ponds and wetlands it asks for grow with the map and lie all over it.
//! (A test program of its own: it installs game data for the whole process.)

use sg_core::data::{self, Data, Tables};
use sg_core::land::{self, ExeRng, Noise, Slot, T_OUT, T_WATER, T_WETLANDS};
use sg_core::mapsize;

const WORLD: &str = r#"
[[property]]
id = "bog"
index = 31
name = "Bog"
course = "Bog"
bonus = "Bog"
map_x = 100
map_y = 100
theme = "parkland"
coast = "inland"
relief = "gentle"
ponds = 3
wetlands = 6
"#;

#[test]
fn a_worlds_ponds_and_wetlands_grow_with_the_map() {
    let mut t = Tables::builtin();
    assert_eq!(t.merge("properties", WORLD), Vec::<String>::new());
    let (d, warnings) = Data::from_tables(&t);
    assert!(warnings.is_empty(), "{warnings:?}");
    data::install(d);
    // the wetlands' share of the owned land, and the share of all water and wetlands in the half nearer b = 0
    let measure = |n: i32| {
        let _size = mapsize::scoped(n);
        let (mut owned, mut wet, mut near, mut all) = (0, 0, 0, 0);
        for seed in 0..40 {
            let mut rng = ExeRng::from_clock(5000 + seed * 977);
            let noise = Noise::new(&mut rng);
            let slot = Slot { property: 31, acres: land::slot_acres(7, 31, false) };
            let l = land::generate(7, slot, seed as i32 % 4, false, &mut rng, &noise);
            for a in 0..n {
                for b in 0..n {
                    let ty = l.tile(a, b);
                    owned += (ty != T_OUT) as i32;
                    wet += (ty == T_WETLANDS) as i32;
                    if ty == T_WATER || ty == T_WETLANDS {
                        all += 1;
                        near += (b < n / 2) as i32;
                    }
                }
            }
        }
        (wet as f64 / owned as f64, near as f64 / all as f64)
    };
    let (original, _) = measure(mapsize::ORIGINAL);
    for &(n, _) in &mapsize::SIZES[1..] {
        let (share, near) = measure(n);
        assert!(share > original * 0.6, "size {n}: wetlands {share:.4} of the land, {original:.4} on the original's map");
        assert!((0.35..0.65).contains(&near), "size {n}: {near:.2} of the water lies on one side");
    }
}
