# Auction lot destination, tribute and feast records (rules-76)

Two questions after the 2026-12c year-end A/B (`docs/FIDELITY.md` "Re-run 2026-12c"): why year 1701 (pair 134) still differs, and what the original does with record types 27 (0x1B) and 28 (0x1C). Conventions as in `rules-75`: `rand(n)` = `0x36FF0`, `rec_new` = `0x424A0`, `rec_find`/`rec_next` = `0x426B0`/`0x427B0`, `rec_delete` = `0x42550` (sets bit 0x80 of the type byte), `pay` = `0x43860`, `cash_add` = `0x43790`, `prop_iter(kind, place, owner)` = `0x42A50`, `pick_property(kind, place, owner)` = `0x42B90` (all matching properties in slot order, one `rand(n)` if n ≥ 1, also for n = 1; none and no draw if n = 0), `favour_up(a, b, x)` = `0x43620`, `print` = `0x322C0`, `branch_add_transporters(b, type, count, cond)` = `0x43930`, `Fy(k)` = `0x173D0`, `standing(p, k)` = `0x17430`, `office_income(p)` = `0x5E500`. Property `0xDC86C + 96·i`, city `0x85F04 + 140·c`. Tags: **[C]** instruction level, **[L]** decompiler/xref only, **[R]** checked against the original's autosaves with `yearend_parity`. Everything is [C] unless marked.

## 1. Year 1701: the goods lot's destination branch is random

### 1.1 What differs
- `anchor 8 40` finds no state for 1701 because person 3 (one of the first eight, place 1 office 0) is dismissed: his dismissal draws sit inside the skill-gain sequence the anchor matches. `anchor auto-134.DAT auto-135.DAT 3 40` finds the year-end start **`66bbfc0d`** (2 draws before the loop match). [R]
- From that state (build `ad13cc6`), 852 bytes differ. The office cycle, the replacements (22, 56, 153, 155) and the seven appointments already match. The auction (four lots, all from dummy sellers) is the first divergence: lot 0 matches (111 buys 7 transporters of type 2 for 2 000), but lot 1 goes to 103 for 1 600 in ours and to **78 for 1 600** in the original, lot 2 to 91 for 375 in ours and to **5 for 450** in the original, and lot 3 (residence 6663 at place 3) is sold to 158 for 8 000 in ours and **unsold** in the original. Everything after the auction (castle step, mistresses, record pass, city growth) is shifted, which gives the other ~800 bytes (favour, props 48/49, cities +0x0E/+0x84).
- Cause: after lot 0 the original made **one more `rand(n)` draw** than ours. It is the winner's destination branch.

### 1.2 Rule (`0x27680`, goods lots, `0x28186..0x2833A`)
For a type-12 lot (+4 transporter type t, +5 count, +6 condition), after `0x26A50` returns a winner w ≠ 0xFF:

