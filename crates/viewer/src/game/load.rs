//! Loading a map or a save into the viewer: files, rules, the 2D meshes
//! and textures, the world and its computer players.

use crate::extend;
use crate::game;
use crate::game::save::{self, Header, LoadCheck, Loaded, SavedMission};
use crate::game::{MapEntity, Viewer, ATTACK_LIMIT, PLAYER};
use crate::menus::campaign::{self, EndScreen, MissionScriptRes, MissionUi};
use crate::menus::menu::{MenuState, Notice, Screen, SetupPlayer};
use crate::render::models3d;
use crate::render::terrain::MeshData;
use crate::render::terrain::{self, PatternTexture};
use crate::render::view3d::PlayAhead;
use crate::standin::{self, Kind};
use crate::tools::scenes;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use s2_assets::s2m::{self, Map};
use s2_assets::sav::SaveGame;
use s2_assets::terrain_patterns::TerrainPatterns;
use s2_assets::{rc00, GameDir};
use s2_rules::RuleSet;
use s2_sim::grid::direction::FLAG_DIRECTION;
use s2_sim::{PlayerId, Tick, World};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Every `.s2m` below `dir`, sorted by file name.
pub(crate) fn find_maps(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                pending.push(path);
            } else if has_extension(&path, "s2m") {
                found.push(path);
            }
        }
    }
    sort_maps(&mut found);
    found
}

/// UI-MENU-2.1 "The order of the maps": by the file name cut at the first `.`,
/// `a`..`z` turned into `A`..`Z`, compared byte by byte, shorter first when one
/// starts the other (so `_` sorts after every letter).
pub(crate) fn sort_maps(maps: &mut [PathBuf]) {
    maps.sort_by_key(|path| {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cut = name.split('.').next().unwrap_or_default().to_owned();
        cut.to_ascii_uppercase().into_bytes()
    });
}

pub(crate) fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

pub(crate) fn map_name(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Read and decode a game file. The container key depends on the file's name
/// (FMT-RC-2), which `rc00::decode` takes from the path.
pub(crate) fn read_game_file(path: &Path) -> Result<Vec<u8>, String> {
    let name = path.to_str().ok_or("path is not valid UTF-8")?;
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if rc00::is_wrapped(&data) {
        rc00::decode(name, &data).map_err(|e| e.to_string())
    } else {
        Ok(data)
    }
}

/// The rule set of the install, if there is one and its scripts run.
/// The property scripts of the install, then a project's rules overlays
/// (`docs/extending.md`; none in the game).
pub(crate) fn load_rules(
    game_dir: Option<&GameDir>,
    overlays: &[s2_rules::Overlay],
) -> Option<RuleSet> {
    match s2_rules::load_with_overlays(game_dir?, overlays) {
        Ok((rules, _)) => Some(rules),
        Err(e) => {
            eprintln!("property scripts not loaded, using generated colours: {e}");
            standin::note(Kind::Rules, "property scripts", &e.to_string());
            None
        }
    }
}

/// N and P step through the map list of the map viewer; in a game and on
/// the menus they are the game's keys (UI-GAME-12.1: messages, pause).
pub(crate) fn cycle_maps(
    keys: Res<ButtonInput<KeyCode>>,
    mut viewer: ResMut<Viewer>,
    menu: Res<MenuState>,
) {
    if viewer.real_game || menu.screen != Screen::None {
        return;
    }
    let count = viewer.maps.len();
    if keys.just_pressed(KeyCode::KeyN) {
        viewer.current = (viewer.current + 1) % count;
        viewer.reload = true;
    }
    if keys.just_pressed(KeyCode::KeyP) {
        viewer.current = (viewer.current + count - 1) % count;
        viewer.reload = true;
    }
}

pub(crate) fn bevy_mesh(data: MeshData) -> Mesh {
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, data.colors)
    .with_inserted_indices(Indices::U32(data.indices));
    if data.uvs.is_empty() {
        mesh
    } else {
        mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs)
    }
}

/// The terrain textures of the types on `map`, by type id: the graphics name
/// (`pa_setGfxName`, LUA-PROP-7) is looked up in
/// `data/settings/terrain_static_data.xml`, which gives the texture file (or
/// the pattern to borrow it from) and the pattern's own texture scale
/// (GFX-PAT). Types whose texture cannot be read are left out and drawn
/// with flat colours.
pub(crate) fn load_terrain_textures(
    game_dir: &Path,
    rules: &RuleSet,
    map: &Map,
) -> HashMap<u32, PatternTexture> {
    let mut textures = HashMap::new();
    let list_path = match extend::find(game_dir, "data/settings/terrain_static_data.xml") {
        Ok(path) => path,
        Err(e) => {
            standin::note(Kind::Table, "terrain pattern list", &e);
            return textures;
        }
    };
    let list = match read_game_file(&list_path) {
        Ok(data) => TerrainPatterns::parse(&String::from_utf8_lossy(&data)),
        Err(e) => {
            eprintln!("terrain pattern list {}: {e}", list_path.display());
            return textures;
        }
    };
    let used: std::collections::BTreeSet<u32> = map.patterns.iter().copied().collect();
    // Patterns that borrow a texture share the file: decode each once.
    let mut files: HashMap<String, Option<s2_assets::dds::Texture>> = HashMap::new();
    let mut texture_file = |file: &str| {
        files
            .entry(file.to_owned())
            .or_insert_with(|| {
                let relative = file.replace('\\', "/");
                let path = match extend::find(game_dir, &relative) {
                    Ok(path) => path,
                    Err(e) => {
                        standin::note(Kind::Texture, &relative, &e);
                        return None;
                    }
                };
                std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|data| {
                        s2_assets::dds::load(&path.to_string_lossy(), &data)
                            .map_err(|e| e.to_string())
                    })
                    .map_err(|e| eprintln!("terrain texture {}: {e}", path.display()))
                    .ok()
            })
            .clone()
    };
    for pattern in rules.patterns.iter().filter(|p| used.contains(&p.id)) {
        let Some(name) = pattern.gfx_name.as_deref() else {
            continue;
        };
        let Some(found) = list.resolve(name) else {
            eprintln!("terrain pattern {name}: no texture in terrain_static_data.xml");
            continue;
        };
        if let Some(texture) = texture_file(&found.texture) {
            // GFX-VIEW-2.4b: the normal map with the mip levels its file
            // stores.
            let (normal, normal_levels) = found
                .normal
                .as_deref()
                .and_then(|file| normal_file(game_dir, file))
                .map_or((None, Vec::new()), |(t, levels)| (Some(t), levels));
            textures.insert(
                pattern.id,
                PatternTexture {
                    texture,
                    scale: found.tex_scale,
                    normal,
                    normal_levels,
                    normal_scale: found.nrm_scale,
                    kind: found.kind,
                    priority: found.priority as u32,
                    transition: found.transition,
                    specular: found.specular,
                },
            );
        }
    }
    textures
}

