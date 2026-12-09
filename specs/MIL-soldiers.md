# MIL-SOL: Soldiers and military buildings

Status: draft (read from the binary; values from the scripts; no in-game measurement)
Owner question(s): plan step 4.3; Q-056 (enemy distance); follows `MIL-coins-promotion.md` (MIL-PROM) and `TER-territory.md` (TER)
Game build: 11757

## Summary

Soldiers are settlers of five ranks. Warehouses turn helpers with a sword, a
shield and a beer into privates. Military buildings keep a number of
soldiers that depends on how close the nearest enemy military building is and
on the player's military settings; every 21 ticks each building asks for one
more soldier or sends one away. The headquarters keeps one soldier of each
rank outside its stock. Soldiers inside a building do nothing but slowly heal;
attacking and defending are plan 4.4.

## Rules

### MIL-SOL-1 Ranks and their values

- **MIL-SOL-1.1** Five ranks 0..4 (MIL-PROM-1.1): private, private first
  class, sergeant, officer, general. Values per rank:

  | Rank | Profession id | Max health (`mi_setSoldierMaxHealth`) | Attack value `a` | Defence value base |
  |---|---|---|---|---|
  | 0 private | 15E86843 | 3 | 2 | 1 |
  | 1 private first class | BA0E7F83 | 4 | 2 | 2 |
  | 2 sergeant | 466C6C23 | 5 | 3 | 3 |
  | 3 officer | 906014F3 | 6 | 4 | 4 |
  | 4 general | 559DDEA3 | 7 | 5 | 5 |

  Confidence: high for the ids and health (scripts); the attack and defence
  values are those of MIL-SOL-1.3.
- **MIL-SOL-1.2 Health.** A soldier has a health value, set to its rank's
  maximum when it is created. A hit lowers it by 1; at 0 or below the soldier
  dies. While present in a building (MIL-SOL-2.4) it heals: a counter rises
  by 1 per tick and, in the tick after it has passed 600, health rises by 1
  (not above the maximum) and the counter restarts at 0, so **1 point per 602
  ticks**; the counter is reset whenever the soldier is not present.
  Confidence: high for the rule and the start value. A promotion keeps the
  health (MIL-ATK-7.1); a soldier made from a warehouse stock starts at its
  rank's maximum (MIL-ATK-7.2). A homeless soldier (no warehouse in reach,
  `TRN-free-walk.md` TRN-FREE-6.4 step 4) loses 1 health after every 52nd
  failed search for a warehouse and dies at 0; there is no search for a
  military building (2026-11-09, Q-1034, E-mil-009).
- **MIL-SOL-1.3 Duel numbers (for plan 4.4).** A fight between two soldiers
  runs in rounds of the fighting time (`mi_setFightingTime` 16.7, so 17
  ticks per round, MIL-ATK-6.4). In each round the soldier whose turn it is (turns
  alternate) attacks the other: two numbers `r1`, `r2` are drawn in that order
  from the shared random generator, each `draw mod 7` (0..6). With
  `a = max(2, rank_attacker + 1)`, `h = a / 2` (integer division) and
  `b = rank_defender + 1 - h`, raised to 2 if it is below 3, the attack hits
  when `r1 <= a` and `r2 > b`, so with probability `(a + 1) / 7 x (6 - b) / 7`
  (private against private: 3/7 x 4/7 = 12/49). A hit takes effect at the
  start of the next round. Confidence: high. Who strikes first, the round
  order and timing: `MIL-attack-combat.md` MIL-ATK-6.
- **MIL-SOL-1.4 Exploring.** A soldier that is walking marks the fields within
  2 of its field as explored for its player (ECO-HQ-3.3), whenever its current
  field is not yet explored. Confidence: high.

### MIL-SOL-2 A military building's soldiers

- **MIL-SOL-2.1** The military buildings are the types with a territory
  range > 0 (TER-1.1). The headquarters is one, but is handled by MIL-SOL-6
  instead of 3 to 5. Confidence: high.
- **MIL-SOL-2.2** A building has a list of its soldiers (linked to it: on
  the way there or inside) and a list of its open soldier requests.
  Confidence: high.
- **MIL-SOL-2.3** `bp_setSoldierLimit` (barracks 2, guard house 3, tower 6,
  fortress 9) is the most soldiers it ever asks for (MIL-SOL-3.2).
  Confidence: high.
- **MIL-SOL-2.4 Present.** A soldier is present when it is linked to the
  building, is not moving, stands on the building's door field and is not in
  a fight or on an attack or defence errand. Present soldiers are the ones
  that count for occupation (TER-2.1), coins (MIL-PROM-2.1) and healing.
  Confidence: high.

