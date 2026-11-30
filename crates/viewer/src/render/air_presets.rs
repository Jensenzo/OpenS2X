//! A development switch, not a hook: four made-up settings of hook W35
//! (`--air <name>[@quality]`, off by default) to show what the air can do
//! with the present game's models: a misty morning, a low golden sun, dusk
//! with lights, storm light. They are not a look for the original and are
//! not offered as one; a project sets its own air
//! (`extend::RenderOptions::air`, `docs/extending.md`, "The air").

use crate::extend::air::*;

/// The settings' names, in order.
pub const NAMES: [&str; 4] = ["misty-morning", "golden-sun", "dusk-lights", "storm"];

/// One made-up day of a project's: night, dawn, morning, noon, a low
/// golden sun, dusk, night again.
pub fn day() -> Vec<AirHour> {
    let h = |hour: f32,
             sun_elevation: f32,
             sun_heading: f32,
             sun_colour: [f32; 3],
             sun_strength: f32,
             sky: [f32; 3],
             background: [f32; 3],
             fog_colour: [f32; 3],
             fog_density: f32,
             shadow: f32,
             shadow_softness: f32| AirHour {
        hour,
        sun_elevation,
        sun_heading,
        sun_colour,
        sun_strength,
        sky,
        background,
        fog_colour,
        fog_density,
        shadow,
        shadow_softness,
    };
    vec![
        h(
            1.0,
            -35.0,
            200.0,
            [0.3, 0.36, 0.55],
            0.45,
            [0.13, 0.15, 0.24],
            [0.03, 0.04, 0.08],
            [0.08, 0.1, 0.16],
            0.9,
            0.6,
            0.3,
        ),
        h(
            6.0,
            5.0,
            95.0,
            [1.0, 0.6, 0.38],
            0.85,
            [0.48, 0.48, 0.58],
            [0.55, 0.52, 0.56],
            [0.66, 0.64, 0.67],
            2.0,
            0.6,
            0.8,
        ),
        h(
            8.0,
            20.0,
            115.0,
            [1.0, 0.86, 0.68],
            1.0,
            [0.56, 0.56, 0.62],
            [0.68, 0.7, 0.75],
            [0.7, 0.72, 0.77],
            1.4,
            0.8,
            0.6,
        ),
        h(
            13.0,
            52.0,
            60.0,
            [0.95, 0.92, 0.8],
            1.0,
            [0.52, 0.48, 0.55],
            [0.72, 0.8, 0.9],
            [0.72, 0.78, 0.86],
            0.6,
            0.85,
            0.2,
        ),
        h(
            17.5,
            11.0,
            245.0,
            [1.0, 0.64, 0.3],
            1.6,
            [0.52, 0.44, 0.48],
            [0.8, 0.58, 0.42],
            [0.86, 0.62, 0.42],
            1.0,
            0.85,
            0.1,
        ),
        h(
            19.5,
            -3.0,
            270.0,
            [0.55, 0.3, 0.42],
            0.6,
            [0.26, 0.24, 0.36],
            [0.17, 0.13, 0.22],
            [0.2, 0.16, 0.25],
            1.1,
            0.5,
            0.6,
        ),
        h(
            21.5,
            -25.0,
            300.0,
            [0.3, 0.36, 0.55],
            0.45,
            [0.13, 0.15, 0.24],
            [0.03, 0.04, 0.08],
            [0.08, 0.1, 0.16],
            0.9,
            0.6,
            0.3,
        ),
    ]
}

/// The warm light at a working building's door.
pub const DOOR: LightLook = LightLook {
    colour: [1.0, 0.62, 0.3],
    strength: 2.2,
    radius: 5.5,
    flicker: 0.5,
};

fn lights(bloom: f32, from_dark: f32) -> NightLights {
    NightLights {
        // A lamp on the barracks' front and a fire at the woodcutter's
        // (model units of the present models, made up).
        marks: vec![
            LightMark {
                building: "Barracks".into(),
                at: [0.0, 1.6, -1.6],
                look: LightLook {
                    colour: [1.0, 0.75, 0.45],
                    strength: 2.6,
                    radius: 6.0,
                    flicker: 0.15,
                },
            },
            LightMark {
                building: "WoodcutterHut".into(),
                at: [0.9, 0.4, -1.3],
                look: LightLook {
                    colour: [1.0, 0.5, 0.18],
                    strength: 3.0,
                    radius: 4.5,
                    flicker: 1.0,
                },
            },
        ],
        doors: Some(DOOR),
        bloom,
        from_dark,
    }
}

