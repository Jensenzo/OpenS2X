//! The order of the program's systems. Bevy runs them in the order declared
//! here: what runs once at the start, every frame on the map, in the model
//! view and in both, and the benchmark's marks between them.

use super::setup;
use crate::animation::animate3d;
use crate::audio::{self, SoundStats};
use crate::extend::interface;
use crate::films::video;
use crate::game::save;
use crate::game::{advance_world, cycle_maps, load_map};
use crate::input::{camera_controls, edit_world, hover_2d, quit_on_escape, toggle_3d};
use crate::menus::campaign;
use crate::render::view2d::{draw_deposits, draw_moving, draw_world};
use crate::render::{models3d, portrait, ship_view, view3d};
use crate::tools::bench::Bench;
use crate::tools::bench::{FrameSpans, RenderTimes, RunCheck, StepClock};
use crate::tools::model;
use crate::tools::model::ViewMode;
use crate::tools::shots::{automatic_shot, screenshot_key};
use crate::ui::info::{hover_info, speed_hud};
use crate::ui::{self, render};
use bevy::prelude::*;

/// Once at the start: the cameras, the 3D scene's lights and mirror, the
/// ship's and the building's portraits.
pub(super) fn add_startup(app: &mut App) {
    app.add_systems(
        Startup,
        (
            setup,
            model::setup_model_view,
            view3d::setup_3d,
            view3d::setup_mirror,
            ship_view::setup,
            portrait::setup,
        ),
    );
}

/// Every frame on the map, in one chain: the map's load, the cameras, the
/// pointer, the interface and its actions, the world's tick, the 3D scene,
/// the 2D drawing and the hover text.
pub(super) fn add_map(app: &mut App) {
    app.add_systems(
        Update,
        (
            cycle_maps,
            (
                load_map,
                view3d::build_scene,
                crate::menus::menu::loading_picture,
            )
                .chain(),
            camera_controls,
            view3d::camera_input,
            (
                view3d::advance_day,
                view3d::place_camera,
                view3d::place_mirror,
                ship_view::aim,
                portrait::aim,
            )
                .chain(),
            hover_2d,
            view3d::hover_3d,
            (view3d::pick_map, view3d::pick_ship).chain(),
            (
                ui::load_assets,
                ship_view::make_material,
                video::play_films,
                (ui::update_minimap, interface::sync_minimap).chain(),
                ui::update_preview,
                render::interact,
                (ui::game_keys, interface::take_commands).chain(),
                ui::apply_actions,
                ui::message_sounds,
                ui::menu_hover,
                ui::map_click,
                ui::type_text,
                // UI-GAME-1.10c: a dialog opened in this frame is built, the
                // pointer moved onto its first button and its widgets made
                // in this frame, so it takes clicks from the next one.
                ui::statistics_pages,
                (ui::game_frame, interface::after_frame).chain(),
                ui::smart_cursor,
                render::sync_panels,
                audio::world_events,
                audio::play,
            )
                .chain(),
            edit_world,
            (advance_world, save::autosave).chain(),
            view3d::update_scene,
            view3d::sync_objects,
            (
                // The project trees' near or far versions.
                view3d::tree_versions,
                view3d::sync_movers,
                // GFX-VIEW-5.4: which settlers this frame draws.
                view3d::seen_marks,
                view3d::animate_buildings,
                view3d::sync_wares,
                animate3d::animate,
                // The frame's palette writes in one buffer.
                models3d::flush_palettes,
            )
                .chain(),
            draw_world,
            draw_moving,
            draw_deposits,
            (
                view3d::draw_marks,
                view3d::status_icons,
                view3d::collapse_dust,
                view3d::clip_particles,
                view3d::building_effects,
                view3d::cursor_sprites,
                campaign::pointer_sprite,
            ),
            hover_info,
        )
            .chain()
            .run_if(in_state(ViewMode::Map)),
    );
}

/// Every frame in the model view (`--model`, `--model-shots`).
pub(super) fn add_model(app: &mut App) {
    app.add_systems(
        Update,
        (
            model::cycle_models,
            model::load_model,
            model::orbit_camera,
            model::game_camera,
            model::model_info,
            model::count_frames,
            model::model_shots,
        )
            .chain()
            .run_if(in_state(ViewMode::Model)),
    );
}

/// Every frame in both views: the view's keys, the screenshots and Escape.
pub(super) fn add_always(app: &mut App) {
    app.add_systems(
        Update,
        (
            model::toggle_view,
            toggle_3d,
            model::switch_cameras,
            speed_hud,
            screenshot_key,
            automatic_shot,
            quit_on_escape,
        )
            .chain(),
    );
}

