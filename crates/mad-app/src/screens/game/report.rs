//! The turn-end and year-end reports: event lines (`describe`) and the report windows built from them.

use super::*;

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
            let mut r = assets.write_save(5, &self.st.to_game_dat()).map(drop).and_then(|()| self.store_config(assets));
            // ours: the rolling history every n years (Extras), under HISTORY/<year>.DAT
            let (every, keep) = {
                let p = assets.prefs.borrow();
                (p.autosave_years as u16, p.history as usize)
            };
            if every > 0 && self.st.year.is_multiple_of(every) {
                r = r.and_then(|()| assets.write_history(self.st.year, &self.st.to_game_dat(), keep).map(drop));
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

    /// The scene popups of report event `ev[i]` (`n0`: popups before the report, `start`: the turn start's index;
    /// a certificate shown after the Erträge window goes to `cert`).
    fn event_scene(&mut self, assets: &Assets, ev: &[SimEvent], i: usize, n0: usize, start: Option<usize>, cert: &mut Option<Popup>) {
        let e = &ev[i];
        match e {
            // jury verdict (rules-15 §6.1): the tower or the night landscape with a caption
            SimEvent::Jury { person, guilty, tower, last_branch, song } => {
                self.jury_song = *song;
                // the jury votes on the county castle picture, a seal for every guilty vote (rules-15 §6.1)
                let county = State::jury_county(self.st.persons[*person as usize].loc()) as u16;
                // rules-71 §1: word table 0x87310 = [0x30, 0xA7, 0xB3]: a juror who has not voted shows the framed
                // Justice figure (ICONB3), a guilty vote the barred cell (ICON30), both 32 px at (62 + 44 i, 420);
                // a not-guilty vote restores the backdrop (nothing drawn); first all twelve, then the result
                // rules-15 §6.1 step 3: `$15H$C$g…` printed into the full-screen window (y 372), no box
                let caption = assets.text(0xC12F4);
                let wheels: Vec<(u16, i32, i32)> = (0..12).map(|i| (0xB3, 62 + 44 * i, 420)).collect();
                let result: Vec<(u16, i32, i32)> = (0..*guilty as i32).map(|i| (0x30, 62 + 44 * i, 420)).collect();
                self.popups.push_back(Popup::Court { pic: 0x193 + county, figures: wheels, boxes: vec![(FULL, caption.clone())], anim: None });
                self.popups.push_back(Popup::Court { pic: 0x193 + county, figures: result, boxes: vec![(FULL, caption)], anim: None });
                let who = t(&self.pref(*person, 1, 1));
                // step 6: the acquittal is a caption box; step 7: the tower text `$1H$g$4>$4<$C…` goes on line 1 of
                // the full-screen window
                let (pic, rect, addr) = if !*tower { (0xB8, [10, 220, 620, 100], 0xC1470) } else if *last_branch { (0xB9, FULL, 0xC13A8) } else { (0xB9, FULL, 0xC1320) };
                let said = match addr { 0xC1470 => 229_950, 0xC13A8 => 229_949, _ => 0 };
                let src = [if said > 0 { speech(said) } else { vec![] }, b"$C".to_vec(), subst(&assets.text(addr), b"%1N1", &who)].concat();
                self.popups.push_back(Popup::Scene { pic, boxes: vec![(rect, src)] });
            }
            // bankruptcy (rules-15 §6.2): the dungeon corridor and four captions
            SimEvent::Bankrupt { name, .. } => {
                let n = t(name);
                let boxes = vec![
                    ([40, 376, 560, 104], [speech(229951), subst(&assets.text(0xC1544), b"%1N0", &n)].concat()),
                    ([40, 380, 560, 80], [speech(229952), assets.text(0xC15A4)].concat()),
                    ([40, 380, 560, 100], [speech(229953), assets.text(0xC1620)].concat()),
                    ([40, 380, 560, 100], [speech(229954), subst(&assets.text(0xC167C), b"%1N1", &n)].concat()),
                ];
                self.popups.push_back(Popup::Scene { pic: 0xBA, boxes });
                let at = self.popups.back().map_or(0, Self::owner_key);
                self.gone.iter_mut().filter(|g| g.3 == 0).for_each(|g| g.3 = at);
            }
            // sabotage film (rules-15 §5.1), once per year end with 10 %
            SimEvent::Sabotage { saboteur, target, film: true, .. } if [saboteur, target].iter().any(|&&p| self.st.persons[p as usize].human()) => {
                self.sounds.push(0x0D);
                self.popups.extend(Self::film_song(assets, "SABOTAGE.FLC", 0x0D, 10));
            }
            // city disaster films (rules-15 §5.3): fire and avalanche
            // city disaster (rules-19 §1): the picture of the kind, the city and the sentence, the film for fire and
            // avalanche, then the damage captions (human branches and the insurance refund follow as further events)
            SimEvent::Disaster { city, kind, variant, lost, adj } => {
                let d = *kind as usize;
                self.disaster = d;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let x = 2 * d + *variant as usize;
                let sentence = assets.text_table((0xB5E10, 8)).get(x).cloned().unwrap_or_default();
                let named = subst(&assets.text(0xBA898), b"%o", &t(self.loc(*city)));
                self.popups.push_back(Popup::Scene {
                    pic,
                    boxes: vec![
                        ([10, y, 620, 160], [speech(220_900 + u32::from(*city)), named].concat()),
                        ([10, y, 620, 160], [speech(220_910 + x as u32), b"$C".to_vec(), sentence].concat()),
                    ],
                });
                if d == 0 || d == 3 {
                    let mut film = Self::film(assets, if d == 0 { "FEUER.FLC" } else { "LAWINE.FLC" }, 12);
                    if let Some(Popup::Film(f)) = &mut film {
                        f.cue = Some(0x45); // rules-19 §1 step 5: sample 0x45 runs with the film
                    }
                    self.popups.extend(film);
                }
                let word = assets.text_table((0xB5E48, 4)).get(*adj as usize).cloned().unwrap_or_default();
                let market = assets.text_table((0xB5E58, 2)).get((d != 2) as usize).cloned().unwrap_or_default();
                let tail = subst_seq(&assets.text(0x9B0D7), b"%s", &[word, market]);
                let head = assets.text_table((0xB5E30, 4)).get(d).cloned().unwrap_or_default();
                let text = subst_seq(&subst(&head, b"%d", &t(&dotted(lost))), b"%s", &[tail]);
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            SimEvent::DisasterBranches { person, goods } => {
                let d = self.disaster;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let extra: &[u8] = if *goods { b" und einige Waren " } else { b" " };
                let text = subst_seq(&subst(&assets.text(0x9B151), b"%2N0", &t(&self.pref(*person, 2, 0))), b"%s", &[extra.to_vec()]);
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            SimEvent::DisasterInsured { person, loss } => {
                let d = self.disaster;
                let (pic, y) = ([0x86, 0xC9, 0xCA, 0x86][d], [216, 12, 12, 216][d]);
                let text = subst(&subst(&assets.text(0xA9DBC), b"%2N1", &t(&self.pref(*person, 2, 1))), b"%d", &t(&dotted(loss)));
                self.popups.push_back(Popup::Scene { pic, boxes: vec![([10, y, 620, 280], text)] });
            }
            // the heir takes over (rules-15 §7.4): the notary's last words
            SimEvent::Succession { person, kids } => {
                let src = subst(&[b"$C".to_vec(), assets.text(0x9B4AF)].concat(), b"%1N0", &t(&self.pref(*person, 1, 0)));
                // the testament as it was read (rules-17 §5): the heir's name where the cycling item sat
                let will = subst(&assets.text(0xA9605), b"%m", &t(&self.person_name(*person)));
                let fifth = match kids { 2 => assets.text(0xA96A9), 3.. => assets.text(0xA96F8), _ => vec![] };
                // the signature is the testator's name; the person already carries the heir's
                let testator = ev.iter().find_map(|e| match e {
                    SimEvent::Died { person: p, name, female, .. } if p == person => Some(format!("{} {name}", self.tables.titles[usize::from(*female)][(self.st.persons[*p as usize].title() as usize).min(9)])),
                    _ => None,
                });
                let sign = subst(&assets.text(0xA975D), b"%1N0", &t(&testator.unwrap_or_else(|| self.person_name(*person))));
                let will = [will, fifth, sign].concat();
                let last = ev.iter().find_map(|e| match e {
                    SimEvent::Died { person: p, heckles, .. } if p == person => Some(Self::heckles(assets, heckles, 5)),
                    _ => None,
                });
                self.popups.push_back(Popup::Will(will));
                // rules-17 §4.2 step 3, §4.3: the speech or 3.5 s, then 2 s and the mourners; 4 s and no mourners when
                // the only child inherits
                let hold = if *kids == 1 { b"$3500I$4000T".as_slice() } else { b"$3500I$2000T" };
                let boxes = [vec![([0, 0, 640, 60], [speech(223_907), hold.to_vec(), src].concat())], last.unwrap_or_default()].concat();
                self.popups.push_back(Popup::Scene { pic: 0xC8, boxes });
            }
            // the conquest plays the film (rules-21 §2.3), before the conquest text, 10/100 s per frame (rules-56 §10);
            // a human besieger's plays before his plunder question (`Ask::SiegeWon`)
            SimEvent::SiegeWon { besieger, .. } if !self.st.persons[*besieger as usize].human() => self.popups.extend(Self::film_song(assets, "BELAGER.FLC", 8, 10)),
            // the Informant film: one of two, by the same config byte as the intro (rules-21 §4.2)
            SimEvent::SpyNotified { film: true, .. } => {
                let name = if assets.config.borrow().as_ref().is_some_and(|c| c.raw[0x273] != 0) { "INFORMNB.FLC" } else { "INFORMNT.FLC" };
                self.popups.extend(Self::film_song(assets, name, 0x0D, 10));
            }
            // a successful relief plays the film twice (rules-15 §5.2)
            SimEvent::Relief { ok: true, song, besieger, .. } => {
                let cs = if self.st.persons[*besieger as usize].human() { 12 } else { 10 };
                self.popups.extend(Self::film_song(assets, "ENTLAGER.FLC", *song, cs));
                self.popups.extend(Self::film_song(assets, "ENTLAGER.FLC", *song, cs));
            }
            // duel (rules-15 §7.7, only outlined there): the duelling ground and the outcome lines
            SimEvent::Duel { winner, loser, office_lost, scene } if [winner, loser].iter().any(|&&p| self.st.persons[p as usize].human()) => {
                // rules-22: the fight bank with the opening captions, the fight, the fog, taunts over the fog picture,
                // the second fog line and the result bank with the outcome lines
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let tab = |a: u32, n: usize, i: usize| assets.text_table((a, n)).get(i).cloned().unwrap_or_default();
                let a = scene.insulter;
                let b = if *winner == a { *loser } else { *winner };
                let (ga, gb) = (self.st.persons[a as usize].gender() as usize, self.st.persons[b as usize].gender() as usize);
                let hum = |p: u8| self.st.persons[p as usize].human();
                let code = |p: u8| if hum(p) { self.st.persons[p as usize].gender() as u32 } else { 2 };
                let rect = [40, 40, 560, 120];
                let low = [240, 380, 320, 100];
                let (x, y) = if hum(a) { (a, b) } else { (b, a) };
                let fight = [0xD9u16, 0xDA, 0xDB, 0xDC][gb + 2 * ga];
                let voice_of = |g: usize| [if g == 0 { 2 } else { 1 }, g as u32, 2, 1];
                let place = scene.place as usize;
                let open = vec![
                    (rect, subst(&subst(&subst(&[speech(221_921 + place as u32), cap(0xA2B04)].concat(), b"%1N5", &t(&self.pref(x, 1, 5))), b"%s", &tab(0xB67AC, 11, place)), b"%4N5", &t(&self.pref(y, 4, 5)))),
                    (low, subst_seq(&[speech(221_932), cap(0xA3FEA)].concat(), b"%1N0", &[t(&self.pref(a, 1, 0)), t(&self.pref(b, 1, 0))])),
                    ([100, 180, 240, 120], [voice(voice_of(ga), scene.answers[0] as u32 + 1), tab(0xB6988, 8, scene.answers[0] as usize)].concat()),
                    ([250, 150, 240, 120], [voice(voice_of(gb), scene.answers[1] as u32 + 1), tab(0xB6988, 8, scene.answers[1] as usize)].concat()),
                    (low, [voice(voice_of(ga), 9), cap(0xA40D5)].concat()),
                    (low, [voice(voice_of(ga), 10), cap(0xA40FE)].concat()),
                ];
                self.popups.push_back(Popup::Court { pic: fight, figures: vec![(fight, 0, 0)], boxes: open, anim: None });
                let fog = (rect, [speech(221_933 + scene.fog as u32), tab(0xB6CA0, 8, scene.fog as usize)].concat());
                self.popups.push_back(Popup::Court { pic: fight, figures: vec![(fight, 0, 0)], boxes: vec![fog], anim: Some((0, 104)) });
                let mut taunts: Vec<([i32; 4], Vec<u8>)> = scene
                    .taunts
                    .iter()
                    .map(|&(side, k, x, y)| {
                        let who = if side == 0 { a } else { b };
                        let c0 = if hum(who) { 1 } else { 2 };
                        ([x as i32, y as i32, 240, 120], [voice([c0, self.st.persons[who as usize].gender() as u32, 2, 1], 11 + k as u32), tab(0xB5434, 63, k as usize)].concat())
                    })
                    .collect();
                taunts.push((rect, [speech(221_941 + scene.after as u32), tab(0xB7090, 5, scene.after as usize)].concat()));
                self.duel_fx = scene.fx.iter().cloned().collect();
                self.popups.push_back(Popup::Scene { pic: 0xD1, boxes: taunts });
                let q = [0xDDu16, 0xDE, 0xE0, 0xE1, 0xDF, 0xE3, 0xE2, 0xE4][4 * usize::from(*winner != a) + gb + 2 * ga];
                let g = self.st.persons[*loser as usize].gender();
                let mut boxes = vec![
                    (rect, subst(&[voice([0, 2, code(*winner), 1], 946), cap(0xA8277)].concat(), b"%1N1", &t(&self.pref(*winner, 1, 1)))),
                    (rect, subst(&subst(&[voice([0, 2, code(*loser), 1], 947), cap(0xA8296)].concat(), b"%1N1", &t(&self.pref(*loser, 1, 1))), b"%s", if g == 0 { b"Seine" } else { b"Ihre" })),
                ];
                if *office_lost {
                    let (who, pron) = if g == 0 { (&b"er"[..], &b"sein"[..]) } else { (&b"sie"[..], &b"ihr"[..]) };
                    let src = subst(&subst_seq(&[voice([0, 2, code(*loser), 1], 948), cap(0xA82D7)].concat(), b"%s", &[who.to_vec()]), b"%2N0", &t(&genitive(&self.first_name(*loser as usize))));
                    boxes[1] = (rect, subst(&src, b"%q", pron));
                }
                self.popups.push_back(Popup::Court { pic: q, figures: vec![(q, 0, 0)], boxes, anim: Some((0, 18)) });
            }
            // everybody is out (rules-16 §2): the dungeon corridor and the closing words
            SimEvent::AllPlayersOut => {
                self.popups.push_back(Popup::Scene { pic: 0xBA, boxes: vec![([10, 360, 620, 120], [speech(229_948), b"$C".to_vec(), assets.text(0xBD5B0)].concat())] });
            }
            // death (rules-15 §7.4): the candle film, gravestone with the epitaph, then the notary
            SimEvent::Died { name, female, nw, epitaph, heckles, .. } => {
                self.popups.extend(Self::film_song(assets, "KERZE.FLC", 9, 10));
                let n = t(name);
                let epi = assets.text_table((0xB6330, 18)).get(2 * *epitaph as usize + *female as usize).cloned().unwrap_or_default();
                let stone = [subst(&assets.text(0x9EB83), b"%1N0", &n), b"$Z".to_vec(), epi].concat();
                self.popups.push_back(Popup::Scene { pic: 0xC7, boxes: vec![([160, 150, 320, 200], [b"$C".to_vec(), stone].concat())] });
                let boxes: Vec<([i32; 4], Vec<u8>)> = assets
                    .text_table((0xB5E7C, 5))
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        // rules-16 §2: narrator steps 900, 901, 902+g, 904+g, 906 (step 0 uses the voice for one male heir or several)
                        let file = [213_900, 223_901, 223_902 + *female as u32, 223_904 + *female as u32, 223_906][i.min(4)];
                        // no click: the speech (or 2 s), then 4 s after the greeting and 2 s before the mourners (rules-17 §4.3)
                        let hold = format!("${}T", if i == 0 { 4000 } else { 2000 }).into_bytes();
                        ([0, 0, 640, 60], [speech(file), hold, subst(&subst(l, b"%1N0", &n), b"%d", &t(&dotted(nw)))].concat())
                    })
                    .collect();
                // mourners' heckles after steps 1..4 (rules-17 §4.3), as the sim drew them
                let mut with_heckles = vec![];
                for (i, b) in boxes.into_iter().enumerate() {
                    with_heckles.push(b);
                    with_heckles.extend(Self::heckles(assets, heckles, i as u8));
                }
                let boxes = with_heckles;
                self.popups.push_back(Popup::Scene { pic: 0xC8, boxes });
            }
            // feast (rules-15 §7.5): the lute picture and the captions; the quality words are read as consecutive
            // strings from 0x9EE23 and 0x9F02C, which index by quality is [UNVERIFIED]
            SimEvent::Feast { host, guests, quality, loc, cost, food_short, drink_short } if self.st.persons[*host as usize].human() => {
                let words = |first: u32, n: usize| -> Vec<Vec<u8>> {
                    let (mut a, mut out) = (first, vec![]);
                    for _ in 0..n {
                        let w = assets.text(a);
                        a += w.len() as u32 + 1;
                        out.push(w);
                    }
                    out
                };
                let q = *quality as usize;
                let how = words(0x9EE23, 5)[q.saturating_sub(1).min(4)].clone();
                let verdict = words(0x9F02C, 4)[q.saturating_sub(1).min(3)].clone();
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let supply = match (*food_short, *drink_short) { (false, false) => 0x9EE3F, (true, false) => 0x9EEAB, (false, true) => 0x9EF30, _ => 0x9EF98 };
                let boxes = vec![
                    ([20, 340, 600, 140], subst(&subst(&cap(0x9ED91), b"%o", &t(self.loc(*loc))), b"%d", &t(&dotted(cost)))),
                    ([20, 340, 600, 140], cap(0x9EDD6)),
                    ([20, 340, 600, 140], subst(&subst(&cap(0x9EDFE), b"%w", guests.to_string().as_bytes()), b"%s", &how)),
                    ([20, 340, 600, 140], cap(supply)),
                    ([20, 340, 600, 140], subst(&cap(0x9F015), b"%s", &verdict)),
                ];
                self.popups.push_back(Popup::Scene { pic: 0xBB, boxes });
            }
            // trial (rules-15 §6.3): the charge on the hall stairs, then the court room with its figures and the votes
            SimEvent::Trial { plaintiff, defendant, judges, kind, loc, votes } => {
                let human = |p: &u8| self.st.persons[*p as usize].human();
                if human(plaintiff) || human(defendant) || judges.iter().any(human) {
                    let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                    let word = assets.text(if *kind == 1 { 0xA837C } else { 0xA8372 });
                    let charge = subst_seq(&subst(&subst(&cap(0xA8332), b"%1N5", &t(&self.pref(*defendant, 1, 5))), b"%3N5", &t(&self.pref(*plaintiff, 3, 5))), b"%s", &[t(self.loc(*loc)), word]);
                    let bench = subst_seq(&cap(0xA83A3), b"%1N3", &judges.map(|j| t(&self.pref(j, 1, 3))));
                    self.popups.push_back(Popup::Scene { pic: 0xC1, boxes: vec![([20, 20, 600, 120], charge), ([20, 20, 600, 160], bench)] });
                    let male = |p: u8| self.st.persons[p as usize].gender() == 0;
                    let figures = vec![
                        (if male(judges[0]) { 0xE9 } else { 0xEA }, 126, 162),
                        (0xED, 60, 162),
                        (0xEE, 189, 162),
                        (if male(*defendant) { 0xE5 } else { 0xE6 }, 387, 223),
                        (if male(*plaintiff) { 0xE7 } else { 0xE8 }, 235, 306),
                    ];
                    let mut boxes = vec![];
                    let money = ev.iter().find_map(|e| if let SimEvent::TrialMoney { invested, bribes } = e { Some((invested, bribes)) } else { None });
                    if let Some((invested, _)) = money {
                        // investments of the computer sides (rules-18 §3); humans answered the dialog
                        for &p in invested {
                            boxes.push(([20, 20, 600, 120], subst(&[b"$C".to_vec(), assets.text(0xAFCFF)].concat(), b"%1N1", &t(&self.pref(p, 1, 1)))));
                        }
                    }
                    if let Some(SimEvent::TrialCharge { evidence, groups, plea }) = ev.iter().find(|e| matches!(e, SimEvent::TrialCharge { .. })) {
                        // reading of the charge (rules-18 §4)
                        let (dg, pg) = (self.st.persons[*defendant as usize].gender() as u32, self.st.persons[*plaintiff as usize].gender() as u32);
                        let pv = if human(plaintiff) { 1 } else { 2 };
                        let b = [20, 20, 600, 120];
                        let tab = |a: u32, n: usize| assets.text_table((a, n));
                        boxes.push((b, [speech(222_900), assets.text(0x99C64)].concat()));
                        let reader = if human(plaintiff) { (901, subst(&assets.text(0x99C82), b"%v", b"")) } else { (902, subst(&assets.text(0x99CB9), b"%1N3", &t(&self.pref(*plaintiff, 1, 3)))) };
                        boxes.push((b, [speech(222_000 + reader.0), reader.1].concat()));
                        for &(g, tx, c) in groups {
                            let bits: Vec<u32> = (0..10).filter(|b| evidence >> (10 * g as u32 + b) & 1 != 0).collect();
                            let more = usize::from(bits.len() > 1);
                            let conn = if g == groups[0].0 { 0 } else { 1 + c as usize };
                            let kind = tab(0xB5C84, 3).get(g as usize).cloned().unwrap_or_default();
                            let law = subst(&tab(0xB5C7C, 2).get(more).cloned().unwrap_or_default(), b"%s", &kind);
                            let word = tab(0xB5C64, 6).get(conn).cloned().unwrap_or_default();
                            let head = subst(&tab(0xB5C58, 3).get(tx as usize).cloned().unwrap_or_default(), b"%1N0", &t(&self.pref(*defendant, 1, 0)));
                            let head = subst_seq(&head, b"%s", &[word, law]);
                            boxes.push((b, [voice([0, 2, dg, 2], 907 - 2 * g as u32 + more as u32), head].concat()));
                            for bit in bits {
                                let n = 10 * g as u32 + bit;
                                boxes.push((b, [voice([pv, pg, 2, 2], n), tab(0xB5B5C, 30).get(n as usize).cloned().unwrap_or_default()].concat()));
                            }
                        }
                        // the plea of a computer defendant is spoken and shown (a human chose it in the dialog)
                        if !human(defendant) {
                            let plea_text = subst(&subst(&assets.text(0x99E7A), b"%1N1", &t(&self.pref(*defendant, 1, 1))), b"%s", &tab(0xB5C9C, 9).get(*plea as usize).cloned().unwrap_or_default());
                            boxes.push((b, [voice([2, dg, 2, 2], 30 + *plea as u32), plea_text].concat()));
                        }
                    }
                    if !ev.iter().any(|e| matches!(e, SimEvent::TrialTalk { .. })) {
                        boxes.push(([20, 20, 600, 120], assets.text(0xBB28C)));
                    }
                    if let Some(SimEvent::TrialTalk { witnesses, plea }) = ev.iter().find(|e| matches!(e, SimEvent::TrialTalk { .. })) {
                        // witnesses and pleas (rules-18 §6, §7), shown as captions without the columns and animated heads
                        let d = self.st.persons[*defendant as usize].gender() as usize;
                        let gold = |addr: u32| [b"$g".to_vec(), assets.text(addr)].concat();
                        let line = |tab: (u32, usize), i: usize| [b"$C$g".to_vec(), assets.text_table(tab).get(i).cloned().unwrap_or_default()].concat();
                        let b = [20, 20, 600, 120];
                        boxes.push((b, [speech(222_915), gold(0x968BA)].concat()));
                        // one popup per witness: the talking head (bank 0x18E + roll, 23 frames) on the outer side of its column
                        for &(side, v, k, head) in witnesses {
                            let (side, k) = (side as usize, k as usize);
                            if !boxes.is_empty() {
                                self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                            }
                            let mut with_head = figures.clone();
                            with_head.push((0x18E + u16::from(head), 10 + 556 * side as i32, 10));
                            let column = if side == 0 { [78, 10, 322, 160] } else { [240, 10, 322, 160] };
                            // no click: the head's 2.76 s, then the speech or 2.5 s (rules-18 §6)
                            let text = [voice([v as u32, 0, d as u32, 2], 39 + 8 * side as u32 + k as u32), b"$760T".to_vec(), line((0xB58E4, 34), d + 2 * k + 16 * side)].concat();
                            self.popups.push_back(Popup::Court { pic: 0xC6, figures: with_head, boxes: vec![(column, text)], anim: Some((0, 22)) });
                        }
                        let pv = if human(plaintiff) { 1 } else { 2 };
                        let (pg, dg) = (self.st.persons[*plaintiff as usize].gender() as u32, d as u32);
                        let r = |i: usize| plea[i] as usize;
                        boxes.push((b, [speech(222_916), gold(0x955FB)].concat()));
                        // each plea line plays the figures' speech frames (rules-18 §7: 52..67, 68..83, 84..99; defence 0..15, 16..31, 32..48)
                        let pro = [(56 + r(0), line((0xB5730, 14), 7 * d + r(0)), Some((52, 67))), (63 + r(1), line((0xB5768, 12), 6 * d + r(1)), Some((68, 83))), (69 + r(2), line((0xB5798, 4), r(2)), Some((84, 99))), (73, line((0xB57B8, 2), d), None)];
                        for (n, text, frames) in pro {
                            // no click: the frames' 2.4 s, then the speech or 2.5 s (rules-18 §7.1)
                            let hold = if frames.is_some() { b"$400T".to_vec() } else { b"$500T".to_vec() };
                            let spoken = (b, [voice([pv, pg, dg, 2], n as u32), hold, text].concat());
                            match frames {
                                Some(anim) => {
                                    if !boxes.is_empty() {
                                        self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                                    }
                                    self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: vec![spoken], anim: Some(anim) });
                                }
                                None => boxes.push(spoken),
                            }
                        }
                        boxes.push((b, [speech(222_917), gold(0xA15AC)].concat()));
                        let defence = [(74 + r(3), line((0xB6694, 3), r(3)), (0, 15)), (77 + r(4), line((0xB66AC, 4), d + 2 * r(4)), (16, 31)), (79 + r(5), line((0xB66BC, 4), d + 2 * r(5)), (32, 48))];
                        for (n, text, anim) in defence {
                            if !boxes.is_empty() {
                                self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: std::mem::take(&mut boxes), anim: None });
                            }
                            self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes: vec![(b, [voice([11, dg, dg, 2], n as u32), b"$400T".to_vec(), text].concat())], anim: Some(anim) });
                        }
                    }
                    if let Some((_, bribes)) = money {
                        // the bribes (rules-18 §8): 0xACD18 / 0xACD3E for a computer side, 0xACD81 / 0xACDBD for a human
                        for (s, &(p, x)) in bribes.iter().enumerate() {
                            let none = u32::from(x == 0);
                            let (n, addr) = if human(&p) { (922 + none, [0xACD81, 0xACDBD][none as usize]) } else { (918 + 2 * s as u32 + none, [0xACD18, 0xACD3E][none as usize]) };
                            boxes.push(([20, 20, 600, 120], subst(&[speech(222_000 + n), assets.text(addr)].concat(), b"%1N1", &t(&self.pref(p, 1, 1)))));
                        }
                    }
                    boxes.push(([20, 20, 600, 120], [speech(222_924), cap(0xA5EE2)].concat()));
                    for (j, &judge) in judges.iter().enumerate() {
                        if j > 0 && judges[..j].contains(&judge) {
                            continue;
                        }
                        // "stimmt für..." stays 2 s, no click (rules-18 §9 step 3)
                        boxes.push(([20, 20, 600, 120], subst(&[b"$0T".to_vec(), cap(0xA5F1D)].concat(), b"%1N3", &t(&self.pref(judge, 1, 3)))));
                        // verdict in the judge's voice (rules-16: 1 human, 12..14 computer judges, gender slot)
                        let who = &self.st.persons[judge as usize];
                        let v = if who.human() { 1 } else { 12 + j as u32 % 3 };
                        let said = voice([v, who.gender() as u32, 2, 2], if votes[j] { 80 } else { 81 });
                        // the verdict words sit at the seat's figure (rules-18 §9: 190x30 strips at (56,151), (0,184), (108,127))
                        let seat = [[56, 151, 190, 30], [0, 184, 190, 30], [108, 127, 190, 30]][j.min(2)];
                        boxes.push((seat, [said, cap(if votes[j] { 0xA5F44 } else { 0xA5F34 })].concat()));
                    }
                    self.popups.push_back(Popup::Court { pic: 0xC6, figures: figures.clone(), boxes, anim: None });
                    // the summary with the figures' verdict animation (rules-18 §9: frames 100..133, speech 84/85)
                    let convicted = votes.iter().filter(|&&v| v).count() < 2;
                    let (head, said) = if convicted { (0xA5F9E, 84) } else { (0xA5FC0, 85) };
                    let gj = self.st.persons[judges[0] as usize].gender() as u32;
                    let gd = self.st.persons[*defendant as usize].gender() as u32;
                    // no click: the frames' 3.4 s, then the speech or 2.5 s
                    let text = [voice([1, gj, gd, 2], said), b"$1400T".to_vec(), subst(&cap(head), b"%1N1", &t(&self.pref(*defendant, 1, 1)))].concat();
                    self.popups.push_back(Popup::Court { pic: 0xC6, figures, boxes: vec![([20, 20, 600, 120], text)], anim: Some((100, 133)) });
                }
            }
            // trial costs (rules-18 §11), over the court picture: who pays, then the insurance
            SimEvent::TrialCosts { plaintiff, defendant, judges, payer, amount, insured }
                if [*plaintiff, *defendant].iter().chain(judges.iter()).any(|&p| self.st.persons[p as usize].human()) =>
            {
                let cap = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                let who = t(&self.pref(*payer, 1, 1));
                let g = self.st.persons[*payer as usize].gender() as u32;
                let paid = subst(&subst(&cap(0xAFDCE), b"%d", &t(&dotted(amount))), b"%1N1", &who);
                let mut boxes = vec![([20, 20, 600, 160], [voice([0, 2, g, 2], 925 + u32::from(payer == defendant)), paid].concat())];
                if *insured {
                    boxes.push(([20, 20, 600, 120], [speech(222_927), subst(&cap(0xAFE07), b"%1N1", &who)].concat()));
                }
                self.popups.push_back(Popup::Court { pic: 0xC6, figures: vec![], boxes, anim: None });
            }
            // a new branch (rules-16: speech 0227900 + city, message box (140, 160, 360, 160))
            SimEvent::BranchBought { prop, .. } if self.st.persons[self.st.props[*prop as usize].owner() as usize].human() => {
                let loc = self.st.props[*prop as usize].loc();
                let text = subst(&assets.text(0xBE548), b"%s", &t(self.loc(loc)));
                self.popups.push_back(Form::new(&[speech(227_900 + u32::from(loc)), text].concat()).popup(assets, 140, 360, None));
            }
            // title award (rules-19 §3, rules-03 §2.1): the charter comes before the bill
            SimEvent::Title { person, title, city, song, awarder } if self.st.persons[*person as usize].human() => {
                let pi = *person as usize;
                let pr = &self.st.persons[pi];
                let city = *city;
                self.award_song = *song;
                // the authority is picked by the sim (rules-41 §1)
                let awarder = if *awarder == 0xFF { *person } else { *awarder };
                let a = match *title { 1 => 0, 2 => 1, 3 | 4 => 2, _ => 3 };
                let name = t(&self.tables.titles[pr.gender() as usize % 2].get(*title as usize).cloned().unwrap_or_default());
                let emperor = self.st.heap.find(1, 0xC0, mad_sim::heap::ANY).map_or(0, |i| self.st.heap.recs[i][4] as usize);
                let emperor = assets.text_table((0xB707C, 5)).get(emperor).cloned().unwrap_or_default();
                let (me, who) = (*person, awarder);
                let pf = |p: u8, k: u8, n: u8| t(&self.pref(p, k, n));
                let base = assets.text([0xA914C, 0xA921C, 0xA9298, 0xA9315][a]);
                let src = match a {
                    0 => {
                        let s = subst_seq(&base, b"%s", &[t(self.loc(city)), name]);
                        subst(&subst(&subst(&s, b"%1N1", &pf(me, 1, 1)), b"%1N0", &pf(who, 1, 0)), b"%1N4", &pf(who, 1, 4))
                    }
                    1 | 2 => {
                        let s = subst(&base, b"%s", &name);
                        let s = subst(&subst(&subst(&s, b"%1N5", &pf(who, 1, 5)), b"%1N0", &pf(me, 1, 0)), b"%4N1", &pf(me, 4, 1));
                        subst(&subst(&s, b"%1N2", &pf(who, 1, 2)), b"%1N4", &pf(who, 1, 4))
                    }
                    _ => subst(&subst_seq(&base, b"%s", &[emperor.clone(), name, emperor]), b"%1N2", &pf(me, 1, 2)),
                };
                // the county and principality office pages follow in the same window (rules-27 §1)
                let extra = match *title {
                    3 => Some(subst(&subst(&assets.text(0xBD1A8), b"%1N1", &pf(me, 1, 1)), b"%o", &t(self.loc(mad_sim::economy::COUNTY[city as usize % 10])))),
                    6 => Some(subst(&assets.text(0xBD298), b"%1N1", &pf(me, 1, 1))),
                    _ => None,
                };
                self.popups.insert(n0.min(self.popups.len()), Popup::Award(src));
                if let Some(x) = extra {
                    self.popups.insert((n0 + 1).min(self.popups.len()), Popup::Award(x));
                }
            }
            // trade certificate II / III (rules-19 §3, 0x494F0): the charter of the city council or the county government
            SimEvent::Certificate { person, level } if matches!(*level, 1 | 2) && self.st.persons[*person as usize].human() => {
                let pi = *person as usize;
                let city = self.st.props_of(pi, mad_sim::state::KIND_BRANCH).next().map_or(self.st.persons[pi].loc(), |b| self.st.props[b].loc()) as usize % 10;
                // `level` is the new +0x05: 1 = certificate II, 2 = III (rules-27 §2)
                let (base, place, who) = if *level == 1 {
                    (assets.text(0xA93EF), self.loc(city as u8), t(&self.pref(*person, 3, 1)))
                } else {
                    (assets.text(0xA94B9), self.loc(mad_sim::economy::COUNTY[city]), t(&self.pref(*person, 1, 3)))
                };
                let src = subst(&subst(&subst(&base, b"%3N1", &who), b"%1N3", &who), b"%s", &t(place));
                // three lines back to back (rules-27 §2): the third names the office place
                let (l, place) = (12 * (u32::from(*level) - 1), if *level == 1 { city as u32 } else { u32::from(mad_sim::economy::COUNTY[city]) });
                let said = [speech(224_900 + l), speech(224_901 + l), speech(224_902 + place + 2 * u32::from(place >= 10))].concat();
                let pop = Popup::Award([said, src].concat());
                // at a turn start it follows the Erträge window (rules-55 §10)
                if start.is_some_and(|s| i > s) {
                    *cert = Some(pop);
                } else {
                    self.popups.insert(n0.min(self.popups.len()), pop);
                }
            }
            // the herald (rules-12 §3.6): centred heading and the call, at the top of the year-end window
            SimEvent::ManoeuvrePic { pic } => self.mv_pic = *pic,
            SimEvent::PrivCost { cost, .. } => self.priv_cost = *cost,
            SimEvent::Song { song, mode } => self.room_song = Some((*song, *mode)),
            SimEvent::IndulgenceCity { city } => self.ablass_city = *city,
            SimEvent::ApplyRivals(t) => self.apply_rivals = t.clone(),
            SimEvent::Notice { text } => self.popups.push_back(Form::new(&assets.text(*text)).popup(assets, 100, 440, None)),
            SimEvent::Scores { tax, tithe } => self.scores_tt = (*tax, *tithe),
            SimEvent::Herald { song } => {
                self.herald_song = Some(*song);
                self.popups.push_back(Popup::Chronicle(assets.text(0xC19D0)));
            }
            // the cradle (rules-19 §2.1): announcement text of the parent's gender, spoken, then the name dialog
            SimEvent::ChildBorn { parent, slot, female, cry } if self.st.persons[*parent as usize].human() => {
                let g = self.st.persons[*parent as usize].gender() as u32;
                let sex = assets.text_table((0xB7124, 2)).get(usize::from(*female)).cloned().unwrap_or_default();
                let text = subst_seq(&subst(&assets.text_table((0xB711C, 2))[g as usize], b"%1N1", &t(&self.pref(*parent, 1, 1))), b"%s", &[sex]);
                self.cradles.push(Cradle { slot: *slot, said: [speech(226_900 + 2 * g + u32::from(*female)), text].concat(), cry: *cry });
                self.entry.max = 20;
                self.open(assets, Menu::Naming(*slot));
            }
            // church wedding (rules-15 §7.1): portal, priest, vows and the feast verdict came with the questions

            // a computer canon forbids it (step 5); a human canon's veto was told with its answer
            SimEvent::Vetoed { person, target, canon } if self.st.persons[*person as usize].human() => {
                self.church_intro(assets, *person, *target);
                if !self.st.persons[*canon as usize].human() {
                    let c = |addr: u32| [b"$C".to_vec(), assets.text(addr)].concat();
                    self.popups.push_back(Popup::Scene { pic: 0xBE, boxes: vec![([20, 180, 600, 120], subst(&c(0x9D2C8), b"%1N5", &t(&self.pref(*canon, 1, 5)))), ([20, 180, 600, 120], c(0x9D32A))] });
                }
            }
            _ => {}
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
            // EXE 0xC08EC; the income belongs to the player whose turn starts
            OfficeIncome { amount } => plain(&subst(&subst(&assets.text(0xC08EC), b"%1N4", &t(&self.rank(self.me()?))), b"%d", &t(&dotted(amount)))),
            // EXE 0xC1ED4 / 0xC1F30 / 0xC1F7C (rules-32 #17, rules-40 §27)
            PrivilegeIncome { person, kind, amount } => {
                let src = assets.text([0xC1ED4, 0xC1F30, 0xC1F7C][(*kind as usize).min(2)]);
                let src = subst(&subst(&subst(&src, b"%1N1", &t(&self.pref(*person, 1, 1))), b"%1N4", &t(&self.rank(*person as usize))), b"%d", &t(&dotted(amount)));
                plain(&src)
            }
            // the charter scene; titles are awarded to humans only (rules-03 §2.1)
            Title { .. } => return None,
            // election screens as report text (rules-12 §3.7): candidates, the computer electors' votes, the result
            NextElections(_) => return None,
            Election { loc, seat, candidates, votes, winner, kind, rivals, privileged, .. } => {
                let o = match *loc { 0..=9 => *seat as u32, 10..=12 => *seat as u32 + 10, _ => *seat as u32 + 23 };
                let g = (self.st.persons[*winner as usize].gender() & 1) as usize;
                let noun = t(&self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o }));
                let office_name = t(assets.name_table((0xB4378, 34)).get(o as usize).map_or("", String::as_str));
                let head = subst(&subst_seq(&assets.text(0xC17C8), b"%s", &[office_name]), b"%o", &t(self.loc(*loc)));
                // without an election (kinds 2, 3) only the result line on line 8 of the place picture (rules-15 §3.4
                // step 6, rules-44 §3)
                let mut parts = if *kind >= 2 { vec![] } else { vec![plain(&head)] };
                let candidates: &[u8] = if *kind >= 2 { &[] } else { candidates };
                for (k, &c) in candidates.iter().enumerate() {
                    // 0xC17F8, or 0xC1818 for some human's rival: "%1N0, %2N0 %f"
                    let s = match rivals.get(k).copied().filter(|&r| r != 0xFF) {
                        Some(r) => subst(&subst(&assets.text(0xC1818), b"%2N0", &t(&self.pref(r, 2, 0))), b"%f", &t(&self.gegenspieler(c))),
                        None => subst(&assets.text(0xC17F8), b"%1N4", &t(&self.rank(c as usize))),
                    };
                    // `%m` is the coin marker (args 0x90, 0x73), not drawn in the caption box
                    parts.push(plain(&subst(&subst(&s, b"%m", b""), b"%1N0", &t(&self.pref(c, 1, 0)))));
                }
                // the privileged candidate shuts the others out (0xC183C with x, x, x: rank, name, sein/ihr)
                if *privileged {
                    let x = *winner;
                    let q = if self.st.persons[x as usize].gender() & 1 == 1 { "ihr" } else { "sein" };
                    let s = subst(&subst(&assets.text(0xC183C), b"%1N4", &t(&self.rank(x as usize))), b"%1N1", &t(&self.pref(x, 1, 1)));
                    parts.push(plain(&subst(&s, b"%q", q.as_bytes())));
                }
                for &(e, c) in votes.iter().filter(|_| *kind != 3) {
                    if !self.st.persons[e as usize].human() {
                        // 0xC190C "%1N3 stimmt für..." (e), then 0xC1928 "%4N0!" (c)
                        let a = plain(&subst(&assets.text(0xC190C), b"%1N3", &t(&self.pref(e, 1, 3))));
                        parts.push(format!("{a} {}", plain(&subst(&assets.text(0xC1928), b"%4N0", &t(&self.pref(c, 4, 0))))));
                    }
                }
                let wr = candidates.iter().position(|c| c == winner).and_then(|k| rivals.get(k)).copied().unwrap_or(0xFF);
                let result = match kind {
                    0 => subst_seq(&subst(&assets.text(0xC1934), b"%1F", &t(&self.fpair(*winner, wr, 1))), b"%s", std::slice::from_ref(&noun)),
                    1 => subst(&assets.text(0xC1954), b"%2F", &t(&self.fpair(*winner, wr, 2))),
                    2 => subst_seq(&subst(&assets.text(0xC1998), b"%1F", &t(&self.fpair(*winner, wr, 1))), b"%s", std::slice::from_ref(&noun)),
                    _ => subst_seq(&subst(&assets.text(0xC1978), b"%1F", &t(&self.fpair(*winner, wr, 1))), b"%s", std::slice::from_ref(&noun)),
                };
                parts.push(plain(&subst(&result, b"%o", &t(self.loc(*loc)))));
                parts.join("\n")
            }
            // appointments are told by the election lines (human involved) or not at all
            Appointed { .. } => return None,
            // told by the gravestone and notary scenes
            Died { .. } => return None,
            // EXE 0xBB3BC, the yearly fine of a sentence
            // only the human's record pass charges (rules-04b §3.6)
            Fine { amount, .. } => plain(&subst(&assets.text(0xBB3BC), b"%d", &t(&dotted(amount)))),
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
            // no EXE text is known for these, or they only mark progress: not listed
            // card game reveal and outcome (rules-13 §2.11: EXE 0xA2938, 0xA2977, 0xA29AA, 0xA29D7; a win is announced by the rematch question)
            Cards { mine, theirs, x } => {
                let me = self.me().map_or(0, |h| h as u8);
                let s = subst(&subst_seq(&assets.text(0xA2938), b"%1N0", &[t(&self.pref(me, 1, 0)), t(&self.pref(*x, 1, 0))]), b"%d", b"#");
                let s = plain(&s).replacen('#', &mine.to_string(), 1).replacen('#', &theirs.to_string(), 1);
                let tail = if *mine > 21 && *theirs > 21 {
                    plain(&assets.text(0xA2977))
                } else if mine == theirs {
                    plain(&assets.text(0xA29AA))
                } else if *theirs <= 21 && (*mine > 21 || mine < theirs) {
                    plain(&assets.text(0xA29D7))
                } else {
                    String::new()
                };
                format!("{s} {tail}").trim().to_string()
            }
            // sub-plot messages with values (rules-13 §2.1, §2.7, §2.15, §2.16)
            PlotNote { kind, id, a, b, c } => {
                let tx = |addr: u32| assets.text(addr);
                let two = |addr: u32, n: i32| assets.name_table((addr, 2)).get((n != 0) as usize).cloned().unwrap_or_default();
                let nt = |addr: u32, n: usize, i: i32| t(assets.name_table((addr, n)).get(i.max(0) as usize % n).map_or("", String::as_str));
                let raw = |addr: u32, n: usize, i: i32| assets.text_table((addr, n)).get(i.max(0) as usize % n).cloned().unwrap_or_default();
                let p = |x: i32, k: u8, n: u8| t(&self.pref(x as u8, k, n));
                let src = match (*kind, *id) {
                    // answers and follow-ups (rules-13 §2): fixed texts
                    (32, 1) => tx(0xA468F),
                    (32, 2) => tx(0xA46FC),
                    (32, 3) => tx(0xA5332),
                    (32, 4) => tx(0xAA202),
                    (32, 5) => tx(0xAA580), // "hr erklärt": the EXE string lacks the I
                    (32, 6) => tx(0xAA5E4),
                    (33, 3) => tx(0x9CB84),
                    (33, 4) => tx(0x9CE87),
                    (34, 5) => tx(0xAA6AC),
                    (34, 6) => tx(0xAA7E7),
                    (34, 7) => tx(0xAA880),
                    (36, 3) => tx(0x9FF6F),
                    (36, 4) => tx(0x9FFCD),
                    (36, 5) => tx(0xAF85A),
                    (37, 3) => tx(0x94BF3),
                    (37, 4) => tx(0x94BA7),
                    (38, 4) => tx(0x88A5E),
                    (38, 5) => tx(0x88AA7),
                    (38, 7) => tx(0xA106D),
                    (38, 8) => tx(0xA123C),
                    (38, 10) => tx(0xA1304),
                    (39, 1) => tx(0x88DB3),
                    (39, 2) => tx(0x88FD3),
                    (40, 1) => tx(0x973E3),
                    (40, 3) => tx(0xA6AA9),
                    (42, 3) => tx(0x9844B),
                    (42, 6) => tx(0xADF4B),
                    (44, 4) => tx(0xA6D83),
                    (46, 8) => tx(0xAE2AD),
                    (47, 2) => tx(0xA7785),
                    (48, 4) => tx(0xA901E),
                    (49, 4) => tx(0xA7AA1),
                    (49, 5) => tx(0xA7AE4),
                    (49, 6) => tx(0xA7C17),
                    (49, 7) => tx(0xA7C58),
                    // 0xABD7E: "%4S" (count, accusative noun 22 + u), then the description 0xB7180[u]
                    (32, 7) => {
                        let u = (*b).clamp(0, 2) as u32;
                        let noun: String = assets.text_id(if *a == 1 { 3 } else { 7 } * 107 + 22 + u).iter().filter_map(|&ch| crate::input::from_cp437(ch)).collect();
                        subst(&subst(&tx(0xABD7E), b"%4S", &t(&format!("{a} {noun}"))), b"%s", &raw(0xB7180, 3, *b))
                    }
                    (33, 5) => subst(&tx(0x9CEBF), b"%s", &nt(0xB596C, 32, *a)),
                    (33, 6) => subst(&subst(&tx(0xA3218), b"%d", &t(&dotted(a))), b"%s", &nt(0xB5530, 49, *b)),
                    // the notice 0xA619E: city, person x (0xFF none), destination
                    (34, 4) => subst_seq(&subst(&tx(0xA619E), b"%1N5", &p(*b, 1, 5)), b"%s", &[t(self.loc(*a as u8)), nt(0xB6C44, 7, *c)]),
                    (38, 3) => subst(&tx(0x88988), b"%s", &t(self.st.props.get(*a as usize).map_or("", |q| self.loc(q.loc())))),
                    (38, 6) => subst(&tx(0xA0FAC), b"%2N0", &p(*a, 2, 0)),
                    (38, 9) => subst(&tx(0xA12B2), b"%d", &t(&dotted(a))),
                    (38, 11) => subst_seq(&tx(0xA1341), b"%s", &[nt(0xB4FB8, 117, *a), nt(0xB6688, 2, *b), t(self.loc(*c as u8))]),
                    (38, 12) => subst_seq(&tx(0xA8A77), b"%s", &[nt(0xB6AA8, 10, *a), nt(0xB6410, 18, *b)]),
                    (39, 3) => subst(&tx(0x8906F), b"%d", &t(&dotted(a))),
                    (40, 2) => subst(&tx(0xA6855), b"%s", &nt(0xB5A0C, 9, *a)),
                    (40, 4) => subst(&tx(0xA6A23), b"%s", &nt(0xB5A30, 2, *a)),
                    (42, 0) => subst(&tx(0x894C4), b"%s", &nt(0xB5AE4, 30, *a)),
                    // 0x97480: seat, city, attendees + 10, title, greeting
                    (42, 1) => {
                        let s = subst_seq(&tx(0x97480), b"%s", &[nt(0xB5A6C, 3, a & 15), t(self.loc(((b >> 4) & 15) as u8 % 10)), nt(0xB4E98, 4, b & 15), nt(0xB5A78, 5, (a >> 4) & 15)]);
                        subst(&s, b"%d", &t(&dotted((a >> 8) + 10)))
                    }
                    // a sermon quote 0xB5AB8[q] and a reaction 0xB5A8C[r]
                    (42, 2) => [raw(0xB5AB8, 10, *a), raw(0xB5A8C, 11, *b)].concat(),
                    (42, 4) => subst(&tx(0xADD87), b"%s", &nt(0xB4E98, 4, *a)),
                    // the invitation (rules-46 §3): the next title, the clergy person J
                    (42, 5) => subst(&subst(&tx(0xADE02), b"%s", &nt(0xB4E98, 4, *a)), b"%1N3", &t(&self.pref(*b as u8, 1, 3))),
                    (43, 0) => subst(&tx(0xAF981), b"%1N1", &p(*a, 1, 1)),
                    (43, 1) => subst(&tx(0xA2841), b"%1N1", &p(*a, 1, 1)),
                    // the deal: 0xA289E, 0xA28BF when x took k > 0 cards, 0xA28D9
                    (43, 2) => {
                        let more = if *b > 0 { subst(&subst(&tx(0xA28BF), b"%1N1", &p(*a, 1, 1)), b"%d", &t(&dotted(b))) } else { vec![] };
                        [tx(0xA289E), more, subst(&tx(0xA28D9), b"%1N1", &p(*a, 1, 1))].concat()
                    }
                    (43, 3) => subst(&tx(0xA2ACB), b"%1N0", &p(*a, 1, 0)),
                    (44, 5) => subst(&tx(0xA6E13), b"%4N1", &p(*a, 4, 1)),
                    (45, 3) => subst(&tx(0xAAFC0), b"%3N1", &p(*a, 3, 1)),
                    (45, 4) => subst(&tx(0xAAFE7), b"%3N1", &p(*a, 3, 1)),
                    (45, 5) => subst(&tx(0xA564F), b"%d", &t(&dotted(a))),
                    (46, 5) => subst(&tx(0xAB16C), b"%1N5", &p(*a, 1, 5)),
                    (46, 6) => subst(&tx(0xAB199), b"%s", &t(self.loc(10 + (*a as u8 & 3)))),
                    (46, 7) => subst(&tx(0xAE143), b"%3N1", &p(*a, 3, 1)),
                    // 0xA77F6: years, quantity, good, city
                    (47, 3) => {
                        let s = subst(&subst(&tx(0xA77F6), b"%w", &t(&a.to_string())), b"%d", &t(&dotted(b)));
                        subst_seq(&s, b"%s", &[t(self.good((c & 255) as u8)), t(self.loc((c >> 8) as u8))])
                    }
                    // contest entry (rules-13 §3.1): 0x9A3FA not entered, 0x9A437 entered
                    (4, i) => subst(&tx(if i == 0 { 0x9A3FA } else { 0x9A437 }), b"%1N1", &p(*a, 1, 1)),
                    (32, _) => subst(&tx(0xB3A1D), b"%d", &t(&dotted(a))),
                    (39, _) => {
                        // contract year, city, " " / " ein letztes Mal ", price, ".." / contract end
                        let s = subst_seq(&tx(0xAAD4A), b"%s", &[t(self.loc((b & 255) as u8)), t(&two(0xB701C, *c)), t(&two(0xB7024, *c))]);
                        subst(&subst(&s, b"%l", a.to_string().as_bytes()), b"%d", (b >> 8).to_string().as_bytes())
                    }
                    (36, _) => return None, // told by the concert scene
                    (45, band) => {
                        // 0xA8AB7 and the band texts 0xA8C17 / 0xA8D25 / 0xA8D99 (rules-13 §2.13)
                        let x = *a as u8;
                        let who = assets.name_table((0xB6E94, 2)).get((self.st.persons[x as usize].gender() & 1) as usize).cloned().unwrap_or_default();
                        let head = subst(&tx(0xA8AB7), b"%2N1", &t(&self.pref(x, 2, 1)));
                        let addr = [0xA8C17, 0xA8D25, 0xA8D99][(band as usize).min(2)];
                        let tail = subst(&subst(&subst(&tx(addr), b"%1N1", &t(&self.pref(x, 1, 1))), b"%3N1", &t(&self.pref(x, 3, 1))), b"%d", &t(&dotted(b)));
                        // the first %s of the head is the groom or bride, the second is the band text
                        subst_seq(&head, b"%s", &[t(&who), tail])
                    }
                    (38, 0) => {
                        // 0xA891C: camp, human, count (first name), place, losses (%3u of noun 32)
                        let me = self.me().map_or(0, |h| h as u8);
                        let camp = self.st.props.get(*a as usize).map_or(String::new(), |p| self.loc(p.loc()).to_string());
                        let count = assets.name_table((0xB4FB8, 117)).get(*b as usize % 117).cloned().unwrap_or_default();
                        let place = assets.name_table((0xB6E70, 3)).get(((c >> 8) & 15) as usize % 3).cloned().unwrap_or_default();
                        let lost = c & 255;
                        let word = |n: u32| assets.text_id(n).iter().filter_map(|&ch| crate::input::from_cp437(ch)).collect::<String>();
                        let lost_s = if lost == 1 { format!("{} {}", word(3 * 107 + 3), word(3 * 107 + 32)) } else { format!("{lost} {}", word(6 * 107 + 32)) };
                        let s = subst(&tx(0xA891C), b"%1N0", &t(&self.pref(me, 1, 0)));
                        subst(&subst_seq(&s, b"%s", &[t(&camp), t(&count), t(&place)]), b"%3u", &t(&lost_s))
                    }
                    (38, 2) => {
                        // arrested (0x886EA) or fled (0x888CD), the fine is gone either way
                        subst(&tx(if *a == 0 { 0x886EA } else { 0x888CD }), b"%d", &t(&dotted(*b)))
                    }
                    (38, _) => {
                        let mut s = Vec::new();
                        for (q, g) in [(*a, 11u8), (*b, 12), (*c, 13)] {
                            s.extend(subst(&subst(&tx(0xA8A6F), b"%d", &t(&dotted(q))), b"%s", &t(self.good(g))));
                        }
                        s
                    }
                    (37, w) => {
                        // wager result (rules-13 §2.5): the claim's outcome, the stake's outcome
                        let win = (*a & 1) as usize;
                        let (b5, b6) = ((*b & 255) as u8, ((*b >> 8) & 255) as u8);
                        let pick = |addrs: [u32; 2]| tx(addrs[win]);
                        let mut out = match w {
                            0 => subst_seq(&tx(0x881AF), b"%s", &[t(self.good(b6)), t(self.loc(b5)), t(&assets.name_table((0xB4BA0, 2)).get(win).cloned().unwrap_or_default())]),
                            1 => {
                                let tav = assets.name_table((0xB5AE4, 30)).get(b6 as usize % 30).cloned().unwrap_or_default();
                                [subst(&tx(0x881F2), b"%s", &t(&tav)), pick([0x8826B, 0x882D0])].concat()
                            }
                            _ => {
                                let city = ((b5 as i32 + (1 - win as i32) * (1 + (*a >> 1))) % 10) as u8;
                                let disc = assets.name_table((0xB5668, 8)).get(b6 as usize % 8).cloned().unwrap_or_default();
                                [subst_seq(&tx(0x88334), b"%s", &[t(&disc), t(self.loc(city))]), pick([0x8835B, 0x883EE])].concat()
                            }
                        };
                        out.extend(subst(&pick([0x88459, 0x884AB]), b"%d", &t(&dotted(c))));
                        out
                    }
                    (46, i) => match i {
                        0 => subst(&tx(0xAB060), b"%s", &t(self.loc(*a as u8))),
                        4 => tx(0xAB0CE),
                        1 => subst(&subst(&tx(0xAE1D9), b"%s", &t(assets.name_table((0xB4B3C, 7)).get(*a as usize % 7).map_or("", String::as_str))), b"%3N1", &t(&self.pref(*b as u8, 3, 1))),
                        2 => subst(&subst(&tx(0xAE22F), b"%3N1", &t(&self.pref(*a as u8, 3, 1))), b"%s", &t(self.loc(*b as u8))),
                        _ => {
                            // 0xAE2E1: "%3E" = Euren n Söldnern (dative plural row, noun 33)
                            let word = |n: u32| assets.text_id(n).iter().filter_map(|&c| crate::input::from_cp437(c)).collect::<String>();
                            let sold = format!("{} {a} {}", word(6 * 107 + 6), word(6 * 107 + 33));
                            let reward = 100 * a + 50 * b;
                            let mut s = subst(&tx(0xAE2E1), b"%3E", &t(&sold));
                            s = subst(&s, b"%3N1", &t(&self.pref((c & 255) as u8, 3, 1)));
                            s = subst_seq(&s, b"%d", &[t(&dotted(b)), t(&dotted(reward))]);
                            let new_city = c >> 8;
                            let tail = assets.name_table((0xB72C0, 2)).get((new_city != 0) as usize).cloned().unwrap_or_default();
                            let tail = if new_city != 0 { tail.replace("%s", self.loc((new_city - 1) as u8)) } else { String::new() };
                            subst(&s, b"%s", &t(&tail))
                        }
                    },
                    (34, i) => {
                        let dest = t(assets.name_table((0xB6C44, 7)).get(*a as usize % 7).map_or("", String::as_str));
                        let city = t(self.loc(*b as u8));
                        match i {
                            0 => subst_seq(&tx(0xAD8F6), b"%s", &[dest, city]),
                            1 => subst(&subst_seq(&tx(0xADA51), b"%s", &[dest, city]), b"%d", &t(&dotted(c))),
                            2 => subst(&tx(0xAD761), b"%s", &city), // the original passes no argument here [C quirk]
                            _ => subst(&tx(0xB3AB6), b"%s", &dest),
                        }
                    }
                    (33, i) => {
                        let book = t(assets.name_table((0xB5530, 49)).get(if i == 0 { *b } else { *a } as usize % 49).map_or("", String::as_str));
                        match i {
                            0 => subst(&subst_seq(&tx(0xAF54A), b"%s", &[book]), b"%d", &t(&dotted(a))),
                            1 => subst(&subst_seq(&tx(0xAF639), b"%s", &[book]), b"%d", &t(&dotted(b))),
                            _ => subst_seq(&subst_seq(&tx(0xB3A56), b"%s", &[book]), b"%d", &[t(&dotted(b)), t(&dotted(c))]),
                        }
                    }
                    // the bribe: nobody to ask, refused, accepted
                    (49, 1) => tx(0xA5B20),
                    (49, 2) => subst(&tx(0xA5902), b"%1N1", &t(&self.pref(*a as u8, 1, 1))),
                    (49, 3) => subst(&tx(0xA59AA), b"%1N1", &t(&self.pref(*a as u8, 1, 1))),
                    (49, _) => subst(&subst_seq(&tx(0xA56C6), b"%w", &[a.to_string().into_bytes(), b.to_string().into_bytes()]), b"%d", &t(&dotted(c))),
                    (40, _) => subst(&subst(&tx(0xB3B09), b"%s", &t(self.good(*a as u8))), b"%d", &t(&dotted(b))),
                    (44, 0) => subst(&tx(0xAF9F7), b"%4N5", &t(&self.pref(*a as u8, 4, 5))),
                    (44, 1) => {
                        // 0xAFA46 "%4N1, vormals %s in %s": office noun by the target's gender, location of the office
                        let g = (self.st.persons[*a as usize].gender() & 1) as usize;
                        let o = match *b { 0..=9 => *c as u32, 10..=12 => *c as u32 + 10, _ => *c as u32 + 23 };
                        let noun = self.assets_text_id(if g == 1 { 1407 + o } else { 72 + o });
                        subst_seq(&subst(&tx(0xAFA46), b"%4N1", &t(&self.pref(*a as u8, 4, 1))), b"%s", &[t(&noun), t(self.loc(*b as u8))])
                    }
                    (44, 2) => subst(&subst(&tx(0xAFB50), b"%d", &t(&dotted(b))), b"%3N1", &t(&self.pref(*a as u8, 3, 1))),
                    (44, _) => subst(&tx(0xAFAA1), b"%2N1", &t(&self.pref(*a as u8, 2, 1))),
                    (47, 0) => subst(&subst_seq(&tx(0xAC911), b"%s", &[t(self.good(*a as u8)), t(self.loc(*b as u8))]), b"%d", &t(&dotted(c))),
                    (47, _) => subst(&subst(&tx(0xAC85B), b"%d", &t(&dotted(a))), b"%s", &t(&two(0xB71B0, *c))),
                    (48, 0) => subst(&subst(&tx(0xAFC7E), b"%4u", &t(&if *a == 1 { "einen Karren".to_string() } else { format!("{a} Karren") })), b"%s", &t(self.loc(*b as u8))),
                    (48, 1) => subst(&subst(&subst(&tx(0xAFBDB), b"%s", &t(self.loc(*b as u8))), b"%4E", &t(&self.transporters(assets, 4, *a as u8, 0))), b"%d", &t(&dotted(c))),
                    (48, 2) => subst(&subst(&tx(0xACABD), b"%s", &t(self.loc(*b as u8))), b"%4E", &t(&self.transporters(assets, 4, *a as u8, 0))),
                    _ => {
                        let s = subst(&subst(&tx(0xAC9ED), b"%d", &t(&dotted(a))), b"%4E", &t(&self.transporters(assets, 4, (b & 255) as u8, 0)));
                        subst_seq(&s, b"%s", &[t(self.loc((b >> 8) as u8)), t(&two(0xB71C0, *c))])
                    }
                };
                plain(&src)
            }
            // plain sub-plot messages without arguments (rules-13 §2): start / end texts; progress markers stay hidden
            SubPlot { kind, step, .. } => {
                let addr = match (*kind, *step) {
                    (32, 0xFF) => 0xA5386,
                    (40, 0xFF) => 0x97450,
                    (41, 0xFF) => 0xAC7F5,
                    (41, 0) => 0xB3BC3,
                    (42, 0xFF) => 0x8957E,
                    (42, 0) => 0xB3C1E,
                    (46, 0xFF) => 0xAE16E,
                    (48, 0xFF) => 0xA9073,
                    _ => return None,
                };
                plain(&assets.text(addr))
            }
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
            // contest announced or cancelled (EXE 0x9A45D, 0xBA8D4)
            ContestStart { city, judge, cancelled } => {
                if *cancelled {
                    plain(&assets.text(0xBA8D4))
                } else {
                    plain(&subst(&subst(&assets.text(0x9A45D), b"%s", &t(self.loc(*city))), b"%1N5", &t(&self.pref(*judge, 1, 5))))
                }
            }
            // newspaper contest result (rules-13 §3.2): opening, per discipline the places (third first), closing
            Contest { good, fee, winners, city, judge, first, last, .. } => {
                let mut out: Vec<String> = vec![];
                if *first {
                    out.push(plain(&subst(&subst(&assets.text(0xA7D49), b"%s", &t(self.loc(*city))), b"%1N1", &t(&self.pref(*judge, 1, 1)))));
                }
                let superl = Self::superlative(assets, *good);
                let head = |addr: u32| subst_seq(&assets.text(addr), b"%s", &[t(&superl), t(self.good(*good))]);
                if winners.is_empty() {
                    out.push(plain(&head(0xA7FC4)));
                } else {
                    out.push(plain(&head(0xA7E39)));
                    for (k, &p) in winners.iter().enumerate().rev() {
                        let addr = [0xA7E86_u32, 0xA7EEC, 0xA7F40][k];
                        let pat: &[u8] = if k == 1 { b"%4N1" } else { b"%1N1" };
                        let form = if k == 1 { 4 } else { 1 };
                        out.push(plain(&subst(&subst(&assets.text(addr), pat, &t(&self.pref(p, form, 1))), b"%d", ([4, 3, 2][k] * fee).to_string().as_bytes())));
                    }
                }
                if *last {
                    out.push(plain(&assets.text(0xA7F8E)));
                }
                out.join(" ")
            }
            // castle toll income (EXE 0xC0934 / 0xC09AC, rules-12 §3.3): castle, gross, county share, county
            CastleIncome { castle, gross, share, vogt, vogt_by, .. } => {
                let k = *castle as u32;
                let loc = |l: u32| t(self.loc(l as u8));
                let mut src = subst_seq(&assets.text(0xC0934), b"%o", &[loc(14 + k), loc(10 + k)]);
                src = subst_seq(&src, b"%d", &[t(&dotted(gross)), t(&dotted(share))]);
                if *vogt_by != 0xFF {
                    src.extend(subst(&subst(&assets.text(0xC09AC), b"%1N3", &t(&self.pref(*vogt_by, 1, 3))), b"%d", &t(&dotted(vogt))));
                }
                plain(&src)
            }
            // EXE 0xC1D14 (rules-12 §3.3): a human Vogt's share of a computer-owned castle's toll
            VogtToll { vogt, amount, castle } => {
                let src = subst(&subst(&assets.text(0xC1D14), b"%1N3", &t(&self.pref(*vogt, 1, 3))), b"%o", &t(self.loc(14 + *castle)));
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // EXE 0xC1060 (rules-12 §3.4)
            LoanDue { lender, amount } => {
                let who = t(&self.pref(*lender, 1, 3));
                let poss: &[u8] = if self.st.persons[*lender as usize].gender() == 0 { b"sein" } else { b"ihr" };
                let src = subst(&subst(&assets.text(0xC1060), b"%1N3", &who), b"%qen", &[poss, b"en"].concat());
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // sabotage in the year-end report (EXE 0xC1A8C, 0xC1B28, text ids 3139, 3141; rules-12 §3.6)
            Sabotage { saboteur, target, kind, loc, damage, rival, .. } => {
                let (s, tg) = (*saboteur, *target);
                let d = damage.to_string().into_bytes();
                let src = match kind {
                    // the human target's rival (0xC1BB4 male target / 0xC1C54 female): (s, t, s, place, damage)
                    0 if *rival => {
                        let a = if self.st.persons[tg as usize].gender() & 1 == 1 { 0xC1C54 } else { 0xC1BB4 };
                        let src = subst(&subst(&assets.text(a), b"%3N3", &t(&self.pref(s, 3, 3))), b"%2N0", &t(&self.pref(tg, 2, 0)));
                        subst(&subst(&subst(&src, b"%f", &t(&self.gegenspieler(s))), b"%o", &t(self.loc(*loc))), b"%d", &d)
                    }
                    2 | 1 => subst(&subst(&subst(&subst(&assets.text(if *kind == 2 { 0xC1A8C } else { 0xC1B28 }), b"%2N0", &t(&self.pref(s, 2, 0))), b"%o", &t(self.loc(*loc))), b"%2N3", &t(&self.pref(tg, 2, 3))), b"%d", &d),
                    0 => subst(&subst(&subst(&subst(&assets.text_id(3139), b"%2N3", &t(&self.pref(s, 2, 3))), b"%2N0", &t(&self.pref(tg, 2, 0))), b"%o", &t(self.loc(*loc))), b"%d", &d),
                    _ => subst(&subst(&subst(&assets.text_id(3141), b"%2N0", &t(&self.pref(s, 2, 0))), b"%2N3", &t(&self.pref(tg, 2, 3))), b"%d", &d),
                };
                plain(&src)
            }
            // a human insults a computer person (rules-24 §1): box 0x9B789 with place, taunt and adverb
            Insulted { insulter, target, rolls: [taunt, _, adverb, place] } => {
                let tab = |a: u32, n: usize, k: u8| assets.text_table((a, n)).get(k as usize).cloned().unwrap_or_default();
                let s = subst(&subst(&assets.text(0x9B789), b"%4N0", &t(&self.pref(*target, 4, 0))), b"%1N0", &t(&self.pref(*insulter, 1, 0)));
                plain(&subst_seq(&s, b"%s", &[tab(0xB5EF8, 6, *place), tab(0xB5434, 12, *taunt), tab(0xB5F30, 8, *adverb)]))
            }
            // the gift reaction (rules-39 §7): 0x96657 "$Z$L%1N0 ist %s.$N$N" with a word of table 0xB5818, its half
            // line above and blank line below kept (live A/B 2026-11-22)
            GiftReaction { target, word } => {
                let w = assets.name_table((0xB5818, 15)).get(*word as usize).cloned().unwrap_or_default();
                raw_line(&subst(&subst(&assets.text(0x96657), b"%1N0", &t(&self.pref(*target, 1, 0))), b"%s", &t(&w)), None)
            }
            // prisoners (rules-38 §7): castle 0xC0E4C / camp 0xC0EDC when some joined, else 0xC0F28 / 0xC0F60, then the
            // ones that vanished (0xC0F90 / 0xC0FBC)
            Prisoners { person, prop, taken, joined } if self.st.persons[*person as usize].human() => {
                let castle = self.st.props[*prop as usize].kind() == mad_sim::state::KIND_CASTLE;
                let place = t(self.loc(self.st.props[*prop as usize].loc()));
                let mut s = match (*joined > 0, castle) {
                    (true, true) => subst(&subst(&assets.text(0xC0E4C), b"%o", &place), b"%4u", &Self::u_form(assets, *joined as i32, 42)),
                    (true, false) => subst(&subst(&assets.text(0xC0EDC), b"%4u", &Self::u_form(assets, *joined as i32, 42)), b"%o", &place),
                    (false, true) => subst(&assets.text(0xC0F28), b"%o", &place),
                    (false, false) => subst(&assets.text(0xC0F60), b"%o", &place),
                };
                match *taken as i32 - *joined as i32 {
                    0 => {}
                    1 => s.extend(assets.text(0xC0FBC)),
                    d => s.extend(subst(&assets.text(0xC0F90), b"%d", &t(&dotted(d)))),
                }
                plain(&s)
            }
            Prisoners { .. } => return None,
            // EXE 0xBAB68: the year the auction is held (the sim year is already the new one)
            ManoeuvrePic { .. } | PrivCost { .. } | Song { .. } | IndulgenceCity { .. } | ApplyRivals(_) | Scores { .. } | Notice { .. } => return None,
            Herald { .. } => return None, // its own page, with the EXE's layout
            AuctionAnnounced { years } => plain(&subst(&assets.text(0xBAB68), b"%l", (self.st.year as u32 + *years as u32).to_string().as_bytes())),
            // transport kinds (rules-12 §3.9): with = good, aux = (count, type), city = old destination, amount = new destination
            Fate { kind: k @ (56 | 61 | 62 | 63 | 66 | 67 | 68), amount, city, aux, with, .. } if *city != 0xFF => {
                let (good, dest, new) = (t(self.good(*with)), t(self.loc(*city)), t(self.loc(*amount as u8)));
                let src = match k {
                    56 => subst_seq(&assets.text_id(3320), b"%s", &[good, dest]),
                    61 => subst(&subst(&assets.text_id(3324), b"%4E", &t(&self.transporters(assets, 4, aux[0], aux[1]))), b"%s", &dest),
                    62 => subst_seq(&subst(&assets.text_id(3325), b"%4E", &t(&self.transporters(assets, 4, aux[0], aux[1]))), b"%s", &[dest, new]),
                    63 => subst(&assets.text_id(3326), b"%1u", &t(&self.transporters(assets, 5, 1, aux[1]))),
                    66 => subst_seq(&assets.text_id(3329), b"%s", &[good, dest]),
                    67 => subst_seq(&assets.text_id(3330), b"%s", &[dest, good]),
                    _ => subst_seq(&assets.text_id(3331), b"%s", &[dest, new]),
                };
                plain(&src)
            }
            // orphanage donation (21), candle fire (50), building subsidy (54)
            Fate { kind: k @ (21 | 50 | 54), amount, city, aux, .. } if *city != 0xFF => {
                let loc = t(self.loc(*city));
                match k {
                    21 => {
                        let county = t(self.loc((*city - 1) / 3 + 10));
                        plain(&subst_seq(&subst(&assets.text_id(3290), b"%d", &t(&dotted(amount))), b"%s", &[loc, county]))
                    }
                    50 => {
                        let colour = assets.text_id(3014 + aux[0] as u32 % 3);
                        let s = subst_seq(&assets.text_id(3013), b"%s", &[loc, colour]);
                        plain(&subst(&s, b"%d", &t(&dotted(amount))))
                    }
                    _ => {
                        let s = subst(&assets.text_id(3318), b"%2W", &t(&self.wform(assets, 2, u16::from_le_bytes(*aux))));
                        plain(&subst(&subst_seq(&s, b"%s", &[loc]), b"%d", &t(&dotted(amount))))
                    }
                }
            }
            // gambling win of transporters (65), worker bonuses (72, 73), aunt's inheritance (77)
            Fate { kind: k @ (65 | 72 | 73 | 77), amount, aux, .. } => {
                let amt = amount.to_string().into_bytes();
                match k {
                    65 => plain(&subst(&assets.text_id(3328), b"%4u", &Self::u_form(assets, aux[0] as i32, 19 + aux[1] as u32))),
                    72 => plain(&subst(&assets.text_id(3335), b"%d", &t(&dotted(aux[0])))),
                    73 => plain(&subst_seq(&assets.text_id(3336), b"%d", &[aux[0].to_string().into_bytes(), amt])),
                    _ => plain(&subst_seq(&assets.text_id(3340), b"%d", &[aux[0].to_string().into_bytes(), amt])),
                }
            }
            // residence kinds (rules-12 §3.9, %kW of §1.7): aux = residence word, with = fire variant of 78
            Fate { kind: k @ (29 | 53 | 78), amount, city, aux, with, .. } if *city != 0xFF => {
                let word = u16::from_le_bytes(*aux);
                let src = match k {
                    29 => subst(&assets.text_id(3296), b"%2W", &t(&self.wform(assets, 2, word))),
                    53 => subst(&subst(&subst(&assets.text_id(3317), b"%1W", &t(&self.wform(assets, 1, word))), b"%s", &t(self.loc(*city))), b"%d", &t(&dotted(amount))),
                    _ => {
                        let w = word & !0xE0;
                        if *with == 1 {
                            subst(&subst(&assets.text_id(3158), b"%2W", &t(&self.wform(assets, 2, w))), b"%o", &t(self.loc(*city)))
                        } else {
                            subst(&subst(&assets.text_id(3159), b"%4W", &t(&self.wform(assets, 4, w))), b"%o", &t(self.loc(*city)))
                        }
                    }
                };
                plain(&src)
            }
            // kinds with a second person (rules-12 §3.9)
            Fate { kind: k @ (4 | 24 | 32 | 47 | 51 | 57 | 75), amount, city, with, .. } if *with != 0xFF => {
                let x = *with;
                let male = self.st.persons[x as usize].gender() == 0;
                let word = |id: u32| assets.text_id(id);
                let src = match k {
                    4 => {
                        let s = subst(&assets.text_id(3274), b"%1N5", &t(&self.pref(x, 1, 5)));
                        let s = subst(&s, b"%4p", if male { b"sein Warenlager" } else { b"ihr Warenlager" });
                        subst(&s, b"%G", &t(&genitive(&self.first_name(x as usize))))
                    }
                    24 => {
                        let s = subst(&assets.text_id(2908), b"%3N5", &t(&self.pref(x, 3, 5)));
                        let desc = word(if male { 2909 } else { 2910 });
                        let poss = word(if male { 2911 } else { 2912 });
                        subst_seq(&s, b"%s", &[t(self.loc(self.st.persons[self.me().unwrap_or(0)].loc())), desc, poss])
                    }
                    32 => subst(&subst(&assets.text_id(3299), b"%3N5", &t(&self.pref(x, 3, 5))), b"%s", &t(self.loc(*city))),
                    47 => subst(&subst(&assets.text_id(3313), b"%3N5", &t(&self.pref(x, 3, 5))), b"%d", &t(&dotted(amount))),
                    51 => subst(&subst(&assets.text_id(3073), b"%4N5", &t(&self.pref(x, 4, 5))), b"%s", &word(if male { 3074 } else { 3075 })),
                    57 => subst(&subst(&assets.text_id(3076), b"%3N5", &t(&self.pref(x, 3, 5))), b"%s", &word(if male { 3077 } else { 3078 })),
                    _ => subst(&subst(&assets.text_id(3338), b"%3N5", &t(&self.pref(x, 3, 5))), b"%d", &t(&dotted(amount))),
                };
                plain(&src)
            }
            // owner of the other camp or castle (85, 86, 94, 95) and the carter who defects (64)
            Fate { kind: k @ (85 | 86 | 94 | 95), city, with, .. } if *with != 0xFF && *city != 0xFF => {
                let id = match k { 85 => 3347, 86 => 3348, 94 => 3356, _ => 3357 };
                let s = subst(&assets.text_id(id), b"%s", &t(self.loc(*city)));
                plain(&subst(&s, b"%3N5", &t(&self.pref(*with, 3, 5))))
            }
            Fate { kind: 64, amount, aux, .. } if *amount >= 0 && (*amount as usize) < self.st.persons.len() => {
                let s = subst(&assets.text_id(3327), b"%1u", &t(&self.transporters(assets, 5, 1, aux[1])));
                plain(&subst(&s, b"%3N5", &t(&self.pref(*amount as u8, 3, 5))))
            }
            // rescue of a woman (5), cheese toast (25), directors' course (35)
            Fate { kind: 5, city, aux, .. } if *city != 0xFF => {
                let a = subst(&assets.text_id(538), b"%s", &t(self.loc(*city)));
                format!("{} {}", plain(&a), plain(&assets.text_id(539 + aux[0] as u32 % 2)))
            }
            Fate { kind: 25, aux, .. } => plain(&subst(&subst(&assets.text_id(645), b"%b", aux[0].to_string().as_bytes()), b"%s", &assets.text_id(646 + aux[1] as u32 % 2))),
            Fate { kind: 35, amount, aux, .. } => {
                let tav = assets.name_table((0xB5AE4, 30)).get(aux[0] as usize).cloned().unwrap_or_default();
                let inner = subst(&assets.text_id(753 + aux[1] as u32 % 2), b"%s", &t(&tav));
                plain(&subst(&subst(&assets.text_id(752), b"%d", &t(&dotted(amount))), b"%s", &inner))
            }
            // robber captain and relic kinds (rules-12 §3.9): aux = (nickname, epithet) or (relic, -)
            Fate { kind: k @ (82 | 87 | 98 | 99), amount, city, aux, .. } if *city != 0xFF => {
                let loc = t(self.loc(*city));
                let nick = t(assets.name_table((0xB6AA8, 18)).get(aux[0] as usize).map_or("", String::as_str));
                let epi = t(assets.name_table((0xB6410, 10)).get(aux[1] as usize).map_or("", String::as_str));
                let src = match k {
                    82 => subst_seq(&assets.text_id(3344), b"%s", &[nick, epi, loc]),
                    87 => subst(&subst_seq(&assets.text_id(3349), b"%s", &[loc, nick, epi]), b"%d", &t(&dotted(amount))),
                    98 => subst_seq(&assets.text_id(2640), b"%s", &[loc, assets.text_id(2641 + aux[0] as u32 % 9)]),
                    _ => subst(&assets.text_id(if *city <= 16 { 3160 } else { 3161 }), b"%o", &loc),
                };
                plain(&src)
            }
            // tavern and book kinds (rules-12 §3.9): names from 0xB5AE4 (30 taverns) and 0xB5530 (49 books)
            Fate { kind: k @ (11 | 12 | 13 | 17 | 18 | 45 | 46), amount, city, aux, .. } if aux[0] != 0xFF => {
                let tavern = |i: u8| assets.name_table((0xB5AE4, 30)).get(i as usize).cloned().unwrap_or_default();
                let book = |i: u8| assets.name_table((0xB5530, 49)).get(i as usize).cloned().unwrap_or_default();
                let t_city = self.loc(*city).to_string();
                let (id, names) = match k {
                    11 => (3280, vec![tavern(aux[0])]),
                    12 => (3281, vec![tavern(aux[0])]),
                    13 => (3282, vec![tavern(aux[0])]),
                    17 => (3286, vec![book(aux[0]), t_city.clone()]),
                    18 => (3287, vec![book(aux[0]), t_city.clone()]),
                    45 => (3311, vec![book(aux[0]), self.good(aux[1]).to_string()]),
                    _ => (3312, vec![book(aux[0]), self.good(aux[1]).to_string()]),
                };
                let src = subst_seq(&assets.text_id(id), b"%s", &names.iter().map(|n| t(n)).collect::<Vec<_>>());
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // kinds 14 (sales contract) and 41 print nothing (rules-12 §3.9)
            Fate { kind: 14 | 41, .. } => return None,
            // illness (rules-12 §3.9, kind 19): one of the twelve ailments of 0xB683C
            Fate { kind: 19, aux, .. } => {
                let ill = assets.text_table((0xB683C, 12)).get(aux[0] as usize).cloned().unwrap_or_default();
                plain(&subst(&assets.text_id(3288), b"%s", &ill))
            }
            // fate events whose texts take only a city and/or an amount (text ids of rules-12 §3.9)
            Fate { kind, amount, city, .. } if FATE_IDS.iter().any(|f| f.0 == *kind) => {
                let id = FATE_IDS.iter().find(|f| f.0 == *kind).unwrap().1;
                let mut src = assets.text_id(id);
                if *city != 0xFF {
                    src = subst(&subst(&src, b"%s", &t(self.loc(*city))), b"%o", &t(self.loc(*city)));
                }
                let line = plain(&subst(&src, b"%d", &t(&dotted(amount))));
                // a place text without a drawn property: the original prints with a garbage index, ours nothing (rules-66 §7)
                if line.contains('%') {
                    eprintln!("fate {kind} without a place: {line}");
                    return None;
                }
                line
            }
            // gossip (ids 2401, 2408 + n) and the mistress/lover of a human (ids 2851, 2856), rules-12 §3.8
            Gossip { person, text } => plain(&subst(&subst(&assets.text_id(2401), b"%1N5", &t(&self.pref(*person, 1, 5))), b"%s", &assets.text_id(2408 + *text as u32))),
            MistressLeft { person } | MistressDemand { person, .. } => {
                let female = self.st.persons[*person as usize].gender() == 1;
                // "Eu%s %s": Euer Geliebter for a woman, Eure Mätresse for a man
                let (end, noun): (&[u8], &[u8]) = if female { (b"er", b"Geliebter") } else { (b"re", b"M\x84tresse") };
                let (id, amount) = match e { MistressDemand { amount, .. } => (2856, *amount), _ => (2851, 0) };
                let src = subst_seq(&assets.text_id(id), b"%s", &[end.to_vec(), noun.to_vec()]);
                plain(&subst(&src, b"%d", &t(&dotted(amount))))
            }
            // told on the auction hall (`Ask::AuctionLine`)
            AuctionSold { .. } => return None,
            // trial verdict (EXE 0xA5F9E/0xA5FC0 and the sentence texts 0xA802D..0xA81CC; rules-04b §3.5)
            Verdict { defendant, guilty, sentence, fine, office } => {
                let d = *defendant;
                let who = t(&self.pref(d, 1, 1));
                if !*guilty {
                    return Some(plain(&subst(&assets.text(0xA5FC0), b"%1N1", &who)));
                }
                let head = plain(&subst(&assets.text(0xA5F9E), b"%1N1", &who));
                let body = match sentence {
                    // rules-38 §9: the pillory is always 7 hours; the office lost is named as it was before the sentence
                    0 => subst(&subst(&assets.text(0xA802D), b"%1N1", &who), b"%w", b"7"),
                    5 => {
                        let o = self.office(office.0, office.1);
                        let rank = if o.is_empty() { "ohne Amt".to_string() } else { format!("{o} in {}", self.loc(office.0)) };
                        subst(&subst(&assets.text(0xA818A), b"%3N1", &t(&self.pref(d, 3, 1))), b"%1N4", &t(&rank))
                    }
                    1 => subst(&subst(&assets.text(0xA8060), b"%1N1", &who), b"%d", &t(&dotted(fine))),
                    2 => subst(&subst(&subst(&assets.text(0xA80A7), b"%1N1", &who), b"%w", b"3"), b"%d", (fine * 2 / 3).to_string().as_bytes()),
                    3 => {
                        let g = (self.st.persons[d as usize].gender() & 1) as usize;
                        let new = self.st.persons[d as usize].title() as usize;
                        let name = |i: usize| t(self.tables.titles[g].get(i.min(9)).map_or("", String::as_str));
                        let s = subst(&subst(&assets.text(0xA80FE), b"%3N1", &t(&self.pref(d, 3, 1))), b"%1N0", &t(&self.pref(d, 1, 0)));
                        subst_seq(&s, b"%s", &[name(new + 1), name(new)])
                    }
                    4 => subst(&assets.text(0xA8154), b"%1N1", &who),
                    6 => subst(&assets.text(0xA81CC), b"%1N1", &who),
                    _ => return Some(head),
                };
                format!("{head} {}", plain(&body))
            }
            // dismissal by 1..3 computer appointers (EXE 0xC170C, 0xC1734, 0xC1790; rules-12 §3.7)
            Dismissed { .. } => plain(&self.dismissal_src(assets, e)?),
            // divine events (rules-12 §3.10, text id 2350 + kind); the tornado (8) needs nine more numbers
            // tornado (EXE text id 2358, rules-15 §4.1): the nine numbers in text order
            Tornado { a, b, n, churches, museums, hospitals } => {
                let (ca, cb) = (t(self.loc(*a)), t(self.loc(*b)));
                let s = subst_seq(&assets.text_id(2358), b"%s", &[ca.clone(), ca, cb]);
                let nums = [churches[0], museums[0], hospitals[0], *n, churches[1], museums[1], hospitals[1], *n / 2 + 1];
                let s = subst_seq(&s, b"%w", &nums.map(|v| v.to_string().into_bytes()));
                plain(&s)
            }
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
            // world fate (rules-12 §3.11): ids 3360..3363, siege rumour 3079 + 3081
            // rules-32: year-end lines straight from the EXE, `%` codes filled in order
            // small values are text ids, larger ones addresses
            WorldText { text, args } => plain(&self.exe_fmt(assets, &if *text < 0x10000 { assets.text_id(*text) } else { assets.text(*text) }, args)),
            WorldFate { kind, aux } => {
                let n = |i: u8, table: (u32, usize)| t(assets.name_table(table).get(i as usize).map_or("", String::as_str));
                match kind {
                    0 | 1 => plain(&subst(&assets.text_id(3360 + *kind as u32), b"%s", &t(self.good(aux[0])))),
                    2 | 3 => plain(&subst(&assets.text_id(3360 + *kind as u32), b"%s", &t(self.loc(aux[0])))),
                    _ => {
                        // aux[1] bit 7: the shipments turned back (3080), else nothing more happens (3081)
                        let besieger = n(aux[1] & 0x7F, (0xB686C, 12));
                        let a = subst_seq(&assets.text_id(3079), b"%s", &[besieger.clone(), t(self.loc(aux[0]))]);
                        let b = if aux[1] & 0x80 != 0 { assets.text_id(3080) } else { subst(&assets.text_id(3081), b"%s", &besieger) };
                        format!("{} {}", plain(&a), plain(&b))
                    }
                }
            }
            // the assistant's hints (EXE 0xC09CC..0xC0C2C); the transporter word (`%4e`) is read as the plural name
            Tip { kind, a, b, loc } => {
                let name = |s: &str| t(s);
                let src = match (kind, a) {
                    (0, _) => subst(&subst(&assets.text(0xC09CC), b"%4e", &name(branch::TRANSPORTER_NAMES[*a as usize % branch::TRANSPORTER_NAMES.len()])), b"%o", &t(self.loc(*loc))),
                    (1, _) => subst(&assets.text(0xC0A04), b"%l", self.st.year.to_string().as_bytes()),
                    (2, _) => assets.text(0xC0A94),
                    (3, _) => assets.text(0xC0AEC),
                    (_, 0) => subst(&assets.text(0xC0B7C), b"%s", &t(self.good(*b))),
                    (_, 1) => subst(&assets.text(0xC0BD4), b"%s", &t(self.good(*b))),
                    _ => subst(&assets.text(0xC0C2C), b"%o", &t(self.loc(*loc))),
                };
                plain(&src)
            }
            // debt seizure and jury court (EXE 0xC10D0, 0xC14B0..0xC1514, 0xC1320, 0xC13A8, 0xC1470)
            Seized { person, goods, transporters, storage } => {
                let mut lines = vec![plain(&subst(&assets.text(0xC10D0), b"%1N0", &t(&self.person_name(*person))))];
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
            // siege texts (EXE 0x9F0E7, 0x9F21D, 0x9F9E0, 0x9F11A; rules-07 §6)
            SiegeArrives { city, besieger, army } => {
                // rules-21 §2: the human's own army (0x9F51A) or a computer's, told in the year-end report (0x9F08A)
                let src = if self.st.persons[*besieger as usize].human() { assets.text(0x9F51A) } else { subst(&assets.text(0x9F08A), b"%1N5", &t(&self.pref(*besieger, 1, 5))) };
                plain(&subst(&subst(&src, b"%d", &t(&dotted(army))), b"%o", &t(self.loc(*city))))
            }
            SpyNotified { target, .. } => plain(&subst(&assets.text(0xC0CBC), b"%4N5", &t(&self.pref(*target, 4, 5)))),
            SiegeGoesOn { city, besieger } => plain(&subst(&subst(&assets.text(0x9F0E7), b"%o", &t(self.loc(*city))), b"%4N5", &t(&self.pref(*besieger, 4, 5)))),
            SiegeWon { besieger, city, .. } if !self.st.persons[*besieger as usize].human() => plain(&subst(&subst(&assets.text(0x9F21D), b"%3N1", &t(&self.pref(*besieger, 3, 1))), b"%o", &t(self.loc(*city)))),
            Tribute { city, amount } => plain(&subst(&subst(&assets.text(0x9FAAB), b"%o", &t(self.loc(*city))), b"%d", &t(&dotted(amount)))),
            // the siege collapses (rules-21 §2.2: 0x9F11A with city, owner), or a human's conquest ends with the army dissolved (0x9F9E0)
            SiegeCollapsed { city, besieger } => plain(&subst(&subst(&assets.text(0x9F11A), b"%o", &t(self.loc(*city))), b"%3N1", &t(&self.pref(*besieger, 3, 1)))),
            // a human's conquest (rules-21 §2.2): plunder line, ransom and tribute line, army dissolved
            SiegeWon { city, choice, tribute, .. } => {
                let o = t(self.loc(*city));
                let mut out = vec![];
                if *choice == 0 || *choice == 2 {
                    out.extend(subst(&assets.text(0x9F7CB), b"%o", &o));
                }
                if *choice == 1 || *choice == 2 {
                    let (amount, years) = *tribute;
                    let src = subst_seq(&assets.text(0x9F91E), b"%d", &[t(&dotted(2 * amount)), t(&dotted(amount))]);
                    out.extend(subst(&subst(&src, b"%o", &o), b"%l", (self.st.year as u32 + u32::from(years)).to_string().as_bytes()));
                }
                out.extend(subst(&assets.text(0x9F9E0), b"%o", &o));
                // printed under the answered question with the texts' own half lines (live A/B 2026-11-22)
                raw_line(&out, None)
            }
            // relief (rules-21 §3): the meeting text of the owner's kind, then the outcome
            Relief { city, ok, besieger, owner, pop, .. } => {
                let human = self.st.persons[*owner as usize].human();
                let o = t(self.loc(*city));
                let head = if human {
                    subst(&subst(&assets.text(0xA3B25), b"%o", &o), b"%3N2", &t(&self.pref(*besieger, 3, 2)))
                } else {
                    subst(&subst(&subst(&assets.text(0xA3916), b"%1N5", &t(&self.pref(*owner, 1, 5))), b"%3N5", &t(&self.pref(*besieger, 3, 5))), b"%o", &o)
                };
                let tail = match (human, ok) {
                    (true, true) => subst(&assets.text(0xA3BA8), b"%d", &t(&dotted(pop))),
                    (true, false) => subst(&assets.text(0xA3C8A), b"%2N1", &t(&self.pref(*besieger, 2, 1))),
                    (false, true) => assets.text(0xA39D3),
                    (false, false) => subst(&assets.text(0xA396E), b"%2N1", &t(&self.pref(*owner, 2, 1))),
                };
                plain(&[head, tail].concat())
            }
            // a human's relief army finds no siege (rules-21 §3.1); computers say nothing
            ReliefNoSiege { city, owner } if self.st.persons[*owner as usize].human() => plain(&subst(&assets.text(0xA3D7D), b"%o", &t(self.loc(*city)))),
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
            // a computer buys a castle (rules-23 §4.1); the offer to a human is the `BuyCastle` dialog
            CastleSold { prop, buyer, price } if !self.st.persons[*buyer as usize].human() => {
                let src = subst(&subst(&assets.text(0xC1DD8), b"%o", &t(self.loc(self.st.props[*prop as usize].loc()))), b"%d", &t(&dotted(price)));
                plain(&subst(&src, b"%1N5", &t(&self.pref(*buyer, 1, 5))))
            }
            CastleSold { .. } => return None,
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
            // rules-17 §5 (EXE 0xC0C84): the blackmailer lets go
            BlackmailEnded { by } => plain(&subst(&assets.text(0xC0C84), b"%1N5", &t(&self.pref(*by, 1, 5)))),
            // bookkeeping the specs give no text for ([UNVERIFIED]: the original prints nothing): transporter lifecycle,
            // seizures and sales told elsewhere or not at all
            ReliefNoSiege { .. } => return None,
            Returned { .. } | TransportersBuilt { .. } | CargoDamaged { .. } | MissionDone { .. } | BranchSold { .. } => return None,
            TurnEndCash { .. } => return None, // the turn-end report's banner cash
            // ours (house rule `late_sinks`)
            Endowed { city, cost } => {
                let (name, cost) = (self.loc(*city), dotted(cost));
                assets.prefs.borrow().tr(&format!("Ihr stiftet der Stadt {name} ein Bauwerk für {cost} Taler. Die Bürger danken es Euch."), &format!("You endow a building in {name} for {cost} Taler. The citizens are grateful.")).to_string()
            }
            other => format!("{other:?}"),
        })
    }
}