/// GFX-VIEW-2.4b: a pattern's normal map with the lower mip levels its file
/// stores; none (with a message) when it cannot be read.
fn normal_file(
    game_dir: &Path,
    file: &str,
) -> Option<(s2_assets::dds::Texture, Vec<s2_assets::dds::Level>)> {
    let relative = file.replace('\\', "/");
    let path = extend::find(game_dir, &relative)
        .map_err(|e| eprintln!("terrain normal map {relative}: {e}"))
        .ok()?;
    std::fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|data| {
            s2_assets::dds::load_with_levels(&path.to_string_lossy(), &data)
                .map_err(|e| e.to_string())
        })
        .map_err(|e| eprintln!("terrain normal map {}: {e}", path.display()))
        .ok()
}

/// The asset collections a map's meshes, materials and textures go into.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct MapAssets<'w> {
    pub(crate) meshes: ResMut<'w, Assets<Mesh>>,
    pub(crate) materials: ResMut<'w, Assets<ColorMaterial>>,
    pub(crate) images: ResMut<'w, Assets<Image>>,
}

/// Replace the scene with the current map and fit the camera to it.
#[expect(clippy::too_many_arguments)]
pub(crate) fn load_map(
    mut commands: Commands,
    mut viewer: ResMut<Viewer>,
    mut assets: MapAssets,
    old: Query<Entity, With<MapEntity>>,
    mut window: Single<&mut Window>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
    mut mission: ResMut<MissionUi>,
    mut script: NonSendMut<MissionScriptRes>,
    mut menu: ResMut<MenuState>,
) {
    viewer.frames_since_load += 1;
    if !viewer.reload {
        return;
    }
    viewer.reload = false;
    viewer.frames_since_load = 0;
    // A new load replaces an earlier load's notice.
    menu.notice = None;
    let Ok(own) = own_save_first(&mut viewer, &mut menu) else {
        return;
    };
    for entity in &old {
        commands.entity(entity).despawn();
    }

    let (own, own_map) = match own {
        Some((loaded, map)) => (Some(loaded), Some(map)),
        None => (None, None),
    };
    let Some(MapRead {
        save_file,
        path,
        save,
        map,
    }) = read_map(&mut viewer, &mut menu, &mut window, own_map, own.is_some())
    else {
        return;
    };

    let textures = spawn_2d_terrain(&mut commands, &mut assets, &mut viewer, &map);

    // Centre the map and zoom so all of it is visible.
    let (mut transform, mut projection) = camera.into_inner();
    fit_2d_camera(&mut transform, &mut projection, &window, &map, viewer.focus);

    // ECO-HQ: a new game with every start position's headquarters. Without
    // usable rules there is no headquarters type, so the player owns every
    // field instead.
    // UI-SETUP-2: a free game started from the menu has the players and
    // tribes of its slots and computer players by their strength.
    let setup_players = viewer.setup.take();
    set_player_colours(setup_players.as_deref(), &map, &path);
    computer_player_slots(&mut viewer, setup_players.as_deref(), save.as_ref());
    let own_save = own.is_some();
    let own_older = own.as_ref().is_some_and(|l| !l.current_format());
    let (own_world, own_ai, own_header) = match own {
        Some(l) => (Some(l.world), Some(l.ai), Some(l.header)),
        None => (None, None, None),
    };
    let game = match own_world {
        Some(world) => Some(Ok(world)),
        None => new_world(
            &viewer,
            &mut menu,
            &map,
            &path,
            setup_players.as_deref(),
            save.as_ref(),
        ),
    };
    if menu.notice.is_some() {
        viewer.paused = true;
    }
    let from_save = own_save || save.is_some();
    let (mut world, real_game) = start_world(&viewer, game, from_save, &map);
    // --ai: the computer players of the game; a save of ours brings its
    // own.
    start_computer_players(
        &mut viewer,
        &mut world,
        own_ai,
        own_header.as_ref(),
        save.as_ref(),
        real_game,
    );
    switch_off_in_lessons(&mut viewer, &path);
    // The game loaded from a save of ours is the game saved: the state
    // hashes it was saved with (the play harness's save-quit-load check).
    if let (Some(header), Some(file)) = (own_header.as_ref(), save_file.as_ref()) {
        check_load(&mut viewer, &mut menu, &world, header, file, own_older);
    }
    // FMT-SAV-5.2: the autosave clock starts again with every game.
    viewer.autosave.reset();
    set_up_mission(
        &viewer,
        (&mut mission, &mut script),
        &mut world,
        (&map, &path),
        own_header.as_ref().map(|h| &h.mission),
        (real_game, save.is_none()),
    );
    let aspect = window.width() / window.height().max(1.0);
    let (ahead, loaded_at) = scene_and_ahead(
        &mut viewer,
        &mut world,
        aspect,
        (real_game, save_file.is_some()),
        &script,
        &mut mission,
    );
    keep_ahead(&mut viewer, ahead);
    viewer.world = Some(world);
    viewer.real_game = real_game;
    viewer.saved_game = save_file.is_some();
    viewer.loaded_at = loaded_at;
    viewer.own_save = own_save;
    viewer.world_changed = true;
    viewer.moved = true;
    viewer.road_start = None;
    viewer.status.clear();
    viewer.error = None;
    viewer.patterns = textures;
    viewer.map = Some(map);
    viewer.map_file = Some(path);
}

/// The players' colours: the menu's slots for a free game, a campaign map's
/// records (also for a save of a mission, as nothing else keeps them), else
/// each player's own number (FMT-S2M-2.6, CAM-4.3a).
fn set_player_colours(setup_players: Option<&[SetupPlayer]>, map: &Map, path: &Path) {
    let kind = s2_rules::mission::map_kind(path);
    models3d::set_player_colours(match (setup_players, kind) {
        (Some(players), _) => s2_rules::mission::colours(players),
        (None, 1) => s2_rules::mission::colours(&s2_rules::mission::players(map, kind)),
        _ => std::array::from_fn(|i| i as u8),
    });
}

/// A lesson's computer player never thinks, in a game started or loaded
/// (CAM-5.1).
fn switch_off_in_lessons(viewer: &mut Viewer, path: &Path) {
    if s2_rules::mission::computer_players_switched_off(s2_rules::mission::map_kind(path)) {
        if let Some(ai) = viewer.ai.as_mut() {
            ai.switch_off();
        }
    }
}

