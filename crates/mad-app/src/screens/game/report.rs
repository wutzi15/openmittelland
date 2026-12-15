//! The turn-end and year-end reports: event lines (`describe`) and the report windows built from them.

use super::*;

mod event_scenes;
mod fate;
mod offices;
mod plots;
mod war;
mod world;

/// Leads a report line that is markup kept from a menu answered in the window (the gifts, rules-63 §2), one char
/// per byte; its `%m` items are the gem bullets. The char after it is the chosen bullet ('0'..) or '-'.
const RAW: char = '\u{4}';

/// An answered menu's markup with its values filled in: number and word items become their text, bullets stay
/// items (`%m`) so they keep their gems.
pub(super) fn answered(src: &[u8], items: &[Vec<u8>]) -> Vec<u8> {
    let (mut out, mut k, mut i) = (vec![], 0, 0);
    while i < src.len() {
        match (src[i], src.get(i + 1)) {
            (b'%', Some(b'%')) => {
                out.extend_from_slice(b"%%");
                i += 2;
            }
            (b'%', Some(b'm')) => {
                match items.get(k) {
                    Some(l) if l.as_slice() != b"   " => out.extend_from_slice(l),
                    _ => out.extend_from_slice(b"%m"),
                }
                k += 1;
                i += 2;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

pub(super) fn raw_line(src: &[u8], lit: Option<usize>) -> String {
    let lit = lit.map_or('-', |k| (b'0' + k.min(9) as u8) as char);
    [RAW, lit].into_iter().chain(src.iter().map(|&b| b as char)).collect()
}

/// The gem items of `report_window(lines)` that stay lit: the chosen bullet of each answered menu (live A/B 2026-11-22).
pub(super) fn report_lit(lines: &[String]) -> Vec<usize> {
    let (mut lit, mut n) = (vec![], 0);
    for l in lines.iter().filter_map(|l| l.strip_prefix(RAW)) {
        let k = l.matches("%m").count();
        if let Some(c) = l.bytes().next().filter(u8::is_ascii_digit).map(|c| (c - b'0') as usize).filter(|&c| c < k) {
            lit.push(n + c);
        }
        n += k;
    }
    lit
}

/// Ours: the Chronik window's width and lines per page (rect [40, 30, 560, 420]: 396 px inside, 24 px lines, less the
/// title's 48 px and the page links' 36 px).
const LOG_WIDTH: i32 = 560;

const LOG_LINES: usize = 13;

/// Greedy pages over entries of `costs` lines each: a page takes entries while they fit in `cap` lines, at least one.
pub(super) fn pack_pages(costs: impl Iterator<Item = usize>, cap: usize) -> Vec<std::ops::Range<usize>> {
    let mut pages: Vec<std::ops::Range<usize>> = vec![];
    let mut used = 0;
    for (i, c) in costs.enumerate() {
        match pages.last_mut() {
            Some(p) if used + c <= cap => {
                p.end = i + 1;
                used += c;
            }
            _ => {
                pages.push(i..i + 1);
                used = c;
            }
        }
    }
    pages
}

/// The turn-end report window for `lines` (answered menus keep their gem items).
pub(super) fn report_window(assets: &Assets, lines: &[String]) -> Window {
    let n = lines.iter().filter(|l| l.starts_with(RAW)).map(|l| l.matches("%m").count()).sum();
    let items = vec![b"   ".as_slice(); n];
    Window::new(assets, REPORT_BOX, &report_src(lines), &items, &[], &[]).with_scroll()
}

pub(super) fn report_src(lines: &[String]) -> Vec<u8> {
    // a plain line ends as its EXE text does (`$N$N` leaves a blank line, rules-21 §2.2 e.g. 0x9F9E0), `$N` when the
    // text has no break at its end; a leading `$Z`/`$N` is kept as well
    let codes = |s: &str| -> Vec<u8> { s.chars().flat_map(|c| if c == NL { *b"$N" } else { *b"$Z" }).collect() };
    let line = |l: &String| match l.strip_prefix(RAW) {
        Some(l) => l.chars().skip(1).map(|c| c as u8).collect(),
        None => {
            let lead: String = l.chars().take_while(|&c| c == NL || c == HALF).collect();
            let trail: String = l.chars().rev().take_while(|&c| c == NL || c == HALF).collect::<Vec<_>>().into_iter().rev().collect();
            let body = &l[lead.len()..l.len() - trail.len().min(l.len() - lead.len())];
            [codes(&lead), t(body), if trail.is_empty() { b"$N".to_vec() } else { codes(&trail) }].concat()
        }
    };
    [b"$L".to_vec(), lines.iter().flat_map(line).collect()].concat()
}

impl Game {
    /// Splits sim output into screens: everything up to a turn start goes to the event list; a
    /// turn start brings "Nächster Spieler" (if enabled) and, after the first year, the Erträge
    /// spread built from the turn-start production/sales events. A year end autosaves slot 5.
    pub(super) fn report(&mut self, assets: &Assets, ev: Vec<SimEvent>, asked: Vec<String>) {
        let before: Vec<usize> = self.popups.iter().filter(|p| matches!(p, Popup::Report(_) | Popup::YearReport(_))).map(Self::report_key).collect();
        self.report_screens(assets, ev, asked);
        if !assets.prefs.borrow().event_log {
            return;
        }
        // ours: every new report window's lines go to the Chronik (a continued window only with its new lines;
        // the answered menus' `RAW` lines are not events)
        let year = self.st.year;
        let mut new = vec![];
        for p in &self.popups {
            if let Popup::Report(l) | Popup::YearReport(l) = p
                && !before.contains(&Self::report_key(p))
            {
                let skip = self.turn_end.continued.filter(|c| c.0 == Self::report_key(p)).map_or(0, |c| c.1);
                new.extend(l.iter().skip(skip).filter(|l| !l.starts_with(RAW)).map(|l| (year, l.trim_matches([NL, HALF]).to_string())));
            }
        }
        self.log.extend(new);
    }

    /// Ours (`prefs.event_log`): the Chronik's pages, newest entry first; a page holds `LOG_LINES` printed lines, an
    /// entry as many as its width needs in the window.
    pub(super) fn log_pages(&self, assets: &Assets) -> Vec<std::ops::Range<usize>> {
        // the printed lines as the window wraps them (word breaks take more lines than the width alone says)
        let height = |s: &str| crate::text::layout(&assets.font, &[b"$L".as_slice(), &t(s), b"$N"].concat(), &[], &[], LOG_WIDTH, &[]).height;
        let one = height("x");
        pack_pages(self.log.iter().rev().map(|(y, l)| (1 + (height(&format!("{y}: {l}")) - one) / crate::text::LINE_H).max(1) as usize), LOG_LINES)
    }

    /// Ours (`prefs.report_header`): "Bericht für <Name>" for the player whose turn ended, with more than one human.
    pub(super) fn report_header(&self, assets: &Assets) -> Option<String> {
        let p = assets.prefs.borrow();
        let h = self.turn_of.filter(|_| p.report_header && self.st.humans().count() > 1)?;
        let head = format!("{} {}", p.tr("Bericht für", "Report for"), self.pref(h as u8, 4, 1));
        Some(raw_line(&[b"$C^ ".as_slice(), &t(&head), b" _$Z$L"].concat(), None))
    }

    fn report_screens(&mut self, assets: &Assets, ev: Vec<SimEvent>, asked: Vec<String>) {
        let n0 = self.popups.len();
        for e in &ev {
            if let SimEvent::Bankrupt { person, name } = e
                && let Some(pr) = self.before.as_ref().and_then(|b| b.get(*person as usize))
            {
                self.gone.push((*person as usize, pr.clone(), name.clone(), 0));
            }
        }
        if ev.iter().any(|e| matches!(e, SimEvent::TurnStart { .. })) {
            self.unvisited = true;
        }
        self.herald_song = None;
        // "Weiterspielen? Nein" (rules-39 §8): 0x4D880(0) asks "Spiel beenden – Seid Ihr Euch sicher?"; Ja rolls the
        // credits without a game save, Nein resumes play (the mission is gone either way)
        let mission_quit = ev.iter().any(|e| matches!(e, SimEvent::GameOver)) && ev.iter().any(|e| matches!(e, SimEvent::MissionDone { .. }));
        // ours: a failed write is told in a window after the year's report, not only on stderr
        let mut failed = None;
        if ev.iter().any(|e| matches!(e, SimEvent::YearEnd { .. })) {
            // formats.md §3.2: slot 5 is the autosave ("letztes Spiel").
            let mut r = self.with_preview(assets, assets.write_save(5, &self.st.to_game_dat())).map(drop).and_then(|()| self.store_config(assets));
            // ours: the rolling history every n years (Extras), under HISTORY/<year>.DAT
            let (every, keep) = {
                let p = assets.prefs.borrow();
                (p.autosave_years as u16, p.history as usize)
            };
            if every > 0 && self.st.year.is_multiple_of(every) {
                r = r.and_then(|()| self.with_preview(assets, assets.write_history(self.st.year, &self.st.to_game_dat(), keep)).map(drop));
            }
            failed = r.err();
        }
        let mut chronicle = None;
        // Chronicle (rules-06 §7): with the option on, the year's entry for 1600..1699 (100 EXE
        // texts, pointer table found by searching for the first entry; "?" entries are skipped)
        if let Some(year) = ev.iter().find_map(|e| if let SimEvent::YearEnd { year } = e { Some(*year) } else { None })
            && self.st.opt(mad_sim::state::OPT_HISTORY)
            && (1600..1700).contains(&year)
            && let Some(addr) = self.tables.chronicle.get(year as usize - 1600).copied()
            && assets.text(addr).first() != Some(&b'?')
        {
            let head = assets.text(0xBA880).strip_prefix(b"$V$P").map(<[u8]>::to_vec).unwrap_or_default();
            let mut body = assets.text(addr);
            body.truncate(body.len().saturating_sub(4)); // the closing `$N$L`
            chronicle = Some(Popup::Chronicle([head, b"$C".to_vec(), body].concat()));
        }
        // ours (`prefs.stats`): the year's end for the Statistik charts
        if let Some(year) = ev.iter().find_map(|e| if let SimEvent::YearEnd { year } = e { Some(*year) } else { None }) {
            self.stats_record(year);
        }
        if let Some(p) = ev.iter().find_map(|e| if let SimEvent::TreePrices(p) = e { Some(p.clone()) } else { None }) {
            self.prices = p;
        }
        // Battle results first, one window each (§5.6 outcome texts from the EXE).
        for e in &ev {
            if let SimEvent::Battle { code, attacker, defender, ref report, .. } = *e {
                // the report pages follow the fight over its last frame (rules-59 §0)
                let pages = self.battle_report(assets, code, attacker, defender, report);
                if [attacker, defender].iter().any(|&p| self.st.persons[p as usize].human()) && !self.st.replays.is_empty() {
                    let r = self.st.replays.remove(0);
                    match self.popups.iter_mut().find_map(|p| if let Popup::Battle(v) = p { v.live.then_some(v) } else { None }) {
                        Some(v) => {
                            v.finish(r);
                            v.add_report(pages);
                        }
                        None => {
                            let mut v = battle::BattleView::from_replay(assets, r, 0);
                            v.add_report(pages);
                            self.popups.push_back(Popup::Battle(Box::new(v)));
                        }
                    }
                } else {
                    self.popups.extend(pages.into_iter().map(|(src, _)| Form::new(&subst(&src, b"%m", b"")).popup_at(battle::REPORT_RECT)));
                }
            }
        }
        // a field that never got to fight (called off, ransom taken) closes with the command (rules-50 §2)
        self.popups.retain(|p| !matches!(p, Popup::Battle(v) if v.live));
        // EXE message boxes of the sim (rules-04 §5), over the window that started the action
        for e in &ev {
            if let SimEvent::MsgBox { text, args, rect } = e {
                let src = self.exe_fmt(assets, &assets.text(*text), args);
                self.popups.push_front(Form::new(&src).popup_at(*rect));
            }
        }
        let start = ev.iter().rposition(|e| matches!(e, SimEvent::TurnStart { .. }));
        let (before, after) = ev.split_at(start.unwrap_or(ev.len()));
        if let Some(SimEvent::Bill { wages, troops, robbers, means, transport, toll, directors, tax, tithe, spies, saboteurs, interest, insurance, cash }) = ev.iter().find(|e| matches!(e, SimEvent::Bill { .. })) {
            let rows = [(0xC06D0, wages), (0xC06EC, means), (0xC0710, transport), (0xC072C, toll), (0xC0744, directors), (0xC0760, tax), (0xC0780, tithe), (0xC07A0, troops), (0xC07BC, robbers), (0xC07D4, spies), (0xC07F4, saboteurs), (0xC0810, interest), (0xC0830, insurance)];
            let total: i32 = rows.iter().map(|r| *r.1).sum();
            if total > 0 {
                let mut src = assets.text(0xC06B0);
                for (a, v) in rows.iter().filter(|r| *r.1 > 0) {
                    src.extend(subst(&assets.text(*a), b"%d", &t(&dotted(v))));
                }
                src.extend(subst(&assets.text(0xC0850), b"%d", &t(&dotted(total))));
                self.sounds.push(0x84);
                self.popups.push_back(Popup::Bill(src, *cash));
            }
        }
        // rules-19 §4: the report window is interleaved with the scenes in event order; a scene flushes the lines before it
        let mut flushed = 0;
        let mut cert = None;
        for (i, e) in ev.iter().enumerate() {
            let n = self.popups.len();
            self.event_scene(assets, &ev, i, n0, start, &mut cert);
            self.scene_extra(assets, e);
            if self.popups.len() > n && i < before.len() {
                let mut lines: Vec<String> = ev[flushed..=i].iter().filter(|e| !matches!(e, SimEvent::Election { .. } | SimEvent::Dismissed { .. } | SimEvent::Divine { .. } | SimEvent::Tornado { .. } | SimEvent::Insulted { .. })).filter_map(|e| self.describe(assets, e)).collect();
                // the window of an answered menu goes on here, before the scene (as `turn_lines` below)
                if flushed == 0 && !self.turn_end.window.is_empty() && !lines.is_empty() {
                    let prefix = self.turn_end.window.len();
                    lines.splice(0..0, self.turn_end.window.drain(..));
                    self.turn_end.continued = Some((lines.as_ptr() as usize, prefix));
                }
                if !lines.is_empty() {
                    self.popups.insert(n, Popup::Report(lines));
                }
                flushed = i + 1;
            }
        }
        if ev.iter().any(|e| matches!(e, SimEvent::Seized { .. })) {
            self.sounds.push(0x4E);
        }
        // the turn-end report (desk) holds the events before `YearEnd`, the year-end window the rest (live A/B)
        let rest = &before[flushed.min(before.len())..];
        let cut = rest.iter().position(|e| matches!(e, SimEvent::YearEnd { .. })).unwrap_or(rest.len());
        let desc = |es: &[SimEvent]| -> Vec<String> { es.iter().filter(|e| !matches!(e, SimEvent::Election { .. } | SimEvent::Dismissed { .. } | SimEvent::Divine { .. } | SimEvent::Tornado { .. } | SimEvent::Insulted { .. })).filter_map(|e| self.describe(assets, e)).collect() };
        let (mut turn_lines, mut world_lines) = (desc(&rest[..cut]), desc(&rest[cut..]));
        let year_end = ev.iter().any(|e| matches!(e, SimEvent::YearEnd { .. }));
        if mission_quit {
            let mut f = Form::new(&assets.text(0xBDC98));
            f.bind(assets.text(addr::JA), Action::Credits).bind(assets.text(addr::NEIN), Action::Close);
            self.popups.push_back(f.popup_at([160, 160, 320, 160]));
        }
        if year_end { world_lines.extend(asked) } else { turn_lines.extend(asked) }
        // the turn-end window goes on with what it showed before a question, menus included (rules-63 §2: the
        // reaction under the menu; rules-13); it ends with the turn end
        let prefix = self.turn_end.window.len();
        turn_lines.splice(0..0, self.turn_end.window.iter().cloned());
        // ours (`prefs.report_header`): hot seat, a fresh turn-end window names its reader
        let ending = self.turn_end.reporting_early || self.turn_end.pending_cash.is_some() || ev.iter().any(|e| matches!(e, SimEvent::Bill { .. } | SimEvent::TurnEndCash { .. } | SimEvent::TurnStart { .. }));
        if prefix == 0
            && ending
            && !turn_lines.is_empty()
            && let Some(head) = self.report_header(assets)
        {
            turn_lines.insert(0, head);
        }
        if self.turn_end.reporting_early {
            self.turn_end.window = turn_lines.clone();
        } else {
            self.turn_end.window.clear();
        }
        if self.turn_end.reporting_early && turn_lines.len() == prefix {
            turn_lines.clear();
        }
        if prefix > 0 && !turn_lines.is_empty() {
            self.turn_end.continued = Some((turn_lines.as_ptr() as usize, prefix));
        }
        if !turn_lines.is_empty() {
            // its banner shows the cash at the end of the turn-end settlement, not after the year end
            // (after a question: the cash shown with the question, its `TurnEndCash` was among the early events)
            let cash = rest[..cut].iter().rev().find_map(|e| if let SimEvent::TurnEndCash { cash, .. } = *e { Some(cash) } else { None });
            if let Some(cash) = cash.or(self.turn_end.pending_cash.filter(|_| !self.turn_end.reporting_early)) {
                self.turn_end.turn_cash = Some((turn_lines.as_ptr() as usize, cash));
            }
            self.popups.push_back(Popup::Report(turn_lines));
        } else if let Some(&SimEvent::Bill { cash, .. }) = ev.iter().find(|e| matches!(e, SimEvent::Bill { .. }))
            && !self.turn_end.reporting_early
            && self.popups.iter().skip(n0).all(|p| matches!(p, Popup::Bill(..)))
        {
            // rules-19 §4 step 6: nothing was printed since the bill, line 4, centred (live capture ye1)
            self.popups.push_back(Popup::Bill(assets.text(0xC169C), cash));
        }
        if year_end {
            // rules-32 §2: the chronicle comes after everything else of the year-end window, on its own page
            // "Im nächsten Jahr werden neu gewählt" (rules-44 §3): its own page after the year's lines, before the chronicle
            let next = ev.iter().find_map(|e| if let SimEvent::NextElections(l) = e { Some(self.next_elections(assets, l)) } else { None });
            let empty = world_lines.is_empty() && chronicle.is_none() && next.is_none();
            if !world_lines.is_empty() {
                self.popups.push_back(Popup::YearReport(world_lines));
            }
            self.popups.extend(next.map(Popup::Chronicle));
            self.popups.extend(chronicle);
            if empty && !self.popups.iter().skip(n0).any(|p| matches!(p, Popup::Chronicle(_))) {
                // rules-19 §4: nothing was printed into the year-end window
                self.popups.push_back(Popup::Chronicle(assets.text(0xC2024)));
            }
        }
        if let Some(e) = failed {
            self.popups.push_back(write_failed(assets, &e));
        }
        for e in &ev {
            if let SimEvent::BranchCosts { branch, wages, means, transport } = *e {
                self.branch_costs.push((branch, wages + means + transport));
            }
        }
        // the turn-end windows so far are the ended turn's player's, whoever plays next
        if let Some(h) = self.turn_of
            && self.me() != Some(h)
        {
            let keys: Vec<usize> = self.popups.iter().skip(n0).filter(|p| matches!(p, Popup::Bill(..) | Popup::Report(_))).map(Self::owner_key).collect();
            self.owned.extend(keys.into_iter().map(|k| (k, h)));
        }
        let Some(SimEvent::TurnStart { person, year }) = after.first() else { return };
        self.entered = false;
        if *year > 1600 && self.st.persons[*person as usize].human() {
            self.ledger_record(*person, *year - 1, after);
        }
        if self.cfg.announce {
            let src = assets.text(addr::NEXT_PLAYER);
            let src = subst(&src, b"%1N1", &t(&self.person_name(*person)));
            self.popups.push_back(Popup::NextPlayer(subst(&src, b"%1N4", &t(&self.rank(*person as usize)))));
        }
        let (mut prod, mut exports, mut given) = (vec![], None, 0);
        let mut rest = vec![];
        for e in &after[1..] {
            match *e {
                SimEvent::Produced { good, amount, .. } => match prod.iter_mut().find(|p: &&mut (u8, u32)| p.0 == good) {
                    Some(p) => p.1 += amount,
                    None => prod.push((good, amount)),
                },
                SimEvent::Sold { revenue, .. } => *exports.get_or_insert(0) += revenue as i64,
                SimEvent::GivenAway { amount, .. } => given += amount,
                ref e => rest.extend(self.describe(assets, e)),
            }
        }
        if *year > 1600 {
            self.ert_reveal = (0, 0);
            self.popups.push_back(Popup::Ertraege { prod, exports, given });
        }
        if !rest.is_empty() {
            self.popups.push_back(Popup::Report(rest));
        }
        self.popups.extend(cert);
        if assets.prefs.borrow().warnings && self.st.persons[*person as usize].human() {
            self.popups.extend(self.warnings(assets, *person as usize));
        }
    }

    /// Ours: the finished year `year` of `person` from the turn-start sales and the turn-end costs collected.
    fn ledger_record(&mut self, person: u8, year: u16, after: &[SimEvent]) {
        let mut branches: Vec<(u8, i32, i32)> = vec![];
        let mut add = |b: u8, rev: i32, cost: i32| match branches.iter_mut().find(|r| r.0 == b) {
            Some(r) => (r.1, r.2) = (r.1 + rev, r.2 + cost),
            None => branches.push((b, rev, cost)),
        };
        for &(b, cost) in &self.branch_costs {
            add(b, 0, cost);
        }
        for e in after {
            if let SimEvent::Sold { branch, revenue, .. } = *e {
                add(branch, revenue, 0);
            }
        }
        self.branch_costs.clear();
        let branches = branches.into_iter().map(|(b, r, c)| (self.st.props[b as usize].loc(), r, c)).collect();
        let p = person as usize;
        self.ledger.push(LedgerYear { person, year, worth: self.st.net_worth(p), cash: self.st.persons[p].cash(), branches });
    }

    /// The report line of a sim event from its EXE text (docs/re); `None` where the original prints nothing here.
    pub(super) fn describe(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
            // the next player's turn starts with its own screens, no report heading (rules-01 §3.1)
            TurnStart { .. } => return None,
            // rules-01 §3.1 (corrected): a skipped prison turn shows nothing; only the history line (code 0) remains
            TurnSkipped { .. } => return None,
            // the year-end window has no heading of its own (A/B: it starts with the first world line)
            YearEnd { .. } => return None,
            Harvest { .. } | SkillGain { .. } | TreePrices(_) | Battle { .. } => return None,
            StorageOffer { .. } => return None, // the offers are shown in the storage menu, not as news
            // rules-23 §1: production, exports and give-aways are the "Erträge" window; arrivals print nothing
            Produced { .. } | Sold { .. } | BranchCosts { .. } | Arrived { .. } | GivenAway { .. } => return None,
            Bill { .. } => return None, // shown as the bill page
            OfficeIncome { .. } | PrivilegeIncome { .. } | Election { .. } | Fine { .. } | Verdict { .. } | Dismissed { .. } => return self.describe_offices(assets, e),
            // the charter scene; titles are awarded to humans only (rules-03 §2.1)
            Title { .. } => return None,
            // election screens as report text (rules-12 §3.7): candidates, the computer electors' votes, the result
            NextElections(_) => return None,
            // appointments are told by the election lines (human involved) or not at all
            Appointed { .. } => return None,
            // told by the gravestone and notary scenes
            Died { .. } => return None,
            // told by the cradle scene (rules-19 §2.1); 0xBA6DC / 0xBA700 are replay captions only (rules-56 §2)
            ChildBorn { .. } => return None,
            // EXE 0xBAA7C / 0xBAAF0 (name, age) for a human parent
            ChildDied { age, name, female, .. } => {
                let src = subst(&assets.text(if *female { 0xBAAF0 } else { 0xBAA7C }), b"%s", &t(name));
                plain(&subst(&src, b"%d", &t(&dotted(age))))
            }
            // EXE 0x9CF95 / 0x9D009 / 0x9D32A (rules-05 §3); which name goes to which code is read from the sentences
            CourtshipFailed { target, reason, .. } => {
                let name = t(&self.person_name(*target));
                match reason {
                    0 => plain(&subst(&subst(&assets.text(0x9D009), b"%4N5", &name), b"%1N0", &name)),
                    1 => plain(&subst(&assets.text(0x9CF95), b"%1N5", &name)),
                    _ => plain(&assets.text(0x9D32A)),
                }
            }
            Wedding { .. } | Vetoed { .. } => return None, // told by the church scenes (the suitor is human)
            Disaster { .. } | DisasterBranches { .. } | DisasterInsured { .. } => return None, // told by the disaster scenes
            MsgBox { .. } => return None,
            Cards { .. } | PlotNote { .. } | SubPlot { .. } | Sabotage { .. } | Insulted { .. } | GiftReaction { .. } | Tip { .. } | BlackmailEnded { .. } => return self.describe_plots(assets, e),
            PersonReplaced { .. } => return None,
            // stage 5 (rules-23 §3): the branch itself, and where its shipments go
            SeizedBranch { city, redirect, .. } => {
                let mut line = plain(&subst(&assets.text(0xC11C8), b"%o", &t(self.loc(*city))));
                if let Some(r) = redirect {
                    line.push_str(&plain(&subst(&assets.text(0xC11E8), b"%o", &t(self.loc(*r)))));
                }
                line.replacen('-', "- ", 1)
            }
            // stage 4: a residence or construction site at half its value
            SeizedResidence { city, word, site } => {
                let o = t(self.loc(*city));
                let src = if *site { subst(&assets.text(0xC1148), b"%o", &o) } else { subst(&subst(&assets.text(0xC119C), b"%1W", &t(&self.wform(assets, 1, *word))), b"%o", &o) };
                plain(&src).replacen('-', "- ", 1)
            }
            // the original has no refusal text for these guards and prints nothing (rules-66 §7)
            Refused(why) => {
                eprintln!("refused: {why}");
                return None;
            }
            BattlePending { .. } => "Ein Kampf konnte nicht ausgetragen werden (SZENARIO.DAT fehlt).".into(),
            AttackDetected { .. } => return None, // told by the captions on the field (rules-50 §2)
            // told in the pre-fight window (rules-52 §2)
            RansomPaid { .. } => return None,
            AllPlayersOut => return None, // told by the game-over scene
            Certificate { .. } => return None, // the charter scene (human turn start only, rules-27 §2)
            Contest { .. } | ContestStart { .. } | AuctionAnnounced { .. } | Gossip { .. } | MistressLeft { .. } | MistressDemand { .. } | Tornado { .. } | WorldText { .. } | WorldFate { .. } => return self.describe_world(assets, e),
            CastleIncome { .. } | VogtToll { .. } | Prisoners { .. } | SiegeArrives { .. } | SiegeGoesOn { .. } | SiegeWon { .. } | Tribute { .. } | SiegeCollapsed { .. } | Relief { .. } | ReliefNoSiege { .. } | CastleSold { .. } => return self.describe_war(assets, e),
            // EXE 0xC1060 (rules-12 §3.4)
            LoanDue { lender, amount } => {
                let who = t(&self.pref(*lender, 1, 3));
                let poss: &[u8] = if self.st.persons[*lender as usize].gender() == 0 { b"sein" } else { b"ihr" };
                let src = subst(&subst(&assets.text(0xC1060), b"%1N3", &who), b"%qen", &[poss, b"en"].concat());
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // EXE 0xBAB68: the year the auction is held (the sim year is already the new one)
            ManoeuvrePic { .. } | PrivCost { .. } | Song { .. } | IndulgenceCity { .. } | ApplyRivals(_) | Scores { .. } | Notice { .. } => return None,
            Herald { .. } => return None, // its own page, with the EXE's layout
            Fate { .. } => return self.describe_fate(assets, e),
            // told on the auction hall (`Ask::AuctionLine`)
            AuctionSold { .. } => return None,
            Divine { kind, city, with, illness } if *kind != 8 => {
                let mut src = assets.text_id(2350 + *kind as u32);
                if *with != 0xFF {
                    src = subst(&subst(&src, b"%1N5", &t(&self.pref(*with, 1, 5))), b"%1N0", &t(&self.pref(*with, 1, 0)));
                }
                if *kind == 9 {
                    let ill = assets.name_table((0xB683C, 12)).get(*illness as usize).cloned().unwrap_or_default();
                    src = subst_seq(&src, b"%s", &[t(self.loc(*city)), t(&ill)]);
                } else if *city != 0xFF {
                    src = subst(&src, b"%s", &t(self.loc(*city)));
                }
                // `%v` swallows an argument (the illness of kinds 1 and 6)
                plain(&subst(&src, b"%v", b""))
            }
            // debt seizure and jury court (EXE 0xC10D0, 0xC14B0..0xC1514, 0xC1320, 0xC13A8, 0xC1470)
            Seized { person, goods, transporters, storage } => {
                let mut lines = vec![plain(&subst(&assets.text(0xC10D0), b"%1N0", &t(&self.pref(*person, 1, 0))))];
                for (n, a) in [(goods, 0xC14B0), (transporters, 0xC14E0), (storage, 0xC1514)] {
                    if *n > 0 {
                        lines.push(plain(&subst(&assets.text(a), b"%d", &t(&dotted(n)))).replacen('-', "- ", 1));
                    }
                }
                lines.join(" ")
            }
            Jury { .. } => return None, // told by the jury scene
            // EXE 0xC167C, 0x9B6BC / 0x9B70C; the name is carried by the event (the person is cleared)
            Bankrupt { .. } => return None, // told by the dungeon scene
            PlayerOut { name, no_kids, .. } => plain(&subst(&assets.text(if *no_kids { 0x9B6BC } else { 0x9B70C }), b"%1N0", &t(name))),
            GameOver => return None, // the mission's quit box (rules-39 §8)
            Divine { .. } | TrialCosts { .. } => return None, // the tornado is told by `Tornado`
            Trial { .. } => return None, // told by the court scenes
            SpyNotified { target, .. } => plain(&subst(&assets.text(0xC0CBC), b"%4N5", &t(&self.pref(*target, 4, 5)))),
            Feast { .. } => return None, // told by the feast scene
            Duel { .. } => return None, // told by the duel scene (human duellists only)
            Succession { .. } => return None, // told by the notary scene
            TrialCharge { .. } | TrialTalk { .. } | TrialMoney { .. } => return None, // told by the court scene
            // shipment mishaps (rules-23 §2): the six loss texts of table 0xB6E54, balloon / steam cart drift
            TransporterLost { kind, dest, .. } => {
                let text = assets.text_table((0xB6E54, 6)).get(*kind as usize).cloned().unwrap_or_default();
                plain(&[b"$B".to_vec(), subst(&text, b"%s", &t(self.loc(*dest)))].concat())
            }
            OffCourse { kind, old, new, .. } => {
                let src = assets.text(if *kind == 2 { 0xBA380 } else { 0xBA3D0 });
                plain(&subst_seq(&src, b"%o", &[t(self.loc(*old)), t(self.loc(*new))]))
            }
            // the doctor (rules-23 §6): `level` is the table index 11 - min(life / 2, 11)
            Health { level } => {
                let line = assets.text_table((0xB66D4, 12)).get(*level as usize).cloned().unwrap_or_default();
                plain(&subst(&assets.text(0xA1E09), b"%s", &line))
            }
            DuelForbidden => plain(&assets.text(0xBCC70)),
            // residence confirmations (rules-23 §7.2): the build date, or the extension note; renovating asks, no note
            ResidenceOrdered { kind: 0, word, years, .. } => {
                let src = subst(&assets.text(0xBEAA8), b"%1W", &t(&self.wform(assets, 1, *word)));
                plain(&subst(&src, b"%l", (self.st.year as u32 + u32::from(*years)).to_string().as_bytes()))
            }
            ResidenceOrdered { kind: 1, .. } => plain(&assets.text(0xBED48)),
            ResidenceOrdered { .. } => return None,
            // opening a branch (rules-23 §7.1)
            BranchBought { prop, .. } if !self.st.persons[self.st.props[*prop as usize].owner() as usize].human() => plain(&subst(&assets.text(0xBE548), b"%s", &t(self.loc(self.st.props[*prop as usize].loc())))),
            BranchBought { .. } => return None, // a human's: the message box with speech (rules-16)
            // rules-12 §3.1 (EXE 0xC0874): the emperor confiscates part of the fortune
            BranchSurcharge { emperor, percent, amount } => {
                let name = assets.text_table((0xB707C, 5)).get(*emperor as usize).cloned().unwrap_or_default();
                let src = subst(&subst(&assets.text(0xC0874), b"%s", &name), b"%d%%", format!("{percent}%").as_bytes());
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // bookkeeping the specs give no text for ([UNVERIFIED]: the original prints nothing): transporter lifecycle,
            // seizures and sales told elsewhere or not at all
            Returned { .. } | TransportersBuilt { .. } | CargoDamaged { .. } | MissionDone { .. } | BranchSold { .. } => return None,
            TurnEndCash { .. } => return None, // the turn-end report's banner cash
            // ours (house rule `late_sinks`)
            Endowed { city, cost } => {
                let (name, cost) = (self.loc(*city), dotted(cost));
                assets.prefs.borrow().tr(&format!("Ihr stiftet der Stadt {name} ein Bauwerk für {cost} Taler. Die Bürger danken es Euch."), &format!("You endow a building in {name} for {cost} Taler. The citizens are grateful.")).to_string()
            }
        })
    }
}
