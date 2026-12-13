//! Report text of the strokes of fate.

use super::*;

impl Game {
    /// Report text of the strokes of fate (`Fate`).
    pub(super) fn describe_fate(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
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
            other => format!("{other:?}"),
        })
    }
}
