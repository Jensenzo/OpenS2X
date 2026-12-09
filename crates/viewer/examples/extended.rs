//! The game with a project's extensions (docs/extending.md): a rules
//! overlay, an asset folder, sharper shadows, a system of its own, a main
//! menu entry with its page, lines of its own on the start screen and the
//! main menu, no intro film, the music's switches reported (the
//! original's music still plays), a camera that drifts while its switch
//! is on, its own window title, the player's profile file left
//! unwritten (changed settings are logged and kept in a copy of its own
//! in `Documents\S2\extended`), the thing under the pointer
//! logged at a Ctrl-click, F12's screenshots in `screens/extended`, and
//! its saves in `Documents\S2\extended\saves`, marked as its own, and
//! the game speed's sign drawn by the project (F8 the next speed).
//!
//!     cargo run -p s2-viewer --example extended -- --menu
//!
//! The asset folder is `EXTENDED_ASSETS` when set (laid out like the
//! install: `data/...`).

use s2_viewer::bevy::prelude::*;
use s2_viewer::extend::{
    BarButton, CameraFollow, CurrentSettings, InterfaceClaims, InterfaceCommand, InterfacePart,
    InterfaceScreen, InterfaceState, MapFrame, MapFrameSet, MapThings, MenuEntry, MusicSlot,
    PageWidget, SceneValues,
};
use s2_viewer::{
    Captions, EffectRule, Extensions, ModelReplacement, RenderOptions, SettingsOptions, TreeGrowth,
};

/// The woodcutter's hut costs one more stone: an overlay sees the
/// originals' globals and calls the same `properties` functions (LUA-PROP).
const DEARER_WOODCUTTERS: &str = "properties.bp_addCost(woodCutter, stone, 1)";

/// The project's own switches, shown on its page.
#[derive(Resource, Default)]
struct Switches {
    follow_camera: bool,
    music: usize,
}

/// The page of the main menu's EXTENDED entry: read from the app's world
/// every frame it is shown; the callbacks change the world.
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

/// The music hook: what the viewer's player switched to, and the volume a
/// project's own player would play it at.
fn music(mut slots: MessageReader<MusicSlot>, settings: Res<CurrentSettings>) {
    for slot in slots.read() {
        info!(
            "extended: music {slot:?} at volume {}",
            settings.get().music_volume()
        );
    }
}

/// The camera hook: while the page's "Follow camera" is on, the camera
/// follows a point drifting east one unit a second; the player's own
/// camera input takes it back and the switch goes off.
fn drift(time: Res<Time>, mut switches: ResMut<Switches>, mut follow: ResMut<CameraFollow>) {
    if follow.cleared {
        switches.follow_camera = false;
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

/// The map things hook: a Ctrl-click logs the nearest thing under the
/// pointer (a settler with the ware he carries, a ware, an animal) and
/// where it is drawn.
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
        let at = things.position(hit.thing);
        info!(
            "extended: {:?} (carrying {:?}) {:.1} away, at {at:?}",
            hit.thing, hit.carrying, hit.distance
        );
    }
}

/// The project's game speed sign, in the box it claims from the map at the
/// top right: the engine leaves its own sign out (`Extensions::interface`),
/// the project reads the speed and sends the bar's speed button on F8.
#[derive(Component)]
struct SpeedSign;

fn speed_sign(
    mut commands: Commands,
    state: Res<InterfaceState>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    mut claims: ResMut<InterfaceClaims>,
    mut sent: MessageWriter<InterfaceCommand>,
    mut sign: Query<(Entity, &mut Text), With<SpeedSign>>,
) {
    let in_game = state.screen == InterfaceScreen::Game;
    if in_game && keys.just_pressed(KeyCode::F8) {
        sent.write(InterfaceCommand::Bar(BarButton::Speed));
    }
    let text = format!("SPEED {}", state.speed);
    match (in_game, sign.single_mut()) {
        (true, Ok((_, mut shown))) => {
            if shown.0 != text {
                shown.0 = text;
            }
        }
        (true, Err(_)) => {
            commands.spawn((
                SpeedSign,
                Text::new(text),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(20.0),
                    top: Val::Px(20.0),
                    ..default()
                },
            ));
        }
        (false, Ok((entity, _))) => commands.entity(entity).despawn(),
        (false, Err(_)) => {}
    }
    let claimed = if in_game {
        vec![[window.width() - 140.0, 10.0, 130.0, 40.0]]
    } else {
        Vec::new()
    };
    if claims.boxes != claimed {
        claims.boxes = claimed;
    }
}

/// A line in the log for each screen the player goes to.
fn screens(state: Res<InterfaceState>, mut last: Local<Option<InterfaceScreen>>) {
    if *last != Some(state.screen) {
        *last = Some(state.screen);
        info!("extended: on the screen {:?}", state.screen);
    }
}

/// The map drawing's points: values for a project's surface shaders, here
/// the game's seconds and the hour (the game's own shaders do not read
/// them), and a line in the log for each map.
fn shader_values(map: MapFrame, mut values: ResMut<SceneValues>, mut seen: Local<Option<u64>>) {
    if !map.shown() {
        return;
    }
    values.0 = vec![[map.seconds(), map.hour(), 0.0, 0.0]];
    if *seen != map.map() {
        *seen = map.map();
        info!(
            "extended: a map of {:?} with {} buildings and {} kinds of ground",
            map.rect(),
            map.buildings().len(),
            map.ground_layers().len()
        );
    }
}

