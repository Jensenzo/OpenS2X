//! The program: options, the app with its plugins and systems, the game
//! folder.

pub(crate) mod options;
mod systems;
pub(crate) use options::*;
pub(crate) mod version;

use crate::game::{find_maps, load_rules, map_name, GameClock, InfoText, SpeedText, Viewer};
use crate::input::Hover;
use crate::tools::model::ViewMode;
use bevy::app::AppExit;
use bevy::prelude::*;
use s2_assets::GameDir;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

/// The game folder of the settings, or one the player picks (first run);
/// a picked folder is kept in the settings when it holds the game.
pub(crate) fn find_game_dir() -> Option<PathBuf> {
    let mut settings = crate::menus::settings::Settings::load();
    if let Some(dir) = settings.game_dir.clone() {
        if GameDir::new(&dir).is_ok() {
            return Some(dir);
        }
    }
    let picked = pick_game_folder()?;
    if let Err(e) = GameDir::new(&picked) {
        tell(&format!(
            "{} does not hold The Settlers II: 10th Anniversary ({e}). Choose the folder that contains the data folder.",
            picked.display()
        ));
        return None;
    }
    settings.game_dir = Some(picked.clone());
    settings.save();
    Some(picked)
}

/// The game folder kept in the settings, if it is there (no picker).
fn saved_game_dir() -> Option<PathBuf> {
    crate::menus::settings::Settings::load()
        .game_dir
        .filter(|dir| GameDir::new(dir).is_ok())
}

/// The project's content set (`docs/extending.md`, "A set of the
/// project's own"): the extensions', else `--content`, else, in a program
/// that is a project's (`named`), a `content` folder beside the `program`;
/// only a folder that is there. OpenS2X itself looks beside no program: a
/// folder unpacked there would change its rules and maps unasked.
fn content_set(
    project: &Option<PathBuf>,
    option: &Option<PathBuf>,
    named: bool,
    program: Option<&Path>,
) -> Option<PathBuf> {
    let given = project.clone().or_else(|| option.clone());
    if let Some(dir) = given {
        if dir.is_dir() {
            return Some(dir);
        }
        eprintln!("content set not found: {}", dir.display());
        return None;
    }
    program
        .filter(|_| named)
        .and_then(s2_assets::content_beside)
}

/// The `data/maps` folders of a project's folders that are there
/// ([`GameDir::project_folders`]): their maps are free game maps in any
/// folder but the campaign's and the tutorial's (`menus::menu::free_maps`).
pub(crate) fn project_map_folders(dir: &GameDir) -> Vec<PathBuf> {
    dir.project_folders()
        .iter()
        .filter_map(|folder| s2_assets::resolve(folder, "data/maps").ok())
        .filter(|maps| maps.is_dir())
        .collect()
}

/// Every map the game can show: the install's below its `data/maps`, then
/// the project's folders' (a map of the same path once), in the order of
/// UI-MENU-2.1.
pub(crate) fn all_maps(dir: &GameDir) -> Vec<PathBuf> {
    let mut maps = if dir.has_install() {
        find_maps(&dir.root().join("data/maps"))
    } else {
        Vec::new()
    };
    for folder in project_map_folders(dir) {
        for map in find_maps(&folder) {
            if !maps.contains(&map) {
                maps.push(map);
            }
        }
    }
    crate::game::sort_maps(&mut maps);
    maps
}

/// The game folder the program runs with, kept by [`run_with`].
static GAME_FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// The game folder the program runs with, as [`run_with`] found it:
/// `--game-dir`, else `S2_GAME_DIR`, else (the game) the program's
/// settings file, where the first run's folder picker puts it; only a
/// folder that is there. `None` before `run_with` has looked (it has when a
/// project's plugins are added) and without one. Read only.
pub fn game_dir() -> Option<PathBuf> {
    GAME_FOLDER.get().cloned()
}

/// Keep the game folder for [`game_dir`]; the first call wins.
fn keep_game_dir(dir: Option<&Path>) {
    if let Some(dir) = dir {
        let _ = GAME_FOLDER.set(dir.to_path_buf());
    }
}