/// What the view takes over from the ticks a tool played ahead: the
/// house slots, the felled trees' fall axes and the settlers' seen marks.
fn keep_ahead(viewer: &mut Viewer, ahead: Option<PlayAhead>) {
    viewer.ahead_slots = ahead.as_ref().map(|a| a.slots.clone());
    viewer.ahead_fall_axes = ahead
        .as_ref()
        .map(|a| a.fall_axes.clone())
        .unwrap_or_default();
    viewer.ahead_marks = ahead;
}

/// What a load reads: the save to load (if it is one), the file the map
/// comes from, the original's save, and the map.
struct MapRead {
    save_file: Option<PathBuf>,
    path: PathBuf,
    save: Option<SaveGame>,
    map: Map,
}

/// Read the map to load, and title the window by it: a save continues from
/// its map part and game block (FMT-SAV); a save of ours names its map's
/// file (`own_map`). None when the map part cannot be read
/// (`map_not_read`).
fn read_map(
    viewer: &mut Viewer,
    menu: &mut MenuState,
    window: &mut Window,
    own_map: Option<PathBuf>,
    own: bool,
) -> Option<MapRead> {
    let save_file = viewer.save_file.take();
    let path = own_map
        .or_else(|| save_file.clone())
        .unwrap_or_else(|| viewer.maps[viewer.current].clone());
    let position = format!("{} of {}", viewer.current + 1, viewer.maps.len());
    let data = read_game_file(&path);
    let save = (save_file.is_some() && !own)
        .then(|| data.as_ref().ok().map(|d| s2_assets::sav::parse(d)))
        .flatten();
    let loaded = data.and_then(|data| s2m::parse(&data).map_err(|e| e.to_string()));
    let map = match loaded {
        Ok(map) => map,
        Err(e) => {
            if !viewer.program_game {
                window.title = format!("s2-viewer: {} ({position}): {e}", map_name(&path));
            }
            map_not_read(viewer, menu, &path, save_file.is_some(), save.as_ref(), e);
            return None;
        }
    };
    window.title = if viewer.program_game {
        extend::window_title().to_string()
    } else {
        format!(
            "s2-viewer: {} ({position}), {} x {}",
            map.info.name, map.info.width, map.info.height
        )
    };
    Some(MapRead {
        save_file,
        path,
        save,
        map,
    })
}

/// A map or save whose map part cannot be read: the error on the status
/// line, no map, and for a save the main menu with a notice; it does not
/// load.
fn map_not_read(
    viewer: &mut Viewer,
    menu: &mut MenuState,
    path: &Path,
    is_save: bool,
    save: Option<&SaveGame>,
    e: String,
) {
    viewer.error = Some(format!("{}: {e}", path.display()));
    viewer.map = None;
    if is_save {
        warn!("the save {} does not load: {e}", path.display());
        let name = map_name(path);
        menu.notice = save
            .and_then(|s| Notice::for_save(&name, &s.problems, false))
            .or(Some(Notice {
                title: "SAVE NOT LOADED".to_owned(),
                lines: vec![name, e],
            }));
        menu.in_game = false;
        menu.screen = Screen::Main;
        viewer.paused = true;
    }
}

/// A save of ours (`save`) is read whole before the game on screen goes:
/// the game and its map's file, or none when the file to load is not one of
/// ours. One that does not load (another version, a damaged file, its map
/// missing) leaves a notice, never a crash (`refuse_own_save`), and `Err`.
fn own_save_first(
    viewer: &mut Viewer,
    menu: &mut MenuState,
) -> Result<Option<(Loaded, PathBuf)>, ()> {
    let Some(file) = viewer
        .save_file
        .clone()
        .filter(|p| has_extension(p, save::EXTENSION))
    else {
        return Ok(None);
    };
    match read_own_save(viewer, &file) {
        Ok(loaded) => Ok(Some(loaded)),
        Err(e) => {
            refuse_own_save(viewer, menu, &file, e);
            Err(())
        }
    }
}

/// A save of ours that does not load: a notice over the game menu of the
/// game that stays, or over the main menu without one, and the game paused.
fn refuse_own_save(viewer: &mut Viewer, menu: &mut MenuState, file: &Path, e: String) {
    viewer.save_file = None;
    warn!("the save {} does not load: {e}", file.display());
    menu.notice = Some(Notice {
        title: "SAVE NOT LOADED".to_owned(),
        lines: vec![map_name(file), e],
    });
    let game = viewer.world.is_some() && viewer.real_game;
    menu.in_game = game;
    menu.screen = if game { Screen::GameMenu } else { Screen::Main };
    viewer.paused = true;
}

