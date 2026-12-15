//! Mittelland AD shell. Usage:
//!   mad-app [--data DIR] [--config CONFIG.DAT] [--saves DIR] [--save-dir DIR] [--music DIR] [--soundfont FILE.sf2] [--start intro|menu|missions|players] [--mute] [--mode 2|3] [--sample NNv]
//!   mad-app ... --host PORT | --join ADDR[:PORT] --code CODE [--seat N[,N]]   (ours: network game, see `net.rs`)
//!   mad-app ... --screenshot out.png|out.ppm [--frames N] [--mouse X,Y] [--click X,Y@TICK]... [--right X,Y@TICK]... [--type TEXT@TICK]...
//! `--data` (or `MAD_DATA`) is the original `MITTELL` directory. With `--screenshot`, runs N fixed
//! ticks headless (no window, no sound), then writes the 640x480 framebuffer.
//! Without either, the game files are searched in the usual places or asked for (`setup`).

// the downloaded Windows build starts without a console; errors go to a message box (`setup::fatal`)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod audio;
mod gfx;
mod input;
mod midi;
mod net;
mod prefs;
mod preview;
mod screens;
mod setup;
mod text;

use assets::Assets;
use audio::Audio;
use gfx::Frame;
use input::{Event, Input, Key};
use screens::{Ctx, Next, Screen};
use std::{num::NonZeroU32, path::PathBuf, rc::Rc, time::{Duration, Instant}};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WKey, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

/// Fixed logic tick. Films advance by their own per-frame delay, accumulated over ticks.
const TICK_MS: u32 = 10;

struct Args {
    data: PathBuf,
    config: Option<PathBuf>,
    saves: Option<PathBuf>,
    save_dir: Option<PathBuf>,
    music: Option<PathBuf>,
    soundfont: Option<PathBuf>,
    start: String,
    mute: bool,
    /// `--mode 2|3`: 8-bit or hicolor art (default: CONFIG.DAT byte 0, hicolor when absent)
    mode: Option<u8>,
    sample: Option<String>,
    screenshot: Option<String>,
    frames: u32,
    mouse: (i32, i32),
    clicks: Vec<(u32, Event)>,
    /// Ours (network game): host on this port, or join this address as these player numbers (bit k = player k + 1).
    host: Option<u16>,
    join: Option<String>,
    code: String,
    seats: u8,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        data: std::env::var_os("MAD_DATA").map(PathBuf::from).unwrap_or_default(),
        config: None,
        saves: None,
        save_dir: None,
        music: std::env::var_os("MAD_MUSIC").map(PathBuf::from),
        soundfont: std::env::var_os("MAD_SOUNDFONT").map(PathBuf::from),
        start: "intro".into(),
        mute: false,
        mode: None,
        sample: None,
        screenshot: None,
        frames: 1,
        mouse: (320, 240),
        clicks: vec![],
        host: None,
        join: None,
        code: String::new(),
        seats: 0,
    };
    let xy = |s: &str| -> Result<(i32, i32), String> {
        let (x, y) = s.split_once(',').ok_or("expected X,Y")?;
        Ok((x.parse().map_err(|_| "bad X")?, y.parse().map_err(|_| "bad Y")?))
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--data" => a.data = v()?.into(),
            "--config" => a.config = Some(v()?.into()),
            "--saves" => a.saves = Some(v()?.into()),
            "--save-dir" => a.save_dir = Some(v()?.into()),
            "--music" => a.music = Some(v()?.into()),
            "--soundfont" => a.soundfont = Some(v()?.into()),
            "--start" => a.start = v()?,
            "--mute" => a.mute = true,
            "--mode" => a.mode = Some(v()?.parse().map_err(|_| "bad --mode")?),
            "--sample" => a.sample = Some(v()?),
            "--screenshot" => a.screenshot = Some(v()?),
            "--host" => a.host = Some(v()?.parse().map_err(|_| "bad --host port")?),
            "--join" => a.join = Some(v()?),
            "--code" => a.code = v()?,
            "--seat" => {
                for n in v()?.split(',') {
                    a.seats |= 1 << (n.parse::<u8>().ok().filter(|n| (1..=6).contains(n)).ok_or("--seat takes player numbers 1..6")? - 1);
                }
            }
            "--frames" => a.frames = v()?.parse().map_err(|_| "bad --frames")?,
            "--mouse" => a.mouse = xy(&v()?)?,
            "--click" | "--right" => {
                let s = v()?;
                let (p, t) = s.split_once('@').ok_or("expected X,Y@TICK")?;
                let (x, y) = xy(p)?;
                let e = if k == "--click" { Event::Left(x, y) } else { Event::Right(x, y) };
                a.clicks.push((t.parse().map_err(|_| "bad TICK")?, e));
            }
            "--type" => {
                let s = v()?;
                let (text, t) = s.rsplit_once('@').ok_or("expected TEXT@TICK")?;
                let t: u32 = t.parse().map_err(|_| "bad TICK")?;
                a.clicks.extend(text.chars().filter_map(|c| if c == '\n' { Some((t, Event::Key(Key::Enter))) } else { input::cp437(c).map(|b| (t, Event::Key(Key::Char(b)))) }));
            }
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    if a.data.as_os_str().is_empty() {
        if a.screenshot.is_some() {
            return Err("set --data or MAD_DATA to the original MITTELL directory".into());
        }
        a.data = setup::find().or_else(setup::ask).ok_or("Ohne die Spieldaten kann das Spiel nicht starten. / The game cannot start without its data files.")?;
    }
    // The shipped install keeps the OGG soundtrack three levels above `game/disk/MITTELL`.
    a.music = a.music.or_else(|| Some(a.data.join("../../../soundtrack")).filter(|p| p.is_dir()));
    Ok(a)
}

