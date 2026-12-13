# Open questions, round 13 (rules-75)

Four questions from the 2026-12b year-end A/B (`docs/FIDELITY.md` "A/B comparisons 2026-12b", `longrun/ab-2026-12b/anchored.txt`). Conventions as in `rules-74`: `rand(n)` = `0x36FF0`, `rec_new` = `0x424A0`, `rec_find`/`rec_next` = `0x426B0`/`0x427B0`, `pay` = `0x43860`, `cash_add` = `0x43790`, `person_first(loc, church, office, controller)` = `0x433E0`, `person_next` = `0x434E0`, `person_pick_random` = `0x43560`, `prop_iter` = `0x42A50`/`0x42B10`, `pick_property` = `0x42B90`, `set_residence` = `0x520A0`, favour up/down = `0x43620`/`0x436F0`. Person `0xE3A7C + 248·i`, property `0xDC86C + 96·i`, city `0x85F04 + 140·c`. Tags: **[C]** instruction level, **[L]** decompiler/xref only, **[G]** guess, **[R]** checked against the original's autosaves (`yearend_parity diff` from the `anchored.txt` reseeds with the change applied locally). Everything is [C] unless marked.

Result: with §1 to §4 applied, all 15 anchored years in `anchored.txt` are **byte-identical** [R]: 1611, 1633, 1641, 1653, 1655, 1659, 1673, 1707, 1719, 1729, 1788, 1829, 1837 and 1856, and 1617/1621/1842 stay at 0. 1701 has no anchor and is untested.

## 1. Record pass `0x69DEE..0x69F53` and the shared person iterator

### 1.1 The iterator
`person_first`/`person_next`/`person_pick_random` share one global state: key dword `0xEF47C`, mask dword `0xEF480`, slot byte `0xEF4C4`. Nothing else references these addresses. `prop_iter` (`0x42A50`) has its own state at `0xEF484..0xEF48F` and does **not** interfere. `rec_find`/`rec_next` use `0xEF490..0xEF49B`.

- `person_first(l, c, o, k)` sets key/mask (a byte of 0xFF means "any"), scans from slot 0, leaves the slot at the hit or at 0xC0 (no hit, returns 0xFF).
- `person_next` increments the slot **first**, then tests that slot against the current key/mask (and gender ≠ 0xFF), then increments again and stops (returns 0xFF) at slot ≥ 0xC0. So after a finished scan (slot 0xC0) it tests one or two "slots" past the table (0xC1 at `0xEF574`, outside the person array) before returning 0xFF.
- `person_pick_random` runs `person_first` + `person_next` to the end (slot 0xC0 always), then `rand(n)` if n > 0.

### 1.2 The pass
```
p = person_first(any, any, any, controller 0)
while p != 0xFF:
    r = rec_find(any type, owner p, any key)
    while r:
        r.counter -= 1
        save rec-iterator (0xEF490, 12 bytes)
        dispatch on type (below)
        restore rec-iterator; r = rec_next()
    p = person_next()            ; 0x69F4B, with whatever key/mask/slot the handlers left
```
The record iterator is saved around each handler. The person iterator is **not**. Dispatch: 0x12 → trial `0x289E0`, 0x16 → duel `0x2C750`, 0x19 → siege `0x1F2A0`, 0x1A → relief `0x1FA80`, 0x1D → mistress `0x20B90`, 0x32 → revenge `0x5B200`; every other type (including 0x1B and 0x1C) only gets "counter 0 → delete" here.

The owner's remaining records are still processed after a handler touched the iterator (the record iterator is restored). Only the outer `person_next` changes.

### 1.3 What the outer `person_next` does afterwards
- If the handler's last iterator call **finished a scan** (slot = 0xC0): `person_next` tests slot 0xC1 (bytes past the table) with the handler's key/mask, fails, and returns 0xFF. **The pass ends after the current owner.** [C, the test of slot 0xC1 against the leftover filter is G: never observed to match.]
- If the handler's last call was a `person_first` **hit** at slot s: the pass continues at the next slot after s that matches the **handler's** filter. That filter can admit humans or office holders, whose records are then decremented and dispatched as well.

### 1.4 Handlers that touch the iterator (complete list for this pass)
| handler | where | call | effect on the pass |
|---|---|---|---|
| revenge try 9 (denunciation) | `0x5C0A7` | `person_pick_random(a.loc, any, any, controller 0)` | always ends the pass, also when the pick is a or v and the try fails |
| revenge try 5, row "privilege 15" | `0x5B937` | `person_first(a.loc, any, any, controller 1)` | only when that row's condition holds (§1.5). A hit at human h continues with the next human at a.loc after h (normally none: ends) |
| revenge duel challenge, refused (try 6, or try 5 falling through to the duel code at `0x5BCB8`) | `0x5BE7C`/`0x5BEA9` | full scan of persons at v.loc (any controller) | only when v holds an office (+0x11 ≠ 15): ends the pass |
| trial at counter 0 | `0x28AA3..0x28BBD` | judge lookups `person_first(loc, church 0, office 4, any)` | last lookup's hit/miss decides; one holder per seat, so in practice it ends the pass |
| siege tick | `0x1F2C8`/`0x1F2FB`, and `0x1F100` via `0x1F58A`/`0x1F9AC` | full scan of computers at the besieged city | ends the pass on every tick |
| duel `0x2C750`, relief `0x1FA80`, mistress `0x20B90` | | none | none |

