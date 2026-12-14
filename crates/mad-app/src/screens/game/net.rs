//! Ours (network game, `crate::net`): whose input the game waits for.

use super::*;
use crate::net::Seats;

/// The human a question names as the one who answers.
fn asked(q: &Ask) -> Option<u8> {
    Some(match *q {
        Ask::Vote { elector, .. } => elector,
        Ask::BlackmailCanon { by, .. } | Ask::BlackmailVerdict { by, .. } => by,
        Ask::CanonVeto { canon, .. } => canon,
        Ask::Vows { suitor, .. } | Ask::WeddingFeast { suitor, .. } => suitor,
        Ask::TrialWitnesses { person } | Ask::TrialBribe { person } | Ask::AttendAuction { person } | Ask::AuctionRefused { person, .. } | Ask::ContestEntry { person, .. } | Ask::JuryBribe { person, .. } | Ask::LeaderLost { person } | Ask::ContinueAfterMission { person, .. } => person,
        Ask::JudgeVote { judge } => judge,
        Ask::OccupyCastle { attacker, .. } => attacker,
        Ask::ConfirmCastleSale { buyer } => buyer,
        Ask::AcceptDuel { insulted, .. } => insulted,
        _ => return None,
    })
}

impl Game {
    /// What another machine's player may not do, as his input is dropped for it: the host's session and machine
    /// belong to the host (save, load, quit, a new player, undo, the Spieloptionen and Extras windows and their
    /// settings). Checked where windows open (`open`), where actions run (`act_now`) and at the banner that enters
    /// the Spieloptionen room (`click_kontor`).
    pub(super) fn host_only(&self, a: &Action) -> bool {
        self.remote
            && match a {
                Action::Open(Menu::Quit | Menu::Save | Menu::Load | Menu::Options | Menu::Extras(..) | Menu::Music | Menu::Graphics)
                | Action::Room(Some(Room::Optionen))
                | Action::Quit
                | Action::Save(..)
                | Action::SaveName(..)
                | Action::Load(..)
                | Action::Undo
                | Action::NewPlayer
                | Action::Opt(..) => true,
                Action::Confirm(_, a) | Action::Sure(a) => self.host_only(a),
                _ => false,
            }
    }

    /// The human players in turn order and the one whose machine may act now. In the Kontor and its reports that is
    /// the player whose turn (or finished turn's window) is on screen. A question goes to the human it names; one
    /// that names nobody belongs to the player whose command asked it, except after the year's last turn end, where
    /// the year end's questions (auction, battles, court) may be anybody's: then everybody may answer (`None`).
    pub(super) fn net_seats(&self) -> Seats {
        let st = &self.st;
        let name = |h: usize| st.names[st.persons[h].name() as usize].iter().take_while(|&&b| b != 0).filter_map(|&b| crate::input::from_cp437(b)).collect();
        let human = |p: u8| ((p as usize) < st.persons.len() && st.persons[p as usize].used() && st.persons[p as usize].human()).then_some(p);
        let turn = match &self.pending {
            Some(q) => asked(&q.ask).and_then(human).or_else(|| {
                let year_end = q.cmd.is_none() || q.cmd == Some(Command::EndTurn) && st.next_human(st.current as usize) >= NOBODY;
                self.me().filter(|_| !year_end).map(|p| p as u8)
            }),
            None => self.banner_person().map(|p| p as u8).and_then(human).or(self.me().map(|p| p as u8)),
        };
        Seats { humans: st.humans().map(|h| (h as u8, name(h))).collect(), turn }
    }
}
