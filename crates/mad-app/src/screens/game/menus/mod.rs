//! Popup menus over the Kontor and its §10 rooms (`rooms.rs`). Spielstand and Direktoren follow
//! `formats.md` §10.4 / §10.2; the rest have no RE layout and are our own framed windows with the
//! EXE's strings where located.

use super::{Action, Field, Form, Game, Menu, Opt, OrderField, Plot, dotted, t};
use crate::{assets::Assets, screens::menu::slot_label};
use mad_sim::{
    Command,
    heap::ANY,
    state::{CITIES, G, GOODS, KIND_CASTLE, rd16},
};

mod castle;
mod church;
mod city;
mod offices;
mod options;
mod ours;
mod questions;
mod residence;

mod addr {
    pub const ALLOWED: u32 = 0xA5B6F;
    pub const FORBIDDEN: u32 = 0xA5B78;
    pub const GODLY: u32 = 0xA5B82;
    pub const BLASPHEMOUS: u32 = 0xA5B90;
    /// Strictness words "Sehr liberal" .. "Sehr repressiv" (NUL separated, in this order).
    pub const SAVE_TITLE: u32 = 0xBDC20;
    pub const LOAD_TITLE: u32 = 0xBDC00;
    pub const QUIT: u32 = 0xBDC98;
    pub const NO_OFFICES: u32 = 0xBCFF4;
    pub const CANDLES: u32 = 0xC0130;
    pub const PRAY: u32 = 0xC0184;
    pub const ALMS: u32 = 0xC01A8;
    pub const CONFESSIONLESS: u32 = 0xAB5E4;
    pub const IS_NOW: u32 = 0xC03A4;
    pub const NO_DIRECTORS: u32 = 0xBFF40;
    pub const DIRECTORS_TITLE: u32 = 0xBFF70;
    pub const DIRECTORS_FOOT: u32 = 0xBFFA8;
    pub const JA: u32 = 0xC0268;
    pub const NEIN: u32 = 0xC0260;
}

/// Storage offers per city (`0x85D01`, three u16 per city, value > 10000 = stone; rules-09 §5.8).
const OFFERS: usize = 0x85D01;
/// Privilege names by code (rules-04b §4.1; only codes 1 and 13 are the EXE's exact words, the
/// rest follow the documented table). Empty = dead entry.
const BACK: &str = "Zurück";

const KUPPLERIN_OFFER_RECT: [i32; 3] = [120, 380, 400];

/// Width of a number item with `n` digits (formats §8.6): `((n−1)·adv('.'))/3 + n·adv('0')`, our advances
/// including the 1 px spacing.
pub(super) fn num_slot(assets: &Assets, n: u8) -> u8 {
    let a = |c: u8| assets.font.advance[c as usize] as u32;
    (((n as u32 - 1) * a(b'.')) / 3 + n as u32 * a(b'0')) as u8
}

/// Courtship gift words per gift (rules-56 §1): 0xB57C4 (ids 1371..1377), 0xB57E0 (1378..1384),
/// 0xB57FC (1385..1390).
pub(crate) const GIFT_NAMES: [&[u32]; 3] = [
    &[0x9648A, 0x9649B, 0x964BC, 0x964CD, 0x964E5, 0x964F8, 0x96505],
    &[0x96525, 0x96536, 0x96542, 0x96551, 0x9657E, 0x965A4, 0x965B4],
    &[0x965C3, 0x965D7, 0x965EC, 0x9660E, 0x9661E, 0x96632],
];

