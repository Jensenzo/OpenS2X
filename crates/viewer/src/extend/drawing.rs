//! The drawing's extension points: a word in the map surfaces' render
//! pipelines, values a project's shaders read beside the light, a word in
//! the day's light, and what the map view draws, read only
//! (`docs/extending.md`, "Drawing the map otherwise"). Not part of the
//! original game; unused, nothing of it runs.

use std::sync::OnceLock;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::RenderPipelineDescriptor;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::Shader;

use crate::render::view3d::{DayClock, Daylight, View3d};
use crate::render::world3d;
use s2_sim::grid::direction::FLAG_DIRECTION;

pub use crate::render::view3d::{MapCamera3d as MapCamera, MapSun};
pub use crate::render::world3d::DayLight;

/// What a render pipeline of the map draws. Non-exhaustive: a `match` on it
/// needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Surface {
    /// Everything standing or lying on the ground (`object.wesl`).
    Object,
    /// The ground (`terrain.wesl`).
    Terrain,
    /// The water (`water.wesl`).
    Water,
}

/// Called once for each render pipeline of a surface of the map, after the
/// game has set it up: a project can put its own vertex or fragment shader,
/// shader definitions or blend state in. As
/// [`Extensions::surface_pipeline`](super::Extensions::surface_pipeline)
/// it is called for the drawn passes only; as
/// [`Extensions::surface_prepass`](super::Extensions::surface_prepass) for
/// the shadow map and the prepasses only (there a pipeline may have no
/// fragment stage).
///
/// A shader put in reads the bindings, the vertex layout and the stage
/// outputs of the one it replaces, so it begins as a copy of it. **Those
/// are not stable between releases**: compare the copy with the new
/// version's shader at every update.
pub type SurfacePipeline = Box<dyn Fn(Surface, &mut RenderPipelineDescriptor) + Send + Sync>;

/// Called with the environment clock's hour (0 to 24) and the day table's
/// light of it, each frame a map with a day table is shown and once when
/// its scene is built; what it returns lights the map.
pub type DayLightHook = Box<dyn Fn(f32, DayLight) -> DayLight + Send + Sync>;

/// Values a project's surface shaders read after the scene's light. A
/// project inserts the resource and changes it when it likes (a system in
/// [`MapFrameSet`] reaches the frame it runs in). The objects (binding 10
/// of the material group), the ground (15) and the water (9) bind one
/// read-only storage buffer: three `vec4<f32>` of the light, then these in their
/// order. Without the resource, or empty, the buffer holds the light alone.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SceneValues(pub Vec<[f32; 4]>);

/// In `Update`, after the frame's day light is set and the cameras are
/// placed, before [`SceneValues`] go to the shaders: where a project's
/// systems that follow the map's drawing belong.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapFrameSet;

/// A building on the map, for a project's own drawing. Places are in
/// Bevy's world coordinates, those of the scene's `Transform`s.
#[derive(Debug, Clone, PartialEq)]
pub struct MapBuilding {
    /// Its map field.
    pub field: (u32, u32),
    /// Its type by its name in the rules.
    pub building: String,
    /// Where it stands.
    pub place: Vec3,
    /// The buildings' turn.
    pub turn: Quat,
    /// Its flag's place (none at the map's edge).
    pub flag: Option<Vec3>,
    /// Still being built.
    pub under_construction: bool,
    /// It has a worker or soldiers, or is a storehouse.
    pub occupied: bool,
    /// Its worker is at his work in it.
    pub working: bool,
    /// The player has explored its field.
    pub explored: bool,
}

/// What can be placed on a field, as the build help shows it
/// (GFX-VIEW-6.1, ECO-PLACE-4.1): the best of a flag, a building's size, a
/// mine or a harbour. Non-exhaustive: a `match` on it needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BuildClass {
    /// Only a flag.
    Flag,
    /// A small building.
    Small,
    /// A medium building.
    Medium,
    /// A large building.
    Large,
    /// A mine.
    Mine,
    /// A harbour.
    Harbor,
}

