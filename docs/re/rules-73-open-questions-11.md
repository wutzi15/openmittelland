# Open questions, round 11 (rules-73)

Four questions on presentation: music, the debtors' tower ambience, battle presentation draws, idle sounds on the main screens. Conventions as in `rules-72`: `rand(n)` = `0x36FF0`, `sample(n, mode)` = `0x12698`, `music(code, mode)` = `0x41E50`, `delay_ticks(n)` = `0x12DB5`, `mouse_buttons()` = `0x12DE4` (INT 33h AX=3, returns the button mask), `menu` = `0x35B60`, `wait_click` = `0x36720`. ESC mode = byte `0xDC83F ≠ 0`. "[both]" = drawn in display and ESC mode, "[disp]" = drawn only when the battle is displayed. Tags: **[C]** instruction level, **[L]** decompiler or xref only, **[G]** guess. Everything is [C] unless marked.

This round builds on `rules-14` (sound API, cue table), `rules-20` (MIDI files, playback paths, song table), `rules-25` §3 (frame timing), `rules-39` §4/§5, `rules-40` §38/§39, `rules-44` §1/§2 and `rules-71` §3/§5. Where those already answer a point, it is summarised here and cited; new findings and corrections are marked **new**.

## 1. Music

### 1.1 Files and format
`MIDSONGS/SONG1..9, SONGA..SONGO.MID`: 24 **Standard MIDI Files**, format 1 with one track, 48 ticks per quarter, no sysex, no loop markers (`rules-20` §1). No XMI, no custom container. The only private data is a 175-byte copyright meta event at tick 0 (`(C) 1995 Edelguth Laboratorien`, a 128-byte instrument bitmap, four u32 memory sizes; `rules-20` §3). It is a legal meta event; any SMF parser skips it. Song number n (1..24) → `midsongs\song<c>.mid`, `c = "0123456789abcdefghijklmno"[n]`.

### 1.2 Devices (**new**: the device list)
The sound setup `0x15630` offers nine cards from the table at `0x84580` (35-byte entries: name, then bytes +0x20 kind, +0x21, +0x22 family):

| entry | name | kind | family |
|---|---|---|---|
| 0 | Soundblaster 2.0 | 2 digital | 0 (8-bit mono 22 kHz, rate forced to 22050) |
| 1, 2 | Soundblaster Pro, Pro 2 | 2 | 1 |
| 3, 4, 5 | Soundblaster 16, SB 16 ASP, SB AWE 32 | 2 | 2 |
| 6, 7 | Mozart Wavetable, Sound Galaxy 16 | 2 | 1 |
| 8 | Roland LAPC-I | 1 MIDI | 0 |

- The **only MIDI device is the Roland LAPC-I** (an MT-32-class LA synth with an MPU-401 interface at port 0x330). There is no General MIDI entry, no AdLib/OPL entry, no Gravis entry. The OPL port is only probed by a detection routine (`rules-20` §2); nothing writes FM registers.
- The LAPC-I path drives the MPU-401 in **intelligent mode** (`0x106C7`: reset 0xFF, timebase `0xC2 + k` from the table at `0x82E8E` = 48/72/96/120/144/168/192 ppq, tempo 0xE0 with the value from `0x82EA6`, 0xEC 0xFF = all tracks active, 0xB8 clear counters, 0x0A start). The prepare step `0x10432` converts the SMF into MPU track data (a timing byte before each event, 0xF8 = 240-tick overflow, 0xFC = track end); the interrupt handler `0x101F4` feeds a track whenever the MPU requests it. Meta events are not sent (an unknown meta becomes a harmless `80 7F 00`); End-of-Track sends 0xFC. No sysex, no GM reset, no MT-32 patch upload is ever sent.
- Without the LAPC-I, a digital card plays the songs through the sample synth (`rules-20` §2 path 2), which renders little more than percussion (`rules-20` §3).

Consequence for the port: the composer's real hardware target was the LAPC-I/MT-32 sound set, but the files carry GM-style program numbers and GM drum notes on channel 9 [G: written on a GM module, played back unmapped on the MT-32]. The shipped OGG soundtrack is the only authoritative rendering. A software GM synth (fluidsynth / TinySoundFont + GM soundfont) fed the SMF unchanged is the closest "play the original's own files" option; an MT-32 emulator (munt) fed the same stream reproduces the LAPC-I path exactly, timbres included, if ROMs are available.