1. **Destination d:**
   - t = 1 or t = 4 (need code 0x0B, the water-bound types): for c = 0..9 in city order, the first c with the navigable flag `0x85A00[c]` ≠ 0 **and** `prop_iter(kind 0, c, w)` ≠ 0; d = that `prop_iter(kind 0, c, w)` (w's first branch in that city, slot order). No such c: d = none. No RNG.
   - any other t (need 0xFF): **d = `pick_property(kind 0, any place, w)`**, a uniformly random branch of w: one `rand(n_branches)` draw when w has at least one branch (also when he has exactly one), none otherwise.
2. Text: d ≠ none → `0xB71CC` `[EXE text]` (w, count, 0x13 + t, d's place); d = none → `0xB71D8` `[EXE text]` (w). d ≠ none → `branch_add_transporters(d, t, count, condition)`.
3. `pay(w, price)`, then `cash_add(owner byte +2 of the lot's property, price)`: the money goes to the **current owner of the lot's branch** (property `[record +2]`), as for residence and castle lots (`rules-75` §2.3). For a dummy lot that is the dummy seller.
4. Record deleted.

Ours takes the first branch of w in slot order (water types: the first navigable one) and makes no draw. For water types the original's order is **city order**, not slot order; the two differ when w has port branches in several cities created out of city order.

[R] With rule 1.2 applied locally (no other change): 1701 reseeded at `66bbfc0d` is **0 bytes** (lot 1 → 78 for 1 600, lot 2 → 5 for 450, lot 3 unsold), and `yearend_parity batch 20000` on pair 134 hits 0 bytes at k = 2 129 (was 2 030 bytes). The anchored auction years 1611, 1641, 1673, 1788 and 1837 stay at 0 bytes (their goods-lot winners had no branch, or no goods lot was sold).

### 1.3 No attendance: unsold transporters are not returned
`[ebp−0x34]` is the attendance flag (OR of the lot owners' controller bytes, or the answer to `[EXE text]`). For a goods lot with the flag 0 the code jumps straight to `rec_delete` (`0x28064` → `0x2836D`): **no** `branch_add_transporters` back to the lot's branch. Only a lot that was offered and got no bid returns its transporters (`0x28341..0x28368`). `rules-68` §2.2 ("Unsold, or nobody attends → added to P") is wrong for the "nobody attends" case. A human seller forces attendance, so this only affects computer lots, whose dummy branch is freed at the end of the day anyway (`rules-68` §2.3). No A/B year can show it. The sim adds them back in both cases.

## 2. Record types 27 (tribute) and 28 (feast)

### 2.1 Where they are created
`rec_new` has exactly one call site with type 0x1B and one with type 0x1C (all 86 call sites checked).

- **Type 27** at `0x1F5B5`, in the siege handler `0x1F2A0`, **human besieger path only**. The handler tests the besieger's controller nibble at `0x1F316`. The computer path (`0x1F795..`) plunders and never creates a tribute. Created when the human's answer to the siege-won menu is 1 or 2 (0 and 2 also plunder first, `0x1F100`). In order: `rec_new(27, besieger, key 0xFF, counter 3)`; +4 := city; +5 (u32) := city population (`0x85F12 + 140·c`, after plunder if both) + 100 + **`rand(1000)`**; counter := 3 + **`rand(4)`**. Text `0xB6400` `[EXE text]` with (2·amount, city, year + counter, amount); `cash_add(besieger, 2·amount)`. Then text `0xB6404` `[EXE text]` and the siege record is deleted.
- **Type 28** at `0x204FD`, in the feast planning menu `0x20160`. Its only caller is `0x5F080` (the human's privilege menu, privilege 8). Record as in `rules-08` §2.1: key = the chosen branch, counter = years ahead + 1, +4 musicians 0..4, +5 size 0..3. Computer persons never create one: their privilege-8 feast (`rules-09` §1 row 1) acts at once and writes no record.

So **both types are owned by humans only.**

### 2.2 Where they are ticked
- **Turn-end settlement `0x61A70`, record countdown** (`rules-37` §2.1). For the current human p: `rec_find(any type, p, any key)`, heap order, counter −1, then dispatch through the table at `0x63680` (index type − 6): type 27 → `0x200F0`, type 28 → `0x20530`. Neither is deleted by the dispatcher. This is the only place their handlers are called (`0x200F0` and `0x20530` each have one caller, at `0x6391C` and `0x638AC`).
- A human whose turn is skipped (debtors' tower or prison, phase 6) has no settlement that year. His type 27/28 counters do not move and nothing is paid or held.
- **Year-end computer record pass `0x69DEE..0x69F53`** (`rules-75` §1.2): its dispatch is 0x12 trial, 0x16 duel, 0x19 siege, 0x1A relief, 0x1D mistress, 0x32 revenge. Types 0x1B and 0x1C go to the default branch: **counter 0 → `rec_delete`, nothing else** (`0x69F16..0x69F28`). The pass only visits computer persons, except when a handler leaves the shared person iterator on a human (`rules-75` §1.3: revenge try 5 row 15 calls `person_first(a.loc, any, any, controller 1)`). Then that human's records are decremented there too. A type 27 or 28 reaching 0 in that pass is **deleted without payment or feast**.
- Nowhere else: no turn-start step, no `settlement_pre` `0x61410`, no other `rec_find` with type 0x1B/0x1C ticks them.

### 2.3 Tribute handler `0x200F0` (no RNG)
`print(0xB640C → 0x9FAAB "Aus %o erhaltet Ihr Eure jährliche Tributzahlung über %d Taler.", city, amount)`; `cash_add(owner, amount)`; counter 0 → `rec_delete`. It pays on every visit, including the visit that brings the counter to 0.

`rec_new` always appends (bump pointer `0x85A1C`, no hole reuse) and `rec_next` compares with the live end. So a tribute created by a siege handled in the same countdown pass is visited later in that pass: counter c0 − 1 and the first payment in the conquering turn. Total payments = c0 = 3 + `rand(4)` (one per turn-end settlement that runs, the first in the conquering turn). This upgrades `rules-07` §6.5 from [L] to [C].

### 2.4 Feast handler `0x20530`
Counter ≠ 0: returns at once (record kept). Counter 0, in this order:
1. Window, picture 0xBB, `music(1, 0)`. Song 1 is a fixed song: **no RNG** (`rules-14` §1.4: only codes 0x19..0x1E draw). `rules-37` §2.1 "RNG via music" is wrong.
2. cost = (B + 1)·1000 + **`Fy(500)`** (one `rand(60)`), B = +4 musicians. `pay(host, cost)`.
3. n = (`office_income(host)` + **`standing(host, 1)`**) / 130 **+ 1**, unsigned 32-bit division. That is n iterations, each G += **`rand(A + 2)`** + 2, A = +5 size. `rules-08` §2.2's "i in 0 .. x/130" means x/130 + 1 iterations. The sim runs x/130.
4. Food 3G and drink 2G from the branch `[record +2]`, quality q, as `rules-08` §2.2 (no RNG).
5. Chronicle `0x2D750(host, code 2, q)`.
6. q ≥ 5: `rec_find(type 0, host, any)`; if found and +4 = 12 (mission kind 12) and q = 5: +5 += G.
7. G/4 times (signed division): x = **`rand(q + 1)`** first, then t = **`rand(192)`**, then `favour_up(host, t, x)` (EAX host, EDX t, EBX x: favour of t toward the host rises by x; t may be an empty slot). The sim draws `rand(192)` before `rand(q + 1)`.
8. `rec_delete`, picture 0xB7, "Ereignisse" window.

Draw order of a held feast: `rand(60)` (Fy), the `standing` draw, n × `rand(A+2)`, then (G/4) × (`rand(q+1)`, `rand(192)`).

## 3. What the implementer must change
1. **Auction goods lot destination** (`auction.rs`, type-12 sale): §1.2 rule 1. For non-water types call `pick_property(KIND_BRANCH, w)` (one draw when w has a branch). For water types (1, 4) take w's first branch, slot order, in the first navigable city 0..9 in city order. Credit the price to the lot branch's current owner, not the record's owner byte (§1.2 rule 3).
2. **No attendance** (§1.3): do not return an unoffered goods lot's transporters to its branch. Only an offered and unsold lot gets them back.
3. **Year-end record pass** (`turn/year_end.rs` `computer_record_pass`): remove the `27 => tribute_tick` and `28 => hold_feast` arms. Types 27 and 28 take the default arm (counter 0 → delete). Keep both handlers in the turn-end settlement `record_pass` (`turn/settlement.rs`), where they already are.
4. **`hold_feast`** (`social.rs`): guest loop x/130 **+ 1** iterations (unsigned division of the sum). Favour loop draws `rand(q + 1)` before `rand(192)`.
5. `tribute_tick` and the tribute creation (`siege.rs`) already match §2.1 and §2.3. Only humans reach the creation, as in the original.

## Corrections to other docs
- `rules-68` §2.2: "or nobody attends" is wrong. Without attendance the goods lot's transporters are not returned (§1.3). Goods-lot money goes to the property's owner byte (§1.2 rule 3; same address `0x2832D` it cites).
- `rules-08` §1: goods lot destination is random (non-water) or city-ordered (water), §1.2. §2.2: the guest loop runs x/130 + 1 times. The favour loop's argument order is [C]: amount `rand(q+1)` first, person `rand(192)` second.
- `rules-07` §6.5: payment count and the visit in the conquering turn are [C] (§2.3). Tribute records exist for human besiegers only.
- `rules-15` §7.5 and `rules-19` §4 item 3 call the feast "type 23". It is **type 28** (dispatch table `0x63680`, index 0x16 → `0x638A6` → `0x20530`). Type 23 has no handler (default).
- `rules-37` §2.1 row "28 feast … (RNG via music)": the music call draws nothing. The RNG is Fy, standing, guests and favour (§2.4).
- `rules-75` §1.2 / `rules-04b` §3.6: confirmed. Types 0x1B and 0x1C get only "counter 0 → delete" in the year-end pass.
