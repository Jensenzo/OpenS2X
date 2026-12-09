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
     **The taker walking in counts (added 2026-12-05 points3, E-mil-062: code reading, the
     four-player recording and an experiment build; high).** The soldier who has just taken the
     building, or joined it (2.3, 3.1), walks in from its flag in the state of a soldier returning
     to his building, not in one of the "on its way in" states: while he walks in, the building has
     a linked soldier who counts, and another enemy attacker reaching the flag cannot take it; he
     goes to a waiting field (MIL-ATK-4.3) as at any building he cannot take. (An implementation
     that gives the walking-in taker the job of a soldier sent from a warehouse lets the next
     attacker take the building from him.) Test T35;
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
     creation defaults (MIL-PROM-3.2, MIL-SOL-4.6).
     **An upgrade under way is forgotten** (2026-12-03, E-mil-059: code reading, a memory picture,
     experiment build; high): the new building has the old one's present type with **that type's
     size**; the larger size the old building blocked since its upgrade began is gone, so the extra
     fields are walkable again. Test T31.
     **Created finished, it levels its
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
     their target (MIL-CON-3.2), in the order of the old building's attacker list. **The re-link
     is a new attack link (added 2026-12-05 points3, E-mil-063: code reading, the four-player and
     the catapult recordings and an experiment build; high):** for each re-linked attacker whose
     player is not the new owner, a new fight record is made, with its round counter drawn anew
     (`draw mod 2`, `MIL-attack-combat.md` MIL-ATK-6.2): one draw per such attacker, at the
     take-over. Attackers of the new owner's own player are re-linked without a draw. Test T36.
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
- **MIL-CON-3.1a A refused joiner leaves one update later (Q-1125, answered 2026-12-06 points4;
  E-mil-065: code reading, the four-player recording and an experiment build; high).** The
  admission of 3.1 runs in the attacker's capture update (the update after his walk to the
  building's flag ends, as 1.2 for a taker). Without room nothing is done for him there except
  that his attack errand ends (his link to the building is cleared) and his "back to my building"
  step starts, which walks him to his home building's flag only if he still has a home building.
  So:
  1. With a home building he starts walking back to it in that same update (as before).
  2. With **no** home building (it is gone or was taken from him), nothing moves in that update.
     In his **next** update he has no link left (no home, no attack target, no opponent, no
     building to defend) and is sent home as every such soldier is: that update is the T of
     `TRN-free-walk.md` TRN-FREE-6.4a (he shows the going-home state from it), its warehouse
     search comes in T + 3.
  Test T37.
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
  that burns (`rm_setBurningTime`, `ECO-time-units.md`), **a captured headquarters
  too** (corrected 2026-12-02, E-mil-053: recorded, on the castle's field from the
  tick it falls for the 333 ticks; "the headquarters never leaves a ruin" contradicted 2.1).
  Confidence: high for the steps; the remains contents are not specified here.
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
  ticks** (the script's earlier 600 is commented out); **the count goes down in the
  buildings' part of the tick** (`ECO-requests-dispatch.md` ECO-REQ-0.2: after the buildings, before
  the request queue and the settlers; 2026-12-03, E-mil-061: code reading, recording, experiment build;
  high), so in its last tick the settlers already walk over the freed fields; a ruin made in the
  buildings' part of tick T (land lost) counts in T and is gone in T + 332, one made later in T
  (a soldier's capture, a computer player's tear-down at the tick's end) in T + 333; one made by a player's
  command, before that part, in T + 332 too (by the order; not measured). Tests T33, T34. The "doodad after finished" line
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
  **The whole order (added 2026-12-02, E-mil-053: the war recording, code reading for the stock's walk and an
  experiment build; high):** the stock's settlers, **in ascending profession id read as a signed 32-bit
  number** and one after the other within a profession; then the renumberings of the roads that go
  with the land (SIM-START-4.3); then the remains. Tests T24, T25.
  **Which part of the tick (the same evidence):** a castle is taken in the soldiers' part
  (ECO-REQ-0.2), after the workers', builders', carriers' and levellers' parts: the settlers of those
  lists stand ordered at progress 0 in that tick, and only the specialists (geologist, scout), whose
  part comes after, advance in it (0.045).
  **A castle's donkeys (the same evidence; high for the eight of one castle, not traced in the code):** they are made standing on the door field with no walk, start the door
  step at progress 0 in their next update, when the castle and its flag are gone, and are sent home
  where that step ends, on the castle's field (A; they stand A, A + 1, A + 2 and go on at progress 0 in
  A + 3), while the others walk on to the field of the flag. Test T25.
  **A storehouse's donkey (2026-12-02, E-mil-055: the four-player recording and an experiment build; medium-high, one
  donkey, not traced in the code):** he too starts the door step one tick after the other stock's
  settlers, at progress 0. His flag still stands, so he walks to the flag's field and is sent home there, one tick
  behind the others all the way. Test T26.
  **The same with the flag gone (2026-12-03, E-mil-058: recording and experiment build; high):** the
  first step, from a door the door step (T25), without one the step to the field of the flag, is ordered
  one tick after the other settlers whether or not the flag still stands; where it ends he is sent home
  (A; at progress 0 in A + 3). Test T30.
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
     that does not fit is **lost**. The flag's count is the one of
     TRN-CARRY-4.1: the wares lying there **and the places kept for wares on
     their way to it** (corrected 2026-12-02, E-mil-057, T29).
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
- **MIL-CON-5.2b Where in the tick (2026-12-06, Q-1124 answered; E-mil-068: code reading, heap pictures, a
  recording and an experiment build; high).** The catapult's whole cycle (idle check, search step, target
  search, aim, turn, flight, impact, turn back) runs in its **operator's own update**, in the settlers' update
  order, not in the building's update. So the aim's draws (5.4 (1)) come after the draws of every settler
  updated before the operator in that tick and before those of every settler after him. While the catapult has
  no operator inside, nothing of it runs. Example: in the catapult game at counter 40 352 a worker updated
  before the operator draws 7 numbers for his walk; the catapult's two draws are the 8th and 9th of that tick,
  its shot misses to the field (59, 26) of the aim (58, 27) (distance 11, flight 121 ticks, recorded), not to
  (59, 28) (distance 10, 110 ticks) as with the catapult drawing first; the operator is idle 11 ticks later and
  every later search comes 11 ticks later (T38).