/// Office tree geometry (rules-31): entries per level, first index within the level, first global index.
pub(super) fn tree_slots(loc: u8, church: bool) -> (usize, usize, usize) {
    match (loc, church) {
        (0..=9, false) => (7, 0, 0),
        (0..=9, true) => (3, 7, 7),
        (10..=12, false) => (8, 0, 10),
        (10..=12, true) => (5, 8, 18),
        (_, false) => (8, 0, 23),
        (_, true) => (3, 8, 31),
    }
}
/// Column (x 100) and row (x 36 + 48) of each global office in the 600x400 tree window.
pub(super) const COL: [i32; 34] = [0, 2, 4, 0, 2, 4, 2, 1, 3, 2, 0, 2, 4, 0, 2, 4, 2, 2, 0, 2, 3, 1, 2, 0, 2, 4, 0, 2, 4, 2, 2, 1, 3, 2];
pub(super) const ROW: [i32; 34] = [5, 5, 5, 3, 3, 3, 1, 4, 4, 2, 6, 6, 6, 4, 4, 4, 2, 0, 5, 5, 3, 3, 1, 6, 6, 6, 4, 4, 4, 2, 0, 4, 4, 2];
/// Screen rectangle of the tree entry of (loc, idx): the 200 px column, three text rows (rules-31 §5.2).
pub(super) fn tree_entry_rect(loc: u8, idx: u8) -> [i32; 4] {
    let k = mad_sim::career::global_of(loc as usize, idx as usize);
    [20 + COL[k] * 100, 40 + ROW[k] * 36 + 48, 200, 3 * crate::text::LINE_H]
}

impl Game {
    /// Rebuild an open window in place: the new one takes the old one's place in the queue, in front of the
    /// windows waiting behind it (playtest: typing a baby's name sent the cradle behind the year-end windows).
    pub(super) fn reopen(&mut self, assets: &Assets, m: Menu) {
        let at = self.popups.iter().position(|p| matches!(p, super::Popup::Choice { menu: Some(x), .. } if *x == m)).unwrap_or(0);
        self.popups.retain(|p| !matches!(p, super::Popup::Choice { menu: Some(x), .. } if *x == m));
        let behind: Vec<super::Popup> = self.popups.drain(at.min(self.popups.len())..).collect();
        self.open(assets, m);
        self.popups.extend(behind);
    }

    pub(super) fn open(&mut self, assets: &Assets, m: Menu) {
        let Some(h) = self.me() else { return };
        if self.host_only(&Action::Open(m)) {
            return;
        }
        let form = match m {
            Menu::Expand(..) | Menu::Improve(..) | Menu::Recruit(..) | Menu::Manoeuvre(..) | Menu::Toll(..) | Menu::CastleInfo(..) | Menu::CastleSell(..) | Menu::Orders(..) => {
                self.open_castle(assets, m, h);
                None
            }
            Menu::Storage(..) | Menu::Transport(..) | Menu::Directors | Menu::Residence(..) | Menu::ResBuy(..) | Menu::ResBuild(..) | Menu::ResAuction(..) | Menu::ResExtend(..) | Menu::Director(..) => {
                self.open_residence(assets, m, h);
                None
            }
            Menu::Kupplerin | Menu::Naming(..) | Menu::Candles | Menu::Alms | Menu::Pray | Menu::Indulgence | Menu::Testament | Menu::Feast(..) | Menu::Convert | Menu::Leave | Menu::JoinChurch => self.open_church(assets, m, h),
            Menu::Quit | Menu::Save | Menu::Load | Menu::Options | Menu::Extras(..) | Menu::Music | Menu::Graphics => self.open_options(assets, m),
            Menu::Ledger(..) | Menu::ProdHelp(..) | Menu::Log(..) | Menu::Prices | Menu::Keys | Menu::Stats(..) => {
                self.open_ours(assets, m, h);
                None
            }
            Menu::City(..) | Menu::PrivCity(..) | Menu::PrivArmy(..) | Menu::Insurance | Menu::PrivAsk(..) | Menu::Project | Menu::Privileges => {
                self.open_city(assets, m, h);
                None
            }
            Menu::Spielstand | Menu::Apply | Menu::Applicants(..) | Menu::Laws(..) | Menu::LawEdit(..) | Menu::Targets(..) | Menu::Tree(..) | Menu::Listener(..) | Menu::BribeAmount(..) => self.open_offices(assets, m, h),
            Menu::Question => self.open_question(assets, m),
        };
        if let Some((f, x, w)) = form {
            self.popups.push_back(f.popup(assets, x, w, Some(m)));
        }
    }

