# Open questions, round 12 (rules-74)

Five questions from the year-end A/B of 315 autosave pairs (`docs/FIDELITY.md` "A/B comparisons 2026-12"). Conventions as in `rules-66`/`rules-73`: `rand(n)` = `0x36FF0`, `rec_new` = `0x424A0`, `rec_find`/`rec_next` = `0x426B0`/`0x427B0`, `pay` = `0x43860`, `cash_add` = `0x43790`, `global_office(p)` = `0x44050`, `person_pick_random(loc, church, office, controller)` = `0x43560`, `prop_iter(kind, loc, owner)` = `0x42A50`/`0x42B10`, `pick_property` = `0x42B90`, `purge(p, mode)` = `0x42F60`. Person record `0xE3A7C + 248·i`, property `0xDC86C + 96·i`, city `0x85F04 + 140·c`. Tags: **[C]** instruction level, **[L]** decompiler or xref only, **[G]** guess, **[R]** checked against the original's autosaves with the A/B tool. Everything is [C] unless marked.

Two of the five observations were misread. 1621's divergence comes from the disaster aftermath (§2.3). The turnover and the elections match the original byte for byte. 1777's city growth is an ordinary fire (§5). Neither needs a new mechanism.

## 1. `person_init_wealth` 0x42EA0: which net worth

Order inside the function (`0x42EA0..0x42F52`):
1. `o = global_office(p)` (`0x42EBA`; no draw, reads +0x0F/+0x11 now, so after a dismissal earlier in the same loop step o = 0).
2. `NW = clamp0(net_worth_raw(p))`: `0x44640` recomputes the raw value, then `0x441F0` clamps it (`x < 0 → 0`, signed test). The cache at +0x1C is **not** read.
   - `net_worth_raw` `0x44640` = `cash (+0x18)` + Σ `0x44340(prop)` over every property slot with owner byte = p (`prop_iter(0xFF, 0xFF, p)`, any kind) − Σ dword `+5` of every live type-0x38 record with owner (+1) = p. The iterator state at `0xEF490` is saved and restored around the loan loop. All sums are 32-bit wrapping.
3. `d = (pct · (NW − T)) / 100` with `T = OFFICE_WEALTH[o]` (dword table `0x85E7A`). `pct` is the zero-extended byte argument, `NW − T` a 32-bit subtraction, the product `IMUL` 32-bit (wraps), the division `IDIV` signed (truncation toward zero).
4. `d > 0` (signed): `pay(p, min(d, cap))`. `d ≤ 0`: `cash_add(p, min(−d, cap))`. `d = 0` still calls `cash_add(p, 0)` (UI refresh only).

Consequences:
- A person with negative raw net worth drifts as if NW = 0. **[R]** 1783/1785, person 16 (cash −310 273, raw NW −26 860 / −4 302, T = 20 000): `d = 20·(0 − 20 000)/100 = −4 000` → +4 000 both years, as observed.
- **[R]** 1713, person 20 (cash −4, raw NW −4, cache 99 996). The NW 0 < cache test dismisses him (`0x66420`). The cache becomes 0 (`0x6685C`, the clamped value). `init_wealth(20, 7000)` then runs with o = 0 and `T = OFFICE_WEALTH[0]`, in 8 315..8 319: `d = −⌊20·T/100⌋ = −1 663` → cash 1 659. With the raw −4 the gap is T + 4, which gives 1 664 and cash 1 660, our value. So the 1-Taler case is the same clamp. The division needs no other change.
- For the computer yearly call (`0x66915`) the fresh clamped NW equals the cache written at `0x6685C`: the cache holds `clamp0(NW)` from the start of the same iteration, and dismissal, title step and skill gain do not change NW. For the turnover call (`0x66CBD`) the cache is the predecessor's stale value. Use the recompute in both cases.
- Overflow: `pct·(NW − T)` wraps at 2³¹. For the turnover call (pct 100) that happens when `NW − T > 21 474 836`. The newcomer inherits the predecessor's branches (`rules-66` §3), so late-game values can reach it. Compute in wrapping i32, not i64.

Answer: fresh `clamp0(raw net worth)` via `0x44640` + `0x441F0`. Signed 32-bit wrapping product, `IDIV` truncation toward zero. Both A/B cases (1783/1785, 1713) are this clamp.