### 1.3 Which song when
Complete trigger table: `rules-20` §5 (with `rules-14` §4.1 addresses), random groups `rules-20` §4, Kontor roll `rules-39` §4, battle groups `rules-39` §5. Additions:
- **Main menu** (`0x4AB90`): `music(4, 1)` when the open book is drawn (`formats.md` §7.1). The intro has no MIDI on the full path (13 synced speech WAVs `SPCxxKHZ/0000000..0000012.WAV` are the intro soundtrack); on the simple path it plays `music(3, 0)`.
- **Debtors' tower** picture: `music(0x0B, 0)` (§2).
- No music depends on season, year, phase or player. Only the call sites select songs.

### 1.4 Playback rules
- One song at a time. `music` start = stop the old song, load, play from tick 0 (hard cut, no fade).
- **No loop.** The MPU path ends each track with 0xFC and nothing restarts it (`rules-20` §2, [L] for the "all tracks done" state). Play once, then silence.
- `current` (`0x86C58`) stays set after the song has ended; mode 2/5 calls therefore do nothing until an explicit stop (`rules-20` §4). The port must keep `current` until `music(0x1F, 3)`.
- Every random group (0x19..0x1E) draws its `rand` even with no sound device.

### 1.5 Volume from CONFIG.DAT (`rules-44` §1, register detail **new**)
Bytes (offsets in CONFIG.DAT): `0x194` digital 0..127, `0x195` music 0..127, `0x278` speech 0..255 (step 8; defaults 127, 127, 175). The digital and music bytes go only to the Sound Blaster mixer (`0x10CB7`, path byte `0x801A2`):
- path 0 (SB 2.0): nothing written.
- path 1 (SB Pro family): reg 0x04 (voice/DAC L/R) = digital >> 4 (3-bit level), reg 0x26 (FM L/R) = music >> 4, reg 0x02 master forced to near-max.
- path 2 (SB16 family): regs 0x32/0x33 (voice L/R) = digital >> 2 (5-bit), regs 0x34/0x35 (FM/MIDI L/R) = music >> 2.

The speech byte is a per-voice gain in the driver (`0x8457C`, `rules-25`). Since the game never plays music through the SB's FM input (LAPC-I is a separate card; the sample synth plays through the DAC voices), **the original's music slider has no audible effect on the music** [C for the register writes, G for the audibility; nobody listened]. The digital slider also scales speech (it is the DAC level), as the Readme says. Port: apply `0x195 / 127` as music gain anyway (users expect the slider to work), `0x194 / 127` to effects and speech, `0x278 / 255` to speech on top. A dB curve matching the SB16 (2 dB per step of `v >> 2`) is optional.

Answer: SMF files, no custom format. Only MIDI device: Roland LAPC-I (MPU-401 intelligent mode, raw stream, no sysex); otherwise the SB sample synth. Song per call site as in `rules-20` §5 plus main menu song 4. One-shot, hard cut, `current` sticky. Music volume is CONFIG byte 0x195 but only reaches the SB FM mixer input.

## 2. Debtors' tower ambience and wait loop (`turn_end_settlement`, `0x65180..0x6536C`)

Sequence when 7 or more jurors vote guilty (`rules-15` §6.1 step 7):
1. `draw_icon(0, 0, 0xB9)`; `music(0x0B, 0)` (fixed song, no draw).
2. `sample_load` 0x54, 0x55, 0x56, 0x57, then 0x85, 0x86 (no draw).
3. Wipe `0x2C460(0)`: **958 draws** (479 × `rand(9)`, `rand(25)`), fixed count (`rules-16b` §8).
4. Text 0xC1320 (two or more branches), or speech (0 2 2 9 : 949) [`0x3B5` = 949] + text 0xC13A8 (fewer than two branches); `flip`.
5. **Wait loop** (`0x6525E..0x652D7`):
```
loop:
    if mouse_buttons() ≠ 0: break             // INT 33h fn 3; any button held
    delay_ticks(3)
    if rand(100) < 2:  sample(0x54 + rand(4), 3)     // chains / drips, 0.6..0.8 s
    if rand(100) < 1:  sample(0x85 + rand(2), 3)     // long ambience, 26.2 s / 8.1 s
```
6. Unload 0x86, 0x85, 0x57..0x54 (stops them); type-20 record (`rules-02` §10.3); person +0xF3 bit 0x10; `speech_pop_all`.

