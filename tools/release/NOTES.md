## What's new in 0.5.0

New Extras, all off by default:

- **Statistik** (Kontor key J): charts over the years: net worth and cash against the other houses, prices of each good (average or every city), and branches per house. The history is kept while the game runs; after loading a save the charts start at that year.
- **Spielstand-Vorschau:** the load and save lists show a thumbnail, the year, the houses and when the game was saved. The preview is a separate file next to the save (`GAME1.DAT.png`); the save itself stays as the original writes it.
- **House rule "Karren reparieren":** at branches without a director, damaged transports are repaired at the end of your turn, as far as your cash allows.
- **House rule "Aufträge reaktivieren":** at branches without a director, an order you confirmed that became impossible is confirmed again once it is possible. Paused orders stay paused. (In the original a director does both of these.)

**Network settings** (Netzwerkspiel → Einstellungen): port, UPnP on or off, this computer's addresses and a "Router prüfen" button that says why the router does not forward the port. The host's note now names the reason and the address to forward to. The last joined address is remembered.

**Fixes:** the network game no longer offers a VPN address (such as Tailscale's) for port forwarding; it prefers the address in your home network.

## Recently

- **0.4.2**: wedding, Kreditbuch, game-over and refusal fixes from live checks against the original; updated libraries.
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