### MIL-SOL-3 How many soldiers a building wants

- **MIL-SOL-3.1 Enemy distance.** Every 11 ticks (first in tick 10, then 21,
  32, ...; a counter 10 .. 0), for every military building other than the
  headquarters, the game sets its enemy distance: the smallest distance
  (MAP-GRID-2.1) from the building's field to an **enemy** military building
  (any type with range > 0, the headquarters included) whose territory flag is
  set (TER-2.1); 1000 if there is none. Players X and Y are enemies when
  X != Y and they are not in the same team (a team of -1 is nobody's team,
  `UI-game-setup.md`). The pass covers every military building of the
  player's list, which holds it **from its placement as a site** (below): the
  value is -1 until the first pass after the site is placed, and that first
  pass also sets the coin accumulator to 0 (MIL-PROM-3.3). A finished
  building keeps the value of the last pass (made while it was a site, when
  it was finished between two passes) until the next pass; nothing else sets
  it. Confidence: high for the pass, medium for the site (below).
  **The 11-tick pass is the only place that sets the distance, and it covers a military building from the
  time it is placed as a site**, so a building finished between two passes already has its distance from the
  pass before (corrected 2026-12-07, E-mil-069, code reading: the setter has a single caller, the pass over the
  player's list of military buildings; with E-trace-057's guard house finished at counter 19 582 and the passes
  at 19 579 and 19 590, its distance must come from the pass of 19 579, when it was still a site; Q-1135
  answered; medium). The 2026-12-06 reading "the building's own first update once finished" (E-mil-067) gives
  the same result in every recorded game. From then on the 11-tick pass keeps it. So a building finished just before a computer
  player's coin and move-out arrangement (`AI-military.md` AI-MIL-4.7) already has its distance there and
  is not skipped (T24a). **For the implementation (2026-12-07, E-mil-070):** a build that sets a
  still unset distance in the building's own first update once finished (the 2026-12-06 reading) gives
  the same games, but differs where an enemy's military building is occupied or lost between the last
  pass over the site and its completion: the corrected rule keeps the site's value to the next pass,
  the other computes a new one (T24b). An experiment build of the corrected rule (sites in the pass,
  the value carried into the finished building) equals the recordings as far as the other reading.
- **MIL-SOL-3.2 Wanted soldiers.** `wanted = max(1, trunc(f x limit + 0.5))`
  with `limit` the soldier limit and `f` the player's allocation factor for
  the building's enemy distance `n`: **far** if `n > 24`, **medium** if
  `19 <= n <= 24`, **near** (close) if `n <= 18` (so also while `n` is still
  -1). Defaults: near 1.0, medium 0.3, far 0.1 (MIL-SOL-7). If the building's
  "move soldiers out" switch is on (4.6), `wanted` is instead 1 while the
  building has not yet claimed land and 0 afterwards. Confidence: high.
- **MIL-SOL-3.3** With the defaults: far from enemies every type wants 1;
  at medium distance barracks 1, guard house 1, tower 2, fortress 3; near:
  the full limit. Confidence: high (follows from 3.2).

### MIL-SOL-4 Requesting and sending away (every 21 ticks)

- **MIL-SOL-4.1 Timing.** Every 21 ticks (first in tick 20, then 41, 62, ...;
  a counter 20 .. 0), in the military update (ECO-REQ-0.1), the military
  buildings are visited in the world's military building list order. A
  building is skipped while it is not finished (frame or main work left) and
  if it is the headquarters type. Confidence: high.
- **MIL-SOL-4.2** For a visited building let `S` be the number of its soldiers
  (MIL-SOL-2.2, present or not), `R` the number of its open requests and
  `d = wanted - S - R`. `R` counts every settler request linked to the
  building (filed for it and not yet served or cancelled), whatever its
  profession: its soldier requests, and while it is being upgraded
  (`MIL-building-upgrade.md` MIL-UPG-2) the upgrade's leveller and builder
  requests (`ECO-requests-dispatch.md` ECO-REQ-1.2, 1.3). The building keeps
  these links in filing order. Confidence: high (E-trace-011, T18; E-mil-006).
