//! The texts around a battle: pre-fight pages, intro captions, report pages; and the tactics hotkey.

use super::*;

impl Game {
    /// A side's tactics hotkey (rules-44 §2): the menu opens when the activation on screen ends. That question is
    /// either the one the game holds at, or an earlier one: then the fight is computed again up to it.
    /// A second side's press while a menu is queued (rules-73 §3.3) opens its own menu right after, in press order.
    pub(super) fn battle_hotkey(&mut self, assets: &Assets, part: u8) {
        let Some(Pending { cmd, answers, ask }) = self.pending.take() else { return };
        let Ask::Tactics { person, .. } = &ask else { unreachable!() };
        let name = self.person_name(*person);
        let Some(Popup::Battle(v)) = self.popups.iter_mut().find(|p| matches!(p, Popup::Battle(v) if v.live)) else {
            self.pending = Some(Pending { cmd, answers, ask });
            return;
        };
        match v.press(part) {
            battle::Press::Drop => {}
            battle::Press::Open => v.open_menu(&ask, name),
            // the sim asks the attacker first; a later question is one more stop, an earlier one is asked once the
            // queued menu is answered (`tactic_answer`)
            battle::Press::Also(at) if at > answers.len() => self.tactic_stop.push(at),
            battle::Press::Also(at) => self.tactic_back = Some(at),
            battle::Press::Rewind(at) => {
                self.tactic_stop = vec![at];
                return self.run_cmd(assets, cmd, answers[..at].to_vec());
            }
        }
        self.pending = Some(Pending { cmd, answers, ask });
    }

    /// The answers after a tactic menu's answer was pushed: an earlier question of the same activation pressed later
    /// is asked next with this answer held back, and the held answer follows that question's answer.
    pub(super) fn tactic_answer(&mut self, answers: &mut Vec<u32>) {
        if let Some(h) = self.tactic_held.take() {
            answers.push(h);
        } else if let Some(b) = self.tactic_back.take() {
            self.tactic_held = answers.pop();
            answers.truncate(b);
            self.tactic_stop = vec![b];
        }
    }

    /// Battle result window: "^ Nach einer langen Schlacht... _" and the outcome text.
    /// The live battle view of a first tactic question, with the intro captions of a castle/camp attack.
    pub(super) fn battle_view(&self, assets: &Assets, q: &Ask, at: usize) -> battle::BattleView {
        let mut v = battle::BattleView::from_ask(assets, q, at, self.cfg.end & 0x10 != 0);
        if let Ask::BattleIntro { code, intro, .. } = q {
            v.set_captions(self.battle_captions(assets, *code, *intro));
        }
        v
    }

    /// rules-52 §0: the pre-fight lines as click pages of the window `PREFIGHT_WIN`: `$P` clears the page, each `$W`
    /// shows it until a click. A raid's caption (0xBBA04/0xBBA48) is gold text at (40, 180, 560, 160) before the
    /// window. Returns the pages and the text left on the page for the question.
    pub(super) fn prefight_pages(&self, assets: &Assets, lines: &[mad_sim::Line]) -> (Vec<battle::Page>, Vec<u8>) {
        let (mut caps, mut page) = (vec![], vec![]);
        for (addr, args) in lines {
            let src = self.exe_fmt(assets, &assets.text(*addr), args);
            if matches!(addr, 0xBBA04 | 0xBBA48) {
                caps.push(([40, 180, 560, 160], src, false));
                continue;
            }
            let mut rest = match src.strip_prefix(b"$P") {
                Some(r) => {
                    page.clear();
                    r
                }
                None => &src[..],
            };
            while let Some(k) = rest.windows(2).position(|w| w == b"$W") {
                page.extend_from_slice(&rest[..k]);
                caps.push((PREFIGHT_WIN, page.clone(), true));
                rest = &rest[k + 2..];
            }
            page.extend_from_slice(rest);
        }
        (caps, page)
    }

    /// Intro captions of a battle (rules-50 §1.1, four ids per code from 1881): lines 1..3 at (40, 180, 560, 160),
    /// then line 4 (`%s` = troop word `0xB601C[k]`) or the call-off text (§2) at (40, 160, 560, 160).
    /// A raid's line 1 names the shipment's two places.
    pub(super) fn battle_captions(&self, assets: &Assets, code: u8, i: mad_sim::fight::Intro) -> Vec<([i32; 4], Vec<u8>)> {
        use mad_sim::WArg::{Loc, P};
        let id = 1881 + 4 * code as u32;
        let mut out: Vec<_> = [vec![Loc(i.loc), Loc(i.to)], vec![P(i.defender)], vec![]].iter().zip(id..).map(|(args, n)| ([40, 180, 560, 160], self.exe_fmt(assets, &assets.text_id(n), args))).collect();
        let last = if i.called_off {
            self.exe_fmt(assets, &assets.text(if code == 4 { 0xBB8AC } else { 0xBB950 }), &[P(i.attacker)])
        } else {
            let troop = t(&assets.name_table((0xB601C, 2))[i.troop as usize & 1]);
            self.exe_fmt(assets, &subst(&assets.text_id(id + 3), b"%s", &troop), &[P(i.attacker), Loc(i.loc)])
        };
        out.push(([40, 160, 560, 160], last));
        out
    }