/// The 2D map's meshes: the terrain, from the textures of its types when
/// the install has them, the markers and the start positions. Returns the
/// terrain textures.
fn spawn_2d_terrain(
    commands: &mut Commands,
    assets: &mut MapAssets,
    viewer: &mut Viewer,
    map: &Map,
) -> HashMap<u32, PatternTexture> {
    let material = assets.materials.add(ColorMaterial::default());
    // The terrain from the textures of its types when the install has them;
    // otherwise flat colours by type.
    let textures = match (&viewer.game_root, &viewer.rules) {
        (Some(root), Some(rules)) => load_terrain_textures(root, rules, map),
        _ => HashMap::new(),
    };
    viewer.loads += 1;
    let (terrain_data, terrain_material) = if textures.is_empty() {
        (
            terrain::terrain_mesh(map, &viewer.terrain_colors),
            material.clone(),
        )
    } else {
        let baked = terrain::bake_terrain(map, &textures, &viewer.terrain_colors);
        let image = Image::new(
            Extent3d {
                width: baked.width,
                height: baked.height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            baked.rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        (
            terrain::textured_terrain_mesh(map),
            assets.materials.add(ColorMaterial {
                texture: Some(assets.images.add(image)),
                ..default()
            }),
        )
    };
    for (data, layer, material) in [
        (terrain_data, terrain::TERRAIN_LAYER, terrain_material),
        (
            // A game draws its trees and stones from the simulation.
            terrain::marker_mesh(
                map,
                &viewer.deposit_kinds,
                viewer.rules.is_none(),
                viewer.rules.is_none(),
            ),
            terrain::MARKER_LAYER,
            material.clone(),
        ),
        (terrain::start_mesh(map), terrain::START_LAYER, material),
    ] {
        commands.spawn((
            MapEntity,
            Mesh2d(assets.meshes.add(bevy_mesh(data))),
            MeshMaterial2d(material),
            Transform::from_xyz(0.0, 0.0, layer),
        ));
    }
    textures
}

/// The 2D camera over the middle of the map, zoomed so all of it is
/// visible, or over `--focus`'s field and scale.
fn fit_2d_camera(
    transform: &mut Transform,
    projection: &mut Projection,
    window: &Window,
    map: &Map,
    focus: Option<(u32, u32, f32)>,
) {
    let [width, height] = terrain::map_extent(map.info.width, map.info.height);
    transform.translation.x = width / 2.0;
    transform.translation.y = height / 2.0;
    if let Projection::Orthographic(orthographic) = projection {
        let fit = (width / window.width()).max(height / window.height());
        orthographic.scale = (fit * 1.04).max(0.01);
        if let Some((_, _, scale)) = focus {
            orthographic.scale = scale;
        }
    }
    if let Some((x, y, _)) = focus {
        let [fx, fy] = terrain::field_position(x, y);
        transform.translation.x = fx;
        transform.translation.y = fy;
    }
}

/// The computer players' slots: a free game's from the menu's slots (with
/// the `--ai` slots of human seats kept), an original save's its own.
fn computer_player_slots(
    viewer: &mut Viewer,
    setup_players: Option<&[SetupPlayer]>,
    save: Option<&s2_assets::sav::SaveGame>,
) {
    if let Some(players) = setup_players {
        // `--ai` slots given on the command line stay (they can play the
        // human's slot, for demonstrations).
        let mut slots: Vec<(PlayerId, u8)> = viewer
            .ai_slots
            .iter()
            .copied()
            .filter(|(p, _)| {
                players
                    .iter()
                    .any(|s| s.player == *p && s.profile.is_none())
            })
            .collect();
        slots.extend(players.iter().filter_map(|p| Some((p.player, p.profile?))));
        viewer.ai_slots = slots;
    }
    // FMT-SAV-3.10a: an original save's computer players play on, with their
    // records (`AiSystem::take_over`, below); they replace `--ai`.
    if let (Some(save), None) = (save, setup_players) {
        viewer.ai_slots = s2_rules::computer_players(save);
    }
}

/// A new game, or the original's save restored, with the install's rules;
/// `None` without usable rules.
fn new_world(
    viewer: &Viewer,
    menu: &mut MenuState,
    map: &Map,
    path: &Path,
    setup_players: Option<&[SetupPlayer]>,
    save: Option<&s2_assets::sav::SaveGame>,
) -> Option<Result<World, String>> {
    viewer.rules.as_ref().map(|rules| match setup_players {
        Some(players) => rules.sim_rules().map(|sim| {
            // UI-SETUP-2.1: each player on its slot's start position.
            let mut setup = s2_rules::setup_of_players(map, rules, viewer.start_resources, players);
            // ECO-HQ-3.6, GFX-VIEW-5.3: fog of war Off explores the whole
            // map for every player at the start; the drawing follows
            // the explored fields.
            setup.fog_of_war_off = viewer.start_fog_off;
            World::new_game(s2_sim::rng::SIM_SEED as u64, map.terrain(), sim, &setup)
        }),
        None => match save {
            Some(save) => s2_rules::restore_game(save, rules).map(|(world, report)| {
                // A save that read in part continues from what was read,
                // paused behind a notice that names the first part left out.
                for problem in &save.problems {
                    warn!("the save does not read in full: {problem}");
                }
                menu.notice = Notice::for_save(&map_name(path), &save.problems, true);
                info!("save continued: {report:?}");
                world
            }),
            None => s2_rules::new_game(
                s2_sim::rng::SIM_SEED as u64,
                map,
                rules,
                viewer.start_resources,
            ),
        },
    })
}

/// The world to play, and whether it is a real game: `--expand` and
/// `--attack` run on a new one; without usable rules a world of the map
/// alone.
fn start_world(
    viewer: &Viewer,
    game: Option<Result<World, String>>,
    from_save: bool,
    map: &Map,
) -> (World, bool) {
    match game {
        Some(Ok(mut world)) => {
            // `--expand` sets up a new game: a loaded one (CONTINUE, a save
            // of ours or the original's) goes on as it was saved.
            let scenario = scripted_expansion(viewer.scenario, from_save);
            if let (Some(ticks), Some(rules)) = (scenario, viewer.rules.as_ref()) {
                let report =
                    s2_rules::scenario::expand_towards_each_other(&mut world, rules, ticks);
                info!(
                    "scripted expansion: {} military buildings in {ticks} ticks",
                    report.placed.len()
                );
                if let Some(stop) = viewer.attack_run {
                    let until = world.tick() + ATTACK_LIMIT;
                    let attack =
                        s2_rules::scenario::attack_until(&mut world, PlayerId(1), until, stop);
                    info!(
                        "scripted attack: {} orders, first fight {:?}, conquered {:?}",
                        attack.orders.len(),
                        attack.first_fight,
                        attack.conquered
                    );
                }
            }
            (world, true)
        }
        Some(Err(e)) => {
            eprintln!("rules not usable, using shipped settings: {e}");
            let rules = s2_sim::Rules::empty();
            (World::with_map(1, map.terrain(), rules, PLAYER), false)
        }
        None => {
            let rules = s2_sim::Rules::empty();
            (World::with_map(1, map.terrain(), rules, PLAYER), false)
        }
    }
}

/// The computer players of the game: a save of ours brings its own, else
/// those of the slots (`--ai`, the menu's, an original save's with their
/// records).
fn start_computer_players(
    viewer: &mut Viewer,
    world: &mut World,
    own_ai: Option<Option<s2_ai::AiSystem>>,
    own_header: Option<&Header>,
    save: Option<&s2_assets::sav::SaveGame>,
    real_game: bool,
) {
    viewer.ai = None;
    if let (Some(ai), Some(header)) = (own_ai, own_header) {
        viewer.ai_slots = header.slots.clone();
        viewer.ai = ai;
    } else if real_game && !viewer.ai_slots.is_empty() {
        if let Some(rules) = viewer.rules.as_ref() {
            match rules.sim_rules() {
                Ok(sim_rules) => {
                    let config = s2_ai::AiConfig::new(rules, &sim_rules);
                    let mut ai = s2_ai::AiSystem::new(config, world);
                    ai.activate_all(world, &viewer.ai_slots);
                    // FMT-SAV-3.10: an original save's computer players play
                    // on with their own records.
                    if let Some(save) = save {
                        let taken = ai.take_over(world, save);
                        info!("computer players' records taken over: {taken:?}");
                    }
                    viewer.ai = Some(ai);
                }
                Err(e) => eprintln!("no computer players: {e}"),
            }
        }
    }
}

/// A save of ours loaded is the game saved: its state hashes are those it
/// was saved with (the play harness's save-quit-load check); a difference
/// is shown to the player, the game paused behind it.
fn check_load(
    viewer: &mut Viewer,
    menu: &mut MenuState,
    world: &World,
    header: &Header,
    file: &Path,
    older_format: bool,
) {
    let check = LoadCheck {
        path: file.to_path_buf(),
        tick: world.tick(),
        saved: (header.world_hash, header.ai_hash),
        loaded: (
            world.state_hash(),
            viewer.ai.as_ref().map(s2_ai::AiSystem::state_hash),
        ),
        older_format,
    };
    if check.older_format {
        info!(
            "save of an earlier format loaded: {}, tick {}",
            file.display(),
            check.tick
        );
    } else if check.same() {
        info!(
            "save loaded: {}, tick {}, state hash {:016x}",
            file.display(),
            check.tick,
            check.loaded.0
        );
    } else {
        warn!("the save loaded is not the game saved: {check:?}");
        // Shown to the player too, the game paused behind it.
        if let Some(notice) = check.notice() {
            menu.notice = Some(notice);
            viewer.paused = true;
        }
    }
    menu.last_load = Some(check);
}

/// The map's mission as the interface shows it, with `--tutorial-step` and
/// `--end-screen` (CAM-1.1, 2, 3).
fn new_mission_ui(viewer: &Viewer, mission: &mut MissionUi, map: &Map, path: &Path) {
    let kind = s2_rules::mission::map_kind(path);
    *mission = MissionUi::new(&map_name(path), kind, 0);
    // CAM-1.3c: the book's title is the text keyed by the map's name
    // (`book_title`).
    mission.title = map.info.name.clone();
    if let (Some(t), Some(step)) = (mission.tutorial.as_mut(), viewer.tutorial_step) {
        t.step = step;
    }
    // `--end-screen` (screenshots): the end as the mission's own events
    // would bring it (CAM-3.6).
    if let Some(end) = viewer.end_screen {
        let player = game::PLAYER;
        let event = match end {
            EndScreen::Victory(value) => s2_sim::mission::MissionEvent::Completed { value },
            EndScreen::Defeat => s2_sim::mission::MissionEvent::Lost {
                player,
                reason: s2_sim::mission::LossReason::CastleDestroyed,
            },
        };
        mission.results(&[event], player);
    }
}

/// A save of ours: the interface's part of the mission comes from the save,
/// and the map's script is loaded again without its start callbacks, then
/// its saved variables are set (CAM-1.1, FMT-SAV-3.12; FMT-SAV-3.12a: only
/// its `sd_setValue` values).
fn restore_mission(
    viewer: &Viewer,
    mission: &mut MissionUi,
    script: &mut MissionScriptRes,
    path: &Path,
    saved: &SavedMission,
) {
    mission.target = saved.target;
    mission.debriefing = saved.debriefing.clone();
    mission.extro = saved.extro.clone();
    mission.letters = saved.letters.clone();
    if let (Some(t), Some(step)) = (mission.tutorial.as_mut(), saved.tutorial_step) {
        t.step = step;
    }
    if let Some(rules) = viewer.rules.as_ref() {
        let loaded = s2_rules::mission::script_for(path, rules).and_then(|s| {
            if let Some(s) = &s {
                s.set_variables(&saved.script_variables)?;
            }
            Ok(s)
        });
        match loaded {
            Ok(s) => script.0 = s,
            Err(e) => mission.notice = Some(format!("mission script: {e}")),
        }
        mission.script_variables = saved.script_variables.clone();
    }
}

/// A new game's mission: the map's goals with the start settings' target,
/// a new campaign game's victory regions explored, and the map's script with
/// its first two callbacks (CAM-1.2, CAM-3.1).
fn begin_mission(
    viewer: &Viewer,
    mission: &mut MissionUi,
    script: &mut MissionScriptRes,
    world: &mut World,
    map: &Map,
    path: &Path,
    new_game: bool,
) {
    let mut m = s2_rules::mission::mission_of(map);
    // CAM-3.1a: the start settings' target replaces the header's.
    let kind = s2_rules::mission::map_kind(path);
    if let Some(target) = s2_rules::mission::start_target(kind, viewer.start_target) {
        m.target = target;
    }
    mission.target = m.target;
    world.set_mission(m);
    // CAM-3.1b: a new campaign game's victory regions start explored
    // (an original's save has its exploration).
    if kind == 1 && new_game {
        world.explore_victory_regions();
    }
    if let Some(rules) = viewer.rules.as_ref() {
        let loaded = s2_rules::mission::script_for(path, rules).and_then(|s| {
            let Some(s) = s else { return Ok(None) };
            let mut events = s.on_loaded()?;
            events.extend(s.on_started()?);
            Ok(Some((s, events)))
        });
        match loaded {
            Ok(Some((s, events))) => {
                let rest = s2_rules::mission::submit(world, events);
                mission.apply(rest);
                script.0 = Some(s);
            }
            Ok(None) => {}
            Err(e) => {
                eprintln!("mission script: {e}");
                mission.notice = Some(format!("mission script: {e}"));
            }
        }
    }
}

/// `--scene`: the screenshot set-up on the map, and the camera over it.
/// Returns the building site it made, if any.
fn set_up_scene(viewer: &mut Viewer, world: &mut World, name: &str) -> Option<s2_sim::grid::Point> {
    let mut site = None;
    let mut framed = false;
    let by_name = |wanted: &str| {
        viewer
            .building_names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(wanted))
            .map(|(&id, _)| id)
    };
    let field = match name {
        // A woodcutter's hut site by the headquarters (GFX-OBJ-2.6).
        "woodcutter-site" => {
            site = by_name("WoodcutterHut").and_then(|id| scenes::building(world, PLAYER, id));
            site
        }
        "geologist" => scenes::geologist(world, PLAYER),
        // military:<type>:<n>: a finished military building with n
        // soldiers inside; coins-off:<type>:<n> with its coins
        // stopped (GFX-OBJ-8.1, 8.3).
        other if other.starts_with("military:") || other.starts_with("coins-off:") => {
            let parts: Vec<&str> = other.split(':').collect();
            let soldiers = parts.get(2).and_then(|n| n.parse().ok()).unwrap_or(1);
            site = parts.get(1).and_then(|t| by_name(t)).and_then(|id| {
                scenes::military(world, PLAYER, id, soldiers, parts[0] == "coins-off")
            });
            if let Some(at) = site {
                let inside = world.garrison(at).iter().filter(|s| s.present).count();
                let limit = world
                    .building_at(at)
                    .and_then(|b| world.building_type(b.building_type))
                    .map_or(0, |k| k.soldier_limit);
                info!(
                    "{other}: {inside} of {limit} soldiers inside in tick {}",
                    world.tick()
                );
            }
            site
        }
        // pair:<type>:<type>: two finished buildings side by side
        // (a project's model beside an original house).
        other if other.starts_with("pair:") => {
            let parts: Vec<&str> = other.split(':').collect();
            let first = parts.get(1).and_then(|t| by_name(t));
            let second = parts.get(2).and_then(|t| by_name(t));
            framed = true;
            first
                .zip(second)
                .and_then(|(a, b)| scenes::pair(world, PLAYER, a, b))
        }
        "waterway" => scenes::waterway(world, PLAYER),
        // ship-shore: the same ship without its window, framed as a
        // site is (a picture of the coast).
        "ship-shore" => {
            framed = true;
            scenes::ship(world, PLAYER)
        }
        // A ship on open water, its window open (UI-GAME-4.5).
        "ship" => {
            let at = scenes::ship(world, PLAYER);
            viewer.open = at;
            at
        }
        // building:<type>: a site of that type by the headquarters, built
        // by `--until-built 100` (a farm before and after its farmer comes,
        // `--until-door Farm`).
        other if other.starts_with("building:") => {
            site = by_name(&other["building:".len()..])
                .and_then(|id| scenes::building(world, PLAYER, id));
            site
        }
        // A barracks by the headquarters (its window, UI-GAME-4.3).
        "barracks" => viewer
            .building_names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case("Barracks"))
            .map(|(&id, _)| id)
            .and_then(|id| scenes::building(world, PLAYER, id)),
        _ => None,
    };
    match field {
        // A site is framed with the 3D camera's target 3 rows nearer
        // the camera, so it shows mid-screen above the bar.
        Some(field) if site.is_some() || framed => {
            viewer.focus = Some((field.0, field.1.saturating_sub(3), 1.0))
        }
        Some(field) => viewer.focus = Some((field.0, field.1, 1.0)),
        None => eprintln!("--scene {name}: no place for it on this map"),
    }
    site
}