impl BuildClass {
    /// The class of a field's placement, none where nothing fits.
    fn of(placement: s2_sim::Placement) -> Option<Self> {
        use s2_sim::Placement as P;
        Some(match placement {
            P::Nothing => return None,
            P::Flag => Self::Flag,
            P::Small => Self::Small,
            P::Medium => Self::Medium,
            P::Large => Self::Large,
            P::Mine => Self::Mine,
            P::Harbor => Self::Harbor,
        })
    }
}

/// A field the build help marks, for a project's own marks
/// ([`InterfacePart::BuildHelp`](super::InterfacePart::BuildHelp)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildPlace {
    /// Its map field.
    pub field: (u32, u32),
    /// What fits there.
    pub class: BuildClass,
    /// The field's point on the ground, in Bevy's world coordinates.
    pub place: Vec3,
}

/// What the map view draws this frame, read only: a system parameter of a
/// project's own systems (`fn system(map: MapFrame)`). Each value is worked
/// out when it is asked for, so a project pays for what it reads.
#[derive(SystemParam)]
pub struct MapFrame<'w> {
    viewer: Res<'w, crate::game::Viewer>,
    view: Res<'w, View3d>,
    day: Res<'w, DayClock>,
    light: Res<'w, Daylight>,
    clock: Res<'w, crate::game::GameClock>,
}

impl MapFrame<'_> {
    /// The 3D view shows a map and its scene is built.
    pub fn shown(&self) -> bool {
        self.view.active && self.view.built_for().is_some() && self.viewer.world.is_some()
    }

    /// Which map load the scene was built for: another number after every
    /// load (a project's own things of the map are then to be made again).
    pub fn map(&self) -> Option<u64> {
        self.view.built_for()
    }

    /// The environment clock's hour, 0 to 24.
    pub fn hour(&self) -> f32 {
        self.day.hour.rem_euclid(24.0)
    }

    /// The environment clock's hours since the map's start (not wrapped).
    pub fn hours_played(&self) -> f32 {
        self.day.hour - self.day.start
    }

    /// The light the map is drawn in (after [`DayLightHook`]).
    pub fn light(&self) -> DayLight {
        self.light.0
    }

    /// Game seconds since the program's start (what moves with the game:
    /// they stand while it is paused).
    pub fn seconds(&self) -> f32 {
        self.clock.seconds
    }

    /// The world's tick.
    pub fn tick(&self) -> Option<u64> {
        self.viewer.world.as_ref().map(|w| w.tick())
    }

    /// The map's rectangle: the least and the greatest x and z.
    pub fn rect(&self) -> (Vec2, Vec2) {
        let frame = self.view.frame;
        let [x0, z0] = frame.sample_xz(0, 0);
        let [x1, z1] = frame.sample_xz(i64::from(frame.columns) - 1, i64::from(frame.rows) - 1);
        // Bevy's z is the game's negated.
        (Vec2::new(x0, -z1), Vec2::new(x1, -z0))
    }

    /// The point on the ground the camera looks at (its x and z).
    pub fn middle(&self) -> Vec2 {
        let [x, _, z] = self.view.rig.target;
        Vec2::new(x, -z)
    }

    /// The ground's height at a point, under water too (none without a map).
    pub fn ground(&self, x: f32, z: f32) -> Option<f32> {
        let world = self.viewer.world.as_ref()?;
        Some(world3d::ground_height(world.terrain(), x, -z))
    }

    /// The height of the water's surface.
    pub fn water(&self) -> f32 {
        world3d::WATER_SURFACE
    }

    /// The ground's layers by the rules names of their patterns, in the
    /// order of the terrain shader's `layers` (empty: a pattern without a
    /// name).
    pub fn ground_layers(&self) -> Vec<String> {
        let Some(map) = &self.viewer.map else {
            return Vec::new();
        };
        crate::render::view3d::layer_patterns(map)
            .iter()
            .map(|id| {
                self.viewer
                    .rules
                    .as_ref()
                    .and_then(|r| r.patterns.get(*id))
                    .and_then(|p| p.name.clone())
                    .unwrap_or_default()
            })
            .collect()
    }

    /// The buildings on the map, whoever's, with the sites. They change
    /// with the world's [`tick`](Self::tick) only: ask once a tick.
    pub fn buildings(&self) -> Vec<MapBuilding> {
        let Some(world) = &self.viewer.world else {
            return Vec::new();
        };
        buildings_of(world, &self.viewer.building_names, self.viewer.fog_shown())
    }

    /// The fields the build help marks (GFX-VIEW-6.1), the one under the
    /// pointer included: whatever the construction view's switch, so a
    /// project may mark a few round the pointer alone. They change with the
    /// world's [`tick`](Self::tick) only: ask once a tick, or use
    /// [`build_class`](Self::build_class) for a few fields.
    pub fn build_places(&self) -> Vec<BuildPlace> {
        let Some(world) = &self.viewer.world else {
            return Vec::new();
        };
        build_places_of(world, &self.view.frame)
    }

    /// What fits on a field, as the build help shows it (none where nothing
    /// does or off the map).
    pub fn build_class(&self, field: (u32, u32)) -> Option<BuildClass> {
        BuildClass::of(self.viewer.world.as_ref()?.placement_at(field))
    }

    /// A field's point on the ground, in Bevy's world coordinates (none off
    /// the map).
    pub fn field_place(&self, field: (u32, u32)) -> Option<Vec3> {
        let world = self.viewer.world.as_ref()?;
        world
            .terrain()
            .contains(field)
            .then(|| field_place_of(world, &self.view.frame, field))
    }
}

