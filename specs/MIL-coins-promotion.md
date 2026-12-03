# MIL-PROM: Gold coins and soldier promotion

Status: draft (read from the binary; no in-game measurement)
Owner question(s): leftover of plan 3.2 ("soldier promotion with coins"); see `ECO-professions.md`
Game build: 11757

## Summary

Military buildings order gold coins for their soldiers. Every 301 ticks a
global promotion run visits every military building: if it holds at least one
coin and at least one soldier below the top rank, it promotes **one soldier of
each rank below general** (at most four soldiers) and uses **one** coin for the
whole step. Promotion changes the soldier's profession to the next rank; the
cost lists of `Jobs.lua` ("previous rank + coin") are not used for it.

## Rules

### MIL-PROM-1 Ranks

- **MIL-PROM-1.1** A player has five soldier ranks, index 0 to 4: private
  (`good_soldier0`, 15E86843), private first class (BA0E7F83), sergeant
  (466C6C23), officer (906014F3), general (559DDEA3) (`ECO-professions.md`
  ECO-PROF-2). A soldier's rank is the index of its profession in this list.
  Confidence: high.

### MIL-PROM-2 Which buildings take part

- **MIL-PROM-2.1** A building **can use coins** when all hold:
  - its type claims territory (territory range > 0, `bp_setTerritoryRange`);
  - its type is not a warehouse that keeps soldiers (headquarters, harbour:
    these keep soldiers by rank in stock instead);
  - at least one soldier that is present in the building (not out
    defending or attacking) has rank 0 to 3.
  Confidence: high for the checks; medium for naming the type flag
  "warehouse that keeps soldiers".

### MIL-PROM-3 Ordering coins

- **MIL-PROM-3.1** A military building checks its coins once every 33 ticks,
  on the ticks where `(t + k) mod 33 = 0` (unsigned 32-bit sum), `t` the
  logic tick and `k` the low 32 bits of the building's **object number**: a
  64-bit counter shared by all game objects that get one (buildings, ships,
  ...), handed out in creation order and saved with the game (Q-056).
  Confidence: high for the period and the field; medium for which objects
  share the counter.
- **MIL-PROM-3.2** At a check:
  - if no soldier is present, or the building's **coin supply switch** is
    off (the player command "toggle gold coin supply", `toggle-coins`, per building), or the
    building cannot use coins (MIL-PROM-2.1): its open coin orders are
    cancelled;
  - otherwise, only if it has **no** open coin order: it orders
    `stock limit - coins in store` coins (the building type's stock limit,
    `bp_setStockLimit`), one order per coin.
  **"No open order" exactly (2026-11-17 day, E-mil-023: code reading, the Hard recording E-trace-013
  and an experiment build; high):** the test is that the building's own list of orders is empty,
  whatever their good, and an order that is served stays in that list until its ware is delivered
  (`ECO-requests-dispatch.md` ECO-REQ-5.3f: it leaves the open orders the matching sees, not the
  building's list). So while a coin is on its way the building orders none, even with its store
  empty: a barracks (stock limit 1) gets one coin at a time. Test T13.
  Confidence: high. The coin supply switch is **on** when a building is
  created (Q-056). Confidence: high.
  **An upgrade** (`MIL-building-upgrade.md` MIL-UPG-2.4) costs the building its
  open coin orders, so its next check orders `stock limit - coins in store` for
  the new type (2026-11-28, E-mil-049; T15). **When, and which (corrected
  2026-12-02, E-mil-056: code reading, memory pictures of the four-player game
  and an experiment build; high):** not at the type change, but when the
  **builder's last step ends with no work left** (the tick before the type
  change), in the settlers' part, so **before that tick's order matching**. Every
  order of the building without a ware goes, whatever the good; an order whose
  ware is on its way stays. It matters when a matching (every 11 ticks) falls in
  that tick: the old orders are no longer raised and cannot be chosen. Test T16.
- **MIL-PROM-3.3** Coins are delivered by order matching
  (`ECO-distribution.md` ECO-DIST-3; coins never take a free ware, ECO-REQ-5.3).
  Which coin order is served: the open coin orders are gone through in list
  order, and **each order** whose building is reachable and can use coins
  raises that building's coin accumulator by `1 / n`. So a building with k
  open coin orders is raised k times in one choice (2026-11-28, E-mil-049: the
  memory pictures of E-trace-042, code reading and an experiment build; high;
  Q-1099). The order is taken as the best so far when its building's
  accumulator, as it stands after its raise, is strictly higher than the best
  order's building's accumulator as it stands then (so the first order wins on
  ties, and later orders of the best building do not displace its first). The
  best order is served and its building's accumulator is set to 0. A choice is
  made only when a warehouse can send the coin; while none can (its door
  blocked), no accumulator changes (T14). `n` is the building's
  **enemy distance** (`MIL-soldiers.md` MIL-SOL-3.1): the distance to the
  nearest occupied military building of an enemy, 1000 if there is none. So
  buildings near the enemy collect coins faster. Before the first distance
  update `n` is unset (-1): no increment, and the accumulator starts at -1;
  the first update sets the accumulator to 0 (Q-056). **Only that first
  update** resets it; later distance updates (every 11 ticks) change `n`
  only, so an accumulator carries over between servings for as long as the
  building waits (Q-140). The raise is `acc = float32(acc + float32(1 / n))`
  (`ECO-time-units.md` ECO-TIME-5.1). Confidence: high.

