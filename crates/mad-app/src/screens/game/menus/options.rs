use super::*;

impl Game {
    /// The game menu: options, Extras, music, graphics, saving, loading and quitting.
    pub(super) fn open_options(&mut self, assets: &Assets, m: Menu) -> Option<(Form, i32, i32)> {
        let mut f = Form::default();
        let (x, w);
        match m {
            Menu::Quit => {
                f.raw(&assets.text(addr::QUIT));
                f.bind(assets.text(addr::JA), Action::Quit).bind(assets.text(addr::NEIN), Action::Close);
                (x, w) = (160, 320); // live capture: box 160..480 × 160..320
            }
            Menu::Save | Menu::Load => {
                let save = m == Menu::Save;
                f.raw(&assets.text(if save { addr::SAVE_TITLE } else { addr::LOAD_TITLE }));
                for k in 0..5u8 {
                    // Saving lists this app's slots only; loading also falls back to the original's.
                    let own = assets.user_saves.join(format!("GAME{k}.DAT")).is_file();
                    let label = if save && !own { None } else { slot_label(assets, k) };
                    let a = match (save, &label) {
                        // live A/B: a click on a slot first asks for its name (typed into the row, Enter saves)
                        (true, _) => Action::SaveName(k),
                        (false, Some(_)) => Action::Load(k),
                        (false, None) => Action::Nothing,
                    };
                    // live A/B capture: rows left-aligned in a 600-wide window at x 20
                    let label = if save && self.save_edit == Some(k) { self.entry.buf.clone() } else { label.unwrap_or(b"^ Leer _".to_vec()) };
                    // the row is clickable across the window (live A/B: the hover lights it with the pointer far right)
                    let mut label = label;
                    // ours: beside the preview (Extras "Spielstand-Vorschau") a long name is cut
                    if assets.prefs.borrow().save_preview && !(save && self.save_edit == Some(k)) {
                        label = crate::preview::fit(assets, label, crate::preview::NAME_W);
                    }
                    let pad = (90usize).saturating_sub(label.len());
                    if !(save && self.save_edit == Some(k)) {
                        label.extend(std::iter::repeat_n(b' ', pad));
                    }
                    f.raw(b"$L$7>").txt(&format!("{}.", k + 1)).item(label, a).raw(b"$N");
                }
                // ours (Extras "Spielstand-Vorschau"): the slots' previews, drawn in the list for the slot under the pointer
                self.previews = match assets.prefs.borrow().save_preview {
                    true => (0..5u8).map(|k| crate::preview::read(&if save { assets.user_saves.join(format!("GAME{k}.DAT")) } else { assets.save_path(k) })).collect(),
                    false => vec![],
                };
                (x, w) = (20, 600);
            }
            Menu::Options => {
                // EXE 0xBEA5E: one row per flag, label left, value right (rules-00 option flags).
                const ROWS: [(&str, u32); 10] = [
                    ("Geschichtsschreibung:", 0x001),
                    ("Abenteuer:", 0x002),
                    ("Das Schicksal:", 0x004),
                    ("Spieltipps:", 0x008),
                    ("Warnungen:", 0x010),
                    ("Runde bestätigen:", 0x020),
                    ("Zeugen & Plädoyers:", 0x040),
                    ("Gericht bestechen:", 0x200),
                    ("Spieler ankündigen:", 0x100),
                    ("Spielende um 1800:", 0x400),
                ];
                // EXE 0xBE260: `%aLabel:$E$R%m$N` per row; the bullet and the value are the items. The value is a
                // style-0x32 slot of fixed width 1 + 4 · (adv['M'] + 1), its text left-aligned in it (rules-47 §a)
                f.raw(b"$Z$C^ Optionen _$Z");
                let slot = 1 + 4 * assets.font.advance[b'M' as usize]; // our advances already include the 1 px spacing
                for (label, bit) in ROWS {
                    let tog = Action::Opt(Opt::Flag(bit), m);
                    let value = [&[crate::text::PAD_MARK, slot][..], &t(if self.cfg.opts & bit != 0 { "Ein" } else { "Aus" })].concat();
                    f.bullet(&t(label), tog.clone()).raw(b"$E$R").item(value, tog).raw(b"$N$|");
                }
                // ours: the modern options, and the undo of the last turn end while one is kept (also key `u` in the Kontor)
                f.raw(b"$C").item(t("Extras... (Tab)"), Action::Open(Menu::Extras(0))).raw(b"$N");
                if self.undo.is_some() {
                    let p = assets.prefs.borrow();
                    f.raw(b"$C").item(t(p.tr("Rückgängig: letzte Runde zurück", "Undo the last turn")), Action::Undo).raw(b"$N");
                }
                self.popups.push_back(f.popup_at([100, 60, 440, 360]).with_menu(m));
                return None;
            }
            Menu::Extras(page) => {
                // ours: the modern options on three pages, 0 display and comfort, 1 helpers, 2 house rules
                use super::super::Pref::*;
                let p = assets.prefs.borrow().clone();
                let tr = |de: &'static str, en: &'static str| p.tr(de, en).to_string();
                let on = |v: bool| if v { tr("Ein", "On") } else { tr("Aus", "Off") };
                let rows: Vec<(String, String, super::super::Pref)> = if page == 0 {
                    vec![
                        (tr("Vollbild:", "Fullscreen:"), on(p.fullscreen), Fullscreen),
                        (tr("Ganzzahlig skalieren:", "Integer scaling:"), on(p.integer_scale), IntegerScale),
                        (tr("Bild:", "Picture:"), [tr("Original", "Original"), tr("Glatt", "Smooth"), tr("Schrift", "Text"), "MMPX".into()][p.look as usize].clone(), Look),
                        (tr("Tempo:", "Speed:"), format!("{}x", p.speed), Speed),
                        (tr("Sprache:", "Language:"), tr("Deutsch", "English"), Lang),
                        (tr("Hinweise:", "Tooltips:"), if p.tooltips && p.tip_line { tr("Zeile", "Line") } else { on(p.tooltips) }, Tooltips),
                        (tr("Tasten (?):", "Shortcuts (?):"), on(p.shortcuts), Shortcuts),
                        (tr("Autosave alle:", "Autosave every:"), if p.autosave_years == 0 { on(false) } else { format!("{} {}", p.autosave_years, tr("J.", "y.")) }, Autosave),
                        (tr("Rückgängig:", "Undo:"), on(p.undo), Undo),
                        (tr("Spielnummer wählen:", "Choose game number:"), on(p.seed_choice), SeedChoice),
                        (tr("Szenen überspringen:", "Skip scenes:"), on(p.skip_trial), SkipTrial),
                        (tr("Posten überspringen:", "Skip auction lot:"), on(p.skip_lot), SkipLot),
                        (tr("Musik:", "Music:"), if p.midi_music { tr("Original (MIDI)", "Original (MIDI)") } else { tr("Soundtrack", "Soundtrack") }, MidiMusic),
                    ]
                } else if page == 1 {
                    vec![
                        (tr("Schuldenwarnung:", "Warnings:"), on(p.warnings), Warnings),
                        (tr("Kostenwarnung:", "Cost warning:"), on(p.cost_guard), CostGuard),
                        (tr("Sicherheitsfragen:", "Confirmations:"), on(p.confirmations), Confirmations),
                        (tr("Produktionshilfe:", "Production help:"), on(p.production_help), ProductionHelp),
                        (tr("Bilanz (Taste B):", "Ledger (key B):"), on(p.ledger), Ledger),
                        (tr("Preistabelle (Taste P):", "Price table (key P):"), on(p.price_table), PriceTable),
                        (tr("Chronik (Taste L):", "Log (key L):"), on(p.event_log), EventLog),
                        (tr("Statistik (Taste J):", "Statistics (key J):"), on(p.stats), Stats),
                        (tr("Kreditübersicht:", "Loan summary:"), on(p.loan_summary), LoanSummary),
                        (tr("Alles verkaufen:", "Sell all:"), on(p.sell_all), SellAll),
                        (tr("Aufträge kopieren (C, E):", "Copy orders (C, E):"), on(p.order_copy), OrderCopy),
                        (tr("Amtsinfo:", "Office info:"), on(p.office_info), OfficeInfo),
                        (tr("Bericht mit Namen:", "Named reports:"), on(p.report_header), ReportHeader),
                    ]
                } else {
                    // what changes the game itself: every row off is the original
                    vec![
                        (tr("Gnade bei Schulden:", "Debt mercy:"), on(p.debt_mercy), DebtMercy),
                        (tr("Bis 255 Arbeiter:", "Up to 255 workers:"), on(p.more_workers), MoreWorkers),
                        (tr("Erbfolge:", "Succession:"), on(p.auto_heir), AutoHeir),
                        (tr("Marktsättigung:", "Market saturation:"), on(p.slippage), Slippage),
                        (tr("Handelnde Konkurrenz:", "Trading rivals:"), on(p.rival_traders), RivalTraders),
                        (tr("Stiftungen:", "Endowments:"), on(p.late_sinks), LateSinks),
                        (tr("Karren reparieren:", "Auto repair:"), on(p.auto_repair), AutoRepair),
                        (tr("Aufträge reaktivieren:", "Reactivate orders:"), on(p.reactivate), Reactivate),
                        (tr("Wettbewerbsnamen:", "Contest names:"), on(p.contest_names), ContestNames),
                        // no house rule, but the first page is full
                        (tr("Netzwerkspiel:", "Network game:"), on(p.network), Network),
                        // no house rule either, the helpers page is full
                        (tr("Spielstand-Vorschau:", "Save previews:"), on(p.save_preview), SavePreview),
                    ]
                };
                let title = [tr("Extras", "Extras"), tr("Extras: Hilfen", "Extras: helpers"), tr("Extras: Hausregeln", "Extras: house rules")][page as usize % 3].clone();
                f.raw(b"$Z$C^ ").txt(&title).raw(b" _$Z");
                let slot = 1 + 6 * assets.font.advance[b'M' as usize];
                for (label, value, k) in rows {
                    let tog = Action::Opt(super::super::Opt::Pref(k), m);
                    let value = [&[crate::text::PAD_MARK, slot][..], &t(&value)].concat();
                    f.bullet(&t(&label), tog.clone()).raw(b"$E$R").item(value, tog).raw(b"$N$|");
                }
                // ours: the MIDI option without a usable SoundFont says so (the soundtrack plays instead)
                if page == 0
                    && let Some(e) = &self.midi_problem
                {
                    let why = match e {
                        None => tr("Keine SoundFont: es spielt der Soundtrack\n(soundfont.sf2 neben das Programm legen)", "No SoundFont found: the soundtrack plays\n(put soundfont.sf2 next to the program)"),
                        Some(e) => format!("{}\n({})", tr("SoundFont unlesbar: es spielt der Soundtrack", "SoundFont unreadable: the soundtrack plays"), e.chars().take(40).collect::<String>()),
                    };
                    for line in why.lines() {
                        f.raw(b"$C").txt(line).raw(b"$N");
                    }
                }
                // on the short page: the display page is full since "Bild"
                if page == 2
                    && let Some(seed) = self.seed
                {
                    f.raw(b"$C").txt(&format!("{} {seed}", tr("Spielnummer", "Game number"))).raw(b"$N");
                }
                // the two windows' openers, each only with its option on
                if page == 1 && (p.ledger || p.price_table || p.event_log || p.stats) {
                    f.raw(b"$C");
                    if p.ledger {
                        f.item(t(&tr("Bilanz...", "Ledger...")), Action::Open(Menu::Ledger(0))).raw(b"  ");
                    }
                    if p.price_table {
                        f.item(t(&tr("Preise...", "Prices...")), Action::Open(Menu::Prices)).raw(b"  ");
                    }
                    if p.event_log {
                        f.item(t(&tr("Chronik...", "Log...")), Action::Open(Menu::Log(0))).raw(b"  ");
                    }
                    if p.stats {
                        f.item(t(&tr("Statistik...", "Statistics...")), Action::Open(Menu::Stats(0, 0, false)));
                    }
                    f.raw(b"$N");
                }
                // the other two pages
                let names = [tr("Anzeige...", "Display..."), tr("Hilfen...", "Helpers..."), tr("Hausregeln...", "House rules...")];
                // with the SoundFont note: wider and taller for its two lines, no gap before the openers
                let note = page == 0 && self.midi_problem.is_some();
                f.raw(if note { &b"$C"[..] } else { b"$Z$C" });
                for k in (0..3u8).filter(|&k| k != page % 3) {
                    f.item(t(&names[k as usize]), Action::Open(Menu::Extras(k))).raw(b"    ");
                }
                // taller than Optionen: the helpers page holds twelve rows and the three openers
                // the helpers page with its thirteen rows and the openers' line: taller still
                let full = page == 1 && (p.ledger || p.price_table || p.event_log || p.stats);
                let rect = if note { [40, 4, 560, 472] } else if full { [80, 10, 480, 460] } else { [80, 20, 480, 440] };
                self.popups.push_back(f.popup_at(rect).with_menu(m));
                return None;
            }
            Menu::Music => {
                // EXE 0xBE7E9: three volume rows (labels right, "-" bar "+"), speech toggle, sound-card buttons.
                f.raw(b"$Z$C^ Musik _$N$Z");
                for (i, name) in ["Digital:", "Musik:", "Sprache:"].into_iter().enumerate() {
                    // pixel margins from the A/B capture (6 px margin steps land 2-3 px off)
                    f.raw(b"$|$266]$R").txt(name).raw(b"$E$|$158[$L").item(t("-"), Action::Opt(Opt::Vol(i, -1), m)).raw(b"$E$|$314[$L").item(t("+"), Action::Opt(Opt::Vol(i, 1), m)).raw(b"$E$|$N");
                }
                f.raw(b"$C$Z").txt("Sprachausgabe: ").item(t(if self.cfg.opts & 0x80 != 0 { "Ein" } else { "Aus" }), Action::Opt(Opt::Voice, m)).raw(b"$E$|$N$C");
                f.item(t("Soundcheck"), Action::Text(0xBA160)).raw(b"$N").item(t("Soundkarten..."), Action::Nothing).raw(b"$N");
                self.popups.push_back(f.popup_at([120, 120, 400, 240]).with_menu(m));
                return None;
            }
            Menu::Graphics => {
                // EXE 0xBE8D0: the two colour depths with a radio circle, then film size and scrolling.
                f.raw(b"$Z$C^ Grafik _$Z$4>$4<$L");
                for (k, name) in ["256 Farben", "32.768 Farben"].into_iter().enumerate() {
                    let on = assets.hicolor == (k == 1);
                    f.item(t(name), Action::Nothing).raw(b"$E$R").raw(if on { b"\x0F" } else { b"\x0E" }).raw(b"$N$L");
                }
                f.raw(b"$Z$C").txt("Filmgröße: ").item(t(if self.cfg.black_box { "Blackbox" } else { "Lichtspielhaus" }), Action::Opt(Opt::Film, m)).raw(b"$N");
                // the text speed, labels 0xB6E3C (Zu schnell .. Tödlich, rules-42 §1)
                let speed = assets.name_table((0xB6E3C, 6)).get(self.cfg.text_speed as usize).cloned().unwrap_or_default();
                f.txt("Scrolling: ").item(t(&speed), Action::Opt(Opt::Scroll, m)).raw(b"$|");
                self.popups.push_back(f.popup_at([140, 140, 360, 200]).with_menu(m));
                return None;
            }
            _ => unreachable!(),
        }
        Some((f, x, w))
    }
}
