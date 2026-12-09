//! The `first-ten-minutes` script: the first ten minutes of a free game.

use super::*;
use crate::ui::game;
use crate::ui::widgets::HudButton;
use crate::world::ships;

/// The "first ten minutes" of a free game: what a player does first, each
/// step checked against the game state.
#[expect(clippy::too_many_lines)]
pub fn first_ten_minutes() -> Vec<Step> {
    let place_flag_at = |name: &'static str| {
        button("the flag button", move |_, n, a, _| {
            named(n, name).is_ok_and(
                |at| matches!(a, Action::Command(Command::PlaceFlag { at: f, .. }) if *f == at),
            )
        })
    };
    vec![
        step(
            "the game is running, in its frame (UI-GAME-11)",
            vec![],
            1,
            Box::new(|v, _| {
                v.headquarters()?;
                if !v.panels.iter().any(|p| p.id == PanelId::Frame) {
                    return Err("the screen frame is not drawn".into());
                }
                Ok(())
            }),
        ),
        // GFX-VIEW-3.1 / 3.2: five zoom steps 0 .. 4, the game starts at 3
        // (observed in the original too, specs/OBSERVED.md).
        step(
            "the game starts at zoom step 3 of 0 to 4 (GFX-VIEW-3.1)",
            vec![],
            1,
            Box::new(|v, _| zoom_is(v, 3)),
        ),
        step(
            "the wheel back zooms out one step, to 4 (GFX-VIEW-3.2)",
            vec![Act::Wheel(-1.0)],
            5,
            Box::new(|v, _| zoom_is(v, 4)),
        ),
        step(
            "PAGE UP at the farthest step stays there (GFX-VIEW-3.2, UI-GAME-12.1)",
            vec![Act::Key(KeyCode::PageUp, Key::PageUp)],
            5,
            Box::new(|v, _| zoom_is(v, 4)),
        ),
        step(
            "PAGE DOWN zooms in step by step to the closest, 0 (GFX-VIEW-3.2, UI-GAME-12.1)",
            keys(KeyCode::PageDown, Key::PageDown, 5),
            5,
            Box::new(|v, _| zoom_is(v, 0)),
        ),
        step(
            "the wheel forward at the closest step stays there (GFX-VIEW-3.2)",
            vec![Act::Wheel(1.0)],
            5,
            Box::new(|v, _| zoom_is(v, 0)),
        ),
        step(
            "PAGE UP zooms out again to the start step (GFX-VIEW-3.2, UI-GAME-12.1)",
            keys(KeyCode::PageUp, Key::PageUp, 3),
            5,
            Box::new(|v, _| zoom_is(v, 3)),
        ),
        step(
            "the construction view is switched on (UI-GAME-9.1)",
            vec![
                button("the HUD's construction view button", |_, _, a, _| {
                    *a == Action::Hud(HudButton::ConstructionView)
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, _| {
                if v.overlay {
                    Ok(())
                } else {
                    Err("the construction view is off".into())
                }
            }),
        ),
        step(
            "SPACE switches the construction view off (UI-GAME-12.1)",
            vec![Act::Key(KeyCode::Space, Key::Space)],
            10,
            Box::new(|v, _| {
                if v.overlay {
                    Err("the construction view is still on".into())
                } else {
                    Ok(())
                }
            }),
        ),
        step(
            "SPACE switches it on again (UI-GAME-9.1, UI-GAME-12.1)",
            vec![Act::Key(KeyCode::Space, Key::Space)],
            10,
            Box::new(|v, _| {
                if v.overlay {
                    Ok(())
                } else {
                    Err("the construction view is off".into())
                }
            }),
        ),
        // GFX-VIEW-3.3: the game starts with the headquarters at the
        // screen's centre, its flag low, near the bar at 1024 x 768; the
        // player scrolls down a little first.
        step(
            "the down arrow scrolls the view: the headquarters' flag is clear of the bar (UI-GAME-12.1)",
            keys(KeyCode::ArrowDown, Key::ArrowDown, 10),
            10,
            Box::new(|v, n| {
                let flag = hq_flag(v, n)?;
                let p = v
                    .screen(flag)
                    .ok_or_else(|| format!("the headquarters' flag {flag:?} is not on screen"))?;
                if p[1] < v.window[1] * 0.75 {
                    Ok(())
                } else {
                    Err(format!(
                        "the headquarters' flag is at {p:?}, low on the screen"
                    ))
                }
            }),
        ),
        step(
            "a click on a building spot near the headquarters opens the build menu (UI-GAME-3.2)",
            vec![
                field("woodcutter", |v, _| {
                    let home = hq_flag(v, &Named::new())?;
                    v.own_fields_on_screen(home, 6)
                        .into_iter()
                        .find(|&f| {
                            grid::distance(home, f) >= 4
                                && matches!(
                                    v.world.placement_at(f),
                                    Placement::Small | Placement::Medium | Placement::Large
                                )
                                && v.screen(v.flag_of(f)).is_some()
                        })
                        .ok_or_else(|| {
                            "no building spot 4 to 6 fields from the headquarters' flag on screen"
                                .into()
                        })
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "woodcutter")?;
                match &v.ui.context {
                    Some(Context::Build { field, .. }) if *field == at => Ok(()),
                    other => Err(format!("the build menu is not open: {other:?}")),
                }
            }),
        ),
        step(
            "the woodcutter is placed: its construction site exists (UI-GAME-3.2, ECO-HQ-4.1)",
            vec![
                button("the woodcutter's button", |v, n, a, _| {
                    let Ok(id) = v.building_id("WoodcutterHut") else {
                        return false;
                    };
                    named(n, "woodcutter").is_ok_and(|at| {
                        matches!(a, Action::Command(Command::PlaceBuilding { building, at: f, .. }) if *building == id && *f == at)
                    })
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "woodcutter")?;
                let site = v.world.site(at).is_some();
                let building = v
                    .world
                    .building_at(at)
                    .is_some_and(|b| b.owner == v.player && b.under_construction);
                if !(site && building) {
                    return Err(format!("no construction site at ({}, {})", at.0, at.1));
                }
                // GFX-OBJ-1.1: the site's frame model stands at once, before
                // any builder arrives.
                if !v.placements.has_building(at) {
                    return Err(format!("the site at ({}, {}) is not drawn", at.0, at.1));
                }
                Ok(())
            }),
        ),
        // UI-GAME-1.10a: the build menu closed by a type, the pointer on
        // its field.
        step(
            "after the woodcutter's button the pointer is on its field (UI-GAME-1.10a)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "woodcutter")?, "the woodcutter's field")),
        ),
        step(
            "a click on the headquarters' flag opens the flag menu (UI-GAME-3.1)",
            vec![field("hq_flag", hq_flag), Act::Click],
            10,
            Box::new(|v, n| {
                let at = named(n, "hq_flag")?;
                match &v.ui.context {
                    Some(Context::Flag(f)) if *f == at => Ok(()),
                    other => Err(format!("the flag menu is not open: {other:?}")),
                }
            }),
        ),
        step(
            "\"Build road\" starts road building from the flag (UI-GAME-3.4, TRN-ROAD-8.1)",
            vec![
                button("the build road button", |_, _, a, _| {
                    matches!(a, Action::StartRoad(_))
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "hq_flag")?;
                if v.ui.road_from == Some(at) {
                    Ok(())
                } else {
                    Err(format!(
                        "road building did not start: road_from {:?}",
                        v.ui.road_from
                    ))
                }
            }),
        ),
        step(
            "a click on the woodcutter's flag builds the road (UI-GAME-3.4, TRN-ROAD-8.3)",
            vec![
                field("woodcutter_flag", |v, n| {
                    Ok(v.flag_of(named(n, "woodcutter")?))
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let (a, b) = (named(n, "hq_flag")?, named(n, "woodcutter_flag")?);
                let joined = v.world.roads().any(|r| {
                    r.owner == v.player
                        && (r.path.first() == Some(&a) && r.path.last() == Some(&b)
                            || r.path.first() == Some(&b) && r.path.last() == Some(&a))
                });
                if joined {
                    Ok(())
                } else {
                    Err(format!(
                        "no road between ({}, {}) and ({}, {}); {} roads",
                        a.0,
                        a.1,
                        b.0,
                        b.1,
                        v.world.roads().count()
                    ))
                }
            }),
        ),
        step(
            "a click on the road opens the road menu (UI-GAME-3.3)",
            vec![
                field("road_field", |v, n| {
                    let (a, b) = (named(n, "hq_flag")?, named(n, "woodcutter_flag")?);
                    let road = v
                        .world
                        .roads()
                        .find(|r| {
                            r.path.first() == Some(&a) && r.path.last() == Some(&b)
                                || r.path.first() == Some(&b) && r.path.last() == Some(&a)
                        })
                        .ok_or("the road is gone")?;
                    let inner = road
                        .path
                        .get(2..road.path.len().saturating_sub(2))
                        .unwrap_or(&[]);
                    inner
                        .iter()
                        .copied()
                        .find(|&f| {
                            v.world.placement_at(f) != Placement::Nothing && v.screen(f).is_some()
                        })
                        .ok_or_else(|| {
                            format!(
                                "no field of the road takes a flag (road of {} fields)",
                                road.path.len()
                            )
                        })
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "road_field")?;
                match &v.ui.context {
                    Some(Context::Road(f)) if *f == at => Ok(()),
                    other => Err(format!("the road menu is not open: {other:?}")),
                }
            }),
        ),
        step(
            "\"Deploy flag\" puts a flag on the road, which splits it (UI-GAME-3.3, TRN-ROAD-4.2)",
            vec![place_flag_at("road_field"), Act::Click],
            10,
            Box::new(|v, n| {
                let at = named(n, "road_field")?;
                flag_placed(v, at)?;
                let ends = v
                    .world
                    .roads()
                    .filter(|r| r.path.first() == Some(&at) || r.path.last() == Some(&at))
                    .count();
                if ends == 2 {
                    Ok(())
                } else {
                    Err(format!("the flag ends {ends} roads, not 2"))
                }
            }),
        ),
        // UI-GAME-1.10b: the road menu warps onto its field when it closes.
        step(
            "after \"Deploy flag\" the pointer is on the new flag (UI-GAME-1.10b)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "road_field")?, "the new flag")),
        ),
        step(
            "a road to a field next to a flag is refused, and the reason is shown (UI-GAME-1.4)",
            vec![
                field("hq_flag", hq_flag),
                Act::Click,
                button("the build road button", |_, _, a, _| {
                    matches!(a, Action::StartRoad(_))
                }),
                Act::Click,
                field("bad_target", |v, n| {
                    let home = named(n, "hq_flag")?;
                    v.world
                        .terrain()
                        .neighbours(home)
                        .into_iter()
                        .flatten()
                        .find(|&f| {
                            v.world.field_owner(f) == Some(v.player)
                                && v.world.flag_at(f).is_none()
                                && v.world.building_at(f).is_none()
                                && v.screen(f).is_some()
                        })
                        .ok_or_else(|| {
                            "no free field next to the headquarters' flag on screen".into()
                        })
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "bad_target")?;
                if v.world.flag_at(at) == Some(v.player) {
                    return Err(format!(
                        "a flag was placed next to a flag at ({}, {})",
                        at.0, at.1
                    ));
                }
                // UI-GAME-3.4, TRN-ROAD-7.4: the click extends nothing and
                // road building goes on.
                if v.ui.road_from.is_none() {
                    return Err("road building ended".into());
                }
                let points = v.world.route(v.player).map(|r| r.fields.len());
                if points != Some(1) {
                    return Err(format!("the route has {points:?} fields, not 1"));
                }
                match v.refusal() {
                    Some(_) => Ok(()),
                    None => Err("no refusal is shown".into()),
                }
            }),
        ),
        step(
            "a click on the road's start flag cancels road building (UI-GAME-3.4)",
            vec![field("hq_flag", hq_flag), Act::Click],
            10,
            Box::new(|v, _| {
                if v.ui.road_from.is_some() || v.world.route(v.player).is_some() {
                    Err("road building is still on".into())
                } else {
                    Ok(())
                }
            }),
        ),
        step(
            "a click on a free field extends the road being built there (UI-GAME-3.4)",
            vec![
                field("hq_flag", hq_flag),
                Act::Click,
                button("the build road button", |_, _, a, _| {
                    matches!(a, Action::StartRoad(_))
                }),
                Act::Click,
                field("road_end", |v, n| {
                    let home = named(n, "hq_flag")?;
                    v.own_fields_on_screen(home, 5)
                        .into_iter()
                        .find(|&f| {
                            grid::distance(home, f) >= 3
                                && v.world.check_flag(v.player, f).is_ok()
                                && v.world.find_route(v.player, home, f).is_ok()
                        })
                        .ok_or_else(|| "no free field 3 to 5 fields away on screen".into())
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "road_end")?;
                match v.world.route(v.player) {
                    Some(r) if r.end() == at && r.fields.len() > 1 => Ok(()),
                    other => Err(format!(
                        "the route does not end at ({}, {}): {:?}",
                        at.0,
                        at.1,
                        other.map(|r| r.fields.clone())
                    )),
                }
            }),
        ),
        step(
            "a click on the road's end opens the deploy-flag menu (UI-GAME-3.6)",
            vec![field("road_end", |_, n| named(n, "road_end")), Act::Click],
            10,
            Box::new(|v, n| {
                let at = named(n, "road_end")?;
                match &v.ui.context {
                    Some(Context::DeployFlag(f)) if *f == at => flag_button_offered(v, at),
                    other => Err(format!("not the deploy-flag menu: {other:?}")),
                }
            }),
        ),
        step(
            "\"Create Flag\" ends the road there (UI-GAME-8.6)",
            vec![place_flag_at("road_end"), Act::Click],
            10,
            Box::new(|v, n| {
                let (home, at) = (named(n, "hq_flag")?, named(n, "road_end")?);
                let built = v
                    .world
                    .roads()
                    .any(|r| r.path.first() == Some(&home) && r.path.last() == Some(&at));
                if !built {
                    return Err("no road from the headquarters' flag to the new flag".into());
                }
                if v.ui.road_from.is_some() {
                    return Err("road building is still on".into());
                }
                Ok(())
            }),
        ),
        // UI-GAME-1.10a: the deploy-flag menu closed, the pointer is on the new
        // flag.
        step(
            "after \"Create Flag\" the pointer is on the new flag (UI-GAME-1.10a)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "road_end")?, "the new flag")),
        ),
        step(
            "a click on a flag-only spot offers a flag (UI-GAME-3.2, ECO-PLACE-2.2)",
            vec![
                field("flag_spot", |v, n| {
                    let home = named(n, "hq_flag")?;
                    v.own_fields_on_screen(home, 9)
                        .into_iter()
                        .find(|&f| {
                            v.world.placement_at(f) == Placement::Flag
                                && v.world.road_at(f).is_none()
                        })
                        .ok_or_else(|| "no flag-only spot on screen".into())
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "flag_spot")?;
                // UI-GAME-3.3 T23: the road menu with the one flag button.
                match &v.ui.context {
                    Some(Context::Road(f)) if *f == at => {}
                    other => return Err(format!("not the road menu: {other:?}")),
                }
                flag_button_offered(v, at)?;
                if v.button(&|a, _| matches!(a, Action::Command(Command::RemoveRoad { .. })))
                    .is_some()
                {
                    return Err("the flag-only spot's menu offers to destroy a road".into());
                }
                Ok(())
            }),
        ),
        step(
            "the flag is placed on the flag-only spot (ECO-PLACE-2.2)",
            vec![place_flag_at("flag_spot"), Act::Click],
            10,
            Box::new(|v, n| flag_placed(v, named(n, "flag_spot")?)),
        ),
        step(
            "after the flag-only spot's flag the pointer is on it (UI-GAME-1.10b)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "flag_spot")?, "the new flag")),
        ),
        step(
            "a click on a building spot offers a flag too (UI-GAME-3.2)",
            vec![
                field("house_spot", |v, n| {
                    let home = named(n, "hq_flag")?;
                    v.own_fields_on_screen(home, 9)
                        .into_iter()
                        .find(|&f| {
                            matches!(
                                v.world.placement_at(f),
                                Placement::Small | Placement::Medium | Placement::Large
                            ) && v.world.check_flag(v.player, f).is_ok()
                        })
                        .ok_or_else(|| "no building spot with room for a flag on screen".into())
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| flag_button_offered(v, named(n, "house_spot")?)),
        ),
        step(
            "the flag is placed on the building spot (ECO-PLACE-2.2)",
            vec![place_flag_at("house_spot"), Act::Click],
            10,
            Box::new(|v, n| flag_placed(v, named(n, "house_spot")?)),
        ),
        // The build menu's flag button left the pointer on the button.
        step(
            "after the build menu's flag button the pointer is on the new flag (UI-GAME-1.10b)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "house_spot")?, "the new flag")),
        ),
        step(
            "a building spot where no flag fits offers no flag (UI-GAME-3.2 T5)",
            vec![
                field("no_flag_spot", |v, n| {
                    let home = named(n, "hq_flag")?;
                    v.own_fields_on_screen(home, 9)
                        .into_iter()
                        .find(|&f| {
                            // A building spot (a flag-only spot opens the
                            // road menu instead, UI-GAME-3.3).
                            matches!(
                                v.world.placement_at(f),
                                Placement::Small | Placement::Medium | Placement::Large
                            ) && v.world.road_at(f).is_none()
                                && v.world.check_flag(v.player, f).is_err()
                        })
                        .ok_or_else(|| "no building spot without room for a flag on screen".into())
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, n| {
                let at = named(n, "no_flag_spot")?;
                match &v.ui.context {
                    Some(Context::Build { field, .. }) if *field == at => {}
                    other => {
                        return Err(format!(
                            "the build menu is not open: {other:?}; {at:?} now takes {:?}",
                            v.world.placement_at(at)
                        ));
                    }
                }
                match flag_button_offered(v, at) {
                    Ok(()) => Err("the flag button is enabled although no flag fits".into()),
                    Err(_) => Ok(()),
                }
            }),
        ),
        step(
            "\"Call a scholar\" on the headquarters' flag: a geologist leaves the headquarters (UI-GAME-3.1, ECO-SPC-1.1)",
            vec![
                // The build menu of the step before is still open, maybe
                // over the flag: the right button closes it (UI-GAME-1.10a).
                Act::RightClick,
                field("hq_flag", hq_flag),
                Act::Click,
                button("the scholar button", |_, _, a, _| {
                    matches!(a, Action::Command(Command::OrderGeologist { .. }))
                }),
                Act::Click,
            ],
            400,
            Box::new(|v, n| {
                let at = named(n, "hq_flag")?;
                let good = v.good_id("good_scholar")?;
                if v.specialists_at(at, good) == 0 {
                    return Err(format!(
                        "no geologist is out; the context is {:?}",
                        v.ui.context
                    ));
                }
                if v.ui.context.is_some() {
                    return Err("the flag menu is still open".into());
                }
                Ok(())
            }),
        ),
        step(
            "\"Call the explorer\" on the headquarters' flag: a scout leaves the headquarters (UI-GAME-3.1, ECO-SPC-1.1)",
            vec![
                field("hq_flag", hq_flag),
                Act::Click,
                button("the explorer button", |_, _, a, _| {
                    matches!(a, Action::Command(Command::OrderScout { .. }))
                }),
                Act::Click,
            ],
            400,
            Box::new(|v, n| {
                let at = named(n, "hq_flag")?;
                let good = v.good_id("good_explorer")?;
                if v.specialists_at(at, good) == 0 {
                    return Err(format!(
                        "no scout is out; the context is {:?}",
                        v.ui.context
                    ));
                }
                if v.ui.context.is_some() {
                    return Err("the flag menu is still open".into());
                }
                Ok(())
            }),
        ),
        // OBS-10: the smart cursor takes the pointer back to the flag.
        step(
            "after the flag menu's action the pointer is back on the flag (OBS-10)",
            vec![],
            10,
            Box::new(|v, n| pointer_on(v, named(n, "hq_flag")?, "the headquarters' flag")),
        ),
        // UI-GAME-9.3, UI-GAME T32: the pointer on the headquarters' flag shows
        // "Flag"; on the headquarters, its name (no productivity).
        step(
            "the pointer on the headquarters' flag: the tooltip \"Flag\" (UI-GAME-9.3)",
            // The pointer was taken back onto the flag (OBS-10): it moves
            // off and onto the flag again, as the hand would.
            vec![
                field("hq", |v, _| v.headquarters()),
                field("hq_flag", hq_flag),
            ],
            30,
            Box::new(|v, _| match v.map_tooltip {
                Some(t) if t.eq_ignore_ascii_case("flag") => Ok(()),
                t => Err(format!("the tooltip is {t:?}")),
            }),
        ),
        step(
            "the pointer on the headquarters: its name as the tooltip (UI-GAME-9.3)",
            vec![field("hq", |v, _| v.headquarters())],
            10,
            Box::new(|v, _| match v.map_tooltip {
                Some(t) if !t.is_empty() && !t.contains('%') && !t.starts_with('!') => Ok(()),
                t => Err(format!("the tooltip is {t:?}")),
            }),
        ),
        // UI-GAME-2.2, 8.5, 12.1: C opens the player statistics page; the family's
        // second tab the production statistics.
        step(
            "C opens the player statistics page, not a menu (UI-GAME-2.2, 8.5, 12.1)",
            vec![Act::Key(KeyCode::KeyC, Key::Character("c".into()))],
            10,
            Box::new(|v, _| match v.ui.global {
                Some(Global::Statistics(_)) => Ok(()),
                other => Err(format!("the open dialog is {other:?}")),
            }),
        ),
        step(
            "the family's second tab opens the production statistics (UI-GAME-8.5, 8.5b)",
            vec![
                button("the production tab", |_, _, a, _| {
                    *a == Action::OpenGlobal(Global::Production)
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, _| match v.ui.global {
                Some(Global::Production) => Ok(()),
                other => Err(format!("the open dialog is {other:?}")),
            }),
        ),
        step(
            "the family's Inventory tab opens the inventory (UI-GAME-7.1, 8.5)",
            vec![
                button("the Inventory tab", |_, _, a, _| {
                    *a == Action::OpenGlobal(Global::Inventory(false))
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, _| {
                if v.ui.global != Some(Global::Inventory(false)) {
                    return Err(format!("the open dialog is {:?}", v.ui.global));
                }
                // A count per slot, each the sum over the warehouses
                // (UI-GAME-8.5c: the slots are buttons).
                let all = game::inventory(v.world, v.player);
                let slots = global_widgets(v)
                    .filter(
                        |w| matches!(w, Widget::Button { rect, .. } if *rect == [0, 80, 48, 56]),
                    )
                    .count();
                if slots == 0 || all.is_empty() {
                    return Err(format!("{slots} slots, {} goods in stock", all.len()));
                }
                let shown: u32 = global_widgets(v)
                    .filter_map(|w| match w {
                        Widget::Text { text, .. } => text.parse::<u32>().ok(),
                        _ => None,
                    })
                    .sum();
                let wares: u32 = v
                    .catalog
                    .map(|c| {
                        c.slots(&c.wares)
                            .iter()
                            .filter_map(|(_, g)| all.get(g))
                            .sum()
                    })
                    .unwrap_or(0);
                if shown != wares {
                    return Err(format!(
                        "the slots show {shown} goods, the stock has {wares}"
                    ));
                }
                Ok(())
            }),
        ),
        step(
            "the fleet tab opens the fleet list with its picture (UI-GAME-8.5)",
            vec![
                button("the fleet tab", |_, _, a, _| {
                    *a == Action::OpenGlobal(Global::Fleet)
                }),
                Act::Click,
            ],
            10,
            Box::new(|v, _| {
                if v.ui.global != Some(Global::Fleet) {
                    return Err(format!("the open dialog is {:?}", v.ui.global));
                }
                let ships = ships::fleet(v.world, v.player).len().min(11);
                let rows = global_widgets(v)
                    .filter(|w| matches!(w, Widget::TextButton { .. }))
                    .count();
                let picture = global_widgets(v).any(|w| {
                    matches!(w, Widget::Sprite { rect, at, .. } if *rect == [136, 440, 344, 184] && *at == [6.0, 255.0])
                });
                if rows != ships || !picture {
                    return Err(format!("{rows} rows for {ships} ships, picture {picture}"));
                }
                Ok(())
            }),
        ),
        step(
            "the fleet list's close button closes it (UI-GAME-1.8)",
            vec![
                button("the close button", |_, _, a, _| *a == Action::CloseGlobal),
                Act::Click,
            ],
            10,
            Box::new(|v, _| match v.ui.global {
                None => Ok(()),
                g => Err(format!("the open dialog is {g:?}")),
            }),
        ),
        // UI-GAME-12.1, 8.5d: B toggles the buildings overview.
        step(
            "B opens the buildings overview with a cell per type (UI-GAME-8.5d)",
            vec![Act::Key(KeyCode::KeyB, Key::Character("b".into()))],
            10,
            Box::new(|v, _| {
                if v.ui.global != Some(Global::Buildings) {
                    return Err(format!("the open dialog is {:?}", v.ui.global));
                }
                let cells = global_widgets(v)
                    .filter(|w| matches!(w, Widget::Button { rect, .. } if *rect == [0, 0, 80, 80]))
                    .count();
                let types = v
                    .catalog
                    .map_or(0, |c| game::buildings_page_types(c).len());
                if cells == 0 || cells != types {
                    return Err(format!("{cells} cells for {types} types"));
                }
                Ok(())
            }),
        ),
        step(
            "B closes it again (UI-GAME-12.1)",
            vec![Act::Key(KeyCode::KeyB, Key::Character("b".into()))],
            10,
            Box::new(|v, _| match v.ui.global {
                None => Ok(()),
                g => Err(format!("the open dialog is {g:?}")),
            }),
        ),
        // UI-GAME-12.1: , jumps to the next warehouse and opens its window.
        step(
            ", jumps to the headquarters and opens its window (UI-GAME-12.1)",
            vec![Act::Key(KeyCode::Comma, Key::Character(",".into()))],
            10,
            Box::new(|v, _| {
                let hq = v.headquarters()?;
                match &v.ui.context {
                    Some(Context::Building { at, .. }) if *at == hq => Ok(()),
                    c => Err(format!(
                        "the open window is {c:?}, the headquarters at {hq:?}"
                    )),
                }
            }),
        ),
        step(
            "the window's close button closes it (UI-GAME-1.8)",
            vec![
                button("the close button", |_, _, a, _| *a == Action::CloseContext),
                Act::Click,
            ],
            10,
            Box::new(|v, _| match &v.ui.context {
                None => Ok(()),
                c => Err(format!("the open window is {c:?}")),
            }),
        ),
        // UI-GAME-1.10b: a building window warps onto its field when it
        // closes.
        step(
            "after the window closes the pointer is on the headquarters (UI-GAME-1.10b)",
            vec![],
            10,
            Box::new(|v, _| pointer_on(v, v.headquarters()?, "the headquarters")),
        ),
    ]
}

/// The widgets of the open global dialog.
pub(crate) fn global_widgets<'a>(v: &'a PlayView) -> impl Iterator<Item = &'a Widget> + 'a {
    v.panels
        .iter()
        .filter(|p| p.id == PanelId::Global)
        .flat_map(|p| p.widgets.iter())
}
