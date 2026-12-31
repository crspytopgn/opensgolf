//! Pictures of a .zip pack kept as a recipe: the same picture as another one in other colours (a flower bed in yellow
//! beside the red one). The script that packs the expansion writes them, since five colours of every bed were a quarter of the
//! worlds' download; the pack's folder has the real pictures.
//!
//! The entry `Bed~YellowPal.webp` then starts with [`RECIPE`]: which files beside it the picture is made from, and how.
//! Reading it ([`open`]) gives those files and the recipe in one piece ([`MADE`]), which [`decode`] turns into the
//! picture. So it stays as small in memory as the files are until it is drawn.
//!
//! Two ways to make it, both leaving the first picture's transparency as it is:
//! * a table (kind 1): each colour of the first picture that changes, and what it becomes; then single pixels by number.
//! * a mix (kind 2) of two pictures, for lossy ones, which have no colours in common: with `d` the difference of the two at a
//!   pixel, the change is a sum of `d`, and `d` times each colour of both, each with its own weight. Where the two are the
//!   same (the leaves, the soil) nothing changes.
use crate::assets::Rgba;
use std::collections::HashMap;

pub const RECIPE: &[u8; 4] = b"SGRC";
const MADE: &[u8; 4] = b"SGRM";
const TABLE: u8 = 1;
const MIX: u8 = 2;
/// The weights of a mix: 3 channels of 3 differences by (1, 3 colours of one, 3 of the other).
const WEIGHTS: usize = 3 * 3 * 7;

/// Reads `d` from its start.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn u32(&mut self) -> Option<usize> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
}

/// The file `rel` of a pack, whose contents are `d`: `d` itself, but for a recipe, which gets the files it names (by their
/// names in the folder of `rel`, through `read`). None when one of them is missing or is a recipe too.
pub fn open(rel: &str, d: Vec<u8>, read: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    if !d.starts_with(RECIPE) {
        return Some(d);
    }
    let folder = rel.rsplit_once('/').map_or(String::new(), |(f, _)| format!("{f}/"));
    let mut c = Cursor(&d[4..]);
    let (kind, n) = (c.byte()?, c.byte()?);
    let mut out = MADE.to_vec();
    out.extend([kind, n]);
    for _ in 0..n {
        let len = c.byte()? as usize;
        let name = std::str::from_utf8(c.take(len)?).ok()?;
        let file = read(&format!("{folder}{name}")).filter(|f| !f.starts_with(RECIPE))?;
        out.extend((file.len() as u32).to_le_bytes());
        out.extend(file);
    }
    out.extend(c.0);
    Some(out)
}

/// Whether `d` is a picture [`open`] put together.
pub fn is_made(d: &[u8]) -> bool {
    d.starts_with(MADE)
}

/// The way it is made, the pictures it is made from, and the rest of the recipe.
fn parts(d: &[u8]) -> Option<(u8, Vec<&[u8]>, Cursor<'_>)> {
    let mut c = Cursor(d.strip_prefix(MADE)?);
    let (kind, n) = (c.byte()?, c.byte()?);
    let files = (0..n).map(|_| c.u32().and_then(|n| c.take(n))).collect::<Option<Vec<_>>>()?;
    Some((kind, files, c))
}

/// The first of the pictures it is made from, which has its size.
pub fn first(d: &[u8]) -> Option<&[u8]> {
    parts(d)?.1.first().copied().filter(|f| !is_made(f))
}

