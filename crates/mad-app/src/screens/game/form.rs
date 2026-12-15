//! Menus, actions and the popups of the game screen, and the `Form` builder for menu windows.

use super::*;

/// Menus reachable from the Kontor (`menus.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Menu {
    /// Privilege dialogs (rules-38 §2): city pick for 9 / 28 / 29, army size for 28 / 29, insurance, the cost
    /// confirmation of a code, law book edit mode of a book, Projekte unterstützen.
    PrivCity(u8),
    PrivArmy(u8),
    Insurance,
    PrivAsk(u8),
    LawEdit(u8),
    Project,
    Spielstand,
    Save,
    Load,
    City(u8),
    Storage(usize),
    Transport(usize, u8),
    Apply,
    /// The applicants for one office (rules-64 §2): (place, idx).
    Applicants(u8, u8),
    Targets(Plot),
    Listener(u8),
    BribeAmount(u8),
    Candles,
    Alms,
    Pray,
    Orders(usize),
    /// Information window of a castle or camp by place index 0..7 (rules-26 §2).
    CastleInfo(u8),
    /// Recruiting, manoeuvre and toll windows of a castle or camp (rules-26 §5.2..§5.4).
    Recruit(usize),
    Manoeuvre(usize),
    Toll(usize),
    /// Condition window of a castle or camp (rules-26 §5.1) and its improvement dialog (`which` 0 security, 1 casemates).
    Expand(usize),
    Improve(usize, u8),
    CastleSell(u8),
    Quit,
    /// The pending sim question (`Game::pending`).
    Question,
    Directors,
    Residence(usize),
    /// Residence sub-lists: buy offers, build levels, extensions.
    ResBuy(usize),
    ResBuild(usize),
    ResExtend(usize),
    ResAuction(usize),
    Director(usize),
    JoinChurch,
    /// Matchmaker intro on `ICONBD` (EXE 0x9D9F9); the offer is the `Ask::Match` question.
    Kupplerin,
    /// Name of a newborn child (EXE 0xBAA4C): the child's name slot.
    Naming(u8),
    /// Konvertieren / Austreten confirmations (EXE 0xA8527, 0xAB732).
    Convert,
    Leave,
    Indulgence,
    /// Fest geben (EXE 0x9DDC4..0x9DF77): size, musicians, branch number among own, years ahead.
    Feast([u8; 4]),
    /// Mein Testament (EXE 0xA9605, rules-05 §7.1).
    Testament,
    /// Law book browser (rules-04b §1.1 mode 3): 0 finance, 1 criminal, 2 church.
    Laws(u8),
    /// Spieloptionen sub-pages (rules-00 option flags, EXE 0xBE845..).
    Options,
    /// Modern options (ours, `prefs.rs`) by page, opened from the bottom of the Optionen window.
    Extras(u8),
    /// Ours: the ledger (page 0 net worth and cash by year, 1 branch results) and the price table (`prefs.ledger`,
    /// `prefs.price_table`).
    Ledger(u8),
    Prices,
    /// Ours (`prefs.shortcuts`): the key list.
    Keys,
    /// Ours (`prefs.event_log`): the session's report lines, newest first, by page (Kontor key L).
    Log(u16),
    /// Ours (`prefs.stats`): the Statistik charts (Kontor key J): page, good on the price page, every city (else the mean).
    Stats(u8, u8, bool),
    /// Ours (`prefs.production_help`): the production help of branch `b` (key H on the branch screen).
    ProdHelp(usize),
    /// The player's privileges (rules-04b §4.1).
    Privileges,
    Music,
    Graphics,
    /// Office tree of one place (rules-04 §2): plot, location, church level.
    Tree(Plot, u8, bool),
}

/// Back-room actions that need a target person (spec 04, rules-04).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Plot {
    Spies,
    Saboteur,
    Blackmail,
    Denounce,
    Bribe,
    /// Privilege 12 / 26 (rules-04b: office tree modes 5 and 6).
    Trial,
    Insult,
    /// Anschwärzen, second step (rules-29 §3 mode 12): the listener for this victim.
    DenounceTo(u8),
    /// A privilege's person pick (rules-29 modes 0, 7, 8, 9): the code; Zwietracht's second victim after the first.
    Priv(u8),
    DiscordTo(u8),
}

