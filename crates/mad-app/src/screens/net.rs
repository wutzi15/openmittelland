//! Ours (Extras "Netzwerkspiel", `crate::net`): the screens of a network game. `NetHost` wraps whatever screen the
//! host shows (menus, player setup, the game), gives it the input of the machine whose player is due and sends the
//! picture out; `NetClient` shows that picture and sends this machine's input; `Join` asks for the address and the
//! join code.

use super::{Ctx, Next, Screen, Window, backdrop, menu, placeholder::Placeholder};
use crate::{
    assets::Assets,
    audio::Sound,
    gfx::{Frame, rgb555},
    input::{Cursor, Event, Input, Key, cp437},
    net::{Client, Ctl, Host, Note, Upnp},
    prefs::Prefs,
    text,
};
use std::{cell::RefCell, sync::mpsc::Receiver};

/// The host draws the picture for the others this often (ms), whether or not its own window is being drawn.
const FRAME_MS: u32 = 30;

const BOX: [i32; 4] = [100, 140, 440, 200];
const SETTINGS_BOX: [i32; 4] = [60, 90, 520, 360];
const NOTE_MS: u32 = 5000;

/// Markup of ours to the font's bytes.
fn cp(s: &str) -> Vec<u8> {
    s.chars().filter_map(cp437).collect()
}

/// Foreign text (an address, a name, an error) as plain text inside markup.
fn esc(s: &str) -> Vec<u8> {
    cp(&s.replace('$', "$$").replace('%', "%%"))
}

fn banner(assets: &Assets) -> Vec<u8> {
    assets.text(menu::addr::TITLE)
}

/// Player numbers of a seat mask: "2" or "2, 3".
fn numbers(seats: u8) -> String {
    (0..6).filter(|k| seats >> k & 1 != 0).map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(", ")
}

/// A parchment line along the bottom edge.
fn strip(frame: &mut Frame, assets: &Assets, s: &str) {
    let laid = text::layout(&assets.font, &[b"$t$L".as_slice(), &s.split('\n').map(esc).collect::<Vec<_>>().join(&b"$N"[..])].concat(), &[], &[], 644, &[]);
    let h = laid.height + 6;
    let y = 480 - h;
    frame.fill_rgb([0, y, 640, h], [52, 30, 10]);
    frame.fill_rgb([0, y + 1, 640, h - 1], [232, 210, 160]);
    text::draw(frame, &assets.font, &laid, -2, y - 2);
}

/// The start menu's text and items.
fn menu_parts(p: &Prefs) -> (Vec<u8>, Vec<Vec<u8>>) {
    let text = cp(&format!("$Z$C^ {} _$Z$C%m$N%m$N%m$N", p.tr("Netzwerkspiel", "Network game")));
    (text, [p.tr("Spiel eröffnen", "Host a game"), p.tr("Spiel beitreten", "Join a game"), p.tr("Einstellungen", "Settings")].map(cp).to_vec())
}

/// "Netzwerkspiel" of the start menu: host a game, join one, or the network settings.
pub fn menu(assets: &Assets) -> Box<dyn Screen> {
    let (text, items) = menu_parts(&assets.prefs.borrow());
    Box::new(menu::Dialog::new(banner(assets), BOX, text, items, |k, ctx| match k {
        Some(0) => {
            let inner = menu::main_menu(ctx);
            let port = ctx.assets.prefs.borrow().net_port;
            Next::Go(host(ctx, port, inner))
        }
        Some(1) => Next::Go(Box::new(Join::new(ctx.assets.prefs.borrow().net_last_join.clone(), String::new(), 0b10))),
        Some(_) => Next::Go(Box::new(Settings::new(ctx.assets))),
        None => Next::Go(menu::main_menu(ctx)),
    }))
}

/// Starts hosting on `port` around `inner` (the start menu, or whatever `--host` starts with); asks the router by
/// UPnP unless the network settings say not to.
pub fn host(ctx: &mut Ctx, port: u16, inner: Box<dyn Screen>) -> Box<dyn Screen> {
    match Host::start(port) {
        Ok(mut h) => {
            if ctx.assets.prefs.borrow().net_upnp {
                h.open_router();
            }
            let (tx, sounds) = std::sync::mpsc::channel();
            ctx.audio.tap = Some(tx);
            let mut s = NetHost::new(inner, h, sounds, ctx.assets);
            s.hello(ctx.assets);
            Box::new(s)
        }
        Err(e) => Box::new(Placeholder::new(&format!("Netzwerkspiel: {e}"))),
    }
}

