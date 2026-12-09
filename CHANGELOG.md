# Changelog

What changed in each release, newest first. Versions follow semver
([`docs/releasing.md`](docs/releasing.md)): before 1.0 any release may
break a project built on these crates, and says how under "For projects
built on OpenS2X: breaking changes". Releases before 0.9.3 were made under
the working name s2-reborn. The public repository starts with its first
public release; the sections before it describe releases made in the
maintainer's working repository, which have no tag or download there.

## OpenS2X 0.18.0 (2026-12-08)

A release of closer play again: carriers, workers, soldiers taking a
building, harbours, catapults and the computer players behave as the
original's in many more small cases, and tutorial lessons 3 and 4 and the
first 50 minutes of campaign mission 5 now play out tick for tick as in the
original. For projects: a project can draw parts of the original's
interface itself, and read where each settler holds his ware. It breaks
projects only in small ways ("For projects built on OpenS2X: breaking
changes", below). Saves of 0.17.0 load in this version; saves of this
version do not load in 0.17.0.

### What is new

- **Carriers** look for work wherever they stand on their road, not only at
  its middle, and a carrier walking to a ware whose road is split under him
  gives it up and looks again, as the original's do. A flag counts the wares
  already on their way to it when it decides whether there is room. New
  roads get their carriers in the order they were built.
- **Settlers on a road that is taken away** finish the step they began and
  stop where the road ends under them; settlers walking home keep walking
  when a road is only replaced by another over the same fields.
- **Harbours** keep a transfer order until the island that asked no longer
  needs the goods, counting what the ships already carry, so a colony gets
  the stones it asked for and no more.
- **Catapults** spare a building that is under attack while fewer than two of
  its soldiers are at home.
- **Computer players** start their expedition at their home harbour when an
  idle ship lies anywhere on its sea, wait while anyone's soldiers attack
  their last target, leave their military settings alone once they have no
  castle or storehouse, and build fewer weapons when several smithies are
  already planned.
- **Farmers and foresters** keep one spot each: a new planting spot frees the
  one they had reserved.
- **Taking a building:** the soldier who takes it holds it while he walks in,
  so the next enemy at the flag can no longer take it from under him, and the
  other attackers fight on against the new owner as new attacks. A soldier
  who reaches a building his side has just taken and finds no room stands a
  moment at its flag and then walks home over the land, as in the original.
- **Harbours** let a called ship go when nothing is ready for it, even while
  it is still sailing there, and call the nearest free ship once goods are
  ready, so a harbour no longer waits on one ship while another lies idle.
- **Computer players** that lose their last food production ask for it
  again at once, even while their mines wait for land.
- **Soldiers left without a home:** one who is turned away at a full
  building of his side, or a defender whose building fell while he fought
  outside, now waits a moment before he sets off for a warehouse, as in the
  original.
- **Loading a game of the original** keeps the routes it had already worked
  out for its wares and its settlers, and a carrier who was walking back along
  his road goes on walking instead of appearing at the middle of it.
- **Tutorial lessons** have two players, as in the original: you and one
  opponent who never moves. Lesson 4 no longer has three opponents, and the
  opponent in lesson 3 no longer builds against you.
- **Deer and other animals** that a map shows in mid-step finish that step at
  the pace the map gives them, so the lessons' deer roam as in the original.
- **Carriers:** a carrier already let in at the flag he carries to keeps his
  place when a new flag cuts his road ahead of him, and walks on to the new
  flag without stopping. When several sites lose the wares on their way to
  them at once, the one that ordered last is served first again.
- **A new building whose flag cuts a road** levels the ground under the road
  as the original does, so walkers there take as long as in the original.
- **Settlers sent out of a warehouse** (the "take out" setting) come out of
  its door and stand on its flag a moment before they walk to the other
  warehouse.
- **Computer players** no longer count a woodcutter or quarry they build for
  one need towards it once something else already supplies it; the new one
  waits for the next building that needs its goods.
- **A carrier cut off from his road** (no road leads back to it any more)
  walks home to a warehouse, and his road keeps him as its carrier until he
  is gone, as in the original; a carrier who could not find his way crosses
  anything on his next free walk.
- **Workers:** one whose walk to his building ends short of it stands a
  moment before he sets off home, and one walking back to his hut when it is
  torn down finishes that walk first.
- **A building taken while it was being upgraded** keeps the size it had,
  so the land and the building places around it stay as in the original.
- **Wares** with no way to their destination no longer take the last place
  at a flag where a carrier could have put down a ware that can go on.
- **Ruins** burn down in the same part of the game's tick as in the original,
  so the ground under them is free a tick earlier for the settlers.
- **Loading a game of the original:** a soldier who was still walking to his
  building walks on and steps in, instead of appearing inside; a carrier who
  was putting a ware down at a flag finishes there, and one who was stepping
  onto his road's flag picks up the ware waiting there first.
- **Tutorial lessons:** the soldiers and the worker a lesson puts into its
  buildings first walk out to the flag and back in, three soldiers to each
  military building, as in the original; a barracks sends the one it has no
  room for home. Lessons 3 and 4 now play out exactly as in the original.
- **A new military building** knows how far the enemy is from the moment it
  is finished, so a computer player that wants its soldiers moved out to the
  border does so at once.
- **Carriers:** one taking a ware into the building at his flag no longer
  stops when a new flag cuts his road ahead of him; he walks on to it and
  puts the ware down there.
- **Catapults** aim in their operator's turn, so their shots land and come
  as often as in the original.
- **Game speed:** the game no longer drops ticks after a slow frame; it
  catches up as the original does, and a new or loaded game starts its
  first tick at the same moment as the original's.
- **The small map** shows the colours of the original, and a button you
  point at no longer looks pressed when it is not.
- **Computer players** choose between equally good building places in the
  original's order (a storehouse and military buildings before woodcutters),
  and weigh an attack with the original's rounding, so an attack that is
  just too weak is no longer made.
- **Carriers:** a ware a carrier means to take on his way back stays his
  when a new flag cuts his road, until he reaches that flag; a carrier
  standing still on his road when it goes counts as standing, and walks home
  at the original's moment.
- **Soldiers:** a defender whose home is gone while he waits takes one more
  moment before he goes home, and the builder of a site that is torn down
  turns a moment later on his way off it, as in the original.
- **Ships:** a new ship starts on its own water field, and the walk to the
  docks tries the field next to the harbour first.
- **Military sites** know how far the enemy is while they are still being
  built, and the finished building keeps that until the next check.
- **The map's own decorations** (grass, ferns, small stones) are now part of
  the game: a settler who dies on one leaves no skeleton, and a computer
  player's road plan that it gives up for its length still clears the
  decorations along it, as in the original.
- **The settings pages:** each caption sits on its control's line again
  (it was drawn half a line too high), and the map names in Select Map are
  centred on their bars.
- **Starting a game from the menus** (a free game, a mission, a lesson,
  CONTINUE or a save) now shows the start screen's parchment with
  "Preparing to start game..." while the game is read, and the game appears
  once its view is drawn whole, with the clock starting then. Before, the
  window showed an empty pale blue view for a few seconds, and a second game
  in the same run left the menu standing still, which looked like a freeze.
- **Damaged saves:** two more kinds are refused with "SAVE NOT LOADED"
  when they are read, instead of stopping the game a few ticks after the
  load: a worker bringing a ware out of his building with none in his
  hands, and a carrier carrying to a field that has no flag. No save of a
  played game is refused.

### Equal to the original, tick for tick

Measured on `MP_2P_Storm_Coast` unless named ([`docs/fidelity.md`](docs/fidelity.md)):
the tick of the first difference (0.17.0's, in brackets).

- Two players, the Strong computer player: the generator 62,497, settlers
  62,500, buildings 64,100 (59,889, 59,900, 61,800).
- Two players, the Weak computer player: the generator 67,873 (65,990).
- The catapult game (`MP_6P_the_others`, five Strong computer players): the
  generator 41,840, buildings 41,450, settlers 40,220 (31,361, 31,430,
  31,340).
- Paradise Island (`MP_6P_Paradise_Island`, ships and expeditions): the
  generator 47,794, settlers and buildings 50,300 (14,414, 14,210, 14,740).
- `MP_4P_Fight` with two Normal and one Strong computer player: the
  generator 39,957, buildings 39,140, settlers 33,400 (31,931, 32,950,
  31,190).
- New, equal in every compared tick: tutorial lessons 3 and 4 (to 20,000),
  campaign mission 5 (to 30,000), and two more four-player games:
  `MP_4P_Fight` with Low start goods and three Hard computer players, and
  `MP_4P_Close_Frontier` with High start goods and three computer players
  of three tribes (to 30,000).
- Unchanged, equal in every compared tick: the war of three Strong computer
  players on `MP_4P_Fight` (to 40,000), the one-player game, the Weak game's
  settlers and buildings, the africans and chinese games, mission 1 and
  lesson 1.

### For projects built on OpenS2X

- **The interface:** a project can draw parts of the original's interface
  itself (the main menu, the settings, save and load, the bar, the speed
  sign, the messages, the small map, the build menu, a building's window,
  the stock, the distribution, the transport order, the statistics, the
  military settings) while the engine keeps what they do; it reads the
  screen the player is on and the parts open, claims boxes on the screen
  whose clicks and wheel stay off the map, sends the interface's actions
  from its own buttons, and shows the small map's picture
  (`Extensions::interface`, `InterfaceState`, `InterfaceClaims`,
  `InterfaceCommand`, `MinimapPicture`; docs/extending.md "The interface").
  Unused, the interface is the original's.
- **The build help, the build menu and the flag's window:** a project can
  draw the construction view's marks itself (`InterfacePart::BuildHelp`),
  reading which fields take what and where they lie on the ground
  (`MapFrame::build_places`, `build_class`, `field_place`). It can also
  draw an own flag's window (`InterfacePart::FlagWindow`) and start a road
  or a waterway from it (`InterfaceCommand::StartRoad`). `InterfaceState`
  now says whether the construction view is on, which field is under the
  pointer, and the fields of the open build menu and flag window. Unused,
  the engine draws them as before.
- **The game menu and the leave dialog** are parts a project can draw
  (`InterfacePart::GameMenu`, `Leave`). The menus' entries are commands
  (`InterfaceCommand::Menu(MenuCommand)`): the main menu's, the game
  menu's, the leave dialog's, and save under a name, choose, load and
  delete on the save and load screens, whose rows `InterfaceState::saves`
  lists. Each works only on the screen that has its button.
- **Shadows of a project's own vertex shader:** `Extensions::surface_prepass`
  puts a project's word in the shadow map's and the prepasses' pipelines,
  so what its vertex shader moves (a waving cloth) casts its shadow where
  it is drawn. `RenderOptions::smooth_day_light` draws the day's light anew
  at every change, so a low sun's shadows move smoothly. Unused, both are
  the game's.
- **What is on the map:** `MapThings::hands` gives, for each settler drawn,
  the point where he holds a ware and his heading, for a light, a mark or a
  tool drawn at his hand (`MapThings::hand`). `MapThings::positions` and
  `under_pointer` now leave out a settler the view hides, and his ware, as
  their documentation said.
- **The build-help icons** keep one material each instead of getting a new
  one every tick; a project with other crate versions saw them blink.
- **The loading picture:** `InterfaceState::screen` is the new
  `InterfaceScreen::Loading` while a game started from the menus is read; the
  game screen (`Game`) follows when its view is ready, so a project's game
  panels stay off the loading picture.

### For projects built on OpenS2X: breaking changes

- `Extensions` has a new field, `interface`: an `Extensions { .. }` written
  out field by field needs it (`interface: Vec::new()`); one ending in
  `..Default::default()` does not.
- `InterfaceState`, `InterfaceClaims` and `MinimapPicture` are
  `#[non_exhaustive]`: fields will be added to them. A project builds one
  from `Default::default()` and sets its fields, not with a struct literal.
- `Extensions` has a new field, `surface_prepass`, and `RenderOptions` one,
  `smooth_day_light`: written out field by field they need them
  (`surface_prepass: None`, `smooth_day_light: false`).
- `MapThings` has a new field, `hands`: a `MapThings { .. }` written out
  field by field needs it (`hands: HashMap::new()`).

### For developers

- The viewer's start, map load, debug keys and menu actions are split into
  named steps; the order of its systems is in `app/systems.rs`; the play
  scripts and the campaign's interface are in files by part; the bar's
  buttons have names. The interface's panels (by widget kind and by
  gesture), the sound, the command line (by group of options), the debug
  text and the production, ship and action code are split the same way, and
  the viewer's modules name what they import instead of `use super::*`.
  `scripts/style-check.py` also holds the number of functions allowed past
  the size limits. Nothing the program does changed.
- `s2-app trace` (and `hash`, `soak`) take `--fow off`: the fog of war set to
  Off at the start. The recordings of five more games of the original
  (lessons 3 and 4, mission 5, MP_4P_Fight with Low and MP_4P_Close_Frontier
  with High start goods) are fidelity pairs on CI: the lessons on every push,
  the others daily.
- Saves are format 116 (among others a carrier's place over a road split,
  a script's settlers on their walk in, a military site's enemy distance and
  the map's own doodads); every older save loads.
- `mission_9_is_won` is its own ignored test with its reason, so the weekly
  data tests run the rest of the campaign.

## OpenS2X 0.17.0 (2026-12-04)

A release of closer play: a game saved by the original goes on where it
stood, colonies get their soldiers by ship, and the computer players, ships,
carriers and builders behave as the original's in many more small cases.
A whole game of war between three computer players is now equal to the
original's, tick for tick, for 67 minutes. For projects it is a breaking
release: the drawing hooks of 0.16.0 are replaced by smaller extension
points, and the gameplay rules made for projects are gone ("For projects
built on OpenS2X: breaking changes", below). Saves of 0.16.0 load in this
version; saves of this version do not load in 0.16.0.

### What is new

- **A captured headquarters or castle burns.** It leaves a burning ruin, and
  everyone who lived in it comes out: the settlers one after another, the
  donkeys a moment after them. Released soldiers of a fallen castle walk home
  as the original's do.
- **Settlers find the original's way home.** When their building is gone they
  finish the steps they had begun, go back to the middle of their field and
  choose the warehouse the original's settlers choose. One whose warehouse
  falls while he is on his way chooses again at its flag instead of walking
  on to the ruin.
- **Duels** are fought in the order in which the pairs came together, and a
  field given to an intercepting soldier stays his until he is done. Soldiers
  leave a castle by its door, and turn home by the flag when their target is
  gone.
- **Catapults**: a soldier hit by a stone dies on his way to the flag and
  leaves his skeleton there, instead of vanishing. Each throw orders exactly
  one new stone.
- **A tree or field planted on a skeleton** removes it.
- **Building an upgrade** gives back the orders the building had open
  (coins, weapons) when the builder finishes his last step.
- **Fishermen and ships**: any ship lying on a water field keeps fishermen
  off it, finished or not.
- **Computer players** count what they need and have exactly as the
  original's, so they order the smith's tools, new mines and producers at the
  same moments in many more cases.
- **A carrier who has just picked a ware to fetch** when a computer player
  cuts his road with a new flag goes on to that ware, as in the original,
  instead of turning to the other half of the road.
- **Computer players build catapults a little later**, as in the original:
  they look at each part of the map a moment earlier than before, before
  their newest buildings count there, so a catapult no longer jumps ahead
  of, for example, a donkey breeding.
- **A builder walking home to the flag of a harbour still being built**
  goes into the site and is lost there, as in the original, instead of
  walking on to the castle.
- **A ware on its way to a building that is torn down** is put down at the
  next flag and lies there unclaimed until it is given a new use, as in the
  original; no carrier walks out for it at once.
- **A builder whose site a computer player tears down** while he walks to
  his next working place sets off home a moment later, as in the original.
- **Loading a game saved by the original:** fishermen resting at home go
  fishing when their rest is over, not all at once in the first moment
  after the load, and the computer players go on with the roads they were
  working on instead of starting over.
- **A game saved by the original goes on where it stood:**
  - young trees and fields keep growing from where they were, instead of all
    being ripe at once;
  - settlers finish the step they were on, and a worker finishes his walk,
    his wait or his rest as it was;
  - workshops keep the wares they hold and their on/off switch, so the
    storehouses no longer send a second full set;
  - storehouses keep their "take out" and "do not store" marks;
  - carriers keep the ware they were going for and their place at a flag;
  - the buildings' productivity, the military settings and the soldiers
    waiting to be sent are as saved, so a computer player no longer builds
    something out of turn soon after the load.
- **A carrier whose road and flags a computer player tears away** while he
  walks off to the next flag walks on to another flag of the network and
  home from there, as in the original, instead of wandering a step aside.
- **A newly built ship called to a harbour** first finishes its search, as
  in the original: it waits up to about ten seconds, then sails to the nearest
  harbour and is loaded there, instead of sailing off at once.
- **A new harbour founded by an expedition flattens the ground around it**
  at once, as around every finished building, as in the original; before,
  the old slope stayed there for good.
- **A ship that is still searching when a harbour prepares an expedition**
  goes on searching for a few seconds and comes via the nearest harbour, as
  in the original, instead of turning to the expedition's harbour at once.
- **A farmer or woodcutter working right beside his building's flag** waits
  there with his ware until the flag has room, as in the original, instead
  of stepping onto a full flag.
- **In a fight at a building, an attacker steps up to a freed defender** a
  moment sooner when the defender's last opponent has just fallen, as in
  the original; the defender still finishes his fight first.
- **A computer player orders a mine instead of a quarry** when the last
  stone pile of the place it chose has just gone from its map, as in the
  original (rare).
- **Soldiers for a colony come by ship:** a military building on an island
  with no warehouse that holds soldiers now asks the harbour there, and a
  soldier is shipped over from the home island, as in the original. Before,
  such a building stayed empty.
- **A soldier sent back on his way** (his building wants fewer soldiers)
  walks on to the next flag and turns home there, as in the original,
  instead of turning round on the spot.
- **A settler setting off home on a road that is removed in that moment**
  walks only its first step and looks for a new way from there, instead of
  walking on over the vanished road.
- **New deer and rabbits in a forest** appear by the wood the computer
  players' map last counted there, as in the original, not by the trees
  standing at that moment.
- **A captured military building flattens the ground around it** at once,
  as in the original, so settlers walking there move at the original's
  pace.
- **The attack menu opens with all soldiers in reach and strong units
  first**, every time, as in the original. The number on it follows the
  soldiers in reach at once; the "Can not attack this building!" line
  switches at most once a second of game time.
- **Graphics page:** in a window, RESOLUTION lists the first 25 of your
  display's sizes from 800 x 600 up (the smallest ones, as the original),
  each once.
- **Mission saves** keep only the values a script stores for its save (as
  the original); no shipped mission stores any, so a loaded mission's
  script starts from its own values, as in the original.
- **Your profile is safe when it cannot be read:** when the profile shared
  with the original is there but held by another program (the original, a
  cloud folder), the game starts with default settings and no longer writes
  them over your profile and campaign progress.
- **`<profile>.cfg.last` is your profile as the game found it at its start**,
  however many settings you change afterwards.
- A folder named `content` beside OpenS2X.exe no longer changes the game's
  rules and maps, and a game saved with other script files is refused
  instead of going on with other rules.
- **A settler who goes into another player's storehouse** beside one of his
  own player's is taken in by his own.

### Equal to the original, tick for tick

Measured on `MP_2P_Storm_Coast` unless named ([`docs/fidelity.md`](docs/fidelity.md)),
first tick of a difference after the equal ones; before, in brackets:

- The war (`MP_4P_Fight`, three Hard computer players): **equal in every
  compared tick to 40,000**, settlers, buildings and the random generator
  (before: 29,299, 29,699 and 29,445).
- Two players, the Weak computer player: the random generator equal up to
  tick 65,989 (before: 63,126).
- Two players, the Strong computer player: the generator to 59,888, settlers
  to 59,899, buildings to 61,799 (before: 58,274, 58,399, 58,399).
- The catapult game (`MP_6P_the_others`, five Strong computer players):
  generator 31,360, buildings 31,429, settlers 31,339 (before: 23,145,
  23,649, 21,629).
- Paradise Island (`MP_6P_Paradise_Island`, ships and expeditions):
  generator 14,413, buildings 14,739, settlers 14,209 (before: 4,675, 5,039,
  4,679).
- New: the four-player game with two Normal and one Hard computer player
  (`MP_4P_Fight`): generator 31,930, buildings 32,949, settlers 31,189
  (first measured at 6,237, 6,139 and 5,619).
- New: campaign mission 1 and tutorial lesson 1, started from their menus
  with nobody giving a command, equal in every compared tick (to 15,000 and
  10,000).
- Unchanged: the one-player game and the Weak game's settlers and buildings
  (every compared tick to 30,000 and 40,000), and the africans and chinese
  games (to 20,000).

### For projects built on OpenS2X: breaking changes

- **The drawing hooks are smaller extension points** (the replacement of
  each is in docs/breaking.txt): `RenderOptions::air` and its type `Air`,
  `RenderOptions::shore_foam` (`ShoreFoam`) and
  `RenderOptions::ambient_occlusion` (now a component on `MapCamera`) are
  gone; `Extensions::building_looks`,
  `Extensions::tree_looks`, `object_looks` and `figure_looks` are one list,
  `Extensions::models`, and their switches one, `--replace-model`;
  `s2-viewer`'s development switches `--air`, `--look-study` and
  `--ground-study` are gone. New fields: `models`,
  `surface_pipeline`, `day_light` (`Extensions`), `water_mirror`
  (`RenderOptions`).
- `SavedSettler` has a new field `rest_count`, `SavedComputer` a field
  `streets`, `Restore` and `RestoreReport` a field `workers_resting`.
- The save reader's and the restore's structs (`SaveGame`, `SavedPlayer`,
  `SavedBuilding`, `SavedFlag`, `SavedSettler`, `Restore`, `RestoreReport`,
  `RestoredBuilding`, `RestoredWare`, `RestoredWaiting`) have new fields
  (FMT-SAV-6; the list is in docs/breaking.txt). After `World::restore` the
  world's tick is the saved one + 1.
- `glb::Glb` has a new field `skins`, `glb::Node` one `skin`,
  `glb::Primitive` one `joints`; a figure without a `Stand` clip plays its
  `idle` one.
- A `content` folder beside the program is taken only by a project's
  program (`Extensions::project_name` set); `--content <dir>` as before. A
  save's mark also lists the `.lua` files of the content set and the asset
  folders, so a project with such files cannot load its older games.
- `s2_ai::view::ThinkView::issue` takes the stored route costs too
  (`&mut RouteStore`), so that a road the think itself builds is followed by
  the costs it asks for next.
- The world's snapshot version is 107 (0.16.0: 105). Saves of 0.16.0 load.
- The game is the original's rules and nothing beside them, so the rules made
  for projects are gone, each with its buttons, pictures and textures
  (`docs/breaking.txt` names every function and type):
  - deepened mines (`reborn.bp_setDeepening`, `bp_addDeepeningCost`, ...);
  - paved roads (`reborn.cfg_setPaving`, `Command::PaveRoad`, `StreetLook`,
    ...);
  - recipes a player chooses, group goods and a kept stock in recipes
    (`reborn.bp_addRecipe`, `bp_addRecipeInput`, ...);
  - the computer players' use of them (`reborn.ai_setDeepen`, `ai_setPaving`,
    ...);
  - their messages (`Extensions::messages`, `ProjectEvent`) and button
    pictures (`Extensions::button_pictures`).
- A project that uses them stays at 0.16.0 or moves to what is below. An
  overlay that calls a `reborn` function that is gone stops the load with an
  error naming it. Such a project's saves are refused; every other save loads
  as before.
- New, for projects: a workshop or a mine can be given a next type with the
  original's own `mi_addBuildingUpgrade` (`BuildingType::upgrade_to`), and its
  player upgrades it as a military building (`World::upgrade_target`,
  `Command::UpgradeBuilding`; docs/extending.md, "Upgrading a building"). No
  building of the original's is changed by it.

### For developers

- `s2-app trace --original-save FILE.sav TICKS`: a trace from a save of the
  original, its computer players taken over, to compare with a recording
  of the original loading it.
- `s2-app fidelity` has a new pair: the four-player game (`MP_4P_Fight`, two
  Normal computer players and one Hard, E-trace-044), keys `fight4-100000-*`.
- `s2-app trace --mission N TICKS` and `--lesson N TICKS`: a campaign
  mission or tutorial lesson as its menu starts it, its script running.
  `s2-app fidelity` has two new pairs with them: campaign mission 1
  (E-trace-045, keys `mission1-15000-*`) and tutorial lesson 1 (E-trace-048,
  `lesson1-10000-*`).
- **0.16.0's notes missed two breaking changes** (they said "three places"
  and listed four): `s2_viewer::Extensions` has a new field `content` (a
  struct literal of it needs it or `..Default::default()`), and
  `s2_assets::GameDir::from_env` reads `S2_CONTENT_DIR` as well: when it is
  set, the game folder is that content set laid over the install (or the set
  alone without `S2_GAME_DIR`), and a missing folder is an error.
- The save reader keeps a worker's rest count and the computer players'
  road parts (`SavedSettler::rest_count`, `SavedComputer::streets`;
  docs/breaking.txt).
- FMT-SAV-6: the first ticks after the load of an original save. The Fight
  autosave of 2026-11-01 draws as the original for 487 ticks after the load
  (E-trace-047; before, the first tick already differed).
- The safety net's scripts take `S2_CONTENT_DIR` off; `s2-app` names the
  content set it runs with. `scripts/changelog.py --check` wants every line
  of docs/breaking.txt in the release's section (`--check unreleased X.Y.Z`).
- Snapshot formats 106 (`World::respawn_wood`, ECO-FOOD-5.15 T69: a game of
  format 105 builds the map at its first respawn check after the load) and
  107 (the stored costs of the land and all-roads networks).
- For projects: the drawing hooks were replaced by smaller extension points;
  see docs/extending.md and docs/breaking.txt.
- `s2-app fidelity` has a new pair: the war (`MP_4P_Fight`, three Hard
  computer players, E-trace-019), keys `war-40000-*`.
- `RouteStore::follow`, `World::ware_renumberings` (docs/breaking.txt).
- The house style is written down (`docs/STYLE.md`), with lint settings for
  every crate and a check that keeps the comments to it. `CONTRIBUTING.md` has a
  map from the specs to the code, and `docs/architecture.md` describes the
  program as it is.
- The code's comments no longer carry commit hashes, dates, evidence ids,
  finding numbers or answered questions, many open with a plain sentence, and
  tests are named for what they check. Nothing the program does changed.
- The simulation's transport, settlers and production modules are split into
  files by what they do, and the steps of a carrier, a settler and a worker are
  one function each. `grid::direction` names the six directions, and those
  modules' public items are all documented. Nothing the program does changed.
- The code around saves, fights and ships is split the same way: the reader of
  the original's saves (`s2_assets::sav`), the rules crate, `World::restore`, the
  steps of attackers and defenders, ships, harbours, settler requests and ware
  orders. `s2_assets::sav::state` and `step` name the states of a saved settler,
  and `docs/snapshot.md` opens with how a save is written. Every public path is
  as it was. Nothing the program does changed.

## OpenS2X 0.16.0 (2026-11-30)

A release of safer files, closer play and two new things for projects: the
air (hook W35) and a content set of a project's own. It breaks a project
built on the crates in three places ("For projects built on OpenS2X:
breaking changes", below); saves of 0.16.0 do not load in 0.15.1.

### What is new

- **Your profile and campaign progress are safer:** the profile file
  (shared with the original game), the settings and the saves are written
  whole or not at all, so a crash or power cut while saving can no longer
  cut them short. A profile file the game cannot read is left as it is
  instead of being replaced by the default settings, and every change keeps
  the previous good profile as `<profile>.cfg.last`.
- **A damaged save now shows a message instead of closing the game:** a
  save file that is damaged, or does not fit together, is checked before
  it is played and refused with "SAVE NOT LOADED" and the reason.
- **A save no longer holds the folders of your PC:** it keeps its map's
  name only, so a save you share does not carry your user name. A save is
  loaded only with one of the game's own maps, and one whose map has
  changed size since is refused with a message instead of closing the game.
- **Mission scripts run sealed off:** a campaign or tutorial map's script
  can no longer read files or make code from text, and a script that never
  ends is stopped with a message instead of hanging the game.
- **A command for a player who is not in the game** (from a project's
  computer player or a mod) is refused instead of closing the game.
- **A save changed on the disk is noticed:** saves now carry a checksum, so
  a save damaged by the disk is refused with a message instead of going on
  as a different game. A save that loads into a game other than the one
  saved is shown with a message too. Older saves load as before.
- **A map file of no fields** (width or height 0) is refused when read
  instead of closing the game.
- **The log of the game before is kept:** starting the game moves the last
  run's `log.txt` to `log.prev.txt`, so a crash's note is still there when
  you start the game again.
- **The game starts from a set of a project's own:** a `content` folder
  beside the program (or `--content <dir>`) laid out like the install. With
  no install of the original the game no longer asks for one: it opens at
  the main menu and lists the set's maps in Select Map, from any folder of
  the set. Every file the set lacks gets a plain stand-in (a plain colour
  for an interface sheet, our own pixel font for a font) and one line in
  the log, and the log lists them all at the end of the start. The
  repository has a test set of our own, made by code
  (`tests/fixtures/content-test`). A game on such a set still needs the
  original's rules (docs/extending.md, "A set of the project's own").
- **Computer players build their roads at the original's pace:** a road
  whose target flag moves, a second road the planner refuses and a site
  placed a moment before the tear-down round no longer make them a few
  rounds early or late.
- **Planks after a cut road** go to the sites that have waited longest, as
  before the cut, instead of to a site that has just asked again.
- **After a road is split,** a carrier no longer carries a ware towards a
  half that has no carrier yet; the ware takes another way.
- **A builder whose site is torn down while he leaves the warehouse** goes
  on to the warehouse's flag first and turns back there.
- **The soldier (or worker) a castle sends to a harbour** pauses on the
  castle's flag for three ticks before walking on.
- **A workshop switched off while its worker waits for wares** starts again
  one tick sooner when switched back on.
- **A computer player's catapult** whose site cannot be reached now tries
  another place instead of failing on the same spot again and again.
- **Gold coins go where the original sends them:** a building waiting for
  several coins collects its claim once for each coin it waits for, so the
  big buildings near the enemy are served first. A building that was
  upgraded forgets the coins it had asked for and asks again for as many as
  its new size holds.
- **Hunted rabbits and deer** that a hunter's hut lets go (the hut torn
  down) wait as long as they had already waited before wandering off, as
  in the original.
- **Carriers:** a carrier whose new road is cut while he walks to it stops
  at the first flag on his way, also one set after the cut; a carrier
  standing on his own road walks straight to his resting place on it
  instead of going round by a flag.
- **Builders of the other tribes:** a chinese builder who already stands on
  the far point of his waiting walk takes the same tick for it as the
  original; a builder whose site goes just as he gets back to its flag
  stands one tick longer before walking home.
- **The africans and the chinese** now play exactly as in the original for
  the first 20,000 ticks (about 33 minutes) of a two-player game with a
  Strong computer player; Paradise Island, with ships between six players,
  is now compared too (docs/fidelity.md).
- **A grain field left by a farm torn down while it was being sown** withers
  after a while instead of blocking its field for good.
- **Fishermen** whose flag is busy no longer wait on the shore: they walk
  back at once and find a place on the way.
- **Settlers on their way home** whose road ends without a way on walk
  straight towards the nearest flag of a warehouse instead of wandering off;
  so do carriers whose road was removed.
- **A donkey whose road gets a new flag** walks home, and a new donkey is
  sent when a half needs one, as in the original.
- **Settlers coming out of a warehouse that is lost** walk to its flag first
  and go home from there; a worker on his way to a building that is lost
  walks on to the next flag first.
- **Ships:** a harbour's expedition and its transfers call their ship
  separately, so an expedition no longer stops a ship from being called for
  goods, and the other way round.

### Equal to the original, tick for tick

The four-player war (`MP_4P_Fight`): generator 29,445, buildings 29,699, settlers 29,299
(before: 26,131, 26,589 and 25,289). The Strong computer player's generator
58,274, settlers 58,399 and buildings 58,399 (before: 58,114 and 58,199 for the first two). The rest unchanged
(`docs/fidelity.md`).

### For projects built on OpenS2X

- **The air (hook W35):** fog by distance and height, mist that lies in low
  ground and over water, the sun's shafts, hours and weather of the
  project's own, cloud shadows moving over the land, lights at night with
  bloom, and a quality setting; all off by default (`RenderOptions::air`,
  docs/extending.md "The air"). `--air` shows four made-up settings with
  the present models (a development switch, not a look for the original).

### For projects built on OpenS2X: breaking changes

- `s2_sim::Rejection` has a new variant `NotAPlayer`; a `match` on it needs
  the arm. The snapshot format is 105 (the new result): saves of 0.15.1
  load in this version.
- Saves are save format 3: they end with a CRC-32 of their bytes
  (`s2_ai::save::crc32`); a tool that edits a save must write it again.
  Saves of this version do not load in 0.15.1.
- `RenderOptions` has a new field `air`; a struct literal of it needs it or
  `..Default::default()`. The snapshot format is 104 (101: a ship's
  expedition call is kept apart from its transfer call; 102: a walk's stop
  at the next flag; 103, 104: an animal's one counter while hunted and
  walking): saves of 0.15.1 load in this version.
- `s2_sim::AnimalState::Hunted` holds the animal's `counter` and `Walking`
  its `ticket` (ECO-FOOD-5.7); a pattern or literal of them needs the new
  field. The headless tool's game snapshot is version 15 (`--tribes`).

### For developers

- A world read from a snapshot is checked before it is played
  (`crates/sim/src/validate.rs`) and refused with a `SnapError` when it does
  not hang together; `s2_ai::save::read_tried` also plays a copy 50 ticks.
  A new mutation test of our saves, `cargo test -p s2-ai --test save_fuzz`.
- `s2-app trace` and the other game commands take `--tribes 0,1` (a tribe
  per slot); `s2-app trace-diff --fine-slack N` pairs settler rows whose
  fine positions differ by at most N thousandths. `s2-app fidelity` has
  three new pairs: the africans, the chinese and Paradise Island.
- Tests that need the game's files report themselves skipped
  (`s2_assets::skip_test!`, `S2_SKIP_LOG`), and CI's summary counts them
  apart from the passed ones (`scripts/test-report.py`). A weekly job runs
  them with the install, `--ignored` included, on the self-hosted runner.
  The weekly cross-platform hashes also run the shipped `-gnu` program on
  Windows and a 200 000-tick game.
- A golden change's commit must name a rule the specs define (looked up in
  `specs/`); `spec-coverage.py --check` refuses tags naming ids no spec
  defines; `golden-images.sh` fails when the stored pictures are not the
  blessed set.