/// The map's mission and the script of a campaign or tutorial map with its
/// first two callbacks (CAM-1.1, 2, 3; CAM-1.2): a save of ours brings the
/// mission it was saved with (`saved`); a real game that is not a plain
/// comparison begins its mission. `game` is whether it is a real game and
/// whether it is a new one (not the original's save).
fn set_up_mission(
    viewer: &Viewer,
    (mission, script): (&mut MissionUi, &mut MissionScriptRes),
    world: &mut World,
    (map, path): (&Map, &Path),
    saved: Option<&SavedMission>,
    (real_game, new_game): (bool, bool),
) {
    new_mission_ui(viewer, mission, map, path);
    script.0 = None;
    if let Some(saved) = saved {
        restore_mission(viewer, mission, script, path, saved);
    }
    // `--compare` of a new game (the look comparison, the golden images):
    // the game as `s2-app` plays it, the recorded games' (TRACE-8), which
    // sets no mission; `s2-app shot` checks that the states are equal.
    let plain = viewer.compare && new_game;
    if real_game && !plain && saved.is_none() {
        begin_mission(viewer, mission, script, world, map, path, new_game);
    }
}

/// The tool's set-up before the game's first frame: the screenshot scene
/// (`--scene`), then the ticks played ahead (`play_ahead`). Gives the seen
/// marks kept meanwhile and, for a loaded save, the tick it was loaded at.
/// `game` is whether it is a real game and whether it is a saved one.
fn scene_and_ahead(
    viewer: &mut Viewer,
    world: &mut World,
    aspect: f32,
    (real_game, saved): (bool, bool),
    script: &MissionScriptRes,
    mission: &mut MissionUi,
) -> (Option<PlayAhead>, Option<Tick>) {
    // --scene: the screenshot set-up, then the camera over it.
    let site = match viewer.scene.take() {
        Some(name) => set_up_scene(viewer, world, &name),
        None => None,
    };
    // GFX-VIEW-5.4 (g): a game the tool plays ahead keeps the settlers'
    // seen marks with the camera on the game's start view, one frame before
    // the first tick and one after each; the view's first frame is then the
    // jump to the scene.
    let plays_ahead = (viewer.until.built.is_some() && site.is_some()) || viewer.run > 0;
    // GFX-ANIM-3.8c1: a load makes the view anew at the save's tick.
    let loaded_at = saved.then(|| world.tick());
    // GFX-VIEW-2.1b (a): the map view is set up with the game's first
    // frame, before the ticks a tool plays ahead.
    viewer.setup_terrain = Some(world.terrain().clone());
    let mut ahead = plays_ahead.then(|| {
        let all_explored = !super::fog_drawn(real_game, viewer.no_fog);
        let mut ahead = PlayAhead::new(world, aspect, all_explored);
        ahead.frame(world);
        ahead
    });
    play_ahead(viewer, world, ahead.as_mut(), site, script, mission);
    (ahead, loaded_at)
}