## 2. Turnover, replacement draws, and the real 1621 divergence

### 2.1 Turnover (`0x66992..0x66CC2`), verified against `rules-03` §4.5 / `rules-05` §9
Once, before the location loop (`0x66992..0x66A0C`): a 192-byte flag array is cleared, then for every live type-0x2C record (`rec_find(0x2C, 0xFF, 0xFF)`) `flag[rec+4] = 1`. This is a **snapshot**: records purged later in the loop still block their target. No effect in practice, because purge mode 1 never deletes another owner's type-44 record.

Per location L = 0..13 (`0x66A18`):
1. `rand(100) < 15 + 10·(L < 13) + 10·(L < 10)`, else next L.
2. `x = person_pick_random(L, 0xFF, 0xFF, controller 0)` (`0x66ABC`). Pool = slots with gender byte ≠ 0xFF, +0x0F = L, controller nibble (+0x10 high) = 0, in slot order. Officeless persons have +0x0F = 0 and are in L = 0's pool. The function draws `rand(n)` only when n > 0. With n = 0 it returns 0xFF with no draw, and L is skipped.
3. Skip x, with no draws, if any of these hold, tested in this order: x owns a property of kind 2, then kind 1 (`prop_iter(2/1, 0xFF, x)`); some kind-0 property has +0x53 = x (director); some human (gender ≠ 0xFF, controller ≠ 0) has spouse +0x04 = x; some live type-0x1E record has +9 = x; `flag[x]`.
4. `purge(x, 1)` (no draw).
5. `rand(4)`. Non-zero: `person_reinit(gender 0, name rand(117), controller 0, slot x)`. Zero: gender 1, name `rand(70)`. The name draw comes after `rand(4)` and before the call.
6. Inside `0x42CF0`: `rand(10)` → +0xF6, `rand(15)` → +0x02 (25 + r), 192 × `rand(5)` → +0x20.. (then +0x20+x = 100). Field list as in `rules-66` §3. It writes only those fields. +0x01, +0x05..+0x07, +0x0E, +0x14..+0x17, +0x1C..+0x1F and +0xF4 keep the predecessor's bytes.
7. `+0x00 = gender` again, `+0x0D = 1 + rand(2)`, `init_wealth(x, 100, 10 000 000)` (§1).

Name pointer: `0x42C40` writes the dword +0x09..+0x0C = `0xB4FB8[name·4]` (gender 0) or `0xB531C[name·4]` (gender 1) for computers, `0xE377C + 24·name` for humans. These are runtime addresses of the name strings. They are part of the save image, so byte parity needs them. The A/B diff tool skips +0x09..+0x0C.

Iterator quirk (`0x434E0`) [C, effect G]: "next" increments the slot and tests it before the bound check. After a match at slot 191 it reads "slot 192" at `0xEF47C`, the iterators' own key/mask words. Unreachable for computer-only pools in practice, since computers occupy slots < 160.

The documented turnover (`rules-03` §4.5, `rules-05` §9) is **complete and correct** apart from the snapshot detail above.

### 2.2 1621 re-checked [R]
The FIDELITY note "the original replaced only person 25" is wrong. In `auto-21` persons 25, 64 and 94 all have fresh favour rows (48..52), title 1, office 15 and new life values. Ours differs from them only in the name-pointer bytes. The six appointments of ours (156→9/4, 106→9/2, 88→7/0, 99→3/2, 83→3/1, 49→2/5) are exactly the office changes between `auto-20` and `auto-21`. Turnover and elections are in step.

The differing favours toward 63/85/137 come from the mistress lottery at `0x69B73` (10 × `0x20A00(person_pick_random(0xFF,0xFF,0xFF,0))`). The original's picks are 137, 144, 96, 155, 127, 46, 120, 10, 5, 109: exactly ours shifted by **one draw**. With one extra draw inserted before the lottery, 1621 is **byte-identical (0 of 69 203 bytes)** from the year-end-start anchor `MAD_RESEED=f5550b02`.

