//! Hook W35: drawing a project's air (`extend::air`). Off by default: with
//! `RenderOptions::air` `None` the plugin adds nothing, the map camera keeps
//! its parts and no pass runs.
//!
//! What draws what:
//! - one pass of ours after the 3D passes and Bevy's volumetric fog, before
//!   the bloom (`shaders/air.wesl`): from the main depth it finds each
//!   pixel's world point and adds the cloud shadows (W35e), the lights at
//!   night (W35f: their light on the ground and houses and their halo), the
//!   mist (W35b: a short ray march below the mist's top) and the fog (W35a:
//!   by distance and height, in closed form);
//! - Bevy's volumetric fog for the sun's shafts (W35c): a ray march through
//!   the sun's shadow map in a box over the map, so shafts are cut by what
//!   casts shadows;
//! - Bevy's bloom for the lights' glow (W35f);
//! - the materials' light from the project's hours under the weather
//!   (W35d) in place of the day table's (`view3d::advance_day`).

use bevy::camera::{CameraMainTextureUsages, Exposure};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::core_pipeline::FullscreenShader;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId,
    ColorTargetState, ColorWrites, Extent3d, FragmentState, LoadOp, Operations, PipelineCache,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages,
    ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, TextureDimension,
    TextureFormat, TextureSampleType, TextureUsages, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::GpuImage;
use bevy::render::view::{ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;

use crate::extend::air::{self as hook, Air, AirWeather};
use crate::render::view3d::{DayClock, MapCamera3d, View3d};
use crate::render::world3d::{self, DayLight, Heights};

/// The most lights the pass takes (the quality's `max_lights` at most).
pub const MAX_LIGHTS: usize = 64;

/// The air in use: the project's, else none.
pub fn air() -> Option<&'static Air> {
    static AIR: std::sync::OnceLock<Option<Air>> = std::sync::OnceLock::new();
    AIR.get_or_init(|| crate::extend::render().air).as_ref()
}

/// Hook W35d: the light the materials take this frame: the project's hour
/// (or the game's table's light as an hour) under the weather. None without
/// a project's air, or with an air of neither hours nor a weather other
/// than clear: the game's light stays.
pub fn light_now(
    air: &Air,
    table_light: &DayLight,
    hour: f32,
    weather: &hook::Weather,
) -> hook::AirNow {
    let fog_colour = air.fog.map_or(table_light.background, |f| f.colour);
    let h =
        hook::hour_at(&air.hours, hour).unwrap_or_else(|| hook::hour_of(table_light, fog_colour));
    hook::under_weather(&h, weather, table_light)
}

/// Hook W35d: the clock hour the air holds, if any.
pub fn fixed_hour() -> Option<f32> {
    air().and_then(|a| a.fixed_hour)
}

/// The weather drawn now (the resource exists while the air is on).
pub fn weather_now(weather: Option<&AirWeather>) -> hook::Weather {
    weather.map_or(hook::Weather::CLEAR, |w| w.now)
}

/// Hook W35b: the mist's top over a regular grid of the map (world units,
/// Bevy's frame): per texel the floor of the land around it (the lowest
/// ground, water counted at its surface) plus the mist's depth, but never
/// over the mean ground height around; over water at least the water plus
/// `over_water`. `heights` holds the grid's ground heights row by row,
/// `water` whether a texel lies under the water's surface, `reach` the
/// texels around that count; the result softened over two texels.
pub fn mist_top(
    heights: &[f32],
    water: &[bool],
    width: usize,
    height: usize,
    reach: usize,
    mist: &hook::Mist,
) -> Vec<f32> {
    let floor: Vec<f32> = heights
        .iter()
        .zip(water)
        .map(|(&h, &w)| if w { world3d::WATER_SURFACE } else { h })
        .collect();
    let low = box_filter(&floor, width, height, reach, f32::min);
    let mean = box_mean(&floor, width, height, reach * 2);
    let top: Vec<f32> = (0..width * height)
        .map(|i| {
            let mut top = (low[i] + mist.depth).min(mean[i]);
            if water[i] && mist.over_water > 0.0 {
                top = top.max(world3d::WATER_SURFACE + mist.over_water);
            }
            top
        })
        .collect();
    // Softened over two texels, so its edges do not show the grid.
    box_mean(&top, width, height, 2.min(reach))
}

fn box_filter(
    v: &[f32],
    w: usize,
    h: usize,
    r: usize,
    f: impl Fn(f32, f32) -> f32 + Copy,
) -> Vec<f32> {
    let mut rows = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
            rows[y * w + x] = (a..=b).map(|i| v[y * w + i]).reduce(f).unwrap_or(0.0);
        }
    }
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
            out[y * w + x] = (a..=b).map(|j| rows[j * w + x]).reduce(f).unwrap_or(0.0);
        }
    }
    out
}