/// The window's size: the game takes the profile's resolution (SET-4, at
/// least 800 x 600; made to fit the monitor once it is known,
/// `menus::display::apply`), the viewer a fixed one.
pub(crate) fn window_size(game: bool) -> (u32, u32) {
    if !game {
        return (1280, 900);
    }
    let saved = crate::menus::settings::Settings::load().resolution();
    crate::menus::display::windowed_size(saved, &Default::default())
}

/// SET-5.2: the game opens full screen when the player chose it; the
/// viewer and a fixed size (`--size`) never do.
fn window_mode(game: bool, fixed: bool) -> bevy::window::WindowMode {
    let fullscreen = game && !fixed && crate::menus::settings::Settings::load().fullscreen;
    crate::menus::display::window_mode(fullscreen)
}

#[cfg(windows)]
pub(crate) fn pick_game_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(crate::extend::picker_title())
        .pick_folder()
}

#[cfg(not(windows))]
pub(crate) fn pick_game_folder() -> Option<PathBuf> {
    eprintln!("set S2_GAME_DIR or pass --game-dir to the game folder");
    None
}

#[cfg(windows)]
pub(crate) fn tell(text: &str) {
    rfd::MessageDialog::new()
        .set_title(crate::extend::window_title())
        .set_description(text)
        .show();
}

#[cfg(not(windows))]
pub(crate) fn tell(text: &str) {
    eprintln!("{text}");
}

/// The log: the game's log file beside the console (and in the
/// investigation build, `--features frame-trace`, the span log's layer).
fn log_plugin() -> bevy::log::LogPlugin {
    #[cfg(feature = "frame-trace")]
    return bevy::log::LogPlugin {
        custom_layer: crate::tools::span_log::layers,
        filter: crate::tools::span_log::filter(),
        ..default()
    };
    #[cfg(not(feature = "frame-trace"))]
    bevy::log::LogPlugin {
        custom_layer: version::file_layer,
        ..default()
    }
}

/// Run the program: the viewer, or with `game` the game: it opens at the
/// main menu in the 3D view (unless a map is named) and finds the game
/// folder by `--game-dir`, `S2_GAME_DIR`, the settings, or by asking.
pub fn run(game: bool) -> ExitCode {
    run_with(game, crate::extend::Extensions::default())
}

