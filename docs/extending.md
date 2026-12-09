# Extending the game

OpenS2X is the faithful game. A project built on it (in the examples
below called `my-mod`) changes or adds rules, assets and drawing **without forking it**, through the
extension points below. Without extensions every one of them is exactly
the original's: the golden hashes and golden images run with the defaults
and prove it (`docs/test-coverage.md`).

Such a project pins an OpenS2X version by tag (`docs/releasing.md`) and uses the
simulation only through its public API (`docs/api.md`).

## What a project can change

| What | How | Where |
|---|---|---|
| Rules: costs, production, jobs, goods, military values, anything the property scripts set | Lua run after the original property scripts, in their environment: it sees their globals (`woodCutter`, `stone`) and calls the same `properties` functions (LUA-PROP) | `s2_rules::Overlay`, `s2_rules::load_with_overlays`, `Extensions::rules_overlays`, `--rules-overlay <file>` |
| New building types | an overlay creates them with the original's `properties.bp_create` and sets them up as the scripts do theirs; what one product consumes is the type's own recipe | `reborn.bp_addInput` (in an overlay), `s2_sim::Rules::recipes`, `World::recipe` |
| The computer players and a new type | they leave a project's types alone unless the overlay says when one is worth building in place of a mine | `reborn.bp_setAiAlternative` (in an overlay), `s2_ai::AiConfig::alternatives` |
| Upgrading a building | a workshop's or a mine's type gets a next type, and its player upgrades the building to it as a military building, for the next type's material | the original's `properties.mi_addBuildingUpgrade` (in an overlay), `Command::UpgradeBuilding`, `World::upgrade_target`, `World::upgrading` |
| Models of the game | a building type, a tree kind, a map object kind, a settler kind or one model file of the install drawn from a project's binary glTF file (`.glb`), where and as the game draws it | `Extensions::models` (`ModelReplacement`, `ModelTarget`, `ModelOptions`), `--replace-model` |
| A whole property script | a file of the same path in an asset folder (below) | `GameDir::with_overlay` |
| Models, textures, sounds, interface pictures, fonts, settings files | asset folders laid out like the install (`data/...`, any case); a file there takes the place of the install's file of the same path; the last folder wins | `GameDir::with_overlay`, `Extensions::asset_folders`, `--assets <dir>` |
| A set of the project's own | a content set laid out like the install that the game starts from, with or without an install of the original: no folder picker, its maps in Select Map from any folder of its own, a plain stand-in and one log line for every file it lacks, never a stop | `Extensions::content`, `--content <dir>`, a `content` folder beside a project's program, `S2_CONTENT_DIR` (headless), `GameDir::of` |
| Textures by name | a `.dds` anywhere in an asset folder replaces the install's texture of that file name (models name their textures without a path) | as above |
| Drawing quality | shadow map size, shadow cascades, anisotropic filtering, background colour | `Extensions::render` (`RenderOptions`) |
| More on screen, more input | Bevy systems, resources and plugins added to the app before it runs | `Extensions::plugins`, `s2_viewer::bevy` (the exact Bevy the viewer uses) |
| Main menu entries and their pages | up to two buttons in the main menu's empty rows, each opening a page of captions, toggles, choices and buttons drawn like the settings pages | `Extensions::menu` (`MenuEntry`, `MenuPage`, `PageWidget`) |
| A line on the start screen and the main menu | a title over the game's title line; a footer under the menu's buttons | `Extensions::captions` (`Captions`) |
| The films at start-up | start at the start screen, without the intro | `Extensions::skip_launch_films` |
| Music | what the viewer's player switches to, as Bevy messages; its own player silent while a project plays | `MusicSlot`, `Extensions::music_external`, `CurrentSettings` (`Settings::music_volume`) |
| The camera | a point the 3D camera follows until the player moves it | `CameraFollow` (a resource) |
| The map drawn otherwise | a project's own shaders for the objects, the ground and the water with values of its own (in the shadow map and the prepasses too), a word in the day's light, no mirror on the water, and what the map view draws, read only, for passes and camera components of its own | `Extensions::surface_pipeline`, `Extensions::surface_prepass`, `Extensions::day_light`, `SceneValues`, `MapFrame`, `MapFrameSet`, `MapCamera`, `MapSun`, `RenderOptions::water_mirror` |
| Particle effects at settlers at work | a `.pfx` effect played at every settler of a profession while his work loop runs (dust where a builder hammers, chips where a woodcutter chops) | `Extensions::effects` (`EffectRule`) |
| The interface | the screen the player is on and the parts open, read only; parts of the original's interface the project draws itself; boxes on the screen whose clicks and wheel stay off the map; the interface's actions sent from the project's own buttons; the small map's picture | `Extensions::interface` (`InterfacePart`), `InterfaceState`, `InterfaceClaims`, `InterfaceCommand`, `MinimapPicture` |
| What is on the map | the settlers, wares and animals under the pointer, nearest first, and where each is drawn, read only | `Extensions::map_things`, `MapThings` (a resource) |
| The window's title | the game window, its message boxes and the folder picker | `Extensions::window_title` |
| Screenshots | the folder the viewer's F12 screenshots go to | `Extensions::screenshot_dir` |
| Saves | a folder of the project's for its saves and autosave (the original's `.sav` still listed); a mark in each save of the project and its rules overlays, so no other program plays it with other rules | `Extensions::save_dir`, `Extensions::project_name`, `s2_ai::save::SaveMark` |
| Where settings are written | the original's profile file left unwritten, or a copy of it kept in a folder of the project's; the program's own file elsewhere; every change reported | `Extensions::settings` (`SettingsOptions`), `Extensions::on_settings_change` |
| The player's folders, the game folder | the documents folder, the profiles' folder and the install the game runs with, as the game finds them | `s2_viewer::paths::{documents, users_folder, game_dir}` |
| A different front end, a server, tools, an AI | the crates as libraries: `s2-sim` (commands in, state and events out), `s2-rules`, `s2-assets`, `s2-ai` | `docs/api.md` |
| A headless game, the one `s2-app hash` plays | a map by its name, every player a computer player; the same state hashes as `s2-app hash` (a drift alarm for a project) | `s2_assets::find_map`, `s2_ai::every_player`; `docs/api.md`, "A headless game" |

### Rules overlays

```rust
let dir = s2_assets::GameDir::from_env()?;
let overlay = s2_rules::Overlay {
    name: "woodcutter-costs-one-more-stone".into(),
    code: b"properties.bp_addCost(woodCutter, stone, 1)".to_vec(),
};
let (rules, report) = s2_rules::load_with_overlays(&dir, &[overlay])?;
// report.scripts ends with "overlay:woodcutter-costs-one-more-stone"
```

An overlay runs with the same sandbox as the originals (LUA-PROP-1.1: no
standard library, no files). Its errors name it (`@overlay:<name>`).

### New building types

An overlay adds a building type with the original's own functions:
`properties.bp_create("<8 hex digits>")` with an id no type or good has,
then its size, costs, construction time, worker, product, production time,
stock limit, sort, look and icon as the property scripts set theirs
(LUA-PROP-6). The type is in the game's catalogue as the original's are:
in the build menu, placed, built, staffed, working by the cycle its data
give it (ECO-CAT-3: a worker and a product that does not grow on the map
make a workshop), saved and loaded with the game. Nothing in OpenS2X's
tables names it, and none needs to.

What the original's functions cannot say is what the new type consumes:
a recipe belongs to the product (`gp_addCost(coal, wood, 2)`), so a second
maker of coal would change coal's recipe for the coal mine too, in the
computer players' and the production window's eyes. Hence the hook:

```lua
charcoalBurner = properties.bp_create("C4A4C0A1")
properties.bp_setName(charcoalBurner, "Charcoal Burner")
properties.bp_setGfxName(charcoalBurner, "woodcutter")      -- a look of the install's
properties.bp_setIconXY(charcoalBurner, 1, 1)
properties.bp_setSort(charcoalBurner, 9)                    -- small: 0 to 8 are taken
properties.bp_setSize(charcoalBurner, 0)
properties.bp_addFrameCost(charcoalBurner, plank, 1)
properties.bp_addCost(charcoalBurner, plank, 1)
properties.bp_addCost(charcoalBurner, stone, 1)
properties.bp_setConstructionTime(charcoalBurner, 442)
properties.bp_setWorker(charcoalBurner, good_helper)
properties.bp_setGoods(charcoalBurner, coal, 1)
properties.bp_setProductionTime(charcoalBurner, 666)
properties.bp_setStockLimit(charcoalBurner, 6)
reborn.bp_addInput(charcoalBurner, wood, 2)                 -- its own recipe
```

| Item | What |
|---|---|
| `reborn.bp_addInput(building, good, count)` | appends (good, count) to the type's own recipe: what one product consumes, in place of its product's cost list (ECO-PROD-2.1). The type orders each good of it up to its stock limit (ECO-PROD-6.1) and takes it per product. Only in an overlay: the table `reborn` is made after the original scripts ran, which never see it, and `properties` keeps the original's 148 functions |
| `s2_rules::model::Building::inputs` | the recipe as the scripts left it; empty for every original type |
| `s2_sim::Rules::recipes`, `World::recipe(type)` | the recipes by type id, kept in the game state and its saves (world format 67). Empty in the original's game, which then has the hashes it had without the hook |
| `s2_ai::AiConfig::type_inputs(type, product)` | what the computer players read for a type's inputs: its needs when built (AI-CON-2.5), its producer needs (AI-MIL-6.2), a site's value by its inputs' suppliers rather than by the product's deposits or fields (AI-CON-6) |

The production window's needed goods are the recipe's. `crates/rules/tests/new_building_type.rs`
is the charcoal burner on Storm Coast with the install's rules: built,
staffed by tick 1 202, its first coal at 2 222, in the headquarters at 2 402,
and its game snapshotted and loaded as the same game.

What it does not cover:

- **A model of its own** without "Replacing a model" (below): the model is a `bp_setGfxName` entry of the install's
  `buildings.xml` (an original type's look), and an asset folder can only
  replace that whole file. A building whose entry is missing is not drawn.
- **An icon of its own.** `bp_setIconXY` picks a cell of the tribe's
  `uiBuildings` picture; a new one means replacing the whole picture.
  Without an icon the build menu shows a placeholder picture in its cell.
- **Its name in the game's languages.** `bp_setName`'s text is shown as it
  is when no language file has it.
- **A new consumer of a good with a distribution table** (coal, iron,
  planks, water, grain, the foods: ECO-DIST-2.1, `s2_rules::DISTRIBUTION`
  by script name) by itself: such a type is never served those goods until
  an overlay puts it into the table.
  `reborn.dist_addConsumer(good, building, weight)` adds `building` to the
  table of `good` (any of the table's goods names it: `fish` the food table)
  after the original's consumers, with its default weight in thousandths
  (`s2_rules::RuleSet::dist_consumers`); the player's weights work on it as
  on any entry (ECO-DIST-2.2). The economy dialog's distribution page shows
  a table's first four consumers only (UI-GAME-6.3), so a fifth is served
  but not shown. Wood has no table.
- **A second recipe.** A type has one; a project that wants a choice makes a
  type for each, or upgrades one into the other ("Upgrading a building").
- **A group good as an input** (the tools group): no warehouse serves an
  order of a group.
- **A product that grows on the map** (wood, stone, grain) makes the type
  an outdoor gatherer (ECO-CAT-3), which consumes nothing, recipe or not.
- **The computer players' use of it** without the next hook: since 0.10.0
  they leave every type an overlay made out of their producer tables
  (AI-CON-1.4) and never build it; below is how an overlay says when they
  should.
- **New goods**, the missions' locks of types (CAM) and the original's
  saves, which name the original's types only.
- **A shared sort.** The buildings statistics page (UI-GAME-8.5d) has one
  cell per (size class, sort), the later id taking a shared one; the build
  menu's pages hold 20 cells.

### The computer players and a project's type

A type an overlay created (an id the original's scripts do not have) is in
neither of the computer players' producer tables (AI-CON-1.4): with no more
than that, they play exactly the game they play without the overlay. An
overlay says when a type of its is worth building for a square good (coal,
iron ore, gold, stone, wood, fish: the goods whose producer sits on a
resource square) in place of that good's mine or hut:

```lua
-- type, the good it stands in for, the player's stock of that good below
-- which it is wanted, the input good and the stock of it that must be
-- there, the most of the type one player has placed or planned
reborn.bp_setAiAlternative(charcoalBurner, coal, 4, wood, 8, 2)
```

| Item | What |
|---|---|
| `reborn.bp_setAiAlternative(building, good, stock_below, input, input_at_least, most)` | the alternative, read into `s2_rules::model::Building::ai_alternative`. Part of the rules: its line is in the overlay's text, so in the saves' mark (`SaveMark`) |
| `s2_rules::RuleSet::project_buildings` | the building types the overlays created; empty without overlays |
| `s2_ai::AiConfig::project_types`, `alternatives`, `set_project(types, alternatives)` | the same in the computer players' rules (`AiConfig::new` reads them; a test that assembles its own rules calls `set_project`); `alternatives` is by good, an `s2_ai::AiAlternative { building, stock_below, input, input_at_least, most }`. Two types for one good: the lower type id's |

Where it acts: a need of the good that no cell offers a square for
(AI-CON-3.4) goes on the waiting list and drives expansion towards the
good, as always, unless, for that player, the stock of the good (on the
roads too) is below `stock_below`, the warehouses hold at least
`input_at_least` of `input`, and fewer than `most` of the type are placed
(sites too) or planned. Then the need is arranged as a plain good's
(AI-CON-3.3's cell choice, with the type's recipe as the inputs; with no
cell that takes it, it waits as before), its missing inputs are the
recipe's (AI-CON-3.2), and the needs construction orders the type,
checking the type's worker (AI-CON-4.1, 4.3). A need that went on the
waiting list is looked at again when the cell system takes it off
(AI-CON-3.5). `crates/ai/src/tests_construction.rs` (the tests around `burner_alternative`) has a
coal-from-wood type on the fixture: left alone without the alternative
(the computer players' state as without the type), built, staffed and
making coal with it, and the limits.

What it does not cover:

- **A good that is not a square good.** A plank or a sword has its producer
  from the tables and no waiting list; an alternative for it does nothing.
- **Any other choice of the computer players.** A project's type is never
  their military building, depot, harbour or upgrade, and their needs
  from a built consumer, their sites' values and their production control
  (AI-CON-2.5, 6, 10) take it only where they already read its recipe.
- **Tearing it down** when the good's mine comes: they keep what they
  built (AI-CON-9 as for any producer).

### Upgrading a building

The original upgrades military buildings only (MIL-UPG). An overlay can give
any workshop or mine a next type with the same call the scripts use for
theirs:

```lua
deepMine = properties.bp_create("C4A4C0A2")
-- ... name, look, icon, size, costs, production time as for any new type;
-- the same worker and product as the coal mine, a wider search
properties.bp_setWorker(deepMine, good_miner)
properties.bp_setGoods(deepMine, coal, 1)
properties.bp_setWorkingRadius(deepMine, 8)
properties.mi_addBuildingUpgrade(coalMine, deepMine)
```

| Item | What |
|---|---|
| `properties.mi_addBuildingUpgrade(from, to)` | the original's own function (LUA-PROP), into `s2_sim::BuildingType::upgrade_to`. None of the original's workshops and mines has one |
| `Command::UpgradeBuilding { player, at }` | as for a military building (MIL-UPG-1.3): nothing is paid at once, the next type's material is ordered and a builder works it, the building works on meanwhile |
| `World::upgrade_target(player, at)`, `World::upgrading(at)` | the type it could be upgraded to now, or why not; the type it is being upgraded to |

The two types need the same worker, and neither may be a warehouse or a
military building (else `Rejection::NotUpgradable`). When the builder is done
the building is of the next type: its worker stays, open orders of goods the
next type does not take are withdrawn, and the next type's inputs are ordered
(ECO-PROD-6.1). The production window of a type with a next one has the
military window's upgrade button in the third place of its column. A building
of a type without one is refused with `Rejection::NotMilitary`, as in the
original. `crates/sim/src/production/tests.rs`
(`a_projects_workshop_is_upgraded_to_its_next_type`) is a kiln on the test
fixture; `crates/rules/tests/new_building_type.rs` has the install's rules.

What it does not cover: the computer players, who never order one; a
switchable type, whose own button has the same place; a next type with
another worker.

### Replacing a model

A project draws models of the game from files of its own, binary glTF
(`.glb`): `Extensions::models` is a list of `ModelReplacement`s, each saying
what it replaces (`target`) and with which file (`model`). The game decides
as before where the thing stands, how it is turned and sized and when it
grows, sinks or goes; a replacement changes no rule and no state, so neither
the rules nor a save's mark change. With an empty list, the default, nothing
of this is read or computed and every model is the install's.

```rust
use s2_viewer::{Extensions, ModelReplacement, TreeGrowth};

let mut burner = ModelReplacement::building("Charcoal burner", "data/buildings/my-mod/burner.glb");
burner.options.site_of = Some("Lumberjack".into()); // the woodcutter's site model while it is built
burner.options.smoke = Some("Smoke".into()); // data/scripts/effects/Smoke.pfx at anchor_smoke
let mut birch = ModelReplacement::tree("BirchA", "data/trees/my-mod/birch_a.glb");
birch.far = Some("data/trees/my-mod/birch_a_far.glb".into());
birch.options.growth = TreeGrowth::RootWidth;
let mut carrier = ModelReplacement::figure("Carrier", "data/settlers/my-mod/carrier.glb");
carrier.far = Some("data/settlers/my-mod/carrier_far.glb".into());
let extensions = Extensions {
    asset_folders: vec!["my-mod/assets".into()], // my-mod/assets/data/buildings/my-mod/burner.glb, ...
    models: vec![
        burner,
        birch,
        carrier,
        ModelReplacement::object("Coal (few)", "data/objects/my-mod/sign_coal_s.glb"),
        ModelReplacement::file("data/map/objects/flag.GR2", "data/objects/my-mod/flag.glb"),
    ],
    ..Default::default()
};
```

| Field | Meaning |
|---|---|
| `target` | `ModelTarget::Building`, `Tree`, `Object`, `Figure` or `Animal` with the rules name of a building type, a tree kind, a map object kind, a settler kind or an animal kind (below), `Ship` for the ships, or `File` with the path of one of the install's model files; of two replacements of the same target the later wins |
| `model` | the `.glb` file's path below the install (`data/...`, any case), an asset folder's first, as every file of the install |
| `far` | a tree's or a figure's lighter file, drawn while the thing is small on the screen; `None`: the model at every size |
| `far_below` | the share of the view's height below which the far file is drawn; `None`: `TREE_FAR_BELOW` (0.25), `FIGURE_FAR_BELOW` (0.04) |
| `keep_image_size` | `false`: the file's images are rounded up to powers of two, with mips. `true`: they (the far file's too) keep their size, have no mips and are read to the nearest texel, for a palette whose cells a shader of the project's counts in texels |
| `options` | what only one kind of target has (`ModelOptions`, below). One set for another target, or `far` for a building, an object or a file, is an error at the start |

From the command line: `--replace-model <target>:<name>=<file>[,<option>...]`
(repeatable), with `--assets` for the folder; the targets are `building`,
`tree`, `object`, `figure` and `file`, the options `keep-image-size`,
`far=<file>`, `far-below=<share>`, `site=<graphics name>`, `smoke=<effect>`,
`growth=root`, `clip=<the engine's>:<the file's>`, `hand=<node>`,
`load=<item>:<file>`, `own-load` and `out-of-step`; quote a name with spaces.
`crates/viewer/examples/extended.rs` draws the repository's test models
(`tests/models`) when `EXTENDED_ASSETS` names their folder.

#### A building

A building type drawn with a project's model takes the place of the type's
entry of the install's `buildings.xml`. The type keeps its rules, its
graphics name (`bp_setGfxName`) included.


| Option | Meaning |
|---|---|
| the name | the type's `bp_setName` (`Spring` the well, a project type's own name), for all three tribes; the other types of its graphics name keep theirs |
| `site_of` | the graphics name of the type whose site model (the scaffolding of `buildings.xml`'s `frame`, GFX-OBJ-2.6a) stands while this one is built, of the builder's tribe; `None`: no scaffolding, only the rising house |
| `smoke` | the effect (`data/scripts/effects/<name>.pfx`, the install's or a project's) that rises from the model's point `anchor_smoke` while the building works; `None`: no smoke |

`s2-viewer --map-name MP_2P_Storm_Coast --3d --scene pair:WoodcutterHut:Spring
--assets tests/models --replace-model
building:Spring=facets.glb,site=Lumberjack,smoke=Smoke` shows the
repository's test model as the well beside a woodcutter's hut.

**What the file must hold.** Anything else in it is not read (skins, morph
targets, cameras, lights, more images); a file the reader refuses is not
drawn, with a line on the console.

| Item | Rule |
|---|---|
| Frame | glTF's own: +Y up, metres (one engine unit is a metre), **the door facing +Z**, +X to the right of someone standing in front of the door, the origin at the building's field point (the walk of a settler ends there, behind the door), the ground at Y = 0. The engine turns every building by the loader's -30 degrees about +Y (GFX-VIEW-4.3a): the model must not hold that turn. In Blender with the exporter's "+Y up": Z up, the door facing -Y |
| Objects | one node per object, its mesh in the node's own frame; nodes may have children. At most 50 nodes in all (the shader's bone palette, GFX-ANIM-8.3), points included. Triangle lists only |
| `teamcolour` | the node tinted with its owner's colour: its colour times the player colour (give it the palette's white `team` swatch) |
| `ground` | the node (or a primitive whose material is named `..._ground`) laid on the terrain as a building's ground patch is (GFX-OBJ-2.3: each triangle draped over the fields, 0.01 above them, lit as level ground, receiving shadows, casting none), blended by its vertex alpha. Every other part is opaque (alpha is not read) |
| Points | empty nodes. `anchor_smoke`: where the smoke rises (its rest place; it may not move with a clip). `anchor_origin`, `anchor_door`, `anchor_light` are read as points but not used |
| Faces | flat as authored: the file's normals are used as they are (a mesh without normals gets one normal per face) |
| Colour | `TEXCOORD_0` into the material's base colour image (an embedded PNG; its bytes are taken as the display colours, like the original's textures, no conversion), times `COLOR_0` (RGB: the face's occlusion, 1.0 in the open; A: the ground's fade). The material's metallic-roughness image (embedded PNG): green is the roughness, blue the metallic, red is not read (the occlusion is the vertex colour). Every face is lit by the game's own sun and sky (GFX-VIEW-2.3) with its shadow, both sides drawn; a smooth face (roughness below 1) gets a small highlight of the sun, on metal in its own colour. Factors, emissive, normal and occlusion images are not read |
| Clips | glTF animations of node translation, rotation and scale (whole objects; skins are not read), in clip seconds, played 1.8 times as fast as written, as the original's (`globalSpeed`, GFX-ANIM-2.1). `DoorOpen` and `DoorClose`: played once when the engine opens and closes the door for a settler (GFX-ANIM-6.1a), last pose held; 0.4 s turning the `door` node about its hinge by about 100 degrees, outwards. `Working`: **loops** while the building's worker is in its work step (the original's play once per work start, GFX-ANIM-6.2), from 0 at each start. Linear keys (a step channel is read as linear; a cubic spline's tangents are dropped). The names must match exactly; other clips (`door_open`, `work`) are not read |

**What the engine does with it**, as for an original house otherwise:

- **Placed, frame work**: the ground patch, and the `site_of` type's site
  model with its pieces going up (GFX-OBJ-2.6a).