/// `--until-built` and `--run`: the game played ahead before its first
/// frame, the computer players giving their commands before each tick as
/// in `advance_world`, each tick's seen marks kept in `ahead`.
fn play_ahead(
    viewer: &mut Viewer,
    world: &mut World,
    mut ahead: Option<&mut PlayAhead>,
    site: Option<s2_sim::grid::Point>,
    script: &MissionScriptRes,
    mission: &mut MissionUi,
) {
    let mut frame_ahead = |world: &World| {
        if let Some(ahead) = ahead.as_mut() {
            ahead.frame(world);
        }
    };
    // --until-built: on until the site has done that part of its work.
    if let (Some(percent), Some(at)) = (viewer.until.built, site) {
        let done = |w: &World| match w.site(at) {
            Some(s) => s.work_done * 100 >= percent * s.work_total && percent < 100,
            None => true,
        };
        while !done(world) && world.tick() < 20_000 {
            world.step();
            frame_ahead(world);
        }
        info!("site at {}% in tick {}", percent, world.tick());
    }
    // --run: play the game ahead.
    if viewer.run > 0 {
        let until = world.tick() + viewer.run;
        // --until-work: then on until the watched worker is in that step
        // (at most 3000 ticks more).
        let waits = viewer.until.work.is_some()
            || viewer.until.felled.is_some()
            || viewer.until.falling.is_some()
            || viewer.until.door.is_some();
        let limit = until + if waits { 3000 } else { 0 };
        while world.tick() < limit {
            if world.tick() >= until {
                let step = viewer.until.work.as_deref().unwrap_or("");
                if viewer.until.door.is_some() {
                    if door_held(viewer, world) {
                        info!("a door held open in tick {}", world.tick());
                        break;
                    }
                } else if let Some(after) = viewer.until.felled {
                    if let Some(tree) = felled_tree(world, after) {
                        info!("felled tree on {tree:?} in tick {}", world.tick());
                        break;
                    }
                } else if let Some(after) = viewer.until.falling {
                    if let Some(tree) = falling_tree(world, after) {
                        info!("falling tree on {tree:?} in tick {}", world.tick());
                        break;
                    }
                } else if watched_work(viewer, world).is_some_and(|w| w.starts_with(step)) {
                    break;
                }
            }
            // AI-2.1a: the computer players think last in the tick.
            match viewer.ai.as_mut() {
                Some(ai) => ai.step(world),
                None => world.step(),
            }
            campaign::after_step(world, script, mission);
            frame_ahead(world);
        }
        // `s2-app shot` checks that this is the headless game's state: the
        // parts of the dynamic state (the full hash also holds the rules
        // and the map's mission, which the viewer sets for a real game).
        let parts: Vec<String> = world
            .state_hashes()
            .iter()
            .map(|(name, hash)| format!("{name}={hash:016x}"))
            .collect();
        info!(
            "played to tick {}, state hash {:016x}, parts {}",
            world.tick(),
            world.state_hash(),
            parts.join(" ")
        );
    }
}