pub struct NetHost {
    inner: Box<dyn Screen>,
    host: Host,
    sounds: Receiver<Sound>,
    /// The picture for the others and the time since it was drawn.
    frame: Frame,
    since: u32,
    /// The line at the bottom edge and how long it stays (ms).
    note: (String, u32),
    /// Who was in control and whose turn it was when the note last told.
    last: (Ctl, String),
}

impl NetHost {
    fn new(inner: Box<dyn Screen>, host: Host, sounds: Receiver<Sound>, assets: &Assets) -> Self {
        Self { inner, host, sounds, frame: Frame::new(assets.palette), since: 0, note: (String::new(), 0), last: (Ctl::Local, String::new()) }
    }

    /// The addresses to join at, the join code and who is connected.
    fn hello(&mut self, assets: &Assets) {
        let h = &self.host;
        let lan = crate::net::local_ip().unwrap_or_else(|| "?".into());
        let at = format!("{lan}:{}", h.port);
        let p = assets.prefs.borrow();
        let forward = forward(&p, h.port, &lan);
        let internet = match &h.external {
            None if !h.asked() => format!("{} {forward}", p.tr("Internet: UPnP aus,", "Internet: UPnP off,")),
            None => p.tr("Internet: Router wird gefragt (UPnP) ...", "Internet: asking the router (UPnP) ...").to_string(),
            Some(Upnp::Open(a)) => format!("Internet: {a} (UPnP)"),
            Some(Upnp::Silent) => format!("{} {forward}", p.tr("Internet: Router antwortet nicht auf UPnP,", "Internet: the router does not answer UPnP,")),
            Some(Upnp::Error(e)) => format!("Internet: UPnP {} ({}), {forward}", p.tr("Fehler", "error"), short(e)),
        };
        self.note = (
            format!("{} {at}\nCode: {}\n{internet}\n{} {}. F8 {}.", p.tr("Netzwerkspiel unter", "Network game at"), h.code, h.clients(), p.tr("verbunden", "connected"), p.tr("trennt den Spieler am Zug", "drops the player in turn")),
            3 * NOTE_MS,
        );
    }
}

impl Screen for NetHost {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, dt: u32) -> Next {
        for s in self.sounds.try_iter() {
            self.host.sound(s);
        }
        for e in &input.events {
            match e {
                Event::Key(Key::Fn(8)) => self.host.kick(),
                Event::Key(Key::Fn(9)) => self.hello(ctx.assets),
                _ => {}
            }
        }
        let seats = self.inner.seats();
        let h = &mut self.host;
        let routed = h.route(input, seats.as_ref(), dt);
        let p = ctx.assets.prefs.borrow();
        self.note.1 = self.note.1.saturating_sub(dt);
        let mut router = false;
        for n in h.notes.drain(..) {
            let text = match n {
                Note::Router => {
                    router = true;
                    continue;
                }
                Note::Joined(a, 0) => format!("{a} {}", p.tr("schaut zu", "is watching")),
                Note::Joined(a, s) => format!("{a} {} {}", p.tr("spielt Spieler", "plays player"), numbers(s)),
                Note::Left(a, 0) => format!("{a} {}", p.tr("ist gegangen", "has left")),
                Note::Left(a, s) => format!("{a} {}: {} {} {}", p.tr("ist gegangen", "has left"), p.tr("Spieler", "player"), numbers(s), p.tr("wird hier gespielt", "is played here")),
            };
            self.note = (text, NOTE_MS);
        }
        // whose turn it is, when the machine in control changes
        let now = (h.ctl, h.turn.clone());
        if now != self.last && h.clients() > 0 {
            if now.0 != self.last.0 && !now.1.is_empty() {
                let text = match now.0 {
                    Ctl::Peer(_) => format!("{} {}", now.1, p.tr("ist am Zug (im Netz)", "is playing (remote)")),
                    _ => format!("{} {}", now.1, p.tr("ist hier am Zug", "plays at this machine")),
                };
                self.note = (text, NOTE_MS);
            }
            self.last = now;
        }
        drop(p);
        if router {
            self.hello(ctx.assets);
        }
        self.inner.set_remote(self.host.remote);
        match self.inner.update(ctx, &routed, dt) {
            Next::Go(s) => self.inner = s,
            Next::Stay => {}
            Next::Quit => return Next::Quit,
        }
        // drawn here, not in `draw`: a hidden or minimised host window is not redrawn, the others still see the game
        self.since += dt;
        if self.host.clients() > 0 && self.since >= FRAME_MS {
            self.since = 0;
            let cursor = self.inner.draw(&mut self.frame, ctx.assets, self.host.mouse);
            self.host.publish(&self.frame, cursor);
        }
        Next::Stay
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        let h = &self.host;
        let local = !matches!(h.ctl, Ctl::Peer(_));
        let cursor = self.inner.draw(frame, assets, if h.ctl == Ctl::Local { mouse } else { h.mouse });
        // the host's own additions: the remote player's pointer and the note, drawn with this machine's icons and
        // font, which are hicolor in hicolor mode while a film leaves an 8-bit frame
        if assets.hicolor && (self.note.1 > 0 || !local && cursor.is_some()) {
            frame.make_hicolor();
        }
        if !local && let Some(c) = cursor {
            frame.blit(&assets.icon(c.icon())[0], h.mouse.0, h.mouse.1);
        }
        if self.note.1 > 0 {
            strip(frame, assets, &self.note.0);
        }
        cursor.filter(|_| local)
    }

    fn on_close(&mut self, assets: &Assets) {
        self.inner.on_close(assets);
    }
}

