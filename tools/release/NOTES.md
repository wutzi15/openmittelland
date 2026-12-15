## What's new in 0.4.2

Checked against the original:
- **Wedding:** the title certificate and the bill now come before the church. The certificate shows the old title. The vows and other texts address a person by first name alone. Menu text inside a caption sits where the original puts it. Without a canon, the priest goes straight to his question.
- **Kreditbuch:** without loans it shows the wait cursor, as in the original.
- **Neuer Spieler:** the "no free start city" refusal appears in the right box.
- **Game over:** after Aufgeben the closing words behave as in the original (a right click clears them, a click on the picture starts the credits). The closing scene no longer plays twice.
- **Intro:** the last sound slot plays quieter, as in the original.

Also updated libraries and build tools.

## Recently

- **0.4.1**: 16-digit join codes, a notice when the MIDI SoundFont is missing, auction and feast rules, fixes from live checks.
- **0.4.0**: network game over a local network or the internet, original MIDI music, picture scaling modes (MMPX), year ends byte-identical with the original in all but one comparable year.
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
