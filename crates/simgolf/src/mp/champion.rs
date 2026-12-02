//! Last week's champion in the tournament fields: with Multiplayer on, the game asks the weekly challenge board once a
//! session who won last week (the board's first place, under the nickname the board shows, which the board already
//! filters), and that player is the famous partner of the player's pro on hole 1 in every tournament and championship
//! (sg-core tournament.rs `start_tournament`). Only the name changes: the partner is picked and plays as always. Nothing
//! changes while the board can't be reached or had nobody on it.

use super::{challenge, lobby, rival, settings};
use crate::app::App;
use std::cell::RefCell;

thread_local! {
    static ASKED: RefCell<bool> = const { RefCell::new(false) };
    static REQUEST: RefCell<Option<crate::net::Request>> = const { RefCell::new(None) };
    static WINNER: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Last week's winner, once the board has said (test hook: SG_CHAMPION=NICK stands in for the board's answer).
pub fn winner() -> Option<String> {
    WINNER
        .with(|w| w.borrow().clone())
        .or_else(|| std::env::var("SG_CHAMPION").ok().filter(|n| !n.trim().is_empty()).map(|n| n.trim().chars().take(24).collect()))
}

/// The board's first place in a board answer.
fn first_place(body: &[u8]) -> Option<String> {
    let lobby::Board::Rows { rows, .. } = lobby::read_board(body) else { return None };
    let nick = rows.iter().find(|r| r.place == 1)?.nick.trim().to_string();
    (!nick.is_empty()).then_some(nick)
}

impl App {
    /// Each frame: asks the board once a session (with Multiplayer on), and hands the winner to the club when the
    /// answer comes.
    pub fn champion_poll(&mut self) {
        if !ASKED.with(|a| *a.borrow()) && settings::get().on {
            ASKED.with(|a| *a.borrow_mut() = true);
            let week = challenge::previous_week(&challenge::week_id(miniquad::date::now() as i64));
            let url = format!("{}/board?c={week}", rival::board_url());
            REQUEST.with(|r| *r.borrow_mut() = Some(crate::net::get(&url, 64 * 1024)));
        }
        let Some(reply) = REQUEST.with(|r| {
            let mut r = r.borrow_mut();
            let reply = r.as_mut()?.poll()?;
            r.take();
            Some(reply)
        }) else {
            return;
        };
        if let Some(nick) = reply.ok().and_then(|b| first_place(&b)) {
            println!("weekly challenge: last week's winner is {nick}");
            WINNER.with(|w| *w.borrow_mut() = Some(nick));
            self.apply_champion();
        }
    }

    /// Hands last week's winner to the club (load_story, and when the board answers).
    pub fn apply_champion(&mut self) {
        self.club.champion = winner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_is_the_first_place() {
        let body = br#"{"ok":true,"rows":[{"place":1,"nick":"SandySam","score":9},{"place":2,"nick":"B","score":5}],"me":null}"#;
        assert_eq!(first_place(body).as_deref(), Some("SandySam"));
        assert_eq!(first_place(br#"{"ok":true,"rows":[],"me":null}"#), None);
    }
}