/// [`run`] with a project's extensions (`docs/extending.md`); with
/// `Extensions::default()` it is [`run`]. `--assets` and `--rules-overlay`
/// add to them from the command line.
pub fn run_with(game: bool, extensions: crate::extend::Extensions) -> ExitCode {
    let mut app = match build_app(game, extensions) {
        Ok(app) => app,
        Err(code) => return code,
    };
    // Opening its window can move Windows' input clock, which a guard reads
    // as a person's input: the shared record says so first
    // (tools/own_input.rs).
    crate::tools::own_input::note(
        "the viewer's window opens (its opening can move the input clock)",
        15,
    );
    let exit = app.run();
    // The play harness ends with an error exit when a step failed.
    match exit {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}

/// The app with its plugins, resources and systems, from the command line
/// and the project's extensions; `Err` is the exit code when the program
/// ends before a window opens.
fn build_app(game: bool, extensions: crate::extend::Extensions) -> Result<App, ExitCode> {
    let program = std::env::current_exe().ok();
    let crate::extend::Extensions {
        mut rules_overlays,
        mut asset_folders,
        render,
        surface_pipeline,
        surface_prepass,
        day_light,
        plugins,
        menu: menu_entries,
        interface,
        captions,
        skip_launch_films,
        music_external,
        window_title,
        settings,
        on_settings_change,
        map_things,
        effects,
        screenshot_dir: project_shots,
        save_dir: project_saves,
        project_name,
        models,
        content: project_content,
    } = extensions;
    crate::extend::drawing::install(surface_pipeline, surface_prepass, day_light);
    crate::extend::install_program(window_title, settings, on_settings_change);
    let (entries, pages) = crate::extend::menu::split(menu_entries);
    let options = start_options(
        game,
        &project_content,
        project_name.is_some(),
        program.as_deref(),
    )?;
    let fixed_eye = camera_eye(&options)?;
    let game_dir = open_game_dir(
        &options,
        &project_content,
        project_name.is_some(),
        program.as_deref(),
        &mut asset_folders,
        &mut rules_overlays,
    )?;
    let models = replacement_models(models, &options, game_dir.as_ref(), &asset_folders)?;
    crate::extend::install(asset_folders, render.clone(), music_external, models);
    let (maps, current) = start_maps(&options, game_dir.as_ref())?;
    let model_view = model_view(&options, game_dir.as_ref())?;
    let rules = load_rules(game_dir.as_ref(), &rules_overlays);
    let save_mark = save_folders_and_mark(
        &options,
        project_saves,
        project_name.as_deref(),
        &rules_overlays,
        game_dir.as_ref(),
    );
    let viewer = Viewer::new(
        game,
        &options,
        rules,
        crate::game::ViewerStart {
            maps: maps.clone(),
            current,
            game_root: game_dir.as_ref().map(|d| d.root().to_path_buf()),
            screenshot_dir: crate::tools::shots::shot_folder(
                project_shots,
                &options.screenshot_dir,
            ),
            save_mark,
        },
    );
    let library = model_library(game_dir.as_ref(), &model_view);
    let play = play_harness(&options);
    let mut app = App::new();
    add_base(&mut app, game, &options, play);
    add_view(
        &mut app,
        &options,
        viewer,
        model_view,
        library,
        fixed_eye,
        render.clear_color,
    );
    app.insert_resource(start_menu(
        &options,
        &maps,
        skip_launch_films,
        entries.clone(),
        captions,
    ));
    add_game(&mut app, &options, start_mode(&options));
    add_project_parts(
        &mut app,
        (!entries.is_empty()).then_some(pages),
        interface,
        map_things,
        effects,
        plugins,
    );
    Ok(app)
}

/// The view's resources, plugins and messages, added in this order: the
/// clear colour, the time strategy (`--still`), the game, the model view,
/// the 3D view, the model library, then the hovers, the drawing plugins,
/// the interface and the sound's queue and state.
fn add_view(
    app: &mut App,
    options: &Options,
    viewer: Viewer,
    model_view: crate::tools::model::ModelView,
    library: crate::render::models3d::ModelLibrary,
    fixed_eye: Option<([f32; 3], [f32; 3])>,
    clear_color: [f32; 3],
) {
    app.insert_resource(ClearColor(Color::srgb(
        clear_color[0],
        clear_color[1],
        clear_color[2],
    )))
    // `--still`, `--compare`: the game is paused, so what follows game time
    // (tree sway and flag cloth, GFX-OBJ-2.4, 2.9; terrain wobble; water,
    // GFX-WATER-4.2: TRACE-5.2) stands, and the frame clock stands at 0,
    // so what follows it (messages, tooltips) is the same in every shot.
    // The shot waits by frames, not by time.
    .insert_resource(if options.still {
        bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO)
    } else {
        bevy::time::TimeUpdateStrategy::Automatic
    })
    .insert_resource(viewer)
    .insert_resource(model_view)
    .insert_resource({
        let mut view = crate::render::view3d::View3d::new(options.three_d, options.zoom);
        view.fixed_eye = fixed_eye;
        view
    })
    .insert_resource(library)
    .init_resource::<Hover>()
    .init_resource::<GameClock>()
    .init_resource::<crate::render::view3d::MapHover>()
    .init_resource::<crate::render::view3d::ShipHover>()
    .init_resource::<crate::extend::CameraFollow>()
    .add_plugins(crate::render::stored::StoredColoursPlugin)
    .add_plugins(crate::render::view3d::View3dPlugin)
    .add_plugins(crate::render::scene_clock::SceneClockPlugin)
    .add_plugins(crate::render::ship_view::ShipViewPlugin)
    .init_resource::<crate::render::portrait::BuildingPortrait>()
    .add_plugins(crate::ui::UiPlugin)
    .add_message::<crate::extend::MusicSlot>()
    .add_message::<crate::ui::game::StatsMenuOpened>()
    .init_resource::<crate::audio::SoundQueue>()
    .init_resource::<crate::audio::AudioState>();
}

