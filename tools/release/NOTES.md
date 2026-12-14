## What's new in 0.3.0

**More Extras.** All off by default, as before; the Extras window (Tab) now has three pages: display and comfort, helpers, house rules.

- House rules: **Erbfolge** (the eldest living child inherits when no heir is named, so a house with children does not die out), **Marktsättigung** (selling much in one city in one turn pays less per unit; the branch screen shows what a sale pays now), **Handelnde Konkurrenz** (computer players with a branch produce and sell goods) and **Stiftungen** (endow a building in a city where you have a branch: costly, raises the city's wealth and the citizens' favour).
- Helpers: **Kostenwarnung** asks "Trotzdem kaufen?" before a residence, storage, transporter, gift or castle purchase that would overdraw your cash, and shows the order costs in red when they exceed your cash; **Kreditübersicht** adds total debt, yearly interest and the next due year to the Kreditbuch; **Bericht mit Namen** heads the turn report with the player's name in hot-seat games.
- The price table explains its gold and red numbers in a line under the table.

**Closer to the original.**

- A denounced officer's appointer can no longer gain favour from it; as in the original, the favour falls.
- Mission 21 (strict law books) works as in the original: the start laws no longer fulfil it by themselves.
- Computer castle lots reach the auction again, and large computer trade shipments wrap like the original's.

**Fixes.**

- Saves work when the game data lives in your home, Games or Downloads folder; a failed save now shows a message.
- Closing the window saves like "Spiel beenden"; `--save-dir` also keeps prefs and options there.
- Loading a broken save keeps the running game.
- Clicking an already answered choice no longer loses the question that follows.
- The bankruptcy report names the right player, and in hot-seat games each report keeps its owner's banner.
- Clicks in the black bars beside the picture are ignored; held keys no longer repeat Esc, F11 or Enter.
- The Kreditbuch shows the third and fourth loan, and the chronicle's pages no longer overlap their links.
- Many crashes on unusual input are gone: every command is checked before it runs.

## Recently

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
