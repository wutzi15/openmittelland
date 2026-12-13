//! Ours (Extras "Netzwerkspiel"): the hot-seat game over a LAN. Not in the original; nothing of it is saved.
//!
//! One machine, the host, runs the game exactly as in hot-seat play. The others are terminals: the host sends them
//! its picture (changed row spans of the 640x480 frame) and sounds, they send mouse and keys. The host feeds its
//! game the input of the machine that owns the seat of the player whose turn it is and drops everybody else's, so
//! there is one simulation and nothing to keep in step. A seat nobody claimed, or whose machine left, is played at
//! the host.
//!
//! Wire: TCP, every message `u32 length, u8 tag, body` (little endian). Client to host: `HELLO` (magic, protocol
//! number, claimed player numbers, version), `INPUT` (pointer, button held, events; an empty one every second as a
//! heartbeat). Host to client: `HELLO` (accepted or refused with a text, granted player numbers), `FRAME`, `STATUS`
//! (may this machine act, pointer shape, the acting player's pointer and name; also the heartbeat), `SONG`, `WAV`.
//! No encryption and no password: for a network you trust.

use crate::{
    audio::Sound,
    gfx::{Frame, H, W},
    input::{Cursor, Event, Input, Key},
};
use mad_assets::palette::Palette;
use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

/// Default port ("Anno 1600").
pub const PORT: u16 = 16000;
const MAGIC: &[u8; 4] = b"OMNW";
/// Bumped with every change of the messages; host and client must agree.
const PROTO: u16 = 1;
const MAX_CLIENTS: usize = 8;
/// Largest message taken from a client, and from the host (a speech sample, a full hicolor frame).
const MAX_IN: usize = 4096;
const MAX_OUT: usize = 32 << 20;
const READ_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const BEAT_MS: u32 = 1000;

const T_HELLO: u8 = 0;
const T_FRAME: u8 = 1;
const T_INPUT: u8 = 2;
const T_STATUS: u8 = 3;
const T_SONG: u8 = 4;
const T_WAV: u8 = 5;

/// A game is being hosted in this process (the start menu hides its network entry meanwhile).
pub static HOSTING: AtomicBool = AtomicBool::new(false);

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

fn write_msg(s: &mut impl Write, body: &[u8]) -> io::Result<()> {
    // one write per message (the sockets run without Nagle)
    let mut buf = Vec::with_capacity(body.len() + 4);
    buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
    buf.extend_from_slice(body);
    s.write_all(&buf)
}

fn read_msg(s: &mut impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    s.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n == 0 || n > max {
        return Err(bad("message length"));
    }
    let mut body = vec![0; n];
    s.read_exact(&mut body)?;
    Ok(body)
}

/// Bounds-checked reader over a message body.
struct Rd<'a>(&'a [u8]);

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Option<i32> {
        self.u16().map(|v| v as i16 as i32)
    }
    /// `u16 length, bytes` as text.
    fn text(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    let s = &s.as_bytes()[..s.len().min(1000)];
    out.extend_from_slice(&(s.len() as u16).to_le_bytes());
    out.extend_from_slice(s);
}

/// The picture as sent: the frame without any pointer.
#[derive(Clone, PartialEq)]
pub struct Shot {
    pub pixels: Vec<u16>,
    pub palette: Palette,
    pub hicolor: bool,
}

impl Shot {
    fn blank() -> Self {
        Self { pixels: vec![0; W * H], palette: [[0; 3]; 256], hicolor: false }
    }
}

/// `FRAME`: flags (1 hicolor, 2 palette follows), then per changed row `y, x0, n` (u16 each) and `n` pixels (one byte
/// each, two in hicolor). Without `prev` (or on a mode change) every row is sent whole.
// ponytail: changed row spans, uncompressed; fine on a LAN (a film is a few MB/s). Add RLE or a codec for slow links.
fn encode_frame(prev: Option<&Shot>, cur: &Shot) -> Vec<u8> {
    let prev = prev.filter(|p| p.hicolor == cur.hicolor);
    let palette = prev.is_none_or(|p| p.palette != cur.palette);
    let mut out = vec![T_FRAME, cur.hicolor as u8 | (palette as u8) << 1];
    if palette {
        out.extend(cur.palette.iter().flatten());
    }
    for y in 0..H {
        let row = &cur.pixels[y * W..(y + 1) * W];
        let (x0, x1) = match prev.map(|p| &p.pixels[y * W..(y + 1) * W]) {
            None => (0, W),
            Some(old) => match (0..W).find(|&x| row[x] != old[x]) {
                None => continue,
                Some(a) => (a, (0..W).rfind(|&x| row[x] != old[x]).unwrap_or(a) + 1),
            },
        };
        for v in [y, x0, x1 - x0] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        for &p in &row[x0..x1] {
            if cur.hicolor {
                out.extend_from_slice(&p.to_le_bytes());
            } else {
                out.push(p as u8);
            }
        }
    }
    out
}