/// The game's remaining resources and its systems: the films, the window
/// following the Graphics page, the mission, the start mode and the day's
/// clock, then the systems in their order and `--bench`'s marks.
fn add_game(app: &mut App, options: &Options, start_mode: ViewMode) {
    app.init_resource::<crate::films::video::Films>()
        // SET-5.2: the window follows the Graphics page (the game without a
        // fixed `--size` only).
        .add_systems(
            Update,
            (crate::menus::display::watch, crate::menus::display::apply).chain(),
        )
        .init_resource::<crate::menus::campaign::MissionUi>()
        .insert_non_send(crate::menus::campaign::MissionScriptRes::default())
        .insert_state(start_mode)
        .insert_resource(crate::render::view3d::DayClock {
            start: options.hour.unwrap_or(crate::render::world3d::START_HOUR),
            ..Default::default()
        });
    systems::add_startup(app);
    systems::add_map(app);
    systems::add_model(app);
    systems::add_always(app);
    // `--bench`: the frame-time benchmark's marks between the parts of the
    // map's update.
    if let Some(frames) = options.bench.frames {
        let bench = crate::tools::bench::Bench::new(
            frames,
            options.bench.report.clone(),
            options.bench.pan,
            options.bench.drag,
            options.bench.seconds,
            options.bench.log.clone(),
        );
        systems::add_bench(app, bench, options.bench.invariants);
    }
}

/// The maps to page through, the project's map folders set for the menus,
/// and the one to show first.
fn start_maps(
    options: &Options,
    game_dir: Option<&GameDir>,
) -> Result<(Vec<PathBuf>, usize), ExitCode> {
    let mut maps = game_dir.map(all_maps).unwrap_or_default();
    crate::menus::menu::set_project_maps(game_dir.map(project_map_folders).unwrap_or_default());
    let current = first_map(&mut maps, options.map.clone(), options.map_name.clone())?;
    Ok((maps, current))
}

/// The model view when a model is named (`--model`, `--model-shots`), else
/// the map.
fn start_mode(options: &Options) -> ViewMode {
    if options.model.is_some() || options.model_shots.is_some() {
        ViewMode::Model
    } else {
        ViewMode::Map
    }
}

/// The harness's tools, Bevy's plugins, the stand-ins' report, the fixed
/// window size and the sound's output, added first.
fn add_base(app: &mut App, game: bool, options: &Options, play: Option<crate::tools::play::Play>) {
    add_harness_tools(app, options, play);
    app.add_plugins(default_plugins(game, options));
    app.add_plugins(crate::render::instances::CpuInstancesPlugin);
    // The stand-ins' list after a start and a map's load, and at the exit.
    app.add_systems(Update, crate::standin::report)
        .add_systems(Last, crate::standin::report_at_exit);
    if !game || options.size.is_some() {
        app.insert_resource(crate::menus::display::FixedSize);
    }
    // SND-8.3: the positioned sounds' own source, with their pan.
    crate::audio::output::register(app);
}

/// Set where saves go (`--save-dir`, the project's folder) and give the
/// mark of this program's saves, which a save must have to load.
fn save_folders_and_mark(
    options: &Options,
    project_saves: Option<PathBuf>,
    project_name: Option<&str>,
    rules_overlays: &[s2_rules::Overlay],
    game_dir: Option<&GameDir>,
) -> s2_ai::save::SaveMark {
    if let Some(dir) = &options.save_dir {
        crate::menus::menu::set_save_folder(dir.clone());
    }
    if let Some(dir) = project_saves {
        crate::menus::menu::set_project_save_folder(dir);
    }
    let save_mark = s2_ai::save::SaveMark::of(project_name, rules_overlays);
    match game_dir {
        Some(dir) => save_mark.with_scripts(dir),
        None => save_mark,
    }
}

/// The 3D models' library, with the model view's textures and the sounds
/// of the models' clips.
fn model_library(
    game_dir: Option<&GameDir>,
    model_view: &crate::tools::model::ModelView,
) -> crate::render::models3d::ModelLibrary {
    let mut library = crate::render::models3d::ModelLibrary::new(
        game_dir.map(|d| d.root()),
        model_view.textures.clone(),
    );
    library.texture_copies = model_view.texture_copies.clone();
    library.index_clip_sounds();
    library
}

