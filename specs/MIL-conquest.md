# MIL-CON: Conquest and the catapult

Status: draft (read from the binary; no in-game measurement)
Owner question(s): plan step 4.5 (chunk 2); Q-062; follows `MIL-attack-combat.md` (MIL-ATK), `TER-territory.md` (TER), `TRN-free-walk.md` (TRN-FREE-6.4)
Game build: 11757

## Summary

An attacked military building falls when none of its soldiers is left to
defend it. The first attacker to walk in takes it: an ordinary military
building changes owner (it is removed and an identical, finished building of
the attacker appears in its place, which claims land at once); a headquarters
is destroyed instead. Other attackers fill the taken building up to its wanted
number of soldiers and the rest walk home. A destroyed warehouse sends the
settlers in its stock out to find another warehouse. The catapult throws
stones at the nearest enemy military building within 12 fields; a hit kills
one soldier and a building with no soldier left burns down.

## Rules

### MIL-CON-1 When a building can be taken

- **MIL-CON-1.1 Taking condition.** An attacker can take its target when the
  target's owner is no longer its enemy (then it just enters, 3.1), or when
  both hold:
  1. no soldier linked to the target is in any state other than "on its way
     in" (just made, leaving its warehouse, or walking to the building after
     being sent, MIL-SOL-4.7). Soldiers of the target out fighting, waiting
     outside or intercepting **do** count, so every one of them must be dead
     or gone;
  2. no opponent is available (MIL-ATK-5.1).
  Confidence: high.
  **Condition 2 measured (2026-11-23 b, E-mil-043: the war recording and an experiment build; high):**
  an interceptor waiting outside for the target (one MIL-ATK-5.1 would give the attacker) keeps
  the building from being taken even when every soldier on its list is only on his way in: the
  attacker is paired with him instead (T20). Leaving condition 2 out lets the attacker walk to the
  door.