    /// Own castle/camp at location `14 + t` (rules-07 §3a).
    /// rules-34 §1 preconditions of a residence action (flags 1 auction lot, 2 construction, 4 a residence).
    fn residence_check(&self, assets: &Assets, b: usize, flags: u8) -> Option<Action> {
        let pr = &self.st.props[b];
        let (o, c, word) = (pr.owner(), pr.loc(), pr.residence());
        if flags & 1 != 0 && !self.st.heap.all(14, o, b as u8).is_empty() {
            return Some(Action::Boxed(super::subst(&assets.text(0xBE804), b"%1W", &t(&self.wform(assets, 1, word))), [160, 140, 320, 200]));
        }
        if flags & 2 != 0 && let Some(&i) = self.st.heap.all(13, o, b as u8).first() {
            let s = super::subst(&assets.text(0xBE864), b"%o", &t(self.loc(c)));
            let year = self.st.year as u32 + self.st.heap.recs[i][3] as u32;
            return Some(Action::Boxed(super::subst(&s, b"%l", &t(&year.to_string())), [160, 160, 320, 160]));
        }
        if flags & 4 != 0 && !pr.has_residence() {
            return Some(Action::Boxed(super::subst(&assets.text(0xBE8B8), b"%o", &t(self.loc(c))), [160, 200, 320, 120]));
        }
        None
    }

    fn owns_at(&self, h: usize, t: u8) -> bool {
        (0..mad_sim::state::PROPS).any(|q| {
            let p = &self.st.props[q];
            p.loc() == 14 + t && matches!(p.kind(), mad_sim::state::KIND_CASTLE | mad_sim::state::KIND_CAMP) && p.owner() as usize == h
        })
    }

    /// New order after a click on the type word or the target word, or a troop count step.
    pub(super) fn edit_troop_order(&mut self, assets: &Assets, p: usize, k: u8, f: OrderField, d: i32) {
        let Some(h) = self.me() else { return };
        let base = if self.st.props[p].kind() == mad_sim::state::KIND_CASTLE { 0x10 } else { 0x20 };
        let mut o = self.st.props[p].order(k as usize);
        let first = |s: &Self, ty: u8| match ty {
            1 => (0..7).find(|&t| !s.owns_at(h, t)).unwrap_or(0),
            2 => (0..7).find(|&t| s.owns_at(h, t) && 14 + t != s.st.props[p].loc()).unwrap_or(0),
            _ => 0,
        };
        match f {
            OrderField::TroopKind => {
                let ty = (o[0].saturating_sub(base) + 1) % 4;
                o = [base + ty, 0, first(self, ty), 0, 0, 0, 0, 0];
            }
            OrderField::TroopTarget => {
                let ty = o[0].saturating_sub(base);
                let n = if ty == 3 { 3 } else { 7 };
                let ok = |s: &Self, t: u8| match ty {
                    1 => !s.owns_at(h, t),
                    2 => s.owns_at(h, t) && 14 + t != s.st.props[p].loc(),
                    _ => true,
                };
                if let Some(t) = (1..=n).map(|i| (o[2] + i) % n).find(|&t| ok(self, t)) {
                    o[2] = t;
                }
            }
            OrderField::Troop(j) => o[3 + j as usize] = (o[3 + j as usize] as i32 + d).clamp(0, 255) as u8,
            _ => return,
        }
        self.sim(assets, Command::SetOrder { branch: p as u8, slot: k, order: o });
    }

