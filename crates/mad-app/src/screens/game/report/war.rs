//! Report text of sieges and castles.

use super::*;

impl Game {
    /// Report text of sieges, relief, prisoners and castles.
    pub(super) fn describe_war(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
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
            // siege texts (EXE 0x9F0E7, 0x9F21D, 0x9F9E0, 0x9F11A; rules-07 §6)
            SiegeArrives { city, besieger, army } => {
                // rules-21 §2: the human's own army (0x9F51A) or a computer's, told in the year-end report (0x9F08A)
                let src = if self.st.persons[*besieger as usize].human() { assets.text(0x9F51A) } else { subst(&assets.text(0x9F08A), b"%1N5", &t(&self.pref(*besieger, 1, 5))) };
                plain(&subst(&subst(&src, b"%d", &t(&dotted(army))), b"%o", &t(self.loc(*city))))
            }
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
            // a computer buys a castle (rules-23 §4.1); the offer to a human is the `BuyCastle` dialog
            CastleSold { prop, buyer, price } if !self.st.persons[*buyer as usize].human() => {
                let src = subst(&subst(&assets.text(0xC1DD8), b"%o", &t(self.loc(self.st.props[*prop as usize].loc()))), b"%d", &t(&dotted(price)));
                plain(&subst(&src, b"%1N5", &t(&self.pref(*buyer, 1, 5))))
            }
            CastleSold { .. } => return None,
            ReliefNoSiege { .. } => return None,
            other => format!("{other:?}"),
        })
    }
}