/// Applies a `FRAME` body (after the tag); `None` on a malformed one.
fn apply_frame(shot: &mut Shot, body: &[u8]) -> Option<()> {
    let mut r = Rd(body);
    let flags = r.u8()?;
    shot.hicolor = flags & 1 != 0;
    if flags & 2 != 0 {
        for (c, b) in shot.palette.iter_mut().zip(r.take(768)?.as_chunks::<3>().0) {
            *c = *b;
        }
    }
    while !r.0.is_empty() {
        let (y, x0, n) = (r.u16()? as usize, r.u16()? as usize, r.u16()? as usize);
        if y >= H || x0 + n > W {
            return None;
        }
        let row = &mut shot.pixels[y * W + x0..y * W + x0 + n];
        if shot.hicolor {
            for (p, b) in row.iter_mut().zip(r.take(2 * n)?.as_chunks::<2>().0) {
                *p = u16::from_le_bytes(*b) & 0x7FFF;
            }
        } else {
            for (p, &b) in row.iter_mut().zip(r.take(n)?) {
                *p = b as u16;
            }
        }
    }
    Some(())
}

fn encode_input(input: &Input, events: &[Event]) -> Vec<u8> {
    let mut out = vec![T_INPUT];
    for v in [input.mouse.0, input.mouse.1] {
        out.extend_from_slice(&(v as i16).to_le_bytes());
    }
    out.push(input.held.is_some() as u8);
    for e in events.iter().take(200) {
        let (kind, a, b) = match *e {
            Event::Left(x, y) => (0, x, y),
            Event::Right(x, y) => (1, x, y),
            Event::Key(k) => match k {
                Key::Escape => (2, 0, 0),
                Key::Enter => (2, 1, 0),
                Key::Backspace => (2, 2, 0),
                Key::Char(c) => (2, 3, c as i32),
                Key::Tab => (2, 5, 0),
                // function keys stay on the machine they were pressed on
                Key::Fn(_) => continue,
            },
        };
        out.push(kind);
        out.extend_from_slice(&(a as i16).to_le_bytes());
        out.extend_from_slice(&(b as i16).to_le_bytes());
    }
    out
}

/// An `INPUT` body: pointer (clamped to the picture), button held, events.
fn decode_input(body: &[u8]) -> Option<((i32, i32), bool, Vec<Event>)> {
    let mut r = Rd(body);
    let clamp = |x: i32, y: i32| (x.clamp(0, W as i32 - 1), y.clamp(0, H as i32 - 1));
    let mouse = clamp(r.i16()?, r.i16()?);
    let held = r.u8()? != 0;
    let mut events = vec![];
    while !r.0.is_empty() {
        let (kind, a, b) = (r.u8()?, r.i16()?, r.i16()?);
        let (x, y) = clamp(a, b);
        events.push(match (kind, a) {
            (0, _) => Event::Left(x, y),
            (1, _) => Event::Right(x, y),
            (2, 0) => Event::Key(Key::Escape),
            (2, 1) => Event::Key(Key::Enter),
            (2, 2) => Event::Key(Key::Backspace),
            (2, 3) => Event::Key(Key::Char(b as u8)),
            (2, 5) => Event::Key(Key::Tab),
            _ => return None,
        });
    }
    Some((mouse, held, events))
}

fn cursor_code(c: Option<Cursor>) -> [u8; 2] {
    match c {
        None => [255, 0],
        Some(Cursor::Arrow) => [0, 0],
        Some(Cursor::Plus) => [1, 0],
        Some(Cursor::Minus) => [2, 0],
        Some(Cursor::Up) => [3, 0],
        Some(Cursor::Down) => [4, 0],
        Some(Cursor::Wheel(f)) => [5, f],
    }
}

fn cursor_of(code: u8, arg: u8) -> Option<Cursor> {
    Some(match code {
        0 => Cursor::Arrow,
        1 => Cursor::Plus,
        2 => Cursor::Minus,
        3 => Cursor::Up,
        4 => Cursor::Down,
        5 => Cursor::Wheel(arg),
        _ => return None,
    })
}