fn box_mean(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let sum = box_filter(v, w, h, r, |a, b| a + b);
    let count = box_filter(&vec![1.0; w * h], w, h, r, |a, b| a + b);
    sum.iter().zip(&count).map(|(s, n)| s / n).collect()
}

/// Hook W35b: world units per texel of the mist's grid (one per field).
pub const MIST_TEXEL: f32 = 1.5;

/// Hook W35f: where a building's door light shines: from the building's
/// field towards its flag (direction 1, GFX-VIEW-4.3a), 0.45 of the way,
/// 0.7 over the ground (game frame).
pub fn door_light(building: [f32; 3], flag: [f32; 3]) -> [f32; 3] {
    [
        building[0] + (flag[0] - building[0]) * 0.45,
        building[1] + (flag[1] - building[1]) * 0.45 + 0.7,
        building[2] + (flag[2] - building[2]) * 0.45,
    ]
}

/// Hook W35f: a mark's place on a building at `at` (game frame): turned by
/// the buildings' heading (GFX-VIEW-4.3a, 4.3b) and moved there.
pub fn mark_light(at: [f32; 3], mark: [f32; 3]) -> [f32; 3] {
    let heading = s2_assets::model_tables::DEFAULT_BUILDING_HEADING as f32;
    let (s, c) = heading.to_radians().sin_cos();
    [
        at[0] + mark[0] * c + mark[2] * s,
        at[1] + mark[1],
        at[2] - mark[0] * s + mark[2] * c,
    ]
}

/// Hook W35f: a fire's flicker at `t` seconds, about 1 (0.7 .. 1.15 at
/// flicker 1), a light's own by its index.
pub fn flicker(t: f32, index: usize, amount: f32) -> f32 {
    let k = index as f32 * 1.618;
    let wave =
        (t * 7.3 + k).sin() * 0.5 + (t * 13.1 + k * 2.3).sin() * 0.3 + (t * 23.7).sin() * 0.2;
    1.0 + amount * (wave * 0.2 - 0.05)
}

/// Hook W35a .. W35f: the pass's numbers (std140; `shaders/air.wesl`'s
/// `AirParams`, field for field).
#[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
pub struct AirParams {
    pub view_from_clip: Mat4,
    pub world_from_view: Mat4,
    /// x, y, z: fog, mist, clouds on (1) or off (0); w: the lights' count.
    pub flags: Vec4,
    /// rgb the fog's colour, a its density per unit.
    pub fog_colour: Vec4,
    /// start, height, falloff, sun glow.
    pub fog_shape: Vec4,
    /// Toward the sun (Bevy's frame), w its share of the light.
    pub sun: Vec4,
    /// rgb the sun's colour, a the sky's luminance.
    pub sun_colour: Vec4,
    /// rgb the mist's lit colour, a its density.
    pub mist_colour: Vec4,
    /// depth, wisps, steps, the highest top.
    pub mist_shape: Vec4,
    /// The drift's offset (x, z), the grid's texel size, the time.
    pub mist_drift: Vec4,
    /// The grid's first texel's x and z, its width and height in texels.
    pub mist_grid: Vec4,
    /// cover, strength, 1 / size, height.
    pub clouds: Vec4,
    /// The wind's offset (x, z), the lights' strength, the scene light's
    /// luminance.
    pub clouds_wind: Vec4,
    /// Per light: its place (Bevy's frame) and radius, then its colour times
    /// its strength.
    pub lights: [Vec4; 2 * MAX_LIGHTS],
}

impl Default for AirParams {
    fn default() -> Self {
        Self {
            view_from_clip: Mat4::IDENTITY,
            world_from_view: Mat4::IDENTITY,
            flags: Vec4::ZERO,
            fog_colour: Vec4::ZERO,
            fog_shape: Vec4::ZERO,
            sun: Vec4::Y,
            sun_colour: Vec4::ONE,
            mist_colour: Vec4::ZERO,
            mist_shape: Vec4::ZERO,
            mist_drift: Vec4::ZERO,
            mist_grid: Vec4::ZERO,
            clouds: Vec4::ZERO,
            clouds_wind: Vec4::ZERO,
            lights: [Vec4::ZERO; 2 * MAX_LIGHTS],
        }
    }
}

/// A light the pass draws (Bevy's frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnLight {
    pub at: [f32; 3],
    pub look: hook::LightLook,
}