/// The address, join code and player numbers to join with.
pub struct Join {
    /// The address and the code as typed.
    typed: [Vec<u8>; 2],
    /// The field that takes the keys (0 address, 1 code; Tab or a click switches).
    field: usize,
    /// Bit k = player k + 1.
    seats: u8,
    err: Option<String>,
}

impl Join {
    pub fn new(addr: String, code: String, seats: u8) -> Self {
        Self { typed: [addr.into_bytes(), code.into_bytes()], field: 0, seats, err: None }
    }

    /// Items: 0 the address, 1 the code, 2..=7 the player numbers, 8 connect.
    fn window(&self, assets: &Assets, hover: Option<usize>) -> Window {
        let p = assets.prefs.borrow();
        let mut text = cp(&format!("$Z$C^ {} _$Z$C%m$N%m$N{}  %m %m %m %m %m %m$N$Z%m", p.tr("Spiel beitreten", "Join a game"), p.tr("als Spieler", "as player")));
        if let Some(e) = &self.err {
            text.extend(b"$N$Z");
            text.extend(esc(e));
        }
        let field = |de, en, k: usize| esc(&format!("{}: {}", p.tr(de, en), String::from_utf8_lossy(&self.typed[k])));
        let mut items = vec![field("Adresse", "Address", 0), field("Code", "Code", 1)];
        items.extend((1..=6u8).map(|n| vec![b'0' + n]));
        items.push(cp(p.tr("Verbinden", "Connect")));
        let lit: Vec<usize> = (2..=7).filter(|k| self.seats >> (k - 2) & 1 != 0).chain(hover).collect();
        Window::new(assets, BOX, &text, &items.iter().map(Vec::as_slice).collect::<Vec<_>>(), &[], &lit)
    }

    fn connect(&mut self, assets: &Assets) -> Next {
        let [addr, code] = self.typed.each_ref().map(|t| String::from_utf8_lossy(t).into_owned());
        match Client::connect(&addr, self.seats, &code) {
            Ok(c) => {
                let mut p = assets.prefs.borrow_mut();
                if p.net_last_join != addr {
                    p.net_last_join = addr.clone();
                    let _ = p.save(&assets.user_saves);
                }
                drop(p);
                Next::Go(Box::new(NetClient::new(c, addr, code, assets)))
            }
            Err(e) => {
                self.err = Some(e);
                Next::Stay
            }
        }
    }
}