- Game-state floats are stored through `s2_sim::float::Bits` (every NaN one
  bit pattern); `f32::to_bits` is refused in `crates/sim`. The duel round's
  hit test is one function (`military::duel_hit`).
- The long soak's ware count holds again: goods lost with a removed harbour
  (cargo for it aboard ships, its expedition goods) and a ship's cargo
  whose destination cannot be reached are booked as used up in the ware
  ledger. The 200 000-tick Storm Coast soak had broken the `wares`
  invariant since 0.15.1 at least; no game changed.

## OpenS2X 0.15.1 (2026-11-27)

0.15.0 was made on 26 November and never published: its 30-minute test game
met the PC's Windows licence check twice, a pause that is Windows', not the
game's. 0.15.1 is 0.15.0 and everything made after it; what 0.15.0 brings is
listed under it below, so a reader of 0.14.1 finds both here.

### What is new

- **Full screen and window sizes:** the Graphics settings page now switches
  the game between full screen (a borderless window over the whole monitor;
  the monitor's own resolution is never changed) and a window of one of the
  monitor's sizes, at once; the choice is kept for the next start.
- **A harbour's ship is called again after it has delivered:** a single ship
  now keeps serving the transfers between two harbours, one load after
  another, instead of lying at the destination after unloading while the
  next goods wait.
- **Building windows show the building where it stands:** the portrait in a
  production, site or military window is now a small view of the world at
  the building (its ground, roads, neighbours and settlers, as they were
  when the window opened), not the type's icon.
- **The build menu, the attack menu and the ship window** have the
  original's own panels and sizes (the build menu on the settings' tabbed
  panel, 376 x 464; the attack menu 480 x 224; the ship window 376 x 464).
