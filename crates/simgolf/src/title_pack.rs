//! An expansion's own title screen: `title/` at the top of a pack (docs/MODDING.md, "A title screen of your own"). The
//! pictures are 800 x 600 with soft edges and keep the original's places for the five labels and the way out, so the menu
//! works as ever. The game's logo is drawn from the player's own files, so a pack never has to hold it.
use crate::gfx::Gfx;
use crate::render::MENU_BTN;
use crate::ui::{Image, Screen as Ui};

/// How far the original logo goes up, to leave room for the expansion's name under it.
const LOGO_UP: f32 = 9.0;

pub struct TitlePack {
    /// The whole screen, the buttons unlit.
    base: Image,
    /// Every button lit, the rest clear.
    lit: Image,
    /// The expansion's name, drawn over the logo.
    name: Image,
    /// The logo for the free graphics, which have no original one.
    logo: Image,
}

impl TitlePack {
    /// The title of the last loaded pack that has one; the base picture is the only one it must have. An HD pack may have
    /// any of them at twice the size.
    pub fn load(g: &mut Gfx) -> Option<TitlePack> {
        let mut pic = |f: &str| {
            let d = sg_core::vfs::pack_picture(&format!("title/{f}"))?;
            sg_core::png::decode_image(&d).map(|i| Image::sized(g, &i, 800.0))
        };
        Some(TitlePack {
            base: pic("base")?,
            lit: pic("lit").unwrap_or_default(),
            name: pic("name").unwrap_or_default(),
            logo: pic("logo").unwrap_or_default(),
        })
    }

    /// `original`: the logo out of the player's own title art (none on the free graphics).
    pub fn draw(&self, g: &mut Gfx, s: &Ui, original: Option<&Image>, hover: i32) {
        s.image(g, &self.base, 0.0, 0.0);
        match original {
            Some(logo) => s.image(g, logo, 0.0, -LOGO_UP),
            None => s.image(g, &self.logo, 0.0, 0.0),
        }
        s.image(g, &self.name, 0.0, 0.0);
        if let Some((x, y, w, h)) = usize::try_from(hover).ok().and_then(lit_part) {
            s.image_part(g, &self.lit, x, y, x, y, w, h);
        }
    }
}

/// The part of the lit picture that is button `b`'s: its hit box and a little round it, for the round button on its edge.
fn lit_part(b: usize) -> Option<(f32, f32, f32, f32)> {
    let r = MENU_BTN.get(b)?;
    let (x, y) = ((r.x - 8.0).max(0.0), (r.y - 18.0).max(0.0));
    Some((x, y, (r.x + r.w + 8.0).min(800.0) - x, (r.y + r.h).min(600.0) - y))
}