Revenge tries 0..4, 7 and 8 do not touch it. `set_residence` `0x520A0` also scans persons, but it does not run inside this pass.

[R] 1653, 1655, 1659, 1719, 1729 and 1829 end at a try 9. 1707 and 1856 end at the **trial** of the plaintiff's type-18 record, which comes after his revenge record in heap order. Try 5 in those two years was the tax row, which does not touch the iterator. The earlier "cut on try 5" guess was a coincidence of heap order.

### 1.5 Revenge handler details found on the way (`0x5B200`)
- `[ebp−0x30]` ("v has a branch at a's place") is set once at entry by `prop_iter(kind 0, a.loc, v)`. **Tries 1 and 7 overwrite it.** Try 1 stores the last `pick_property` result it made: a's camp, else a's castle (`0x5B4A7`, 0 if none), else (a.loc ≥ 10) the property picked at place 14 + `rand(7)`. Try 7 (with privilege 28) stores `pick_property(kind 0, any, v)`. Later try-5 rows test this overwritten value, not the branch: rows 14, 17 and 22 require it ≠ 0. A try 1 by a person with no camp and no castle at a place < 10 therefore disables those rows for the rest of the year's tries.
- Try 5 row order: privilege 14 (if held **and** `[ebp−0x30]` ≠ 0 **and** wage < 100: done), **otherwise fall through to the row-15 test** (a failed row 14 does not end the try). Row 15: held → condition v.loc = a.loc, `0x5E500(v)` (office salary) > 0, city income level (+0x80) > 0. Met: income level := 0, `person_first(a.loc, any, any, controller 1)`, text if found, done. Not met: try ends undone. The rows after 15 (17, 22, 48/74/79, 51, 80, duel fall-through) are as `rules-09` §4b, each ending the try undone when held but failing. Privilege 14 and 15 are tested separately, so "14 and 15 share their condition" (code comment) is wrong.
- 1633 [R]: a = 30, v = 160. The tries are 6 (no priv 26), 1, 1 (no camp/castle, place 3: `[ebp−0x30]` := 0), 5 (tax row fails on the clobbered value), 6, **9** (pass cut, pick = a or v), 5, 5, 7 (no priv 28), 5: ten failed tries, no tax change. Against our "6, 1, 1, 5 + tax" that is 6 more `rand(10)` + the try-9 pick − the tax draw = **6 extra draws**. Byte-identical with §1.4 + §1.5.

## 2. Auction draw order (`0x27680`, `0x26A50`)

### 2.1 `0x27680` (record type 3, counter 0)
1. Dummy sellers, 6 times (`0x2769E..0x278A4`): `person_pick_random(any, any, any, 0)` = p (0xFF: skip, no further draws). Then `person_pick_random(any, any, any, controller 1)` = h. No human: city = `rand(10)`. Else city = place of `pick_property(kind 0, any, h)` (draws `rand(n)`). Then branch = p's branch there (`prop_iter`) or a new one (`0x42870`). If one exists: word = `rand(100)<<8 | rand(8)<<5 | rand(10)`. Then `rand(100) < 30` → `rec_new(12, p, b, counter 1)` with `+4 = 1 + rand(5)`, `+5 = 2 + rand((year−1600)/5 + 5)`, `+6 = rand(100)`. Then `rand(100) < 20` → `rec_new(14, p, b, counter 1)`. Our order matches. Counter 1, not 0, but the records are deleted the same day.
2. Hall header: `rand(10)` for the city name (`0x27962`).
3. Catalogue pages for types 12, 14, 16 (start price via `0x26A50(price, 0x0A)`, which returns at once: no draws). The flag "a seller is human" is collected from the record owners' controller.
4. Attendance: no human seller → one question `[EXE text]` (no draw). "Nein" skips every lot (unsold, records deleted).
5. Lots in record order: all type 12, then 14, then 16. Each lot calls `0x26A50(price, need)` (need: city for 14, 0x0B port / 0xFF for 12, 0xFF for 16).

### 2.2 `0x26A50` per lot
Setup: start price s = base/3 rounded down to the increment step (0 → 5). Human list = up to 6 humans (no draws). Then 6 computer bidders: place = `rand(10)` (s < 1000), `10 + rand(3)` (s < 40 000), else `10 + rand(4)`; `person_pick_random(place, any, any, 0)`; limit = `rand(300) · s / 100` (unsigned). Our order matches.