/// `--expand <ticks>`: the scripted expansion's ticks for a game being
/// loaded, only when it is a new game, never a save (CONTINUE of a save of
/// ours, or the original's).
pub(crate) fn scripted_expansion(scenario: Option<u64>, from_save: bool) -> Option<u64> {
    scenario.filter(|_| !from_save)
}

/// The name a save keeps for its map: the path below the last `maps`
/// folder, with `/` (`campaign/MISS_01.s2m`); without one, a relative name
/// as it is and a whole path's file name alone; never the folders of the
/// machine that wrote it.
pub(crate) fn saved_map_name(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let whole = path.starts_with(['/', '\\']) || path.as_bytes().get(1) == Some(&b':');
    match parts.iter().rposition(|p| p.eq_ignore_ascii_case("maps")) {
        Some(i) if i + 1 < parts.len() => parts[i + 1..].join("/"),
        _ if !whole => parts.join("/"),
        _ => parts.last().map_or_else(String::new, |p| (*p).to_owned()),
    }
}

/// The map of a save among the game's own maps `maps` (the install's and
/// the project's content set): the one with the same name below its maps
/// folder, else the one with the same file name without its extension. A
/// path the save names is never opened itself.
pub(crate) fn find_saved_map(saved: &str, maps: &[PathBuf]) -> Option<PathBuf> {
    let name = saved_map_name(saved);
    let same = |m: &&PathBuf| saved_map_name(&m.to_string_lossy()).eq_ignore_ascii_case(&name);
    if let Some(m) = maps.iter().find(same) {
        return Some(m.clone());
    }
    let file = name.rsplit('/').next().unwrap_or("");
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    maps.iter()
        .find(|m| map_name(m).eq_ignore_ascii_case(stem))
        .cloned()
}

/// The map's size `map` against the saved world's `world`, both width by
/// height: another size is another map (edited since the save, or another
/// of the same name), which the game cannot draw the save on.
pub(crate) fn map_fits_world(map: (u32, u32), world: (u32, u32)) -> Result<(), String> {
    if map == world {
        Ok(())
    } else {
        Err(format!(
            "its map is {} x {} fields, the saved game {} x {}",
            map.0, map.1, world.0, world.1
        ))
    }
}

/// A save of ours, and the map file it names, found among the game's own
/// maps and of the saved world's size.
fn read_own_save(viewer: &Viewer, file: &Path) -> Result<(Loaded, PathBuf), String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let rules = viewer
        .rules
        .as_ref()
        .ok_or("the game's rules did not load")?;
    let sim = rules.sim_rules().map_err(|e| e.to_string())?;
    // A save of another program or other rules overlays is refused;
    // so is a damaged one, also one that stops the game in its first ticks
    // (played on a copy first, docs/snapshot.md "The checks").
    let loaded = save::read_tried(
        &bytes,
        &viewer.save_mark,
        &sim,
        |world| {
            Some(s2_ai::AiSystem::new(
                s2_ai::AiConfig::new(rules, &sim),
                world,
            ))
        },
        save::TRIAL_TICKS,
    )
    .map_err(|e| e.to_string())?;
    let map = find_saved_map(&loaded.header.map, &viewer.maps).ok_or_else(|| {
        format!(
            "its map {} is not in the install",
            saved_map_name(&loaded.header.map)
        )
    })?;
    let info = read_game_file(&map)
        .and_then(|data| s2m::parse(&data).map_err(|e| e.to_string()))
        .map_err(|e| format!("its map {}: {e}", map_name(&map)))?
        .info;
    let terrain = loaded.world.terrain();
    map_fits_world((info.width, info.height), (terrain.width, terrain.height))?;
    Ok((loaded, map))
}

/// `--until-door`: a settler's step holds the door of the player's first
/// building of the type open (GFX-ANIM-6.1a b, as the drawing tests it).
pub(crate) fn door_held(viewer: &Viewer, world: &World) -> bool {
    use crate::animation::object_anim::{door_triggers, Stepper, ENTER_DISTANCE, LEAVE_DISTANCE};
    let Some(wanted) = viewer.until.door.as_ref() else {
        return false;
    };
    let Some(building) = world.buildings().find(|b| {
        b.owner == PLAYER
            && !b.under_construction
            && viewer
                .building_names
                .get(&b.building_type)
                .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
    }) else {
        return false;
    };
    let Some(flag) = world.terrain().neighbour(building.at, FLAG_DIRECTION) else {
        return false;
    };
    let doors = std::collections::HashMap::from([(building.at, flag)]);
    let steppers: Vec<Stepper> = world
        .settler_views()
        .iter()
        .filter_map(|v| {
            let id = match v.id {
                s2_sim::view::SettlerRef::Settler(n) => n as u64,
                s2_sim::view::SettlerRef::Carrier(n) => (1 << 32) | n as u64,
                _ => return None,
            };
            Some(Stepper {
                id,
                at: v.walk.at,
                next: v.walk.next,
                progress: v.walk.fraction(),
            })
        })
        .collect();
    !door_triggers(&doors, &steppers, ENTER_DISTANCE, LEAVE_DISTANCE).is_empty()
}

