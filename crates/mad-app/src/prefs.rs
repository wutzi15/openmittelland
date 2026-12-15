//! Modern options ("Extras"): ours only; the defaults are the game as before. Kept in `prefs.txt` next to our saves, never in
//! CONFIG.DAT or GAMEn.DAT, so the original still reads every file we write and the default game stays the original.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    De,
    En,
}

/// How the 640x480 picture is scaled to the window ("Bild").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Look {
    /// Every pixel a block, as before the option.
    #[default]
    Original,
    /// Bilinear: soft.
    Smooth,
    /// The glyphs of the game's fonts smoothed with MMPX, the pictures as in `Original`.
    Text,
    /// The whole picture through MMPX.
    Mmpx,
}

impl Look {
    const NAMES: [(&'static str, Look); 4] = [("original", Look::Original), ("smooth", Look::Smooth), ("text", Look::Text), ("mmpx", Look::Mmpx)];

    /// The pref value; `xbrz` (the scaler before MMPX) reads as `Mmpx`.
    pub fn parse(s: &str) -> Self {
        let s = if s == "xbrz" { "mmpx" } else { s };
        Self::NAMES.iter().find(|n| n.0 == s).map_or(Look::Original, |n| n.1)
    }

    pub fn name(self) -> &'static str {
        Self::NAMES.iter().find(|n| n.1 == self).map_or("original", |n| n.0)
    }

    /// The next value of the Extras row.
    pub fn next(self) -> Self {
        Self::NAMES[(Self::NAMES.iter().position(|n| n.1 == self).unwrap_or(0) + 1) % 4].1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub fullscreen: bool,
    /// Scale by whole multiples only (sharp pixels, black borders; on by default, as before the option).
    pub integer_scale: bool,
    /// Smoothed picture or text on large windows.
    pub look: Look,
    /// Logic ticks per real tick: 1 = original speed, up to 4.
    pub speed: u8,
    /// Autosave every n years into the rolling history; 0 = off.
    pub autosave_years: u8,
    /// Number of rolling history saves kept.
    pub history: u8,
    /// "Spielstand-Vorschau": a thumbnail, the year, the houses and the time beside the save slots (`preview.rs`).
    pub save_preview: bool,
    /// "Rückgängig": the turn end can be taken back once.
    pub undo: bool,
    pub tooltips: bool,
    /// Tooltips as one line at the bottom of the screen instead of a box at the pointer.
    pub tip_line: bool,
    /// Keyboard shortcuts: Kontor keys, Space/Enter end the turn, 1-9 pick a menu line, ? lists them.
    pub shortcuts: bool,
    /// Warnings before debt seizure, loans due and similar.
    pub warnings: bool,
    /// Language of our own texts (the original's texts stay as in the user's game files).
    pub lang: Lang,
    /// Production helper on the branch screen: best ratio, means needed, expected yield.
    pub production_help: bool,
    /// House rule: debt stage 5 always goes to the jury instead of rolling for the last branch.
    pub debt_mercy: bool,
    /// House rule: production orders up to 255 workers (the order byte) instead of 40.
    pub more_workers: bool,
    /// New game: ask for the game number (fixed seed, daily game) before the player setup.
    pub seed_choice: bool,
    /// "Netzwerkspiel" in the start menu: host or join a hot-seat game over the LAN (`net.rs`).
    pub network: bool,
    /// "Alles verkaufen" at the Kontor: one action sells every branch's stock locally.
    pub sell_all: bool,
    /// "Bilanz" window: net worth, cash and branch results of the past years (Kontor key B).
    pub ledger: bool,
    /// "Preise" table: every good in every city (Kontor key P).
    pub price_table: bool,
    /// "Chronik" window: every report line of this session, newest first (Kontor key L).
    pub event_log: bool,
    /// Order templates on the branch screen: key C copies the four slots, key E pastes them.
    pub order_copy: bool,
    /// A Ja/Nein question before irreversible actions the original runs at once (bribe, blackmail, spies, …).
    pub confirmations: bool,
    /// Office info: resting on an office in the office tree tells who appoints it, the applicants and the likely vote.
    pub office_info: bool,
    /// Court, funeral, election and dismissal scenes: Space skips them (the questions are still asked, the dice are the same).
    pub skip_trial: bool,
    /// Auction: Tab resolves the current lot without you, at once (the computers bid as if you kept silent).
    pub skip_lot: bool,
    /// Newspaper contest: names for the disciplines Salz..Waffen, which the original's table leaves without one.
    pub contest_names: bool,
    /// House rule: the eldest living child inherits when no main heir is named.
    pub auto_heir: bool,
    /// House rule: bulk sales lower the price within the turn.
    pub slippage: bool,
    /// House rule: computer persons with a branch produce and sell goods.
    pub rival_traders: bool,
    /// House rule: endowments (a public building in a city with a branch of yours).
    pub late_sinks: bool,
    pub auto_repair: bool,
    pub reactivate: bool,
    /// A Ja/Nein question before a purchase that leaves the cash below 0; the branch panel's "Kosten" in red when the confirmed orders exceed the cash.
    pub cost_guard: bool,
    /// Kreditbuch: one line with the total debt, the interest per year and the next due year.
    pub loan_summary: bool,
    /// Hot seat: the turn-end report names its reader when more than one human plays.
    pub report_header: bool,
    /// Music from the original MIDI songs through a SoundFont instead of the OGG soundtrack.
    pub midi_music: bool,
    /// "Statistik" window: line charts of net worth, prices and branches over the years (Kontor key J).
    pub stats: bool,
    /// Network game: the port hosted on (1024-65535; `--host PORT` overrides it for one run).
    pub net_port: u16,
    /// Network game: ask the router by UPnP to forward the port when hosting.
    pub net_upnp: bool,
    /// Network game: the address joined last, prefilled on the join screen.
    pub net_last_join: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            fullscreen: false,
            integer_scale: true,
            look: Look::Original,
            speed: 1,
            autosave_years: 0,
            history: 10,
            save_preview: false,
            undo: false,
            tooltips: false,
            tip_line: false,
            shortcuts: false,
            warnings: false,
            lang: Lang::De,
            production_help: false,
            debt_mercy: false,
            more_workers: false,
            seed_choice: false,
            network: false,
            sell_all: false,
            ledger: false,
            price_table: false,
            event_log: false,
            order_copy: false,
            confirmations: false,
            office_info: false,
            skip_trial: false,
            skip_lot: false,
            contest_names: false,
            auto_heir: false,
            slippage: false,
            rival_traders: false,
            late_sinks: false,
            auto_repair: false,
            reactivate: false,
            cost_guard: false,
            loan_summary: false,
            report_header: false,
            midi_music: false,
            stats: false,
            net_port: crate::net::PORT,
            net_upnp: true,
            net_last_join: String::new(),
        }
    }
}

