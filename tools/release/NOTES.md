## What's new in 0.4.0

**Network game.** Hot seat over a local network or the internet (Extras → Hausregeln → "Netzwerkspiel", or `--host` / `--join`). One machine hosts and runs the game; the others see its picture, hear its sound and play their own players when it is their turn.

- The host shows a join code; without it nobody connects. The connection is encrypted, and a machine that guesses wrong five times is locked out.
- Over the internet the host asks the router to open the port (UPnP) and shows the internet address. If the router refuses, forward TCP port 16000 by hand. UPnP is new and has not yet been tried on many routers.
- Remote players can play their turns but cannot save, load, quit or change options on the host.

**Sound and picture.**

- Extras → "Musik: Original (MIDI)" plays the game's own MIDI songs instead of the soundtrack (see below for the SoundFont).
- The debtors' tower has its ambient sounds, and battles play their sounds at the original's moments.
- Extras → "Bild" chooses how the picture is scaled on large screens: Original (sharp pixels), Glatt (smooth), Schrift (smoothed lettering only) or MMPX (pixel-art smoothing of the whole picture).

**Closer to the original.** Year ends were compared against the original's across 315 years of a long game. Of the years that can be compared exactly, all but one now come out byte-identical. Fixes that made this possible include the order of random draws in computer auctions, who receives lot money, a sold residence costing the seller favour, computer plaintiffs paying their witnesses, and which persons the yearly pass reaches.

**Other changes.**

- Handelnde Konkurrenz: computer houses now send real shipments, which can be raided and tolled.
- Kostenwarnung names the overdraft you can still get away with and warns harder beyond it.
- A damaged save is refused when loading instead of crashing the game later.
- Each archive now contains `THIRD-PARTY-LICENSES.txt` with the licences of the libraries OpenMittelland uses.

## Recently

- **0.3.0**: more Extras (house rules Erbfolge, Marktsättigung, Handelnde Konkurrenz, Stiftungen; Kostenwarnung, Kreditübersicht, Bericht mit Namen); a hardened simulation; many fixes.
- **0.2.0**: Extras (game speed, skipping, tooltips, debt warnings, production helper, price table, chronicle, house rules); a year end byte-exact with the original.
- **0.1.7**: computer persons act like in the original; a playtest save from 1619 matched the original's year end except for 40 bytes.
- **0.1.6**: the turn end reads as one window: courtship gifts and adventure offers appear under the report text, answered menus stay in place.
- **0.1.5**: the year end follows the original more closely: one pass per person for favour, dismissals and wealth; computer persons' wealth stays within the cash limits; a replaced person inherits the predecessor's stored wealth; computer trade shipments start from a random branch. No more invented "Nicht möglich" lines.
- **0.1.4**: the bribery map switches to the church level again; election bullets only appear when you vote.
- **0.1.3**: naming a baby no longer jumps to the next window; long adventure menus scroll so every choice is visible; goods a branch holds but its city does not produce (e.g. after a stolen order book) can be sold.
- **0.1.2**: elections as in the original: computer candidates register for vacant offices, so applying means a real vote; adventure dialogs appear in the right order.

## Running it

OpenMittelland needs the files of your own copy of *Mittelland AD*; none are included.

On the first start it looks for the game in the usual places (next to the program, your home, Games and Downloads folders, Steam and GOG libraries). If it does not find it, it asks you for the folder: pick the game's install folder or the `MITTELL` folder that holds `MITTELL.EXE`. The choice is remembered.

- **Windows**: unzip, start `OpenMittelland.exe`. SmartScreen may warn about an unknown publisher: "More info" → "Run anyway".
- **macOS** (Apple silicon and Intel, macOS 11+): unzip, move `OpenMittelland.app` where you like. The app is not notarized, so macOS refuses the first start ("Apple could not verify..."): click "Done", then open System Settings → Privacy & Security and click "Open Anyway" next to OpenMittelland. Or in Terminal: `xattr -dr com.apple.quarantine OpenMittelland.app`.
- **Linux** (x86_64, glibc 2.34 or newer, e.g. Ubuntu 22.04, Debian 12): unpack, run `./openmittelland`. Needs ALSA (`libasound2`).

**Original MIDI music (optional).** Extras → "Musik: Original (MIDI)" plays the game's own MIDI songs through a SoundFont. Download `openmittelland-soundfont-fluidr3.zip` from this release (FluidR3_GM by Frank Wen, MIT), unzip it and put `soundfont.sf2` next to the program (on macOS next to `OpenMittelland.app`, not inside it) or in the saves folder. Without it the soundtrack plays.

Saves and options go to `%APPDATA%\mittelland-ad` (Windows) or `~/.local/share/mittelland-ad`.

Found a bug or a difference from the original? Open an issue, with a screenshot and your save if you can.
