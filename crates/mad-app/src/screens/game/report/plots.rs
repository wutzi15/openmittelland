//! Report text of the plots.

use super::*;

impl Game {
    /// Report text of the plots: plot notes and sub-plots, cards, sabotage, insults, gifts, blackmail, tips.
    pub(super) fn describe_plots(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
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
            // rules-17 §5 (EXE 0xC0C84): the blackmailer lets go
            BlackmailEnded { by } => plain(&subst(&assets.text(0xC0C84), b"%1N5", &t(&self.pref(*by, 1, 5)))),
            other => format!("{other:?}"),
        })
    }
}