/// GFX-VIEW-6.1: every field with a build class, at the point the build
/// help's icon stands on.
fn build_places_of(world: &s2_sim::World, frame: &world3d::Frame) -> Vec<BuildPlace> {
    world
        .terrain()
        .fields()
        .filter_map(|field| {
            Some(BuildPlace {
                field,
                class: BuildClass::of(world.placement_at(field))?,
                place: field_place_of(world, frame, field),
            })
        })
        .collect()
}

fn field_place_of(world: &s2_sim::World, frame: &world3d::Frame, field: (u32, u32)) -> Vec3 {
    let [x, z] = frame.field_xz(field.0, field.1);
    let y = world3d::ground_height(world.terrain(), x, z);
    Vec3::from(world3d::to_bevy([x, y, z]))
}

fn buildings_of(
    world: &s2_sim::World,
    names: &std::collections::HashMap<u32, String>,
    fog: bool,
) -> Vec<MapBuilding> {
    let terrain = world.terrain();
    let working: std::collections::HashSet<_> = world
        .settler_views()
        .iter()
        .filter_map(|v| match v.activity {
            s2_sim::view::Activity::Worker {
                building,
                phase: s2_sim::view::WorkPhase::Working,
                ..
            } => Some(building),
            _ => None,
        })
        .collect();
    let place = |at: s2_sim::grid::Point| {
        Vec3::from(world3d::to_bevy(world3d::building_position(
            terrain, at.0, at.1,
        )))
    };
    world
        .buildings()
        .map(|b| MapBuilding {
            field: (b.at.0, b.at.1),
            building: names.get(&b.building_type).cloned().unwrap_or_default(),
            place: place(b.at),
            turn: Quat::from_rotation_y(world3d::bevy_yaw(
                (s2_assets::model_tables::DEFAULT_BUILDING_HEADING as f32).to_radians(),
            )),
            flag: terrain.neighbour(b.at, FLAG_DIRECTION).map(place),
            under_construction: b.under_construction,
            occupied: b.workers > 0
                || world.warehouse(b.at).is_some()
                || world.military_at(b.at).is_some(),
            working: working.contains(&b.at),
            explored: !fog || world.is_explored(crate::game::PLAYER, b.at),
        })
        .collect()
}