impl Screen for Join {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, _: u32) -> Next {
        for e in &input.events {
            match *e {
                Event::Left(x, y) => match self.window(ctx.assets, None).item_at((x, y)) {
                    Some(k @ 0..=1) => self.field = k,
                    Some(k @ 2..=7) => self.seats ^= 1 << (k - 2),
                    Some(8) => return self.connect(ctx.assets),
                    _ => {}
                },
                Event::Key(Key::Tab) => self.field ^= 1,
                Event::Key(Key::Enter) => return self.connect(ctx.assets),
                Event::Key(Key::Char(c)) if (c.is_ascii_alphanumeric() || b".:-".contains(&c)) && self.typed[self.field].len() < 40 => self.typed[self.field].push(c),
                Event::Key(Key::Backspace) => _ = self.typed[self.field].pop(),
                Event::Right(..) | Event::Key(Key::Escape) => return Next::Go(menu(ctx.assets)),
                _ => {}
            }
        }
        Next::Stay
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        backdrop(frame, assets, &banner(assets), &[]);
        let hover = self.window(assets, None).item_at(mouse);
        let w = self.window(assets, hover);
        w.draw(frame, assets);
        let it = w.item_rect(self.field);
        text::draw_caret(frame, &assets.font, it.x + it.w, it.y);
        Some(Cursor::Arrow)
    }
}

/// A router's error, cut to fit a line.
fn short(e: &str) -> String {
    e.chars().take(40).collect()
}

/// "TCP-Port N an <lan> weiterleiten".
fn forward(p: &Prefs, port: u16, lan: &str) -> String {
    if p.lang == crate::prefs::Lang::En { format!("forward TCP port {port} to {lan}") } else { format!("TCP-Port {port} an {lan} weiterleiten") }
}

/// What "Router prüfen" found, in plain words; `lan` is the address to forward to.
fn router_text(p: &Prefs, r: &Upnp, port: u16, lan: &str) -> String {
    match r {
        Upnp::Open(a) => format!("{} {a}. {}", p.tr("UPnP geht. Aus dem Internet:", "UPnP works. From the internet:"), p.tr("Die Test-Weiterleitung ist wieder entfernt.", "The test mapping is removed again.")),
        Upnp::Silent => format!("{} {}.", p.tr("Der Router antwortet nicht auf UPnP. Im Router UPnP einschalten oder", "The router does not answer UPnP. Switch UPnP on in the router or"), forward(p, port, lan)),
        Upnp::Error(e) => format!("{} {}", p.tr("Der Router meldet einen Fehler:", "The router reports an error:"), short(e)),
    }
}

/// Network settings ("Einstellungen" of the network menu): the port, UPnP on or off, this machine's addresses, and a
/// check of the router. Every change is saved to prefs.txt at once.
pub struct Settings {
    /// The port as typed (the pref changes only while it is valid).
    port: Vec<u8>,
    ips: Vec<String>,
    /// The one `local_ip` picks (the host's "join at" line and the forwarding target).
    lan: String,
    check: Option<Receiver<Upnp>>,
    /// The last check's result, or a save error.
    said: Option<String>,
}

impl Settings {
    pub fn new(assets: &Assets) -> Self {
        let port = assets.prefs.borrow().net_port.to_string().into_bytes();
        Self { port, ips: crate::net::lan_ips(), lan: crate::net::local_ip().unwrap_or_else(|| "?".into()), check: None, said: None }
    }

    fn typed_port(&self) -> Option<u16> {
        std::str::from_utf8(&self.port).ok()?.parse().ok().filter(|&n| n >= 1024)
    }

    /// Items: 0 the port, 1 UPnP, 2 check the router.
    fn window(&self, assets: &Assets, hover: Option<usize>) -> Window {
        let p = assets.prefs.borrow();
        let mut text = cp(&format!("$Z$C^ {} _$Z$C%m$N", p.tr("Netzwerk-Einstellungen", "Network settings")));
        if self.typed_port().is_none() {
            text.extend(cp("(Port 1024-65535)$N"));
        }
        text.extend(cp(&format!("%m$N$Z{}$N", p.tr("Adressen dieses Rechners:", "Addresses of this machine:"))));
        for ip in &self.ips {
            let mark = if *ip == self.lan { format!("  ({})", p.tr("Standard", "default")) } else { String::new() };
            text.extend(esc(&format!("{ip}{mark}")));
            text.extend(b"$N");
        }
        if self.ips.is_empty() {
            text.extend(cp(&format!("{}$N", p.tr("keine", "none"))));
        }
        text.extend(b"$Z%m$N");
        let said = match &self.check {
            Some(_) => Some(p.tr("Router wird gefragt (UPnP) ...", "Asking the router (UPnP) ...").to_string()),
            None => self.said.clone(),
        };
        if let Some(s) = said {
            text.extend(b"$C");
            text.extend(esc(&s));
        }
        let items = [
            esc(&format!("Port: {}", String::from_utf8_lossy(&self.port))),
            cp(&format!("UPnP: {}", if p.net_upnp { p.tr("Ein", "On") } else { p.tr("Aus", "Off") })),
            cp(p.tr("Router prüfen", "Check router")),
        ];
        Window::new(assets, SETTINGS_BOX, &text, &items.iter().map(Vec::as_slice).collect::<Vec<_>>(), &[], &hover.into_iter().collect::<Vec<_>>())
    }