/// What the wrapped screen tells the host: the human players (person slot, name) in turn order and the one whose
/// input the screen waits for (`None`: every player's, as in an auction).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seats {
    pub humans: Vec<(u8, String)>,
    pub turn: Option<u8>,
}

/// Whose input the game gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctl {
    Local,
    /// The client with this id.
    Peer(u32),
    All,
}

/// Something to tell the host's player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// Address, granted player numbers (bit k = player k + 1).
    Joined(String, u8),
    Left(String, u8),
}

enum In {
    Join(u8, TcpStream),
    Input(Vec<u8>),
    Gone,
}

enum Out {
    Raw(Vec<u8>),
    Shot(Arc<Shot>),
}

struct Peer {
    id: u32,
    addr: String,
    /// Player numbers this machine plays (bit k = player k + 1).
    seats: u8,
    tx: Sender<Out>,
    sock: TcpStream,
    input: Input,
    /// Frames queued and not yet written: a slow client gets fewer frames, never a backlog.
    queued: Arc<AtomicUsize>,
    /// Generation of the last frame queued, and the last status sent.
    sent: u64,
    status: Vec<u8>,
}

pub struct Host {
    pub port: u16,
    rx: Receiver<(u32, In)>,
    stop: Arc<AtomicBool>,
    peers: Vec<Peer>,
    /// Person slot of player k + 1: fixed while the game's humans stay among them, so a player who drops out does not
    /// shift the numbers of the others.
    table: Vec<u8>,
    shot: Arc<Shot>,
    generation: u64,
    cursor: Option<Cursor>,
    pub ctl: Ctl,
    /// The pointer the game sees.
    pub mouse: (i32, i32),
    local_mouse: (i32, i32),
    /// Name of the player the game waits for ("" outside a turn).
    pub turn: String,
    pub notes: Vec<Note>,
    song: Option<u8>,
    beat: u32,
}