    /// The courtship gift menu text (EXE 0x963C3; gift k names from GIFT_NAMES[k], rules-56 §1).
    pub(super) fn gift_text(&self, assets: &Assets, target: u8, prices: [i32; 3], names: [u8; 3]) -> Vec<u8> {
        let gifts: Vec<Vec<u8>> = (0..3).map(|k| assets.text(GIFT_NAMES[k][names[k] as usize % GIFT_NAMES[k].len()])).collect();
        let src = super::subst(&assets.text(0x963C3), b"%3N5", &t(&self.pref(target, 3, 5)));
        let src = super::subst_seq(&src, b"%s", &gifts);
        super::subst_seq(&src, b"%d", &prices.map(|p| p.to_string().into_bytes()))
    }

    /// Codes and names of the privileges the current player holds (rules-04b §4.1).
    /// The person whose privileges the menu shows.
    pub(super) fn priv_holder_of(&self) -> usize {
        if self.priv_holder == 0xFF { self.me().unwrap_or(0) } else { self.priv_holder as usize }
    }

    /// Cities the privilege dialog `code` may pick: all (9), unbesieged (28), besieged by someone else (29).
    pub(super) fn priv_cities(&self, code: u8) -> Vec<u8> {
        let me = self.me().unwrap_or(0);
        let sieges = self.st.heap.all(25, mad_sim::heap::ANY, mad_sim::heap::ANY);
        let besieged = |c: u8, others: bool| sieges.iter().any(|&i| self.st.heap.recs[i][4] == c && (!others || self.st.heap.recs[i][1] as usize != me));
        (0..10).filter(|&c| match code { 28 => !besieged(c, false), 29 => besieged(c, true), _ => true }).collect()
    }