### 2.3 The missing draw: disaster aftermath `0x19360`
The world-record loop (`0x69A73..0x69B07`) visits every live record with owner 0xC0 in heap order. It first decrements `+3` (`DEC`, wraps), then dispatches type 2 → `0x19360`, type 4 → `0x19890`. Type 3 (auction) is only decremented. `0x19360(r)`:
1. `+3` bit 7 set (creation year): clear bit 7, return. No draw.
2. Otherwise **always** `rand(10)` (`0x193AF`), **also when the counter is now 0**.
3. Hit (`< 2`): plague (`+4 = 2`): `pop = (pop · 95 mod 2³²) / 100` (`IMUL r32` then `DIV` with EDX = 0, unsigned, wraps for pop > 45 210 182). Then if `pop < 1000`: `pop = 1000`, else `+3 += 1`. Then the report line (no draw).
4. Then if `+3 == 0`: clear city +0x6E bit 7 and delete the record.

So a record that reaches counter 0 still draws. A hit at counter 0 extends it (counter 1, not deleted) unless the population was raised to 1000. 1621 had record `t2 o192 k8 c1` (flood, city 8) reaching 0. Ours deleted it without the draw.

Answer: per replacement: `rand(100)`, `rand(n)` pick; on a successful filter `purge(x, 1)`, `rand(4)`, `rand(117|70)`, `rand(10)`, `rand(15)`, 192 × `rand(5)`, `rand(2)`. The docs were right. The 1621 divergence is the aftermath draw at counter 0 (`rules-06` §2 ambiguous, see Corrections).

## 3. Camp raids (castle step, `0x69082..0x69A41`)

Per property i = 0..191 with kind 1 or 2 and a computer owner, after the sale step (step numbers of `rules-07` §3b (5)). Pseudocode of `0x694DE..0x69779`:
```
if b3 < 50:    if rand(100) < 30: b3 += 20 + rand(10); castle → text 0xC1E00
if b5C < 70:   if rand(100) < 5:  for k in 0..3: b5C+k = min(100, b5C+k + 2 + rand(10)); text 0xC1E20
if b04 < 80:   if rand(100) < 50: b04 += 1                       ; 0x695D8..0x695F6
if rand(100) < 40: t = 40 + rand(40); n = rand(4); add_troops(i, n, t)
if kind == 2 (castle):
    if rand(100) < 60: type 53, counter 2; +4 = rand(3); +5+k = troops[k]·(20 + rand(40))/100
elif kind == 1 (camp) and year (word 0xEF4B8) >= 1608:   ; 0x696FB, JNC = unsigned ≥ 0x648
    if rand(100) < 50: type 54, counter 2; +4 = rand(3); +5+k = troops[k]·(40 + rand(40))/100
```
The year is tested before the roll: a camp before 1608 draws nothing here. A castle that misses its 60 % roll falls into the camp test, fails the kind check and draws nothing more. `year` is the year being closed (it is incremented at `0x4B3C1`, after `year_end_world` returns). The `+0x04` increment comes before the troop roll and the raid roll. `rec_new` writes only bytes 0..3, so +4..+8 are always written explicitly here. Our implementation of this block matches.

1611 [R]: the camp differences are a stream offset that enters **before** the castle step. With 10 draws removed in front of the castle step (`MAD_CSHIFT=-10` at the 126-byte anchor `e295b715`), all property bytes and both type-54 records (o138 k49, o145 k50) match. The 41 remaining bytes are the auction (`0x27680` at `0x688F6`: lot 0 sold for 250, not 275; lot 1 sold to 116 for 2 250, not to 96 for 3 250) and the favour of 33 persons toward 140. The auction code calls no favour function, so that favour change comes from elsewhere between the elections and the castle step (sabotage `0x689D8` is the candidate) [G]. Open: anchor 1611 at the year-end start, as for 1621, and compare the auction bid draws.

Answer: `rules-07` §3/§3b are correct: year gate (≥ 1608) before the 50 % roll, `+0x04` step before the troop and raid rolls, type 54 created only on that roll. 1611 diverges earlier (auction).

## 4. Castle auction lot owner `[ebp−0x48]` at `0x69A3C`

`year_end_world` writes `[ebp−0x48]` only at `0x69E04`/`0x69F50` (record pass, later). Its callees run below its ESP and cannot touch the slot. So the byte is what the **caller's earlier calls** left at that address. `year_end_world` is called from the main loop at `0x4B3B7`. If c is that loop's ESP at its call sites (no stack arguments pending at any of them), the slot is `c − 0x50`.