/// Hook W35a .. W35f: the pass's numbers from the air, the light now, the
/// weather's state, the time (game seconds) and the lights.
pub fn params(
    air: &Air,
    now: &hook::AirNow,
    time: f32,
    grid: Option<&MistGrid>,
    lights: &[DrawnLight],
) -> AirParams {
    let mut p = AirParams::default();
    let light = &now.light;
    let toward = world3d::to_bevy(light.direction()).map(|v| -v);
    let sun_lum = world3d::luminance(light.color) * light.elevation.max(0.0).to_radians().sin();
    let sky_lum = world3d::luminance(light.ambient);
    p.sun = Vec4::new(
        toward[0],
        toward[1],
        toward[2],
        sun_lum / (sun_lum + sky_lum).max(1e-3),
    );
    p.sun_colour = Vec3::from(light.color).extend(sky_lum);
    if let Some(fog) = air.fog {
        p.flags.x = 1.0;
        p.fog_colour = Vec3::from(now.fog_colour).extend(fog.density * now.fog_density);
        p.fog_shape = Vec4::new(fog.start, fog.height, fog.falloff, fog.sun_glow);
    }
    if let (Some(mist), Some(grid)) = (air.mist, grid) {
        p.flags.y = 1.0;
        // Lit by the hour as the game's noon lights its colour.
        let noon = DayLight::XML;
        let lit = |l: &DayLight, i: usize| {
            l.ambient[i] + l.color[i] * l.elevation.max(0.0).to_radians().sin()
        };
        let colour = [0, 1, 2].map(|i| mist.colour[i] * lit(light, i) / lit(&noon, i));
        p.mist_colour = Vec3::from(colour).extend(mist.density * now.mist);
        p.mist_shape = Vec4::new(
            mist.depth,
            mist.wisps,
            air.quality.mist_steps() as f32,
            grid.highest,
        );
        p.mist_drift = Vec4::new(mist.drift[0] * time, mist.drift[1] * time, MIST_TEXEL, time);
        p.mist_grid = Vec4::new(
            grid.origin[0],
            grid.origin[1],
            grid.size[0] as f32,
            grid.size[1] as f32,
        );
    }
    let clouds = air.clouds.map(|c| (c, c.cover.max(now.clouds)));
    if let Some((c, cover)) = clouds.filter(|(_, cover)| *cover > 0.0) {
        p.flags.z = 1.0;
        p.clouds = Vec4::new(cover, c.strength, 1.0 / c.size.max(0.1), c.height);
        p.clouds_wind.x = c.wind[0] * now.wind * time;
        p.clouds_wind.y = -c.wind[1] * now.wind * time;
    }
    if let Some(night) = &air.lights {
        let on = hook::lights_on(hook::night_amount(light), night.from_dark);
        if on > 0.0 {
            let n = lights.len().min(air.quality.max_lights()).min(MAX_LIGHTS);
            p.flags.w = n as f32;
            p.clouds_wind.z = on;
            for (i, l) in lights.iter().take(n).enumerate() {
                let k = l.look.strength * flicker(time, i, l.look.flicker);
                p.lights[2 * i] = Vec3::from(l.at).extend(l.look.radius);
                p.lights[2 * i + 1] = (Vec3::from(l.look.colour) * k).extend(l.look.flicker);
            }
        }
    }
    p.clouds_wind.w = world3d::luminance(light.ambient) + world3d::luminance(light.color) * 0.5;
    p
}

/// Hook W35b: the mist's grid over the map.
#[derive(Debug, Clone, PartialEq)]
pub struct MistGrid {
    /// Bevy's x and z of the first texel's middle.
    pub origin: [f32; 2],
    pub size: [usize; 2],
    pub top: Vec<f32>,
    pub highest: f32,
}

/// Hook W35b: the mist's grid of a map's heights (one texel per field).
pub fn mist_grid(heights: &impl Heights, mist: &hook::Mist) -> MistGrid {
    let frame = heights.frame();
    let [x0, z0] = frame.sample_xz(0, 0);
    let [x1, z1] = frame.sample_xz(i64::from(frame.columns) - 1, i64::from(frame.rows) - 1);
    let w = (((x1 - x0) / MIST_TEXEL).ceil() as usize + 1).max(1);
    let h = (((z1 - z0) / MIST_TEXEL).ceil() as usize + 1).max(1);
    let mut ground = Vec::with_capacity(w * h);
    for j in 0..h {
        for i in 0..w {
            let (x, z) = (x0 + i as f32 * MIST_TEXEL, z0 + j as f32 * MIST_TEXEL);
            ground.push(world3d::ground_height(heights, x, z));
        }
    }
    let water: Vec<bool> = ground.iter().map(|&g| g < world3d::WATER_LEVEL).collect();
    let reach = ((mist.reach / MIST_TEXEL).round() as usize).max(1);
    let top = mist_top(&ground, &water, w, h, reach, mist);
    // Bevy's frame: z negated, so the grid's rows run towards -z.
    let highest = top.iter().copied().fold(f32::MIN, f32::max);
    MistGrid {
        origin: [x0, -z0],
        size: [w, h],
        top,
        highest,
    }
}