pub fn decode(d: &[u8]) -> Option<Rgba> {
    let (kind, files, mut c) = parts(d)?;
    if files.iter().any(|f| is_made(f)) {
        return None;
    }
    let mut img = crate::png::decode_image(files.first()?)?;
    match kind {
        TABLE => {
            let n = c.u32()?;
            let table: HashMap<[u8; 3], [u8; 3]> =
                c.take(n.checked_mul(6)?)?.chunks_exact(6).map(|p| ([p[0], p[1], p[2]], [p[3], p[4], p[5]])).collect();
            for p in img.px.chunks_exact_mut(4).filter(|p| p[3] != 0) {
                if let Some(to) = table.get(&[p[0], p[1], p[2]]) {
                    p[..3].copy_from_slice(to);
                }
            }
            let n = c.u32()?;
            for p in c.take(n.checked_mul(7)?)?.chunks_exact(7) {
                let at = u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as usize * 4;
                img.px.get_mut(at..at + 3)?.copy_from_slice(&p[4..]);
            }
        }
        MIX => {
            let other = crate::png::decode_image(files.get(1)?)?;
            if (other.w, other.h) != (img.w, img.h) {
                return None;
            }
            let w: Vec<f32> = c.take(WEIGHTS * 4)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            for (p, q) in img.px.chunks_exact_mut(4).zip(other.px.chunks_exact(4)) {
                if p[3] == 0 || p[..3] == q[..3] {
                    continue;
                }
                let f = |c: u8| c as f32 / 255.0;
                let v = [1.0, f(p[0]), f(p[1]), f(p[2]), f(q[0]), f(q[1]), f(q[2])];
                let diff = [0, 1, 2].map(|i| f(q[i]) - f(p[i]));
                let mut add = [0.0f32; 3];
                for (ch, a) in add.iter_mut().enumerate() {
                    for (i, d) in diff.iter().enumerate() {
                        let row = &w[(ch * 3 + i) * 7..][..7];
                        *a += d * row.iter().zip(&v).map(|(w, v)| w * v).sum::<f32>();
                    }
                }
                for (c, a) in p.iter_mut().zip(add) {
                    *c = (*c as f32 + a).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        _ => return None,
    }
    Some(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(kind: u8, names: &[&str], body: &[u8]) -> Vec<u8> {
        let mut d = RECIPE.to_vec();
        d.extend([kind, names.len() as u8]);
        for n in names {
            d.push(n.len() as u8);
            d.extend(n.as_bytes());
        }
        d.extend(body);
        d
    }

    fn picture(px: &[[u8; 4]]) -> Vec<u8> {
        crate::png::encode_png(&Rgba { w: px.len() as u32, h: 1, px: px.concat() }).unwrap()
    }

    #[test]
    fn a_table_changes_its_colours_alone() {
        let red = picture(&[[200, 0, 0, 255], [0, 90, 0, 128], [200, 0, 0, 0], [0, 90, 0, 255]]);
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend([200, 0, 0, 220, 200, 10]);
        body.extend(1u32.to_le_bytes());
        body.extend(3u32.to_le_bytes());
        body.extend([1, 2, 3]);
        let read = |n: &str| (n == "gfx/Bed.webp").then(|| red.clone());
        let d = open("gfx/Bed~Yellow.webp", recipe(TABLE, &["Bed.webp"], &body), read).unwrap();
        assert!(is_made(&d));
        assert_eq!(crate::hires::picture_size(&d), Some((4, 1)));
        let img = crate::png::decode_image(&d).unwrap();
        assert_eq!(img.px, [[220, 200, 10, 255], [0, 90, 0, 128], [200, 0, 0, 0], [1, 2, 3, 255]].concat());
        assert_eq!(crate::assets::decode_pcx(&d).unwrap().px, img.px);
    }

    #[test]
    fn a_mix_leaves_alone_what_both_have() {
        let (red, white) = (picture(&[[200, 0, 0, 255], [0, 90, 0, 128]]), picture(&[[200, 200, 200, 255], [0, 90, 0, 128]]));
        // half of the green's change, to the green alone
        let mut w = [0.0f32; WEIGHTS];
        w[(3 + 1) * 7] = 127.5;
        let body: Vec<u8> = w.iter().flat_map(|w| w.to_le_bytes()).collect();
        let read = |n: &str| match n {
            "Bed.webp" => Some(red.clone()),
            "Bed~White.webp" => Some(white.clone()),
            _ => None,
        };
        let d = open("Bed~Orange.webp", recipe(MIX, &["Bed.webp", "Bed~White.webp"], &body), read).unwrap();
        assert_eq!(decode(&d).unwrap().px, [[200, 100, 0, 255], [0, 90, 0, 128]].concat());
    }

    #[test]
    fn a_bad_recipe_is_no_picture() {
        assert_eq!(open("a", b"plain".to_vec(), |_| None).unwrap(), b"plain");
        assert!(open("a", recipe(TABLE, &["gone"], &[]), |_| None).is_none());
        let own = recipe(TABLE, &["a"], &[]);
        assert!(open("a", own.clone(), |_| Some(own.clone())).is_none(), "made from itself");
        let bed = picture(&[[1, 2, 3, 255]]);
        for body in [&[][..], &[255; 4], &[0, 0, 0, 0, 1, 0, 0, 0, 9, 0, 0, 0, 1, 2, 3]] {
            let d = open("a", recipe(TABLE, &["b"], body), |_| Some(bed.clone())).unwrap();
            assert!(decode(&d).is_none(), "{body:?}");
        }
        assert!(decode(&open("a", recipe(MIX, &["b"], &[0; WEIGHTS * 4]), |_| Some(bed.clone())).unwrap()).is_none());
        assert!(decode(&open("a", recipe(9, &["b"], &[]), |_| Some(bed.clone())).unwrap()).is_none());
        assert!(decode(MADE).is_none());
    }
}