/// `--play`: the play harness's script, if one is named. The harness never
/// writes the player's settings or profile file: with a folder of its own
/// (`--profile-dir`) it writes there, else nothing.
fn play_harness(options: &Options) -> Option<crate::tools::play::Play> {
    if options.play.is_some() && options.profile_dir.is_none() {
        crate::menus::settings::hold_files();
    }
    options
        .play
        .as_deref()
        .and_then(crate::tools::play::script)
        .map(|steps| {
            // The display is kept on for the run and woken first, before
            // the window opens (tools/play/display.rs).
            let display = crate::tools::play::display::hold();
            crate::tools::play::Play::new(
                steps,
                options.play_report.clone(),
                options.screenshot_dir.clone(),
            )
            .with_note(display.note())
        })
}

/// The menus' first state: the screen the options name, the intro first in
/// the game, the project's menu entries and captions, and `--mute`.
fn start_menu(
    options: &Options,
    maps: &[PathBuf],
    skip_launch_films: bool,
    entries: Vec<String>,
    captions: crate::extend::Captions,
) -> crate::menus::menu::MenuState {
    let mut menu = crate::menus::menu::MenuState::start(
        options.menu,
        options.menu_screen.as_deref(),
        options.free_game.as_deref(),
        options.mission.as_deref(),
        maps,
        options.start_resources,
    );
    // UI-MENU-0.1: the game opens with the intro (the logo films
    // are left out); `--menu` goes straight to the main menu.
    if options.intro && menu.screen == crate::menus::menu::Screen::Main && menu.pending.is_empty() {
        menu.screen = crate::menus::menu::opening_screen(skip_launch_films);
    }
    menu.entries = entries;
    menu.captions = captions;
    // `--mute`: nobody hears this run; the sounds run as ever.
    if options.mute {
        menu.settings.volumes = [0.0; 4];
    }
    menu
}

/// What a project adds to the app: the settings it reads, its menu pages,
/// the interface parts it draws, the things on the map, its particle
/// effects, its drawing systems and its own plugins (`docs/extending.md`).
fn add_project_parts(
    app: &mut App,
    pages: Option<crate::extend::menu::Pages>,
    interface: Vec<crate::extend::InterfacePart>,
    map_things: bool,
    effects: Vec<crate::extend::EffectRule>,
    plugins: Vec<crate::extend::AppHook>,
) {
    // The settings a project reads (`docs/extending.md`), kept as the
    // menu's.
    let settings = app
        .world()
        .resource::<crate::menus::menu::MenuState>()
        .settings
        .clone();
    app.insert_resource(crate::extend::CurrentSettings::new(settings))
        .add_systems(
            Update,
            crate::extend::sync_settings.after(crate::ui::apply_actions),
        );
    // A project's menu pages (`docs/extending.md`): their callbacks and
    // rows after the frame's menu actions.
    if let Some(pages) = pages {
        app.insert_resource(pages).add_systems(
            Update,
            crate::extend::menu::run_page
                .after(crate::ui::apply_actions)
                .run_if(in_state(ViewMode::Map)),
        );
    }
    // The interface's points, and the parts a project draws itself.
    crate::extend::interface::add(app, interface);
    // The things on the map for a project, while it asks for them.
    crate::extend::things::add(app, map_things);
    // A project's particle effects at settlers at work.
    crate::render::view3d::add_effects(app, effects);
    // Where a project's drawing systems go, and its shaders' values.
    crate::extend::drawing::add(app);
    // A project's own systems and plugins (`docs/extending.md`).
    for plugin in plugins {
        plugin(app);
    }
}

/// The harness's tools of the command line: the play script (`--play`), the
/// pointer forgotten (`--still`) and the colour probe (`--colour-probe`).
fn add_harness_tools(app: &mut App, options: &Options, play: Option<crate::tools::play::Play>) {
    if let Some(play) = play {
        app.insert_resource(play).add_systems(
            First,
            crate::tools::play::drive.run_if(in_state(ViewMode::Map)),
        );
    }
    // `--still`: the window passes the pointer through (`default_plugins`),
    // but the pointer's last place over it still came in; the interface
    // forgets it every frame, so no hover or tooltip depends on where the
    // desktop's pointer happens to be (the golden pictures' building windows
    // did).
    if options.still {
        app.add_systems(First, crate::tools::shots::forget_pointer);
    }
    if let Some(report) = options.colour_probe.clone() {
        app.insert_resource(crate::tools::colour_probe::ColourProbe::new(report))
            .add_systems(
                Update,
                crate::tools::colour_probe::drive.run_if(in_state(ViewMode::Map)),
            );
    }
}