- **A geologist's find names him as the game's text table does:** "Iron ore
  found! (Geologist)", also in other languages.
- **The tutorial's red hint** now goes away after 5 seconds with the refusal
  sound, and a refused command in a free game or mission no longer shows a
  dark bar with red text: as in the original, only the refusal sound plays.
- **A carrier cut off from his road** goes for a ware waiting at its flags as
  soon as a way exists, instead of first walking to the middle of his road.
- **Waterways joined only by other waterways get their boat carrier:** a
  boat carrier now comes over roads and waterways alike, so a chain of
  waterways (over a rock in a lake, for example) carries goods.
- **Smoother on a big map:** drawing a frame costs about half as much as
  before (on the benchmark's late game the median frame takes 5.0 ms instead
  of 9.4), so a busy late game has more room before it drops below the
  display's rate. The pictures are the same.
- **A short pause now and then remains, and it is Windows':** about once an
  hour, when Windows checks the PC's app licences (every 15 minutes, a pause
  at about one check in four), the game can stop for up to a few tenths of a
  second. With our drawing made lighter it still comes, only in another part
  of the frame, so it is not the game's work; we have no way to take it away.
- **Long games stay lighter:** after about two hours of a four-player game a
  game tick takes about 40 % less time and a frame about a fifth less (median
  24 ms instead of 30 ms on this PC); the game plays exactly as before.