- **MIL-CON-1.2** The check is made by a waiting attacker every tick
  (MIL-ATK-4.4), and again when it arrives at the target's door; the first
  attacker (in settler update order) for whom it holds walks to the door
  (free walk) and, on arrival, if it still holds, takes the building.
  Several attackers (Q-062): there is no central choice. Each waiting
  attacker tests the condition in its own settler update, so in one tick they
  test in settler update order, and **every** one for whom it holds starts
  walking to the door in that tick. The first to arrive with the condition
  still holding takes the building; the others arrive at a building that now
  belongs to their own player (MIL-CON-2.2 step 6) and enter it if there is
  room (MIL-CON-3). Confidence: medium-high.
  **The take-over comes one update after the arrival (2026-11-19 night, E-mil-028: code reading and
  the war recording; high).** Arriving at the door (the target's flag) with the condition holding,
  the attacker only turns to **capturing** in that update. In his next update he tests the
  condition again: if it holds he takes the building then (MIL-CON-2.1 / 2.2, or enters an own one,
  3.1); if not, he stays capturing on the door and tests again in each update (he picks no waiting
  field). So the building changes hands one tick after his arrival.

### MIL-CON-2 Taking a building

- **MIL-CON-2.1 Headquarters.** If the target is a headquarters, it is
  destroyed (MIL-CON-4 with burning remains, as for any burnt building) and
  the **attacking** player gets "Attacked Castle destroyed." at its field.
  Nothing is taken over. Confidence: high.
- **MIL-CON-2.2 Other military buildings**, in this order:
  1. soldiers out intercepting for the target (MIL-ATK-3) lose that errand
     (they walk home, MIL-ATK-3.4); **corrected 2026-11-22 pm (E-mil-038: code reading, the war
     recording and an experiment build; high):** nothing is done to them at the take-over itself.
     The conquest only collects the target's attackers and links them to the new building (6).
     With the old building removed (3) an interceptor has lost only the building he defends. A
     pair he is in holds, so his duel goes on, or his walk to his attacker and then the duel, and
     so does his attacker's. An interceptor with no attacker, in defense wait (MIL-ATK-3.4), finds
     the defended building gone in his next update and walks home. So does one whose duel ends
     later, as he survives it. Test T19;
  2. the old owner gets "Lost Military Building to enemy." at its field;
  3. the building is removed **without** remains (no ruin, no fire); its land
     is released as in TER-4.1 (recomputed from the other buildings, no
     messages); people linked to it go home (MIL-CON-4.2); its stock and
     coins are lost;
  3a. **its flag is removed** as by the player (`TRN-roads-flags.md`
     TRN-ROAD-6.2): every road at the flag goes (carriers home, held wares
     destroyed) and the wares lying on the flag are destroyed. The new
     building gets a fresh flag of its own at the same place when it is
     created (step 4), with no roads;
  4. a new building of the **same type** is created for the attacker at the
     same field, finished, with the old building's tribe look; it claims its
     range and explores at once (TER-2.2), which may send "Lost Territory."
     messages (TER-3.3); its coin switch and other settings start at their
     creation defaults (MIL-PROM-3.2, MIL-SOL-4.6). **Created finished, it levels its
     ground at once (2026-11-30; E-mil-050, the war recording's heights table and an experiment
     build; high for this case):** a building of a levelled size (medium, large or harbour)
     whose six neighbours are not all at its own field's height sets them to that height, each
     spread as a levelling step spreads a height (`ECO-warehouse-construction.md` ECO-HQ-1.2,
     4.8), as the headquarters at the start. Its own field keeps its height: no mean is taken
     first (unlike ECO-HQ-4.8a for a new site). This overwrites whatever a neighbouring site's
     levelling had made of those samples. Test T23;
  5. the attacker gets "Military Building conquered." at the new building's
     field;
  6. all other attackers of the old building are re-linked to the new one as
     their target (MIL-CON-3.2).
  Confidence: high for the order and messages; medium for "settings at
  defaults" (follows from a fresh building).
- **MIL-CON-2.3 The taking soldier** then enters the new building if there is
  room (MIL-CON-3.1); its attack errand ends either way. Confidence: high.
  **How he gets in (2026-11-15, asked by the implementation; E-mil-013, code reading):** not at once.
  Taken in, his home is the new building and he walks in the way every settler enters a building:
  a walk to the building's flag (he stands on it already, so it is over at once), then the walk from
  the flag into the building, onto its field and the door step (`ECO-worker-cycle.md` ECO-WORK-3.8,
  3.8b), with the usual walking time; he is inside when that walk ends. If an opponent has been
  paired with him by the time the walk to the flag ends, he does not go in but stays out as the
  building's defender (MIL-ATK-5). Confidence: high for the two walks and the defender case (the
  soldier's take-over job read).
  **The walk to the flag takes one update (corrected 2026-11-19 night, E-mil-028: the war
  recording; high):** in the take-over update he stands on the flag (a walk of no step, ordered
  then), and the walk from the flag into the building starts at progress 0 in his next update, as
  that empty walk reports its end; he is inside as `MIL-attack-combat.md` MIL-ATK-4.4 says for a
  walk home (one update after the step in). Test T18.

### MIL-CON-3 Filling the taken building

- **MIL-CON-3.1 Room.** An own attacker reaching an own (taken) building joins
  it when `wanted - S - R - 1 >= 0` after open soldier requests have been
  cancelled one at a time while that value is below 0 (MIL-SOL-3.2 `wanted`,
  4.2 `S`, `R`). Joining: it leaves its old home building's list and becomes a
  soldier of the new building. Without room it walks back to its old home.
  Confidence: high.
- **MIL-CON-3.2** Since the new building's enemy distance is -1 until its
  first distance update, `wanted` is its full soldier limit then (MIL-SOL-3.2),
  so in practice the first attackers up to the limit move in. Confidence:
  high (follows from MIL-SOL).

### MIL-CON-4 Removing a building and its people

- **MIL-CON-4.1 Removal.** A building removed by conquest (no remains), by a
  catapult or a headquarters capture (with remains), on lost land (TER-6.2,
  with remains), or torn down by a computer player (`AI-construction.md`
  AI-CON-9.3, with remains; measured T17, E-ai-021), or demolished by the
  human player (`remove-building`, with remains: 4.1b) loses its land if it had claimed (TER-4.1), its open requests
  are cancelled, and it leaves every world list. With remains, a ruin is left
  that burns (`rm_setBurningTime`, `ECO-time-units.md`); the headquarters
  never leaves a ruin. Confidence: high for the steps; the remains contents
  are not specified here.
- **MIL-CON-4.1a The burning ruin blocks its field.** While a ruin burns, its field
  is marked like a building's field (Blocked, `ECO-building-placement.md` ECO-PLACE-5.1): no
  building, site or flag can be placed on it and the placement classes of the fields
  around it follow as for a building there; when the ruin has burnt out the mark is
  cleared. A **site** torn down with remains leaves no ruin (it takes no number for
  one) but gives back its material by MIL-CON-4.4 (the work done so far and the unused
  material). Confidence: high for a small building (measured, E-trace-011: the ruin
  90781 of the woodcutter's hut torn down at counter 5816 burns on (136, 47) until
  6149; the computer player's site search for a spring in cell (8, 2), taken at 6094,
  passes over (136, 47) and ends one step earlier than with the field free, the site
  (134, 45) placed at 6124 as recorded (an experiment build without the mark places
  it at 6125); the hunter's site 90716 torn down at 6226 in its main stage gives one
  plank (90818) and no ruin number); medium for the footprint of a larger building
  (code E-ai-022: the ruin marks the field and the footprint; not
  recorded).
  **What is left after the fire (2026-11-09 c, Q-150; `remains.lua`):** the three remains
  kinds (small, medium, large: `RuinSmall01`, `RuinMedium01`, `RuinLarge01`) all burn **333
  ticks** (the script's earlier 600 is commented out), and the "doodad after finished" line
  (`rm_setDoodadAfterFinished`, a debris doodad) is commented out for all three, so a ruin that
  has burnt out leaves **nothing**: the ruin disappears and its field is free again. Which
  removals leave a ruin is 4.1's list (the human player's demolish included, 4.1b). Confidence:
  high for the time and the empty end (script).
- **MIL-CON-4.1b The human player's demolish leaves remains (2026-11-15 day, Q-150; E-mil-014,
  code reading).** Every demolish the player gives sends the one `remove-building` command: the
  building window's and the site window's destroy button (UI-GAME-4.1, 4.2) and the destroy
  action with a building selected. That command removes the building **with remains**, exactly as
  the computer player's tear-down (AI-CON-9.3):
  - **a finished building** gives back MIL-CON-4.4's material on its flag (the frame and main
    material, each good halved and rounded up, at most what the flag has room for) and leaves a
    burning ruin for 333 ticks that blocks its field (4.1a);
  - **a site** gives back the done share halved plus its unused delivered material in full, and
    leaves no ruin (4.1a);
  - **a warehouse or harbour** sends its settlers out, except helpers, and its wares and helpers
    are lost (4.3);
  - the people linked to it go home (4.2).

  The headquarters never leaves remains (4.4), and its window has no destroy button.
  **The building's flag stays.** The command removes only the building. Its flag and the flag's
  roads remain, so the given-back wares lie on the flag and are carried off by the normal
  transport rules (remove-flag and remove-road are separate commands, UI-GAME-3.1, 3.3). The world
  drops the remains only while a game is being shut down, never in play. Confidence: high (code:
  the command's handler, the removal's remains switch, the senders). Test T17a.