- **MIL-CON-5.3 Target.** Among all military buildings of players that are
  enemies of the catapult's owner (world list order): not a headquarters;
  occupied (territory applied); not **under attack** (some soldier, whoever's, has it
  as his attack target) while fewer than 2 of its soldiers are present (corrected
  2026-12-03, E-mil-060: code reading, recording, experiment build; high; it was read as
  its interceptors being out; T32); with `dist(catapult, building) <=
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
  3. Throw: one stone is taken from the stock and **exactly one** new one is
     ordered, whatever the production switch and the stock limit say (added
     2026-12-02, E-mil-055: code reading, the four-player recording and an
     experiment build; high; T27); the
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
  **How he dies (2026-12-02, E-mil-055: code reading, two recordings and an experiment build; high):** he is
  not taken away at once. In the hit's tick he leaves the building's soldiers and starts the step from the
  building's field to its flag at progress 0, dying: the 28 ticks of `TRN-carriers-transport.md` TRN-CARRY-7.1 run
  while he walks. His skeleton lies on the point of the field he is then on (the building's, in the 14th
  tick of a level step) and takes its object number then. Test T28.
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
| T24 | 4.3 (the order of the settlers): the war (E-trace-019), the storehouse (42, 15) lost at about counter 32 825 | the numbers and professions | 24 030 DD2DAEBE, 24 031 2195BC53, 24 032 2740000E, 24 033 and 24 034 2C50533E, 24 035 35A82813, 24 036 6EBA970E. Experiment build: war 32 860 / 33 620 / 33 118 -> 33 090 / 33 620 / 33 118 |
| T25 | 2.1, 4.1, 4.3 (a castle falls): the war, player 2's castle on (52, 24), door field (51, 25), flag (52, 23), taken in counter 38 339 with 81 settlers in stock and three roads on the land that goes | the numbers; the rows of 38 339 and after | 25 225 (862797A3) .. 25 305 (6EBA970E) the settlers in signed id order, 25 306 .. 25 317 the three roads' twelve renumberings, 25 318 the remains on (52, 24), gone at 38 672. Rows of 38 339: all on (51, 25); the workers, builders and levellers on the step to (52, 24) at progress 0, the specialists at 0.045, the eight donkeys (25 237 .. 25 244) standing. The donkeys on that step at progress 0 in 38 340, on (52, 24) from 38 363, a wander step at progress 0 in 38 366; the others go on to (52, 23) at 0 in 38 362, stand there from 38 385 and go on at 0 in 38 388. Experiment build, with MIL-ATK T52: war 38 340 / 38 410 / 38 340 -> 39 160 / equal / equal over 40 000 ticks |
| T26 | 4.3 (a storehouse's donkey; E-mil-055): E-trace-044 (four players), the storehouse (44, 18) with the flag (44, 17) falls before the settlers' part of counter 28 439; stock: donkey 22627, two builders and two levellers (22628 .. 22631) | their rows | in 28 439 the donkey's step to the flag is at progress 0, the four others' at 0.045; the flag still stands; on the road walk home in 28 469 the donkey is at 0.18, the others at 0.225 (recorded) |
| T27 | 5.4 (3) (one stone ordered; E-mil-055): E-trace-044, catapult 16085 on (49, 20), production off since 21 589, throws at (40, 19) in 28 560; the stone lands in 28 692 | its stone orders | one, served by the castle (51, 25) at about 28 635 (helper 22747, ware 22748). Filing none while the production is off makes no ware. Experiment build (with T26): settlers / buildings / generator 28 640 / 28 760 / 28 638 -> 28 700 / 30 300 / 28 858 |
| T28 | 5.5 (the victim; E-mil-055): the same shot: soldier 21083 in (40, 19), flag (41, 18) | his rows | dying on the step (40, 19) -> (41, 18): 0.36 at 28 699, 0.81 at 28 709, standing on (41, 18) at 28 719, then gone; skeleton 22760 on (162, 76). E-trace-038 (the catapult game) has three of the kind (soldiers 29458, 33062, 29635). Experiment build: 28 700 / 30 300 / 28 858 -> 28 860 / 30 300 / 28 858 |
| T29 | 4.4 step 5 (E-mil-057): E-trace-041 (Paradise Island), player 2's woodcutter's hut 472089 on (183, 165), torn down at counter 14 175, its flag (184, 164) holding 4 lying wares and 2 places kept for wares two carriers are bringing (473372, 473711) | wares and numbers | no plank is made: the first object made by the removal's end is the ruin 474040, directly after the renumbering's 474 037 .. 474 039. Counting only the 4 lying wares makes a plank and every later number one higher |
| T30 | 4.3 (a storehouse's donkey, flag gone; E-mil-058): E-trace-038 (catapult game), player 3's storehouse 27765 on (35, 31) and its flag (36, 30) fall in counter 31 357 | the stock's worker 33382 and donkey 33383 | 33382 is at 0.045 of his step in 31 357; the donkey starts (35, 31) -> (36, 30) at progress 0 in 31 357, one tick later (0.09 in 31 359), stands on (36, 30) from 31 380 and goes on at progress 0 in 31 383 |
| T31 | 2.2 step 4 (a conquered upgrade; E-mil-059): E-trace-044 (four players), player 2's tower 19567 on (40, 19), being made a fortress since about 24 000, taken in counter 28 439 as 22606 by player 3 | its size; walks beside it | 22606 blocks as a medium building (memory picture of 31 000); soldiers 21944 and 22440 walk over (40, 20), (41, 20) from 31 589. Keeping the fortress's size sends them round: settlers differ from 31 470 instead of 32 690 |
| T32 | 5.3 (E-mil-060): E-trace-038 (catapult game), counter 36 758: player 4's catapult 18235 (55, 17), 4 stones, its 301 updates over; player 3's building 35960 (58, 27) is attacked by player 4's soldiers 25176 and 33144, one soldier (34092) is present, another stands ready to step out | the search | no target: no shot and neither of its two draws in that counter; searched again 302 updates later. Shooting there differs from 36 759 instead of 37 748 |
| T33 | 4.1a (the last tick; E-mil-061): E-trace-044 (four players), the castle's ruin 24094 on (52, 24) ends in counter 35 307; homeless settlers 24066 on (50, 24) and 24078 on (50, 23) draw a wander step in that counter | their steps | to (50, 23) and (51, 24): (51, 24), in the ruin's footprint, counts as walkable. Freed after the settlers: to (49, 23) and (51, 23), the game differs from 35 310 |
| T35 | 1.1 (the taker walking in; E-mil-062): E-trace-044 (the four-player game, players 1 and 2 of profile 2, player 3 of profile 3), player 1's soldier 23670 takes the building on flag (58, 28) from player 2 in counter 41 876 and walks in from 41 877; player 3's attacker 23645 reaches that flag in 41 881 | 23645's state from 41 881 | he goes to a waiting field (moving-to-wait state), he does not take the building |
| T36 | 2.2 step 6 (the re-link's draws; E-mil-063): E-trace-044, the same take-over in counter 41 876: player 3's attackers 24859 and 23645 of the old building are re-linked, player 1's own attacker 24331 too | the generator in counter 41 876 | two draws more than without the re-link (one per attacker of player 3, none for 24331); likewise E-trace-038 (catapult game), the take-over in counter 37 747 with one attacker of another player re-linked: one draw |
| T37 | 3.1a (the refused joiner without a home; E-mil-065): E-trace-044 (the four-player game), player 3's attacker 22996, no home building, arriving at the flag (58, 28) of the building on (57, 27) his side has just taken, which has no room for him | counters 42 097 .. 42 102 | his walk ends in 42 097; the capture update 42 098 refuses him and moves nothing; 42 099 shows him going home (state of the going-home sequence); his warehouse search draws in 42 102. Sending him home in the refusal update puts the search in 42 101 |
| T34 | 4.1a (a ruin of lost land; E-mil-061): E-trace-044, the ruins 24255 .. 24282 made by lost land in counter 35 308, 24275 on (49, 15) among them | homeless settler 19202 on (49, 14), wander step of counter 35 641 | to (49, 15), free since 35 640; with 333 ticks for it he goes to (50, 14) |
| T38 | 5.2b (2026-12-06, E-mil-068): the catapult game (MP_6P_the_others, computer players 3 on players 1 to 5, E-trace-038 and E-trace-060), player 4's catapult (66, 34) aiming at player 5's guard house (58, 27) at counter 40 352, its operator (settler 28975) updated after the worker 26201 whose walk draws 7 numbers in that tick | its shot and the next | the catapult's draws are the tick's 8th and 9th: 10 mod 19 (a miss) and direction 1, landing (59, 26), flight 121 ticks (operator rows: turn 22, flight 121, turn back 66, idle from about 40 562); the next search ends at about 40 863 and finds (58, 27) again (landing (58, 26)); the heap picture at 40 850 .. 40 856 shows its search counter at 294. With the catapult in the building's update (drawing first) the landing is (59, 28), the flight 110 and the next search 11 ticks early: the game's generator first differs at 40 853, settlers at 40 860; with the rule 42 884 and 42 010 |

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
| E-mil-053, E-trace-019 | recording, code reading, experiment build | (2026-12-02): the objects, settlers and buildings tables at 32 825 and 38 338 .. 38 400 | 2.1, 4.1, 4.3 (T24, T25) |
| E-mil-055, E-trace-044, E-trace-038 | code reading, recordings, experiment build | (2026-12-02): the settlers, objects and wares tables at 28 439 .. 28 469 and 28 560 .. 28 720; the throw's stone order and the hit's victim in the code | 4.3 (T26), 5.4 (T27), 5.5 (T28) |
| E-mil-057, E-trace-041 | code reading, recording, experiment build | (session 2026-12-04 points): the flag's ware list used by the removal; the objects and wares tables at 14 175 | 4.4 step 5 (T29) |
| E-mil-058, E-trace-038 | recording, experiment build | (session 2026-12-04 points): the settlers table, 33382 and 33383 at 31 357 .. 31 390 | 4.3 (T30) |
| E-mil-059, E-trace-044 | code reading, memory picture, experiment build | (session 2026-12-04 points): the taken building's making and its blocked fields; picture of 31 000; soldiers 21944 and 22440 | 2.2 step 4 (T31) |
| E-mil-060, E-trace-038 | code reading, recording, experiment build | (session 2026-12-04 points): the catapult's target search (the building's attacker list, the one AI-MIL-5.5 reads); generator and soldiers at 36 749 .. 36 769 | 5.3 (T32) |
| E-mil-061, E-trace-044 | code reading, recording, experiment build | (session 2026-12-04 points): the buildings' pass with the ruins' countdown after it; settlers 24066, 24078 at 35 299 .. 35 309 and 19202 at 35 639 .. 35 649 | 4.1a (T33, T34), ECO-REQ-0.2 |
| E-mil-062, E-trace-044 | code reading, recording, experiment build | (session 2026-12-05 points3): the taker's walk-in state and the taking condition; 23670 and 23645 at (58, 28), counters 41 876 .. 41 881 | 1.1 the taker walking in counts (T35) |
| E-mil-063, E-trace-044, E-trace-038 | code reading, recording, experiment build | (session 2026-12-05 points3): the take-over's re-link through the attack link, the fight record made for another player's attacker; counters 41 876 (four players) and 37 747 (catapult game) | 2.2 step 6 the re-link draws (T36) |
| E-mil-068, E-trace-060 | code reading, heap pictures, recording, experiment build | (session 2026-12-06 points5) the operator's states, the aim's step direction and distance, the heap pictures at 40 851, 40 858, 40 925, the draws of counter 40 352 | 5.2b, T38 (Q-1124) |
| data | script | `buildings.lua` (catapult), `config.lua` | radius, stock, time factors |

## Open questions

- Victory messages ("You have destroyed all enemies!", "You have conquered
  the map!") belong to mission scripts and are not covered.
- The building-window command of Q-062 is not military: it is the harbour's
  `prepare-expedition` (`SHIP-ships-expeditions.md`).