    /// Takes the typed port when it is valid, and saves.
    fn save(&mut self, assets: &Assets) {
        let mut p = assets.prefs.borrow_mut();
        if let Some(n) = self.typed_port() {
            p.net_port = n;
        }
        if let Err(e) = p.save(&assets.user_saves) {
            self.said = Some(format!("prefs.txt: {e}"));
        }
    }
}

impl Screen for Settings {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, _: u32) -> Next {
        if let Some(r) = self.check.as_ref().and_then(|c| c.try_recv().ok()) {
            self.check = None;
            self.said = Some(router_text(&ctx.assets.prefs.borrow(), &r, ctx.assets.prefs.borrow().net_port, &self.lan));
        }
        for e in &input.events {
            match *e {
                Event::Left(x, y) => match self.window(ctx.assets, None).item_at((x, y)) {
                    Some(1) => {
                        ctx.assets.prefs.borrow_mut().net_upnp ^= true;
                        self.save(ctx.assets);
                    }
                    Some(2) if self.check.is_none() => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let port = ctx.assets.prefs.borrow().net_port;
                        std::thread::spawn(move || tx.send(crate::net::check_router(port)));
                        self.check = Some(rx);
                    }
                    _ => {}
                },
                Event::Key(Key::Char(c)) if c.is_ascii_digit() && self.port.len() < 5 => {
                    self.port.push(c);
                    self.save(ctx.assets);
                }
                Event::Key(Key::Backspace) => {
                    self.port.pop();
                    self.save(ctx.assets);
                }
                Event::Right(..) | Event::Key(Key::Escape) => return Next::Go(menu(ctx.assets)),
                _ => {}
            }
        }
        Next::Stay
    }

    fn draw(&self, frame: &mut Frame, assets: &Assets, mouse: (i32, i32)) -> Option<Cursor> {
        backdrop(frame, assets, &banner(assets), &[]);
        let hover = self.window(assets, None).item_at(mouse);
        let w = self.window(assets, hover);
        w.draw(frame, assets);
        let it = w.item_rect(0);
        text::draw_caret(frame, &assets.font, it.x + it.w, it.y);
        Some(Cursor::Arrow)
    }
}

pub struct NetClient {
    c: Client,
    addr: String,
    /// The join code, for the join screen when the connection ends.
    code: String,
    note: (String, u32),
    /// (may act, whose turn) when the note last told.
    last: (bool, String),
    /// RGB555 to this machine's palette, built when a hicolor host meets an 8-bit client.
    nearest: RefCell<Vec<u8>>,
}

impl NetClient {
    pub fn new(c: Client, addr: String, code: String, assets: &Assets) -> Self {
        let p = assets.prefs.borrow();
        let who = if c.seats == 0 { p.tr("Zuschauer", "watching").to_string() } else { format!("{} {}", p.tr("Spieler", "player"), numbers(c.seats)) };
        let note = (format!("{} {addr}: {who}  (F10 {})", p.tr("Verbunden mit", "Connected to"), p.tr("trennt", "leaves")), NOTE_MS);
        Self { c, addr, code, note, last: (false, String::new()), nearest: RefCell::new(vec![]) }
    }
}