Details:
- Per iteration: always 2 draws, plus `rand(4)` with p = 2 %, plus `rand(2)` with p = 1 %.
- The draws happen without a sound card too (`sample` is a no-op, the `rand` calls are not gated).
- Only a **mouse button** ends the wait. Keys do nothing here (no `kbhit` in the loop). The button is not waited up; the next click wait sees it still down [L].
- Samples overlap freely: each play takes a new mixer voice (mode 3); a 26-s 0x85 can run under several 0x54..0x57.
- **The draw count is tied to wall time.** `delay_ticks(3)` waits until the DOS hundredths have advanced by ≥ 3 since the *previous* `delay_ticks` return (`rules-25` §3). On a BIOS-tick clock the hundredths advance in steps of 5 or 6, so every iteration lasts exactly **one BIOS tick (54.9 ms, 18.2 Hz)**; the first iteration may return at once (stale stamp). Iterations ≈ 18.2 × seconds waited. The parity run's 1 417 draws = 699 iterations × 2 + 19 extras (expected 21) ≈ 38 s of waiting, consistent with this. It is not tied to video frames.

Port: a deterministic port cannot reproduce the count. Recommended: play the ambience from a separate presentation RNG (or `fastrand`) at one roll pair per 54.9 ms of waiting, with the probabilities above, and draw nothing from the game RNG (current behaviour, `IMPL-GAPS.md`). An optional "original RNG" mode would draw `2 + extras` game-RNG numbers per elapsed 54.9 ms; it makes replays depend on wall time and is not recommended.

Answer: samples 0x54..0x57 (2 % per tick) and 0x85/0x86 (1 % per tick), song 0x0B. One iteration per BIOS tick (54.9 ms) until a mouse button is held: `rand(100)` [`rand(4)`], `rand(100)` [`rand(2)`]. Count depends on wall time only. Plus a fixed 958-draw wipe before the loop.

## 3. Battle presentation draws

### 3.1 Complete draw order of one unit activation (display mode)
Draws marked [disp] are the only difference between a displayed and an ESC battle; everything else is [both]. The battle re-seeds the RNG from the clock at its start (`rules-01`, seeding item 2), so matching an original displayed battle also needs that seed.

```
battle_main, per unit u of the act order (rules-39 §5):
  A1  music(0x1C, 5): rand(4)                                         [both]
  A2  ambience: if c < 7: c += 1  else: rand(100); < 20 → c := 0, play 0x4D (no draw)   [both]
  A3  activate(u) (0x389C0):
      computer tactic choice (rules-07 §5.7)                          [both]
      frame loop, per frame:
        P1 step logic, man slots 0..9 with counter 0 (rules-07 §5.9):
             hit rand(100), damage rand(HP+1), capture rand(5c+1),
             cannon hesitate rand(100), scatter rand(3)/rand(5) ×2     [both]
             cannon fired: rand(6) → sample 0x33 + r                  [disp]  (0x3A53A, right after the scatter and ball creation)
        P2 object scan, rows y = 0..45, four passes over x (rules-40 §39); per record:
             man record (type < 12) and frame index < anim_len[type][state]:
               a. state sound, by the CURRENT frame index (before the increment):
                  state 3 walk, frame 2 or 5: rand(100)               [both]  (new)
                                               if < 60: rand(6) → 0x59 + r   [disp]
                  state 1 strike, frame 3: types 1/6 rand(3) → 0x46+r; types 10/11 rand(2) → 0x31+r;
                                           else rand(5) → 0x5F+r      [disp]
                  state 2 parry, frame 3: types 1/6/10/11/2/7 rand(2) → 0x31+r; else rand(5) → 0x5F+r  [disp]
                  state 5 operate cannon, frame 5: rand(1) → 0x58     [disp]
               b. hit flag +0x20 set: clear, frame −1, counter +1; splash icon 0xF8;
                  rand(9) → 0x39 + r                                  [disp]
             every record with counter > 0: frame += 1 (not types 18/19), counter −= 1
               state 6 lay bomb, new frame 6: bomb object; rand(1) → 0x58   [disp]
             counter reached 0 → end of animation, by state (jump table 0x3C410):
               state 0, cannon ball / bomb (types 17..19): explosion (rules-40 §38):
                  ball on wall/obstacle: rand(2)                      [both]
                  rand(6) → 0x33 + r                                  [disp]
                  rand(100)                                           [both]
                  if < 90: rand(6) → 0x33 + r                         [disp]
                  damage loop k = 0..8: rand(80)/rand(60), rand(100)  [both]
                  crater loop ≈ 2 600 × rand(5) [rand(300) [rand(2)]] [both]
               state 4 fall end (0x3CE5F): body stamped into the background page;
                  rand(2) → 0x43 + r                                  [disp]  (new)
                  then HP > 0: becomes prisoner banner, sample 0x4C (no draw); HP 0: removed
        P3 display only: status strip, wait one BIOS tick (no draw)
        P4 key poll (ESC, hotkeys; no draw)
      until no record animated in the frame
      queued tactic menus (no draw)
  A4  end checks; next unit
```
A displayed battle reproduces the original's sequence if it draws exactly the [disp] entries at these points in addition to the ESC sequence. Nothing in the presentation depends on wall time: the BIOS-tick wait (P3) changes only the pace, not the number of frames.

