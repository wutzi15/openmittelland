//! Report text of the world events.

use super::*;

impl Game {
    /// Report text of the world: contests, tornadoes, world texts and fates, gossip, mistresses, auctions.
    pub(super) fn describe_world(&self, assets: &Assets, e: &SimEvent) -> Option<String> {
        use SimEvent::*;
        Some(match e {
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
            AuctionAnnounced { years } => plain(&subst(&assets.text(0xBAB68), b"%l", (self.st.year as u32 + *years as u32).to_string().as_bytes())),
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
            // divine events (rules-12 §3.10, text id 2350 + kind); the tornado (8) needs nine more numbers
            // tornado (EXE text id 2358, rules-15 §4.1): the nine numbers in text order
            Tornado { a, b, n, churches, museums, hospitals } => {
                let (ca, cb) = (t(self.loc(*a)), t(self.loc(*b)));
                let s = subst_seq(&assets.text_id(2358), b"%s", &[ca.clone(), ca, cb]);
                let nums = [churches[0], museums[0], hospitals[0], *n, churches[1], museums[1], hospitals[1], *n / 2 + 1];
                let s = subst_seq(&s, b"%w", &nums.map(|v| v.to_string().into_bytes()));
                plain(&s)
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
            other => format!("{other:?}"),
        })
    }
}