    /// What a privilege entry's bullet does (rules-38 §2): an information box, a dialog, or the action.
    pub(super) fn priv_action(&self, assets: &Assets, holder: usize, c: u8) -> Action {
        let Some(h) = self.me() else { return Action::Nothing };
        let tid = |n: u32| assets.text_id(n);
        let name_id = u32::from_le_bytes(assets.exe_bytes(0x86778 + 4 * c as u32, 4).try_into().unwrap());
        let loc = self.st.persons[holder].loc();
        let rank = t(&self.rank(h));
        let place = t(self.loc(loc));
        let castle = tid(2003 + loc as u32);
        let g = |a: usize| self.st.globals.b(a);
        // the player's rank, then the place (`%v` swallows it)
        let info = |n: u32, rect: [i32; 4]| {
            let s = super::subst(&tid(n), b"%1N4", &rank);
            let s = super::subst(&super::subst(&s, b"%v", b""), b"%s", &place);
            Action::Boxed(s, rect)
        };
        match c {
            1 => Action::Medicus,
            // rules-12 §5: one already → box 2404 with (" " / "n ", Mätresse / Geliebten), nothing else
            4 if self.st.heap.has(29, h as u8) => {
                let g = (self.st.persons[h].gender() & 1) as u32;
                Action::Boxed(super::subst_seq(&tid(2404), b"%s", &[t([" ", "n "][g as usize]), tid(2402 + g)]), [160, 140, 320, 200])
            }
            4 => Action::Sim(Command::TakeMistress, None),
            6 => Action::Open(Menu::Testament),
            8 => Action::Open(Menu::Feast([1, 2, 0, 1])),
            12 => Action::Open(Menu::Targets(Plot::Trial)),
            26 => Action::Open(Menu::Targets(Plot::Insult)),
            10 => Action::Boxed(super::subst(&super::subst(&tid(3179), b"%1N4", &rank), b"%d", &t(&dotted(self.st.office_income(h)))), [160, 160, 320, 160]),
            11 => Action::Boxed(super::subst(&tid(3181), b"%1N4", &rank), [160, 160, 320, 160]),
            13 => Action::Boxed(tid(2716 + self.st.persons[h].certificate().min(2) as u32), [140, 140, 360, 200]),
            14..=17 => info(name_id + 2, [140, 140, 360, 200]),
            22 => Action::Boxed(super::subst(&super::subst(&super::subst(&tid(3114), b"%1N4", &rank), b"%s", &place), b"%w", &t(&g(0x85A22).to_string())), [140, 120, 360, 240]),
            31 => info(3120, [160, 140, 320, 200]),
            32 => Action::Boxed(super::subst(&super::subst(&tid(3123), b"%1N4", &rank), b"%s", &castle), [160, 140, 320, 200]),
            41 => Action::Boxed(super::subst(&super::subst(&tid(name_id + 1), b"%1N4", &rank), b"%s", &castle), [160, 160, 320, 160]),
            51 => Action::Boxed(super::subst(&super::subst(&super::subst(&tid(3129), b"%1N4", &rank), b"%s", &place), b"%w", &t(&g(0x85A41).to_string())), [140, 120, 360, 240]),
            61 => info(2740, [160, 140, 320, 200]),
            64 => info(2980, [160, 140, 320, 200]),
            71 => info(2874, [160, 160, 320, 160]),
            18..=21 | 23 | 24 | 30 | 33..=39 | 42..=47 | 49 | 50 | 52 | 57 | 60 | 62 | 63 | 65..=68 | 70 | 72 | 73 | 75..=78 | 83 => info(name_id + 1, [140, 120, 360, 240]),
            9 => Action::Open(Menu::PrivCity(9)),
            25 => Action::Open(Menu::Insurance),
            27 => Action::Priv(27, 0, 0),
            28 | 29 => {
                // rules-38 §2.6, 2.7: refusals before the city pick
                let sieges = self.st.heap.all(25, mad_sim::heap::ANY, mad_sim::heap::ANY);
                let own = sieges.iter().filter(|&&i| self.st.heap.recs[i][1] as usize == h).count();
                let others = sieges.iter().any(|&i| self.st.heap.recs[i][1] as usize != h);
                match c {
                    28 if sieges.len() >= 10 => Action::Boxed(tid(2156), [160, 140, 320, 200]),
                    28 if own >= 3 => Action::Boxed(tid(2144), [140, 180, 360, 120]),
                    29 if !others => Action::Boxed(tid(2483), [160, 160, 320, 160]),
                    _ => Action::Open(Menu::PrivCity(c)),
                }
            }
            40 | 69 => Action::Open(Menu::PrivAsk(c)),
            48 | 74 | 79 | 53 | 54 | 84 | 55 | 86 | 80 | 81 | 85 => Action::PrivView(c),
            56 | 59 | 82 => Action::Open(Menu::LawEdit([56, 59, 82].iter().position(|&x| x == c).unwrap_or(0) as u8)),
            58 => Action::Open(Menu::Project),
            _ => Action::Nothing,
        }
    }