- **MIL-SOL-4.3 Too few (`d >= 1`).** It files **one** soldier request (a
  settler request of `ECO-requests-dispatch.md` ECO-REQ-1, good "any
  soldier"), whatever `d` is. So a building gains at most one request per 21
  ticks. Confidence: high.
- **MIL-SOL-4.4 Too many (`d < 0`).** In this order, each step raising `d` by
  one, until `d = 0`:
  1. open requests of the building (4.2) are cancelled, one at a time, the
     oldest first (filing order), whatever their profession. A cancelled
     request loses its link to the building at once and is taken out of the
     queue, unserved, when its turn comes (ECO-REQ-2.3). A cancelled leveller
     or builder request of an upgrade is filed again, with a new number, by
     the building's next update (the next tick: no request of that profession
     is linked and none is assigned, ECO-REQ-1.2, 1.3) and goes to the end
     of the queue (T18);
  2. soldiers that are **not present** (still on their way) are released,
     in list order;
     **"Not present" is any linked soldier not standing inside the building (2026-11-17 night, Q-142;
     E-mil-018, code reading, high):** a soldier counts as present only when he is linked to the
     building, stands in it and has no attack target and no fight partner. So an attacker sent out from
     the building, or one fighting or returning from an attack, is "not present" and is released here
     like a soldier on his way in. A released attacker has no home building any more: when his attack
     ends he is homeless and goes to a warehouse (`MIL-attack-combat.md` MIL-ATK-4.4, TRN-FREE-6.4). One
     the building still keeps becomes present again the moment he arrives back (no test of the wanted
     number then); a later pass releases a surplus by step 3.
     **A released soldier who is away, case by case (2026-11-17 day, Q-1071; E-mil-019, code reading,
     high).** A soldier carries four links: his home building, his attack target, the opponent of the
     fight he is in, and, for an interceptor, the building he defends (MIL-ATK-3). Releasing him clears
     the home link only; the other three stay as they are. So:
     - (a) **An interceptor in defense wait** (MIL-ATK-3.4) keeps the link to the building he defends.
       He waits on while that building has attackers; when it has none he drops that link and turns
       to walk home, and with no home he then has no link left and is sent home as a settler without
       a building (MIL-ATK-4.4): a warehouse.
     - (b) **An attacker or interceptor still inside, waiting to walk out** (MIL-ATK-4.1) is not
       present (he has his errand's link), so he can be released. His wait to walk out tests the
       release cooldown **of his home building**; with no home he skips it and walks out in his next
       update, without waiting for any cooldown and without setting one, and goes on with his errand.
     - (c) **His home building removed** (torn down, burnt, or taken and rebuilt for the conqueror): the
       building's soldier list is emptied by releasing every soldier on it in the same way. One standing
       in it idle (present) is made to leave and, homeless, goes to a warehouse (`TRN-free-walk.md`
       TRN-FREE-6.4); every
       other one loses only his home link. A defender **in a fight** therefore fights on (his opponent's
       link remains) and goes to a warehouse when the fight is over and he has no link left; he is not
       sent home at once.
  3. if `d` is still below 0, at least one soldier is left and the building's
     release cooldown is 0: **one** present soldier is released (MIL-SOL-4.5)
     and the cooldown is set to 40.
  The cooldown falls by 1 in every building update of that building. So
  outside step 1 and 2 a building lets at most one present soldier go per
  pass, and because 40 > 21, in practice one per 42 ticks. Confidence: high.
- **MIL-SOL-4.5 Which soldier leaves.** With the defense-type setting 1
  ("prefer strong soldiers", the default) the present soldier with the
  **lowest** rank leaves (first in list order on equal rank); with the other
  setting the one with the **highest** rank. A released soldier is no longer
  linked to the building and goes home (`TRN-free-walk.md` TRN-FREE-6.4) to a
  warehouse, whose stock it joins. Confidence: high for the choice; medium
  for the setting's label.
  **How it leaves (2026-10-27 b, measured T19):** it first takes the one step
  from the building's field to the building's flag; it is sent home only on
  arriving there: with T the tick it arrives on the flag's point, it goes
  through `TRN-free-walk.md` TRN-FREE-6.4a as a settler standing on its
  field's point (stands in T, T + 1 and T + 2, its walk home ordered at
  progress 0 in T + 3 and first advancing in T + 4). The walk home is
  searched from the flag then, not from inside the building. Confidence:
  high (one soldier measured tick by tick).
- **MIL-SOL-4.6 Move soldiers out.** The player command "toggle moving
  soldiers out" (`toggle-soldiers-out`, per building) switches the rule of 3.2. Confidence: high for
  the effect on `wanted`; its intended use (emptying a building while keeping
  its land, TER-2.1) is inferred.