/// Bevy's plugins with the window, the renderer and the log set for this
/// program and its options.
fn default_plugins(game: bool, options: &Options) -> bevy::app::PluginGroupBuilder {
    DefaultPlugins
        // The game's log file gets the console's messages too.
        .set(log_plugin())
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: if game {
                    crate::extend::window_title()
                } else {
                    "s2-viewer"
                }
                .into(),
                resolution: options.size.unwrap_or_else(|| window_size(game)).into(),
                mode: window_mode(game, options.size.is_some()),
                // `--bench`: frames as fast as they come, not held to
                // the screen's refresh, so the times are the work's
                // (`--bench-vsync`: held, as a player sees the game).
                present_mode: if options.bench.frames.is_some() && !options.bench.vsync {
                    bevy::window::PresentMode::AutoNoVsync
                } else {
                    bevy::window::PresentMode::default()
                },
                ..default()
            }),
            // `--still`: the pointer passes through the window, so
            // no hover marker or highlight depends on where the
            // desktop's pointer happens to be.
            primary_cursor_options: Some(bevy::window::CursorOptions {
                hit_test: !options.still,
                ..default()
            }),
            ..default()
        })
        // `--compare`: every pipeline ready in the frame that first
        // needs it, so the shot one frame after the scene is built
        // shows all of it.
        .set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation: options.compare,
            ..default()
        })
        // The instance data built on the CPU (`render::instances`).
        .set(crate::render::instances::pbr_plugin())
}

/// The command line read, with what a game's start adds to it; `Err` is the
/// exit code when the program ends here (`--version`, `--write-test-set`,
/// `--probe-window`, a wrong option).
fn start_options(
    game: bool,
    project_content: &Option<PathBuf>,
    has_project_name: bool,
    program: Option<&Path>,
) -> Result<Options, ExitCode> {
    match parse_args(game) {
        Ok(mut options) => {
            if options.version {
                version::use_parent_console();
                println!("{}", version::line(crate::extend::window_title()));
                return Err(ExitCode::SUCCESS);
            }
            // `--write-test-set`: the test set of our own, nothing else.
            if let Some(dir) = options.write_test_set.clone() {
                version::use_parent_console();
                return Err(match crate::content::write_test_set(&dir) {
                    Ok(()) => {
                        println!("test set written to {}", dir.display());
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("{}: {e}", dir.display());
                        ExitCode::FAILURE
                    }
                });
            }
            // `--probe-window`: the probe beside a timed run, nothing else.
            if let Some(log) = options.probe_window.clone() {
                return Err(crate::tools::probe_window::run(
                    log,
                    options.bench.seconds,
                    options.probe_at,
                ));
            }
            // The investigation build's span log (tools/span_log.rs).
            #[cfg(feature = "frame-trace")]
            if let Some(log) = &options.bench.log {
                crate::tools::span_log::open(log);
            }
            // `--profile-dir` before anything reads the settings: the first
            // run's look for the game folder (and the folder question's
            // answer) uses that folder's settings, not the player's.
            if let Some(dir) = &options.profile_dir {
                crate::menus::settings::keep_files_in(dir.clone());
            }
            if game {
                // The game's log, beside its settings, starts with the
                // version line (as the console's output does).
                let line = version::line(crate::extend::window_title());
                eprintln!("{line}");
                let log = crate::menus::settings::path().and_then(|p| version::log_path(&p));
                if let Some(path) = log {
                    if let Err(e) = version::start_log(&path, &line) {
                        eprintln!("no log file {}: {e}", path.display());
                    }
                }
                if options.map.is_none() && options.map_name.is_none() && options.save.is_none() {
                    options.intro = !options.menu && options.menu_screen.is_none();
                    options.menu = true;
                }
                // A content set of the project's own: no picker; an install
                // is used only when one is named or kept in the settings.
                if options.game_dir.is_none() {
                    options.game_dir = if content_set(
                        project_content,
                        &options.content,
                        has_project_name,
                        program,
                    )
                    .is_some()
                    {
                        saved_game_dir()
                    } else {
                        find_game_dir()
                    };
                }
            }
            Ok(options)
        }
        Err(message) => {
            if !message.is_empty() {
                eprintln!("{message}");
            }
            eprintln!("{USAGE}");
            Err(ExitCode::from(2))
        }
    }
}