### MIL-PROM-4 Promotion

- **MIL-PROM-4.1** A global promotion counter runs once per logic tick, after
  the transport and resource updates (ECO-REQ-0.1). While it is above 0 it is
  lowered by 1; when it is 0 the promotion run happens and the counter is set
  to 300. So runs are **301 ticks apart**. The counter is saved with the
  game. It is **300 at game start**, so the first run is in **tick 300**
  (Q-056), then 601, 902, ... Confidence: high.
- **MIL-PROM-4.2** A run visits all military buildings of all players, in the
  world's military building list order. For each building that can use coins
  (MIL-PROM-2.1) and holds at least one coin:
  1. Go through its soldiers in their list order. A soldier that is present
     and has rank `r` from 0 to 3 is promoted to rank `r + 1` if no soldier
     of (original) rank `r` has been promoted in this step yet.
  2. Then remove **one** coin from the building's store.
  So one coin promotes up to four soldiers, one per rank 0 to 3; a soldier
  promoted in this step is not promoted again in the same step.
  Confidence: high.
- **MIL-PROM-4.3** A promoted soldier keeps its place in the building; only
  its profession (rank) changes, and the player's counts of soldiers per
  rank are updated. Confidence: high.

## Constants

| Name | Value | Unit | Confidence | Evidence ref |
|---|---|---|---|---|
| coin check period | 33 | ticks | high | E-mil-001 |
| promotion period | 301 (counter 300 .. 0) | ticks | high | E-mil-001 |
| promotions per coin | up to 4 (one per rank 0..3) | soldiers | high | E-mil-001 |
| coins used per step | 1 | | high | E-mil-001 |
| ranks | 5 | | high | E-mil-001 |

## Test cases

| ID | Setup | Action | Expected |
|---|---|---|---|
| T1 | barracks with 2 privates present, 1 coin | promotion run | the first private in the list becomes private first class; the other stays private; coins 0 |
| T2 | building with one soldier of each rank 0..4 and 1 coin | promotion run | ranks become 1, 2, 3, 4, 4; coins 0 |
| T3 | building with 3 privates and 3 coins (no new coins arrive) | three runs (301 ticks apart) | after run 1: ranks 1,0,0; run 2: 2,1,0; run 3: 3,2,1; coins 0 |
| T4 | building with only generals present, 2 coins | run | nothing changes; coins stay 2 |
| T5 | coin supply switched off, 2 open coin orders | next coin check | both orders cancelled |
| T6 | stock limit 2, 0 coins in store, no open order, soldiers present below general | coin check | 2 coin orders filed |
| T7 | same with 1 open order | coin check | nothing filed |
| T8 | headquarters with privates and coins | promotion run | no promotion in the headquarters |
| T9 | new game | promotion runs | ticks 300, 601, 902 (none in tick 0) |
| T10 | building with object number 5 | coin checks | ticks 28, 61, 94, ... ((t + 5) mod 33 = 0) |
| T11 | two buildings with open coin orders (first one first in the list), enemy distances 10 and 30, accumulators 0 | three coin servings in a row | after the raises: 0.1 / 0.033333335 -> first served, reset 0; then 0.1 / 0.06666667 -> first; then 0.1 / 0.10000001 -> **second** served (float32 sum is larger, ECO-TIME-5.1), reset 0; the first building's accumulator stays 0.1 |
| T11a | as T11, a distance update between the servings | serving | accumulators are not reset by the update (only the first update sets 0) |
| T12 | new building | coin switch | on |
| T13 | 3.2 (a served order still counts): E-trace-013 (R3, the Hard game), player 1's barracks 96422 on (127, 33) (stock limit 1, finished, its soldiers present, no coin in store), checks at the counters with (t + 96422) mod 33 = 0: 49174, 49207, 49240; its coin order of 49174 served at 49181 (a helper of the warehouse on (120, 59) carries the coin out, its door then waits 30 ticks) | the checks of 49207 and 49240 | no new order: the coin is still on its way (recorded: no other coin leaves for 96422 before 50150). Ordering again at each check (a served order not counted) sends coins at 49214 and 49247 as well; the first keeps that warehouse's door waiting at counter 49217, so the take-out pass of 49217 (`ECO-distribution.md` ECO-DIST-1.7) draws 5 numbers instead of 6 and the Hard game's generator differs from trace tick 49218. Experiment build (the tick-exact branch's head; the building's order counted while its coin is with the helper or on the roads): the Hard 150 000 pair moves from settlers 49500, generator 49218 to settlers 50700, generator 50659 (buildings 50700 as before); every other pair unchanged |
| T14 | 3.3 (one raise per order, Q-1099 (1), E-mil-049): E-trace-042 (MP_6P_the_others, five Hard computer players), player 1's coin orders at the matching of counter 19 536: (63, 96) (stock limit 4, enemy distance 22), (63, 104) (2, 26), (67, 88) (2, 14), (69, 103) (1, 22) | the accumulators in the memory pictures every 11 ticks from 19 400 and the coin's target | each run raises them by 4/22, 2/26, 2/14 and 1/22; the runs of 19 514 and 19 525 (no warehouse can send) change nothing; at 19 536 (67, 88) reaches 0.4286 (against 0.3636, 0.3077, 0.0455), wins and is set to 0; the coin 28106 goes to (67, 88) (recorded). One raise per building gives 0.136 / 0.154 / 0.143 / 0.045 and sends it to (63, 104): the game's settlers first differ at 19 810. With the rule (experiment build): the game equal to the original in settlers, buildings and generator in every recorded tick to 20 450 |
| T15 | 3.2 (an upgrade drops the coin orders), 3.3, Q-1099 (2): E-trace-042, player 5's (86, 33), a guard house (stock limit 2) with two coin orders from counter 6333 never served, upgraded at counter 15 519 to a type with stock limit 4 | its raises per run, the choice of 20 394 | raised 4 x 1/22 per run in the memory pictures (two orders kept: 2 x 1/22); the run of 20 394 picks (86, 33) with 0.5455 (the pictures give (77, 40) 0.25, (84, 38) 0.4545, (85, 26) 0.2, (91, 33) 0.4444 after it). With T14's rule and this one (experiment build): ours' accumulators of player 5's five buildings equal the pictures in all 91 runs from 19 400 to 20 394 |
| T16 | 3.2 (an upgrade's orders go with the builder's last step; E-mil-056): E-trace-044 (MP_4P_Fight, players 1 and 2 of profile 2, player 3 of profile 3), player 3: (31, 21) (enemy distance 17, two coin orders) changes type in counter 12 783, its builder's last step ends in 12 782, a matching tick; (21, 30) and (21, 20) (both distance 27, two orders each) | the choices of 12 782, 12 793; the accumulators in the memory pictures; the coin of 28 919 | 12 782: (31, 21) is not raised and (21, 20) (0.2222) is chosen; pictures: (21, 30) / (21, 20) 4/27 and 0 at 13 000, 2/27 and 10/27 at 14 000, and so on; the coin 22900 goes to (21, 45). Dropping the orders at the type change leaves (31, 21) to be chosen in 12 782, exchanges the two accumulators in every picture from 13 000 to 28 000 and sends the coin to (31, 21). Experiment build: all 388 accumulators of the pictures to 32 000 equal; settlers / buildings / generator 29 070 / 30 300 / 30 752 -> 31 190 / 32 950 / 31 931. The war's eleven upgrades have no matching in that tick and are equal either way (658 accumulators) |