    /// Page 1 of the after-battle report: the title and the verdict (rules-59 §1).
    pub(super) fn battle_report_head(&self, assets: &Assets, att: u8, def: u8, verdict: u8) -> Vec<u8> {
        use mad_sim::WArg::P;
        let mut src = assets.text(0xBBB20);
        src.extend(match verdict {
            0 => self.exe_fmt(assets, &assets.text(0xBBB4C), &[P(att), P(def)]),
            1 => self.exe_fmt(assets, &assets.text(0xBBBC4), &[P(att), P(def)]),
            2 => assets.text(0xBBD0C),
            _ => assets.text(0xBBC64),
        });
        src
    }

    /// The after-battle report (rules-59) as click pages: one `print` stream of EXE texts, paged at `$P`. Page 1
    /// is left out when it came with the human attacker's occupy question (§2).
    pub(super) fn battle_report(&self, assets: &Assets, code: u8, att: u8, def: u8, r: &mad_sim::fight::Report) -> Vec<battle::ReportPage> {
        use battle::Inline;
        use mad_sim::WArg::{Good, Loc, Num, Word, P};
        // `%I` takes no text argument: it becomes a width-reserving `%m` item before the arguments are filled in
        let fmt = |addr: u32, args: &[mad_sim::WArg]| self.exe_fmt(assets, &subst(&assets.text(addr), b"%I", b"%m"), args);
        // `%I` sprites in stream order (rules-59 §3, §5, §8): (sprite, raise)
        let mut sprites: Vec<(Inline, i32)> = vec![];
        let asked = r.conquest && code >= 4 && self.st.persons[att as usize].human();
        let mut s = if asked { vec![] } else { self.battle_report_head(assets, att, def, r.verdict) };
        // §2 conquest
        if r.conquest {
            match (code, r.occupied) {
                (3, _) => s.extend(fmt(0xBBD50, &[P(def), P(att)])),
                (4, Some([pigs, mus, adj, wine])) => {
                    s.extend(b"$W");
                    s.extend(fmt(0xBBE58, &[Loc(r.loc), P(att), Num(pigs as i32), Num(mus as i32), Word(0xB646C, adj), Num(wine as i32)]));
                }
                (5, Some(_)) => {
                    s.extend(b"$W");
                    s.extend(fmt(0xBBF90, &[Loc(r.loc), P(att)]));
                }
                _ => {}
            }
        }
        // §3 Gewinne
        s.extend(assets.text(0xBC07C));
        for row in &r.rows {
            s.extend(fmt(0xBC09C, &[P(row.person), Num(row.prisoners as i32), Num(row.markers as i32)]));
            sprites.extend([(Inline::Bank(691, row.colour), 18), (Inline::Bank(1444, row.colour), 18), (Inline::Icon(0x2C), 6)]);
        }
        for row in r.rows.iter().filter(|row| row.gain > 0) {
            s.extend(fmt(0xBC0C0, &[P(row.person), Good(r.good), Num(row.gain as i32)]));
        }
        // §4 Beschädigungen
        s.extend(assets.text(0xBC0F8));
        let (units, carts) = r.destroyed;
        if units > 0 || carts > 0 {
            s.extend(assets.text(0xBC100));
            if (units > 0) != (carts > 0) {
                s.extend(assets.text(0xBC11C));
            }
            if units > 0 {
                s.extend(fmt(0xBC124, &[Num(units as i32), Good(r.good)]));
            }
            if carts > 0 {
                s.extend(fmt(0xBC15C, &[Num(carts as i32)]));
            }
            s.extend(assets.text(0xBC0F8));
        }
        // §5 Verluste: the carter/sailor line, then the rows
        if r.class5 == 0 {
            s.extend(assets.text(0xBB86C));
        }
        s.extend(assets.text(0xBC1AC));
        s.extend(match (r.class5, code < 3) {
            (0, _) => assets.text(0xBC11C),
            (1, true) => assets.text(0xBC1C4),
            (1, false) => assets.text(0xBC204),
            (k, true) => fmt(0xBC23C, &[Num(k as i32)]),
            (k, false) => fmt(0xBC278, &[Num(k as i32)]),
        });
        for row in &r.rows {
            let l = row.losses;
            s.extend(fmt(0xBC2B8, &[P(row.person), Num(l[0] as i32), Num(l[1] as i32), Num(l[2] as i32), Num(l[3] as i32)]));
            sprites.extend((0..4).map(|c| (Inline::Unit(row.base + c, row.colour), 18)));
        }
        // §6 Bezahlung, castle damage, insurance
        s.extend(assets.text(0xBC2EC));
        s.extend(if r.premium > 0 { fmt(0xBC30C, &[P(att), Num(r.premium as i32)]) } else { fmt(0xBC34C, &[P(att)]) });
        if let Some((a, sec)) = r.damage {
            s.extend(fmt(if code == 4 { 0xBC378 } else { 0xBC3AC }, &[Num(a as i32)]));
            s.extend(fmt(0xBC3E0, &[Loc(r.loc), Word(0xB6814, (sec / 11).min(9))]));
        }
        match r.insurance {
            Some(Some(amount)) => s.extend(fmt(0xBC400, &[P(def), Num(amount)])),
            Some(None) => s.extend(fmt(0xBC43C, &[P(def)])),
            None => {}
        }
        // `$W` waits for the click on the current page, `$P` starts the next one
        let s: Vec<u8> = subst(&s, b"$W", b"");
        let mut it = sprites.into_iter();
        split_pages(&s).into_iter().map(|p| {
            let n = p.windows(2).filter(|w| w == b"%m").count();
            let mine = it.by_ref().take(n).collect();
            (p, mine)
        }).collect()
    }
}