impl Screen for NetClient {
    fn update(&mut self, ctx: &mut Ctx, input: &Input, dt: u32) -> Next {
        ctx.audio.tap = None;
        if input.events.contains(&Event::Key(Key::Fn(10))) {
            return Next::Go(menu::main_menu(ctx));
        }
        self.c.poll(input, dt);
        for s in self.c.sounds.drain(..) {
            match s {
                Sound::Song(n) => ctx.audio.play_song(ctx.music_dir.as_deref(), n),
                Sound::Wav(w) => ctx.audio.play_wav(w),
            }
        }
        let p = ctx.assets.prefs.borrow();
        if self.c.lost {
            let mut j = Join::new(self.addr.clone(), self.code.clone(), self.c.seats);
            j.err = Some(p.tr("Die Verbindung ist beendet.", "The connection has ended.").to_string());
            return Next::Go(Box::new(j));
        }
        self.note.1 = self.note.1.saturating_sub(dt);
        let now = (self.c.active, self.c.turn.clone());
        if now != self.last {
            if !now.1.is_empty() {
                let text = if now.0 { format!("{}: {}", now.1, p.tr("du bist am Zug", "it is your turn")) } else { format!("{} {}", now.1, p.tr("ist am Zug", "is playing")) };
                self.note = (text, NOTE_MS);
            }
            self.last = now;
        }
        if input.events.contains(&Event::Key(Key::Fn(9))) {
            self.note.1 = NOTE_MS;
        }
        Next::Stay
    }