## Evidence

Each evidence id with the kind of evidence it is. Where in the original program each was found is kept in the investigation's private records under the same id.

| Ref | Kind | Where | Note |
|---|---|---|---|
| E-mil-001 | code reading | `S2DNG.exe` | tick driver: order of the per-tick updates; military update last but the triggers |
| E-mil-001 | code reading | | global military update; promotion counter 300 |
| E-mil-001 | code reading | | can use coins; promotion step; rank change; rank index |
| E-mil-001 | code reading | | coin check every 33 ticks; no open order; soldiers present |
| E-mil-023, E-trace-013 | code reading, recording, experiment build | (session 2026-11-17 day): the coin check's test of the building's order list; R3's coin ware for 96422 and the warehouses' coin stock | 3.2 (T13) |
| E-mil-001 | code reading | | coin order choice: accumulator 1/n, highest wins, reset |
| E-mil-001 | code reading | | warehouse soldier ranks (castle soldier amounts), type flag shared with MIL-PROM-2.1 |
| E-mil-005 | code reading | | only the first distance set resets; raise in float32; strict-greater choice |
| E-mil-049, E-trace-042 | memory pictures, code reading, experiment build | (session 2026-11-28 rec): E-trace-042's 94 memory pictures 19 400 .. 20 420, each military building's enemy distance and coin accumulator; the coin choice's loop (raise per order inside the loop, compare with the best order's building now); `buildings.csv` type of 18450 at 15 519 | 3.3 one raise per order (T14), 3.2 the upgrade's dropped orders (T15), Q-1099 |
| E-mil-056, E-trace-044, E-trace-019 | code reading, memory pictures, recording, experiment build | (2026-12-02): the end of the builder's last step; enemy distances and coin accumulators of all military buildings every 1 000 ticks; the 11-tick choices replayed against them | 3.2 (T16) |
| E-eco-013 | code reading | | coin switch default, distance setter resets the accumulator |
| E-eco-013 | code reading | | `k` of the coin check |
| E-eco-013 | code reading | | initial promotion counter; enemy distance |

## Open questions

- None of Q-056 left. Soldier allocation, recruiting and the military
  settings are in `MIL-soldiers.md`.