### Equal to the original, tick for tick

Unchanged since 0.15.0 (`docs/fidelity.md`): the Weak computer player's
random numbers to tick 63,126 (105 minutes), the four-player war's generator
26,131, settlers 25,289 and buildings 26,589 (42 minutes), Weak to 40,000,
one player to 30,000, Strong generator 58,114. The game's faster tick and
frame play exactly the same game, checked tick by tick.

### For developers

- `crates/viewer/src/render/instances.rs`: Bevy's GPU preprocessing is off in
  every render phase. Bevy's switch for it alone drew nearly nothing: the phases
  follow the device's support level, which the plugin now sets to none
  (`docs/test-coverage.md`, "The long play").
- `scripts/long-play.sh --check`: a frame over 100 ms that begins 0.2 to
  1.0 s after a start of Windows' licence service (ClipSVC) is listed as the
  PC's licence check and no longer fails the run; a run whose licence events
  could not be read fails (`scripts/licence-events.ps1`, `--self-test`).

### For projects built on OpenS2X: breaking changes

- None in the public API. The snapshot format is 100, as in 0.15.0 (99 in
  0.14.1): saves of 0.15.0 and of this version load in each other.

## OpenS2X 0.15.0 (2026-11-26)

What you notice in the game first, then the numbers against the original, then
what is for projects built on OpenS2X.

### What is new

- **The leveller walks** from field to field around his building site instead
  of jumping to the next field he levels.
- **Geologists and scouts** whose road is cut while they walk to their flag go
  home from the flag where the walk ended, instead of standing there waiting.