fn first_screen(start: &str, ctx: &mut Ctx) -> Box<dyn Screen> {
    match start {
        "menu" => screens::menu::main_menu(ctx),
        "missions" => screens::menu::missions(ctx.assets),
        "players" => Box::new(screens::setup::PlayerSetup::new(3, 2, screens::setup::clock_seed())),
        _ => screens::menu::intro(ctx.assets),
    }
}

/// The current screen plus framebuffer, audio and pending input.
struct Game {
    assets: Assets,
    audio: Audio,
    music: Option<PathBuf>,
    screen: Box<dyn Screen>,
    frame: Frame,
    input: Input,
}

impl Game {
    /// Returns false when the game wants to quit.
    fn tick(&mut self) -> bool {
        self.input.tick_repeat(TICK_MS);
        let mut ctx = Ctx { assets: &self.assets, audio: &mut self.audio, music_dir: self.music.clone() };
        let next = self.screen.update(&mut ctx, &self.input, TICK_MS);
        self.input.events.clear();
        match next {
            Next::Stay => true,
            Next::Go(s) => {
                self.screen = s;
                true
            }
            Next::Quit => false,
        }
    }

    fn render(&mut self) {
        let mouse = self.input.mouse;
        if let Some(c) = self.screen.draw(&mut self.frame, &self.assets, mouse) {
            self.frame.blit(&self.assets.icon(c.icon())[0], mouse.0, mouse.1);
        }
    }
}

type Surface = softbuffer::Surface<Rc<Window>, Rc<Window>>;