/// A camera's eye and the direction it looks in.
type Eye = ([f32; 3], [f32; 3]);

/// `--camera`: the look comparison's camera (TRACE-8).
fn camera_eye(options: &Options) -> Result<Option<Eye>, ExitCode> {
    match &options.camera {
        None => Ok(None),
        Some(path) => {
            let read = std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|text| crate::tools::camera_file::CameraFile::parse(&text));
            match read {
                Ok(c) => Ok(c.eye.zip(c.dir)),
                Err(e) => {
                    eprintln!("--camera {}: {e}", path.display());
                    Err(ExitCode::from(2))
                }
            }
        }
    }
}

/// The game folder: the install, the content set over it and the asset
/// folders over both; the rules overlays of `--rules-overlay` read.
fn open_game_dir(
    options: &Options,
    project_content: &Option<PathBuf>,
    has_project_name: bool,
    program: Option<&Path>,
    asset_folders: &mut Vec<PathBuf>,
    rules_overlays: &mut Vec<s2_rules::Overlay>,
) -> Result<Option<GameDir>, ExitCode> {
    let install = options
        .game_dir
        .as_ref()
        .and_then(|dir| match GameDir::new(dir) {
            Ok(dir) => Some(dir),
            Err(e) => {
                eprintln!("{e}");
                None
            }
        });
    let content = content_set(project_content, &options.content, has_project_name, program);
    if let Some(set) = &content {
        eprintln!(
            "content set {}{}",
            set.display(),
            if install.is_some() {
                ", over the install"
            } else {
                ", no install"
            }
        );
    }
    let game_dir = GameDir::of(install, content.as_deref());
    keep_game_dir(game_dir.as_ref().map(GameDir::root));
    // Models, animations, sounds and textures read ahead off the main
    // thread (`files`), so a game's first reads do not wait for the disk.
    if let Some(dir) = game_dir.as_ref() {
        crate::files::start(dir.root());
    }
    asset_folders.extend(options.asset_folders.iter().cloned());
    // The content set over an install is the first of the asset folders
    // (every file lookup goes through them, `extend::find`).
    let first_overlays = game_dir.as_ref().map_or(0, |dir| dir.overlays().len());
    if let Some(dir) = &game_dir {
        asset_folders.splice(0..0, dir.overlays().iter().cloned());
    }
    for file in &options.rules_overlays {
        match std::fs::read(file) {
            Ok(code) => rules_overlays.push(s2_rules::Overlay {
                name: file.display().to_string(),
                code,
            }),
            Err(e) => {
                eprintln!("{}: {e}", file.display());
                return Err(ExitCode::FAILURE);
            }
        }
    }
    Ok(game_dir.map(|dir| {
        asset_folders
            .iter()
            .skip(first_overlays)
            .fold(dir, |dir, folder| dir.with_overlay(folder))
    }))
}

/// The project's model replacements with those of `--replace-model`.
fn replacement_models(
    mut models: Vec<crate::extend::ModelReplacement>,
    options: &Options,
    game_dir: Option<&GameDir>,
    asset_folders: &[PathBuf],
) -> Result<crate::extend::Replacements, ExitCode> {
    // `--replace-model` adds to the project's (a later one of a target wins).
    // A file that cannot be drawn stops the start with its name, not a hole
    // in the map.
    models.extend(options.models.iter().cloned());
    let models = crate::extend::Replacements::new(models).and_then(|models| {
        if let Some(dir) = game_dir {
            models.unusable(asset_folders, dir.root())?;
        }
        Ok(models)
    });
    models.map_err(|e| {
        eprintln!("{e}");
        ExitCode::FAILURE
    })
}