/// The repository's test models (`EXTENDED_ASSETS=tests/models`) in the
/// original's place: the well, the birches, the stonemason's rocks with the
/// fields and the empty sign, the carriers. Only those whose files the
/// asset folder holds: none, every model as the original's.
fn models() -> Vec<ModelReplacement> {
    let Some(dir) = std::env::var_os("EXTENDED_ASSETS") else {
        return Vec::new();
    };
    let mut well = ModelReplacement::building("Spring", "facets.glb");
    well.options.site_of = Some("Lumberjack".into());
    well.options.smoke = Some("Smoke".into());
    let birches = ["BirchA", "BirchB", "BirchC"].map(|kind| {
        let mut tree = ModelReplacement::tree(kind, "tree_round.glb");
        tree.far = Some("tree_round_far.glb".into());
        tree.options.growth = TreeGrowth::RootWidth;
        tree
    });
    // A pile of one, two and three stones for its six states.
    let objects = [
        ("StoneResourceA01", "stones_1.glb"),
        ("StoneResourceA02", "stones_2.glb"),
        ("StoneRessourceA03", "stones_3.glb"),
        ("StoneRessourceA04", "stones_3.glb"),
        ("StoneRessourceA05", "stones_3.glb"),
        ("StoneRessourceA06", "stones_3.glb"),
        ("Field01", "grain_tuft.glb"),
        ("Empty", "sign_post.glb"),
    ]
    .map(|(kind, file)| ModelReplacement::object(kind, file));
    let mut carrier = ModelReplacement::figure("Carrier", "figure.glb");
    carrier.far = Some("figure_far.glb".into());
    [well, carrier]
        .into_iter()
        .chain(birches)
        .chain(objects)
        .filter(|m| std::path::Path::new(&dir).join(&m.model).is_file())
        .collect()
}

fn main() -> std::process::ExitCode {
    let extensions = Extensions {
        rules_overlays: vec![s2_rules::Overlay {
            name: "woodcutter-costs-one-more-stone".into(),
            code: DEARER_WOODCUTTERS.as_bytes().to_vec(),
        }],
        asset_folders: std::env::var_os("EXTENDED_ASSETS")
            .map(Into::into)
            .into_iter()
            .collect(),
        render: RenderOptions {
            shadow_map_size: Some(4096),
            ..RenderOptions::default()
        },
        // The map's pipelines and light as the game has them: each is called
        // and changes nothing here.
        surface_pipeline: Some(Box::new(|surface, _pipeline| {
            debug!("extended: a pipeline of {surface:?}");
        })),
        surface_prepass: Some(Box::new(|surface, _pipeline| {
            debug!("extended: a shadow or prepass pipeline of {surface:?}");
        })),
        day_light: Some(Box::new(|_hour, light| light)),
        plugins: vec![Box::new(|app: &mut App| {
            app.init_resource::<Switches>()
                .init_resource::<SceneValues>()
                .add_systems(Update, shader_values.in_set(MapFrameSet))
                .add_systems(Startup, || {
                    // The player's folders and the game's, as the game
                    // finds them.
                    let profiles = s2_viewer::paths::users_folder();
                    let game = s2_viewer::paths::game_dir();
                    info!("extended: started, profiles in {profiles:?}, the game in {game:?}");
                })
                .add_systems(Update, (music, drift, pointed, speed_sign, screens));
        })],
        menu: vec![MenuEntry {
            label: "EXTENDED".into(),
            page: Box::new(page),
        }],
        // The game speed's sign is the project's (`speed_sign`).
        interface: vec![InterfacePart::Speed],
        captions: Captions {
            start_screen_title: Some("EXTENDED - BUILT ON OPENS2X".into()),
            main_menu_footer: Some(format!(
                "extended example, OpenS2X {}",
                env!("CARGO_PKG_VERSION")
            )),
        },
        skip_launch_films: true,
        // true: the project's own player plays on `MusicSlot`.
        music_external: false,
        window_title: Some("OpenS2X, extended".into()),
        settings: SettingsOptions {
            profile_write: false,
            app_settings_dir: None,
            // The settings pages' changes kept from start to start.
            profile_dir: s2_viewer::paths::documents().map(|d| d.join("S2").join("extended")),
        },
        on_settings_change: Some(Box::new(|settings| {
            info!(
                "extended: settings changed, music volume {}",
                settings.music_volume()
            );
        })),
        map_things: true,
        // Dust over a site while its builder hammers (the original shows
        // none there, GFX-OBJ-8.3b; the leveller's StoneDust taken).
        effects: vec![EffectRule {
            effect: "data/scripts/effects/StoneDust.pfx".into(),
            profession: "good_constructor".into(),
            work_loop: Some(0),
        }],
        screenshot_dir: Some("screens/extended".into()),
        // Its games apart from OpenS2X's, marked with its name and the
        // overlay above: OpenS2X does not load them, nor this program
        // OpenS2X's.
        save_dir: s2_viewer::paths::documents()
            .map(|d| d.join("S2").join("extended").join("saves")),
        project_name: Some("extended".into()),
        // Models of the game from the project's own files: the repository's
        // test models, when the asset folder holds them.
        models: models(),
        // A project's content set (`EXTENDED_CONTENT`): the game starts from
        // it, with or without an install (none: `--content`, a `content`
        // folder beside the program, else the install alone).
        content: std::env::var_os("EXTENDED_CONTENT").map(Into::into),
    };
    s2_viewer::run_with(true, extensions)
}