impl Host {
    /// Listens on `port`, or on any free port when it is taken.
    pub fn start(port: u16) -> io::Result<Self> {
        let l = TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        l.set_nonblocking(true)?;
        let port = l.local_addr()?.port();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        thread::spawn(move || {
            let mut id = 0;
            while !stopped.load(Ordering::Relaxed) {
                match l.accept() {
                    Ok((s, _)) => {
                        id += 1;
                        let tx = tx.clone();
                        thread::spawn(move || serve(id, s, tx));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        HOSTING.store(true, Ordering::Relaxed);
        Ok(Self { port, rx, stop, peers: vec![], table: vec![], shot: Arc::new(Shot::blank()), generation: 0, cursor: None, ctl: Ctl::Local, mouse: (0, 0), local_mouse: (0, 0), turn: String::new(), notes: vec![], song: None, beat: 0 })
    }

    pub fn clients(&self) -> usize {
        self.peers.len()
    }

    /// Player number (1..) of a person slot.
    fn number(&self, slot: u8) -> Option<usize> {
        self.table.iter().position(|&s| s == slot).map(|k| k + 1)
    }

    fn join(&mut self, id: u32, want: u8, mut sock: TcpStream) {
        let refuse = |sock: &mut TcpStream, why: &str| {
            let mut m = vec![T_HELLO, 0, 0];
            put_text(&mut m, why);
            let _ = write_msg(sock, &m);
            let _ = sock.shutdown(Shutdown::Both);
        };
        if self.peers.len() >= MAX_CLIENTS {
            return refuse(&mut sock, "Das Spiel ist voll. / The game is full.");
        }
        let Ok(out) = sock.try_clone() else { return refuse(&mut sock, "socket") };
        // a number somebody else plays already is not given twice: this machine watches then
        let seats = want & 0x3F & !self.peers.iter().fold(0, |m, p| m | p.seats);
        let mut m = vec![T_HELLO, 1, seats];
        put_text(&mut m, env!("CARGO_PKG_VERSION"));
        let (tx, rx) = mpsc::channel();
        let queued = Arc::new(AtomicUsize::new(0));
        let q = queued.clone();
        thread::spawn(move || writer(out, rx, q));
        let _ = tx.send(Out::Raw(m));
        if let Some(n) = self.song {
            let _ = tx.send(Out::Raw(vec![T_SONG, n]));
        }
        let addr = sock.peer_addr().map_or_else(|_| "?".into(), |a| a.ip().to_string());
        self.notes.push(Note::Joined(addr.clone(), seats));
        self.peers.push(Peer { id, addr, seats, tx, sock, input: Input::default(), queued, sent: 0, status: vec![] });
    }

    /// One tick: takes what the clients sent, decides whose input counts for `seats` (what the game screen waits
    /// for; `None` outside a game: every playing machine's) and returns that input for the game.
    pub fn route(&mut self, local: &Input, seats: Option<&Seats>, dt: u32) -> Input {
        let mut moved = None;
        while let Ok((id, m)) = self.rx.try_recv() {
            let at = self.peers.iter().position(|p| p.id == id);
            match (m, at) {
                (In::Join(want, sock), _) => self.join(id, want, sock),
                (In::Input(body), Some(i)) => match decode_input(&body) {
                    Some((mouse, held, events)) => {
                        let watching = self.peers[i].seats == 0;
                        let p = &mut self.peers[i].input;
                        if !watching && (p.mouse != mouse || !events.is_empty()) {
                            moved = Some(mouse);
                        }
                        p.mouse = mouse;
                        // as the window does it (`main.rs`): a press starts the auto-repeat, the release ends it
                        p.held = match (held, p.held) {
                            (true, None) => Some((mouse, 0, 170, 170)),
                            (true, h) => h,
                            (false, _) => None,
                        };
                        p.events.extend(events);
                    }
                    None => _ = self.peers[i].sock.shutdown(Shutdown::Both),
                },
                (In::Gone, Some(i)) => {
                    let p = self.peers.remove(i);
                    let _ = p.sock.shutdown(Shutdown::Both);
                    self.notes.push(Note::Left(p.addr, p.seats));
                }
                _ => {}
            }
        }
        if local.mouse != self.local_mouse || !local.events.is_empty() {
            (self.local_mouse, moved) = (local.mouse, Some(local.mouse));
        }
        if let Some(s) = seats
            && !s.humans.is_empty()
            && !s.humans.iter().all(|h| self.table.contains(&h.0))
        {
            self.table = s.humans.iter().map(|h| h.0).collect();
        }
        let turn = seats.and_then(|s| s.turn);
        self.ctl = match (seats, turn.and_then(|t| self.number(t))) {
            (Some(_), Some(k)) => self.peers.iter().find(|p| p.seats >> (k - 1) & 1 != 0).map_or(Ctl::Local, |p| Ctl::Peer(p.id)),
            // a turn of somebody without a number (should not happen) is played at the host
            (Some(_), None) if turn.is_some() => Ctl::Local,
            _ => Ctl::All,
        };
        self.turn = seats.and_then(|s| s.humans.iter().find(|h| Some(h.0) == turn)).map(|h| h.1.clone()).unwrap_or_default();
        for p in &mut self.peers {
            p.input.tick_repeat(dt);
        }
        let out = match self.ctl {
            Ctl::Local => Input { mouse: local.mouse, events: local.events.clone(), repeat: local.repeat, held: local.held },
            Ctl::Peer(id) => {
                let p = &mut self.peers.iter_mut().find(|p| p.id == id).expect("the peer in control").input;
                Input { mouse: p.mouse, events: std::mem::take(&mut p.events), repeat: p.repeat, held: p.held }
            }
            // everybody who plays (not who only watches): all clicks and keys, the pointer of whoever moved last
            Ctl::All => {
                let mut events = local.events.clone();
                events.extend(self.peers.iter_mut().filter(|p| p.seats != 0).flat_map(|p| std::mem::take(&mut p.input.events)));
                Input { mouse: moved.unwrap_or(self.mouse), events, repeat: local.repeat, held: local.held }
            }
        };
        // what the others clicked meanwhile is dropped: nobody acts out of turn
        self.peers.iter_mut().for_each(|p| p.input.events.clear());
        self.mouse = out.mouse;
        self.send(dt);
        out
    }

    /// Queues the current frame and status for every client that is behind.
    fn send(&mut self, dt: u32) {
        self.beat += dt;
        let beat = self.beat >= BEAT_MS;
        if beat {
            self.beat = 0;
        }
        for p in &mut self.peers {
            let active = self.ctl == Ctl::All && p.seats != 0 || self.ctl == Ctl::Peer(p.id);
            let mut m = vec![T_STATUS, active as u8];
            m.extend(cursor_code(self.cursor));
            for v in [self.mouse.0, self.mouse.1] {
                m.extend_from_slice(&(v as i16).to_le_bytes());
            }
            put_text(&mut m, &self.turn);
            if beat || m != p.status {
                p.status.clone_from(&m);
                let _ = p.tx.send(Out::Raw(m));
            }
            if p.sent != self.generation && p.queued.load(Ordering::Relaxed) < 2 {
                p.sent = self.generation;
                p.queued.fetch_add(1, Ordering::Relaxed);
                let _ = p.tx.send(Out::Shot(self.shot.clone()));
            }
        }
    }

    /// The frame the game just drew (before any pointer) and the pointer shape it asked for.
    pub fn publish(&mut self, frame: &Frame, cursor: Option<Cursor>) {
        self.cursor = cursor;
        if frame.pixels != self.shot.pixels || frame.palette != self.shot.palette || frame.hicolor != self.shot.hicolor {
            self.shot = Arc::new(Shot { pixels: frame.pixels.clone(), palette: frame.palette, hicolor: frame.hicolor });
            self.generation += 1;
        }
    }

    /// A sound the game played: the clients play it too (the song also for whoever joins later).
    pub fn sound(&mut self, s: Sound) {
        let m = match s {
            Sound::Song(n) => {
                self.song = Some(n);
                vec![T_SONG, n]
            }
            Sound::Wav(w) => [&[T_WAV][..], &w].concat(),
        };
        for p in &self.peers {
            let _ = p.tx.send(Out::Raw(m.clone()));
        }
    }

    /// Drops the client in control (its seats are played at the host until it joins again).
    pub fn kick(&mut self) {
        if let Ctl::Peer(id) = self.ctl
            && let Some(p) = self.peers.iter().find(|p| p.id == id)
        {
            let _ = p.sock.shutdown(Shutdown::Both);
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        HOSTING.store(false, Ordering::Relaxed);
        for p in &self.peers {
            let _ = p.sock.shutdown(Shutdown::Both);
        }
    }
}

/// One connection's reader: the handshake, then its messages until it ends.
fn serve(id: u32, mut s: TcpStream, tx: Sender<(u32, In)>) {
    let setup = s.set_nonblocking(false).and(s.set_nodelay(true)).and(s.set_read_timeout(Some(READ_TIMEOUT))).and(s.set_write_timeout(Some(WRITE_TIMEOUT)));
    let hello = setup.and_then(|_| read_msg(&mut s, MAX_IN)).ok().and_then(|b| {
        let mut r = Rd(&b);
        (r.u8()? == T_HELLO && r.take(4)? == MAGIC && r.u16()? == PROTO).then(|| r.u8()).flatten()
    });
    let Some(want) = hello else {
        let mut m = vec![T_HELLO, 0, 0];
        put_text(&mut m, &format!("Andere Version / other version (host: OpenMittelland {}, protocol {PROTO})", env!("CARGO_PKG_VERSION")));
        let _ = write_msg(&mut s, &m);
        return;
    };
    let Ok(clone) = s.try_clone() else { return };
    if tx.send((id, In::Join(want, clone))).is_err() {
        return;
    }
    loop {
        let m = match read_msg(&mut s, MAX_IN) {
            Ok(b) if b[0] == T_INPUT => In::Input(b[1..].to_vec()),
            _ => In::Gone,
        };
        let gone = matches!(m, In::Gone);
        if tx.send((id, m)).is_err() || gone {
            let _ = s.shutdown(Shutdown::Both);
            return;
        }
    }
}

/// One connection's writer: messages in order; a frame is sent as the difference to the last one this client got.
fn writer(mut s: TcpStream, rx: Receiver<Out>, queued: Arc<AtomicUsize>) {
    let mut last: Option<Arc<Shot>> = None;
    for o in rx {
        let r = match o {
            Out::Raw(b) => write_msg(&mut s, &b),
            Out::Shot(shot) => {
                let b = encode_frame(last.as_deref(), &shot);
                last = Some(shot);
                let r = write_msg(&mut s, &b);
                queued.fetch_sub(1, Ordering::Relaxed);
                r
            }
        };
        if r.is_err() {
            let _ = s.shutdown(Shutdown::Both);
            return;
        }
    }
}

/// This machine's address in the local network, for the host's "join at" line (no packet is sent).
pub fn local_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

/// A joined game: the host's picture and what this machine may do.
pub struct Client {
    sock: TcpStream,
    rx: Receiver<Option<Vec<u8>>>,
    pub shot: Shot,
    /// This machine's input counts right now.
    pub active: bool,
    pub cursor: Option<Cursor>,
    /// The acting player's pointer and name.
    pub pointer: (i32, i32),
    pub turn: String,
    /// Player numbers granted (bit k = player k + 1); 0 = watching only.
    pub seats: u8,
    pub lost: bool,
    pub sounds: Vec<Sound>,
    sent: ((i32, i32), bool),
    beat: u32,
}

impl Client {
    /// Connects to `addr` (`host` or `host:port`) asking for the player numbers in `seats` (bit k = player k + 1).
    // ponytail: connect and handshake block the caller (up to 3 s + 10 s on a dead address); a thread if that hurts
    pub fn connect(addr: &str, seats: u8) -> Result<Self, String> {
        Self::connect_as(addr, seats, PROTO)
    }

    fn connect_as(addr: &str, seats: u8, proto: u16) -> Result<Self, String> {
        let addr = addr.trim();
        let e = |e: io::Error| e.to_string();
        let target = if addr.contains(':') { addr.to_socket_addrs() } else { (addr, PORT).to_socket_addrs() }.map_err(e)?.next().ok_or("no address")?;
        let mut sock = TcpStream::connect_timeout(&target, Duration::from_secs(3)).map_err(e)?;
        sock.set_nodelay(true).and(sock.set_read_timeout(Some(READ_TIMEOUT))).and(sock.set_write_timeout(Some(WRITE_TIMEOUT))).map_err(e)?;
        let mut m = vec![T_HELLO];
        m.extend_from_slice(MAGIC);
        m.extend_from_slice(&proto.to_le_bytes());
        m.push(seats);
        put_text(&mut m, env!("CARGO_PKG_VERSION"));
        write_msg(&mut sock, &m).map_err(e)?;
        let w = read_msg(&mut sock, MAX_OUT).map_err(e)?;
        let mut r = Rd(&w);
        let (Some(T_HELLO), Some(ok), Some(seats), Some(text)) = (r.u8(), r.u8(), r.u8(), r.text()) else { return Err("not an OpenMittelland host".into()) };
        if ok == 0 {
            return Err(text);
        }
        let (tx, rx) = mpsc::channel();
        let mut reader = sock.try_clone().map_err(e)?;
        thread::spawn(move || {
            loop {
                let m = read_msg(&mut reader, MAX_OUT).ok();
                let gone = m.is_none();
                if tx.send(m).is_err() || gone {
                    return;
                }
            }
        });
        Ok(Self { sock, rx, shot: Shot::blank(), active: false, cursor: None, pointer: (0, 0), turn: String::new(), seats, lost: false, sounds: vec![], sent: ((-1, -1), false), beat: 0 })
    }

    /// One tick: takes what the host sent and sends this machine's input (when it changed, and once a second).
    pub fn poll(&mut self, input: &Input, dt: u32) {
        while let Ok(m) = self.rx.try_recv() {
            if self.apply(m.as_deref()).is_none() {
                self.lost = true;
                let _ = self.sock.shutdown(Shutdown::Both);
            }
        }
        self.beat += dt;
        let now = (input.mouse, input.held.is_some());
        if !self.lost && (now != self.sent || !input.events.is_empty() || self.beat >= BEAT_MS) {
            (self.sent, self.beat) = (now, 0);
            self.lost = write_msg(&mut self.sock, &encode_input(input, &input.events)).is_err();
        }
    }

    fn apply(&mut self, m: Option<&[u8]>) -> Option<()> {
        let (&tag, body) = m?.split_first()?;
        match tag {
            T_FRAME => apply_frame(&mut self.shot, body)?,
            T_STATUS => {
                let mut r = Rd(body);
                self.active = r.u8()? != 0;
                self.cursor = cursor_of(r.u8()?, r.u8()?);
                self.pointer = (r.i16()?, r.i16()?);
                self.turn = r.text()?;
            }
            T_SONG => self.sounds.push(Sound::Song(*body.first()?)),
            T_WAV => self.sounds.push(Sound::Wav(body.to_vec())),
            _ => return None,
        }
        Some(())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.sock.shutdown(Shutdown::Both);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mad_sim::{Auto, Command, State, state::NOBODY, world::HumanSetup};
    use std::time::Instant;

    /// The picture of a game state: the state's hash spread over the frame (stands in for the game screen).
    fn paint(st: &State, frame: &mut Frame) {
        let mut h = 0xcbf29ce484222325u64;
        for b in st.to_snapshot() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        for (i, p) in frame.pixels.iter_mut().enumerate() {
            *p = (h >> (i % 8 * 8)) as u8 as u16;
        }
        frame.palette[1] = [h as u8, 2, 3];
    }

    fn seats(st: &State) -> Seats {
        Seats { humans: st.humans().map(|h| (h as u8, format!("P{h}"))).collect(), turn: (st.current < NOBODY).then_some(st.current) }
    }

    /// Joins while the host keeps ticking (it answers a hello in its tick).
    fn join(host: &mut Host, at: &str, seats: u8) -> Client {
        thread::scope(|sc| {
            let c = sc.spawn(|| Client::connect(at, seats).unwrap());
            while !c.is_finished() {
                host.route(&Input::default(), None, 10);
                thread::sleep(Duration::from_millis(2));
            }
            c.join().unwrap()
        })
    }

    fn key() -> Input {
        Input { events: vec![Event::Key(Key::Enter)], ..Default::default() }
    }

    /// The toy game: Enter from whoever the host lets through ends the turn. Every client sends its input once (with
    /// a pointer position of this step, so the host is known to have it); returns when the host has all of them and
    /// every client shows the host's picture again.
    fn step(st: &mut State, host: &mut Host, frame: &mut Frame, local: &Input, clients: &mut [(&mut Client, Input)]) {
        static STEP: AtomicUsize = AtomicUsize::new(0);
        let mark = ((STEP.fetch_add(1, Ordering::Relaxed) % 600) as i32 + 1, 1);
        for (c, i) in clients.iter_mut() {
            i.mouse = mark;
            c.poll(i, 10);
            i.events.clear();
        }
        let t0 = Instant::now();
        let mut local = Some(local);
        loop {
            let input = host.route(local.take().unwrap_or(&Input::default()), Some(&seats(st)), 10);
            for e in &input.events {
                assert_eq!(*e, Event::Key(Key::Enter));
                st.apply(Command::EndTurn, &mut Auto);
            }
            paint(st, frame);
            host.publish(frame, Some(Cursor::Arrow));
            for (c, i) in clients.iter_mut() {
                c.poll(i, 10);
            }
            let heard = host.peers.len() == clients.len() && host.peers.iter().all(|p| p.input.mouse == mark && p.sent == host.generation);
            if heard && clients.iter().all(|(c, _)| c.shot.pixels == frame.pixels && c.shot.palette == frame.palette && !c.lost) {
                return;
            }
            assert!(t0.elapsed() < Duration::from_secs(10), "the clients never caught up");
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Host and two clients over loopback play three players through four years: every machine shows the host's
    /// picture (the state hash) after every turn, only the machine whose player is due can end the turn, and a seat
    /// whose machine left is played at the host.
    #[test]
    fn loopback_hot_seat() {
        let mut st = State::new_game(7, 1, &[HumanSetup::test(2), HumanSetup::test(5), HumanSetup::test(9)]).unwrap();
        st.run(&mut Auto);
        let humans: Vec<u8> = st.humans().map(|h| h as u8).collect();
        assert_eq!(humans.len(), 3);
        let mut host = Host::start(0).unwrap();
        let at = format!("127.0.0.1:{}", host.port);
        // another protocol version is refused with the host's version in the text
        let refused = Client::connect_as(&at, 0, PROTO + 1).err().expect("refused");
        assert!(refused.contains(env!("CARGO_PKG_VERSION")), "{refused}");
        let mut frame = Frame::new([[0; 3]; 256]);
        // player 1 at the host, 2 and 3 on the clients; a second claim of player 2 is not granted
        let mut a = join(&mut host, &at, 0b010);
        step(&mut st, &mut host, &mut frame, &Input::default(), &mut [(&mut a, Input::default())]);
        let mut b = join(&mut host, &at, 0b110);
        step(&mut st, &mut host, &mut frame, &Input::default(), &mut [(&mut a, Input::default()), (&mut b, Input::default())]);
        assert_eq!((a.seats, b.seats, host.clients()), (0b010, 0b100, 2));
        assert_eq!(host.notes.len(), 2);
        let year0 = st.year;
        let mut turns = 0;
        while st.year < year0 + 4 {
            let due = humans.iter().position(|&h| h == st.current).expect("a human is due");
            let before = st.to_snapshot();
            // everybody who is not due presses Enter: nothing happens
            let (mut local, mut ia, mut ib) = (key(), key(), key());
            match due {
                0 => local = Input::default(),
                1 => ia = Input::default(),
                _ => ib = Input::default(),
            }
            step(&mut st, &mut host, &mut frame, &local, &mut [(&mut a, ia), (&mut b, ib)]);
            assert!(st.to_snapshot() == before, "acted out of turn (player {} due)", due + 1);
            assert_eq!((a.active, b.active), (due == 1, due == 2));
            assert_eq!(a.turn, format!("P{}", humans[due]));
            // the player who is due ends the turn
            let (mut local, mut ia, mut ib) = (Input::default(), Input::default(), Input::default());
            match due {
                0 => local = key(),
                1 => ia = key(),
                _ => ib = key(),
            }
            step(&mut st, &mut host, &mut frame, &local, &mut [(&mut a, ia), (&mut b, ib)]);
            assert!(st.to_snapshot() != before, "player {} could not act", due + 1);
            turns += 1;
        }
        // (a player in the tower is skipped by the game)
        assert!(turns >= 8, "{turns} turns");
        // player 3's machine leaves: the host plays the seat, the other client still cannot
        drop(b);
        while st.current != humans[2] {
            st.apply(Command::EndTurn, &mut Auto);
        }
        let t0 = Instant::now();
        while host.clients() == 2 {
            assert!(t0.elapsed() < Duration::from_secs(10));
            host.route(&Input::default(), Some(&seats(&st)), 10);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(host.notes.last(), Some(&Note::Left("127.0.0.1".into(), 0b100)));
        let before = st.to_snapshot();
        step(&mut st, &mut host, &mut frame, &Input::default(), &mut [(&mut a, key())]);
        assert!(st.to_snapshot() == before);
        step(&mut st, &mut host, &mut frame, &key(), &mut [(&mut a, Input::default())]);
        assert!(st.to_snapshot() != before);
        // outside a game (menus) and in shared moments (auction) every player's input counts, not a watcher's
        let mut w = join(&mut host, &at, 0);
        w.poll(&key(), 10);
        a.poll(&key(), 10);
        let (t0, mut got) = (Instant::now(), host.route(&key(), None, 10).events.len());
        while got < 2 {
            assert!(t0.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(2));
            got += host.route(&Input::default(), None, 10).events.len();
        }
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(2));
            got += host.route(&Input::default(), None, 10).events.len();
            w.poll(&Input::default(), 10);
            a.poll(&Input::default(), 10);
        }
        assert_eq!((got, host.ctl, a.active, w.active, w.seats), (2, Ctl::All, true, false, 0));
        // the host stops: the client notices
        drop(host);
        let t0 = Instant::now();
        while !a.lost {
            assert!(t0.elapsed() < Duration::from_secs(10));
            a.poll(&Input::default(), 10);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn frame_round_trip() {
        let mut a = Shot::blank();
        a.palette[3] = [1, 2, 3];
        a.pixels[5 * W + 7] = 200;
        let mut got = Shot::blank();
        apply_frame(&mut got, &encode_frame(None, &a)[1..]).unwrap();
        assert!(got == a);
        // a change of two pixels in one row travels as one short span, no palette
        let mut b = a.clone();
        (b.pixels[9 * W + 10], b.pixels[9 * W + 20]) = (1, 2);
        let d = encode_frame(Some(&a), &b);
        assert_eq!(d.len(), 2 + 6 + 11);
        apply_frame(&mut got, &d[1..]).unwrap();
        assert!(got == b);
        // hicolor: a mode change sends everything
        let c = Shot { hicolor: true, pixels: vec![0x7ABC; W * H], ..b.clone() };
        apply_frame(&mut got, &encode_frame(Some(&b), &c)[1..]).unwrap();
        assert!(got == c);
        // malformed spans are refused, not applied out of bounds
        assert!(apply_frame(&mut got, &[0, 0xE0, 1, 0, 0, 1, 0, 9]).is_none());
        assert!(apply_frame(&mut got, &[0, 0, 0, 0x7F, 2, 2, 0, 9, 9]).is_none());
        assert!(apply_frame(&mut got, &[0, 0, 0, 0, 0, 5, 0, 9]).is_none());
    }

    #[test]
    fn input_round_trip() {
        let ev = vec![Event::Left(3, 4), Event::Right(639, 479), Event::Key(Key::Char(0x84)), Event::Key(Key::Tab), Event::Key(Key::Escape), Event::Key(Key::Enter), Event::Key(Key::Backspace)];
        let input = Input { mouse: (9000, -5), held: Some(((1, 1), 0, 170, 170)), ..Default::default() };
        // function keys are not sent; the pointer is clamped to the picture
        let sent: Vec<Event> = ev.iter().copied().chain([Event::Key(Key::Fn(8))]).collect();
        assert_eq!(decode_input(&encode_input(&input, &sent)[1..]), Some(((639, 0), true, ev)));
        assert_eq!(decode_input(&[0, 0, 0, 0, 0, 9, 0, 0, 0, 0]), None);
        assert_eq!(decode_input(&[0, 0, 0]), None);
        for c in [None, Some(Cursor::Arrow), Some(Cursor::Down), Some(Cursor::Wheel(7))] {
            let [a, b] = cursor_code(c);
            assert_eq!(cursor_of(a, b), c);
        }
    }
}