struct App {
    game: Game,
    window: Option<(Rc<Window>, Surface)>,
    last: Instant,
    acc: Duration,
    /// Alt held (for Alt+Enter).
    alt: bool,
    /// The pointer is over the picture (not the letterbox bars): clicks count only then.
    inside: bool,
    /// The window's fullscreen state as last seen, and the state we asked for and wait to see: a change we did not
    /// ask for (the macOS green button) goes into the pref instead of being undone.
    full_seen: bool,
    full_asked: Option<bool>,
    /// Extras "Bild": the scaled picture between frames.
    presenter: gfx::Presenter,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Mittelland AD")
            .with_inner_size(winit::dpi::LogicalSize::new(1280, 960))
            .with_fullscreen(self.game.assets.prefs.borrow().fullscreen.then(|| Fullscreen::Borderless(None)))
            .with_window_icon(window_icon());
        let w = Rc::new(el.create_window(attrs).expect("create window"));
        w.set_cursor_visible(false); // the game draws its own pointer
        let ctx = softbuffer::Context::new(w.clone()).expect("softbuffer context");
        let surface = Surface::new(&ctx, w.clone()).expect("softbuffer surface");
        self.full_asked = self.game.assets.prefs.borrow().fullscreen.then_some(true);
        self.full_seen = w.fullscreen().is_some();
        self.window = Some((w, surface));
        self.last = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some((w, surface)) = &mut self.window else { return };
        let input = &mut self.game.input;
        let size = w.inner_size();
        let (integer, look) = (self.game.assets.prefs.borrow().integer_scale, self.game.assets.prefs.borrow().look);
        match event {
            WindowEvent::CloseRequested => {
                self.game.screen.on_close(&self.game.assets);
                el.exit()
            }
            WindowEvent::ModifiersChanged(m) => self.alt = m.state().alt_key(),
            // over the letterbox bars the pointer stays at the picture's edge, and clicks there do nothing
            WindowEvent::CursorMoved { position, .. } => {
                let r = gfx::fit(size.width as usize, size.height as usize, integer);
                self.inside = gfx::to_frame(r, position.x, position.y).is_some();
                input.mouse = gfx::to_frame_clamped(r, position.x, position.y);
            }
            WindowEvent::CursorLeft { .. } => self.inside = false,
            WindowEvent::Focused(false) => (input.held, self.alt) = (None, false),
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } if !self.inside => {}
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let (x, y) = input.mouse;
                match button {
                    MouseButton::Left => {
                        input.events.push(Event::Left(x, y));
                        input.held = Some(((x, y), 0, 170, 170));
                    }
                    MouseButton::Right => input.events.push(Event::Right(x, y)),
                    _ => {}
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => input.held = None,
            // F11 / Alt+Enter: fullscreen, remembered in prefs.txt; the window follows in `about_to_wait`
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && (event.logical_key == WKey::Named(NamedKey::F11) || self.alt && event.logical_key == WKey::Named(NamedKey::Enter)) =>
            {
                if event.repeat {
                    return;
                }
                let mut p = self.game.assets.prefs.borrow_mut();
                p.fullscreen ^= true;
                if let Err(e) = p.save(&self.game.assets.user_saves) {
                    eprintln!("prefs: {e}");
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let key = match &event.logical_key {
                    WKey::Named(NamedKey::Escape) => Some(Key::Escape),
                    WKey::Named(NamedKey::Enter) => Some(Key::Enter),
                    WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
                    WKey::Named(NamedKey::Tab) => Some(Key::Tab),
                    WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
                    WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
                    // winit names the space bar; the game reads it as the character
                    WKey::Named(NamedKey::Space) => Some(Key::Char(b' ')),
                    WKey::Named(k) => [NamedKey::F1, NamedKey::F2, NamedKey::F3, NamedKey::F4, NamedKey::F5, NamedKey::F6, NamedKey::F7, NamedKey::F8, NamedKey::F9, NamedKey::F10, NamedKey::F11, NamedKey::F12]
                        .iter()
                        .position(|f| f == k)
                        .map(|i| Key::Fn(i as u8 + 1)),
                    _ => event.text.as_ref().and_then(|t| t.chars().next()).and_then(input::cp437).map(Key::Char),
                };
                // OS key repeat only types: a held Esc, Enter or function key acts once
                if event.repeat && !matches!(key, Some(Key::Char(_) | Key::Backspace)) {
                    return;
                }
                input.events.extend(key.map(Event::Key));
            }
            WindowEvent::RedrawRequested => {
                let (Some(dw), Some(dh)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
                // a surface error (window going away, display change) skips this frame
                if let Err(e) = surface.resize(dw, dh) {
                    return eprintln!("resize surface: {e}");
                }
                self.game.render();
                let mut buf = match surface.buffer_mut() {
                    Ok(b) => b,
                    Err(e) => return eprintln!("surface buffer: {e}"),
                };
                self.presenter.present(&self.game.frame, &mut buf, size.width as usize, size.height as usize, integer, look);
                if let Err(e) = buf.present() {
                    eprintln!("present: {e}");
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let tick = Duration::from_millis(TICK_MS as u64);
        let now = Instant::now();
        // Cap catch-up after a stall (window drag, breakpoint) at 100 ms.
        self.acc = (self.acc + (now - self.last)).min(tick * 10);
        self.last = now;
        // Tempo (Extras): several logic ticks per real tick; `tick` clears the events, so only the first sees them
        let speed = self.game.assets.prefs.borrow().speed.max(1);
        while self.acc >= tick {
            self.acc -= tick;
            for _ in 0..speed {
                if !self.game.tick() {
                    return el.exit();
                }
            }
        }
        if let Some((w, _)) = &self.window {
            let os = w.fullscreen().is_some();
            let mut p = self.game.assets.prefs.borrow_mut();
            if os != self.full_seen {
                self.full_seen = os;
                // not the change we asked for: the player used the window's own control, remember it
                if self.full_asked.take() != Some(os) && p.fullscreen != os {
                    p.fullscreen = os;
                    if let Err(e) = p.save(&self.game.assets.user_saves) {
                        eprintln!("prefs: {e}");
                    }
                }
            } else if p.fullscreen != os && self.full_asked != Some(p.fullscreen) {
                w.set_fullscreen(p.fullscreen.then(|| Fullscreen::Borderless(None)));
                self.full_asked = Some(p.fullscreen);
            }
            w.request_redraw();
        }
        el.set_control_flow(ControlFlow::WaitUntil(now + tick - self.acc));
    }
}

/// Taskbar and title-bar icon (Windows, X11); macOS shows the bundle's `icon.icns`.
fn window_icon() -> Option<winit::window::Icon> {
    let mut r = png::Decoder::new(std::io::Cursor::new(include_bytes!("../icon/icon-64.png"))).read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    winit::window::Icon::from_rgba(buf[..info.buffer_size()].to_vec(), info.width, info.height).ok()
}

fn main() {
    let args = parse_args().unwrap_or_else(|e| setup::fatal(&e, 2));
    let mut assets = Assets::load(args.data.clone(), args.config.clone(), args.saves.clone(), args.save_dir.clone()).unwrap_or_else(|e| setup::fatal(&format!("loading {}: {e}", args.data.display()), 1));
    if let Some(m) = args.mode
        && let Err(e) = assets.set_hicolor(m == 3)
    {
        setup::fatal(&format!("--mode {m}: {e}"), 1)
    }
    let mut audio = Audio::new(!args.mute && args.screenshot.is_none());
    // the stored master levels apply from the start (driver init 0x12A08, rules-44 §1.2)
    if let Some(c) = assets.config.borrow().as_ref() {
        audio.set_volumes(c.raw[0x195], c.raw[0x194]);
    }
    // ours: the original MIDI songs (Extras "Musik") through a SoundFont the player supplies
    audio.set_midi(midi::Midi::new(assets.root.join("MIDSONGS"), midi::find_font(args.soundfont.clone(), &assets.user_saves)));
    audio.use_midi(assets.prefs.borrow().midi_music, None);
    if let Some(s) = &args.sample {
        let rel = format!("SMP22KHZ/SMPL_{s}.DAT");
        match assets.read(&rel).map_err(|e| e.to_string()).and_then(|d| mad_assets::smpl::Sample::parse(&d).map(|s| s.to_wav(22050)).map_err(|e| e.to_string())) {
            Ok(wav) => audio.play_wav(wav),
            Err(e) => eprintln!("{rel}: {e}"),
        }
    }
    let mut ctx = Ctx { assets: &assets, audio: &mut audio, music_dir: args.music.clone() };
    let screen = match (&args.join, args.host) {
        (Some(addr), _) => match net::Client::connect(addr, args.seats, &args.code) {
            Ok(c) => Box::new(screens::net::NetClient::new(c, addr.clone(), args.code.clone(), &assets)) as Box<dyn Screen>,
            Err(e) => setup::fatal(&format!("--join {addr}: {e}"), 1),
        },
        (None, Some(port)) => {
            let inner = first_screen(&args.start, &mut ctx);
            screens::net::host(&mut ctx, port, inner)
        }
        (None, None) => first_screen(&args.start, &mut ctx),
    };
    let mut game = Game { frame: Frame::new(assets.palette), assets, audio, music: args.music, screen, input: Input::default() };
    game.input.mouse = args.mouse;

    if let Some(path) = &args.screenshot {
        for t in 0..args.frames {
            game.input.events.extend(args.clicks.iter().filter(|c| c.0 == t).map(|c| c.1));
            if !game.tick() {
                break;
            }
        }
        game.render();
        gfx::write_screenshot(path, &game.frame).unwrap_or_else(|e| eprintln!("{path}: {e}"));
        return;
    }

    let el = EventLoop::new().expect("event loop");
    let mut app = App { game, window: None, last: Instant::now(), acc: Duration::ZERO, alt: false, inside: true, full_seen: false, full_asked: None, presenter: gfx::Presenter::default() };
    el.run_app(&mut app).expect("event loop");
}