- **MIL-CON-4.2 People.** Settlers linked to the removed building (worker,
  soldiers inside or on their way, settlers sent to it) lose the link; each
  then goes home by TRN-FREE-6.4 (nearest accepting warehouse by road, else
  any warehouse of the same landmass (TRN-FREE-6.4 step 3: equal stored
  continent indices) by free walk to its network, up to 51
  tries). Confidence: medium (seen for soldiers; assumed for every settler
  kind).
- **MIL-CON-4.3 Warehouse stock.** When a finished warehouse-type building
  (headquarters, warehouse, harbour) is removed **with** remains, every
  settler counted in its stock, except helpers, is made into a walking settler
  of its profession at the door, one per count, and goes home (4.2); helpers
  and all wares in the stock are lost. Confidence: high for the rule; medium
  for the walk-out details (door cooldown not traced).
  **How each one walks out (added 2026-11-27, E-mil-048: the war recording and
  an experiment build; high for the measured case, a leveller).** Such a settler
  is made with no job, standing on the door, and walks out like a settler taken
  out of a warehouse (`ECO-distribution.md` ECO-DIST-1.7a): the door step, then
  the step to the building's flag, ordered in the removal tick and already
  advanced in it (T22: progress 0.045 in that tick's row).
  In the update in which that walk ends on the flag (A) he is sent home there
  (`TRN-free-walk.md` TRN-FREE-6.4a, T = A, as the donkey of T40 there): he
  stands in A, A + 1 and A + 2 and walks home at progress 0 in A + 3. He does
  not walk straight from the door to another warehouse.
  **Numbers (`SIM-game-start.md` SIM-START-4.2):** the removed building's
  remains take their number **after** the stock's settlers have taken theirs
  (one per settler), not before them. Test T22.
- **MIL-CON-4.4 Remains: material put on the flag (Q-062).** A building
  removed **with** remains (any type except the headquarters) gives back
  part of its building material as wares put on **its flag**:
  1. frame material: `round(f x F)` of the building type's (first) frame
     material, `F` its frame count and `f` the share of frame work done
     (1 minus the frame part still to do, ECO-HQ-4.7);
  2. main material: `M = round(m x T)`, `T` the sum of all main material
     counts and `m` the share of main work done; `M` is handed out over the
     main material list in list order, each good up to its own count;
  3. each good's amount from 1 and 2 is then **halved, rounded up**
     (`(n + 1) div 2`);
  4. a building still under construction adds, in full, the materials
     delivered to its site and not yet used;
  5. the wares are put on the flag one good after another in ascending good
     id order, one ware of each good with something left per round, rounds
     repeated until all are handed out. A ware is only put down while the
     flag holds fewer than the flag package limit (6, TRN-ROAD-5.2); a ware
     that does not fit is **lost**.
  `round(x)` is `trunc(x + 0.5)`. These wares are made first (each takes its
  object number, `SIM-game-start.md` SIM-START-4.2), before the building
  leaves the lists; the ruin is made after the removal and takes the next
  number (measured T17). The wares lie at the flag like any other
  and are carried off by the normal transport rules. The burning ruin itself
  (`rm_setBurningTime`) holds nothing. Where the flag is removed in the same
  step (TRN-ROAD-6.2), these wares are destroyed with it. Confidence: high
  for the amounts; medium for the good order (key order of a sorted map).

### MIL-CON-5 The catapult

- **MIL-CON-5.1 Building.** Type `catapult` (`buildings.lua`): medium size,
  worker a helper, working radius 12, stock limit 4 (stones). The helper
  operates it; it never moves. Confidence: high.
- **MIL-CON-5.2 Cycle.** The operator idles until the catapult holds at least
  one stone and production is switched on. Then a search step runs: a counter
  rises by 1 in every update of this step; on the update where it exceeds
  300 (the 301st) it is set to 0 and a target is searched (5.3). No target:
  the step goes on (next search 301 updates later). Target found: the shot
  (5.4) runs, then the operator idles again (and the next search comes 301
  updates after the search step restarts). Confidence: high.
- **MIL-CON-5.2a The rhythm in detail (Q-149, answered 2026-11-24 b; E-mil-046, code reading,
  high).**
  1. The idle check (stone in stock and production on) runs in every operator update while idle.
     In the update where it passes, the search step starts with its counter at 0 and nothing else
     happens in that update. From the next update on, each update adds 1 first and then tests: at
     the 301st update after the start (counter 301 > 300) the counter goes back to 0 and the target
     search of 5.3 runs in that same update. So with the check passing in update u, searches come
     in u + 301, u + 602, ... until one finds a target. The shot starts in the update of the
     successful search.
  2. **During the search step nothing else is tested**: not the stone, not the production switch,
     not the worker. Switching production off during the step does not stop it: the search goes
     on and a target found is shot at. The switch is looked at again only in the idle check after
     the shot.
  3. **Stones.** Only the shot takes a stone, when its flight starts (after the aiming turn), so
     the stock cannot run empty during the search step. Taking a stone from an empty stock would
     take nothing and the shot would fly anyway (not reachable in play). After the shot the
     operator is idle and the next idle check decides.
  4. The update in which the shot reports its end sets the operator idle and does nothing else;
     the idle check runs from the next update on.
- **MIL-CON-5.3 Target.** Among all military buildings of players that are
  enemies of the catapult's owner (world list order): not a headquarters;
  occupied (territory applied); not having interceptors out for it while
  fewer than 2 of its soldiers are present; with `dist(catapult, building) <=
  12`. The nearest wins; on equal distance the first in the list. The aim
  field is that building's field. Confidence: high.
- **MIL-CON-5.4 The shot.**
  1. Aim: the landing field is the aim field. One number is drawn:
     `draw mod 19` (`19 = 12/2 + 1 + 12`); if it is below `6 + d` (`d` =
     distance to the aim field) the shot misses: a second draw `mod 6` gives a
     direction and the landing field moves one step that way (MAP-GRID).
  2. Turn: the catapult has a facing direction (starts at 1). The new
     direction `n` is the six-way direction from the catapult to the landing
     field (MAP-GRID-2.2). The number of turn steps is `(n - current) mod 6`,
     except that when `n > 3` it is `6 - n` (as the original computes it). The
     turn takes `(steps + 1) x 11` ticks (`cfg_setCatapultRotationTimeFactor`);
     afterwards the facing is `n`.
  3. Throw: one stone is taken from the stock (and a new one ordered); the
     flight takes `dist(catapult, landing field) x 11` ticks
     (`cfg_setCatapultFlightTimeFactor`).
  4. Impact: if the landing field equals the aim field and a building stands
     there, that building is hit (5.5). A miss does nothing.
  5. Turn back: as step 2 toward direction 1.
  Confidence: high for the formulas; medium for the exact tick counting of
  the step durations (an animation of length L ends after L updates).
- **MIL-CON-5.5 Hit.** If the building has present soldiers, the one with the
  lowest rank (first in list order on equal rank) dies: its owner gets
  "Soldier killed by Catapult" (at the catapult's field), and the catapult
  owner's kill statistic rises by 1. Then, if no present soldier is left, the
  building is removed with remains (MIL-CON-4). So a hit on a building with
  0 or 1 present soldier destroys it. Confidence: high.
- **MIL-CON-5.6 Hit chance.** `P(hit) = (13 - d) / 19` for `d` 0..12: 12/19
  at `d = 1`, 1/19 at `d = 12`. Confidence: high (follows from 5.4).

### MIL-CON-6 Messages (summary)

| Text | To | Where | When |
|---|---|---|---|
| "You are under attack!" | target's owner | target | a soldier of a duel arrives (MIL-ATK-6.1) |
| "Lost Military Building to enemy." | old owner | building | MIL-CON-2.2 step 2 |
| "Military Building conquered." | conqueror | new building | MIL-CON-2.2 step 5 |
| "Attacked Castle destroyed." | attacker | headquarters | MIL-CON-2.1 |
| "Soldier killed by Catapult" | soldier's owner | catapult | MIL-CON-5.5 |
| "Lost Territory." | previous field owner | field | land claim (TER-3.3) |

Confidence: high for texts and recipients.

## Constants

| Name | Value | Unit | Confidence | Evidence ref |
|---|---|---|---|---|
| catapult radius | 12 | fields | high | `buildings.lua`, E-mil-004 |
| catapult search period | 301 | updates | high | E-mil-004 |
| miss test | draw mod 19 < 6 + d | | high | E-mil-004 |
| rotation time | (steps + 1) x 11 | ticks | high | `config.lua`, E-mil-004 |
| flight time | distance x 11 | ticks | high | `config.lua`, E-mil-004 |
| catapult stock limit | 4 | stones | high | `buildings.lua` |

## Test cases

| ID | Setup | Action | Expected |
|---|---|---|---|
| T1 | enemy barracks with 2 soldiers: 1 inside, 1 out as an interceptor sent by the barracks itself; attackers waiting | | not takeable while either lives: the inside one is an available opponent, the interceptor still counts (MIL-CON-1.1) |
| T2 | last defender dies; a 3rd soldier of the barracks is still walking in from a warehouse | next waiting-attacker check | takeable (the walking soldier does not count) |
| T3 | attacker takes enemy tower T (limit 6) at field F | conquest | old owner "Lost Military Building to enemy."; T removed without ruin; new tower at F for the attacker, claims range at once; "Military Building conquered." |
| T4 | as T3 with 8 attackers waiting | filling | the taker and the next 5 that check enter (wanted 6), the other 2 walk home |
| T5 | attacker takes an enemy headquarters | capture | HQ removed with remains; attacker gets "Attacked Castle destroyed."; the HQ's stock: 4 woodcutters, 2 privates, 30 helpers, 50 planks -> 6 settlers walk out, helpers and planks lost |
| T6 | catapult, enemy guard houses at distance 9 and 11 (both occupied), one stone | search | targets the one at 9; miss test draw mod 19 < 15; hit chance 4/19 |
| T7 | catapult facing 1, landing direction 5 | turn | steps = 6 - 5 = 1, time 22 ticks; facing 5; turn back: (1 - 5) mod 6 = 2 steps, 33 ticks |
| T8 | catapult facing 1, landing direction 3 | turn | steps (3 - 1) mod 6 = 2, 33 ticks |
| T9 | hit on a building with present soldiers ranks 2, 0, 0 | impact | the first rank-0 soldier dies; 2 present remain; building stays |
| T10 | hit on a building with 1 present soldier | impact | soldier dies, building removed with remains, land released |
| T11 | landing field at distance 10 from the catapult | flight | 110 ticks |
| T12 | finished guard house (`buildings.lua`: frame 2 planks, main 3 stones) destroyed by a catapult, empty flag | remains | frame round(1 x 2) = 2 planks, main M = 3 stones; halved up: 1 plank, 2 stones; put on the flag as plank/stone by ascending good id, one of each per round |
| T13 | guard house site, frame done (f = 1), main one third done (m = 1/3, T = 3), 1 stone delivered and unused | removed with remains | planks 2 -> 1; stones round(1.0) = 1 -> 1; plus 1 unused stone: 1 plank, 2 stones |
| T14 | remains of 5 wares, flag already holds 4 | put on flag | 2 are put down (flag at 6), 3 lost |
| T15 | 3 attackers waiting when the last defender dies | that tick | all 3 walk to the door; the first to arrive takes it; the other 2 enter the new building if it has room |
| T16 | enemy tower with roads to 2 flags, 3 wares on its flag | conquered | old flag and both roads removed, the 3 wares destroyed; the new tower has a flag with no roads |
| T17 | 4.1, 4.4, `AI-construction.md` AI-CON-9.3: E-trace-010, the computer player tears down its finished hunter's hut 90244 on (139, 47) (flag (140, 46)) at counter 4791 | wares and numbers | one plank 90644 lies at (140, 46) (the hut's frame and main planks, halved, rounded up), then the remains 90645 on (139, 47) (measured, `objects.csv`); the hut's hunter, resting inside, goes home (`TRN-free-walk.md` T28) |
| T17a | 4.1b (Q-150): the human player demolishes their finished woodcutter's hut (frame cost 1 plank, main cost 1 plank) through the building window; separately, a woodcutter's site whose frame is done (frame share 1, main share 0) with its main plank delivered and not yet used is destroyed through the site window | wares, ruin, flag | the hut: 1 plank on its flag (frame 1 plus main 1 = 2, halved rounded up), then a ruin on the hut's field burning 333 ticks; the site: 1 plank for the frame (1 halved rounded up) plus the unused plank in full = 2 planks on its flag, no ruin; in both cases the flag and its roads stay, and carriers take the planks off |
| T18 | 1.2, 2.3 (the take-over's ticks): E-trace-019 (R6, the war), player 3's guard house 15251 on (31, 21), flag (32, 20); attacker 16592 of player 2 walking to that door, the condition holding | his rows and the building's (counters) | on the flag (32, 20) and capturing (state 15) in counter 13447, the building still player 3's 15251; in 13448 the building is player 2's new 18699 and he stands on the flag (state 16, the walk in); the step (32, 20) -> (31, 21) at progress 0 in 13449, 0.045 in 13450. The next two attackers of the same target arrive at a building of their own and turn to capturing likewise (16600 in 13457, 17868 in 13470). Taking it in the arrival update and walking in at once is one and two ticks early; with the rule: not yet measured (no experiment build on 2026-11-19 night) |
| T19 | 2.2 step 1 (fights at a taken target): E-trace-019 (R6, the war), player 2's guard house (31, 21) taken by 19481 (player 3) in trace tick 17 608, while the interceptor 16608 of (47, 19), who defends it, fights 18814 on (33, 20) (both at 1 health) | 16608 and 18814 | the duel goes on: 16608 falls (dying from about 17 616, recorded), 18814 survives and then steps back to his field's point (recorded at (132 000, 80 639) in 17 620). Unpairing the pair at the take-over sends 16608 home on a free walk with its draws in 17 611 (the war's generator apart from 17 611, settlers from 17 620); with the rule (experiment build) from 17 718 and 17 690 |
| T20 | 1.1 condition 2 (E-mil-043): E-trace-019 (R6, the war): player 2's attacker 18186 waits on (61, 46) against player 1's guard house (58, 45); his opponent, the target's soldier 19836, starts dying at counter 19318; the target's list then holds only soldiers on their way in (one stepping in from its flag (59, 44), one walking); player 1's interceptors 16750 (waiting on (60, 45)) and 17280 (on (58, 50)) wait outside for (58, 45), unpaired | 18186's check at 19318 | not takeable (an interceptor is available): he is paired with 16750 (sent first), stays on (61, 46) and steps off at 19319; 16750 walks to him from 19319 (recorded). Taking condition 1 alone: 18186 walks to the door at 19318 and the war's settlers first differ at trace tick 19320, generator 19319; with the rule settlers 19510, generator 19500, buildings 20210 -> 20920 (experiment build on top of the forty-four rules and rules 45 .. 49; every Storm Coast pair unchanged) |
| T21 | 5.2a: a catapult with 2 stones, production on, its operator idle, an enemy occupied guard house at distance 8 placed at update u + 400 | operator updates | the idle check passes in u; searches at u + 301 (none found, step goes on) and u + 602 (found): the shot starts in u + 602. Switch production off at u + 500: the same (the search goes on and shoots at u + 602); after the shot one stone is left and the idle check fails while production is off |
| T22 | 4.3 (how the stock's settlers walk out; their numbers): E-trace-019 (R6, the war), counter 25 258: eight of player 2's buildings go with lost land, the harbour 17198 on (62, 31) (flag (63, 30)) among them, with a leveller in its stock | the leveller's rows; the numbers | the leveller (number 22254: the stock's settlers are numbered before the harbour's remains) is on the door (62, 31) at 25 259, walking to (63, 30) (progress 0.045); on the flag in 25 281 (A) in the going-home state, standing 25 281, 25 282, 25 283; his walk home (63, 30) -> (62, 30) at progress 0 in 25 284 (A + 3). Walking on from the flag without the stand, or numbering the remains first, makes the war's settlers differ from 25 290 (experiment build: 25 290 -> 25 310 with both) |
| T23 | 2.2 step 4, the levelling of the new building (E-mil-050): E-trace-019 (R6, the war), player 3 takes player 2's military building on (47, 19) (field height 137) in counter 28 994 (the new building's first row 28 995); the site on (46, 20) beside it had levelled the samples around to 762 and others (its last rows 28 842) | the samples within 3 fields (the heights table's rows of 28 842 and 28 995) | 160 of the 525 samples changed, e.g. (186, 80) 762 -> 137, (185, 80) 692 -> 255, (184, 78) 727 -> 266, (185, 79) 733 -> 170; still so in the full picture of 40 000. Forester 16334 walking back from his spot (46, 20) in counter 29 400 takes the sample step (185, 80) -> (184, 81) at 0.072 a tick (a rise of class 1). Without the levelling (the samples left at 692 / 762) that step is level (0.09) and the war's settlers differ from trace tick 29 410, the generator from 29 446; with it (experiment build) 29 770 and 29 765, every other pair unchanged. Taking the mean first (ECO-HQ-4.8a) gives 336 instead of 137 |

## Evidence

Each evidence id with the kind of evidence it is. Where in the original program each was found is kept in the investigation's private records under the same id.

| Ref | Kind | Where | Note |
|---|---|---|---|
| E-mil-004 | code reading | `S2DNG.exe` | taking condition |
| E-mil-004 | code reading | | capture, HQ destruction, conquest, filling |
| E-mil-004 | code reading | | removal, people going home, warehouse stock walking out |
| E-mil-004 | code reading | | new building claims at creation |
| E-mil-004 | code reading | | catapult operator, search step, shot sequence |
| E-mil-004 | code reading | | catapult target |
| E-mil-004 | code reading | | aim and miss, turn, flight, stone use, impact, kill |
| E-mil-005 | code reading | | material put on the flag |
| E-mil-005 | code reading | | conquest removes the old flag |
| E-mil-005 | code reading | | each attacker tests the taking condition itself |
| E-mil-013 | code reading | (session 2026-11-15 night) | 2.3: the taking soldier's job after the takeover: walk to the flag, walk in (ECO-WORK-3.8), or stay out as the defender when paired |
| E-mil-014 | code reading | (session 2026-11-15 day) | 4.1b: the remove-building command's handler removes with remains; the senders (building and site windows, the destroy action); the remains switch cleared only at shutdown; the flag not removed |
| E-mil-028, E-trace-019 | code reading, recording | (session 2026-11-19 night): the attacker's arrival at the door (capture state only) and the capture state's own update (the test again, the take-over, the walk in); R6's first capture at counter 13447 | 1.2, 2.3 the take-over's ticks (T18) |
| E-mil-043, E-trace-019 | recording, experiment build | (session 2026-11-23 b): R6's attacker 18186 and interceptor 16750 at counters 19316 .. 19342 | 1.1 condition 2 (T20) |
| E-mil-046 | code reading | | 5.2a: idle check, search step counter (start 0, +1 then > 300), no tests during the step, stone taken at the flight's start (Q-149) |
| E-mil-038, E-trace-019 | code reading, recording, experiment build | (session 2026-11-22 pm): the conquest's steps re-read (the attackers collected and re-linked; no interceptor unlinked); R6's duel of 16608 and 18814 across the take-over of (31, 21), trace ticks 17 590 .. 17 650 | 2.2 step 1 corrected (T19) |
| E-mil-048, E-trace-019 | recording, experiment build | (session 2026-11-26 b, written 2026-11-27): the war's settlers and buildings tables at counters 25 250 .. 25 310 and its object counter | 4.3 the stock's walk out and numbers (T22) |
| E-mil-050, E-trace-019 | recording, experiment build | (session 2026-11-30 points): E-trace-019 heights table (sites 22899, 23069: counters 28 118 .. 28 995), full heights of 40 000, buildings table, forester 16334's rows 29 300 .. 29 500 | 2.2 step 4 the new building's levelling (T23) |
| data | script | `buildings.lua` (catapult), `config.lua` | radius, stock, time factors |

## Open questions

- Victory messages ("You have destroyed all enemies!", "You have conquered
  the map!") belong to mission scripts and are not covered.
- The building-window command of Q-062 is not military: it is the harbour's
  `prepare-expedition` (`SHIP-ships-expeditions.md`).