    fn targets(&self, h: usize) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .st
            .props_of(h, mad_sim::state::KIND_BRANCH)
            .flat_map(|b| {
                let c = self.st.props[b].loc() as usize;
                (0..10).filter_map(move |i| self.st.holder(c, i))
            })
            .collect();
        v.extend(self.st.humans().filter(|&p| p != h));
        v.dedup();
        v.retain(|&p| p != h);
        v
    }

    pub(super) fn step(&mut self, assets: &Assets, f: Field, d: i32) {
        if self.me().is_none() { return }
        match f {
            Field::Bribe => self.bribe = (self.bribe as i32 + d).clamp(0, 9_999_999) as u32,
            Field::PrivCity(code) => {
                let cs = self.priv_cities(code);
                if let Some(k) = cs.iter().position(|&c| c == self.priv_city).or(Some(0)) {
                    self.priv_city = cs.get((k as i32 + d.signum()).rem_euclid(cs.len().max(1) as i32) as usize).copied().unwrap_or(0);
                }
            }
            Field::PrivN(lo, hi) => self.priv_n = (self.priv_n as i64 + d as i64).clamp(lo as i64, hi as i64) as u32,
            Field::Law(book, i) => self.sim(assets, Command::EditLaw { book, i, delta: d }),
            Field::Priv(code) => {
                let me = self.me().unwrap_or(0);
                let holder = if self.priv_holder == 0xFF { me } else { self.priv_holder as usize };
                self.sim(assets, Command::Privilege { holder: holder as u8, code, a: d, b: 0 });
            }
            Field::Budget(b) => {
                let pr = &self.st.props[b];
                let budget = (pr.budget() as i64 + d as i64).clamp(0, 999_999) as u32;
                self.sim(assets, Command::SetBudget { branch: b as u8, budget });
            }
            Field::Amount => self.amount = (self.amount as i32 + d).clamp(0, 999_999) as u32,
            Field::Choice(n, skip3) => {
                let n = n as i32;
                let mut v = (self.amount as i32 + n + d.signum()) % n;
                if skip3 && v == 3 {
                    v = (v + n + d.signum()) % n;
                }
                self.amount = v as u32;
            }
            Field::Mask => self.amount ^= d.unsigned_abs() & 31,
            Field::Toll(p) => {
                let rate = self.st.castles[self.st.props[p].loc() as usize - 14].toll_rate as i32;
                self.sim(assets, Command::TollRate { prop: p as u8, rate: (rate + d).clamp(0, 14) as u8 });
            }
            Field::Order(b, k, of) => self.edit_order(assets, b, k, of, d),
            Field::Amt(k, max) => self.amts[k as usize] = (self.amts[k as usize] as i32 + d).clamp(0, max as i32) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Popup, tests::{ctx_for, test_assets}};
    use super::*;

    /// Every menu opens on a fresh game, and the pay digits step through the sim.
    #[test]
    fn real_menus_open_and_pay() {
        let Some(assets) = test_assets() else { return };
        let mut g = Game::start(&assets, mad_sim::State::new_game(5, 3, &[mad_sim::world::HumanSetup::test(3)]).unwrap());
        g.popups.clear();
        let h = g.me().unwrap();
        let b = g.st.branch_at(h, 3).unwrap();
        for m in [
            Menu::Spielstand, Menu::Save, Menu::Load, Menu::Quit, Menu::City(0), Menu::Storage(b), Menu::Transport(b, 0),
            Menu::Applicants(3, 6), Menu::Tree(Plot::Trial, 3, false), Menu::Listener(0), Menu::BribeAmount(0),
            Menu::Candles, Menu::Alms, Menu::Pray, Menu::JoinChurch, Menu::Convert, Menu::Leave, Menu::Indulgence, Menu::Feast([1, 2, 0, 1]), Menu::Testament, Menu::Laws(0), Menu::Laws(1), Menu::Laws(2), Menu::Directors, Menu::Residence(b), Menu::ResBuy(b), Menu::ResBuild(b),
        ] {
            g.open(&assets, m);
            assert!(matches!(g.popups.back(), Some(Popup::Choice { menu: Some(x), .. }) if *x == m), "{m:?}");
        }
        // rules-64 §2: a fresh player has no vacant promotion: the "keine Ämter" box, no menu
        g.open(&assets, Menu::Apply);
        assert!(matches!(g.popups.back(), Some(Popup::Choice { src, menu: None, .. }) if src.windows(9).any(|w| w == b"Derzeit s")));
        // without a director the window is the hiring question (rules-34 §3.1)
        g.open(&assets, Menu::Director(b));
        assert!(g.popups.iter().any(|p| matches!(p, Popup::Choice { menu: Some(Menu::Question), .. })));
        let mut audio = crate::audio::Audio::new(false);
        let mut ctx = ctx_for(&assets, &mut audio);
        g.popups.clear();
        g.pending = None;
        g.act(Action::Sim(Command::BuildTransporters { branch: b as u8, t: 0, n: 1 }, None), &mut ctx);
        assert!(g.st.persons[h].cash() < 750);
    }
}