/// `--bench`: the frame-time benchmark's marks between the parts of the
/// map's update.
/// `invariants` adds the soak's checks (`--bench-invariants`).
pub(super) fn add_bench(app: &mut App, bench: Bench, invariants: bool) {
    use crate::tools::bench::{bench_frame, bench_pan, bench_post, mark};
    // `--bench-invariants`: the soak's checks in the real program.
    if invariants {
        app.init_resource::<RunCheck>();
    }
    let render_times = RenderTimes::default();
    add_render_marks(app, &render_times);
    app.insert_resource(render_times)
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
        .init_resource::<SoundStats>()
        .insert_resource(bench)
        .init_resource::<FrameSpans>()
        .add_systems(First, (bench_frame, bench_pan).chain())
        .add_systems(Last, bench_post)
        .add_systems(
            Update,
            (
                mark::<0>.before(cycle_maps),
                mark::<1>.after(view3d::pick_map).before(ui::load_assets),
                mark::<2>.after(audio::play).before(edit_world),
                mark::<3>.after(advance_world).before(view3d::update_scene),
                mark::<4>
                    .after(view3d::sync_objects)
                    .before(view3d::sync_movers),
                mark::<5>.after(animate3d::animate).before(draw_world),
                mark::<6>.after(hover_info),
            ),
        )
        .init_resource::<StepClock>()
        .add_systems(Update, {
            use crate::render::view3d as v;
            use crate::tools::bench::step_span as s;
            use crate::ui;
            (
                (
                    s::<0>.after(v::pick_map).before(ui::load_assets),
                    s::<1>.after(video::play_films).before(ui::update_minimap),
                    s::<2>
                        .after(ui::update_preview)
                        .before(ui::render::interact),
                    s::<3>.after(ui::type_text).before(ui::statistics_pages),
                    s::<4>
                        .after(ui::render::sync_panels)
                        .before(audio::world_events),
                    s::<5>.after(audio::world_events).before(audio::play),
                    s::<6>.after(audio::play).before(edit_world),
                ),
                (
                    s::<7>.after(advance_world).before(v::update_scene),
                    s::<8>.after(v::update_scene).before(v::sync_objects),
                    s::<9>.after(v::sync_objects).before(v::tree_versions),
                    s::<10>.after(v::sync_movers).before(v::seen_marks),
                    s::<11>.after(v::seen_marks).before(v::animate_buildings),
                    s::<12>.after(v::animate_buildings).before(v::sync_wares),
                    s::<13>.after(v::sync_wares).before(animate3d::animate),
                    s::<14>
                        .after(animate3d::animate)
                        .before(models3d::flush_palettes),
                    s::<15>.after(models3d::flush_palettes).before(draw_world),
                ),
            )
        });
}

/// `--bench`: the marks between the render app's steps, and those of the long
/// play's render steps.
fn add_render_marks(app: &mut App, render_times: &RenderTimes) {
    if let Some(render_app) = app.get_sub_app_mut(bevy::render::RenderApp) {
        use crate::tools::bench::render_mark;
        use bevy::render::{Render, RenderSystems as S};
        render_app
            .insert_resource(render_times.clone())
            .add_systems(
                Render,
                (
                    render_mark::<0>.before(S::ExtractCommands),
                    render_mark::<1>
                        .after(S::PrepareMeshes)
                        .before(S::CreateViews),
                    render_mark::<2>.after(S::PrepareViews).before(S::Queue),
                    render_mark::<3>.after(S::QueueSweep).before(S::PhaseSort),
                    render_mark::<4>.after(S::PhaseSort).before(S::Prepare),
                    render_mark::<5>
                        .after(S::PrepareBindGroups)
                        .before(S::Render),
                    render_mark::<6>.after(S::Render).before(S::Cleanup),
                ),
            );
        // The long play's render steps (tools/frame_steps.rs): mark N
        // before step N, prepare's six sets apart, and the render
        // system's graph, submit and present.
        use crate::tools::bench::step_mark;
        use bevy::render::renderer::{RenderGraph, RenderGraphSystems as G};
        render_app
            .add_systems(
                Render,
                (
                    step_mark::<0>.before(S::ExtractCommands),
                    step_mark::<1>
                        .after(S::PrepareMeshes)
                        .before(S::CreateViews),
                    step_mark::<2>.after(S::PrepareViews).before(S::Queue),
                    step_mark::<3>.after(S::PhaseSort).before(S::Prepare),
                    step_mark::<4>
                        .in_set(S::Prepare)
                        .after(S::PrepareResources)
                        .before(S::PrepareResourcesBatchPhases),
                    step_mark::<5>
                        .in_set(S::Prepare)
                        .after(S::PrepareResourcesBatchPhases)
                        .before(S::PrepareResourcesWritePhaseBuffers),
                    step_mark::<6>
                        .in_set(S::Prepare)
                        .after(S::PrepareResourcesWritePhaseBuffers)
                        .before(S::PrepareResourcesCollectPhaseBuffers),
                    step_mark::<7>
                        .in_set(S::Prepare)
                        .after(S::PrepareResourcesCollectPhaseBuffers)
                        .before(S::PrepareResourcesFlush),
                    step_mark::<8>
                        .in_set(S::Prepare)
                        .after(S::PrepareResourcesFlush)
                        .before(S::PrepareBindGroups),
                    step_mark::<9>.after(S::PrepareBindGroups).before(S::Render),
                    step_mark::<13>.after(S::Render).before(S::Cleanup),
                    step_mark::<14>.after(S::PostCleanup),
                ),
            )
            .add_systems(
                RenderGraph,
                (
                    step_mark::<10>.before(G::Begin),
                    step_mark::<11>.after(G::Render).before(G::Submit),
                    step_mark::<12>.after(G::Submit).before(G::Finish),
                ),
            );
    }
}