pub const AIR_SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("8d3f1c52-6a7e-4b19-9e0d-3b5a7f2c1e64");

/// Hook W35: the plugin (adds nothing without a project's air).
pub struct AirPlugin;

impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        let Some(air) = air() else {
            return;
        };
        app.insert_resource(AirWeather {
            now: air.weather.start,
            target: None,
        })
        .init_resource::<AirState>()
        .add_plugins(ExtractComponentPlugin::<AirCamera>::default())
        .add_systems(
            Update,
            (setup_camera, update_weather, build_mist, update_air).chain(),
        );
        if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
            let _ = shaders.insert(
                &AIR_SHADER,
                Shader::from_wesl(include_str!("shaders/air.wesl"), "s2_viewer/air.wesl"),
            );
        }
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<SpecializedRenderPipelines<AirPipeline>>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(
                Render,
                prepare.in_set(RenderSystems::Prepare).ambiguous_with_all(),
            )
            .add_systems(
                Core3d,
                air_pass
                    .in_set(Core3dSystems::EarlyPostProcess)
                    .before(bevy::ui_render::ui_pass),
            );
    }
}

/// The air's state between frames.
#[derive(Resource, Default)]
pub struct AirState {
    /// `Viewer::loads` of the map the mist's grid is for.
    mist_for: Option<u64>,
    grid: Option<MistGrid>,
    image: Option<Handle<Image>>,
    camera_set: bool,
    fog_volume: Option<Entity>,
    /// The environment clock last frame (for the weather's change).
    last_clock: Option<f32>,
    pub(crate) now: Option<hook::AirNow>,
    /// The lights and the map and tick they were gathered for.
    lights: Vec<DrawnLight>,
    lights_for: Option<(u64, u64)>,
}

/// On the map camera while the air is on: the pass's numbers and the
/// mist's grid image.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct AirCamera {
    params: AirParams,
    mist: Handle<Image>,
}

/// Hook W35c: the lit air's scattering (Bevy's, of 1) and the factor on
/// the sun's light in it per unit of `Shafts::strength`: with a density of
/// 0.03 the air over the ground (20 units of view ray) dims the land by
/// about a sixth and adds about a third of the sun's light at strength 1
/// (Bevy's phase function spreads the light over the whole sphere).
pub const SHAFT_SCATTERING: f32 = 0.3;
pub const SHAFT_LIGHT: f32 = 50.0;

/// Bevy's exposure factor at its default EV100 (9.7): a directional light
/// of this illuminance gives the volumetric fog a light of 1.
fn unit_illuminance() -> f32 {
    1.2 * 2f32.powf(Exposure::default().ev100)
}

#[allow(clippy::type_complexity)]
fn setup_camera(
    mut commands: Commands,
    mut state: ResMut<AirState>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(Entity, &mut Camera3d), (With<MapCamera3d>, Without<AirCamera>)>,
    lights: Query<Entity, With<DirectionalLight>>,
) {
    let Some(air) = air() else { return };
    if state.camera_set {
        return;
    }
    let Some((camera, mut camera3d)) = cameras.iter_mut().next() else {
        return;
    };
    state.camera_set = true;
    // The pass reads the main depth.
    camera3d.depth_texture_usages =
        (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into();
    let image = images.add(mist_image(1, 1, &[0.0]));
    state.image = Some(image.clone());
    let mut entity = commands.entity(camera);
    entity.insert((
        AirCamera {
            params: AirParams::default(),
            mist: image,
        },
        CameraMainTextureUsages::default(),
    ));
    if let Some(night) = air.lights.as_ref().filter(|l| l.bloom > 0.0) {
        entity.insert(bevy::post_process::bloom::Bloom {
            intensity: night.bloom,
            prefilter: bevy::post_process::bloom::BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.4,
            },
            composite_mode: bevy::post_process::bloom::BloomCompositeMode::Additive,
            ..bevy::post_process::bloom::Bloom::NATURAL
        });
    }
    if air.shafts.is_some() {
        entity.insert(bevy::light::VolumetricFog {
            ambient_intensity: 0.0,
            step_count: air.quality.shaft_steps(),
            jitter: 0.0,
            ..default()
        });
        for light in &lights {
            commands.entity(light).insert(bevy::light::VolumetricLight);
        }
    }
}

