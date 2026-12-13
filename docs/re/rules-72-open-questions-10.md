# Open questions, round 10 (rules-72)

Eight questions from a code review and playtests. Conventions as in `rules-71`: `rand(n)` = `0x36FF0`, person record `0xE3A7C + 248·i`, record heap types as in `rules-00-map` §5, `rec_find` = `0x426B0`, `rec_next` = `0x427B0`, `rec_delete` = `0x42550` (sets bit 7 of the type byte, nothing else). Tags: **[C]** instruction level, **[L]** decompiler or xref only, **[G]** guess. Everything is [C] unless marked.

## 1. `favour_decrease` with a negative amount (`0x436F0`)

The amount is a **byte**. The caller passes it in BL; the routine never sees more than the low 8 bits.

```
favour_decrease(a, b, x):            // lowers favour(b→a) = byte at person b + 0x20 + a
    x8 := x mod 256                  // only BL is passed
    if religion(a) ≠ religion(b):
        x8 := (2·x8) mod 256         // byte shift left, the carry is lost
    if favour(b→a) ≥ x8 (unsigned):  favour(b→a) -= x8
    else:                            favour(b→a) := 0
```

The routine can never raise a favour. There is no clamp at 255 and no signed compare.

Dismissal caller (`0x66531..0x6659A`, `rules-03` §4.3): for appointer a with f = favour(a→p) (zero-extended byte), `x = f − (f·r) / 100 + 1` in 32-bit signed arithmetic (`IMUL`, `IDIV` by 100, `SUB`, `INC`). Only the low byte goes to `0x436F0`. With r > 100 (p's net worth grew, reachable only with the denounced flag +0xF7 set), x ≤ 1:
- x = 1 → favour −1 (−2 across religions);
- x = 0 → x8 = 0, favour unchanged;
- x < 0 → x8 = 256 + x, i.e. large. For every favour value ≤ 100 that is more than the favour, so **favour := 0**. Example f = 50, r = 150: x = 50 − 75 + 1 = −24, x8 = 232 (across religions 208), favour 50 < 232 → 0.
- When r is very negative (NW < 0), x exceeds 255 and wraps too (f = 100, r = −200: x = 301, x8 = 45).

So in the original a denounced officer whose wealth grew loses the favour of those appointers, falls below 30 with them, and is normally dismissed. Our `x` without the byte truncation and `.min(255)` after a negative subtraction inverts this (50 → 248). Port: truncate x to a byte, double it with byte wrap, then subtract with a floor at 0.

The other callers pass small positive amounts, so only the religion doubling of values ≥ 128 is affected there (x8 = 200 across religions becomes 144, not 400).

## 2. Life byte +0x02: unsigned everywhere except the death test

The duel loss (`0x2D602..0x2D619`, human loser only, controller nibble of +0x10 ≠ 0) is a plain `SUB byte [p+2], 1 + rand(5)`. There is no floor, so life 1 becomes 252..255 or 0.

Every access to +0x02, with how it reads the byte:

| site | operation | signedness |
|---|---|---|
| `0x657A7..0x657B4` life decrement at the end of the human's turn (`rules-05` §6) | `DEC` (year < 1620) or `SUB rand(3)`, then `CMP byte, 0` / `JG` | **signed**: alive only if 1..127 |
| `0x2D22E`, `0x2D29E`, `0x2D23E`, `0x2D2AE` duel score | zero-extended `MOV AL` | unsigned (a wrapped life scores 252+) |
| `0x2D619` duel loss | `SUB byte` | wraps |
| `0x23255..0x23271` sub-plot life loss | `if life < 1 + rand(4): life := 0 else life −= that` (unsigned compare) | floor 0 |
| `0x232E8`, `0x2375D`, `0x2654B` life gains (`1 + rand(3)`, `1 + rand(4)`, `1 + rand(5)`) | `ADD byte`, then `CMP byte, 100` / `JBE`, above → 100 | byte add wraps, unsigned cap |
| `0x59B48..0x59BDA` miracle event (`0x59940`) | +5: `if life ≥ 95: 100 else +5`; −5: `if life < 5: 0 else −5` | unsigned |
| `0x2B951` Pranger | `life·9/10 + 1` from the zero-extended byte, stored as a byte | unsigned |
| `0x5F9D1` Medicus | `11 − min(life/2, 11)` from the zero-extended byte | unsigned |
| `0x633A3` "Lebenskraft" tip | `life < 15` unsigned | a wrapped life gets no tip |
| `0x1B749`, `0x224DC` | `≥ 15`, `≥ 5` unsigned | wrapped counts as high |
| `0x65C1A` succession | life := heir record counter | |

Consequences:
- A wrapped life (252..255 or 0) is ≤ 0 as a signed byte, and remains so after the next decrement, so the human **dies at his next turn-end death test**. The death test is the only signed read. Between the loss and that test, all other code sees a large value.
- A gain in between rescues him with life 100: e.g. 252 + 3 = 255, unsigned > 100 → 100. A miracle +5 with life ≥ 95 gives 100. Exception: the byte add can wrap past 255 (253 + 4 = 1, 252 + 5 = 1, 255 + 2 = 1); then the result is ≤ 100 and is kept as is (life 1, 0, 2 …).
- Ours (`social.rs` `wrapping_sub`, `family.rs` signed test) matches the loss and the death test. Our gains in `events.rs` widen to u32 before `min(100)`, so the wrap-past-255 case gives 100 where the original gives 0..4.

## 3. Average shipment `0x85E1D`: bounded by the 16-bit quantity word

There is no explicit cap. The bound comes from the storage: the year-end update (`0x68FE8..0x69073`) averages the **u16** quantity word +5 of all type-9 records (every owner, the humans' transports included), and `0x85E1D := (sum/count + old) >> 1`. Every term is ≤ 65 535, so the global stays < 65 536 for ever (start 100). The NPC shipment code wraps that word (§4), so large shipments often come out small. This pulls the average back down and makes it oscillate instead of saturating.

Values in the original, from the autosaves of the original-game long run (`longrun/orig/auto-N.DAT`, dword at file offset `0x13672` = `0x13275 + (0x85E1D − 0x85A20)`, year word at `0x12C10`; the save of year Y is written at the start of Y, after year end Y−1; first save per year; the saves in `longrun/saves/` agree: 1619 → 4162, 1620 → 5907, 1640 → 12004):

| | +0 | +1 | +2 | +3 | +4 | +5 | +6 | +7 | +8 | +9 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1600s | 100 | 100 | 136 | 118 | 109 | 125 | 219 | 286 | 445 | 662 |
| 1610s | 855 | 1304 | 1016 | 916 | 1812 | 3358 | 4502 | 4101 | 5494 | 4162 |
| 1620s | 5907 | 7423 | 11282 | 9749 | 8774 | 10520 | 12445 | 15494 | 22866 | 19058 |
| 1630s | 19058 | 16866 | 12435 | 17348 | 19408 | 19824 | 19454 | 12191 | 12191 | 10460 |
| 1640s | 12004 | 11238 | 18669 | 14582 | 11211 | 9616 | 10913 | 15131 | 17240 | 23065 |
| 1650s | 30024 | 42954 | 28341 | 21485 | 30366 | 31821 | 30706 | 31036 | 32721 | 24361 |
| 1660s | 20302 | 18273 | 15288 | 15288 | 18839 | 11535 | 16776 | 16608 | 16608 | 14566 |
| 1670s | 17915 | 17915 | 31640 | 20990 | 25051 | 25051 | 28641 | 34424 | 34424 | 30128 |
| 1680s | 31607 | 30880 | 30880 | 28958 | 32614 | 34769 | 41722 | 37482 | 36726 | 36577 |
| 1690s | 42257 | 42890 | 42890 | 48785 | 48785 | 48785 | 37093 | 36170 | 33724 | 19381 |
| 1700s | 14002 | 21349 | 22832 | 22832 | 19709 | 16376 | 13507 | 13507 | 10625 | 10996 |
| 1710s | 10996 | 14147 | 16416 | 15423 | 15834 | 11615 | 10433 | 19959 | 17173 | 30052 |
| 1720s | 29454 | 30536 | 30632 | 24855 | 20152 | 19695 | 23461 | 19036 | 22564 | 32792 |
| 1730s | 29723 | 24505 | 24305 | 17968 | 17968 | 26372 | 22132 | 30236 | 21054 | 19389 |
| 1740s | 19655 | 26189 | 28634 | 23207 | 26766 | 44250 | 36992 | 28745 | 28745 | 23520 |
| 1750s | 39642 | 27810 | 27081 | 29919 | 29919 | 23925 | 22702 | 26551 | 26551 | 21889 |
| 1760s | 21889 | 19255 | 19255 | 23875 | 31695 | 22713 | 27658 | 45110 | 43302 | 42412 |
| 1770s | 37184 | 37184 | 33921 | 33921 | 33015 | 27670 | 27670 | 23319 | 20694 | 24456 |
| 1780s | 35500 | 35500 | 23607 | 22839 | 25233 | 22010 | 22010 | 38017 | 28110 | 29397 |
| 1790s | 29397 | 26662 | 28217 | 20357 | 17984 | 17984 | 12768 | 12768 | 11429 | 8657 |
| 1800s | 9462 | 12182 | 12182 | 15129 | 22833 | 34801 | 34801 | 19714 | 16366 | 36069 |
| 1810s | 36069 | 26240 | 23996 | 20442 | 16618 | 17224 | 17224 | 17224 | 16531 | 13481 |
| 1820s | 11661 | 18040 | 14576 | 11590 | 10657 | 8652 | 12210 | 9929 | 8119 | 8119 |
| 1830s | 9033 | 9951 | 10991 | 14505 | 13188 | 13188 | 10793 | 16003 | 20954 | 26159 |
| 1840s | 20201 | 20201 | 20200 | 17956 | 14591 | 13022 | 15070 | 10677 | 11416 | 9082 |
| 1850s | 9244 | 18089 | 25295 | 21606 | 19661 | 13631 | 12031 | 19598 | 20042 | 19663 |
| 1860s | 12931 | 11530 | 11530 | 10296 | 14167 | 11187 | 8194 | 6965 | 7342 | 5425 |
| 1870s | 8285 | 17058 | 29163 | 24701 | 27232 | 29972 | 29972 | 36827 | 28908 | 21915 |
| 1880s | 21406 | 24933 | 41949 | 37714 | 32621 | 33216 | 30077 | 33149 | 31023 | 34750 |
| 1890s | 28663 | 27559 | 27510 | 23291 | 16221 | 19340 | 25347 | 28350 | 27324 | 27324 |
| 1900s | 27324 | 18362 | 16548 | 15346 | 17272 | 17272 | 17544 | 25890 | 40588 | 41805 |
| 1910s | 34204 | 43781 | 35758 | 35758 | 32508 | 28277 | 22162 | 29728 | | |

(1600/1601 are the new-game and first saves. A repeated value means no type-9 record existed at that year end, so the global was kept.)

Pattern: growth of roughly 1.3–1.5× per year until about 1628 (≈ 20 000), then a band of about 5 000..49 000 for the remaining 290 years, never above 48 785. Ours reaching 50 000+ by 1640 is the missing wrap (ours clamps, §4): a clamped quantity stays large, so the feedback saturates at 65 535 instead of collapsing.

## 4. NPC shipment quantity ≥ 65 536: truncated, not clamped (`0x5AEDA..0x5B045`)

```
q32 := 0x85E1D · (40 + rand(120)) / ((50·g)/4 + 50)     // unsigned 32-bit DIV
if (q32 mod 65536) < 100: q32 := 100                    // compares the low word only
rec+5 (u16) := q32 mod 65536                            // MOV word: truncation
rec+8 (byte) := ((rec+5) + 99) / 100 mod 256            // from the stored word
...
if source and destination both ports:
    rec+9 := 1 (Schiff)
    rec+5 := (rec+5 · 3) mod 65536                      // 16-bit IMUL on the stored word: wraps again
    rec+8 := ((rec+5) + 999) / 1000                     // from the wrapped word
toll accumulation reads the stored word rec+5           // 0x5B098
```

So both the land and the ship quantity are taken mod 65 536, and the ship ×3 wraps a second time. Carts and ships are computed from the wrapped word. Nothing clamps. Ours computes from 32 bits, multiplies before storing and then clamps with `min(u16::MAX)`. To match, apply `& 0xFFFF` after the division, do the ×3 on the 16-bit value with wrap, and take carts, ships and toll from that stored value. This also supersedes `rules-67` §2 item 4 ("differs only for ≥ 65 536"): for ships the difference starts at a pre-×3 quantity of 21 846, which `0x85E1D · 159 / 50` reaches from an average of about 6 900.

## 5. Loans while in the debtors' tower: the due year moves

A loan is a type-56 record. Byte 3 is the remaining years, and the Kreditbuch prints `year + byte3 − 1` (`rules-46` §1.2). Byte 3 is decremented only by the owner's record countdown inside `turn_end_settlement` `0x61A70` (`rules-02` §7 step 16). Interest (step 8) is charged there as well. A tower or jail turn sets phase 6 at turn start (`0x4B161..0x4B222`) and jumps to `0x4B2D4`, which skips phases 0..5 entirely (`rules-01` §3.1), and year end does not touch the human's loans. So every lost turn leaves byte 3 unchanged while the year advances: **the printed due year moves one year later per lost turn**, and no interest is charged for that year.

The observed case fits exactly: offered in 1600 with 10 years (shown 1609); four turn ends 1600..1603 with two lost → byte 3 = 8 → 1604 + 8 − 1 = 1611. Ours matches the original. Each tower sentence (`rules-02` §4, `rules-04b` §3) has counter 1 = one lost turn, so two lost turns means two sentences (or tower and Kerker).

## 6. Mission 21: the condition is inverted in `rules-10` (`0x17E43..0x17E92`)

```
i := 0
while i < 3:
    if strictness(i) ≥ 2: break         // 0x48DE0, CMP EAX,2 / JL continue
    i += 1
if i ≥ 3:  rec+5 += 1; met when rec+5 ≥ 4
else:      rec+5 := 0
```

So the mission needs **all three books with strictness < 2** (Sehr liberal or Liberal, `T[2624 + v]`) for 4 consecutive own turns. `rules-10` §3 row 21 ("≥ 2") is wrong.

Start strictness from the data-object initial values (`0x85A21..0x85A41`, `rules-04b` §1), with the `0x48DE0` terms (the number terms are `0x85A22 ≥ 10`, `0x85A26 ≥ 100`, `0x85A27 ≥ 100`, `0x85A28 < 10 000`, `0x85A2C < 4`, `0x85A41 ≥ 10`):
- finance: 0 + 1 (15) + 1 + 0 + 0 + 1 (100) + 1 (100) + 0 (500 000) + [max branches < 4] + 1 = 5 or 6 → **2**;
- criminal: 1+1+1+1+0+0+1+0+1+0 = 6 → **3**;
- church: 1+0+1+1+1+0+1+1+1 + 1 (15) = 8 → **4**.

[2, 3, 4] is right for the start, and with the correct test it does **not** satisfy mission 21. The player has to liberalise all three books (through the minister privileges 56/59/82) to ≤ 1 each.

## 7. Name slots of purged children leak in the original too

Purge `0x42F60` only calls the bit-7 delete on records. In mode 2 the owned types are 5..7, 18, 22..24, 28..31, 50, 57; in mode 1 it deletes all owned records. It never touches the human-name table `0xE377C`. The table is referenced only by load/save, the pointer fix-up `0x42C40`, new-player setup `0x4DBC0` (first slot with byte 0), the birth search `0x22220`, and three writers of 0:
- child death `0x2264F` (the child's slot +5);
- `person_clear` `0x43396` (the person's own slot);
- succession (`rules-17` §6 step 1, via the old pointer +0x09).

So at succession (mode 2) the siblings' type-31 records go with their slots still marked used. At bankruptcy or death without an heir (mode 1 + `person_clear`), all children's slots leak and only the person's own slot is freed. The original leaks exactly as ours does. Effects once the 32 slots fill: births find no slot (the record is deleted, no child, `rules-19` §1 step 1), and "Neuer Spieler" finds none (`0x4DBF8` jumps to the end of the setup [L]). Keep the leak for parity.

## 8. Castle conquest leaves the order book untouched (`0x41BDA..0x41D7D`)

After "besetzen" (owner +2 := attacker), when the property's owner equals the attacker `0xDB7F4`:
1. garrison counts +0x58..+0x5B := 0; training +0x5C..+0x5F := the attacker's home property's;
2. the attack record's surviving troops (+5..+8) move in round-robin, one man at a time, up to the capacity word +3 high byte;
3. the new owner's purchase interest (type 17, key = property) and any sale record (type 16) on the property are deleted.

Nothing writes the four order slots (+0x33, +0x3B, +0x43, +0x4B, 8 bytes each, status at +7). The previous owner's orders, including confirmed ones (status 2) with their reserved troop counts in slot bytes 3..6, stay on the castle and now belong to the new owner [L for the consequences, from `rules-07` §3a/§4]:
- At the new owner's next turn end, the yearly pay counts those reserved troops, and order execution turns status-2 slots into type-51/53/54 records owned by +2, i.e. by the new owner.
- A human new owner can un-confirm such a slot (2 → 1), which returns the reserved troops to the garrison.

Ours should keep the slots as they are.
