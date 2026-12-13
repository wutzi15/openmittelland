//! Report text of the offices and the law.

use super::*;

impl Game {
    /// Report text of the offices and the law: elections, office and privilege income, fines, verdicts, dismissals.
    pub(super) fn describe_offices(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
            // EXE 0xC08EC; the income belongs to the player whose turn starts
            OfficeIncome { amount } => plain(&subst(&subst(&assets.text(0xC08EC), b"%1N4", &t(&self.rank(self.me()?))), b"%d", &t(&dotted(amount)))),
            // EXE 0xC1ED4 / 0xC1F30 / 0xC1F7C (rules-32 #17, rules-40 §27)
            PrivilegeIncome { person, kind, amount } => {
                let src = assets.text([0xC1ED4, 0xC1F30, 0xC1F7C][(*kind as usize).min(2)]);
                let src = subst(&subst(&subst(&src, b"%1N1", &t(&self.pref(*person, 1, 1))), b"%1N4", &t(&self.rank(*person as usize))), b"%d", &t(&dotted(amount)));
                plain(&src)
            }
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
            // EXE 0xBB3BC, the yearly fine of a sentence
            // only the human's record pass charges (rules-04b §3.6)
            Fine { amount, .. } => plain(&subst(&assets.text(0xBB3BC), b"%d", &t(&dotted(amount)))),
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
            other => format!("{other:?}"),
        })
    }
}