fn mist_image(w: usize, h: usize, top: &[f32]) -> Image {
    let data: Vec<u8> = top.iter().flat_map(|v| v.to_le_bytes()).collect();
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R32Float,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

/// Hook W35d: the weather goes to the project's target, else the plan's
/// schedule on the environment clock.
fn update_weather(
    day: Res<DayClock>,
    mut weather: ResMut<AirWeather>,
    mut state: ResMut<AirState>,
) {
    let Some(air) = air() else { return };
    let clock = day.hour - day.start;
    let step = state.last_clock.map_or(0.0, |last| (clock - last).max(0.0));
    state.last_clock = Some(clock);
    let next = match weather.target {
        Some(target) if air.weather.change_hours > 0.0 => weather
            .now
            .mix(&target, (step / air.weather.change_hours).min(1.0)),
        Some(target) => target,
        None => air.weather.at(clock),
    };
    if next != weather.now {
        weather.now = next;
    }
}

/// Hook W35b: the mist's grid, built once per map from its heights.
fn build_mist(
    viewer: Res<crate::game::Viewer>,
    view: Res<View3d>,
    mut state: ResMut<AirState>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<&mut AirCamera>,
) {
    let Some(mist) = air().and_then(|a| a.mist) else {
        return;
    };
    let Some(world) = &viewer.world else { return };
    if view.built_for() != Some(viewer.loads) || state.mist_for == Some(viewer.loads) {
        return;
    }
    state.mist_for = Some(viewer.loads);
    let grid = mist_grid(world.terrain(), &mist);
    let image = images.add(mist_image(grid.size[0], grid.size[1], &grid.top));
    state.image = Some(image.clone());
    state.grid = Some(grid);
    for mut camera in &mut cameras {
        camera.mist = image.clone();
    }
}

/// Hook W35: each frame the pass's numbers, the shafts' light and box, and
/// the shadows' filter of the hour.
#[allow(clippy::too_many_arguments)]
fn update_air(
    mut commands: Commands,
    clock: Res<crate::game::GameClock>,
    viewer: Res<crate::game::Viewer>,
    view: Res<View3d>,
    day: Res<DayClock>,
    weather: Res<AirWeather>,
    mut state: ResMut<AirState>,
    mut cameras: Query<(&mut AirCamera, &mut bevy::light::ShadowFilteringMethod)>,
    mut suns: Query<&mut DirectionalLight>,
    mut volumes: Query<(&mut bevy::light::FogVolume, &mut Transform)>,
) {
    let Some(air) = air() else { return };
    if !view.active {
        return;
    }
    let hour = fixed_hour().unwrap_or(day.hour);
    let table = DayLight::at_clock(&day.table, hour).unwrap_or_default();
    let now = light_now(air, &table, hour.rem_euclid(24.0), &weather.now);
    state.now = Some(now);
    // The lights are gathered once per game tick, and only while they
    // shine; each frame they are ordered by the view's middle.
    let shining = air
        .lights
        .as_ref()
        .is_some_and(|n| hook::lights_on(hook::night_amount(&now.light), n.from_dark) > 0.0);
    match (&air.lights, &viewer.world) {
        (Some(night), Some(world)) if shining => {
            let key = (viewer.loads, world.tick());
            if state.lights_for != Some(key) {
                state.lights_for = Some(key);
                state.lights = gather_lights(night, world, &viewer.building_names);
            }
        }
        _ => {
            state.lights_for = None;
            state.lights.clear();
        }
    }
    let [tx, _, tz] = view.rig.target;
    let middle = world3d::to_bevy([tx, 0.0, tz]);
    let far = |l: &DrawnLight| (l.at[0] - middle[0]).powi(2) + (l.at[2] - middle[2]).powi(2);
    let mut lights = std::mem::take(&mut state.lights);
    lights.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let params = params(air, &now, clock.seconds, state.grid.as_ref(), &lights);
    state.lights = lights;
    for (mut camera, mut filter) in &mut cameras {
        camera.params = params;
        let wanted = if now.soft_shadows {
            bevy::light::ShadowFilteringMethod::Gaussian
        } else {
            crate::extend::render().shadow_filter.method()
        };
        if *filter != wanted {
            *filter = wanted;
        }
    }
    let Some(shafts) = air.shafts else { return };
    for mut sun in &mut suns {
        sun.color = Color::linear_rgb(now.light.color[0], now.light.color[1], now.light.color[2]);
        sun.illuminance = unit_illuminance();
    }
    let frame = view.frame;
    let [x0, z0] = frame.sample_xz(0, 0);
    let [x1, z1] = frame.sample_xz(i64::from(frame.columns) - 1, i64::from(frame.rows) - 1);
    // The lit air's in-scatter goes with density x scattering x light,
    // its dimming with density x scattering only: a thin air under a
    // strong light shows shafts without darkening the land much.
    let fog = bevy::light::FogVolume {
        fog_color: Color::WHITE,
        density_factor: shafts.density * now.fog_density.max(0.25),
        absorption: 0.0,
        scattering: SHAFT_SCATTERING,
        scattering_asymmetry: shafts.towards_sun,
        light_intensity: shafts.strength * SHAFT_LIGHT,
        ..default()
    };
    let transform =
        Transform::from_xyz((x0 + x1) / 2.0, shafts.height / 2.0 - 2.0, -(z0 + z1) / 2.0)
            .with_scale(Vec3::new(x1 - x0, shafts.height + 4.0, z1 - z0));
    match state.fog_volume.and_then(|e| volumes.get_mut(e).ok()) {
        Some((mut volume, mut t)) => {
            *volume = fog;
            *t = transform;
        }
        None => {
            state.fog_volume = Some(
                commands
                    .spawn((
                        fog,
                        transform,
                        bevy::camera::visibility::RenderLayers::layer(
                            crate::render::view3d::MAP_LAYER,
                        ),
                    ))
                    .id(),
            );
        }
    }
}

/// Hook W35f: the lights to draw: a project's marks on finished buildings of their types that are manned,
/// and a door light at each working building of a type with no mark.
fn gather_lights(
    night: &hook::NightLights,
    world: &s2_sim::World,
    names: &std::collections::HashMap<u32, String>,
) -> Vec<DrawnLight> {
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
    let mut out = Vec::new();
    for b in world.buildings().filter(|b| !b.under_construction) {
        let name = names
            .get(&b.building_type)
            .map(String::as_str)
            .unwrap_or("");
        let at = world3d::building_position(terrain, b.at.0, b.at.1);
        let mut marked = false;
        for mark in night
            .marks
            .iter()
            .filter(|m| m.building.eq_ignore_ascii_case(name))
        {
            marked = true;
            if b.workers > 0 || world.warehouse(b.at).is_some() || world.military_at(b.at).is_some()
            {
                out.push(DrawnLight {
                    at: world3d::to_bevy(mark_light(at, mark.at)),
                    look: mark.look,
                });
            }
        }
        if marked || !working.contains(&b.at) {
            continue;
        }
        let (Some(look), Some(flag)) = (night.doors, terrain.neighbour(b.at, 1)) else {
            continue;
        };
        let flag = world3d::building_position(terrain, flag.0, flag.1);
        out.push(DrawnLight {
            at: world3d::to_bevy(door_light(at, flag)),
            look,
        });
    }
    out
}

#[derive(Resource)]
struct AirPipeline {
    layout: BindGroupLayoutDescriptor,
    layout_ms: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
}

fn init_pipeline(mut commands: Commands, fullscreen: Res<FullscreenShader>) {
    let layout = |depth| {
        BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                depth,
                texture_2d(TextureSampleType::Float { filterable: false }),
                uniform_buffer::<AirParams>(false),
            ),
        )
    };
    commands.insert_resource(AirPipeline {
        layout: BindGroupLayoutDescriptor::new("air_layout", &layout(texture_depth_2d())),
        layout_ms: BindGroupLayoutDescriptor::new(
            "air_layout_ms",
            &layout(texture_depth_2d_multisampled()),
        ),
        fullscreen: fullscreen.clone(),
    });
}