- **The tutorial** moves on only after a click on the one control the original
  highlights for the step (calling the geologist from the flag menu, the
  bar's own buttons). A key such as SPACE still does its job but no longer
  counts as the click. In the first lesson, "select the flag" waits for the
  highlighted Create Flag button of the small flag menu; any other click shows
  "Click the highlighted button to continue!".
- **Typed text:** the euro sign, curly quotes, long dashes and the other signs
  of the game's character set show in the chat line and a ship's name. As in
  the original, `<` can no longer be typed, and a letter outside the Western
  character set shows as `?`.
- **Trees after loading a game** no longer all lie pointed the same way: a tree
  that was falling or lying at the save stands upright again; one its
  woodcutter is still cutting falls again, sideways to him, and one being
  cleared away stays upright until it vanishes.
- **Building sites in a loaded save of the original** go on from the exact point
  the save holds and are finished at the tick the original finishes them (they
  were one tick early).
- **Building windows:** the productivity and construction gauges are the game's
  own art, with the percent centred on them.
- **Attack dialog:** the slider's left end means one soldier and its right end
  all of them, the number in between rounds to the nearest (halves up), and the
  four count buttons set a quarter, a half, three quarters and all.
- **Select Map:** each row sits on the game's brown bar, which turns blue under
  the pointer; names are tan for multiplayer maps and pale for single-player
  ones, in the original's order (Black Hole now comes before Death Valley), and
  the chosen map is no longer drawn in yellow.
- **No hitch when a new piece of music starts:** a track's file is read beside
  the game, so its first start no longer holds a frame (84 ms in a long game).
- **A switched-off forester** stops planting once his current search for a spot
  ends without one; before, he went on planting while his hut was off.
- **Harbours and ships:** a harbour that supplies another one orders one ware
  more when a ware on its way is only being stored there, and no longer asks for
  a second builder (or soldier, or any settler) while the first is still
  walking. For a sea transport a harbour calls the ship already lying at it or
  sailing to it, or else the free ship nearest its first docking place. An expedition calls its
  ship one round (about 10 seconds) after its last materials are set aside; when
  its builder comes from the harbour's stock the harbour waits one round more
  and calls off a builder already asked for, so fewer spare builders walk to it.
- **Computer players** choose which enemy building to attack as the original
  does: they weigh a place by the enemy's strength there plus their own, not the
  enemy's twice, so they attack other buildings than before. They count a
  building's soldiers on their way in, and plan again for land they lost.
- **The rest, checked against the original:** a building under attack sends no
  attackers; soldiers meeting on the field pair in the order the interceptors
  went out; an interceptor waiting outside keeps his building from being taken;
  a fallen soldier's skeleton belongs to the field nearest to it; a settler
  walking home over a road removed as he steps on its end flag walks straight
  on; wares marked "out" leave warehouses in the order they were built; an order
  from a building with no share in a ware's distribution table waits; an animal
  placed mid-walk by a map or save counts from the start time the file holds.
  Unchanged, as checked: a hunted animal starts to die when the spear action
  starts; the catapult finishes a search it began when switched off; a letter
  the font has no picture for leaves no gap; a harbour torn down takes its
  expedition goods with it.
- **Saves:** the format is now 100 (the interceptors' order). Saves of earlier
  versions load as before; interceptors out at the save keep the old order
  among themselves.

### Equal to the original, tick for tick

(`docs/fidelity.md`; "equal up to" means the first difference comes next.)

- **Weak computer player, long game:** the random numbers to tick 63,126
  (105 minutes; 60,837 in 0.14.1).
- **Four-player war** (`MP_4P_Fight`, three Strong computer players): generator
  26,131, settlers 25,289, buildings 26,589 (42 minutes; 29 and 31 in 0.14.1).
- Every other compared pair is unchanged: Weak to 40,000, one player to 30,000,
  Strong generator 58,114.

### For developers

- The long play's log cuts a slow frame's render work into steps with CPU time,
  page faults and working set; `PROBE_WINDOW=1` opens a small window beside the
  game to show whether the graphics stack stalled for everyone; an
  investigation build (`--features frame-trace`) logs the long systems and wgpu
  calls (`docs/test-coverage.md`, "The long play").
- In a game the viewer plays ahead (`--scene`, `--run`), a felled tree lies the
  way it fell instead of always pointing the same way.
- Development notes: `--look-study` (with `origtoy` and `cel2`) is a switch for
  studying other looks of the picture; not a feature, off by default.

### For projects built on OpenS2X: breaking changes

- None in the public API. The snapshot format is 100 (99 in 0.14.1); a save of
  this version does not load in 0.14.1, saves of earlier versions load here.
  `AI-MIL-5.2` changes which buildings computer players attack, so a game
  with them plays out differently from 0.14.1 on the same seed.

## OpenS2X 0.14.1 (2026-11-23)

0.14.0 with the later rules of the day. 0.14.0 was made but not published:
its 30-minute test game had one frame of 157 ms. That was the PC's, not the
game's: Windows' licence service started in the same second and stalled the
drawing, as a second test game showed (a stall of the same kind, 0.26 s after
the same service started, with nothing of ours running; a third game with a
heavy foreign load beside it had no slow frame). What 0.14.0 brings, among it
the hook for a project's own figure, is listed under it below.

### What is new

- **The long two-player games** stay equal to the original's for longer: the
  Weak computer player's random numbers for 101 minutes (99 in 0.14.0), the
  Strong game for 96 minutes (90). The computer player's locksmith makes the
  tool the original picks when several are missing; a harbour that supplies
  another island orders what that island needs at the moment, does its work
  in its own building's turn, and keeps what it owes overseas instead of
  handing it to a building site next door.
- **The four-player war** follows the original a little further (its
  settlers for 29 minutes, its buildings for 31): a computer player's building lost with its
  land leaves its place in the plan, so the replacement goes where the
  original puts it; a computer player in the Normal and Aggressive modes asks
  for as many soldiers as the original does, a few fewer than before.
- **For developers:** the long play (`scripts/long-play.sh`) records the PC's
  load beside the frames (`scripts/pc-load.ps1`) and Windows' own log, and its
  check names a licence-service start in the 3 seconds before a frame over
  100 ms; the viewer's log gets the wall clock of its start and a line when
  the palette buffer grows. The limits are unchanged.

### For projects built on OpenS2X: breaking changes

- None since 0.14.0. From 0.14.0, which was not published: `s2_viewer::Extensions`
  has a new field `figure_looks` (hook W30d); a struct literal without
  `..Default::default()` needs `figure_looks: Vec::new()`. New
  `s2_viewer::FigureLook` and `FIGURE_FAR_BELOW`. Without a look every settler
  is drawn as before.

## OpenS2X 0.14.0 (2026-11-23)

The road carriers can be drawn with a project's own figure, the long
two-player games play on tick for tick alike with the original for 99
minutes (Weak; 94 in 0.13.0) and 90 minutes (Strong; 89), and the
four-player war for its first 29 minutes (27). The game's rules change only
where the original's own play showed a difference.

### What is new

- **A figure's own model, a trial** (for projects built on OpenS2X): the road
  carriers can be drawn as a figure of the project's own, a binary glTF model
  (`.glb`) of rigid parts that turn at their joints, with motions of its own
  and a lighter version for the far zooms. The game picks the figure's motion
  as it picks the original's (standing or walking, with a ware or without,
  taking it up, putting it down); the walk follows the ground the carrier
  covers, so his feet do not slide on a slope or on a slow walk; the ware
  hangs at the figure's hand, and the tunic takes the owner's colour. Where
  he stands, turns and steps aside stays the game's. What the file must hold:
  docs/extending.md, "A figure's own model". The viewer's `--figure-model`
  shows it without a project.
- **The four-player war** follows the original for its first 28 minutes (27
  in 0.13.0): buildings farther than twelve fields from an attacked one send
  fewer soldiers out to meet the attackers, as in the original.
- **The Strong computer player's long game** stays equal to the original's
  for 90 minutes (89): a ware lying free at a flag goes to the building that
  ordered it at once when no storehouse holds that good, without asking the
  route's cost.
- **Ships:** a ware that must go overseas picks its harbour by the same road
  costs the original remembers (the Weak game's random numbers equal for a
  further 259 ticks); a ship with nothing to do lies at its harbour until it
  is needed, and makes room when another ship comes to unload or to load
  there, as the original's ships do.
- **The Weak computer player's long game**: its random numbers stay equal to
  the original's for 99 minutes (94): an upgraded building orders its
  materials one tick sooner, and a mine whose ore field another mine emptied
  looks for a new field at its next try, as in the original.
- **The Strong game recorded densely** is now equal to the original
  throughout its 33 minutes: a worker held before his full flag shows his
  walk again in the tick his ware is let on.
- **The four-player war**: a computer player's torn-down building takes its
  own orders for goods with it; an attacker takes a waiting interceptor of
  another building that defends his target.
- **Harbours** work on the original's beat: a new harbour's first pass is a
  full pass after it is finished, a harbour asks overseas only for what it
  does not hold, and a ship it calls is loaded in a later pass with what the
  other island still needs then. Saves from 0.13.0 load as before.
- **The four-player war** follows the original for 29 minutes now: an
  attacker never waits on a field an interceptor was sent to meet him on;
  an interceptor walks first to that field and takes up his fight there a
  little later, and one whose duel has just ended can be taken by the next
  attacker at once; duels at a building that is taken over go on. A builder
  whose site is lost while he walks to a work position starts home a tick
  later.
- **Harbours:** a settler needed overseas is asked for over the roads that
  have a carrier, as wares are (the Strong game's random numbers equal for a
  further 104 ticks).
- **For developers:** the viewer's `--shot-frames N` saves a shot as N frames
  in a row, each a 60th of a second of game time (for motion strips).

### For projects built on OpenS2X: breaking changes

- `s2_viewer::Extensions` has a new field `figure_looks` (hook W30d); a
  struct literal without `..Default::default()` needs `figure_looks:
  Vec::new()`. New `s2_viewer::FigureLook` and `FIGURE_FAR_BELOW`. Without a
  look every settler is drawn as before.

## OpenS2X 0.13.0 (2026-11-22)

A map's own objects can be drawn with a project's models, the long
two-player game plays on tick for tick alike with the original for 94 minutes
(87 in 0.12.3), and the four-player war for its first 27 minutes (22). The
game's rules change only where the original's own play showed a difference.

### What is new

- **A map object's own model** (for projects built on OpenS2X): the
  stonemason's stone piles, the grain fields, the map's decorations (the small
  ones and the large rocks) and the geologists' signs can be drawn with binary
  glTF models (`.glb`) in place of the original's, each kind by its name in the
  rules. Each one stands where and as the original's would, turned and sized
  as the game does it; a stone pile shows a model of its own for each number
  of stones left and changes as the stonemason takes them, a field grows from
  sowing to harvest, and all of them cast and catch shadows and take the day's
  and the night's light. A look changes only the picture: a rock still blocks
  its field, a decoration under a new road still goes. A model file the
  game cannot read stops it at the start with the file's name. What the files
  must hold: docs/extending.md, "A map object's own model". The viewer's
  `--object-model` shows them without a project.
- **For developers:** the viewer's `--ground-study` draws the ground cut into
  flat facets in the colours of a project's palette file, for pictures that
  help decide whether a ground hook is wanted. It is not a hook and changes
  nothing when it is not given. Its second round adds `ragged` (the terrain
  kinds meet in an irregular line of whole facets), `ragged-flat` and `calm`
  (no facets on the ground, for comparison), colours of its own for rock,
  snow and meadow, and see-through water over the ground. Its third round
  adds `hybrid` (the soft colours of `calm` with each facet lit on its own)
  and `hybrid-crisp` (as `hybrid`, but meadow, sand, rock, snow, earth and
  lava meet in a line of whole facets), with deeper, greener water and a thin
  pale line where it meets the land.
- **The war after the first capture follows the original further:** the
  four-player war recorded in the original now plays tick for tick alike for
  its first 27 minutes of game time (22 in 0.12.3). Workers and soldiers of
  land that is lost go home as the original's do (a worker on his way back
  from a tree walks on to his flag first, a soldier still walking out of the
  storehouse walks on to its flag first), a carrier whose road goes stops on
  the field he has just reached, settlers on a flag with no road home walk
  over open ground to the nearest storehouse's roads instead of wandering,
  and the computer player counts a building's soldiers who are out or just
  stepping in when it decides on an attack. A ware lost on the way keeps its
  place in the line of orders instead of going to the front, a settler's first
  step is as quick as the ground was when he set off, and two duels fought at
  the same moment take their turns in the order they began.
- **Woodcutters, stonemasons, foresters and hunters** reach their tree, stone
  or animal as the ground is when each step begins: a building site levelled
  next to them while they walk changes their pace as it does in the original.
  The long two-player game's random numbers stay equal to the original's for
  94 minutes (87).
- **A founded harbour:** the ship that founded it sails home three ticks after
  the founding (not about ten seconds later), the new harbour's site needs no
  levelling, and its builder walks from the site to its flag before he
  starts. A builder sent for an expedition walks out to the storehouse's
  flag and from there to the harbour, where he is kept for the expedition at
  once. A fisherman whose fishing ground another fisherman has emptied catches
  his fish without taking one from the water next to him, and the computer
  player gives a new quarry or mine to its oldest waiting need. The Strong
  computer player's long game stays equal to the original's for 89 minutes.
- **Project models:** the faces of a project's buildings, trees and map
  objects that the sun only grazes no longer show fine shadow stripes.

### For projects built on OpenS2X: breaking changes

- `s2_viewer::Extensions` has a new field `object_looks` (hook W30c); a struct
  literal without `..Default::default()` needs it (`Vec::new()`: as before).
  Without a look every map object is drawn as before: the golden pictures and
  state hashes are unchanged.