- **MIL-SOL-4.7 Serving a soldier request.** The request queue
  (ECO-REQ-2, 4 requests per tick) serves it from the warehouse with the
  lowest route cost (ECO-REQ-3) among the finished warehouses connected to
  the building's flag that hold **at least one soldier of any rank**; a
  warehouse never makes a soldier for a request. That warehouse sends, with
  defense type 1, its **highest** rank in stock (general first), otherwise
  its lowest (private first). The soldier leaves by the door like any settler
  (door cooldown 30, ECO-REQ-3.3), walks along the roads to the building's
  flag and enters (as a worker does, ECO-REQ-3.6); it is linked to the
  building from the start, so it counts in `S` while walking.
  Confidence: high for the choice; medium for the walk being the worker's.
  **With no such warehouse** the request is attached to a harbour as an overseas need
  (`SHIP-ships-expeditions.md` SHIP-4.1, T36; 2026-11-27, E-ship-030).
- **MIL-SOL-4.7a The soldier's first tick.** Unlike a worker, builder or
  leveller sent for a request (`ECO-time-units.md` ECO-TIME-1.5: they move in
  their creation tick), the soldier **stands in its creation tick** (also one a warehouse sends for a
  harbour's request, the soldier gathered for an overseas need: SHIP-4.3, T36 there;
  2026-11-27, E-ship-030, measured; **such a soldier then leaves as a released one, MIL-SOL-4.5:
  he walks out to the warehouse's own flag and is sent home on arriving there, T being that
  arrival tick, his home the requesting harbour; he stands in T, T + 1 and T + 2 and walks to the
  harbour from T + 3**, `TRN-free-walk.md` TRN-FREE-6.4a; added 2026-11-27, E-mil-047, T21; **the
  same walk out and stop holds for every settler a warehouse sends for a harbour's request**, a
  worker too, which unlike the soldier moves in its creation tick: 2026-11-28, E-trn-062, T22) on the
  warehouse's door field point with the walk animation at progress 0 and takes
  its first step (door field -> building field) in the next tick; from then on
  its walk is a settler's way out of a warehouse (`ECO-worker-cycle.md`
  ECO-WORK-3.8a, 3.8c), one tick later. As for a worker, its road walk ends
  on the military building's flag point and the step into the building
  starts there at progress 0 in the next tick (ECO-WORK-3.8c). Confidence:
  high for this case (measured, E-trace-010: soldier 90744 made at counter
  5502 for the guard house 90300, on (556000, 208000) in trace tick 5503,
  (556090, 207819) in 5504, on the flag point (556000, 224000) of (139, 56)
  in 5755, standing in the building in 5783; an experiment build with both
  rules matches every row of it to 6000);
  medium for every soldier sent out of a warehouse (the only soldier sent
  in the dense recording; the code links the soldier to its building through a
  different call than a worker, E-eco-019,
  and neither starts the walk there, so the soldier's own first update starts
  it).

### MIL-SOL-5 Recruitment

- **MIL-SOL-5.1** Every 101 ticks (first in tick 100, then 201, ...; a counter
  100 .. 0), for every warehouse of every player (headquarters, warehouses,
  harbours; in the world's warehouse list order): up to `k` times, while the
  warehouse's stock holds the private's whole cost list (`Jobs.lua`: helper 1,
  sword 1, shield 1, beer 1), those goods are removed from its stock and one
  private (rank 0) is added to it. `k` is the player's recruit count, 10 by
  default. Confidence: high.
- **MIL-SOL-5.2** No military-settings command changes `k` (it is reset to 10
  by "reset"), and computer players do not change it either (MIL-ATK-7.4).
  Confidence: high.
- **MIL-SOL-5.3** Higher ranks are never recruited; they only come from
  promotion (MIL-PROM-4). Confidence: high.

### MIL-SOL-6 Soldiers of the headquarters

- **MIL-SOL-6.1** The headquarters keeps soldiers in its stock (by rank) and
  in addition a wanted number of soldiers per rank **outside the stock**,
  linked to it and standing at its door (present), default **1 of each
  rank** (for the headquarters type; 0 for any other type of this kind). The
  amounts are changed per building and rank with "set castle soldier amount".
  Confidence: high for the defaults; medium for the command's arguments
  (building, rank, amount).
- **MIL-SOL-6.2** Every tick, while no attackers are reported at the
  headquarters (its attacker list is empty): for each rank 0..4, if more
  soldiers of that rank are present than wanted, one present soldier of that
  rank is released (and goes back into the stock); if fewer, and the stock
  holds one of that rank, and **the warehouse's door is free** (its send
  cooldown of `ECO-requests-dispatch.md` ECO-REQ-3.7 is 0), one soldier of
  that rank is taken out of the stock at the door and linked to the building,
  and **that starts the 30-tick cooldown** as a settler sent out does. So
  soldiers come out at most one every 30 ticks, and a soldier coming out
  blocks the warehouse's other sending and its take-out draw
  (`ECO-distribution.md` ECO-DIST-1.7c) for those 30 ticks, as any settler
  sent out blocks the soldiers. (Corrected 2026-11-01, T20: the field tested
  was read as "the building is not being destroyed"; it is the door wait.)
  Confidence: high (E-mil-008; the take-out draw tests
  the same field; measured T20).