### 3.2 Corrections (**new**)
- **Walk sound roll is drawn in ESC mode too.** At `0x3B3A3..0x3B3E6` the `rand(100)` (walk, frame 2 or 5) is drawn first and only then is `0xDC83F` tested; only the `rand(6)` sample pick is [disp]. `rules-14` §2.3 and `rules-07` §5.11 list the walk sound as display-only; that is wrong for the roll. This matters for ESC-mode parity as well: one `rand(100)` per walking man per frame index 2 and 5 that he is scanned in.
- `0x43 + rand(2)` (`0x3CFDB`) is the **end of a fall** (state 4, end-of-animation case at `0x3CE5F`), played after the fallen man is stamped into the background page, for deaths and captures alike. `rules-14` §2.3 "object step, cannon ball [UNVERIFIED]" is wrong.
- `0x58 + rand(1)` at `0x3B6F4` is **state 5, operate cannon, frame 5**, not "falling". The other `0x58 + rand(1)` (`0x3C3C2`) is the bomb at lay frame 6. Both `rand(1)` are real draws (always 0) [disp].
- The scan's sound and hit-flag block is skipped for a man record whose frame index is not below `anim_len[type][state]` (`0x3B0B3..0x3B0EF`, table `0x855C8`); `rules-71` §3 "whatever its counter" needs that qualifier. After a hit the victim's frame index is 0, so the hit sound is never skipped in practice.

### 3.3 Tactics hotkeys (`rules-71` §5, `rules-44` §2)
One key per frame is read at P4. Each **side** can be queued once per activation (attacker bit `q & 5`, defender bit `q & 0xA`); so up to two menus per activation, opened back to back after the frame loop in the order the keys were pressed (attacker first if both humans share one key). A repeat press of an already queued side is dropped. ESC after a queued hotkey still opens it; a hotkey after ESC is ignored. Ours queues one total: the second side's press within the same activation must open its own menu right after the first.

### 3.4 Hit sound timing (`rules-71` §3)
The damage roll (P1) sets the victim's hit flag and its new animation (idle or fall) at frame 0. The hit sound and splash come in P2 **of the same frame**, when the scan reaches the victim: the flag handler steps the frame index back by one and the counter up by one, so the following tail increment leaves the victim at frame 0 with an unchanged counter. "When the animation restarts" and "in the damage frame" are therefore the same instant: the sound starts in the frame in which the victim's new animation begins.

Answer: see §3.1 for the full interleaving. The only [disp] draws are the sample picks (cannon fire, walk pick, strike, parry, operate cannon, bomb, hit, explosion ×2, fall end). The walk `rand(100)`, the explosion `rand(100)`, the crater loop, the ambience and the music group are [both]. Hotkeys queue one per side; hit sound in the damage frame.

## 4. Idle sounds and animations on the main screens