- **Main work**: the model rises out of the ground inside the scaffolding:
  drawn below a plane at the height the original's houses use (GFX-OBJ-2.6b,
  the model's height without its ground), the cut not capped. Then the
  scaffolding goes.
- **Finished**: the model in its rest pose; door and Working clips as above;
  the smoke while it works, its particles living out their life when the
  work stops; the owner's colour on `teamcolour`; the status icons at the
  model's box (everything but the ground).
- **Burnt, torn down, land lost**: the engine's own collapse (GFX-OBJ-8.7:
  the model sinks by its height with the dust, a running door or work clip
  goes on), then the ruin of the type's remains class; the ruin lies on the
  model's ground patch. Upgrades (GFX-OBJ-8.4) cut it as a house.

**At night** a project's building is darkened as the original's houses are
by their light map (GFX-OBJ-2.1: theirs multiplies a face by its light map,
all of it at night): by 0.533, the median over the Roman houses of their
light map where their faces sample it (0.30 to 0.70; the woodcutter's 0.41),
times how much of the night it is (none while the light and ambient
luminances add up to noon's 1.4377, all of it at the night's 0.5993, in
between linearly). By day nothing changes. Windows that light up at night
are not drawn (a light map of its own is not read).

What it does not cover: a switch between whole graphics sets; a site model of
a project's own (`site_of` borrows an original's); the original's
per-building colour variation (GFX-OBJ-2.2: a project model is never tinted
by the colour map) and its own light map (the night factor above is one
number); a project's own colour map; the original's levels of detail (one
model at every distance); the T31 quirk of the original's house light (a
project model is lit by its world normal, the original's houses by their
unturned one); clips' sound and particle events other than the smoke.

#### A tree

A tree kind drawn with a project's model, and optionally a lighter far
version, takes the place of the kind's landscape element. The kind keeps its
rules and its graphics name (`dp_setGfxName`).

| Option | Meaning |
|---|---|
| the name | the kind's `dp_setName` (`BirchA`, `BirchB`, `BirchC`, `BroadLeafA`, `BroadLeafB`, `BroadLeafC`, `FirA`, `FirB`, `PalmA`, `PalmB`, `CypressA`, `OliveA`, `AfricanA`, `AsianA`, `LavaTreeA` .. `C`, a project kind's own) |
| `far_below` | the far version is drawn while the tree's size on the screen, the longest side of its box as it stands, grows or lies, is below this share of the view's height. The size is the box's longest side over the view's height at the tree's depth, not its foreshortened picture (the camera looks down at 53 degrees). `TREE_FAR_BELOW` (0.25): in a 16:9 view a grown 10 m tree is 0.16 to 0.25 of the view's height at the farthest zoom (top to bottom of the screen) and 0.22 to 0.33 at the default zoom; so the farthest zoom draws the far versions, the default zoom the full models but along the screen's far edge, closer zooms the full models; a young tree turns far sooner. A narrower window (4:3) shows the trees larger. 0: never the far version |
| `growth` | how a young tree grows: `Original` (GFX-ANIM-3.8b: height s, width min(3 s, 1), so a third-grown tree has the full crown on a third of the height) or `RootWidth` (height s, width the square root of s: 0.58 of the width at a third, 0.71 at a half; both full at s = 1). The original's trees always grow by `Original` |
| `felled` | a model drawn in place of the tree once it lies felled, until it has sunk: the lying trunk. It is drawn with the tree's place, turn, sizes and tilt, so it is **made standing**, as the tree is (+Y up the trunk, the origin at the foot), and the engine lays it down; it sinks by its own lying box's height. No far version. Default none: the tree itself lies and sinks. `--replace-model tree:BirchA=birch.glb,felled=trunk.glb` |
| `stump` | a model standing at the tree's foot, with the tree's place, turn and sizes, untilted, from the tick the tree starts to fall until the tree (or its felled model) has sunk and is gone. Default none: no stump. `...,stump=stump.glb` |

`s2-viewer --compare MP_2P_Storm_Coast --zoom 4 --assets tests/models
--replace-model tree:BirchA=tree_round.glb,far=tree_round_far.glb
--replace-model tree:FirA=tree_cone.glb,far=tree_cone_far.glb` shows the
repository's test trees (`scripts/make-test-trees.py`) for two kinds.

**What a tree's file must hold.** As a building's (above), anything else is
not read.

| Item | Rule |
|---|---|
| Frame | glTF's own: +Y up, metres (one unit a metre), **the origin at the foot**, where the trunk meets the ground (the engine puts it on the ground at the tree's place, upright on any slope); the trunk may reach a little below (the original's trees reach 0.2 to 1.0 under). No turn of its own: the engine turns each tree by its own random yaw (0 to 360 degrees) |
| Size | as the tree stands full grown; the engine scales each tree by its kind's three random sizes (x, y, z each 0.8 to 1.0 for most kinds; GFX-OBJ-1.4) and while it grows. The original's kinds are 6.7 to 14.3 high and 2.8 to 12.2 across; a crown may reach over the neighbouring fields (6 m apart) |
| Objects | one mesh (several nodes are allowed and drawn as one, at most 50); no `teamcolour` (a tree has no owner); a `ground` node is laid on the terrain as a building's (none needed). Points (`anchor_origin`) are read but not used |
| Faces | flat as authored. Both sides are drawn. In the wind every face is lit by its own normal as it moves (below), not by the file's normals; a mesh without normals is fine |
| Colour | as a building's: `TEXCOORD_0` into the base colour image (embedded PNG, its bytes the display colours) times `COLOR_0` RGB (the face's occlusion); the metallic-roughness image's green and blue as there (foliage at roughness 0.8 gets no highlight to speak of). Opaque: alpha is not read (no alpha-tested leaves) |
| Light | the game's sun and sky (GFX-VIEW-2.3) by day and night, the tree's shadow cast and received. The original's tree pass scales only the direct light by its vertex colour (GFX-OBJ-2.4); a project's tree is palette x vertex colour under the whole light, as a building |
| Far version | the same outline from the game camera, the same palette swatches, its origin at the same foot; it is drawn with the same turn and sizes. Fewer faces is the point (the brief: at most 250 triangles, the model at most 900) |

**What the engine does with it**, as with the original's trees otherwise:

- **Placed**: on its deposit's fine position on the ground, with the
  kind's own random turn and three sizes, drawn from the view's generator in
  the original's order (GFX-OBJ-1.4): a forest of project trees stands
  exactly where and how the original's would, turned and sized the same.
- **Growing**: scaled by `growth` from the sapling's size 0.1 to 1
  (100 seconds; ECO-OUT-6.2), re-placed every 20 ticks as the original's.
- **Wind**: the original's sway (GFX-OBJ-2.4): each point is pushed by
  saturate(0.003 |p|²) x the tree's height scale, along x by sin(0.35 pi x +
  t) and along z by cos(0.35 pi z + t) of the tree's place and the frame
  clock (a 6.28 s period; a point 10 m up moves 0.3 m, the foot not at all).
  The faces stay flat: each face is lit by the normal of the face as drawn,
  taken from the screen derivatives of its world position, so every face
  stays one plane with one normal while its corners move; the shared corners
  of two faces move alike (the push is a function of the point), so no gap
  opens. The shadow sways with the tree.
- **Felled**: tipped about its foot toward the woodcutter's left, about 81.6
  degrees over 2.4 s (GFX-ANIM-3.8a), then sunk straight down by its lying
  box's height over 1.8 s (3.8c). The model must stand being tipped. With
  `felled`, that model takes the tree's place the moment it lies (the tilt
  kept) and is the one that sinks; with `stump`, the stump stands from the
  start of the fall and goes with the tree. A tree felled before a game was
  loaded, whose woodcutter has left it, does not fall (3.8c1): it gets no
  felled model and no stump.
- **Many of them**: each tree is one entity whose meshes and material are the
  kind's shared ones (and the far version's), so the renderer batches a wood
  as it batches the original's trees; per frame the engine compares each
  tree's size on the screen with `far_below` and switches only the trees whose
  version changes.

A file given as `felled` or `stump` that cannot be read stops the start
with its name, as a map object's.

What it does not cover: alpha-tested leaves or a texture of a tree's own besides the palette; a
switch between whole graphics sets; a sound or effect at a project tree.

#### A map object

The other kinds of things lying on the map drawn with a project's models in
place of their landscape elements: the stonemason's stone piles, the grain
fields, the map's decorations (the small ones and the blocking rocks) and
the geologists' signs. A kind keeps its rules and its graphics name: a
blocking rock blocks its field as before, a decoration under a new road goes
as before, a sign stays under one as before. A tree kind's name does nothing
here.

**The names.** The rules name is the script's own (`dp_setName` for a
deposit, `dd_setName` for a doodad), spaces and brackets included;
`s2-app rules deposits` and `s2-app rules doodads` list them with their
graphics names.

| Kind | Rules names |
|---|---|
| Stone piles (the first set), by how many stones are left | 6: `StoneRessourceA06`, 5: `StoneRessourceA05`, 4: `StoneRessourceA04`, 3: `StoneRessourceA03`, 2: `StoneResourceA02`, 1: `StoneResourceA01` (the rules spell the first two without the double s). Each stone taken replaces the pile by the kind of one stone fewer on the same place, so each state is its own target; the last one sinks into the ground over 18 ticks when its stone is taken, by its model's own height |
| Stone piles (the second set, other maps) | the same with `!!!MED ` before: `!!!MED StoneRessourceA06` .. `!!!MED StoneResourceA01` |
| The grain field | `Field01`: one model, grown as the game grows a field: from size 0.2 at sowing to 1 when ripe (106.7 s), its width min(3 s, 1) and its height s (GFX-ANIM-3.8b, the trees' rule); harvested, it sinks as a pile |
| The geologists' signs | `Empty`, `Water`, `Coal (few)`, `Coal (medium)`, `Coal (much)`, `Iron (few)` .. `Iron (much)`, `Gold (few)` .. `Gold (much)`, `Granit (few)` .. `Granit (much)` |
| Blocking rocks and the gate | `rock 1` .. `rock 4`, `!!MED rock 1` .. `!!MED rock 4`, `((LAVA rock 0` .. `((LAVA rock 2`, `Gate01` |
| The other decorations (98) | `bush01`, `stone01` .. `stone04`, `stone01 grey` .. `stone04 grey`, `dead Tree 1`, `dead Tree 2`, `bones0` .. `bones3`, `grass01` .. `grass04`, `mushroom red`, `mushroom red big`, `mushroom brown`, `mushroom brown big`, `cactus01` .. `cactus04`, `high flower white big`, `high flower white`, `high flower red big`, `high flower red`, `high flower yellow big`, `high flower yellow`, `fern big`, `fern medium`, `fern small`, `swampthing01`, `swampthing02`, `swamp calmus 01` .. `03`, `agave big`, `agave medium`, `agave small`, `nettle`, `nettle big`, `nettle high`, `flower red`, `flower red big`, `flower red high` (and the same for `white`, `yellow`, `violet`), `grass translucent`, `grass translucent big dark`, `fingerpost E`, `fingerpost SE` .. `fingerpost NE`, `wreck`, `wreck big`, `shell`, `shell small`, `((LAVA fog`, `((LAVA fog high`, `((LAVA fog highest`, `((LAVA fog vertical`, `!!MED nettle`, `!!MED nettle big`, `!!MED nettle high`, `waterplant 1` .. `3`, `waterlily 1`, `waterlily 2`, `DoNotUse-Skull01` |

`s2-viewer --map-name MP_2P_Storm_Coast --3d --assets tests/models
--replace-model object:bush01=stones_1.glb --replace-model "object:Coal
(few)=sign_post.glb"` draws Storm Coast's bushes with the repository's
one-stone test pile (`scripts/make-test-objects.py`).

**A file that cannot be drawn stops the start.** Before the game starts the
engine reads every file that stands for an object, a figure or a file; one it cannot find or read ends the program
with a line that starts with the file's name as the replacement gives it
(`data/objects/my-mod/stones_6.glb: not found (...)`), not a hole in the map.

**What the file must hold.** As a tree's (above), anything else is not read.

| Item | Rule |
|---|---|
| Frame | glTF's own: +Y up, metres (one unit a metre), **the origin at the thing's place on the ground**: the engine puts it there, upright on any slope, and turns it about +Y by the kind's own turn. It may reach a little below the ground (the original's piles reach 0.04 to 0.15 under, the rocks several metres) |
| Size | as it stands (a field: ripe). The engine scales each instance by its kind's three random sizes and turns it by its random turn (GFX-OBJ-1.4: for most decorations a turn of 0 to 360 degrees and 0.8 to 1.2 on each axis; none for stone piles, the fingerposts and the gate). The original's sizes: a pile of six stones about 5 x 5 and 3.6 high, a field 1.1 x 1.3 and 1.8 high, a sign 2.0 high, a blocking rock up to 13 across |
| Objects | one mesh (several nodes are drawn as one, at most 50); no `teamcolour`, no `ground` patch. `anchor_origin` is read but not used |
| Faces | flat as authored; both sides drawn, each face lit by its own normal (a mesh without normals is fine) |
| Colour | as a tree's: `TEXCOORD_0` into the base colour image (embedded PNG, its bytes the display colours) times `COLOR_0` RGB (the face's occlusion); the metallic-roughness image's green and blue as a building's. The palette may be of any size: the trees' 512 x 320 and the map objects' 512 x 512 both work (a side that is not a power of two is stretched to one, so a uv finds the same swatch). Opaque: alpha is not read |
| Light | the game's sun and sky by day and night, as a project's tree: the instance's shadow cast (where its element casts one, as the original's) and received, no sway |