- **MIL-SOL-6.3** While attackers are reported and no soldier is present, one
  soldier of each rank that is in stock is brought out, general first (plan
  4.4), each only while the door is free (6.2), so in one tick only the first
  of them comes out. Confidence: high for the order; medium for the door
  test here (the same test as 6.2 in the code, not measured); the attack side
  is plan 4.4.
- **MIL-SOL-6.4** The headquarters takes no part in 3, 4 (no requests, no
  enemy distance) and in promotion (MIL-PROM-2.1); its stock soldiers are the
  source for soldier requests (4.7). Confidence: high.

- **MIL-SOL-6.5 Where the present soldiers stand.** The headquarters' door field is
  its own field stepped once in the door offset direction (ECO-CAT-2.4: north-west,
  direction 4 of MAP-GRID-1.2), so for a castle at (x, y) with y odd it is (x, y+1),
  with y even (x-1, y+1). A present soldier stands on that field, at the field's own
  height sample (fine position = 4 x the field, MAP-GRID-4.2), with the Stand
  animation, from the end of the update that took it out of the stock (the first
  update of a new game, SIM-START-1.3) until it leaves. It never stands on the
  castle's own field. Confidence: high (measured, live trace 2, 5000 ticks for player
  0's soldier).
- **MIL-SOL-6.6 Leaving.** The present soldier is released (6.2, back into the
  stock) in the tick the wanted number drops below the present number; it vanishes
  from the map in that tick (no walk). On MP_2P_Storm_Coast the computer player's
  soldier left at trace tick 609, player 0's never (no command).
  **When he counts in the stock (added 2026-12-02, E-mil-052: the war recording and an experiment
  build; medium, the code of his own last update was not read):** after the settlers' part of that
  tick. A request whose turn comes earlier in the tick does not find him; one of the next ticks
  does. Test T23. Confidence: high for
  the vanishing (measured); the computer player's reason is AI-MIL-4.6 (medium).
### MIL-SOL-7 Military settings (per player)

- **MIL-SOL-7.1** The military settings dialog ("Military Settings") sets
  these player values, each by its own command (`set-close-occupation`,
  `set-medium-occupation`, `set-far-occupation`, `set-attack-strength`,
  `set-interceptors`, `set-soldier-preference`, in the order of the table),
  and has a reset button ("Reset dialog settings", `reset-military-settings`)
  that restores all defaults at once:

  | Setting (dialog label) | Default | Used by |
  |---|---|---|
  | allocation factor "Close" (near) | 1.0 | MIL-SOL-3.2 |
  | allocation factor "Medium" | 0.3 | MIL-SOL-3.2 |
  | allocation factor "Far" | 0.1 | MIL-SOL-3.2 |
  | "Attack Strength" factor | 1.0 | attacks (plan 4.4) |
  | "Intercepting Defenders" (defend outside) factor | 1.0 | defence (plan 4.4) |
  | defense type: "Prefer strong soldiers" (1) / "Prefer weak soldiers" (other) | 1 | MIL-SOL-4.5, 4.7 |
  | recruit count `k` (no command) | 10 | MIL-SOL-5.1 |

  A slider's position is sent as the factor itself; slider values are held
  in 0..1 (MIL-ATK-7.3; the number of slider steps is not traced). Confidence: high for values and use; medium for
  the label-to-value mapping of the defense type.
- **MIL-SOL-7.2** Per building (building window): "Toggle coin supply ON/OFF"
  (`toggle-coins`, MIL-PROM-3.2, on at creation), "Toggle Moving soldiers out"
  (`toggle-soldiers-out`, 4.6, off at creation), upgrade (`upgrade-building`,
  `mi_addBuildingUpgrade`, TER-2.3), attack (`attack-building`, plan 4.4).
  Confidence: high.

### MIL-SOL-8 What soldiers do in a building

- **MIL-SOL-8.1** A present soldier stays at the door field doing nothing
  except healing (1.2) and being promoted (MIL-PROM-4). It leaves only when
  it is released (4.4, 6.2) or sent to attack or defend (plan 4.4). A soldier
  that leaves for any reason also has to wait for the building's release
  cooldown to be 0 and then sets it to 40 (one departure per 40 ticks).
  Confidence: high for the cooldown use; medium for the full list of reasons.

