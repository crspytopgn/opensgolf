//! The Supporters page (the port's own, none of it in the original; docs/PLAYING.md "Supporting OpenSGolf"): a button on
//! the title menu opens a box that thanks by name the people who have supported OpenSGolf, in the order they first gave
//! (supporters.txt, built into the game: nothing is fetched), with a way to support it under them.
//!
//! Test hook: --screen supporters opens it over the title menu.
use crate::app::App;
use crate::popup_ui::PopupKind;
use crate::render::Rect;
use sg_core::lang::tr;

/// The title menu's button's hover value (after tour_ui::TITLE_HOVER).
pub const TITLE_HOVER: i32 = 18;
/// The width the page's words and names wrap at.
const WIDTH: f32 = 440.0;
/// Between two names on a line.
const BETWEEN: &str = "  \u{b7}  ";

/// The supporters' names, in the order they first gave.
pub fn names() -> impl Iterator<Item = &'static str> + Clone {
    include_str!("supporters.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(['#', '[']))
}

/// `names` set in lines no wider than `w`, never breaking inside a name.
fn rows<'a>(names: impl Iterator<Item = &'a str>, w: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        if let Some(last) = out.last_mut() {
            let longer = format!("{last}{BETWEEN}{n}");
            if width(&longer) <= w {
                *last = longer;
                continue;
            }
        }
        out.push(n.to_string());
    }
    out
}

/// As [`rows`] at `w`, narrowed while that takes no more lines, so that they come out about as long as each other (no name
/// left alone on the last one).
fn even_rows<'a>(names: impl Iterator<Item = &'a str> + Clone, w: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut best = rows(names.clone(), w, &width);
    let mut narrow = w - 10.0;
    while narrow > 0.0 {
        let r = rows(names.clone(), narrow, &width);
        if r.len() > best.len() || r.iter().any(|l| width(l) > narrow) {
            break;
        }
        best = r;
        narrow -= 10.0;
    }
    best
}

/// The page's lines (popup_ui's: a tab starts a note, a space an option, the others are centred).
pub fn lines() -> Vec<String> {
    let mut v = vec![tr("STR_SUPPORTERS_TITLE").to_string(), "\t".to_string()];
    let note = |t: &str| crate::extras::wrap(crate::popup_ui::NOTE_FONT, t, WIDTH).into_iter().map(|l| format!("\t{l}"));
    v.extend(note(tr("STR_SUPPORTERS_THANKS")));
    v.push("\t".to_string());
    v.extend(even_rows(names(), WIDTH, |l| crate::popup_ui::CHOICE_FONT.width(l)));
    v.push("\t".to_string());
    v.extend(note(tr("STR_SUPPORTERS_UNNAMED")));
    v.push("\t".to_string());
    v.extend([tr("STR_SUPPORT_YES"), tr("STR_SUPPORTERS_CLOSE")].map(str::to_string));
    v
}

/// The title menu's button: under Continue Saved Game, level with Options... on the other side.
pub fn title_button_rect() -> Rect {
    let w = (crate::ui::F_MANUAL15.width(tr("STR_SUPPORTERS_TITLE_BUTTON")) + 24.0).clamp(120.0, 210.0);
    Rect::new(8.0, 176.0, w, 22.0)
}

impl App {
    /// The title menu's button: the page over the title menu.
    pub fn open_supporters(&mut self) {
        self.hover = -1;
        self.open_popup(PopupKind::Supporters);
    }

    /// The page's answer: its first option opens the support page; anything else just closes it.
    pub fn supporters_answer(&mut self, k: Option<usize>) {
        if k == Some(0) {
            self.open_support_page();
        }
    }

    /// Draws the title menu's button, in the Options button's style.
    pub fn draw_supporters_button(&self, g: &mut crate::gfx::Gfx, s: &crate::ui::Screen) {
        self.draw_small_title_button(g, s, title_button_rect(), tr("STR_SUPPORTERS_TITLE_BUTTON"), self.hover == TITLE_HOVER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_holds_names_and_nothing_private() {
        let all: Vec<&str> = names().collect();
        assert!(!all.is_empty());
        for (i, n) in all.iter().enumerate() {
            assert!(!n.contains(['@', '$', '£', '€']), "a name only: {n}");
            assert!(!all[..i].contains(n), "{n} is listed twice");
        }
    }

    /// A release gives CHANGELOG.md's Unreleased section its version; the names it thanks get the same (docs/RELEASING.md),
    /// or the release after it would thank them again.
    #[test]
    fn a_release_says_which_names_it_thanks() {
        let waiting = include_str!("supporters.txt").lines().any(|l| l.trim() == "[next]");
        let unreleased = include_str!("../../../CHANGELOG.md").lines().any(|l| l.trim() == "## Unreleased");
        assert!(!waiting || unreleased, "change [next] in supporters.txt to this release's version");
    }

    #[test]
    fn names_wrap_whole_and_keep_their_order() {
        let r = rows(["ab", "cd ef", "gh"].into_iter(), 12.0, |l| l.chars().count() as f32);
        assert_eq!(r, [format!("ab{BETWEEN}cd ef"), "gh".to_string()]);
    }

    #[test]
    fn no_name_is_left_alone_on_the_last_line() {
        let w = |l: &str| l.chars().count() as f32;
        let n = ["abcd"; 5];
        assert_eq!(rows(n.into_iter(), 36.0, w).iter().map(|l| l.matches("abcd").count()).collect::<Vec<_>>(), [4, 1]);
        assert_eq!(even_rows(n.into_iter(), 36.0, w).iter().map(|l| l.matches("abcd").count()).collect::<Vec<_>>(), [3, 2]);
    }

    #[test]
    fn the_page_shows_every_name_and_fits_the_screen() {
        let l = lines();
        let words = l.join("\n");
        assert!(names().all(|n| words.contains(n)));
        assert_eq!(l.iter().filter(|s| s.starts_with(' ')).count(), 2);
        assert!((l.len() * 3 + 3) * 8 <= 592, "the page is too tall for the screen: give it pages");
    }
}