/// The setting of `name`, at medium quality.
pub fn setting(name: &str) -> Option<Air> {
    let base = Air {
        hours: day(),
        lights: Some(lights(0.15, 0.45)),
        ..Air::default()
    };
    Some(match name {
        "misty-morning" => Air {
            fixed_hour: Some(6.8),
            weather: WeatherPlan {
                start: Weather::MIST,
                ..WeatherPlan::default()
            },
            fog: Some(Fog {
                colour: [0.7, 0.72, 0.75],
                density: 0.08,
                start: 6.0,
                height: 3.0,
                falloff: 0.35,
                sun_glow: 0.5,
            }),
            mist: Some(Mist {
                colour: [0.86, 0.86, 0.88],
                density: 0.45,
                depth: 2.5,
                over_water: 1.8,
                reach: 9.0,
                wisps: 0.6,
                drift: [0.25, 0.08],
            }),
            shafts: Some(Shafts {
                strength: 0.8,
                density: 0.03,
                towards_sun: 0.6,
                height: 12.0,
            }),
            ..base
        },
        "golden-sun" => Air {
            fixed_hour: Some(17.6),
            fog: Some(Fog {
                colour: [0.86, 0.62, 0.42],
                density: 0.03,
                start: 10.0,
                height: 4.0,
                falloff: 0.2,
                sun_glow: 0.8,
            }),
            mist: Some(Mist {
                colour: [0.9, 0.82, 0.72],
                density: 0.15,
                depth: 1.2,
                over_water: 0.6,
                reach: 9.0,
                wisps: 0.7,
                drift: [0.2, 0.05],
            }),
            shafts: Some(Shafts {
                strength: 2.0,
                density: 0.025,
                towards_sun: 0.7,
                height: 14.0,
            }),
            clouds: Some(CloudShadows {
                cover: 0.35,
                strength: 0.5,
                size: 28.0,
                height: 40.0,
                wind: [1.2, 0.5],
            }),
            ..base
        },
        "dusk-lights" => Air {
            fixed_hour: Some(20.3),
            fog: Some(Fog {
                colour: [0.2, 0.16, 0.25],
                density: 0.04,
                start: 8.0,
                height: 3.0,
                falloff: 0.25,
                sun_glow: 0.3,
            }),
            mist: Some(Mist {
                colour: [0.6, 0.6, 0.7],
                density: 0.22,
                depth: 1.6,
                over_water: 1.2,
                reach: 9.0,
                wisps: 0.6,
                drift: [0.15, 0.05],
            }),
            lights: Some(lights(0.25, 0.35)),
            ..base
        },
        "storm" => Air {
            fixed_hour: Some(15.0),
            weather: WeatherPlan {
                start: Weather::STORM,
                ..WeatherPlan::default()
            },
            fog: Some(Fog {
                colour: [0.2, 0.23, 0.29],
                density: 0.035,
                start: 6.0,
                height: 6.0,
                falloff: 0.15,
                sun_glow: 0.2,
            }),
            shafts: Some(Shafts {
                strength: 1.0,
                density: 0.035,
                towards_sun: 0.5,
                height: 14.0,
            }),
            clouds: Some(CloudShadows {
                cover: 0.5,
                strength: 0.9,
                size: 22.0,
                height: 35.0,
                wind: [3.0, 1.0],
            }),
            lights: Some(lights(0.15, 0.2)),
            ..base
        },
        _ => return None,
    })
}

/// The parts `--air <name>:<parts>` may keep.
pub const PARTS: [&str; 6] = ["fog", "mist", "shafts", "hours", "clouds", "lights"];

/// `--air <name>[@low|@medium|@high][:<part>,...]`: a setting, its quality,
/// and (for measuring each hook's cost) only the parts named (`hours`
/// keeps the hours, the held hour and the weather).
pub fn from_option(text: &str) -> Result<Air, String> {
    let usage = || {
        format!(
            "--air {text}: <{}>[@low|@medium|@high][:<{}>,...]",
            NAMES.join("|"),
            PARTS.join("|")
        )
    };
    let (head, parts) = text.split_once(':').unwrap_or((text, ""));
    let (name, quality) = head.split_once('@').unwrap_or((head, "medium"));
    let mut air = setting(name).ok_or_else(usage)?;
    air.quality = match quality {
        "low" => AirQuality::Low,
        "medium" => AirQuality::Medium,
        "high" => AirQuality::High,
        _ => return Err(usage()),
    };
    if !parts.is_empty() {
        let keep: Vec<&str> = parts.split(',').collect();
        if keep.iter().any(|p| !PARTS.contains(p)) {
            return Err(usage());
        }
        let has = |p: &str| keep.contains(&p);
        if !has("fog") {
            air.fog = None;
        }
        if !has("mist") {
            air.mist = None;
        }
        if !has("shafts") {
            air.shafts = None;
        }
        if !has("clouds") {
            air.clouds = None;
        }
        if !has("lights") {
            air.lights = None;
        }
        if !has("hours") {
            air.hours.clear();
            air.fixed_hour = None;
            air.weather = WeatherPlan::default();
        }
    }
    Ok(air)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_settings_read() {
        // spec: none (hook W35's development switch: the four made-up settings and their quality)
        for name in NAMES {
            let air = from_option(name).unwrap();
            assert_eq!(air.quality, AirQuality::Medium);
            assert!(air.fixed_hour.is_some() && !air.hours.is_empty());
        }
        assert_eq!(from_option("storm@high").unwrap().quality, AirQuality::High);
        assert!(from_option("fog").is_err());
        assert!(from_option("storm@ultra").is_err());
        let fog = from_option("storm@low:fog").unwrap();
        assert!(fog.fog.is_some() && fog.clouds.is_none() && fog.lights.is_none());
        assert!(fog.hours.is_empty() && fog.fixed_hour.is_none());
        assert_eq!(fog.quality, AirQuality::Low);
        assert!(from_option("storm:rain").is_err());
        // Dusk is dark enough for its lights; the misty morning's light is not.
        let dusk = from_option("dusk-lights").unwrap();
        let at = hour_at(&dusk.hours, dusk.fixed_hour.unwrap()).unwrap();
        let light =
            under_weather(&at, &Weather::CLEAR, &crate::render::world3d::DayLight::XML).light;
        assert!(lights_on(night_amount(&light), 0.35) > 0.9);
    }
}