/// The drawing's callbacks, set once at start.
struct Drawing {
    surface_pipeline: Option<SurfacePipeline>,
    surface_prepass: Option<SurfacePipeline>,
    day_light: Option<DayLightHook>,
}

static DRAWING: OnceLock<Drawing> = OnceLock::new();

/// Keep the callbacks for [`specialized`] and [`lit`]; the first call wins.
pub(crate) fn install(
    surface_pipeline: Option<SurfacePipeline>,
    surface_prepass: Option<SurfacePipeline>,
    day_light: Option<DayLightHook>,
) {
    let _ = DRAWING.set(Drawing {
        surface_pipeline,
        surface_prepass,
        day_light,
    });
}

/// A surface's pipeline after the game has set it up: the project's word,
/// for the pipelines that draw with the surface's own shader `main` (a
/// prepass's or the shadow map's has another).
pub(crate) fn specialized(
    surface: Surface,
    main: &Handle<Shader>,
    descriptor: &mut RenderPipelineDescriptor,
) {
    let drawing = DRAWING.get();
    let drawn = drawing.and_then(|d| d.surface_pipeline.as_ref());
    let prepass = drawing.and_then(|d| d.surface_prepass.as_ref());
    specialized_by((drawn, prepass), surface, main, descriptor);
}

/// The drawn passes' pipelines are those whose fragment shader is the
/// surface's own `main`; every other one is a prepass's or the shadow
/// map's.
fn specialized_by(
    (drawn, prepass): (Option<&SurfacePipeline>, Option<&SurfacePipeline>),
    surface: Surface,
    main: &Handle<Shader>,
    descriptor: &mut RenderPipelineDescriptor,
) {
    let is_drawn = descriptor
        .fragment
        .as_ref()
        .is_some_and(|f| f.shader == *main);
    if let Some(hook) = if is_drawn { drawn } else { prepass } {
        hook(surface, descriptor);
    }
}

/// The light drawn at the environment clock `clock`: the project's word on
/// the table's, else the table's.
pub(crate) fn lit(clock: f32, table: DayLight) -> DayLight {
    let hook = DRAWING.get().and_then(|d| d.day_light.as_ref());
    lit_by(hook, clock, table)
}

fn lit_by(hook: Option<&DayLightHook>, clock: f32, table: DayLight) -> DayLight {
    match hook {
        Some(hook) => hook(clock.rem_euclid(24.0), table),
        None => table,
    }
}

/// Order [`MapFrameSet`] and the [`SceneValues`]' system, which runs only
/// while a project has the resource.
pub(crate) fn add(app: &mut App) {
    app.configure_sets(
        Update,
        MapFrameSet
            .after(crate::render::view3d::advance_day)
            .after(crate::render::view3d::place_mirror),
    )
    .add_systems(
        Update,
        write_scene_values
            .after(MapFrameSet)
            .after(crate::render::view3d::place_mirror)
            .run_if(resource_exists::<SceneValues>),
    );
}

/// The values after the light in the scene's buffer, when they, the light
/// or the buffer are others than those last written.
fn write_scene_values(
    values: Res<SceneValues>,
    view: Res<View3d>,
    daylight: Res<Daylight>,
    menu: Res<crate::menus::menu::MenuState>,
    library: Res<crate::render::models3d::ModelLibrary>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut last: Local<Option<(Handle<ShaderBuffer>, usize)>>,
) {
    let Some(light) = &library.light else { return };
    let written = last.as_ref().is_some_and(|(h, _)| h == light);
    let held = last.as_ref().map_or(0, |(_, n)| *n);
    if values.0.is_empty() && !(written && held > 0) {
        return;
    }
    if written && !values.is_changed() && !daylight.is_changed() && !menu.is_changed() {
        return;
    }
    let shader = view.receivers_light(&daylight.0, &menu.settings);
    if let Some(mut buffer) = buffers.get_mut(light) {
        *buffer = ShaderBuffer::new(
            scene_values([shader.direction, shader.color, shader.ambient], &values.0),
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        );
        *last = Some((light.clone(), values.0.len()));
    }
}