impl SpecializedRenderPipeline for AirPipeline {
    type Key = (TextureFormat, bool);

    fn specialize(&self, (format, multisampled): Self::Key) -> RenderPipelineDescriptor {
        let mut defs = Vec::new();
        if multisampled {
            defs.push("MULTISAMPLED".into());
        }
        RenderPipelineDescriptor {
            label: Some("air".into()),
            layout: vec![if multisampled {
                self.layout_ms.clone()
            } else {
                self.layout.clone()
            }],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: AIR_SHADER,
                shader_defs: defs,
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

#[derive(Component)]
struct AirView {
    pipeline: CachedRenderPipelineId,
    multisampled: bool,
    uniform: UniformBuffer<AirParams>,
    mist: Handle<Image>,
}

#[allow(clippy::too_many_arguments)]
fn prepare(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<AirPipeline>>,
    pipeline: Res<AirPipeline>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<(Entity, &ExtractedView, &ViewTarget, &AirCamera, &Msaa)>,
) {
    for (entity, view, target, air, msaa) in &views {
        let multisampled = !matches!(msaa, Msaa::Off);
        let id = pipelines.specialize(
            &pipeline_cache,
            &pipeline,
            (target.main_texture_format(), multisampled),
        );
        let mut params = air.params;
        params.view_from_clip = view.clip_from_view.inverse();
        params.world_from_view = view.world_from_view.to_matrix();
        let mut uniform = UniformBuffer::from(params);
        uniform.write_buffer(&device, &queue);
        commands.entity(entity).insert(AirView {
            pipeline: id,
            multisampled,
            uniform,
            mist: air.mist.clone(),
        });
    }
}

fn air_pass(
    view: ViewQuery<(&ViewTarget, &AirView, &ViewDepthStencilTexture)>,
    pipeline_cache: Res<PipelineCache>,
    pipeline: Res<AirPipeline>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (target, air, depth) = view.into_inner();
    let Some(render_pipeline) = pipeline_cache.get_render_pipeline(air.pipeline) else {
        return;
    };
    let (Some(depth), Some(uniform), Some(mist)) = (
        depth.attachment.depth_stencil_views().depth_only_view(),
        air.uniform.binding(),
        images.get(&air.mist),
    ) else {
        return;
    };
    let layout = if air.multisampled {
        &pipeline.layout_ms
    } else {
        &pipeline.layout
    };
    let post = target.post_process_write();
    let bind_group = ctx.render_device().create_bind_group(
        Some("air_bind_group"),
        &pipeline_cache.get_bind_group_layout(layout),
        &BindGroupEntries::sequential((post.source, depth, &mist.texture_view, uniform)),
    );
    let pass = RenderPassDescriptor {
        label: Some("air"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Default::default()),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    };
    let mut render_pass = ctx.command_encoder().begin_render_pass(&pass);
    render_pass.set_pipeline(render_pipeline);
    render_pass.set_bind_group(0, &bind_group, &[]);
    render_pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extend::air::*;

    fn mist() -> Mist {
        Mist {
            colour: [0.8, 0.82, 0.85],
            density: 0.2,
            depth: 2.0,
            over_water: 1.0,
            reach: 6.0,
            wisps: 0.5,
            drift: [0.3, 0.1],
        }
    }

    #[test]
    fn mist_lies_in_hollows_and_over_water_not_on_hills() {
        // spec: none (hook W35b: the mist's top from the land's own heights: floor plus depth, never over the mean around; over water the water plus its depth)
        let (w, h) = (9, 1);
        // A hill in the middle, a hollow at the left, water at the right.
        let heights = [0.5, 1.0, 3.0, 6.0, 9.0, 6.0, 3.0, -1.0, -2.0];
        let water: Vec<bool> = heights.iter().map(|&g| g < 0.0).collect();
        let top = mist_top(&heights, &water, w, h, 1, &mist());
        // In the hollow the mist lies over the ground.
        assert!(top[0] > heights[0]);
        // On the hill top it lies under the ground.
        assert!(top[4] < heights[4]);
        // Over the water it lies 1 over the water's surface at least.
        assert!(top[8] >= world3d::WATER_SURFACE + 1.0 - 1e-6);
    }

    #[test]
    fn params_carry_each_hooks_values() {
        // spec: none (hook W35a, W35b, W35e, W35f: each hook's values reach the pass's numbers; parts left off stay 0)
        let fog = Fog {
            colour: [0.7, 0.6, 0.5],
            density: 0.02,
            start: 5.0,
            height: 4.0,
            falloff: 0.3,
            sun_glow: 0.6,
        };
        let air = Air {
            fog: Some(fog),
            mist: Some(mist()),
            clouds: Some(CloudShadows {
                cover: 0.4,
                strength: 0.5,
                size: 20.0,
                height: 30.0,
                wind: [1.0, 2.0],
            }),
            lights: Some(NightLights {
                marks: vec![],
                doors: None,
                bloom: 0.2,
                from_dark: 0.0,
            }),
            ..Air::default()
        };
        let now = light_now(&air, &DayLight::XML, 12.0, &Weather::CLEAR);
        let grid = MistGrid {
            origin: [-10.0, 10.0],
            size: [8, 4],
            top: vec![0.0; 32],
            highest: 2.5,
        };
        let light = DrawnLight {
            at: [1.0, 2.0, 3.0],
            look: LightLook {
                colour: [1.0, 0.5, 0.2],
                strength: 2.0,
                radius: 6.0,
                flicker: 0.0,
            },
        };
        let p = params(&air, &now, 10.0, Some(&grid), &[light]);
        assert_eq!(p.flags, Vec4::new(1.0, 1.0, 1.0, 1.0));
        assert_eq!(p.fog_colour, Vec4::new(0.7, 0.6, 0.5, 0.02));
        assert_eq!(p.fog_shape, Vec4::new(5.0, 4.0, 0.3, 0.6));
        assert_eq!(p.mist_shape, Vec4::new(2.0, 0.5, 12.0, 2.5));
        assert_eq!(p.mist_grid, Vec4::new(-10.0, 10.0, 8.0, 4.0));
        assert_eq!(p.mist_drift.x, 3.0);
        // At noon the mist has its own colour.
        assert!((p.mist_colour.x - 0.8).abs() < 1e-5);
        assert_eq!(p.clouds, Vec4::new(0.4, 0.5, 0.05, 30.0));
        assert_eq!((p.clouds_wind.x, p.clouds_wind.y), (10.0, -20.0));
        assert_eq!(p.lights[0], Vec4::new(1.0, 2.0, 3.0, 6.0));
        assert_eq!(p.lights[1], Vec4::new(2.0, 1.0, 0.4, 0.0));
        // Nothing switched on: every flag 0.
        let off = params(&Air::default(), &now, 10.0, Some(&grid), &[light]);
        assert_eq!(off.flags, Vec4::ZERO);
        // Lights by day stay off when they wait for the dark.
        let dark_only = Air {
            lights: Some(NightLights {
                from_dark: 0.6,
                ..air.lights.clone().unwrap()
            }),
            ..air.clone()
        };
        assert_eq!(params(&dark_only, &now, 10.0, None, &[light]).flags.w, 0.0);
    }

    #[test]
    fn lights_stand_at_doors_and_marks() {
        // spec: none (hook W35f: a door light between the building and its flag; a mark turned with the building)
        let d = door_light([0.0, 1.0, 0.0], [2.0, 1.0, 0.0]);
        assert_eq!(d, [0.9, 1.7, 0.0]);
        let m = mark_light([10.0, 0.0, 0.0], [0.0, 2.0, 0.0]);
        assert_eq!(m, [10.0, 2.0, 0.0]);
        // The mark one unit along the model's x turns with the heading.
        let x = mark_light([0.0; 3], [1.0, 0.0, 0.0]);
        assert!((x[0] * x[0] + x[2] * x[2] - 1.0).abs() < 1e-5);
        assert!((flicker(3.0, 2, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn shader_takes_the_params_field_for_field() {
        // spec: none (hook W35: the pass's uniform in the shader is the Rust struct's, in order)
        let shader = include_str!("shaders/air.wesl");
        let start = shader.find("struct AirParams {").expect("struct");
        let body = &shader[start..start + shader[start..].find('}').unwrap()];
        let fields: Vec<&str> = body
            .lines()
            .skip(1)
            .filter_map(|l| l.trim().split(':').next())
            .filter(|f| !f.is_empty() && !f.starts_with("//"))
            .collect();
        assert_eq!(
            fields,
            [
                "view_from_clip",
                "world_from_view",
                "flags",
                "fog_colour",
                "fog_shape",
                "sun",
                "sun_colour",
                "mist_colour",
                "mist_shape",
                "mist_drift",
                "mist_grid",
                "clouds",
                "clouds_wind",
                "lights"
            ]
        );
        assert!(shader.contains(&format!("array<vec4<f32>, {}>", 2 * MAX_LIGHTS)));
    }

    #[test]
    fn hours_and_weather_reach_the_light() {
        // spec: none (hook W35d: without hours the game's table's light, under clear weather unchanged; with hours the project's)
        let air = Air::default();
        let now = light_now(&air, &DayLight::XML, 12.0, &Weather::CLEAR);
        assert_eq!(now.light, DayLight::XML);
        let hours = Air {
            hours: vec![AirHour {
                hour: 7.0,
                sun_elevation: 8.0,
                sun_heading: 90.0,
                sun_colour: [1.0, 0.6, 0.3],
                sun_strength: 1.0,
                sky: [0.2, 0.25, 0.35],
                background: [0.4, 0.3, 0.3],
                fog_colour: [0.8, 0.6, 0.4],
                fog_density: 1.5,
                shadow: 0.7,
                shadow_softness: 0.0,
            }],
            ..Air::default()
        };
        let now = light_now(&hours, &DayLight::XML, 12.0, &Weather::CLEAR);
        assert_eq!(now.light.elevation, 8.0);
        assert_eq!(now.light.color, [1.0, 0.6, 0.3]);
        assert_eq!(now.fog_colour, [0.8, 0.6, 0.4]);
    }
}