/// The index of the map shown first: `--map`'s file (added to the list when
/// it is not in it), `--map-name`'s, or the first.
fn first_map(
    maps: &mut Vec<PathBuf>,
    map: Option<PathBuf>,
    named: Option<String>,
) -> Result<usize, ExitCode> {
    let current = if let Some(file) = map {
        // Show the given file; keep it in the list so N / P still cycle.
        match maps.iter().position(|path| *path == file) {
            Some(index) => index,
            None => {
                maps.insert(0, file);
                0
            }
        }
    } else if let Some(name) = named {
        let wanted = name.trim_end_matches(".s2m");
        match maps
            .iter()
            .position(|path| map_name(path).eq_ignore_ascii_case(wanted))
        {
            Some(index) => index,
            None => {
                eprintln!("no map named {name} under data/maps of the install");
                return Err(ExitCode::FAILURE);
            }
        }
    } else {
        0
    };
    if maps.is_empty() {
        eprintln!("no map to show: give --map <file>, or --game-dir / S2_GAME_DIR\n{USAGE}");
        return Err(ExitCode::FAILURE);
    }
    Ok(current)
}

/// The model view of `--model` and `--model-shots`.
fn model_view(
    options: &Options,
    game_dir: Option<&GameDir>,
) -> Result<crate::tools::model::ModelView, ExitCode> {
    let mut model_view = crate::tools::model::ModelView::new(
        game_dir.as_ref().map(|d| d.root()),
        options.model.as_deref(),
    );
    if let Some(dir) = options.model_shots.clone() {
        if let Some(list) = &options.model_list {
            match crate::tools::model::read_model_list(list, game_dir.as_ref().map(|d| d.root())) {
                Ok(files) => model_view.files = files,
                Err(e) => {
                    eprintln!("{}: {e}", list.display());
                    return Err(ExitCode::FAILURE);
                }
            }
            model_view.current = 0;
        }
        model_view.shots = Some(crate::tools::model::ModelShots::new(
            dir,
            options.zoom.unwrap_or(crate::render::world3d::START_ZOOM),
        ));
    }
    Ok(model_view)
}

pub(crate) fn setup(mut commands: Commands) {
    // GFX-VIEW-2.6 c: the menus and the 2D map composite on stored values,
    // as the map camera does (`render::stored`).
    commands.spawn((Camera2d, bevy::camera::CompositingSpace::Srgb));
    commands.spawn((
        SpeedText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(34.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            right: px(8),
            padding: UiRect::all(px(8)),
            ..default()
        },
    ));
    commands.spawn((
        InfoText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(8),
            padding: UiRect::all(px(6)),
            ..default()
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `content` folder beside the program is a project's only: the plain
    /// game (no project name) does not take it, named ones do; a set given
    /// by `--content` or the extensions is always taken.
    // spec: none (docs/extending.md "A set of the project's own")
    #[test]
    fn the_plain_game_takes_no_content_folder_beside_it() {
        let root = std::env::temp_dir().join(format!("s2-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("content/data/scripts")).unwrap();
        let program = root.join("OpenS2X.exe");
        let set = root.join("content");
        assert_eq!(content_set(&None, &None, false, Some(&program)), None);
        assert_eq!(
            content_set(&None, &None, true, Some(&program)),
            Some(set.clone())
        );
        assert_eq!(
            content_set(&Some(set.clone()), &None, false, None),
            Some(set.clone())
        );
        let option = Some(set.clone());
        assert_eq!(content_set(&None, &option, false, None), Some(set));
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The game folder hook (docs/extending.md): none before `run_with` has
    /// found one, then the folder it runs with (the first kept wins).
    // spec: none (the game folder, read only)
    #[test]
    fn the_game_folder_is_the_one_the_program_found() {
        assert_eq!(crate::paths::game_dir(), None);
        keep_game_dir(None);
        assert_eq!(game_dir(), None);
        keep_game_dir(Some(Path::new("C:/Games/S2")));
        assert_eq!(crate::paths::game_dir(), Some(PathBuf::from("C:/Games/S2")));
        keep_game_dir(Some(Path::new("elsewhere")));
        assert_eq!(game_dir(), Some(PathBuf::from("C:/Games/S2")));
    }
}