impl Prefs {
    pub fn load(dir: &Path) -> Self {
        let mut p = Self::default();
        let Ok(s) = std::fs::read_to_string(dir.join("prefs.txt")) else { return p };
        for (k, v) in s.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            let b = v == "1";
            let n = v.parse().unwrap_or(0);
            match k {
                "fullscreen" => p.fullscreen = b,
                "integer_scale" => p.integer_scale = b,
                "look" => p.look = Look::parse(v),
                "speed" => p.speed = n.clamp(1, 4),
                "autosave_years" => p.autosave_years = n,
                "history" => p.history = n.max(1),
                "save_preview" => p.save_preview = b,
                "undo" => p.undo = b,
                "tooltips" => p.tooltips = b,
                "tip_line" => p.tip_line = b,
                "shortcuts" => p.shortcuts = b,
                "warnings" => p.warnings = b,
                "lang" => p.lang = if v == "en" { Lang::En } else { Lang::De },
                "production_help" => p.production_help = b,
                "debt_mercy" => p.debt_mercy = b,
                "more_workers" => p.more_workers = b,
                "seed_choice" => p.seed_choice = b,
                "network" => p.network = b,
                "sell_all" => p.sell_all = b,
                "ledger" => p.ledger = b,
                "price_table" => p.price_table = b,
                "event_log" => p.event_log = b,
                "order_copy" => p.order_copy = b,
                "confirmations" => p.confirmations = b,
                "office_info" => p.office_info = b,
                "skip_trial" => p.skip_trial = b,
                "skip_lot" => p.skip_lot = b,
                "contest_names" => p.contest_names = b,
                "auto_heir" => p.auto_heir = b,
                "slippage" => p.slippage = b,
                "rival_traders" => p.rival_traders = b,
                "late_sinks" => p.late_sinks = b,
                "auto_repair" => p.auto_repair = b,
                "reactivate" => p.reactivate = b,
                "cost_guard" => p.cost_guard = b,
                "loan_summary" => p.loan_summary = b,
                "report_header" => p.report_header = b,
                "midi_music" => p.midi_music = b,
                "stats" => p.stats = b,
                "net_port" => p.net_port = v.parse().ok().filter(|&n| n >= 1024).unwrap_or(crate::net::PORT),
                "net_upnp" => p.net_upnp = b,
                "net_last_join" => p.net_last_join = v.to_string(),
                _ => {}
            }
        }
        p
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let b = |v: bool| if v { 1 } else { 0 };
        let mut s = format!(
            "fullscreen={}\ninteger_scale={}\nspeed={}\nautosave_years={}\nhistory={}\nundo={}\ntooltips={}\nshortcuts={}\nwarnings={}\nlang={}\nproduction_help={}\ndebt_mercy={}\nmore_workers={}\nseed_choice={}\nsell_all={}\nledger={}\nprice_table={}\nevent_log={}\norder_copy={}\nconfirmations={}\noffice_info={}\nskip_trial={}\nskip_lot={}\ncontest_names={}\ntip_line={}\nauto_heir={}\nslippage={}\nrival_traders={}\nlate_sinks={}\nauto_repair={}\nreactivate={}\ncost_guard={}\nloan_summary={}\nreport_header={}\nmidi_music={}\nlook={}\nnetwork={}\nnet_port={}\nnet_upnp={}\nnet_last_join={}\n",
            b(self.fullscreen),
            b(self.integer_scale),
            self.speed,
            self.autosave_years,
            self.history,
            b(self.undo),
            b(self.tooltips),
            b(self.shortcuts),
            b(self.warnings),
            if self.lang == Lang::En { "en" } else { "de" },
            b(self.production_help),
            b(self.debt_mercy),
            b(self.more_workers),
            b(self.seed_choice),
            b(self.sell_all),
            b(self.ledger),
            b(self.price_table),
            b(self.event_log),
            b(self.order_copy),
            b(self.confirmations),
            b(self.office_info),
            b(self.skip_trial),
            b(self.skip_lot),
            b(self.contest_names),
            b(self.tip_line),
            b(self.auto_heir),
            b(self.slippage),
            b(self.rival_traders),
            b(self.late_sinks),
            b(self.auto_repair),
            b(self.reactivate),
            b(self.cost_guard),
            b(self.loan_summary),
            b(self.report_header),
            b(self.midi_music),
            self.look.name(),
            b(self.network),
            self.net_port,
            b(self.net_upnp),
            self.net_last_join,
        );
        s.push_str(&format!("save_preview={}\nstats={}\n", b(self.save_preview), b(self.stats)));
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("prefs.txt"), s)
    }

    /// Our own UI text in the chosen language.
    pub fn tr<'a>(&self, de: &'a str, en: &'a str) -> &'a str {
        if self.lang == Lang::En { en } else { de }
    }

    /// The sim's house rules from these options.
    pub fn house(&self) -> mad_sim::state::House {
        mad_sim::state::House { debt_mercy: self.debt_mercy, max_workers: if self.more_workers { 255 } else { 40 }, auto_heir: self.auto_heir, slippage: self.slippage, rival_traders: self.rival_traders, late_sinks: self.late_sinks, auto_repair: self.auto_repair, reactivate: self.reactivate }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("mad-prefs-{}", std::process::id()));
        let p = Prefs { speed: 3, autosave_years: 5, lang: Lang::En, shortcuts: true, debt_mercy: true, seed_choice: true, ledger: true, event_log: true, confirmations: true, office_info: true, skip_trial: true, skip_lot: true, contest_names: true, tip_line: true, auto_heir: true, slippage: true, rival_traders: true, late_sinks: true, auto_repair: true, reactivate: true, cost_guard: true, loan_summary: true, report_header: true, midi_music: true, look: Look::Text, network: true, net_port: 17000, net_upnp: false, net_last_join: "192.168.2.10:17000".into(), ..Prefs::default() };
        p.save(&dir).unwrap();
        assert_eq!(Prefs::load(&dir), p);
        let h = p.house();
        assert!(h.debt_mercy && h.auto_heir && h.slippage && h.rival_traders && h.late_sinks && h.auto_repair && h.reactivate && h.max_workers == 40);
        assert!(Prefs::default().house() == mad_sim::state::House::default());
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(Prefs::load(&dir), Prefs::default());
        // a port out of range reads as the default
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prefs.txt"), "net_port=80\n").unwrap();
        assert_eq!(Prefs::load(&dir).net_port, crate::net::PORT);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_preview_round_trip() {
        let dir = std::env::temp_dir().join(format!("mad-prefs-preview-{}", std::process::id()));
        let p = Prefs { save_preview: true, ..Prefs::default() };
        p.save(&dir).unwrap();
        assert_eq!(Prefs::load(&dir), p);
        Prefs::default().save(&dir).unwrap();
        assert!(!Prefs::load(&dir).save_preview);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn stats_round_trip() {
        let dir = std::env::temp_dir().join(format!("mad-prefs-stats-{}", std::process::id()));
        let p = Prefs { stats: true, ..Prefs::default() };
        p.save(&dir).unwrap();
        assert_eq!(Prefs::load(&dir), p);
        Prefs::default().save(&dir).unwrap();
        assert!(!Prefs::load(&dir).stats);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn look_names() {
        assert_eq!(Look::parse("mmpx"), Look::Mmpx);
        assert_eq!(Look::parse("xbrz"), Look::Mmpx);
        assert_eq!(Look::Mmpx.name(), "mmpx");
        assert_eq!(Look::Mmpx.next(), Look::Original);
    }
}