impl Plot {
    /// Title verb on the office tree (EXE 0xA2D..: Bestechung, Erpressung, Spionage, Sabotage).
    pub(super) fn verb(self) -> &'static str {
        match self {
            Plot::Spies => "Spionage",
            Plot::Saboteur => "Sabotage",
            Plot::Blackmail => "Erpressung",
            Plot::Denounce => "Das Opfer", // map mode 11 (rules-29 §3)
            Plot::Bribe => "Bestechung",
            Plot::Trial => "Prozess",
            Plot::Insult => "Beleidigung",
            Plot::DenounceTo(_) => "Anschwärzen",
            Plot::Priv(81) => "Inquisition",
            Plot::Priv(80) => "Das 1. Opfer",
            Plot::Priv(_) => "Wählt",
            Plot::DiscordTo(_) => "Das 2. Opfer",
        }
    }
}

/// Editable numbers and words. Numbers step by the clicked digit's place value, words cycle; the
/// upper half of the item goes up, the lower half down (spec 01).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Bribe,
    /// Director budget of a branch (Direktoren window, §10.2).
    Budget(usize),
    /// Amount typed into a sim question (ransom, helper bribe).
    Amount,
    /// Discipline mask of the contest entry (toggle of one bit per click).
    Mask,
    /// Cycling choice of `n` entries in `self.amount`; the flag skips entry 3 (plea, sentence, rules-18 §4, §10).
    Choice(u8, bool),
    Toll(usize),
    Order(usize, u8, OrderField),
    /// A window's own spinner `amts[slot]`, limited to 0..=max.
    Amt(u8, u32),
    /// A privilege setting (rules-38 §2.2): the step goes to the sim as the delta of `code`.
    Priv(u8),
    /// The city of a privilege dialog (9 all, 28 unbesieged, 29 besieged by others), cycling.
    PrivCity(u8),
    /// The number of a privilege dialog (`priv_n`), within lo..=hi.
    PrivN(u32, u32),
    /// Law book edit mode: line i of a book moves by the step (rules-38 §3).
    Law(u8, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OrderField {
    Kind,
    Good,
    Workers,
    Means,
    Qty,
    Trans,
    Dest,
    /// Castle/camp order book (rules-07 §3a): type word, target word, troop count of slot j.
    TroopKind,
    TroopTarget,
    Troop(u8),
}

impl Field {
    pub(super) fn is_word(self) -> bool {
        matches!(self, Field::Choice(..) | Field::Order(_, _, OrderField::Kind | OrderField::Good | OrderField::Trans | OrderField::Dest | OrderField::TroopKind | OrderField::TroopTarget))
    }
}

/// One Spieloptionen setting.
#[derive(Clone, Copy, Debug)]
pub(super) enum Opt {
    /// Option flag bit (CONFIG.DAT dword 0x17D).
    Flag(u32),
    /// Volume bar (digital, music, speech) by a step.
    Vol(usize, i8),
    Voice,
    Film,
    Scroll,
    /// A modern option (`prefs.rs`), by its key.
    Pref(Pref),
}

/// Keys of the Extras window, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pref {
    Fullscreen,
    IntegerScale,
    Look,
    Speed,
    Autosave,
    SavePreview,
    Undo,
    Tooltips,
    Shortcuts,
    Warnings,
    Lang,
    ProductionHelp,
    DebtMercy,
    MoreWorkers,
    SeedChoice,
    Network,
    SellAll,
    Ledger,
    PriceTable,
    EventLog,
    OrderCopy,
    Confirmations,
    OfficeInfo,
    SkipTrial,
    SkipLot,
    ContestNames,
    AutoHeir,
    Slippage,
    RivalTraders,
    LateSinks,
    AutoRepair,
    Reactivate,
    CostGuard,
    LoanSummary,
    ReportHeader,
    MidiMusic,
    Stats,
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Close,
    EndTurn,
    /// Ours ("Rückgängig"): back to the state before the last turn end.
    Undo,
    /// "Neuer Spieler" (Spieloptionen): the player creation on the running game.
    NewPlayer,
    Quit,
    GiveUp,
    Open(Menu),
    /// Apply a sim command, then show the menu again (or close).
    Sim(Command, Option<Menu>),
    Step(Field, i32),
    /// Change a Spieloptionen setting, then show its page again.
    Opt(Opt, Menu),
    /// Hire spies on a person: run the command, then the EXE's confirmation (0xBC904).
    Spied(u8, u32),
    /// Evidence overview of a spy contract (EXE 0xBC8BC).
    Evidence(u8),
    /// Blackmail a person (all outcomes are sim message boxes, rules-04 §5.2).
    Blackmail(u8),
    /// Medicus: the doctor's verdict (EXE 0xA1E09, health lines from 0xA1E50).
    Medicus,
    /// The credits without a game save (the mission's quit box, rules-39 §8).
    Credits,
    /// Privileges menu: the other page, or the next holder whose privileges the player may use (rules-38 §1.3, §1.4).
    PrivPage,
    PrivHolder(u8),
    /// Draw the dialog's cost in the sim, then open its confirmation.
    PrivView(u8),
    /// Run privilege `code` with (a, b) for the current holder.
    Priv(u8, i32, i32),
    /// Saboteur offer or, when they already run, the recall dialog (EXE 0xBCA0C / 0xBC994).
    Sabotage(u8, u32),
    ToggleOrder(usize, u8),
    Branch(usize),
    Save(u8),
    Load(u8),
    /// Invest `amount` Taler in recruiting at property `p`, then reopen the window.
    Recruit(usize, u16),
    /// Improve security or casemates of property `p` by `amount`, then reopen the dialog.
    Fortify(usize, u8, u8),
    /// Dismiss men of a slot from the castle screen.
    Dismiss(usize, u8, u8),
    /// Hold a manoeuvre at property `p` and tell which troop type improved.
    Manoeuvre(usize),
    /// Answer to the pending sim question.
    Answer(u32),
    /// Start typing the name of save slot k.
    SaveName(u8),
    /// Select bullet k of the open list (icon 0x74), or clear it when it is selected (rules-34 §3.1, rules-35 §1).
    Select(u32),
    /// An item that does nothing: the gems of menus answered earlier in the same turn-end window.
    Inert,
    /// Confirm with the selected bullet: run the k-th of these actions, nothing without a selection.
    /// (`true`: close when nothing is selected, Wohnsitz bauen; `false`: stay, director and Wohnsitz kaufen)
    WithSel(Vec<Action>, bool),
    /// Two answers at once (the trial investment dialog asks witnesses and court in one window).
    AnswerPair(u32, u32),
    /// Enter a §10 room, or go back to the Kontor (`None`).
    Room(Option<Room>),
    /// Show an EXE string in a window.
    Text(u32),
    /// Show ready EXE text bytes in a window.
    Bytes(Vec<u8>),
    /// A message in a box at the given rect.
    Boxed(Vec<u8>, [i32; 4]),
    /// Ours (pref `sell_all`): sell every branch's stock locally, one `SellStock` per branch as by hand, then a summary.
    SellAll,
    /// An EXE question with `%a` items at the given rect, item k runs action k.
    Inline(Vec<u8>, Vec<Action>, [i32; 4]),
    /// Ja/Nein dialog from an EXE string ending in `%m %m`; Ja runs the action.
    Confirm(u32, Box<Action>),
    /// Same with ready text (substituted) and the box rectangle.
    YesNo(Vec<u8>, [i32; 4], Box<Action>),
    /// Same with ready text (substituted) and the box rectangle.
    ConfirmText(Vec<u8>, [i32; 4], Box<Action>),
    /// Ours (pref `confirmations`): the action after its safety question was answered with Ja.
    Sure(Box<Action>),
    /// Sell stock locally (spec 04 §5.1.2.1): good (0xFF = everything), quantity (0 = all of it).
    Sell(usize, u8, u16),
    Nothing,
    /// Ours (`prefs.skip_lot`): the auction hall's skip item; handled in `auction_input`, never reaches `act`.
    SkipLot,
}