Method: every function that calls `rand` (92) was checked for a loop that contains both a `rand` call and an input or time wait (`mouse_buttons`, `menu`, `wait_click`, `box 0x368E0`, `delay_ticks`, `delay_ms`, `sound_idle`). Hits:

| site | what | time-dependent? |
|---|---|---|
| `0x6525E` tower wait | §2 | **yes, the only one** |
| `0x29C6E` trial witness heads | 23 frames per head, fixed | no |
| `0x64F57` jury vote animation | 13 fixed iterations, `delay_ms(1000/200)` between | no |
| `0x65EC0` turn-end tips | one tip per pass, waits for the speech | no |
| `0x4D955`, `0x4DAC8` credits | per line | no |
| `0x4C457` (turn-start report lines), `0x5D3E0` (church), `0x1C577` (sub-plot) | game draws per line / per answer | no |

Main screens:
- **Kontor** (`0x5D610`): the music roll (`rand(100)`, `rand(100)`) once per (re)entry (`rules-39` §4). No idle sound, no idle animation, no further draws while the menu waits (`menu` and `wait_click` contain no `rand`).
- **Handel map** (`0x4CC90`): `music(0x19, 2)` = one `rand(9)` per map build, i.e. at entry and at every rebuild (after a branch screen or a Lager change, loop `0x4CD30..0x4D1C0`), not per click. Owner-flag animation by the INT 1Ch handler `0x2D990` (every 2 BIOS ticks, `rules-39` §1) draws nothing and plays nothing.
- **Söldner map** (`0x54570`) and **year-end world** (`0x66220`): same flag animation, no draws.
- **Castle / castle info / castle order / camp / wage screens**: one group draw at open (`rules-20` §5, `rules-54`), nothing while waiting.
- No screen plays an idle sample. The only looping-in-time sounds are the tower ambience (§2) and the battle ambience 0x4D (per unit activation, §3.1 A2).

Answer: apart from the tower wait, no screen draws random numbers or plays sounds while idle. Per-entry draws (Kontor roll, music groups) are documented and fixed per entry.

## Summary

| question | answer |
|---|---|
| music format | Standard MIDI Files, 48 ppq, one track; private copyright chunk only |
| devices | Roland LAPC-I (MPU-401 intelligent mode, no sysex) = only MIDI device; SB family digital cards; no OPL, no GM entry |
| song per screen | `rules-20` §5 + main menu `music(4, 1)`; no seasonal music |
| loop / cut | one-shot, hard cut, `current` sticky until stop |
| music volume | CONFIG 0x195 → SB FM mixer only (no audible effect on music in the original) [G for audibility] |
| tower wait | per BIOS tick: `rand(100)` [`rand(4)`] `rand(100)` [`rand(2)`]; wall-time dependent; mouse button only ends it |
| battle | §3.1 order; walk `rand(100)` is [both] (correction); fall-end 0x43/0x44 |
| hotkeys | one queued menu per side per activation, press order |
| hit sound | same frame as the damage roll, as the victim's new animation starts |
| idle | none besides the tower |

## Corrections to other docs
- `rules-14` §2.3 and `rules-07` §5.11: the walk-sound `rand(100)` (frames 2 and 5) is drawn in ESC mode too; only the `rand(6)` pick is display-only.
- `rules-14` §2.2/§2.3: `0x43 + rand(2)` is the fall-end sound (state 4 end of animation, `0x3CE5F`), not an object step. `0x58` at `0x3B6F4` is state 5 (operate cannon) frame 5, not "falling".
- `rules-14` §1.1: the MIDI device byte is set only by the Roland LAPC-I entry; "MPU-401 and others" → "Roland LAPC-I (MPU-401 interface)".
- `rules-15` §6.1 step 7: the tower wait ends on a mouse button only, not on a key; one iteration per BIOS tick (`delay_ticks(3)` from the previous return), not "every 3 ticks"; `rules-14` §2.2 "every 30 ms" → every 54.9 ms.
- `rules-71` §3: the scan's sound/hit block requires frame index < `anim_len[type][state]`.
- `rules-44` §1: the music slider writes SB mixer FM registers (0x26 or 0x34/0x35); it does not reach the LAPC-I or the sample-synth voices.