Main-loop path before the year end (`0x4B154..0x4B31E`): per human, `rec_find(0x14, h)` and `rec_find(0x15, h)`. For a prison record with counter > 0 the loop sets phase 6, decrements the counter and calls `0x2D750(h, 0, 0, 0)` (`0x4B1B8` / `0x4B214`). Phase 6 → compaction `0x42580` (`0x4B2D4`), next human. After the last human comes `0x433E0` (`0x4B31E`), then `0x66220`.
- `0x2D750` (EBP = c−8, ESP c−0x30) calls `rec_new(0x39, h, 0xFF, 25)` (`0x2D786`). `rec_new`'s EBP = c−0x38, and it stores its type argument AL at `[EBP−0x18]` = **c−0x50**. So the slot holds **0x39 = 57**.
- The later calls do not reach c−0x50: `rec_find` (lowest c−0x24), `0x42580` (c−0x2C), `0x433E0` (c−0x24). None of them calls deeper.

So in a year whose last processed human was in the debtors' tower or prison with a counter > 0 (every "prisoner year" of the passive run), the lot owner byte is **57**. **[R]** 1794 (auto-247): original lot owner 57. Hardware interrupts that might use the same stack are not modelled [G: none observed].

In a year where the last human played a turn, the last deep call is `turn_end_settlement` `0x61A70` (EBP = c−8). The slot is its own local `[ebp−0x48]`, written only at `0x64E24` (the dword handle returned by `0x131E9(0x280, 0x20)` in the jury sequence). So the byte is the low byte of that handle if the jury ran that turn. Otherwise it is whatever an earlier phase left there [L, not traced further]. A port can use: prisoner year → 57; else the castle owner, marked as unverified.

The same slot is the owner of the dead type-51 branch (`0x698CD`).

Answer: 57 (`rec_new`'s type byte from `0x2D750`) in prisoner years. `rules-66` §11 "a callee left it" is wrong: it is the caller's previous call.

## 5. 1777 (auto-230 → auto-231) city growth [R]

Every city except 4 matches `pop' = pop·(1000 + rand(50))/1000`. City 4: 198 300 → 201 381 is no such product. `auto-231` has a new record `t2 o192 k4 c2 [00, 01, F1 06]` (fire, year 1777) and city 4 +0x6E = 0x8D (bit 7 set). That is a city disaster `0x18BD0` (`rules-06` §2): `L = rand(25)·pop/100 + 10` with `rand(25) = 3` → L = 5 959, pop 192 341, then growth `g = 1047`: 192 341·1047/1000 = 201 381.

The A/B tool's `cg` filter skips only cities whose population fell overall. City 4 lost 5 959 and still grew in net, so no state passed. Nothing is undocumented. The tool should accept, per city, "growth from any pop ≤ before".

Answer: an ordinary documented fire in city 4 before the growth step.

## Corrections to other docs
- `rules-06` §2 "Aftermath": the order is decrement (in the year-end loop), then bit-7 test, then **`rand(10)` always, also at counter 0**, then the extension/plague effect, and only then the counter-0 delete. A hit at counter 0 keeps the record (counter 1) unless pop < 1000. The plague product `pop·95` is 32-bit (`IMUL`) and wraps above 45 210 182 (closes the [UNVERIFIED] on width).
- `rules-66` §4: "NW" = `clamp0(net_worth_raw)`, recomputed in the call (not the +0x1C cache). Product 32-bit wrapping, `IDIV` truncation toward zero.
- `rules-66` §11 / `rules-07` §3b (4): the uninitialised owner byte is set by the caller's previous calls, not by a callee of `year_end_world`: 0x39 = 57 in prisoner years (§4).
- `rules-03` §4.5 / `rules-05` §9: the type-44 exclusion uses a snapshot taken once before the location loop (`0x66992..0x66A0C`).
- `docs/FIDELITY.md` "A/B comparisons 2026-12" items 3 and 4 misread the data: 1621 replaced 25, 64 and 94 in both games, and the cause is §2.3. In 1611 the stream is already offset at the auction, before the castle step.