/// Markup with clickable items, built up piece by piece.
#[derive(Default)]
pub(super) struct Form {
    /// Choices of an EXE dialog get the blue gem bullet (`ICON73`).
    pub(super) gems: bool,
    pub(super) src: Vec<u8>,
    pub(super) items: Vec<Vec<u8>>,
    pub(super) acts: Vec<Action>,
}

impl Form {
    pub(super) fn new(src: &[u8]) -> Self {
        Self { src: src.to_vec(), ..Self::default() }
    }
    pub(super) fn raw(&mut self, s: &[u8]) -> &mut Self {
        self.src.extend_from_slice(s);
        self
    }
    pub(super) fn txt(&mut self, s: &str) -> &mut Self {
        self.src.extend(t(s));
        self
    }
    pub(super) fn item(&mut self, label: Vec<u8>, a: Action) -> &mut Self {
        self.src.extend_from_slice(b"%m");
        self.items.push(label);
        self.acts.push(a);
        self
    }
    /// An item whose `%m` is already in the EXE text.
    pub(super) fn bind(&mut self, label: Vec<u8>, a: Action) -> &mut Self {
        self.items.push(label);
        self.acts.push(a);
        self
    }
    /// `n` digit items for `v`, the most significant first.
    pub(super) fn digits(&mut self, v: u32, n: u32, f: Field) -> &mut Self {
        for k in (0..n).rev() {
            let d = v / 10u32.pow(k) % 10;
            // thousands dot, as in the original's number items (live: recruiting shows "0.000"); a click on a
            // dot steps the digit after it (A/B: the order quantity), so the dot belongs to that digit's item
            let dot = k + 1 < n && (k + 1) % 3 == 0;
            let mut text = if dot { vec![b'.'] } else { vec![] };
            text.push(b'0' + d as u8);
            self.item(text, Action::Step(f, 10i32.pow(k)));
        }
        // the item reserves ((n−1)·adv['.'])/3 + n·adv['0'] (formats §8.6); digits are 15 px, the dot 6:
        // the part not drawn as dots stays empty after the number
        let pad = (2 * (n as i32 - 1) - 6 * ((n as i32 - 1) / 3)).max(0);
        if pad > 0 {
            self.src.extend(format!("${pad}}}").bytes());
        }
        self
    }
    /// `%a Label` with label bytes already in EXE text form.
    pub(super) fn item_bullet_raw(&mut self, label: &[u8], a: Action) -> &mut Self {
        self.gems = true;
        self.src.extend_from_slice(b"$L$2>");
        self.item(b"   ".to_vec(), a);
        // `$B`: a wrapped label is justified (rules-47 §1; live A/B, the ship raid's "Gnade vor Recht")
        self.src.extend_from_slice(b"$E$B$6>");
        self.src.extend_from_slice(label);
        self
    }
    /// `%a Label`: a bullet item and the label as plain text.
    pub(super) fn bullet(&mut self, label: &[u8], a: Action) -> &mut Self {
        let esc: Vec<u8> = label.iter().flat_map(|&b| if b == b'$' || b == b'%' { vec![b, b] } else { vec![b] }).collect();
        self.item_bullet_raw(&esc, a)
    }
    /// `%j Label`: the icon is the item (drawn by the popup code at the item's start), the label plain text.
    pub(super) fn icon_item(&mut self, label: &str, a: Action) -> &mut Self {
        // the icon item reserves its 32 px (formats §8.6 class 0x90); `%j Label` has a space before the label
        self.item(vec![text::PAD_MARK, 32], a).txt(&format!(" {label}"))
    }
    /// EXE dialog text whose `%a` choices carry their labels inline (`%aJa.%aNein.$|`): each
    /// becomes an item with the given action.
    pub(super) fn inline(&mut self, src: &[u8], acts: Vec<Action>) -> &mut Self {
        let mut parts = src.split(|&b| b == b'%');
        self.src.extend(parts.next().unwrap_or_default());
        let mut acts = acts.into_iter();
        self.gems = true;
        for p in parts {
            match p.first() {
                Some(b'a') => {
                    // `%a` = `$L$2>%m$E$B$6>` (rules-28 §4): only the bullet is the item, the text is plain
                    // (live A/B: hovering or clicking the text does nothing in the original)
                    let start = if p[1..].starts_with(b"$L") { 3 } else { 1 };
                    let end = p[start..].iter().position(|&b| b == b'$').map_or(p.len(), |k| k + start);
                    self.item_bullet_raw(&p[start..end], acts.next().unwrap_or(Action::Close));
                    if !p[end..].starts_with(b"$N") {
                        self.src.extend_from_slice(b"$N");
                    }
                    self.src.extend_from_slice(&p[end..]);
                }
                _ => {
                    self.src.push(b'%');
                    self.src.extend_from_slice(p);
                }
            }
        }
        self
    }
    pub(super) fn popup(self, assets: &Assets, x: i32, w: i32, menu: Option<Menu>) -> Popup {
        let refs: Vec<&[u8]> = self.items.iter().map(Vec::as_slice).collect();
        let h = (text::layout(&assets.font, &self.src, &refs, &[], w, &[]).height + if self.gems { 11 } else { 12 }).clamp(80, 400);
        // the EXE sizes text windows in 40 px steps (Spielstand formula, rules-28 §5; save and lender boxes measured)
        let h = (h + 39) / 40 * 40;
        Popup::Choice { rect: [x, 240 - h / 2, w, h], src: self.src, items: self.items, acts: self.acts, menu, gems: self.gems }
    }
    pub(super) fn layout_height(&self, assets: &Assets, w: i32) -> i32 {
        let refs: Vec<&[u8]> = self.items.iter().map(Vec::as_slice).collect();
        text::layout(&assets.font, &self.src, &refs, &[], w, &[]).height
    }
    /// A popup at a fixed rectangle (documented dialogs).
    pub(super) fn popup_at(self, rect: [i32; 4]) -> Popup {
        Popup::Choice { rect, src: self.src, items: self.items, acts: self.acts, menu: None, gems: self.gems }
    }
}