/// The scene buffer's content: the light's three values, then `values`.
fn scene_values(light: [[f32; 4]; 3], values: &[[f32; 4]]) -> Vec<[f32; 4]> {
    light.iter().chain(values).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::FragmentState;

    fn pipeline(shader: &Handle<Shader>) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            fragment: Some(FragmentState {
                shader: shader.clone(),
                ..default()
            }),
            ..default()
        }
    }

    // spec: none (the surface pipelines' extension point: unused, a pipeline is the game's; used, the surfaces' own pipelines only)
    #[test]
    fn a_pipeline_is_the_games_without_a_project() {
        let main = crate::render::models3d::OBJECT_SHADER;
        let shadow = crate::render::models3d::OBJECT_SHADOW_SHADER;
        let before = pipeline(&main);
        let mut d = before.clone();
        specialized(Surface::Object, &main, &mut d);
        assert_eq!(d, before);
        let hook: SurfacePipeline = Box::new(|surface, d| {
            assert_eq!(surface, Surface::Water);
            d.label = Some("a project's".into());
        });
        specialized_by((Some(&hook), None), Surface::Water, &main, &mut d);
        assert_eq!(d.label.as_deref(), Some("a project's"));
        // A prepass's or the shadow map's pipeline: never called.
        let mut d = pipeline(&shadow);
        specialized_by((Some(&hook), None), Surface::Object, &main, &mut d);
        assert_eq!(d, pipeline(&shadow));
        let mut d = RenderPipelineDescriptor::default();
        specialized_by((Some(&hook), None), Surface::Object, &main, &mut d);
        assert_eq!(d, RenderPipelineDescriptor::default());
    }

    // spec: none (the shadow map's and the prepasses' extension point: unused, their pipelines are the game's; used, those pipelines only)
    #[test]
    fn a_prepass_pipeline_is_the_games_without_a_project() {
        let main = crate::render::models3d::OBJECT_SHADER;
        let shadow = crate::render::models3d::OBJECT_SHADOW_SHADER;
        let prepass: SurfacePipeline = Box::new(|surface, d| {
            assert_eq!(surface, Surface::Object);
            d.label = Some("a project's shadow".into());
        });
        let drawn = pipeline(&main);
        let mut d = drawn.clone();
        specialized_by((None, Some(&prepass)), Surface::Object, &main, &mut d);
        assert_eq!(d, drawn, "the drawn pass is not the prepass hook's");
        for before in [pipeline(&shadow), RenderPipelineDescriptor::default()] {
            let mut d = before.clone();
            specialized_by((None, None), Surface::Object, &main, &mut d);
            assert_eq!(d, before);
            specialized_by((None, Some(&prepass)), Surface::Object, &main, &mut d);
            assert_eq!(d.label.as_deref(), Some("a project's shadow"));
        }
    }

    // spec: none (the day light's extension point: unused or the identity, the table's light at every hour)
    #[test]
    fn the_light_is_the_tables_without_a_project() {
        let identity: DayLightHook = Box::new(|_, light| light);
        for hour in 0..48 {
            let table = DayLight {
                elevation: hour as f32,
                ..DayLight::XML
            };
            assert_eq!(lit(hour as f32, table), table);
            assert_eq!(lit_by(Some(&identity), hour as f32, table), table);
        }
        let noon: DayLightHook = Box::new(|hour, light| {
            assert_eq!(hour, 1.5);
            DayLight {
                elevation: 90.0,
                ..light
            }
        });
        assert_eq!(
            lit_by(Some(&noon), 25.5, DayLight::XML).elevation,
            90.0,
            "the clock's hour wrapped"
        );
    }

    // spec: none (the shaders' values: without them the scene's buffer is the light's three values and no system runs)
    #[test]
    fn the_scene_buffer_is_the_light_alone_without_a_project() {
        use bevy::prelude::{App, Assets};
        let game = || crate::render::models3d::scene_light(Vec4::X, Vec4::Y, Vec4::Z);
        assert_eq!(game().buffer_size(), 3 * 16);
        let mut app = App::new();
        add(&mut app);
        let mut buffers = Assets::<ShaderBuffer>::default();
        let handle = buffers.add(game());
        let mut library = crate::render::models3d::ModelLibrary::new(None, Default::default());
        library.light = Some(handle.clone());
        app.insert_resource(buffers)
            .insert_resource(library)
            .insert_resource(View3d::new(true, None))
            .insert_resource(crate::menus::menu::MenuState::default())
            .init_resource::<Daylight>();
        let held = |app: &App| {
            app.world()
                .resource::<Assets<ShaderBuffer>>()
                .get(&handle)
                .and_then(|b| b.cast_slice::<[f32; 4]>().map(<[_]>::to_vec))
                .expect("the buffer holds values")
        };
        let light = held(&app);
        app.update();
        assert_eq!(held(&app), light, "no resource: the game's own write stays");
        app.insert_resource(SceneValues::default());
        app.update();
        assert_eq!(held(&app), light, "no values: the same");
        // A project's values follow the light; gone again, the light alone.
        app.insert_resource(SceneValues(vec![[1.0, 2.0, 3.0, 4.0], [5.0; 4]]));
        app.update();
        let with = held(&app);
        assert_eq!(with.len(), 5);
        assert_eq!(&with[3..], &[[1.0, 2.0, 3.0, 4.0], [5.0; 4]]);
        app.insert_resource(SceneValues::default());
        app.update();
        assert_eq!(held(&app).len(), 3);
        assert_eq!(held(&app)[..], with[..3]);
    }

    // spec: none (a project's read of the buildings on the map)
    #[test]
    fn the_buildings_of_a_world() {
        let world = s2_ai::fixture::world(&[0, 1]);
        let names = world
            .buildings()
            .map(|b| (b.building_type, format!("type {}", b.building_type)))
            .collect();
        let all = buildings_of(&world, &names, false);
        assert_eq!(all.len(), world.buildings().count());
        assert!(!all.is_empty());
        for (b, m) in world.buildings().zip(&all) {
            assert_eq!(m.field, (b.at.0, b.at.1));
            assert_eq!(m.building, format!("type {}", b.building_type));
            assert!(m.explored, "without fog every building is explored");
            assert!(m.flag.is_none_or(|f| f.distance(m.place) < 10.0));
        }
        assert!(all.iter().any(|b| b.occupied), "a headquarters");
    }

    /// A project's build places are the fields and points of the engine's
    /// own build-help icons, the pointer's field included.
    // spec: GFX-VIEW-6.1, ECO-PLACE-4.1 (a project's read of the build classes)
    #[test]
    fn the_build_places_are_the_build_helps_fields() {
        let world = s2_ai::fixture::world(&[0, 1]);
        let t = world.terrain();
        let frame = world3d::Frame::new(t.width, t.height);
        let places = build_places_of(&world, &frame);
        let icons = crate::world::scene3d::build_icons(&world, &frame, None);
        assert!(!places.is_empty());
        assert_eq!(places.len(), icons.len());
        for (place, (anchor, u)) in places.iter().zip(&icons) {
            assert_eq!(place.place, Vec3::from(world3d::to_bevy(*anchor)));
            let placement = world.placement_at(place.field);
            assert_eq!(BuildClass::of(placement), Some(place.class));
            assert_eq!(crate::world::scene3d::icon_column(placement), Some(*u));
        }
        assert!(places.iter().any(|p| p.class == BuildClass::Flag));
        assert!(places.iter().any(|p| p.class == BuildClass::Large));
        assert_eq!(BuildClass::of(s2_sim::Placement::Nothing), None);
    }
}