Tick loop (`phase` starts 0, `ticks` 0, `hammer` 0, high = none), until hammer = 3:
1. Top of tick: phase 0 → opening line, phase := 1 (no draw). Phase 1 → **`rand(16)`** idle line (+ speech). Phase 2 → phase := 1 (no draw).
2. Key read; a human key gives a human bidder after the refusal checks (`rules-39`).
3. No human bidder: j = **`rand(6)`**. Candidate = comp[j] if comp[j] ≠ high and price ≤ limit[j]. No cash or branch test for computers.
4. **Cap after the draw**: price ≥ 4·s → no bidder. `rand(6)` is drawn also at the cap. Ours skipped it.
5. Bidder (and no Esc): price += step; high := bidder; strip; if f = 1: **`rand(100) < 20`** auctioneer change; phase := 2; hammer := 0.
6. No bidder: **`rand(100)`** on every such tick, also ticks 0 and 1. If (r < 70 and ticks > 1) or Esc: no high bidder or Esc → "Niemand scheint sich …", unsold, end. Else a hammer blow: text `0xB6EB4[2·hammer + rand(2)]` (**`rand(2)`**), strip, phase := 2, hammer += 1. Otherwise nothing.
7. ticks += 1.

Our implementation differs in four places: the phase-1 `rand(16)`, the `rand(100)` on no-bid ticks 0/1, unsold only on r < 70 (ours ended unsold at the first no-bid tick ≥ 2 without a high bidder), and the hammer `rand(2)`. [R] With these, 1611 sells lot 0 to 91 for 250 and lot 1 to 116 for 2 250 (both at the first bid). 1641, 1673, 1788 and 1837 are byte-identical.

### 2.3 Who gets the money
Residence (`0x28551..0x2856C`) and castle (`0x28835..0x28848`) lots credit `cash_add` to the **property's current owner (+2)**, not the record's owner byte. [R] 1788: castle lot recorded for 32, property owned by 141 at the sale. 141 received the 25 000.

## 3. Residence lot: `set_residence` calls (`0x284F3..0x286B7`)
Order on a sale: `prop_iter(kind 0, lot city, winner)` = wb; `pay(winner)`; `cash_add(branch owner)`; **seller: `set_residence(lot branch, 0xFFFF)`**. Then the winner:
- Human: wb has a residence → swap dialog. Both answers credit the value of one word (`0x44230`) and then call **`set_residence(wb, new word)`**. wb has none → `set_residence(wb, new word)`.
- Computer: **`set_residence(wb, new word)` only if wb ≠ 0**. Computers bid without a branch test, so a winner without a branch in that city gets nothing installed and no favour change.

`set_residence(b, w)`: Δ = 3·(prestige(w) − prestige(b.+3)), with prestige(0xFFFF) = 0, else `(w & 0x0F) + bit7 + bit6 + bit5`. For level 0 = b's city, 1 = `0x868D4[city]` (county, Δ/3), 2 = place 13 (Δ/3): every person at that place (any controller) gets favour toward b's owner raised by Δ (`0x43620`) or lowered by −Δ (`0x436F0`). Then b.+3 := w. So the seller side is the documented call. The winner side calls it too whenever he has a branch there. [R] 1611/1641/1673/1788 are byte-identical with the port's current winner handling (direct word write, no favour), so no A/B year had a computer winner with a branch in the lot city. That case is [C] only.

## 4. Plaintiff cash after a computer-vs-human trial
In the trial's money step (`0x2904F..0x29388`, option "court bribes" `0x86AD2` bit 1), a **computer** side's witness money (`1000 + 500·rand(10) + rand(1000) − 100·n0` for the plaintiff, `rand(1000) + 1000·n0` for the defendant, /3 at places < 10, ·2/3 at 10..12, clamped 0..9999) is **paid** (`pay` at `0x2936A`). The bribe slot is paid at `0x29388` (0 here). Humans pay their spinner values through the same two calls. [R] 1707: person 55, 1 332. 1856: person 113, 1 390, exactly the observed excess.

## Corrections to other docs
- `rules-04b` §3.6 / `rules-07`: the record pass's outer person loop shares the person iterator with the handlers (§1.3, §1.4). Types 0x1B/0x1C have no handler in this pass.
- `rules-09` §4: `[ebp−0x30]` is overwritten by tries 1 and 7 (§1.5). §4b: a failed privilege-14 row falls through to the privilege-15 row. Row 15 also needs v's office salary > 0, and it calls `person_first(a.loc, …, controller 1)`.
- `rules-08` auction: tick order and the four missing draws (§2.2). Seller money goes to the property's owner (§2.3). The winner-side `set_residence` applies (§3).
- `rules-18` §6: a computer side pays its witness money (§4).