pub(super) enum Popup {
    /// Region map for choosing where to run a plot (Hinterzimmer, original: map with outlines).
    Map(Plot),
    /// Playback of a fight, then the report behind it.
    Battle(Box<battle::BattleView>),
    /// Full-screen `ICONBB` with the announce text (§9.3).
    NextPlayer(Vec<u8>),
    /// Book spread: produced (good, amount), export revenue (None = nothing sold), given away.
    Ertraege { prod: Vec<(u8, u32)>, exports: Option<i64>, given: u32 },
    /// Our event list for everything §9 has no screen for; paged by measured height.
    Report(Vec<String>),
    /// The year-end report (ICONB8, window (100, 126, 440, 300), banner "Ereignisse in Mittelland").
    YearReport(Vec<String>),
    /// Chronicle of the year (rules-06 §7) on the year-end scroll; scrolls like a report (rules-42 §1).
    Chronicle(Vec<u8>),
    /// The charter of a new title (rules-19 §3): desk picture, parchment window with the text, seal at the bottom.
    Award(Vec<u8>),
    /// The testament read at the funeral (rules-17 §5): parchment window (40, 100, 560, 280) over the notary picture.
    Will(Vec<u8>),
    /// The bill page that opens a turn-end report (EXE 0xC06B0..0xC0850), markup ready for the window.
    /// The second field is the cash the banner shows on it (right after paying).
    Bill(Vec<u8>, i32),
    /// The election screen (rules-15 §3.4): place picture, candidates, votes with coins, result.
    Election(Box<Elect>),
    /// A full-screen picture with caption boxes shown one after another, each closed by a click (rules-15 §0.1).
    Scene { pic: u16, boxes: Vec<([i32; 4], Vec<u8>)> },
    /// The court room (ICONC6) with its figures (icon, x, y) and caption boxes (rules-15 §6.3).
    /// A film (FLCFILME) playing over the screen until it ends or is skipped.
    Film(Box<crate::screens::film::Film>),
    /// `anim`: frame range all figures step through, one frame per 100 ms (rules-18 §2)
    Court { pic: u16, figures: Vec<(u16, i32, i32)>, boxes: Vec<([i32; 4], Vec<u8>)>, anim: Option<(usize, usize)> },
    Choice { rect: [i32; 4], src: Vec<u8>, items: Vec<Vec<u8>>, acts: Vec<Action>, menu: Option<Menu>, gems: bool },
}