**What the engine does with it**, as with the original's kinds otherwise:

- **Placed**: where the original's instance stands (a deposit's fine
  position, a doodad's sample, a sign's field), with its turn and sizes drawn
  from the view's generator in the original's order (GFX-OBJ-1.4): a project's
  bushes stand exactly where and how the original's would.
- **A stone pile** shows the model of its state; when a stone is taken the
  pile of one fewer takes its place (a new instance, its own model); the last
  one sinks.
- **A grain field** grows from sowing to ripe as above, re-placed every 20
  ticks; the original's field shader also turns a young field green (GFX-OBJ-2.7):
  a project's field is not tinted, its colours are the palette's at every size.
- **Many of them**: each instance is one entity whose meshes and material are
  the kind's shared ones, so the renderer batches a thousand bushes as it
  batches the original's.

What it does not cover: the underwater haze of the original's rocks and signs
(GFX-OBJ-2.5: a project's rock under water is drawn without it); the young
field's green; the gate's water plane (`Gate_water`) and its frames; road
flags, border markers and buoys (player-coloured, the roads' and borders'
sheet), the ruins of buildings (the buildings'), animals; a far version (one
model at every distance: these are small and simple); alpha-tested leaves or
grass blades.

#### A figure

A settler kind drawn as a figure of a project's own: **rigid parts that turn
at their joints** (as a building's door turns), moved by **clips of its
own**. Nothing of the original's skeleton, skin or clips is used. It is whole
for the road carriers of every tribe; any other kind takes the same path (its
own motions, see the clip table below) but has not been looked at.

| Option | Meaning |
|---|---|
| the name | `Carrier` for the road carriers (of every tribe, on land; the donkeys stay the original's); for the others the job's good name the settler list uses (`Woodcutter`, `Constructor` the builder, `Bulldozer` the leveller, `Private` .. the soldiers' ranks) |
| `far` | a lighter file with the same nodes, points and clips, drawn while the figure is small on the screen. Default none: the model at every size |
| `far_below` | the far file is drawn while the figure's standing height on the screen is below this share of the view's height. Default `FIGURE_FAR_BELOW`, 0.04 (43 pixels of a 1080-pixel view: in the middle of the view a 2.15 figure is about 46 pixels high at the default zoom and 36 at the farthest, so the far file shows at the farthest zoom and along the far edge of the default's) |
| `clips` | the engine's clips played by clips of the file's own names, `(engine's, file's)`: `("Walk", "carrier_carry")` plays the file's `carrier_carry` where the engine wants `Walk` (one file clip may stand for several). Default none: the file's clips by the engine's names |
| `hand` | the node the carried ware hangs at when the file has no point `attach_hand` (a point is added under that node, with no move of its own; under a skinned file's bone it takes the bone's rest turn undone, so at rest the ware lies in the file's own axes at the bone's head, as a load piece made for the figure expects). Default none |
| `loads` | the figure's own load pieces: `(item, file)`, the carried item by the game's item name (`Wood`, `Plank`, `Stone`, `IronOre`, ...) and a `.glb` below the install. That item is drawn as the piece at the hand (its origin at the point, its axes the point's); an item without a piece as the game's. Default none |
| `own_load` | the figure's model holds its load (a log in the arms, a tool in the hand): no ware or tool is drawn at the hand; the figure still plays its carrying clips. Default false |
| `out_of_step` | each figure starts its looping clips at a phase of its own (one of 8, from its id), so figures of a kind are not in step; its looping clips (`Stand`, a carrying stand) are then drawn in held phases, as the walk. Default false: every figure in step |

**A skinned figure of rigid parts.** A file made as one mesh skinned to
bones, every vertex on one bone with weight 1 (as an art tool exports a
rigged figure), is cut at load into one part per bone: each bone's
triangles are moved into the bone's frame by its inverse bind matrix and
hang under it as a part of their own, so the bones' clips move them as a
rigid figure's nodes. A vertex with weights on several bones follows the
heaviest; smooth skinning is not drawn. A file without a skin is read as
before.

**An idle clip.** A file with no `Stand` clip, whose `clips` name none for it,
plays its clip named `idle` or ending in `_idle` (any case) for `Stand`.

`s2-viewer --map-name MP_2P_Storm_Coast --3d --assets tests/models
--replace-model figure:Carrier=figure.glb,far=figure_far.glb` draws Storm
Coast's carriers as the repository's box figure
(`scripts/make-test-figure.py`).

**A file that cannot be drawn stops the start**, with a line that starts with
the file's name as the replacement gives it: one that cannot be found or read, has
no mesh, more than 50 nodes, no clip `Stand` or `Walk`, or no point
`attach_hand` (`data/settlers/carrier.glb: no clip Walk`).

**What the file must hold.**

| Item | Rule |
|---|---|
| Frame | glTF's own: +Y up, **facing +Z**, the origin on the ground between the feet; made in game units (a carrier 2.15 high). The settlers' scale of 1.2 is **not** applied to it. The engine turns it once, half round, into the settlers' facing; the game turns it to its heading |
| Nodes | at most 50 (the shader's palette, as a building's); every mesh rigid on its own node, the nodes' tree the joints. The parts should overlap at the joints so that no gap opens in any motion. Empty nodes are points |
| Points | `attach_hand` (required): where the carried ware hangs, its pose taken from the playing clip every frame with nothing added (GFX-OBJ-7.2). The ware is the install's item model as the view holds it: its up along the point's +Y, a plank's or log's length along the point's Z, its grip at the point's origin. `anchor_origin` is read but not used |
| Clips | node animation (translation, rotation, scale; linear), **in real seconds**, named for the motions below. `Stand` and `Walk` are required; `Stand`, `Walk`, `StandCarry` and `WalkCarry` loop, the others play once. **One `Walk` (and `WalkCarry`) cycle covers 1.5 units of ground**: the feet planted on the ground travel back 1.5 units over the clip, whatever its length (the carrier's: 0.556 s, two steps) |
| Colour | as a building's: `TEXCOORD_0` into the embedded palette image times `COLOR_0` (the face's occlusion), roughness and metallic from the second image. **The owner's colour**: the faces whose corners' middle lies on the palette's `team` swatch (palette version 2: column 4, row 4, u and v 0.5 .. 0.625 in glTF's coordinates) are multiplied by the owner's player colour, as a building's `teamcolour` part (the swatch is white, so they show the player colour, shaded by their occlusion). No `teamcolour` node is needed |
| Far file | the same node names: each of its parts is moved by the model's node of its name, its vertices staying where the far file has them at rest. Its own points and clips are not read (the model's play for both) |

**What the engine does with it.**

- **The clip of the motion.** Each tick the game's clip choice
  (GFX-ANIM-3.1) gives a motion; the figure plays its clip for it:

  | The game asks | With a ware at the hand | Without |
  |---|---|---|
  | standing | `StandCarry` | `Stand` |
  | walking (also in the water) | `WalkCarry` | `Walk` |
  | taking up a ware | `Pickup` | `Pickup` |
  | putting it down | `PutDown` | `PutDown` |
  | another (a worker's `WorkLoop0` .. `2`, a soldier's `Hit`, a rowing carrier) | the base's name, once | the base's name, once |

  A motion the file has no clip for falls back to the plain one
  (`WalkCarry` to `Walk`, `StandCarry` to `Stand`), else to `Walk` while the
  settler moves and `Stand` at rest, looping; the program logs it once by the
  file's and the clip's name (`figure carrier.glb: no clip PutDown, drawn with
  Stand`). Never a rest pose, never a crash. The original's random
  idle clips (GFX-ANIM-3.3) and the clips' sound events are not played for a
  figure.
- **The walk does not slide.** `Walk` and `WalkCarry` are not played by the
  clock but by the ground the figure covers between two frames, one cycle
  per 1.5 units, so a carrier slowed on a slope or on the slow free walk steps
  slower in the same measure. The cycle is drawn in 32 phases (at the full
  walk, 2.7 units a second, a phase lasts 17 ms, a frame at 60 frames a
  second); each phase is one pose shared by every figure in it.
- **What stays the engine's**: the place between ticks (GFX-ANIM-4.1), the
  heading and its turn, the stepping aside (4.3), the in-water test, the
  dying sink, the pick box (UI-GAME-9.3), the seen marks, "inside a building
  nothing is drawn", the boat of a rowing carrier.
- **Light**: as a replaced map object (flat faces, the game's sun and
  sky by day and night, shadows cast and received).
- **Cost.** The engine merges a figure's parts into one mesh per version
  (model, far) and kind (plain, owner's colour), each vertex bound with
  weight 1 to its node's matrix: the trial's carrier is two drawn meshes,
  880 triangles (its far file 244), against the original's one skinned mesh
  of 1,700 to 2,400. Every figure in the same pose (a looping clip, a
  walking phase) and of the same owner shares its meshes' materials, and
  those poses are kept once made, so the renderer draws them in batches and a
  walker moving from phase to phase makes no new material; the original's
  settler has colours of its own (GFX-OBJ-3.2) and is drawn on its own. A
  play-once clip (`Pickup`, `PutDown`) takes a pose of its own. Measured on
  a late Storm Coast game (about 960 settlers, the frame benchmark's scene):
  10.7 ms a frame with the carrier against 10.4 ms with the original's.

What it does not cover: a skinned figure (a skin bound to the original's
skeleton and moved by its clips); the
original's per-figure colour variety (every figure of a kind and owner is
the same); the donkeys, ships and animals; clips' sound and particle events;
the original's idle variants; any motion beyond the clip table above (the
work, fight and dying motions of other kinds fall back as described). The
donkeys stay the original's; animals and ships take figures of their own
(next).

#### Animals and ships

An animal kind, and the ships of every tribe, drawn as a figure of a
project's own: the same file and the same drawing as a settler's figure
(above), but **holding nothing**. Not part of the original game; with no
such replacement every animal and ship is the install's, and nothing of
this is computed.

```rust
let mut deer = ModelReplacement::animal("Deer", "data/animals/my-mod/deer.glb");
deer.options.out_of_step = true;
let mut ship = ModelReplacement::ship("data/ships/my-mod/ship.glb");
ship.options.clips = vec![("Walk".into(), "sail".into())];
Extensions { models: vec![deer, ship], ..Default::default() }
```

From the command line: `--replace-model animal:Deer=deer.glb` and
`--replace-model ship:Ship=ship.glb` (`Ship` is the only name).

| Item | Rule |
|---|---|
| the name | an animal kind's `an_setName`: `Deer`, `Rabbit`, `Elk` (`s2-app rules animals` lists them, a project kind's own too); the ships have one figure for every tribe |
| options | `far`, `far_below`, `clips` and `out_of_step` as a settler's figure's. `hand`, `loads` and `own_load` are a settler's only: set on an animal or a ship they stop the start, naming the option |
| the file | as a settler's figure's, without the point `attach_hand` (it is not asked for and not read): at most 50 nodes, the clips `Stand` and `Walk`, facing +Z, the origin on the ground (a ship's: at the waterline, where it floats), made in game units, the palette's `team` swatch taking the owner's colour |
| its motions | an animal: `Walk` while it walks (by the ground covered, one cycle per 1.5 units, as a settler's), `Stand` at rest, `Dying` once from the tick the hunter's shot starts until the game removes it (GFX-ANIM-5.2; a file without `Dying` stands, logged once). A ship: `Walk` while it sails (by the ground covered, as above), `Stand` at rest |
| the owner's colour | a ship's team swatch takes its owner's player colour; an animal has no owner, its swatch stays as the palette has it |
| what stays the engine's | the place between ticks and the heading (GFX-VIEW-4.2), the shot's timing, a launched ship's bobbing (GFX-ANIM-7.2), the pick box of an animal (its figure's size) |
| a ship being built | the install's site model, until the ship is finished; finished on land, the figure stands there unbobbed; launched, it floats and bobs. The site model can be replaced on its own as a model file of the install (below) |
| the rowing carrier's boat | not this target: the boat is the install's item model, drawn as an item at the carrier, and is replaced as a model file of the install (below); it takes no owner's colour, as the install's |

What it does not cover: the original's animal and ship clips' sounds; the
donkeys; a ship's sails or crew as separate things.

#### A model file of the install

One model file of the install, named by its path below it (any case, either
slash), drawn as a project's wherever the game draws that file: the road
flag, a border stone or buoy, the headquarters, a building's site model. The
game decides as before its family (its owner's colour, its shadow) and its
light; only the file read changes. From the command line:
`--replace-model file:data/map/objects/flag.GR2=data/objects/my-mod/flag.glb`.
A file that cannot be read stops the start with its name, as a map object's.

**What the file must hold**: as a map object's model (glTF +Y up, the
origin where the original's file has its own, made in game units, one
palette image). It is drawn with no clips: a
model the game animates by the original's skeleton (the settlers, the
animals, the ships) cannot be replaced this way (the figure targets draw
settlers, animals and ships); the original's
levels of detail of the file are still read for a building's house box.

### Asset folders

```rust
let dir = s2_assets::GameDir::from_env()?
    .with_overlay("my-mod/assets")      // data/buildings/..., data/sound/...
    .with_overlay("my-mod/hd-textures"); // wins over the first
let file = dir.find("data/sound/menu.wav")?;  // the folder's, else the install's
let (rules, _) = s2_rules::load(&dir)?;       // property scripts come through the folders too
```

A file in an asset folder must have the original's format (`FMT-*` specs,
read by `s2-assets`): a `.dds` texture, a `.gr2` model, a `.wav` sound. The
one exception is a replaced model, a `.glb` (above).
Scripts, texts and fonts wrapped in rc00 (FMT-RC) are unwrapped with the
key of their own name, so a replacement of those may be plain or wrapped.
A map in an asset folder (`data/maps/<any folder>/<name>.s2m`, with its
`<name>.bmp` preview beside it) is a free game map of the project: listed
in Select Map (but in folders named `campaignMaps` or `tutorialMaps`) and
found by its name (`--map-name`, `s2_assets::find_map`). Saves are found by
their own paths (`--save`), not through the folders.

### A set of the project's own

A content set is a folder laid out like the install (`data/...`, any case)
that the game starts from, so a project can run with no file of the
original present. Not part of the original game.

```rust
let extensions = Extensions {
    content: Some("content".into()), // content/data/maps/..., content/data/language/gb/...
    ..Extensions::default()
};
s2_viewer::run_with(true, extensions)
```

Where the set comes from: `Extensions::content`, else `--content <dir>`,
else, in a project's program (`Extensions::project_name` set), a folder
named `content` beside the program that holds a `data` folder
(`s2_assets::CONTENT_FOLDER`, `s2_assets::content_beside`; OpenS2X itself
does not look there: an unpacked folder must not change its rules); the
headless tool and the crates as libraries take `S2_CONTENT_DIR`
(`GameDir::from_env`) or `GameDir::of(install, Some(set))`.

- **Without an install** the set is the root of every file. With a set the
  game asks for no game folder and shows no message about one; an install
  named by `--game-dir`, `S2_GAME_DIR` or the settings' `game_dir=` is
  still used.
- **With an install** the set lies over it as the first asset folder: the
  set's files win, the install's fill in, and the other asset folders win
  over the set.
- **Maps**: every `.s2m` below the set's `data/maps`, in any folder of the
  project's own, is a free game map in Select Map, sorted with the
  install's (UI-MENU-2.1); its preview is the `.bmp` of the same name
  beside it. Folders named `campaignMaps` and `tutorialMaps` are left out of
  Select Map. `s2_assets::s2m::write` writes a map in the layout the reader
  takes (it computes nothing: field states and continents are the map's).
- **What the set lacks** gives a plain stand-in and one line in the log
  (`stand-in (<kind>): <file>: <why>; <stand-in>`), never a stop. Once the
  start or a map's load has settled (60 frames without a new one) the log
  lists them all by kind and count (`stand-ins so far (N):`):

| Kind | Stand-in |
|---|---|
| interface sheet (`gfx/*.dds`) | one plain colour for the whole sheet (backgrounds dark, buttons lighter): every cell keeps its size, so its buttons take clicks |
| font | our own pixel font (`s2_assets::pixel_font`: capitals, digits, the common signs, small letters drawn as capitals) |
| text file (`data/language/gb/*.txt`) | none: a label's key is shown as written (UI-GAME-1.3) |
| model or motion (`.gr2`) | nothing drawn in its place (or its other version where the game has one: a far or a near one) |
| texture of the 3D view | a flat colour |
| sound | silence |
| table (`settings/*.xml`, `*.bin`, `character/settler_config.xml`) | its entries left out: the drawing's defaults (the day's light without a day table) |
| the rules' property scripts | none: the map is shown, but there is no game |

**The test set of our own** (`tests/fixtures/content-test`) is the least
that lets the program start with no original present, show its menu, list
a map and open it: a 40 x 40 meadow map with a hill (`data/maps/own/`
`Test_Meadow.s2m` and its preview), the menus' texts in our own words
(`controls.txt`) and the pixel font under the five font names. Every byte
is made by code (`crates/viewer/src/content.rs`); a test checks the folder
against it. `s2-viewer --write-test-set <dir>` writes it anew;
`OpenS2X --content tests/fixtures/content-test` starts from it.

What a start from the test set alone does today (the Windows build,
2026-11-29, no install on the PC's paths): the game opens at the main menu
without asking for a game folder, on plain-coloured sheets with the pixel
font. The free game page shows `Test_Meadow` with its preview, its size
(40 x 40) and its two players; every label reads in words. Starting the
free game opens the map: the meadow green, the hill shaded, no interface
and no game, because the rules still need the original's property scripts.
The viewer (`s2-viewer --content tests/fixtures/content-test --map-name
Test_Meadow`) shows it in 2D with its start places and in 3D. The log
lists 58 stand-ins at the menu (47 interface sheets, 5 text files, 5
tables, the rules) and 64 with the map open (with 5 textures and the day
table). A set of rules of the project's own is the next step; there is no
map maker yet.

### The game with extensions

```rust
use s2_viewer::bevy::prelude::*;
use s2_viewer::{Extensions, RenderOptions};

fn main() -> std::process::ExitCode {
    s2_viewer::run_with(true, Extensions {
        rules_overlays: vec![overlay],
        asset_folders: vec!["my-mod/assets".into()],
        render: RenderOptions { shadow_map_size: Some(4096), ..default() },
        plugins: vec![Box::new(|app: &mut App| {
            app.add_systems(Update, my_hud);
        })],
        ..default()
    })
}
```

`crates/viewer/examples/extended.rs` is this program (built by `cargo test`
on every CI run). `s2_viewer::run(true)` is `run_with(true,
Extensions::default())`. From the command line, `--assets <dir>` and
`--rules-overlay <file>` (both repeatable) add to the extensions of either.

Every field of `Extensions` has a default that adds nothing; set the ones
you use and end the literal with `..Default::default()`, so a release that
adds a hook does not break the build.

`RenderOptions` and their defaults (the game's):

| Field | Default | Meaning |
|---|---|---|
| `shadow_map_size` | `None` (from SHADOW QUALITY, GFX-VIEW-2.5 d) | texels per side; `Some(0)` turns shadows off |
| `shadow_cascades` | 2 | Bevy shadow cascades (docs/shadows.md) |
| `anisotropy` | 8 | anisotropic filtering of the repeating textures |
| `clear_color` | `[0.02, 0.03, 0.06]` | the colour behind everything |
| `shadow_filter` | `ShadowFilter::Hardware2x2` (GFX-VIEW-2.5c) | the map camera's shadow filter; `ShadowFilter::Gaussian` is Bevy's wider filter, soft edges over several texels |
| `water_mirror` | `true` | `false`: the water never mirrors the map |
| `smooth_day_light` | `false` | `true`: the day's light (sun, shadows, the materials' light) is drawn anew every frame it changes at all, not only after a tenth of a degree, so a low sun's shadows move smoothly |
| `shadow_map_scale` | `None` (the profile's size) | the profile's shadow map size (`SHADOW QUALITY`) times this factor, at most `MAX_SHADOW_MAP` (8192); the Shadows switch, quality 0 and shader detail 1 still turn shadows off. `shadow_map_size` wins when both are set |

A project that draws sharper or softer shadows than the original
sets them like this; the engine page keeps its say over whether
shadows are drawn at all:

```rust
render: RenderOptions {
    shadow_filter: s2_viewer::ShadowFilter::Gaussian,
    shadow_map_scale: Some(2), // 2048 at SHADOW QUALITY 0.75, 4096 at 1.0
    ..default()
},
```

The viewer's own shaders read the shadow map through Bevy's lookup
(`fetch_directional_shadow`), so the filter acts on the ground, the
objects and the water alike.

### Bevy's derives in a project

`s2_viewer::bevy` is the viewer's Bevy, enough for
`use s2_viewer::bevy::prelude::*` and every type and function. The derive
macros (`Resource`, `Component`, `Message`, `SystemParam`, `Event`) do not
see the re-export: they look in the project's own `Cargo.toml` for a
dependency named `bevy` (or `bevy_ecs`) and write their paths through it.
So a project that derives them names Bevy itself, at exactly the viewer's
version and without default features (the viewer turns on the features it
needs; Cargo merges them into the one build):

```toml
[dependencies]
# vX.Y.Z: the latest release tag (docs/releasing.md, "Pinning a release").
s2-viewer = { git = "https://github.com/Jensenzo/OpenS2X", tag = "vX.Y.Z" }
# The viewer's exact Bevy (crates/viewer/Cargo.toml); moves with the tag.
bevy = { version = "=0.20.0", default-features = false }
```

```rust
use bevy::prelude::*; // the same crate as s2_viewer::bevy

#[derive(Resource, Default)]
struct Switches {
    follow_camera: bool,
    music: usize,
}
```

The example program derives `Resource` this way; inside the viewer's
package the name `bevy` is the viewer's own dependency. A different
version of Bevy is a second, separate crate: its resources and plugins do
not meet the viewer's app, and the build fails or the plugin never runs.
Check the version when moving to a new tag.

**A project's own Bevy UI** is drawn by the viewer's interface shader, which
blends on stored 8-bit values as the original does (GFX-VIEW-2.6 c,
`docs/colour.md`): colours and pictures mean what they mean in Bevy, an opaque
pixel comes out as in plain Bevy, and a translucent one mixes with the stored
value under it, as the game's own windows and the paused view's layer do. A
`UiMaterial` of a project writes linear light like any Bevy material; to blend
like the rest it encodes its colour itself (`linear_to_srgb` of
`bevy_render::color_operations`, as the viewer's ship window does).

### Menu entries and pages

```rust
use s2_viewer::extend::{MenuEntry, PageWidget};

fn page(world: &World) -> Vec<PageWidget> {
    let switches = world.resource::<Switches>();
    vec![
        PageWidget::Caption("Extended".into()),
        PageWidget::Toggle {
            label: "Follow camera".into(),
            value: switches.follow_camera,
            on_change: Box::new(|world, on| world.resource_mut::<Switches>().follow_camera = on),
        },
        PageWidget::Choice {
            label: "Music".into(),
            options: vec!["Original".into(), "Own".into(), "Shuffle".into()],
            index: switches.music,
            on_change: Box::new(|world, n| world.resource_mut::<Switches>().music = n),
        },
        PageWidget::Button {
            label: "Defaults".into(),
            on_click: Box::new(|world| *world.resource_mut::<Switches>() = Switches::default()),
        },
    ]
}

Extensions {
    menu: vec![MenuEntry { label: "EXTENDED".into(), page: Box::new(page) }],
    ..Default::default()
}
```

| Item | What |
|---|---|
| `Extensions::menu: Vec<MenuEntry>` | the entries; default none (the main menu is the original's) |
| `MenuEntry { label: String, page: Box<dyn MenuPage> }` | the button's label, also the page's title |
| `trait MenuPage: Send + Sync { fn widgets(&self, world: &World) -> Vec<PageWidget> }` | the page's rows from the top, asked for every frame the page is on screen; any `Fn(&World) -> Vec<PageWidget>` is a page |
| `PageWidget::Caption(String)` | a row with its text alone |
| `PageWidget::Toggle { label, value: bool, on_change: OnChange<bool> }` | Off and On, as INFORMATION WINDOW |
| `PageWidget::Choice { label, options: Vec<String>, index: usize, on_change: OnChange<usize> }` | the options three to a line, as AUTOSAVE |
| `PageWidget::Button { label, on_click: OnClick }` | the dialogs' 152 x 22 button |
| `PageWidget::PageBreak` | the rows after it start the page's next part |
| `OnChange<T> = Box<dyn FnOnce(&mut World, T) + Send + Sync>`, `OnClick = Box<dyn FnOnce(&mut World) + Send + Sync>` | run with the app's world after the frame's menu actions, before the page is asked for its rows again |

**The main menu.** The entries take the two empty rows of UI-MENU-1.2
between CREDITS and EXIT, at (700, 450) and (700, 500) of the parchment,
on the same 208 x 32 bars in `font_big_white` (capitals only); the original
buttons keep their places. Two entries fit: the column has no other free
row above EXIT, so further entries are left out with a warning in the log.
Below EXIT the scroll has room for one more row, (700, 600), above the
footer line of the captions hook; a later release can open it (and a
page of further entries behind it) if a project needs more than two.

**The page** is the menu dialog of the settings pages (the XXL panel
centred, the label as its title) with the rows of UI-MENU-4.1: from y 72
stepping 32 px, the label at x 24 in the headings' font and colour, the
values from x 168 (Off and On at 168 and 268; a choice's options 100 px
apart, three to a line, lines 24 px apart, 32 px of the page per line), the
chosen value yellow, a button's bar at x 168. Eleven rows fit (down to y
424). **A longer page** is shown a part at a time: a row that
would reach past y 424 starts the next part, and so does a
`PageWidget::PageBreak` (a project breaks before each section; breaks at
the start, the end or twice make no empty part). A page of more than one
part has a switch at its foot, y 436: `<` at x 168, `n/m` at 218, `>` at
268, in the body font, an arrow greyed at either end; a click shows that
part's rows from y 72. The part shown is the viewer's (`MenuState::page_part`,
the first whenever the page is opened), each row keeps its index for its
callback. The original's settings pages switch by their tab row instead,
which has a picture per page; the switch is a project's look of its own.
A page that fits shows no switch, as before. BACK at (50, 480) returns to the main menu; ESC, the
mouse and the click sound behave as on the settings pages.
`--menu-screen extension` opens the first page (for screenshots).

### Captions

```rust
Extensions {
    captions: Captions {
        start_screen_title: Some("EXTENDED - BUILT ON OPENS2X".into()),
        main_menu_footer: Some(format!("extended example, OpenS2X {}", env!("CARGO_PKG_VERSION"))),
    },
    ..Default::default()
}
```

| Field | Default | Where |
|---|---|---|
| `start_screen_title: Option<String>` | `None` | the start screen (UI-MENU-0.2), in `font_big_white` and the colour of the game's title line (229, 209, 196), its top-left at (210, 496) of the parchment: left-aligned, one line above `!SplashText0` (210, 520), below the picture's logo |
| `main_menu_footer: Option<String>` | `None` | the main menu, in `dark_system` (the parchment's small dark text), its right end at x 908 (the right edge of the button column) and its top at y 672: on the scroll between EXIT and the scroll's roll |

Positions are of the 1024 x 768 parchment, which is centred on the screen
(UI-MENU-1.1). Each is one line; nothing wraps it.

### Films at start-up

```rust
Extensions { skip_launch_films: true, ..Default::default() }
```

`skip_launch_films: bool`, default `false`. The game started plainly (no
`--menu`, `--menu-screen`, map or save) shows the intro (UI-MENU-0.1; the
three publisher films are never shown, a project decision of OpenS2X),
then the start screen. With `true` it opens at the start screen; START
leads to the main menu as always. The music of the start screen (the main
theme, SND-3.1) starts at once instead of after the intro.

### Music

```rust
use s2_viewer::extend::{CurrentSettings, MusicSlot};

fn music(mut slots: MessageReader<MusicSlot>, settings: Res<CurrentSettings>) {
    for slot in slots.read() {
        match slot {
            // Menu, Credits, Tribe(t), Battle(on), Briefing, Jingle(won):
            // play the project's track for it at
            // settings.get().music_volume().
            MusicSlot::Jingle(won) => { /* once, then silence */ }
            MusicSlot::Briefing => { /* looping */ }
            _ => { /* the others; a later slot lands here too */ }
        }
    }
}

Extensions {
    music_external: true, // the viewer's player silent
    plugins: vec![Box::new(|app: &mut App| { app.add_systems(Update, music); })],
    ..Default::default()
}
```

| Item | What |
|---|---|
| `#[non_exhaustive] enum MusicSlot { Menu, Credits, Tribe(u8), Battle(bool), Briefing, Jingle(bool) }` | a Bevy message (Bevy 0.17 and later call buffered events messages: `MessageReader<MusicSlot>`), sent in the frame the viewer's player starts or stops a track (SND-3): `Menu` the main theme (start screen and menus), `Credits`, `Tribe(t)` each new track of the in-game playlist with the tribe whose set it is from (0 Roman, 1 African, 2 Chinese), `Battle(true)` when the battle loop starts while the player fights, `Battle(false)` when it stops 20 s after the last fight (SND-3.4; a `Tribe` follows as the playlist goes on). Since 0.10.0 the mission interface's music (SND-2.2, CAM-3.6): `Briefing` when the book dialog (a briefing or debriefing) opens over the game, its music looping until the next slot (a `Tribe` when the book closes), and `Jingle(won)` when the end dialog (or the victory or defeat screen) appears, `true` won, `false` lost, played once with nothing after it until the next slot; the end dialog wins over a book. Nothing is sent while the music goes on unchanged (from the main menu to the settings, say), nor during the intro film (its own sound). Non-exhaustive: a `match` needs a `_` arm, so a later slot is no breaking change |
| `Extensions::music_external: bool` | default `false`: the viewer plays the original's music. `true`: its player keeps every track and its timing (so the messages come exactly as without it) at volume 0 |
| `CurrentSettings` | a resource the viewer keeps (`Res<CurrentSettings>`): `get()` is the player's `Settings` as they are now, read only; it changes (Bevy's change detection) only when a setting does |
| `Settings::music_volume() -> f32` | the music volume of the sound settings (SND-5.1, 0 to 1), the volume the original's music plays at (SND-7.1) |

The playlist's order, the gap between tracks and the battle loop's hold
are the viewer's (SND-3.3, 7.2); a project that wants its own track
lengths can keep playing its track over a `Tribe` and change only on
`Battle` or `Menu`.

### Camera

```rust
use s2_viewer::extend::CameraFollow;

fn drift(time: Res<Time>, mut switches: ResMut<Switches>, mut follow: ResMut<CameraFollow>) {
    if follow.cleared {
        switches.follow_camera = false; // the player took the camera back
    }
    if !switches.follow_camera {
        if follow.target.is_some() {
            follow.target = None;
        }
        return;
    }
    let at = follow.target.unwrap_or(Vec3::new(64.0, 0.0, -64.0));
    follow.target = Some(at + Vec3::X * time.delta_secs());
}
```

`CameraFollow { target: Option<Vec3>, cleared: bool }` is a resource the
viewer keeps (default: no target). While `target` is `Some`, the 3D camera
keeps the point at the screen's centre, every frame, at the zoom and turn
it has; the point is in Bevy's world coordinates (those of the scene's
`Transform`s, so a mover's `GlobalTransform` can be followed), and its
height is not used: the camera keeps to the ground as always
(GFX-VIEW-3.3). The player's own camera input takes the camera back: the
arrows, the middle button's drag, the wheel, the zoom and turn keys, the
minimap, a jump to a message or home (H), the look mode (the right button)
and following a settler with O. Then `target` becomes `None` and `cleared`
is `true` for one frame (every system sees it once). A project that sets a
new point after `cleared` takes the camera again. The 2D view (debug) is
not moved.

**O and a project's follow.** O pressed while the project's point is
followed ends the project's follow (`cleared`), as above. The other way
round, a point the project sets while O already follows a settler (the
project followed no point in the frame before: a Ctrl-click on a ware, say)
ends O's follow (GFX-VIEW-3.7, as PAGE UP from behind would): the normal
camera goes on from O's eye and follows the point, without `cleared`. So a
project that wants O to keep the camera sets no point while O follows; one
that sets a point every frame after `cleared` takes it back from O at once.
Without a project's point, O is as without the hook.

### Drawing the map otherwise

A project that draws the map in a way of its own does it with a Bevy plugin
(`Extensions::plugins`) and these points. Each is off by default: unused,
nothing of it runs and the pixels are the game's. They only draw: no game
state and no command passes through them.

| Item | What |
|---|---|
| `Extensions::surface_pipeline` (`SurfacePipeline`) | called once for each render pipeline of the map's surfaces (`Surface::Object`, `Terrain`, `Water`), after the game has set it up: the project's own vertex or fragment shader (a `Handle<Shader>` it has added), shader definitions, blend state. Never called for the shadow map and the prepasses |
| `Extensions::surface_prepass` (`SurfacePipeline`) | the same word for the shadow map's and the prepasses' pipelines only (the objects', and the ground's prepass where a camera has one; such a pipeline may have no fragment stage): a project's own vertex shader there, so what its vertex shader moves in the drawn pass (a waving flag's cloth) casts its shadow where it is drawn. Default none: the game's |
| `SceneValues` (a resource the project inserts) | `vec4` values its surface shaders read: the three surfaces bind one read-only storage buffer (group 3: objects binding 10, terrain 15, water 9) with the light's three `vec4` and then these |
| `Extensions::day_light` (`DayLightHook`) | called with the hour (0 to 24) and the day table's `DayLight`; what it returns lights the map: the sun, the ambient light, the shadow map's direction, the background and the sky. Called each frame of a map with a day table and once when a map's scene is built, so it should be quick; weather or an hour held still is the project's own state in the closure |
| `MapFrame` (a system parameter) | what the map view draws this frame, read only: whether the map is shown, which map load it is, the hour, the light, the game's seconds and tick, the map's rectangle, the ground's height at a point, the water's, the terrain layers' rules names in the shader's order, and the buildings with their places, turn, flags and whether they are occupied, working and explored; the build places (`build_places()`: every field the build help marks, the pointer's included, with its `BuildClass` (`Flag`, `Small`, `Medium`, `Large`, `Mine`, `Harbor`; non-exhaustive) and its point on the ground), or one field's `build_class(field)` and `field_place(field)`. Each is worked out when asked; ask for the buildings and the build places once a tick |
| `MapFrameSet` (a system set in `Update`) | after the frame's light and cameras are set, before `SceneValues` go to the shaders: where the project's drawing systems belong |
| `MapCamera`, `MapSun` (marker components) | the map's 3D camera and the light whose shadow map the surfaces read: for components of Bevy's or the project's own (a camera's filter, its prepasses: the ground and the objects draw the depth and normal prepass of a map camera that has one, the normal the surface's own; a camera of the game's has none) |
| `RenderOptions::water_mirror` | `false`: the water never mirrors the map, whatever the settings say |
| `RenderOptions::smooth_day_light` | `true`: the light drawn anew at every change of it |

A pass of its own over the finished 3D picture is a system in Bevy's
`Core3d` schedule, in `Core3dSystems::EarlyPostProcess` and before
`bevy::ui_render::ui_pass`. The map camera's picture is a float texture of
**stored** values (GFX-VIEW-2.6 c1: display values, not linear); the game
turns it to linear after the interface is drawn.

```rust
/// Follows the map's drawing: here the shaders' clock and the hour.
fn my_values(map: MapFrame, mut values: ResMut<SceneValues>) {
    if map.shown() {
        values.0 = vec![[map.seconds(), map.hour(), 0.0, 0.0]];
    }
}

Extensions {
    surface_pipeline: Some(Box::new(|surface, pipeline| {
        if surface == Surface::Water {
            if let Some(fragment) = pipeline.fragment.as_mut() {
                fragment.shader = MY_WATER; // a uuid_handle! of the project's
            }
        }
    })),
    day_light: Some(Box::new(|hour, light| DayLight {
        shadow_intensity: if hour < 6.0 { 0.0 } else { light.shadow_intensity },
        ..light
    })),
    plugins: vec![Box::new(|app: &mut App| {
        app.init_resource::<SceneValues>()
            .add_systems(Update, my_values.in_set(MapFrameSet));
    })],
    ..Default::default()
}
```

**What is not stable.** A shader put in with `surface_pipeline` or
`surface_prepass` reads the bindings, the vertex layout and the stage
outputs of the one it replaces, so it begins as a copy of the game's shader
(`crates/viewer/src/render/shaders/object.wesl`, `object_shadow.wesl`,
`terrain.wesl`, `terrain_prepass.wesl`, `water.wesl`). Those may change in every release, also without an entry in
`docs/breaking.txt`: compare the copy with the new version's at each update,
and check it with a picture (a shader that does not compile draws nothing of
its surface; the log names the error).

### Effects at settlers at work

The original plays particle effects (`.pfx` scripts, GFX-OBJ-8.3a) at a
building's status, at a collapse, and at two settlers' work: the
leveller's and the forester's work loops start `StoneDust`; a builder's
hammering and a woodcutter's chopping have sounds only (GFX-OBJ-8.3b). A
project adds effects of its own at settlers at work:

```rust
effects: vec![s2_viewer::EffectRule {
    effect: "data/scripts/effects/StoneDust.pfx".into(), // or a project's own
    profession: "good_constructor".into(),               // the builder
    work_loop: Some(0),                                  // WorkLoop0: hammering
}],
```

| Field | Meaning |
|---|---|
| `effect` | the `.pfx` script's path in the game data, of an asset folder (a project's own effect) or the install |
| `profession` | the settler's profession by its script name (`good_constructor`, `good_woodcutter`, ...) |
| `work_loop` | the work loop it plays during (`WorkLoop<n>` of GFX-ANIM-3.8: 0 is the builder's hammering and the woodcutter's chopping); `None` any |

Each rule plays at every settler of that profession, any player's, while
the logic asks for that work loop (`SettlerView::request`): the effect
starts at his feet as drawn when the loop begins, is played on the
animation clock (game time) as the original's effects are, with the
original's particle texture, and is gone when the loop ends or he is no
longer drawn. Each particle takes the colour the effect file gives it (its
start colour times its colour curve) over its texture cell, as the
collapse dust does (until 0.11.2 a project's particle was drawn
white, so it showed its cell's own colour): a wood-coloured chip is a
`.pfx` with a brown start colour on a light cell. Render side only: nothing of it is game state, and with no
rules the system is not even in the app. `crates/viewer/examples/extended.rs`
plays `StoneDust` at the builders.

What it does not cover:

- **Normal maps on objects**: the object shader takes no
  project textures yet.
- **Animation crossfades**: clips still cut as the original's.
- **Effects at other moments** than a settler's work loop (a felled tree's
  fall, a finished building).

### The interface

A project draws parts of the interface itself, in its own Bevy systems,
while the engine keeps what they do: their keys, their state, what opens
and closes them, the commands they send.

```rust
use s2_viewer::extend::{
    BarButton, InterfaceClaims, InterfaceCommand, InterfacePart, InterfaceScreen, InterfaceState,
};

fn speed_sign(
    state: Res<InterfaceState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut claims: ResMut<InterfaceClaims>,
    mut sent: MessageWriter<InterfaceCommand>,
) {
    let in_game = state.screen == InterfaceScreen::Game;
    // ... draw "SPEED {state.speed}" in the box [1780, 10, 130, 40] ...
    claims.boxes = if in_game { vec![[1780.0, 10.0, 130.0, 40.0]] } else { vec![] };
    if in_game && keys.just_pressed(KeyCode::F8) {
        sent.write(InterfaceCommand::Bar(BarButton::Speed));
    }
}

Extensions { interface: vec![InterfacePart::Speed], ..Default::default() }
```

| Item | What |
|---|---|
| `Extensions::interface: Vec<InterfacePart>` | the parts the project draws. Default none: the engine draws every part, as the original. A part named here is left out of the engine's drawing and takes no clicks; it is still open or closed as in the game, and `InterfaceState::open` says which |
| `enum InterfacePart` | `MainMenu` (the main menu's page), `Options` (the settings pages), `SaveLoad` (the save and the load screens), `Bar`, `Speed` (the speed's sign beside the bar), `Messages`, `Minimap` (the small map's window), `BuildMenu`, `BuildingWindow`, `Stock`, `Distribution`, `Transport`, `Statistics` (the player and the production statistics), `MilitarySettings`, `BuildHelp` (the construction view's icons over the fields; its switch, the labels, the cursor's sprites and the click that opens the build menu stay the engine's; `MapFrame::build_places` says where marks go), `FlagWindow` (an own flag's window), `GameMenu` (the game menu over the game), `Leave` (the dialog that asks whether to leave). Non-exhaustive |
| `InterfaceState` (a resource, read only) | `screen: InterfaceScreen`, the screen the player is on (`Film`, `Start`, `MainMenu`, `SinglePlayer`, `Options { page, in_game }`, `Credits`, `GameMenu`, `Save`, `Load { in_game }`, `Leave`, `ProjectPage(n)`, `Game`, and `Loading` while a game started from the menus is read behind the loading picture); `open: Vec<InterfacePart>`, the parts open now; `building_window: Option<((x, y), page)>`, the building whose window is open; `speed` (1 to 3) and `paused`; `construction_view`, whether the build help is on; `hovered: Option<(x, y)>`, the field under the pointer (none off the map and over the interface, the project's claimed boxes included); `build_menu: Option<(x, y)>`, the field whose build menu is open (what fits there: `MapFrame::build_class`); `flag_window: Option<(x, y)>`, the flag whose window is open; `saves: Vec<String>` and `save_choice: Option<usize>`, the save or the load screen's rows by name and the chosen one, while one is open. Changed only when something in it changes. Non-exhaustive: a test builds one from `InterfaceState::default()` |
| `InterfaceClaims` (a resource the project writes) | `boxes: Vec<[x, y, width, height]>` in the interface's pixels from the window's top-left. Over a box the left button's press, the right button and the wheel do not reach the map, as over the original's own windows; the map's tooltip and the pointer's field sign are not shown there. Default none. Non-exhaustive: the project sets `boxes` on the resource |
| `InterfaceCommand` (a Bevy message the project writes) | done in the frame it is read, as a click on the original's button is, with its sound, checks and refusal box: `Game(Command)` (build, a road, tear down, stop work, a store's wares in and out, an expedition, coins and soldiers, the distribution, the transport order, the military settings; the player's own commands only), `Bar(BarButton)` (`MissionTarget`, `Speed`, `ConstructionView`, `Statistics`, `Minimap`, `Configuration`, `Messages`, `GameMenu`), `Open(part)` for `Stock`, `Distribution`, `Transport`, `Statistics`, `MilitarySettings`, `CloseWindow`, `CloseDialog`, `Focus { x, y }` (the camera over a field), `StartRoad { waterway }` (the flag window's first two buttons: a road, or a waterway at a flag on the coast, from the flag whose window is open; nothing without one; the window's other buttons are `Game` commands: `RemoveFlag`, `OrderGeologist`, `OrderScout`), `Menu(MenuCommand)` (below). Non-exhaustive |
| `MenuCommand` | an entry of the menus, done as the original's button and only on the screen that has it (elsewhere nothing): on the main menu `SinglePlayer`, `Credits`, `Exit` (the leave dialog) and `Settings`; on the game menu `Settings`, `SaveGame`, `LoadGame` (their screens), `AskLeave { desktop }` and `CloseGameMenu`; in the leave dialog `Leave` (its Yes: to the title or the desktop, as it asked) and `Stay`; on the settings, save and load screens `Back`; on the save and load screens `Choose(row)` (a row of `InterfaceState::saves`), `Delete` (the chosen save, without the question); on the save screen `Save { name }` (the game under that name, written over a save of the same name; characters a save's name cannot hold are left out); on the load screen `Load` (the chosen save). Non-exhaustive |
| `MinimapPicture` (a resource, read only) | the small map's image (`Handle<Image>`, one pixel a field) and the map's size in fields, kept up to date while the small map is open, whoever draws its window; a click on the project's copy becomes `InterfaceCommand::Focus`. Non-exhaustive |

**When.** The project's commands are read after the frame's keys and
before the interface's actions are done; the parts are left out and
`InterfaceState` set right after the engine has made the frame's panels.
A system of the project's that draws from `InterfaceState` in `Update`
sees this frame's state or the last one's, by its order; neither changes
the game.

**What is not here.** The numbers the windows show (a building's workers
and wares, the stock per ware, the statistics' series)
are the game's state, which a plugin does not read (see "What a project
must never patch"); the settings' values are not commands yet; the small map's
picture does not mark the view's footprint.

### Things on the map

```rust
use s2_viewer::extend::{MapThing, MapThings};

fn pointed(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    things: Res<MapThings>,
) {
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if !(ctrl && buttons.just_pressed(MouseButton::Left) && things.over_map) {
        return;
    }
    if let Some(hit) = things.under_pointer.first() {
        let at = things.position(hit.thing); // where it is drawn
        info!("{:?} (carrying {:?}) {:.1} away, at {at:?}", hit.thing, hit.carrying, hit.distance);
    }
}

Extensions { map_things: true, ..Default::default() }
```

| Item | What |
|---|---|
| `Extensions::map_things: bool` | default `false`: there is no `MapThings` resource and nothing of it is computed. `true`: the viewer keeps it every frame |
| `enum MapThing { Settler(SettlerRef), Ware(usize), Animal(usize) }` | by the simulation's numbers (`docs/api.md`): the `SettlerRef` of `World::settler_views` (settlers, road carriers with their donkeys and boat carriers, builders, levellers), the number of `World::wares` and of `World::animals`. Wares and animals are only ever added, so a number stays with its thing all game |
| `MapHit { thing: MapThing, distance: f32, carrying: Option<usize> }` | a thing under the pointer, how far along the pointer's ray from the camera it enters the thing's box, and the ware a road carrier carries (a worker's good on his way home is no ware of `World::wares` until he puts it down at the flag) |
| `MapThings::over_map: bool` | the pointer is over the map: in the window, over no part of the interface (a window, the minimap, the bar), no menu, book or end screen open, the 3D view on |
| `MapThings::under_pointer: Vec<MapHit>` | the things whose box the pointer's ray crosses, nearest first, of any owner, on fields the player has explored (GFX-VIEW-5.1); empty while `over_map` is false |
| `MapThings::positions: HashMap<MapThing, Vec3>`, `MapThings::position(thing) -> Option<Vec3>` | where each thing is drawn in the frame, in the coordinates of `CameraFollow`: a settler's or an animal's feet, a lying ware at its place in the flag's stacks (GFX-OBJ-5), a carried ware where it is held (GFX-OBJ-7.2; at the carrier when the ware itself is not drawn). A thing inside a building, used up, dead or not drawn is not there, nor a settler the view hides by his seen mark (GFX-VIEW-5.4) with the ware he carries; such a settler is not under the pointer either. In the 2D view nothing is |
| `MapThings::hands: HashMap<MapThing, Transform>`, `MapThings::hand(thing) -> Option<Transform>` | for each settler in `positions`, where he holds a ware, whether or not he holds one: the translation is the point a carried ware hangs at as the frame poses it (GFX-OBJ-7.2: the hand's bone of the original's settlers, a figure's `attach_hand`, a donkey's load), the rotation the settler's turn (his heading). Read only, in the coordinates of `positions`. Neutral use: a light, a mark or a tool drawn at the hand. A settler whose model has no such point is not in it |

The boxes: a settler's is the game's own (UI-GAME-9.3's pick: 0.8 wide and
2 high where he is drawn), a ware's 0.7 on each side standing on its point,
an animal's by its model's size (0.5 to 6 in each direction). Ships are not
among the things.

**When it is filled.** In `Update`, after the frame's movers and wares are
placed (`sync_movers`, `sync_wares`), from the transforms the frame draws
and the frame's camera. A plugin's system in `PreUpdate` reads what the
last frame drew and may set `CameraFollow::target` to a thing's position;
the camera is placed early in `Update`, before the movers are moved again,
so a followed thing is one frame's step off the screen's centre. **The
choice** between this and a `CameraFollow` that takes a `MapThing` and
resolves it itself (as the O key follows a settler, UI-GAME-12.1): this
one, because one read-only resource lets a project follow, mark or count
anything on the map, and the other would save only that one frame's step;
`MapThings` would still be needed for what is under the pointer.

### Window title

```rust
Extensions { window_title: Some("My Mod".into()), ..Default::default() }
```

`window_title: Option<String>`, default `None`, which is `OpenS2X`. The
game's window has it from its first frame and again after every map load
(which sets the title), and the message boxes (a game folder that does not
hold the game) have it as theirs. The first run's game folder picker asks
"`<title>`: Where is The Settlers II: 10th Anniversary installed?" (without
a title, the question alone, as before). The map viewer (`s2-viewer`,
`run_with(false, ..)`) keeps its own titles with the map's name.

### Screenshots

```rust
Extensions { screenshot_dir: Some(documents.join("S2").join("my-mod").join("photos")), ..Default::default() }
```

`screenshot_dir: Option<PathBuf>`, default `None`: the `--screenshot-dir`
option, else `screens` below the working folder (for the installed game,
the folder its shortcut starts in), as without the hook. With a folder,
the viewer's F12 (a developer's tool, in every mode of the game and the
map viewer: `crates/viewer/src/tools/shots.rs`) writes what is on screen
there as `<map>-<unix seconds>.png`, making the folder at the first shot.
Nothing else moves: `--shot`, `--compare` and the play harness's pictures
keep their paths (the harness's under `--screenshot-dir`). The original's
own screenshot key, PRINT SCREEN (TOOL-2: a BMP in
`<Documents>\S2\screenshots`), is not built yet.

### Saves

```rust
Extensions {
    save_dir: Some(documents.join("S2").join("my-mod").join("saves")),
    project_name: Some("my-mod".into()),
    rules_overlays: vec![charcoal],
    ..Default::default()
}
```

| Field | Default | With it |
|---|---|---|
| `save_dir: Option<PathBuf>` | `None`: `<Documents>\S2\saves`, the original's save folder (FMT-SAV-1.1), as the game | the folder the project's games are saved in (Save Game, the periodic autosave and the one on leaving, FMT-SAV-5) and listed from (Load Game, Save Game's list, CONTINUE), made at the first save. The original's `.sav` files are still listed from `<Documents>\S2\saves`, after the project's own; OpenS2X's `.s2save` files there are not. CONTINUE takes the newer of the project's autosave and the original's `Autosave.sav`. `--save-dir` (the play harness) wins over both folders |
| `project_name: Option<String>` | `None`: `s2-reborn`, OpenS2X's own (its saves keep the project's earlier name) | the project's name in the mark of its saves |

**The mark.** Every save of ours carries in its header (`s2_ai::save::Header::mark`, save
format 2) a `SaveMark { project, overlays }`: the project's name and the
rules overlays the game runs with (`Extensions::rules_overlays`, then each
`--rules-overlay`), each by its name and `s2_ai::save::text_hash` of its
code (64-bit FNV-1a, the same on every platform and version), in the order
they ran; after them every script (`.lua`) in the content set and the asset
folders, by its path (`script data/...`, small letters) and the hash of its
file (`SaveMark::with_scripts`), since such a script takes the install's
place. OpenS2X's own mark has the name `s2-reborn` (the project's
earlier name, kept so its saves stay its own) and no overlays. A save loads
only in a program of the same mark: another one gives the "SAVE NOT LOADED"
notice of another version (`LoadError::OtherMark`), naming the program that
wrote it ("saved by my-mod, another version: my-mod with the rules overlays
charcoal (...); this is s2-reborn", where `s2-reborn` is OpenS2X's mark), never a crash, and the game on screen
stays. So a project's save does not play on with OpenS2X's rules, nor
OpenS2X's with the project's, not even as a file copied from one folder to
the other; a project that changes an overlay's text cannot load its games
from before the change. A save of format 1 (0.7.0 and older) has no mark:
it is OpenS2X's. `s2-app` reads saves as OpenS2X does (its fixtures with
their own mark). A project reading saves itself calls `s2_ai::save::read_as(bytes,
&SaveMark::of(Some(name), &overlays).with_scripts(&game_dir), ..)`; `read` is `read_as` with the
empty mark.

### Settings files

```rust
Extensions {
    settings: SettingsOptions {
        profile_write: false,
        app_settings_dir: Some(documents.join("S2").join("my-mod")),
        profile_dir: Some(documents.join("S2").join("my-mod").join("profile")),
    },
    on_settings_change: Some(Box::new(|settings| save_my_copy(settings))),
    ..Default::default()
}
```

The game keeps the player's settings in two files (SET-1.2): the
original's profile `<Documents>\S2\users\<profile>.cfg` (volumes,
autosave, the information window, campaign progress; the first write keeps
the old file as `<profile>.cfg.bak`, the first write of each run the
file it replaces as `<profile>.cfg.last`; a profile file that cannot be
read or does not parse is never written) and the program's own
`%APPDATA%\s2-reborn\settings.txt` (the game folder, the profile chosen,
day and night). Both are written whenever a setting changes: a settings
page, the first run's game folder, a mission won.

| Field | Default | With it |
|---|---|---|
| `settings.profile_write: bool` | `true` | `false`: the profile file and its backup are never written; the values are read from it at start as always, and changes live in memory for the session |
| `settings.app_settings_dir: Option<PathBuf>` | `None` (`%APPDATA%\s2-reborn`, `~/.config/s2-reborn` elsewhere) | the folder of the program's own `settings.txt`, read and written there (it is still written when `profile_write` is false) |
| `settings.profile_dir: Option<PathBuf>` | `None` | a folder of the project's holding a copy of the profile file, `<profile>.cfg` in the original's format: read at start in place of the original's file when it is there (so the first start reads the original's), written at every change whatever `profile_write` says (no backup is kept of the copy). With `profile_write: false` the settings pages' changes (and campaign progress) then last from start to start while the original's file stays as it was |
| `on_settings_change: Option<SettingsHook>` | `None` | `SettingsHook = Box<dyn Fn(&Settings) + Send + Sync>`, called with the settings after every change, written or not |

`Settings` is read only for a project: `music_volume()` (the music hook)
is its public reading; `CurrentSettings` gives the settings in a system.

### The player's folders and the game folder

```rust
let documents = s2_viewer::paths::documents().expect("a documents folder");
let my_mod = documents.join("S2").join("my-mod"); // beside the profiles
let profiles = s2_viewer::paths::users_folder();     // Some(<documents>\S2\users)
let game = s2_viewer::paths::game_dir();             // in a plugin: Some(<the install>)
```

`documents() -> Option<PathBuf>` is the user's documents folder as the
game finds it (SET-1.1): Windows' known folder Documents, wherever it is
redirected (OneDrive, say); `$HOME/Documents` elsewhere.
`users_folder() -> Option<PathBuf>` is `<documents>\S2\users`, the
profiles' folder. The saves are in `<documents>\S2\saves` (a project's in
its `save_dir`, "Saves" above).
`game_dir() -> Option<PathBuf>` is the game folder the program runs with,
read only, as `run_with` found it: `--game-dir`, else `S2_GAME_DIR`, else
(the game) `game_dir=` in the program's `settings.txt`, where the first
run's folder picker puts it; only a folder that is there; with a content
set alone (no install) it is the set's folder. It is `None`
until `run_with` has looked, which it has before it adds a project's
`plugins` (so ask in a plugin's hook or a system, not before calling
`run_with`), and when there is no game folder. It is the install itself:
the asset folders do not change it. The example program logs the
profiles' folder and the game folder at start.

## What a project must never patch

- **The simulation.** No change to `crates/sim`, and no reach into its
  internals (`docs/api.md`, "Not API"). Game state changes only through
  `Command`s at tick boundaries; everything else is read. A plugin cannot
  reach the game's `World` (the viewer keeps it private): it draws and
  takes input. A project that drives the game itself (its own AI, a
  server) runs `s2-sim` as a library.
- **Determinism.** Same seed and command stream, same state, bit for bit
  (`state_hash`). Rules overlays change the rules, so a game with overlays
  has its own hashes; it must still be deterministic. Never seed anything
  from the clock. A float in game state is a single-precision value stored
  as bits through `s2_sim::float::Bits`, touched only by `+ - * /`,
  comparisons, rounding, `min`/`max` and casts (docs/architecture.md,
  "Floating point in game logic").
- **The defaults.** An extension adds or replaces; it never changes what
  the game does without it. If a change needs OpenS2X's code to behave
  differently by default, it is a change of OpenS2X: through a spec in
  `specs/` and the investigation, not a patch from a project.
- **Original files.** Asset folders hold the project's own files. Never
  ship or commit the original game's files (`S2_GAME_DIR` stays the
  player's install).
- **GPL code.** Nothing from Return to the Roots or OpenSettlers, in OpenS2X
  or linked into it (`deny.toml`).

## Later extension points (not yet)

- Commands from a plugin for players other than the player's own (a
  project's AI inside the viewer): `InterfaceCommand::Game` sends the
  player's own only; another player's needs a public resource for the
  world's command queue.
- Replacing the computer player (`s2-ai`) in the viewer.
- Vertex shaders of the map's surfaces (a fragment shader of a project's own:
  "Drawing the map otherwise").
