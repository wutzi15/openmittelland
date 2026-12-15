# OpenMittelland

An open-source reimplementation of *Mittelland AD* (1996, DOS; originally *Die Fugger 2*), written in Rust.
It runs on the game files of **your own copy**; no original assets or code are included.
Not affiliated with the original's authors or rights holders.

Status: playable, far from finished. The simulation, the Kontor and its rooms, trade, auctions, battles, sub-plots, courtship, trials and the event scenes are built from the original's data, texts and pictures; sound effects, scene music and speech are partial; the original MIDI music needs a SoundFont you supply. `docs/FIDELITY.md` lists what was compared against the original, `docs/IMPL-GAPS.md` every guess and missing piece.

## Why

*Mittelland AD* is a great game: a trading and career simulation where you build a merchant house, buy your way into offices, court, scheme, bribe, sue and go to war, with a whole small world that keeps living around you. It deserves to be played today.

Today that means DOSBox, and DOSBox is a poor way to play it: the mouse is captured and drifts, the window is either tiny or blurry, sound needs setting up, saves sit inside an emulated drive, and the whole thing runs a 1990s DOS extender just to show a 640×480 picture. OpenMittelland runs the same game natively on Windows, macOS and Linux, from the files of your own copy, as a normal program you double-click.

## Running

You need your own copy of *Mittelland AD*: either the installed game (its folder holds `game/disk/MITTELL`, and `soundtrack` with the music) or a DOS install with the `MITTELL` folder (`MITTELL.EXE`, `ICONS2`, `ICONS3`, ...). OpenMittelland only reads these files; it never changes them.

Download the archive for your system from the [releases page](../../releases):

- **Windows** (x86_64): unzip, start `OpenMittelland.exe`. SmartScreen may warn about an unknown publisher: "More info" → "Run anyway".
- **macOS** (Apple silicon and Intel, macOS 11+): unzip and move `OpenMittelland.app` where you like. The app is not notarized, so the first start is refused ("Apple could not verify..."): click "Done", then open System Settings → Privacy & Security and click "Open Anyway" next to OpenMittelland. Or in Terminal: `xattr -dr com.apple.quarantine OpenMittelland.app`.
- **Linux** (x86_64, glibc 2.34 or newer, e.g. Ubuntu 22.04, Debian 12): unpack and run `./openmittelland`. Needs ALSA (`libasound2`).