    /// The host's picture in this machine's colour mode, so its own pointer and font fit.
    fn draw(&self, frame: &mut Frame, assets: &Assets, _: (i32, i32)) -> Option<Cursor> {
        let s = &self.c.shot;
        frame.hicolor = assets.hicolor;
        frame.palette = if s.hicolor || assets.hicolor { assets.palette } else { s.palette };
        match (s.hicolor, assets.hicolor) {
            (a, b) if a == b => frame.pixels.copy_from_slice(&s.pixels),
            (false, _) => frame.pixels.iter_mut().zip(&s.pixels).for_each(|(o, &p)| *o = rgb555(s.palette[p as usize & 255])),
            (true, _) => {
                let mut lut = self.nearest.borrow_mut();
                if lut.is_empty() {
                    let comp = |v: usize| [(v >> 10 & 31) << 3, (v >> 5 & 31) << 3, (v & 31) << 3].map(|c| c as i32);
                    *lut = (0..1 << 15).map(|v| (0..256).min_by_key(|&i| (0..3).map(|k| (assets.palette[i][k] as i32 - comp(v)[k]).pow(2)).sum::<i32>()).unwrap_or(0) as u8).collect();
                }
                frame.pixels.iter_mut().zip(&s.pixels).for_each(|(o, &p)| *o = lut[p as usize & 0x7FFF] as u16);
            }
        }
        if !self.c.active
            && let Some(c) = self.c.cursor
        {
            frame.blit(&assets.icon(c.icon())[0], self.c.pointer.0, self.c.pointer.1);
        }
        if self.note.1 > 0 {
            strip(frame, assets, &self.note.0);
        }
        self.c.cursor.filter(|_| self.c.active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game::Game;
    use mad_sim::{State, world::HumanSetup};
    use std::time::{Duration, Instant};

    /// An 8-bit film under the host's note in hicolor mode: the note's hicolor glyphs used to land in the 8-bit
    /// frame and crash the palette lookup on present. Every pixel must stay presentable, and the note keeps its
    /// three lines (`\n` used to vanish in the codepage conversion).
    #[test]
    fn real_host_note_over_film() {
        struct Film;
        impl Screen for Film {
            fn update(&mut self, _: &mut Ctx, _: &Input, _: u32) -> Next {
                Next::Stay
            }
            fn draw(&self, frame: &mut Frame, _: &Assets, _: (i32, i32)) -> Option<Cursor> {
                frame.hicolor = false;
                frame.pixels.iter_mut().enumerate().for_each(|(i, p)| *p = (i % 256) as u16);
                None
            }
        }
        let Some(assets) = crate::screens::game::tests::test_assets() else { return };
        let mut h = NetHost::new(Box::new(Film), Host::start(0).unwrap(), std::sync::mpsc::channel().1, &assets);
        h.hello(&assets);
        let mut frame = Frame::new(assets.palette);
        h.draw(&mut frame, &assets, (0, 0));
        assert!(frame.hicolor || frame.pixels.iter().all(|&p| p < 256), "8-bit frame holds hicolor values");
        let (fw, fh) = (crate::gfx::W, crate::gfx::H);
        let mut out = vec![0u32; fw * fh];
        frame.present(&mut out, fw, fh, true);
        let lay = |src: Vec<u8>| text::layout(&assets.font, &[b"$t$L".as_slice(), &src].concat(), &[], &[], 644, &[]).height;
        let lines = lay(h.note.0.split('\n').map(esc).collect::<Vec<_>>().join(&b"$N"[..]));
        let old = lay(esc(&h.note.0).split(|&c| c == b'\n').collect::<Vec<_>>().join(&b"$N"[..]));
        assert!(lines > old, "note lost its line breaks: {lines} vs {old}");
    }

    /// The texts of "Router prüfen" for each answer, from fake results (no router needed).
    #[test]
    fn router_texts() {
        let de = Prefs::default();
        let en = Prefs { lang: crate::prefs::Lang::En, ..Prefs::default() };
        assert_eq!(router_text(&de, &Upnp::Silent, 16000, "192.168.2.10"), "Der Router antwortet nicht auf UPnP. Im Router UPnP einschalten oder TCP-Port 16000 an 192.168.2.10 weiterleiten.");
        assert_eq!(router_text(&en, &Upnp::Silent, 16000, "192.168.2.10"), "The router does not answer UPnP. Switch UPnP on in the router or forward TCP port 16000 to 192.168.2.10.");
        let open = router_text(&de, &Upnp::Open("203.0.113.5:16000".into()), 16000, "192.168.2.10");
        assert!(open.contains("203.0.113.5:16000") && open.contains("wieder entfernt"), "{open}");
        let err = router_text(&en, &Upnp::Error("ConflictInMappingEntry".into()), 16000, "192.168.2.10");
        assert!(err.contains("ConflictInMappingEntry"), "{err}");
    }

    /// The network menu's third item opens the settings page; the page's toggle and port field change the prefs
    /// and save them; screenshots with `MAD_SHOT_DIR`.
    #[test]
    fn real_settings_reachable() {
        let Some(assets) = crate::screens::game::tests::test_assets() else { return };
        let mut audio = crate::audio::Audio::new(false);
        let mut ctx = Ctx { assets: &assets, audio: &mut audio, music_dir: None };
        let shot = |s: &dyn Screen, name: &str| {
            let mut f = Frame::new(assets.palette);
            s.draw(&mut f, &assets, (0, 0));
            if let Ok(dir) = std::env::var("MAD_SHOT_DIR") {
                crate::gfx::write_screenshot(&format!("{dir}/{name}.png"), &f).unwrap();
            }
            f.pixels
        };
        let (text, items) = menu_parts(&assets.prefs.borrow());
        let it = Window::new(&assets, BOX, &text, &items.iter().map(Vec::as_slice).collect::<Vec<_>>(), &[], &[]).item_rect(2);
        let click = |x, y| Input { events: vec![Event::Left(x, y)], ..Input::default() };
        let Next::Go(page) = menu(&assets).update(&mut ctx, &click(it.x + 2, it.y + 2), 10) else { panic!("no settings page") };
        let mut s = Settings::new(&assets);
        assert_eq!(shot(page.as_ref(), "net_settings"), shot(&s, "net_settings"));
        // UPnP off, port 17000
        let up = s.window(&assets, None).item_rect(1);
        assert!(matches!(s.update(&mut ctx, &click(up.x + 2, up.y + 2), 10), Next::Stay));
        let keys = |k: Vec<Key>| Input { events: k.into_iter().map(Event::Key).collect(), ..Input::default() };
        s.update(&mut ctx, &keys(vec![Key::Backspace; 5]), 10);
        shot(&s, "net_settings_bad_port");
        s.update(&mut ctx, &keys(b"17000".iter().map(|&c| Key::Char(c)).collect()), 10);
        let saved = Prefs::load(&assets.user_saves);
        assert!(!saved.net_upnp && saved.net_port == 17000);
        s.said = Some(router_text(&assets.prefs.borrow(), &Upnp::Silent, 17000, &s.lan));
        shot(&s, "net_settings_silent");
        std::fs::remove_dir_all(&assets.user_saves).ok();
    }

    /// The real game hosted for a second machine (needs `MAD_DATA`): the client shows the host's picture, the game
    /// waits for the first player at the host and takes nothing from the client meanwhile, and after the host's
    /// player has ended the turn the client's player is in control. Screenshots with `MAD_SHOT_DIR`.
    #[test]
    fn real_host_and_client() {
        let Some(assets) = crate::screens::game::tests::test_assets() else { return };
        assets.prefs.borrow_mut().network = true;
        let mut audio = crate::audio::Audio::new(false);
        let shot = |f: &Frame, name: &str| {
            if let Ok(dir) = std::env::var("MAD_SHOT_DIR") {
                crate::gfx::write_screenshot(&format!("{dir}/{name}.png"), f).unwrap();
            }
        };
        let mut frame = Frame::new(assets.palette);
        menu(&assets).draw(&mut frame, &assets, (300, 215));
        shot(&frame, "net_menu");
        let mut join = Join::new("192.168.2.10:16000".into(), "4821-3905-7211-6340".into(), 0b10);
        join.err = Some("Connection refused (os error 61)".into());
        join.draw(&mut frame, &assets, (300, 300));
        shot(&frame, "net_join");

        let st = State::new_game(4, 3, &[HumanSetup::test(4), HumanSetup::test(7)]).unwrap();
        let humans: Vec<u8> = st.humans().map(|h| h as u8).collect();
        let game = Game::start(&assets, st);
        assert_eq!(game.seats().unwrap().turn, Some(humans[0]));
        let mut ctx = Ctx { assets: &assets, audio: &mut audio, music_dir: None };
        let mut h = NetHost::new(Box::new(game), Host::start(0).unwrap(), std::sync::mpsc::channel().1, &assets);
        h.hello(&assets);
        let at = format!("127.0.0.1:{}", h.host.port);
        let mut tick = |h: &mut NetHost, input: &Input, frame: &mut Frame| {
            assert!(matches!(h.update(&mut ctx, input, 10), Next::Stay));
            h.draw(frame, &assets, input.mouse)
        };
        let code = h.host.code.clone();
        let client = std::thread::scope(|sc| {
            let c = sc.spawn(|| Client::connect(&at, 0b10, &code).unwrap());
            while !c.is_finished() {
                tick(&mut h, &Input::default(), &mut frame);
                std::thread::sleep(Duration::from_millis(2));
            }
            c.join().unwrap()
        });
        let mut c = NetClient::new(client, at.clone(), String::new(), &assets);
        let mut audio2 = crate::audio::Audio::new(false);
        let mut ctx2 = Ctx { assets: &assets, audio: &mut audio2, music_dir: None };
        // ticks both until the client shows what the game draws; returns the client's picture
        let mut sync = |h: &mut NetHost, c: &mut NetClient, first: Input, sent: Input| {
            let (t0, mut first, mut sent) = (Instant::now(), Some(first), Some(sent));
            let (mut hf, mut cf, mut plain) = (Frame::new(assets.palette), Frame::new(assets.palette), Frame::new(assets.palette));
            loop {
                tick(h, &first.take().unwrap_or_default(), &mut hf);
                assert!(matches!(c.update(&mut ctx2, &sent.take().unwrap_or_default(), 10), Next::Stay));
                h.inner.draw(&mut plain, &assets, h.host.mouse);
                if c.c.shot.pixels == plain.pixels && t0.elapsed() > Duration::from_millis(150) {
                    c.draw(&mut cf, &assets, (0, 0));
                    return (hf, cf);
                }
                assert!(t0.elapsed() < Duration::from_secs(20), "the client never caught up");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        // the first player is at the host: the client's clicks and keys do nothing
        let before = h.inner.seats();
        let noise = Input { mouse: (320, 240), events: vec![Event::Left(320, 240), Event::Key(Key::Enter), Event::Key(Key::Char(b' ')), Event::Right(5, 5)], ..Default::default() };
        let (hf, cf) = sync(&mut h, &mut c, Input::default(), noise);
        shot(&hf, "net_host");
        shot(&cf, "net_client_waiting");
        assert_eq!(h.host.ctl, Ctl::Local);
        assert_eq!(h.inner.seats(), before);
        assert!(!c.c.active && c.c.seats == 0b10 && c.c.turn == before.as_ref().unwrap().humans[0].1);
        // the seat table: player 2 is the second human; once he is due, the client is in control
        let second = crate::net::Seats { turn: Some(humans[1]), ..before.clone().unwrap() };
        h.host.route(&Input::default(), Some(&second), 10);
        assert!(matches!(h.host.ctl, Ctl::Peer(_)));
    }
}