- `s2_sim::Command` has a new variant `PlanHarbour { player, ship, records }`
  (the computer player's founding), and `s2_sim::Work::Approach` and
  `Work::Return` a new field `walk`: an exhaustive match or a struct literal
  needs them. `s2_sim::AttackRecord` has a new field `paired` and
  `s2_sim::movement::Walker` a new field `first_heights`: a struct literal needs them
  (`0`, `None`). The world snapshot is format 96 (92: a worker's fine walk,
  93: the new command, 94: a walk's first step, 95: an expedition builder's
  home, 96: the order of the duels); every older save of ours loads.

## OpenS2X 0.12.3 (2026-11-20)

0.12.2 with one fix, and trees for projects. 0.12.2 was made but not
published: its 30-minute test game had one frame of a tenth of a second, the
moment its game first showed a well's building site. A project built on
OpenS2X can now also draw trees with models of its own. The game plays
exactly as in 0.12.2; what 0.12.2 brings is listed under it below.

### Fixed

- **A short hitch the first time something appears.** The picture could stop
  for up to a tenth of a second when a game first showed a kind of building,
  site, ware or figure, while its model was read and sent to the graphics
  card. A game now reads every model its tribes can show while its loading
  picture is up. For developers: the long play's log names every model read
  after the start, and beside a slow frame the ones read just before it.

### What is new

- **A tree's own model** (for projects built on OpenS2X): a tree kind can be
  drawn with a binary glTF model (`.glb`) in place of the original's. A wood of
  them stands exactly where and how the original's would, each tree turned and
  sized as the game turns and sizes its trees; they grow, sway in the wind with
  their faces kept flat, fall when felled and sink into the ground, cast and
  catch shadows and take the day's and the night's light. A lighter version of
  each model is drawn while a tree is small on the screen, at a size the project
  chooses. Young trees can grow slimmer than the original's, which spread their
  full crown at a third of their height. What a tree's model must hold:
  docs/extending.md, "A tree's own model". The viewer's `--tree-model` shows
  them without a project.
- **A building's own model at night** is now darkened as the original's houses
  are; by day it looks as before.
- **For developers:** the viewer's `--until-falling` catches a tree while it
  falls (pictures), and `scripts/long-play.sh` can play another map with extra
  viewer arguments (`LONG_PLAY_MAP`, `LONG_PLAY_ARGS`, `LONG_PLAY_OUT`). The
  long play now holds the display on and wakes it first: with the display
  turned off by the power plan every frame waited a quarter of a second.

### For projects built on OpenS2X: breaking changes

- `s2_viewer::Extensions` has a new field `tree_looks` (hook W30b); a struct
  literal without `..Default::default()` needs it (`Vec::new()`: as before).
  Without a look every tree is drawn as before: the golden pictures and state
  hashes are unchanged.
- A building drawn with a project's own model (`building_looks`) is darker at
  night than in 0.12.2 (by 0.533 at full night); by day it is unchanged.

## OpenS2X 0.12.2 (2026-11-19)

Battles and the Strong computer player's expeditions follow the original more
closely. The four-player war recorded in the original now plays tick for tick
alike for its first 22 minutes of game time (21 in 0.12.1, with fewer
differences after it); a Strong computer player's expedition ship founds its
harbour where it has landed.

### What is new

- **A soldier killed in a fight lies where he fell** for about three seconds
  of game time before he is gone, as every settler who dies (he vanished at
  once before).
- **Defenders come out when their attacker is there:** a soldier of the
  attacked building waits inside until his attacker stands at the door or has
  taken his place, then comes out; a soldier back from a fight is ready to
  fight again a moment after he has stepped in (at the headquarters, when he
  reaches its door), and so is one who has just walked in from a storehouse.
- **Taking a building:** the attacker who reaches the door of a building with
  no defenders left takes it a moment later, then walks in.
- **The Strong computer player's expeditions** found a harbour when the ship
  stands close enough to a free harbour place, as the ship window's "Construct
  harbor" button allows; before, the ship sailed on.
- **For developers:** `s2-app fidelity` counts the original recorder's
  one-tick lag in showing a settler's new animation, so the dense and the
  one-player recordings now equal ours to their ends; `s2-app trace-diff
  --view-lag` does the same for any pair.

### For projects built on OpenS2X: breaking changes

- `s2_sim::Settings` has a new field `skeleton_doodad` (the doodad a dying
  settler leaves, `cfg_setSettlerSkeletonDoodad`); a struct literal of it needs
  the field (`None`: no skeleton). Saves of 0.12.1 load in 0.12.2, not the
  other way round.
- `s2_ai::ships::sail_decision(vessel, can_found, pick)` takes the founding
  test's result (`World::can_found_harbour`) instead of the ship's position and
  a spot test.

## OpenS2X 0.12.1 (2026-11-19)

A project built on OpenS2X can now draw a building with a model of its own,
made in Blender and saved as glTF. The game plays exactly as in 0.12.0.

### What is new

- **A building's own model** (for projects built on OpenS2X): a building type
  can be drawn with a binary glTF model (`.glb`) in place of the original's
  model. It stands where the original's houses stand, in the game's sunlight
  and shadows, its faces flat as made, coloured from one palette picture and
  the shading painted into its corners; one part takes its owner's colour and
  its ground patch lies on the terrain and fades out at the edges. Its door
  opens and closes for the settlers who walk in and out, its working
  animation runs while it works, smoke rises from its chimney point, and it is
  built, burnt and torn down as any house. What the model must hold:
  docs/extending.md, "A building's own model". The viewer's
  `--building-model` shows one without a project.

### For projects built on OpenS2X: breaking changes

- `s2_viewer::Extensions` has a new field `building_looks` (hook W30); a struct
  literal without `..Default::default()` needs it (`Vec::new()`: as before).
  Without a look every building is drawn as before: the golden pictures and
  state hashes are unchanged.

## OpenS2X 0.12.0 (2026-11-17)

The computer players and the battles follow the original more closely. A
four-player war of three Strong computer players, recorded in the original,
now plays tick for tick alike for its first 21 minutes of game time (8 in
0.11.5); the long two-player games stay equal to the original's for 87
minutes (Weak) and 84 minutes (Strong).

### What is new

- **Soldiers who go out to attack stay their building's soldiers.** The
  building counts them while they are away and asks for no replacement; if
  it wants fewer soldiers meanwhile, it lets them go first, and they go to a
  storehouse when their fight is over. When a building is lost, its soldiers
  out fighting fight on.
- **Attacks as the original makes them:** a building far from the target
  (more than 12 fields) sends fewer soldiers; soldiers leave one at a time
  through their building's flag; the meeting places of attackers and
  defenders, who arrives when, and when the first blow falls follow the
  original.
- **The computer players** choose their military buildings, upgrades,
  attack targets and new production as the original does in many more
  cases: where to upgrade when a new military building finds no place, which
  building a need is tied to, which goods are short, which roads to build
  next, when a storehouse is worth it, and how many coins to order.
- **Settlers walking home** whose road is removed under them stop at the end
  of their step and choose a new way home at once, as in the original.

### For projects built on OpenS2X: breaking changes

- The world snapshot version is 85 (0.11.5: 82). Saves of earlier versions
  load; what an older game shows is listed in docs/snapshot.md (attackers
  out at the save go back on their building's list).
- `s2_sim::AttackStep` has two new steps, `Meeting` and `Arrived`;
  `World::garrison` lists a building's soldiers out on an attack, not
  present. The golden state hashes changed for the rules named in each
  commit.

## OpenS2X 0.11.5 (2026-11-17)

0.11.4 as published: the same program, with two of its documents worded for
readers outside the project. 0.11.3 and 0.11.4 were made but not published;
what they bring is listed under them below (the long-game slowdown fixed in
0.11.4).

### Fixed

- `docs/test-coverage.md` ("The long play") and the head of
  `scripts/long-play.sh` no longer use the project's internal finding
  numbers, and `scripts/release.sh` now runs the public check
  (`scripts/public-check.py`) over the whole tree before it makes a release.

## OpenS2X 0.11.4 (2026-11-17)

Long games stay smooth again: the slowdown after 15 to 30 minutes of a big
game, which every release since 0.9.3 had (the public 0.10.1 and 0.11.2
among them), is fixed. Two small hooks for projects.

### Fixed

- **Long games slowed down.** In a big game the picture grew slower and
  slower after 15 to 30 minutes of play, with more and more single frames
  of a tenth of a second or longer; the game itself kept its pace. Releases
  0.9.3 to 0.11.3 have it, the public 0.10.1 and 0.11.2 too. Measured on
  their downloads, 30 minutes of a four-player game from the start at
  2560 x 1440: 0.11.2 ran at 60 frames per second for 15 minutes, then at 39
  after 20 minutes and at 16 after 25, with 1 200 frames of a tenth of a
  second or longer; 0.10.1 at 60, then 43 after 20 minutes and 32 after 25,
  with 776 such frames. The cause: settlers that walk (or work)
  the same way share one animation, and each figure drawn in it kept a slot
  in the buffer of bone positions for as long as anyone at all still walked
  that way, which on a busy map is for good; the whole buffer goes to the
  graphics card every frame. Since 0.9.3 every settler figure has colours of
  its own, so every settler that ever walked took one more slot. Now a
  figure's slot is given back when it stops using the animation. In a
  30-minute test game the buffer stays at 6 MB (it reached 100 MB) and the
  frames at 16.6 ms (99 % within 21 ms), as before 0.9.3.

### What is new

- **The long play** is a step of the release checks: 30 minutes of a
  four-player game from the start, held to the refresh rate, which fails on
  a slowdown, a growing palette buffer or a broken rule
  (`scripts/long-play.sh`; docs/test-coverage.md, "The long play").
- New hook **W34**, off by default (docs/extending.md, "The pictures of the
  hooks' buttons"): a project's picture for the road menu's Pave button,
  `ButtonPictures::pave`.
- Hook **W25b** (docs/extending.md, "The computer players and a project's
  rules"): `reborn.ai_setDeepen(food, false)` makes a computer player tear
  down an exhausted mine it does not deepen in that run, as the original's
  rule does, instead of keeping it idle; and `reborn.ai_setRecipeRule` with a
  group good counts each member's stock above its kept stock
  (`reborn.cfg_setRecipeKeep`), what the warehouses would hand out.

### For projects built on OpenS2X: breaking changes

- `s2_viewer::ButtonPictures` has a new field `pave` (W34); a struct literal
  of it needs the field or `..Default::default()`. The default draws as
  before.
- `s2_rules::model::AiProjectRules` has a new field `deepen_tears_down`
  (W25b; default `false`, the mine kept as since 0.11.2); a struct literal
  needs it or `..Default::default()`. `s2_ai::project::mine_fate` takes a
  seventh value, `keep_waiting`. `reborn.ai_setRecipeRule` with a group good
  now counts each member above its kept stock, no longer the plain sum.
  Without `reborn.ai_set*` calls the computer players play as before: every
  golden state hash and the fidelity measure are unchanged.

## OpenS2X 0.11.3 (2026-11-17)

Ships carry what your islands lack; the pointer picks the field the original
picks; the end screen's Statistics button works; ambient occlusion and the
effects' own colours for projects.

### What is new

- **Ships supply your islands**, as in the original: a construction site or
  building whose roads reach no storehouse with the goods it needs (or no
  storehouse that can send a settler) is put on the list of the nearest
  harbour of yours on its island that has a ship of yours on its sea. That
  harbour asks your other harbours, which gather the goods and ship them
  over; once they are unloaded, the waiting buildings are served from the
  harbour. Before, ships carried goods only for expeditions.
- **The field under the pointer** is found as the original finds it: over
  the fields' own points, the first one hit along the line of sight in the
  order the original goes through the map's pieces on screen. On slopes and
  behind ridges a click now lands on the field the original would choose.
- **The end screen's Statistics button** opens the statistics window over the
  end screen, as in the original; its close button returns to the end
  screen.
- **A geologist's find** names the geologist in its message, as in the
  original: "Iron ore found! (Geologist)".
- **Under attack**: "Military building lost to enemy!" and "Territory lost
  to enemy!" no longer name a building (the original's do not); a building's
  window closes by itself when an enemy takes the building.
- **The end screen of a free game** no longer stops the game: the world goes
  on behind it, as in the original (after a defeat you watch the winner take
  your land), and the winner's row says VICTORY. On a defeat, CONTINUE keeps
  its label's colour and only its bar is darker.

### For projects built on OpenS2X: breaking changes

- **SHIP-4.1**: a harbour's need comes from the rule: `s2_sim::Order` and
  `s2_sim::Request` have a new field `harbour` (the harbour they are attached
  to); a struct literal needs it. `World::add_harbour_need` is gone (it stood
  in for the rule), and unloaded goods no longer lower the need: the orders
  they serve do. The world snapshot version is 82; saves of 0.6.0 on load.
  The golden state hashes changed in their world, wares, settlers and
  players parts only (the new field); no game plays differently where no
  harbour and ship are involved, and the fidelity measure is unchanged.
- New hook **W17b**, off by default (docs/extending.md): screen-space ambient
  occlusion on the map, `RenderOptions::ambient_occlusion`; a struct literal
  of `RenderOptions` needs it or `..Default::default()`. The terrain and object
  materials now draw a depth and normal prepass for any camera that asks for
  one.
- **W33**: a project's particle effects (`Extensions::effects`) are drawn in
  the effect file's own colours, as the collapse dust is (they were drawn
  white, showing the texture's own colour).

## OpenS2X 0.11.2 (2026-11-16)

Military buildings keep their distance as in the original; the coins
victory counts the coins your mints make; a leveller's and a forester's work
raises dust; the hooks a project asked for to finish its mods.

### What is new

- **The build menu** greys the barracks, guard house, watchtower and
  fortress where they would stand within four fields of another military
  building or construction site (yours or an enemy's, the headquarters
  included), with the tooltip "Too close to other military buildings", as in
  the original; the game refuses them there too. The lookout tower,
  workshops and storehouses are not affected. A building a mission forbids is
  greyed with "Building not allowed".
- **Collect 100 gold coins** (a free game's victory condition) counts the
  coins your team's mints have made since the start, as in the original:
  coins in the headquarters, from the start or from the cheat do not count,
  and coins you spend still count. The panel under the main bar shows your
  own count, "(n/100)".
- **Dust** rises around a leveller's shovel and a forester planting a tree,
  as in the original: once each time he starts that work, at his feet,
  fading a few seconds after he stops.
- **A ship waiting for orders** says which ship it is in its message: "Ship is
  awaiting orders (Aurora)".
- **Carriers and settlers when a building goes**, as in the original: a carrier
  carrying a ware into a building that is torn down meanwhile brings it back
  out and puts it down at the flag, where it is sent on (it was lost); a
  worker whose building is torn down while he carries his product loses it at
  once; a builder whose site goes while he walks back to its flag starts home
  a moment later.
- **Geologists and scouts** never pick the same spot as another one at work;
  one with no spot left goes home at once.
- **Statistics**: the goods curve counts what lies in your warehouses only
  (no longer the workshops' supplies).
- **Settlers stepping aside**: one walking past a standing settler steps aside
  alone; two meeting step aside to opposite sides, as in the original.
- **Your profile**: a first start uses `default01.cfg`, the original's own
  profile file, whatever other files the profiles folder holds; a profile an
  earlier version of OpenS2X chose stays.
- Nothing of the game's own checks writes your settings, profile or saves any
  more (our picture checks used to rewrite the profile with the same
  contents).

### For projects built on OpenS2X: breaking changes

- `s2_sim::Rejection` has a new variant `TooCloseToMilitary` (ECO-PLACE-6);
  `World::counts_as_military`, `World::military_near` and
  `s2_sim::MILITARY_CLEARANCE` are new. A project's player who placed
  military sites that close is now refused.
- `s2_sim::Message` has a new field `ship` (the ship a message names); a
  struct literal needs it.
- `s2-app profile-seed FILE` (new) writes the profile the golden pictures
  start every scene with; `--still` forgets the pointer, so no hover depends
  on where the desktop's pointer lies. The world snapshot version is 81; saves of 0.6.0
  on load. The golden state hashes changed in their world and players parts
  only (every message carries the field); no game plays differently.
- The coins victory reads `World::coins_produced`, not the warehouses' stock.
- New hooks, each off by default (docs/extending.md): **W22** a project's
  menu page longer than eleven rows, or with the new `PageWidget::PageBreak`,
  shown a part at a time with a switch at its foot (a `match` on
  `PageWidget` needs an arm for it); **W23** the production window lists a
  type's recipes when it has three or more; **W24** `Extensions::messages`
  (`ProjectEvent`): a message in the project's words when a mine's deepening
  is done or a road is paved; **W25** `reborn.ai_setDeepen`,
  `reborn.ai_setPaving`, `reborn.ai_setRecipeRule`: the computer players use
  the project's deepening, paving and recipes (`RuleSet::ai_project`,
  `AiConfig::project_rules`); and `Extensions::button_pictures`: pictures of
  the project's own for the Deepen and Next recipe buttons. A struct literal
  of `Extensions`, `RuleSet` or `AiConfig` needs the new fields or
  `..Default::default()`.

## OpenS2X 0.11.1 (2026-11-16)

The program says which version it is; lesson 4's second ship founds its
harbour; the end screen names the computer players; fog of war Off works as
in the original.

### What is new

- **Which version you have**: right-click `OpenS2X.exe`, Properties,
  Details (Product version); or the first line of the game's new log file,
  `%APPDATA%\s2-reborn\log.txt`; or `OpenS2X.exe --version` in a command
  prompt. The log keeps the program's messages and, when it stops with an
  error, where it stopped: attach it to a bug report (PLAYING.md, "Which
  version you have").
- **Tutorial lesson 4**: the second ship's **Construct harbor** founds the
  harbour on the island, as in the original (before, the button showed but
  nothing was built).
- **Ships** remember their last port as the original does: a ship made by a
  mission starts with the land beside it, a docked ship its harbour, and a
  ship under way none. On an expedition, **Construct harbor** shows exactly
  where a harbour can be founded, for every ship.
- **The ship window** draws its two separator lines; a finished ship's
  message reads "Ship constructed", at the ship.
- **The attack menu** opens only on an enemy's headquarters or an enemy
  military building with soldiers in it, as in the original (a lookout
  tower, a harbour, a storehouse, a workshop or an empty military building
  opens nothing). With none of your soldiers in reach it says "Cannot attack
  this building!" where the number stands, without the slider and ATTACK.
- **The end screen** of a free game names the computer players "AI", as the
  original does.
- **Fog of war Off** on the free game setup uncovers the whole map for every
  player at the start, the computer players included, as in the original:
  they see the whole map too, which changes how they play (before, only the
  drawing left the fog out).

### For projects built on OpenS2X: breaking changes

- New hook W21, off by default (docs/extending.md, "The look of a paved
  road"): a project's street textures for paved roads,
  `RenderOptions::paved_road` (`StreetLook { texture, normal }`); a struct
  literal of `RenderOptions` needs it or `..Default::default()`.
- `s2_sim::GameSetup` has a new field `fog_of_war_off` (default `false`); a
  struct literal needs it or `..Default::default()`. Set, the new game
  explores the whole map for every player as it makes them. The viewer's
  own fog-off drawing switch is gone.
- A ship's last port position (`Vessel::port`) follows SHIP-2.7: set at its
  creation, at docking (the harbour's own field, before the docking
  place's water field) and at an expedition's arrival, cleared at every
  route start. A save of ours keeps the port it holds until the ship's next
  route.
- The world snapshot format is unchanged (79); the state hashes and the
  fidelity measure are as 0.11.0's. The pictures change only by the ship
  window's separators and the end screens' names.

## OpenS2X 0.11.0 (2026-11-15)

Six new hooks for projects built on OpenS2X (W15 to W20), the player's demolish as the
original's, the sliders and end screens as the original draws them.

### What is new

- **Demolishing a building gives material back**, as in the original: part
  of what it cost lands on its flag for the carriers, and a finished
  building leaves a burning ruin for about half a minute. The flag and its
  roads stay.
- **The sliders** of the tools, military and distribution dialogs, the
  headquarters' military page, the attack dialog and the settings pages
  are the original's pictures: a dark bar, the cyan fill up to the knob and
  the orange knob.
- **The end of a free game** shows the original's end screen: the map's
  name, victory or defeat with its reason, a row per player with their
  team and result, and Statistics, Exit map and Continue (no Continue
  after a defeat). A lost campaign mission shows the original's defeat
  page, with Exit map only.
- **The tutorial's dialog steps** take only the control they mark (lesson
  4's close buttons, the economy dialog's military tab and close).
- The minimap dialog sits at the screen's right edge as in the original,
  its buttons where the original has them; during a tutorial lesson the
  minimap stays closed until the lesson ends. The `,` key opens the next
  storehouse's window at the mouse pointer.
- **Tooltips** of buttons and controls are the original's framed box, above
  and to the right of the pointer; a build menu cell's tooltip names the
  building and how many of it the player has ("Woodcutter's Hut (0)").
- **The ship window** as the original lays it out: twelve cargo places in
  two rows, Jump to port greyed while the ship has no port to go to, and on
  an expedition Build harbour only where a harbour can be founded, with the
  six direction buttons around the picture while the ship waits. The
  harbour's expedition page reads -/- until a preparation starts.
- **Messages**: a left click on a message's icon marks it read (the tick
  over it, the text grey) and jumps to its place; a right click deletes it.

### Fixed

- A worker whose way to his building was cut no longer waits on a flag
  for good: he goes home, and his building sends for another once he is
  back (as the original).

### For projects built on OpenS2X: breaking changes

- New hooks, each off by default (docs/extending.md): recipes a player
  chooses per building (`reborn.bp_addRecipe`, `bp_addRecipeInput`,
  `Command::ChooseRecipe`) and a good's distribution table taking a
  project's type (`reborn.dist_addConsumer`, W20); a group good in a recipe
  and a kept stock (`reborn.cfg_setRecipeKeep`, W16); deepening an
  exhausted mine (`reborn.bp_setDeepening` and companions,
  `Command::DeepenMine`, W15); paved roads (`reborn.cfg_setPaving`,
  `Command::PaveRoad`, W19); a softer shadow filter, a factor on the
  profile's shadow map and shore foam (`RenderOptions::shadow_filter`,
  `shadow_map_scale`, `shore_foam`, W17, W18); particle effects at
  settlers at work (`Extensions::effects`, W18).
- `s2_sim::Command` has the variants `ChooseRecipe`, `DeepenMine` and
  `PaveRoad`, `s2_sim::Rejection` `NotARecipe`, `NotDeepenable` and
  `NotPavable`: a `match` on either needs arms for them.
- `s2_sim::Rules` has the fields `recipe_sets`, `deepenings`,
  `recipe_groups`, `recipe_keep` and `paving`, `s2_rules::model::Building`
  `recipes` and `deepening`, `s2_rules::RuleSet` `recipe_keep`, `paving`
  and `dist_consumers`, `s2_viewer::RenderOptions` `shadow_filter`,
  `shadow_map_scale` and `shore_foam`, `s2_viewer::Extensions` `effects`:
  a struct literal needs them or `..Default::default()` / `..Rules::empty()`.
- `Command::RemoveBuilding` now removes with remains (material on the flag,
  a ruin), as `TearDown` does: a project's game in which a player demolishes
  plays differently from that command on.
- The world snapshot is format 79 (76 to 79 for the four hooks with game
  state); every save of 0.6.0 and later loads. The original's rules have
  none of the hooks: the state hashes and the fidelity measure are as
  0.10.x's; the view's pictures change only by the sliders, the minimap's
  place and buttons, the tooltips' box, the ship window and the end screens.

## OpenS2X 0.10.1 (2026-11-15)

The first public release. The game plays as 0.10.0, the last release made
before the public repository; ships are now drawn as the original draws
them, and the documents and pictures show this release.

### What this release holds

- **Free games** on every map of your install, up to its player count,
  against Weak, Normal and Strong computer players: the three tribes, start
  resources, the condition for victory, fog of war.
- **The campaign and the tutorial:** the ten missions and the four lessons,
  with their briefings, scripted events and victory and defeat books.
- **The game's rules**, written from specifications of the original's
  behaviour: the economy, roads, carriers and donkeys, warehouses,
  territory, soldiers, attacks, catapults, ships, harbours and expeditions.
- **Saving and loading** in OpenS2X's own format, which every later
  version loads; the original's saves load and play on.
- **The original's look and sound**, read from your copy: its models,
  animations, shading, day and night, its menus, settings pages, in-game
  bar and windows; effects, ambience and the tribes' music (on Windows).
- **How close it is**, measured on this release: in the recorded
  two-player game against a Weak computer player, every settler's place and
  every building equal the original's at every compared tick to 40,000 (67
  minutes of game time), and its random generator for the first 51,723
  ticks; against a Strong computer player for the first 48,042 ticks. In
  the picture comparison 52 of 62 regions are within 3 % of the original.
  The README has the details.
- **Not there yet:** multiplayer, saving in the original's file format, the
  tutorial's "Info" pages and spoken end, the ending film; sound on Linux.

### Fixed

- **Ships** take the player's colour only on their sails and banner, as a
  tint, as in the original. The hull, deck and oars keep their wood
  (they were drawn in the player's colour all over).

### What is new

- `PLAYING.md` describes the six settings pages, Single player opening on
  the campaign's island map, and the tutorial's window and arrow.
- The README's numbers are measured on this release, and its coast and
  windows pictures show this release's ship and building window.

### For projects built on OpenS2X: breaking changes

- Only pictures: ships are drawn differently (GFX-OBJ-2.8a), so a
  project's own reference pictures with a ship change; look at them before
  accepting them again. No public item of the crates or the hooks, no save
  or snapshot format and no game state hash changed.

## OpenS2X 0.10.0 (2026-11-15)

Every window of the game put beside a picture of the original and redrawn
to match, the campaign's books, three more settings pages, fights as the
original fights them, and a first minute without stutter. Two hooks for
projects built on OpenS2X.

### What is new

- **Windows as the original draws them.** Each window and page was compared
  with a picture of the original. A building's window shows what it needs
  and has (`0/6`; a mine's foods, `2/2` each) and no tool slot for a worker
  who needs none, such as the well's; the construction site, the harbour
  ("Preparing expedition!"), the catapult and the shipyard have their own.
  The economy dialogs (tools, military, distribution, transport) open
  centred on their tall frame. The headquarters' military page has a row
  per rank, Private to General, with a slider for the reserve it keeps and
  how many are there. The mission panel and the buildings statistics page
  are on their own frames.
- **The campaign's books.** A mission's briefing opens as the original's
  book, centred, with its page count between the arrows and the mission's
  name as its title (MISSION 1). A won mission shows the victory book at
  once with the debriefing's pages: **Continue** plays on, **Exit map**
  goes to the island map. The defeat book likewise.
- **The tutorial's window.** Tall at the top while it explains (Cancel and
  Continue), wide at the top right while it waits for a click. An orange
  arrow points at the button or build menu cell to press, a wrong click
  shows what was expected in red, and a step that wants one tab or button
  takes only that one.
- **Settings.** The Graphics, Input and Network pages are there, so every
  tab of the settings dialog opens a page, with centred captions and the
  original's Reset button. The Input page's choices are kept in your
  profile (scroll speed, mouse and border scrolling, the smart cursor, the
  free camera).
- **Menus.** Single player opens on the campaign's island map, as in the
  original; Exit asks first. A list's scroll arrow repeats while held, and
  the scroll bar can be pressed and dragged. START says "Ready to start" or
  "Double allocation of HQ".
- **Fights as in the original.** An attacker steps aside on his waiting
  field before the duel starts, so a duel starts a moment later; he walks
  up to the target's flag, never onto a building's field; an interceptor
  who won his duel waits outside and takes on the next attacker; a soldier
  who takes a building walks in from its flag. A saved game's duels go on
  with the soldiers where they stood.
- **A smoother first minute.** Models, animations and sounds are read ahead
  in the background, so a slow disk no longer stutters when a game first
  shows them. The developer's tools play a game ahead much faster again.
- **Campaign 5's** portals test the right player. Settlers keep their
  colours in long games.

### For projects built on OpenS2X: breaking changes

- `s2_viewer::extend::MusicSlot` has `Briefing` and `Jingle(bool)` (hook W13:
  the briefing book's music and the end dialog's jingles) and is
  `#[non_exhaustive]`: a `match` needs the new arms and a `_` arm.
- Hook W12: the computer players leave every building type an overlay
  created out of their producer tables; `reborn.bp_setAiAlternative` says
  when they build one (`docs/extending.md`). `s2_rules::model::Building`
  (`ai_alternative`) and `s2_rules::RuleSet` (`project_buildings`) have new
  fields.
- `s2_assets::s2m::Trigger`'s fields are named by their meaning
  (`reserved`, `active`, `player`, `timer`).
- The world snapshot is format 75 (an attacker's step, an interceptor's
  defended building): saves of 0.6.0 and later load. `s2_sim::AttackRecord`,
  `s2_sim::RestoredFight` and `SettlerJob::Defend` have new fields. Golden
  hashes are unchanged.

## OpenS2X 0.9.7 (2026-11-15)

Documents and pictures only. The game plays exactly as in 0.9.6.

### What is new

- New pictures in the README: the two windows side by side, a coast with a
  ship, and the original beside OpenS2X in a busy town. The fidelity chart
  says exactly what a bar is.
- The documents explain what the public CI runs and what runs only on the
  maintainer's machine, how versions are numbered in practice, and where
  the public history starts. The maintainer's working notes are out of them.
- `PLAYING.md` reads more easily: shorter entries, one word for a
  mission's goal (the portal).
- The developer's viewer (`s2-viewer`) can open a building's window at a
  chosen point (`--context-at`) and frame a ship by the shore
  (`--scene ship-shore`) for screenshots.

### For projects built on OpenS2X: breaking changes

- None. No public item of the crates or the hooks, no save format, no golden
  hash and no golden picture changed.

## OpenS2X 0.9.6 (2026-11-14)

The project's public face. The game plays exactly as in 0.9.5.

### What is new

- The README has pictures: a town, a coast, the windows, the original
  beside OpenS2X at the same tick, and a chart of how many ticks match the
  recordings of the original. It also states the goals and the
  scope, and answers the common questions.
- The picture comparison was measured again on this release.
- This changelog is written by hand for players and developers. The
  maintainer's task-by-task log stays in the working repository.
- `CONTRIBUTING.md`, `SECURITY.md`, a code of conduct and issue templates
  (a bug, a difference from the original, a question).
- `PLAYING.md` is written for someone who has only the download.
- The download's README leaves out the pictures and badges, which only
  GitHub shows.

### For projects built on OpenS2X: breaking changes

- None. No public item of the crates or the hooks, no save format, no golden
  hash and no golden picture changed.

## OpenS2X 0.9.5 (2026-11-14)

### Fixed

- Dirt roads no longer leave a bare circle at a flag. The first road built
  to a flag runs to it; later ones stop a little short under the crossing.
- Roads and the stone patches at flags are lit from above, as in the
  original: no dark purple cobbles, and dirt roads a lighter brown.
- Building windows on the original's own frames: the title inside the
  header, the labels above their frames, the productivity percentage inside
  its bar, and the status lines "No worker in building" and "Production
  stopped". The headquarters, military buildings and the flag menu likewise.
- The statistics window keeps its top-left corner on every tab.
- The messages window is shown at every game start, and new messages play
  their sound, without switching anything on. N hides it for that game.
- The Select Map, Save and Load dialogs and the settings pages on the
  original's frames, with its tabs, drop-down lists and Reset button.
- The map list is in the original's order and its scroll bar moves as the
  original's. New computer players take their slot's number for position,
  colour and team.

### For projects built on OpenS2X: breaking changes

- The view and the windows draw differently, so a project's own pictures of
  the view change: look at them before accepting them again. No public item,
  save format or golden hash changed.

## OpenS2X 0.9.4 (2026-11-14)

### What is new

- The public repository is prepared,
  [Jensenzo/OpenS2X](https://github.com/Jensenzo/OpenS2X): one commit per
  release, made from the release's tree (`docs/releasing.md`, "The public
  copy").
- The public copy's check also refuses links that lead nowhere.

### For projects built on OpenS2X: breaking changes

- None in the crates. A project pins `https://github.com/Jensenzo/OpenS2X`
  by tag, from its first public release on (`docs/releasing.md`, "Pinning a
  release").

## OpenS2X 0.9.3 (2026-11-13)

### What is new

- The program's public name is OpenS2X: `OpenS2X.exe`, the window's title
  and the download `OpenS2X-<version>-windows-x64.zip`. Settings made by
  earlier versions (`%APPDATA%\s2-reborn`) are found as before.
- A save with a fight in progress goes on where the fight stood.
- The Select Map list has the original's scroll bar; a player slot's colour
  square steps through the colours.
- Settlers' colours, a ship's heading and its bobbing turn as in the original.
- The shadows switch takes effect at once; a collapsing house has its
  animals and sounds.

### For projects built on OpenS2X: breaking changes

- The game's binary is `OpenS2X` (`cargo run -p s2-viewer --bin OpenS2X`; it
  was `s2-reborn`) and the window's default title is `OpenS2X`. The crates
  keep their names.
- The world snapshot is version 73: soldiers, builders and levellers going
  home stay linked to the building that sent for them. Saves from 0.6.0 on
  load. Golden hashes changed.
- `s2_sim::Restore` has a new field `fights`, `RestoreReport` the fields
  `fights` and `fights_skipped`, and `s2_assets::sav::SavedSettler` a new
  field `soldier`.
- The view draws differently (settlers' colours, ships).

## OpenS2X 0.9.2 (2026-11-13)

### What is new

- A building that is torn down or burnt collapses onto its ruin, and the ruin
  keeps the type of the building it was.
- The small decorations (doodads) under a new road, flag or building stay
  gone, as in the original.
- In the original's saves, harvesting workers, hunters and woodcutters go on
  where they were, and a fight in progress is read.
- The engine settings page with the original's presets.
- Water: the deep sea's colour within 1 % of the original by day and at
  night, the map edge as the original draws it, shadows on the water.
- Buildings in their own colour slot; door walls in their roof's shadow; the
  original's night sky.

### For projects built on OpenS2X: breaking changes

- The world snapshot is version 72. Saves from 0.6.0 on load; an older
  game's ruin is not drawn. Golden hashes changed.
- New fields: `s2_sim::Ruin::building_type`, `RestoredOutdoor::leg`,
  `Restore::workers_waiting`; `s2_assets::sav::SavedSettler::harvest` and the
  fight fields of `SaveGame`.
- `UserObject::default()` has the scroll speed 0.25 and
  `SceneSettings::default()` the shadows switched on. Decide shadows by
  `SceneSettings::shadows()`, not by the quality.
- The view draws differently.

## OpenS2X 0.9.1 (2026-11-11)

### What is new

- The tests that compare with the recordings of the original skip with a
  line when the recordings are missing, so the tests pass on a copy without
  them.

### For projects built on OpenS2X: breaking changes

- None.

## OpenS2X 0.9.0 (2026-11-10)

### What is new

- The first release with a Windows download: the program, its documents
  and the notices of the libraries it is built with.
- In the original's saves, settlers at work go on where they were: workers
  out on the land, builders on their way, ships with their cargo.
- Open water drawn as the original draws it, with shadows; the terrain's
  normal maps at their own size.
- Homeless settlers wander between their searches for a home, as in the
  original.
- Campaign mission 4: the area around each goal starts explored.

### For projects built on OpenS2X: breaking changes

- The world snapshot is version 70. Saves from 0.6.0 on load. Golden hashes
  changed.
- `s2_sim::Restore` and `RestoreReport` have new fields for an original
  save's settlers at work; `s2_assets::sav::SavedMovement::stop` (a bool) is
  `stop_short` (a count), and `SavedMovement`, `SavedSettler`,
  `SavedBuilding` and `SavedShip` have new fields.

## Earlier development

Versions 0.1.0 to 0.8.0 (October and early November 2026) built the
simulation, the computer players, the 3D view, the interface, sound and
music, the campaign and the tutorial, and the comparison with recordings of
the original. They are summarised here rather than listed.