On the first start it looks for the game in the usual places (next to the program, your home, Games, Spiele, Downloads, Desktop and Documents folders, Steam and GOG libraries, and on Windows `C:\`, `C:\Games`, `C:\GOG Games`). If it finds nothing it asks for the folder: pick the game's install folder or the `MITTELL` folder itself. The choice is remembered; to change it, delete `data-path.txt` in the saves folder below.

The music plays when the `soundtrack` folder sits where the installed game keeps it (three levels above `MITTELL`); `--music <folder>` points elsewhere.

Saves and options go to `%APPDATA%\mittelland-ad` (Windows) or `~/.local/share/mittelland-ad` (macOS, Linux), `MAD_SAVE_DIR` overrides it. Saves of the original install are offered for loading too.

### Extras

OpenMittelland adds optional features the original does not have. All are off by default, so a fresh install plays like the original. They are stored in `prefs.txt` next to the saves, never in `CONFIG.DAT` or the `GAMEn.DAT` saves, which stay readable by the original. Open the Extras window with **Tab** (wherever no other window is open) or Spieloptionen → Optionen → "Extras...". It has three pages (display and comfort, helpers, house rules); the last line leads to the other two. Click an option's bullet or value to change it; changes apply at once.

| page | option | key | what it does |
|---|---|---|---|
| Anzeige und Komfort | Vollbild | F11, Alt+Enter | fullscreen |
| | Ganzzahlig skalieren | | sharp whole-number scaling (on by default) |
| | Bild | | Original, Glatt (soft), Schrift (smoothed lettering) or MMPX (smoothed picture) |
| | Tempo | | game speed 1x to 4x |
| | Sprache | | German or English for the Extras' own texts |
| | Hinweise | | tooltips |
| | Tasten | `?` | keyboard shortcuts |
| | Autosave alle | | history saves every 1, 5 or 10 years |
| | Rückgängig | `U` | take the last turn end back |
| | Spielnummer wählen | | choose the game number or play the daily game |
| | Szenen überspringen | Space | skip court, funeral, election and dismissal scenes |
| | Posten überspringen | Tab | let an auction lot run without you, at once |
| | Musik | | Soundtrack (OGG) or the original's MIDI songs through a SoundFont |
| Hilfen | Schuldenwarnung | | warnings at the start and the end of your turn |
| | Kostenwarnung | | ask before a purchase that overdraws your cash; order costs in red |
| | Sicherheitsfragen | | ask before actions that can't be taken back |
| | Produktionshilfe | `H` | production advice on the branch screen |
| | Bilanz | `B` | your yearly accounts |
| | Preistabelle | `P` | all prices in all cities |
| | Chronik | `L` | every report of this session |
| | Statistik | `J` | charts of net worth, prices and branches over the years |
| | Kreditübersicht | | Kreditbuch: total debt, yearly interest, next due year |
| | Alles verkaufen | `V` | sell the stock of every branch at once |
| | Aufträge kopieren | `C`, `E` | copy orders from one branch to another |
| | Amtsinfo | | who fills an office and how the vote stands |
| | Bericht mit Namen | | hot seat: the turn report names its reader |
| Hausregeln | Gnade bei Schulden | | debt never takes your last branch |
| | Bis 255 Arbeiter | | up to 255 workers per production order |
| | Erbfolge | | the eldest living child inherits when no heir is named |
| | Marktsättigung | | selling much in one city in one turn pays less per unit |
| | Handelnde Konkurrenz | | computer players with a branch produce and sell |
| | Stiftungen | | endow a building in a city where you have a branch |
| | Karren reparieren | | damaged transporters at branches without a director are repaired at the turn end |
| | Aufträge reaktivieren | | a confirmed order that became impossible is confirmed again once possible |
| | Wettbewerbsnamen | | names for the newspaper contest's unnamed disciplines |
| | Netzwerkspiel | | hot seat over the network or the internet (on this page for room; it changes no rule) |
| | Spielstand-Vorschau | | a picture, the year, the houses and the time beside the save slots (on this page for room; it changes no rule) |

The keys work in the Kontor (some also on the Handel map or the branch screen) and only while their option is on.

#### Display and comfort

- **Vollbild, Ganzzahlig skalieren.** The game is drawn at 640×480 and scaled to the window. Whole-number scaling keeps every pixel sharp and leaves black borders; with it off the picture fills the largest 4:3 area of the window.
- **Bild.** How the 640×480 picture is enlarged for a big window. *Original* turns every pixel into a block. *Glatt* blends neighbouring pixels (bilinear), which is soft. *Schrift* smooths the edges of the game's lettering with MMPX and leaves the pictures as blocks; lettering that is painted into a picture (the names on the Handel map, the credits) stays as it is. *MMPX* smooths the whole picture: clean edges on lettering and figures, while the painted backgrounds keep most of their grain. The smoothing needs a window of more than 640×480 and shows best from 1920×1440 (3x) up. MMPX is by Morgan McGuire and Mara Gagiu (MIT licence), ported into `gfx.rs`.
- **Tempo.** Runs the game clock 2, 3 or 4 times faster: report scrolling, waits, animations, films and battles. The music plays at normal speed.
- **Sprache.** Only the texts OpenMittelland adds (Extras, tooltips, the new windows) switch to English. Everything else is the original's German text, read from your copy of the game.
- **Hinweise.** Rest the pointer for about half a second on a spot in the Kontor, a room, the Handel map, the branch screen or a menu line, and a label says what a click does. In the Extras window it explains each option. The option has three values: Aus, Ein (a box next to the pointer) and Zeile (a strip along the bottom edge of the screen, or the top edge while the pointer is in the lower half, so it never covers what you point at; the office info stays a box).
- **Tasten.** In the Kontor: `M` Handel map, `S` Schreibstube, `R` Spielstand, `G` wages, `Z` Hinterzimmer, `K` Kirche, `T` Söldner & Räuber, `D` Kreditbuch, `O` Spieloptionen; Space or Enter end the turn (with the usual confirmation), Esc closes a window or leaves a room, `1`–`9` pick a line of an open menu, `?` lists all keys.
- **Autosave alle.** At every year start that is a multiple of 1, 5 or 10, the game is also saved to `HISTORY/<year>.DAT` in the saves folder, in the same format as a normal save. The newest ten are kept. Load them from the start menu: "Spiel laden" → "Verlauf...".
- **Rückgängig.** Before you end a turn, the game keeps a copy of it. In the next turn, `U` in the Kontor (or "Rückgängig" in Optionen) goes back to that moment, once. The dice are rolled fresh after an undo, so even the same decisions can turn out differently.
- **Spielnummer wählen.** A new game normally starts from the clock (one of 6,000 worlds, as in the original). With this on, a screen after the player count offers "Zufall" (the clock), "Tagesspiel" (the same world for everyone on the same day) or a number from 0 to 15203: the same number and player count give the same world. The running game's number is shown on the Hausregeln page of the Extras window until you load another game.
- **Szenen überspringen.** In a court scene (the charge on the stairs, the court room with witnesses, pleas and the judges' votes, the creditors' jury) Space jumps to the verdict; a hint at the bottom says so. Only the pictures and waits go: every question (bribes, the plea, your vote or sentence as judge) was already asked before the scene, and the dice were already rolled, so the outcome is exactly what watching it would give. The verdict animation and the costs still show. At a death, Space skips the whole funeral (candle film, gravestone, mourners, the testament and the notary's last words); who inherits is decided before it starts. Elections and dismissals skip the same way, straight to the next screen; in an election where you still have to vote, Space runs up to your prompt, and a click on a candidate votes at once, even while the list or the votes before yours are still showing. A speech already playing finishes.
- **Posten überspringen.** In the auction hall, Tab or the line "Tab: Posten überspringen" lets the current lot run without you: the computers bid against each other as if you kept silent, with no waits between the calls, and the sold or unsold line follows. Tab on a lot's introduction skips the lot that follows. The dice and the result are those of sitting through it without pressing your key. Esc in the original is different: it ends the lot unsold at once, computer bids dropped.

#### Helpers

- **Schuldenwarnung.** At the start of your turn a "Warnung" window appears if your debts will trigger a seizure at the year end (and says so when only one branch is left, which can then be lost), if a loan falls due next year, or if your confirmed orders cost more than your cash. The same warnings come again when you end the turn, with "Runde trotzdem beenden?", since buying a branch or confirming orders during the turn can cause them; buying a branch that would leave less cash than the confirmed orders cost asks "Trotzdem kaufen?" first: with too little cash left for the orders, the year-end debt check can seize goods and even a branch.
- **Kostenwarnung.** Before a purchase that would leave your cash below zero, a question shows the cash you would have left, says when that means a seizure at the year end, and asks "Trotzdem kaufen?". It covers buying, building, extending and renovating a residence, buying storage, building and repairing transporters, courtship gifts and a castle offered to you (`[EXE text]`). On the branch screen "Kosten" turns red while the confirmed orders of all your branches cost more than your cash. Schuldenwarnung tells you at the turn's start and end; this one stops you at the purchase, so the two are separate options.
- **Produktionshilfe.** On the branch screen press `H` or click "Hilfe (H)". For the branch's first production order it shows: the best ratio of workers to means for that good (for example Korn 5:1, Fisch 3:1), how many means your workers can use, the expected yield at average weather times the local price, the cost and the profit. Each year a limit between 30 and 39 is drawn; every worker above it adds only half as much. Below that, a table lists every good of the city with its ratio, means price and local price.
- **Bilanz.** `B` in the Kontor. Page one: net worth and cash per year with bars, last ten years. Page two ("Niederlassungen"): per city, the sales of the shipments from that branch minus its wages, means and transport. Not counted per branch: goods sold directly on the branch screen, tolls and director fees. A year appears at the start of the next turn. The accounts are kept while the game runs and start empty after loading.
- **Preistabelle.** `P` in the Kontor: all 15 goods in all ten cities; the highest price of each good (best to sell) is in gold, the lowest in red; a line under the table says so.
- **Kreditübersicht.** In the Kreditbuch the banner's second line shows your total debt, the interest you pay per year and the year the next loan falls due (in red when it is at most two years away). The book's pages stay as they are.
- **Bericht mit Namen.** With more than one human player, the report window at a turn's end starts with "Bericht für <name>", so everyone at the screen knows whose report it is.
- **Alles verkaufen.** `V` in the Kontor or on the Handel map, or the gold "Verkaufen" on the map's sea. After a Ja/Nein question it sells the whole stock of every branch at local prices, exactly as if you clicked the empty-warehouse icon in each branch, and shows what was sold where.
- **Chronik.** `L` in the Kontor: the text of every report window of this session (turn ends, year ends, fate), newest first, page by page. It starts empty after loading.
- **Statistik.** `J` in the Kontor (or "Statistik..." on the Helpers page): line charts over the years of this session, one per page; click a page's name or use the left and right arrow keys. *Vermögen*: your net worth (solid) and cash (dashed), the other players' net worth in their flag colours, and each player's rival as the Spielstand picks him. *Preise*: one good's price per year, the mean of the ten cities or every city; click a good to switch. *Niederlassungen*: how many branches each player and rival holds. Net worth and cash come from the Bilanz's yearly records; the rivals, branch counts and prices are noted at each year end. A player holds at most one office at a time, so there is no office count. Like the Bilanz, the records live while the game runs: after loading a save the charts start at the next year end and the page says so.
- **Aufträge kopieren.** On a branch screen `C` copies its four order slots, `E` pastes them into the branch you are looking at. The game checks each order at the new place; an order that is impossible there shows as impossible. Confirmed orders already carry over to the next year by themselves.
- **Amtsinfo.** In the bribery office trees (gold display → map → a city, county, the principality or the church level), rest the pointer on an office. The box shows who holds it (a held seat frees up only by dismissal, death or promotion) or that it is filled at the year end; who appoints it and your favour with each of them (Vogt and Regent are drawn by lot; someone who blackmails an elector votes in his place); the applicants, or, if nobody applied, that three random eligible persons and the players' rivals stand, and that the seat stays empty one more year if you are eligible; whether you are eligible or have applied; and each elector's current favourite with the likely winner. The forecast uses the game's own voting rule but today's favours: the year end changes favours, dismisses and replaces people before the vote, and a rival's score gets a random 0 to 19 on top.
- **Sicherheitsfragen.** A Ja/Nein question before bribes, denunciations, blackmail, hiring spies, dismissing troops and selling a castle. Saboteurs and selling a branch or residence already ask in the original.
- **Spielstand-Vorschau** (on the Hausregeln page for room). The save and load windows, in the game and in the start menu ("Spiel laden", "Verlauf..."), show for the slot under the pointer a small picture of the screen at saving time, the year, the human players and the date and time it was saved. The picture is the last view outside Spieloptionen, without windows. Every save written while the option is on (your own, the year-end autosave and the history saves) gets a file `<save>.png` next to it, for example `GAME1.DAT.png`: a 160×120 picture whose text chunk holds the year, the time and the names. The save itself does not change and still loads in the original. A save without that file (older saves, the original's) shows its year and players without a picture. Saving over a slot with the option off removes the old picture, so none is ever out of date. Long slot names are cut to leave room for the preview.

#### House rules

These change the game. A save played with them can behave differently when loaded in the original.

- **Gnade bei Schulden.** When debt reaches the last stage, the original rolls between a court case and seizing your last branch, which ends the game. With this on it is always the court case. The dice are still rolled, so the rest of the game stays the same.
- **Bis 255 Arbeiter.** Production orders take up to 255 workers instead of 40, and the original's crowding rule is off: there workers above a yearly limit of 30 to 39 add only half as much each; with this option every worker counts fully, so twice the workers make twice the goods (and cost twice the wages).
- **Erbfolge.** In the original a house whose main heir has died ends with the head's death, even with other children alive, and everything goes to the archbishopric. With this on, the eldest living child becomes the heir when the heir or the head dies.
- **Marktsättigung.** The original pays the list price for every unit, however much you sell. With this on, each unit sold in a city in the same turn (by anyone) lowers what the next unit pays, in a straight line down to a quarter of the price once three quarters of the population are supplied. The list price itself moves at the turn end as before. On the branch screen, rest the pointer on a good, its stock number, the warehouse or a "Verkauft" order: the line at the lower left shows what the sale pays now next to the list-price value ("Erlös: 10.171 (Liste 21.000)"). "Alles verkaufen" shows the same in its question. A shipment is paid at the prices and sales of its arrival, so its quote is an estimate.
- **Handelnde Konkurrenz.** In the original, computer persons own branches but never trade. With this on, each of their branches plans one production a year for the most profitable good and market, pays for it, and sells the result at the start of the year, at home or by cart. Their sales count toward Marktsättigung, and the rich computer houses grow much richer over the decades.
- **Stiftungen.** The city window of a city where you have a branch gets the line `[EXE text]`. After a Ja/Nein question you pay for a public building: the city gains wealth, and everybody in the city likes you more (people in its county and at the prince's court a little). The price grows with the city's size and wealth, with the years and with every endowment; a city at the top of the wealth scale takes none. A use for late-game fortunes.
- **Karren reparieren.** In the original only a director checks the transporters of his branch. With this on, at the end of your turn every branch without a director sends its damaged carts, ships and other transporters (condition below 80) to repair, at the price of a manual repair and only as many as your cash pays for.
- **Aufträge reaktivieren.** In the original a confirmed order that becomes impossible (too few goods or transporters) loses its confirmation and stays unconfirmed when it is possible again; only a director re-activates it. With this on, at branches without a director such an order is confirmed again at your next turn start or turn end once it is possible. Orders you left unconfirmed stay paused, and an order you change or click yourself is your choice again. Loading a save forgets which orders were waiting.
- **Musik.** "Soundtrack" (the default) loops the OGG soundtrack. "Original (MIDI)" plays the game's own `MIDSONGS/SONGx.MID` through a General MIDI SoundFont, each song once and then silence, as the original did. The game archives hold no SoundFont; each release offers one as a separate download, `openmittelland-soundfont-fluidr3.zip` (FluidR3_GM by Frank Wen, MIT; about 140 MB unpacked). Unzip it and put `soundfont.sf2` next to the program (`OpenMittelland.exe`, `openmittelland`, or on macOS next to `OpenMittelland.app`) or in the saves folder. On macOS do not copy it into the app bundle: the app is signed, and a file added inside breaks the signature. The first found wins, in this order: `--soundfont <file>` (or `MAD_SOUNDFONT`), the saves folder, next to the program, the macOS bundle's `Contents/Resources`, next to the `.app`, then `/usr/share/soundfonts/default.sf2`, `/usr/share/sounds/sf2/FluidR3_GM.sf2` and `/usr/share/soundfonts/FluidR3_GM.sf2`. Any General MIDI SoundFont in `.sf2` format works; compressed `.sf3` files do not load. Without a usable SoundFont the soundtrack plays, with no message, so if you hear the soundtrack after choosing "Original (MIDI)", the SoundFont was not found or did not load. The MIDI music is played 4 dB louder than the synthesizer's default to match the soundtrack. The original was written for a Roland LAPC-I (MT-32 class); a GM SoundFont is close, not identical.
- **Wettbewerbsnamen.** The newspaper contest names its disciplines from a table that stops after Glas, so Salz, Tuch, Silber, Pfeffer and Waffen show up nameless ("„ Tuch“"; the original prints garbage there). With this on they read "Das reinste Salz", "Das feinste Tuch", "Das edelste Silber", "Der schärfste Pfeffer" and "Die besten Waffen", in the entry window and in the results.

#### Network game

Hot seat over a network or the internet: several machines, one game. Turn on Extras → Hausregeln → "Netzwerkspiel"; the start menu then has the line "Netzwerkspiel". Every machine needs its own copy of the game files.

- **Host.** "Spiel eröffnen" opens port 16000, or the one set under "Einstellungen" (another free port if it is taken) and returns to the start menu. Start or load a game as usual. Lines at the bottom show the address in the local network, for example `192.168.2.10:16000`, the join code, for example `4821-3905-7211-6340`, and the internet address; F9 shows them again. Each hosting gets a new code; tell it to the others along with the address. The host's firewall must allow incoming TCP connections on that port (macOS and Windows ask on the first start; say yes). The game runs on the host only, and the host saves and loads as in a normal game.
- **Over the internet.** The host asks its router by UPnP to forward the port. When the router agrees, the line reads "Internet: 84.112.7.9:16000 (UPnP)"; give that address to the others. The forwarding is removed when hosting ends and runs out by itself after 15 minutes if the program crashes. When it fails, the line says why and names the local address to forward to, for example "Internet: the router does not answer UPnP, forward TCP port 16000 to 192.168.2.10"; see the troubleshooting list below. Behind carrier-grade NAT (some mobile and cable connections) neither works; use a VPN then.
- **Settings.** "Einstellungen": the port to host on (1024-65535, default 16000; `--host <port>` overrides it for one run), UPnP on or off (off: hosting never asks the router), every IPv4 address of this machine with the one the host line shows marked "Standard", and "Router prüfen", which asks the router by UPnP now and says what it answered: the internet address (the test forwarding is removed again), no answer, or the router's error. Changes are saved to `prefs.txt` at once.
- **Join.** "Spiel beitreten": type the host's address (the last address joined is filled in), click the code line (or press Tab) and type the code (upper or lower case, the dash may be left out), click the player numbers this machine plays (player 1 is the first player in turn order, and so on) and "Verbinden". No number means watching. A number another machine already plays is not given twice. Joining works at any time, also in the middle of a game. A wrong code is refused; after five failed tries from one address that address is refused until the host hosts anew.
- **Playing.** Every machine shows the host's screen and hears its music and speech. The machine whose player is due has the pointer; clicks and keys from the others are dropped. A line tells whose turn it is. Players nobody claimed play at the host. A question that names a player (an election vote, a judge's vote, trial money, a duel) goes to that player's machine. In the year-end scenes that name nobody (the auction, battles, the plea in court) every playing machine may click, as everybody could at one keyboard. The start menu, the player setup and the films outside a game belong to the host alone. A remote player cannot use the host's Spieloptionen, Extras (Tab), save, load, quit, "Neuer Spieler" or undo; his clicks on them do nothing.
- **Leaving.** F10 leaves on a joined machine. When a machine leaves or its connection breaks, its players are played at the host until it joins again with the same numbers. F8 on the host drops the machine whose player is due (for a player who walked away).

Security: the code is the password. Host and client turn it into a key with SPAKE2 (a password-authenticated key exchange: somebody who records the traffic cannot test codes offline) and encrypt and authenticate everything after the handshake with the Noise protocol (ChaCha20-Poly1305). Without the code nobody gets a picture or sends a click. The code has 16 digits (53 bits); with five tries per address, guessing it is hopeless. A joined player is trusted with what the game shows: he sees every player's screen, as at one keyboard.

Bandwidth: the picture travels as the changed parts of each frame, LZ4-compressed: about 30 KiB/s during the intro film, 15 to 200 KiB/s during the in-game films, and about 140 KiB when the whole hicolor screen changes. A home upload of 1 to 2 Mbit/s per joined machine is enough.

Limits: one screen for all, as in hot seat, so nobody looks at his own Kontor while another plays. `--host <port>` and `--join <address> --code <code> --seat <numbers>` do the same without the menu and need no Extras option.

If joining fails:
- **"Andere Version / other version".** Host and joining machine must run the same OpenMittelland release.
- **"Falscher Code / wrong join code".** Check the code on the host (F9). Each hosting gets a new one. After five failed tries the address is locked out until the host hosts again.
- **After a few seconds an error such as "timed out" or "connection refused".** The host is not reachable: wrong address, the host's firewall blocks the port, or (over the internet) the router does not forward it. Try from the same network first with the local address; if that works, the problem is the router or the provider.
- **The host line says the router does not answer UPnP.** The router has UPnP switched off, or has none; it then ignores the search, and "Router prüfen" under "Einstellungen" says the same. Either switch UPnP on in the router, or forward the port by hand and turn UPnP off in the settings.
  - UniFi gateways: Settings → Internet → UPnP (older versions: Networks → Global Network Settings). Then run "Router prüfen" again.
  - By hand: in the router's port forwarding, forward TCP port 16000 (or the one set) to the host's local address shown in the settings (the "Standard" one) on the same port. Give the others the router's public address with that port. A machine whose address changes needs a fixed address (DHCP reservation) in the router, or the forwarding points to the wrong machine later.
- **The host line says the router reports an error.** The router answered and refused the forwarding (for example a port already forwarded to another machine). Pick another port in the settings, or forward by hand.

UPnP support has been tested in code only, not yet against real routers.

Command-line options:

| option | effect |
|---|---|
| `--data <folder>` (or `MAD_DATA`) | the `MITTELL` folder; skips the search |
| `--music <folder>` | the soundtrack folder |
| `--soundfont <file.sf2>` (or `MAD_SOUNDFONT`) | SoundFont for Extras "Musik: Original (MIDI)" |
| `--mode 2` / `--mode 3` | 8-bit `ICONS2` or 15-bit `ICONS3` art (3 is the default, as in the original) |
| `--start intro\|menu\|missions\|players` | the first screen (default: the intro) |
| `--mute` | no sound |
| `--save-dir <folder>` | where saves and options are written |
| `--host <port>` | host a network game on this TCP port |
| `--join <address[:port]>` `--code <code>` `--seat <n[,n]>` | join a network game with the host's join code as these player numbers (no `--seat`: watch) |

## Building

Rust 1.100 or newer. Linux needs `libasound2-dev` (ALSA).

    cargo build --release -p mad-app
    target/release/mad-app [--data <MITTELL folder>] [--mode 2|3]

    MAD_DATA=<MITTELL folder> cargo test --workspace   # tests needing the original files skip without MAD_DATA
    cargo clippy --workspace --all-targets -- -D warnings

`tools/release/release.sh VERSION` builds the release archives (macOS here, Linux and Windows on build hosts over SSH). `ARCHITECTURE.md` describes the crates, `AGENTS.md` the clean-room rules the work follows.

## Contributing

Issues and pull requests are welcome, in English or German.

- **Bugs**: say what you did, what the original game does there and what OpenMittelland does instead; a screenshot of both helps most. Saves (`GAME*.DAT` from the folder above) make a report reproducible.
- **Pull requests**: keep `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` green, and run the tests with `MAD_DATA` pointing at your copy if you can (CI has no game files, so those tests skip there).
- **Never include** files of the original game (pictures, sounds, texts, saves of its install) or code taken from it, also not in issues. The project rebuilds the game from its behaviour; `AGENTS.md` explains the rules.
- Questions about how something works in the original belong in an issue too.

## License

GPL-3.0-or-later, see `LICENSE`. The game data you supply stays under its own copyright. The picture scaler MMPX (Morgan McGuire and Mara Gagiu) is MIT-licensed. The program also contains Rust crates under MIT, Apache-2.0, BSD, ISC, Unicode and MPL-2.0 (Symphonia) licences; every release archive has `THIRD-PARTY-LICENSES.txt` with their licence texts and the address of the source code of that release (made by `tools/release/licenses.sh` with cargo-about; `cargo deny check licenses` keeps the list of allowed licences in `deny.toml`).