## Constants

| Name | Value | Unit | Confidence | Evidence ref |
|---|---|---|---|---|
| enemy distance period / first | 11 / tick 10 | ticks | high | E-mil-002 |
| allocation period / first | 21 / tick 20 | ticks | high | E-mil-002 |
| recruiting period / first | 101 / tick 100 | ticks | high | E-mil-002 |
| promotion first run | tick 300 | | high | E-eco-013 |
| far / medium thresholds | n > 24 / n > 18 | fields | high | E-mil-002 |
| no-enemy distance | 1000 | fields | high | E-mil-002 |
| release cooldown | 40 | ticks | high | E-mil-002 |
| heal step | 1 per 602 | health / ticks | high | E-mil-002 |
| recruit count | 10 | per warehouse per run | high | E-mil-002 |
| allocation defaults | near 1.0, medium 0.3, far 0.1 | | high | E-mil-002 |
| max health per rank | 3, 4, 5, 6, 7 | | high | `military.lua` |
| fighting time | 16.7 | ticks | high (value) | `military.lua` |

## Test cases

| ID | Setup | Action | Expected |
|---|---|---|---|
| T1 | guard house (limit 3) finished, no enemy anywhere, default settings | allocation passes | one request in the first pass (wanted 1); none later once the soldier is on its way |
| T2 | tower (limit 6), enemy occupied barracks at distance 20 | wanted | medium: trunc(0.3 x 6 + 0.5) = 2 |
| T3 | fortress (limit 9), enemy at distance 18 | wanted | near: 9; one request per 21-tick pass, so 9 requests after 9 passes (if none are served earlier) |
| T4 | barracks with 2 present soldiers (ranks 0 and 3), enemy moves out of reach (distance becomes 1000) | next passes | wanted 1: the rank-0 soldier is released (defense type 1); no further release |
| T5 | as T4 with defense type "prefer weak" | next pass | the rank-3 soldier is released |
| T6 | fortress with 9 present soldiers, wanted drops to 1 | passes from tick P | releases at P, P + 42, P + 84, ... (cooldown 40, passes 21 apart) |
| T7 | building with 2 soldiers walking towards it and wanted 0 (move out) | pass | both walking soldiers released at once |
| T8 | HQ stock: 3 privates, 1 general; a barracks requests a soldier, defense type 1 | serving | the general is sent |
| T9 | warehouse with helper 12, sword 3, shield 5, beer 9 | recruiting run | 3 privates made; helper 9, sword 0, shield 2, beer 6 |
| T10 | warehouse with 30 complete sets | one run | 10 privates; the next 10 after 101 ticks |
| T11 | new game, HQ stock with soldiers of every rank, no attackers | first ticks | one soldier of each rank leaves the stock and is linked to the HQ (6.2); the stock count of each rank falls by 1 |
| T12 | soldier with health 1 of max 3, present | 1204 ticks | health 3 |
| T13 | private attacks private | one attack | hit probability 12/49 |
| T14 | general attacks private | one attack | a = 5, h = 2, b = max-rule(0 + 1 - 2) = 2: probability 6/7 x 4/7 = 24/49 |
| T15 | players 0 and 1 in team 0, player 2 in team -1 | enemy distance of a player-0 building | only player 2's (and team -1 players') buildings count |
| T16 | castle at (29, 51) (y odd), new game | the present soldier at trace tick 1 and after | field (29, 52), fine (116000, 208000), Stand; castle at (139, 51): field (139, 52), fine (556000, 208000) |
| T17 | castle at (40, 40) (y even) | door field | (39, 41) |
| T18 | E-trace-011 (`specs/traces/original-dense-20000*`): player 1's guard house 90300 at (138, 57), upgrading since counter 5582, one present soldier (90744), enemy far (wanted 1); the upgrade's builder request 90823 filed at counter 6317 | allocation pass of counter 6320 (20 + 21 x 300) | d = 1 - 1 - 1 = -1: request 90823 is cancelled (in the objects table its link is already none in the snapshot of 6320); counter 6321: the upgrade files builder request 90824 and the queue deletes 90823 unserved; 90824 is served at 6335 by builder 90825, made from a helper and a hammer of castle 90180 (helpers 83 -> 82, hammers 16 -> 15); later numbers are as recorded, e.g. road 90837's carrier is 90841 (counting soldier requests only gives 90840; settlers' first difference against E-trace-011 7420 -> 7702) |
| T19 | MIL-SOL-4.5, TRN-FREE-6.4a: E-trace-013 (Hard game, every tick recorded from counter 0; the same game as E-trace-012) and E-trace-012, player 1's soldier 90700 garrisoned in the military building on (138, 57), flag (139, 56), released | its ticks | garrison state to counter 4744; the step to (139, 56) at progress 0 in 4745, on the flag's point and standing in 4768, 4769, 4770; the walk home (towards (140, 56)) at progress 0 in 4771, 0.045 in 4772. E-trace-012 (every 10 ticks there): standing on (139, 56) in trace tick 4770, at fine (557440, 224000) in 4780. Experiment build: the Hard pair's settlers 4770 -> 4830 (a walk home searched inside the building and walked without the stand passes the flag at once) |
| T20 | 6.2 (the door wait): E-trace-019 (R6, MP_4P_Fight, players 1 .. 3 Hard), player 3's castle (26, 24), door field (25, 25); its computer player raises the castle reserve in counter 598 (`AI-military.md` AI-MIL-4.6, (598 + 15) mod 613 = 0) | the soldiers present at the door, by trace tick | 2 from 599, 3 from 629, 4 from 659, 5 from 689 (one every 30 ticks); the warehouse's take-out draw of counter 602 (ECO-DIST-1.7) is skipped for this castle (2 draws, not 3). Bringing one out every tick (5 more by 604) differs from settlers 600 and generator 603; with the door wait (experiment build): settlers 784, buildings 1156, generator 1660; every Storm Coast pair unchanged |
| T21 | 4.7a, the harbour's soldier on the warehouse's flag: E-trace-037 (the Weak game again, every table from counter 62 950), soldier 97690 made in the castle (139, 52) for the harbour (144, 47)'s request 97689 (SHIP T36) | his rows from trace tick 63 124 | walking out (soldiers.23) from the door field (556 000, 208 000) in 63 124; on the castle's flag (140, 50) (560 000, 200 000) in 63 170, going-home state (soldiers.3) from then; standing in 63 170, 63 171, 63 172; the walk on towards the harbour at progress 0 in 63 173 (560 180 in 63 174). One walk from the door to the harbour passes the flag without a stop (the dense window's settlers first differ at 63 171). Experiment build: the dense window equal in settlers and buildings to its end (63 300); every other pair unchanged |
| T22 | 4.7a, a worker for a harbour's request (E-trn-062): E-trace-043 (the Weak game, every table from counter 63 250), hunter 97739 made in the castle (139, 51) at counter 63423 for the harbour (144, 47) | his rows from trace tick 63 424 | walking out (workers.0) from the door field; on the castle's flag (140, 50) (560 000, 200 000) in trace tick 63 469, going-home state (workers.3) from then; standing in 63 469, 63 470, 63 471; the walk on towards the harbour at progress 0 in 63 472, moving from 63 473; in the harbour (workers.2) at 63 674 (recorded). One walk from the door to the harbour passes the flag without a stop (the Weak game's settlers first differed at 63 470). With the rule (experiment build): settlers 63 470 -> 65 979; the war, the Hard and Weak generators and every other pair unchanged |
| T23 | 6.2, 6.6 (a released castle soldier and a request of the same tick; E-mil-052): the war (E-trace-019), player 3's castle 14168 on (26, 24); its soldier 14352 is last seen in counter 33 086 | the request for (36, 18), whose turn is 33 087, and the one for (42, 23) | in 33 087 he is gone and the stock holds one soldier; (36, 18) is not served in 33 087; (42, 23) is served in 33 089 (soldier 24 097 on his door walk at progress 0). Experiment build: war 33 090 / 33 620 / 33 118 -> 37 340 / 38 340 / 37 278 |
| T24a | 3.1 (first update), 3.2, 4.6 (2026-12-06, E-mil-067): MP_4P_Close_Frontier, computer players 3, 3, 2 on players 1 to 3, tribes 0, 1, 2, 0, resources 2 (E-trace-057), player 1's guard house on (100, 84) finished at counter 19 582, the player's coin and move-out arrangement at 19 584 | the guard house's switch and its soldiers | its enemy distance is set at 19 582 or 19 583, so the arrangement at 19 584 turns its move-out switch on; soldier 515832 enters at 20 152 and is sent out at the pass of 20 159 (walk to the flag, then home); no soldier enters it up to 21 500. Setting the distance only at the 11-tick pass (19 590) skips the building at 19 584 and keeps him: the game's settlers first differ at 20 170 |
| T24b | 3.1 (sites in the pass; E-mil-070): two enemy players; in counter 15 player 1 places a guard house site at distance 14 from player 2's only occupied military building; the 11-tick pass of counter 21 runs while it is a site; in counter 25 a new military building of player 2 at distance 8 from the site gets its first soldier (its territory flag set); the site is finished in counter 27 | the finished guard house's enemy distance in counters 27 .. 31 and from 32 | -1 in counters 15 .. 20; 14 from the pass of 21, kept through the completion and to counter 31; 8 from the pass of 32. Setting it in the building's own first update after completion gives 8 from counter 27 or 28 |

## Evidence

Each evidence id with the kind of evidence it is. Where in the original program each was found is kept in the investigation's private records under the same id.

| Ref | Kind | Where | Note |
|---|---|---|---|
| E-mil-002 | code reading | `S2DNG.exe` | military update: recruiting, distances, allocation, fight connections, promotion |
| E-mil-002 | code reading | | recruiting |
| E-mil-002 | code reading | | enemy distance |
| E-mil-002 | code reading | | allocation, wanted count, release choice, cooldown |
| E-mil-006 | code reading | | MIL-SOL-4.2, 4.4 step 1 (T18) |
| E-trace-011 | live read of the running game | `objects.csv.gz` (requests 90823, 90824), `stocks.csv.gz` (castle 90180), `settlers.csv.gz` (90825) | T18 |
| E-mil-002 | code reading | | per-building military part: HQ soldiers or coin check, cooldown decrement |
| E-mil-002 | code reading | | headquarters soldiers |
| E-mil-002 | code reading | | serving a soldier request |
| E-mil-002 | code reading | | present test |
| E-mil-002 | code reading | | soldier update: exploring, healing, damage, death, health init |
| E-mil-002 | code reading | | duel round |
| E-mil-002 | code reading | | settings defaults and commands (`toggle-soldiers-out`, MIL-SOL-7.1's seven) |
| E-mil-002 | strings | | dialog labels |
| E-mil-008, E-trace-019 | code reading and recording | R6 settlers table (player 3's door field (25, 25)) | MIL-SOL-6.2, 6.3, T20 |
| E-mil-019 | code reading | (session 2026-11-17 day): the soldier's update and its four links, the interceptor link, the release, the soldier list emptied when its building goes | MIL-SOL-4.4 (a) to (c) (Q-1071); MIL-ATK-4.4's fourth link |
| E-mil-047, E-trace-037 | recording and experiment build | (session 2026-11-27 rec): soldier 97690's rows 63 124 .. 63 180 in E-trace-037's dense window | MIL-SOL-4.7a, T21 |
| E-trn-062, E-trace-043 | recording, experiment build | (session 2026-11-28 rec): E-trace-043 settlers table, hunter 97739 counters 63 423 .. 63 673 | MIL-SOL-4.7a for every settler sent for a harbour's request (T22) |
| E-trace-002 | live read of the running game | `settlers.csv.gz` (objects 90186, 90187), `specs/traces/original.s2trace.gz` ticks 1 .. 5000 | present soldiers on the door field; player 1's gone at trace tick 609 |
| E-mil-052, E-trace-019 | recording, code reading, experiment build | (2026-12-02): soldiers 14352 and 24 097, the stocks table | 6.2, 6.6 (T23) |
| E-sim-001 | code reading | | soldier death outside a fight (ECO-WORK-6) |
| E-mil-067 | recording and an experiment build | (session 2026-12-06 points5) E-trace-057 counters 19 580 .. 21 500 | 3.1 first update, T24a (Q-1135) |
| E-mil-069 | code reading | (session 2026-12-07 night2) the enemy distance setter and its one caller, the 11-tick pass over the player's military list | 3.1 (Q-1135) |
| E-mil-070 | experiment build | (session 2026-12-07 points6): military sites in the 11-tick pass, the value carried into the finished building, in place of the first-update reading: Close Frontier, Keyhole, mission 5 and the catapult game unchanged | 3.1 (T24b) |
| E-trace-013 | live read of the running game | TRACED plan R3, recorded 2026-10-27 from 01:18, MP_2P_Storm_Coast, player 1 computer Hard, every tick from counter 0, heap dumps every 500 | the Hard game tick by tick (T19) |
| data | script | `military.lua`, `Jobs.lua`, `buildings.lua` | health, fighting time, soldier ids and cost, limits |

## Open questions

- Number of steps of the military settings sliders (MIL-SOL-7.1).
- Fights, attacks and defence: `MIL-attack-combat.md`; conquest:
  `MIL-conquest.md`.