impl Popup {
    pub(super) fn with_menu(mut self, m: Menu) -> Self {
        if let Popup::Choice { menu, .. } = &mut self {
            *menu = Some(m);
        }
        self
    }

    pub(super) fn window(&self, assets: &Assets, lit: &[usize]) -> Option<Window> {
        Some(match self {
            Popup::Report(lines) => report_window(assets, lines),
            Popup::Bill(src, _) => Window::new(assets, REPORT_BOX, src, &[], &[], &[]).with_scroll(),
            Popup::Scene { boxes, .. } | Popup::Court { boxes, .. } => caption(assets, boxes[0].0, &boxes[0].1),
            Popup::Election(_) => return None,
            Popup::Award(src) => Window::new(assets, [80, 20, 400, 440], src, &[], &[], &[]),
            Popup::Will(src) => Window::new(assets, [40, 100, 560, 280], src, &[], &[], &[]),
            Popup::Chronicle(src) => Window::new(assets, YEAR_BOX, src, &[], &[], &[]).with_scroll(),
            Popup::YearReport(lines) => Window::new(assets, YEAR_BOX, &report_src(lines), &[], &[], &[]).with_scroll(),
            Popup::Choice { rect, src, items, gems, menu, .. } => {
                let refs: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
                let w = Window::new(assets, *rect, src, &refs, &[], lit).with_text_dy(if *gems { GEM_DY } else { 0 });
                // a menu printed into the turn-end report window keeps its scroll frame and is scrolled up until its
                // last line ends at the window bottom, to the pixel (rules-63 §2.3; live A/B 2026-11-22: 94 px); the
                // donation and army dialogs are scrolling text windows too (rules-38 §2.3, §2.6, §2.7: style 0xA810)
                if *rect == REPORT_BOX || *rect == YEAR_BOX || matches!(menu, Some(Menu::PrivCity(_) | Menu::PrivArmy(_) | Menu::PrivAsk(9))) {
                    let over = (w.laid.height - rect[3]).max(0);
                    w.with_scroll().with_text_dy(GEM_DY - over)
                } else {
                    w
                }
            }
            _ => return None,
        })
    }
}