/// `--until-felled`: a tree on the player's land felled `after` ticks ago.
/// `--until-falling`: a tree of the player's whose felling began `after`
/// ticks ago (GFX-ANIM-3.8a: it falls from 30 to 53 ticks in).
pub(crate) fn falling_tree(world: &World, after: u64) -> Option<s2_sim::grid::Point> {
    world.deposits().find_map(|(field, _)| {
        let began = world.felling_began(field)?;
        (world.field_owner(field) == Some(PLAYER) && world.tick() == began + after).then_some(field)
    })
}

pub(crate) fn felled_tree(world: &World, after: u64) -> Option<s2_sim::grid::Point> {
    world.deposits().find_map(|(field, d)| match d.state {
        s2_sim::DepositState::Removing { since, .. }
            if world.fall_of(field).is_some()
                && world.field_owner(field) == Some(PLAYER)
                && world.tick() == since + after =>
        {
            Some(field)
        }
        _ => None,
    })
}

/// `--watch`, `--until-work`: the step of the watched building's worker,
/// by its name (`AtSpot { spot: .. }`).
pub(crate) fn watched_work(viewer: &Viewer, world: &World) -> Option<String> {
    let wanted = viewer.watch.as_ref()?;
    let building = world.buildings().find(|b| {
        b.owner == PLAYER
            && viewer
                .building_names
                .get(&b.building_type)
                .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
    })?;
    world
        .settler_views()
        .into_iter()
        .find_map(|v| match v.activity {
            s2_sim::view::Activity::Worker { building: b, .. } if b == building.at => v.detail,
            _ => None,
        })
}

/// " | computer players: 1 (normal), 2 (strong)" for the status lines.
pub(crate) fn ai_text(ai: Option<&s2_ai::AiSystem>) -> String {
    let Some(ai) = ai else {
        return String::new();
    };
    let players: Vec<String> = (0..8u8)
        .filter_map(|slot| {
            let p = ai.player(PlayerId(slot))?;
            let name = ["weak", "normal", "strong"][usize::from(p.profile_number) - 1];
            let state = if p.active { "" } else { ", out" };
            Some(format!("{slot} ({name}{state})"))
        })
        .collect();
    format!(" | computer players: {}", players.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save keeps its map's name below the maps folder, never the path of
    /// the machine that wrote it (a shared save would carry the writer's
    /// user folder); a name with no maps folder keeps the file name alone.
    // spec: none (our own save format, docs/snapshot.md "The game's save files": the map is kept by name)
    #[test]
    fn a_save_keeps_its_maps_name_not_its_path() {
        assert_eq!(
            saved_map_name(r"C:\Games\S2\DATA\MAPS\campaign\MISS_01.s2m"),
            "campaign/MISS_01.s2m"
        );
        assert_eq!(
            saved_map_name("/opt/s2/game/data/maps/MP_2P_Storm_Coast.s2m"),
            "MP_2P_Storm_Coast.s2m"
        );
        assert_eq!(saved_map_name(r"\\host\share\x.s2m"), "x.s2m");
        assert_eq!(saved_map_name("fixture:town4"), "fixture:town4");
    }

    /// A save's map is looked up only among the game's own maps (the
    /// install's and the project's content set): never a path the file
    /// names, even one that exists. Old saves that kept a whole path find
    /// the map of that name below the maps folder, then by its name alone.
    // spec: none (our own save format, docs/snapshot.md "The game's save files": the map is found only among the game's maps)
    #[test]
    fn a_saves_map_is_found_only_among_the_games_maps() {
        let root = std::env::temp_dir().join(format!("s2-saved-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let maps_dir = root.join("game").join("DATA").join("MAPS");
        std::fs::create_dir_all(maps_dir.join("campaign")).unwrap();
        let outside = root.join("elsewhere").join("Other.s2m");
        std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
        std::fs::write(&outside, b"not one of the game's").unwrap();
        let maps = vec![
            maps_dir.join("Storm.s2m"),
            maps_dir.join("campaign").join("MISS_01.s2m"),
            maps_dir.join("MISS_01.s2m"),
        ];
        assert_eq!(find_saved_map("Storm.s2m", &maps), Some(maps[0].clone()));
        assert_eq!(
            find_saved_map("campaign/MISS_01.s2m", &maps),
            Some(maps[1].clone())
        );
        assert_eq!(find_saved_map("MISS_01.s2m", &maps), Some(maps[2].clone()));
        // A whole path of an older save, another machine's install.
        assert_eq!(
            find_saved_map(r"D:\Spiele\S2\data\maps\campaign\miss_01.S2M", &maps),
            Some(maps[1].clone())
        );
        assert_eq!(
            find_saved_map(r"D:\x\Storm.s2m", &maps),
            Some(maps[0].clone())
        );
        // A file that exists but is not one of the game's maps.
        assert!(outside.is_file());
        assert_eq!(find_saved_map(&outside.to_string_lossy(), &maps), None);
        assert_eq!(find_saved_map(r"\\host\share\Gone.s2m", &maps), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The map found for a save must be the size of the saved world: a map
    /// edited since, or another of the same name, is refused with a reason.
    // spec: none (our own save format, docs/snapshot.md "The game's save files": the map's size is the saved world's)
    #[test]
    fn a_map_of_another_size_than_the_saved_world_is_refused() {
        assert_eq!(map_fits_world((64, 48), (64, 48)), Ok(()));
        let e = map_fits_world((64, 64), (64, 48)).unwrap_err();
        assert!(e.contains("64 x 64") && e.contains("64 x 48"), "{e}");
    }

    /// UI-MENU-2.1 (UI-MENU T20): the shipped free-game maps come out in the
    /// order read live; `_` sorts after the letters (`AB` before `A_B`) and a
    /// name that starts another comes first.
    // spec: UI-MENU-2.1 (UI-MENU T20)
    #[test]
    fn the_order_of_the_maps() {
        let want = [
            "MP_2P_Storm_Coast",
            "MP_2P_Summer_Breeze",
            "MP_4P_black_hole",
            "MP_4P_Close_Frontier",
            "MP_4P_crossroads",
            "MP_4P_DeathValley",
            "MP_4P_Fight",
            "MP_4P_Fight2",
            "MP_6P_Paradise_Island",
            "MP_6P_the_others",
            "sp01_big_fish",
            "sp11_southshore_attack",
            "AB",
            "A_B",
        ];
        let mut maps: Vec<PathBuf> = want
            .iter()
            .rev()
            .map(|n| PathBuf::from(format!("freeGameMaps/{n}.s2m")))
            .collect();
        sort_maps(&mut maps);
        let got: Vec<String> = maps
            .iter()
            .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        let mut expected: Vec<&str> = want.to_vec();
        // AB and A_B sort before every MP_ name (B < M); AB before A_B.
        expected.rotate_right(2);
        assert_eq!(got, expected);
    }
}
