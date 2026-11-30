//! Hook W35: the air. Fog by distance and height, mist that lies in low
//! ground and over water, the sun's shafts in it, hours and weather of a
//! project's own, cloud shadows, lights at night with bloom. Not part of
//! the original game (it has one sun, the sky's light and its day table);
//! drawing only: no rule reads any of it, a save holds none of it. With
//! [`RenderOptions::air`](super::RenderOptions::air) `None` (the default)
//! nothing of this is built or computed and every picture is the original's.
//! How a project sets its air: `docs/extending.md`, "The air".

use crate::render::world3d::{self, DayLight};

/// Hook W35: a project's air. Every part is off when `None` or empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Air {
    /// W35a: fog by distance and by height.
    pub fog: Option<Fog>,
    /// W35b: mist lying in low ground and over water, from the land's own
    /// heights.
    pub mist: Option<Mist>,
    /// W35c: the sun's light made visible in the fog (shafts between houses
    /// and trees), by the engine's volumetric fog.
    pub shafts: Option<Shafts>,
    /// W35d: the project's own hours: per hour the sun, the sky, the fog
    /// and the shadows, blended between entries. Empty: the day table the
    /// game reads (GFX-VIEW-2.3), unchanged.
    pub hours: Vec<AirHour>,
    /// W35d: the environment clock held at this hour (the project's hours,
    /// or the game's table when it has none). Default none: the clock runs
    /// as the game's (GFX-VIEW-2.3c).
    pub fixed_hour: Option<f32>,
    /// W35d: the weather and its schedule.
    pub weather: WeatherPlan,
    /// W35e: shadows of clouds moving over the land.
    pub clouds: Option<CloudShadows>,
    /// W35f: lights at night (marked on models, or at the doors of working
    /// buildings) and bloom.
    pub lights: Option<NightLights>,
    /// W35g: how many steps and lights the dear parts take.
    pub quality: AirQuality,
}

/// Hook W35a: fog by distance and by height. World units (a field is 1.5
/// wide; the camera stands 21 units back per zoom step).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fog {
    /// Its colour (stored values as the game's colours, 0 to 1). The hour's
    /// `fog_colour` takes its place while [`Air::hours`] is set.
    pub colour: [f32; 3],
    /// How thick it is under `height`, per world unit of the view ray
    /// (0.01: a third of the light gone over 40 units). The hour's
    /// `fog_density` scales it.
    pub density: f32,
    /// No fog nearer the eye than this (world units).
    pub start: f32,
    /// The height it lies under at full density (world units; the water is
    /// at 0, hills reach about 10 to 20).
    pub height: f32,
    /// How fast it thins above `height`: the density falls by e per
    /// 1 / `falloff` units (0: no thinning, fog by distance alone).
    pub falloff: f32,
    /// How much of the sun's colour the fog takes towards the sun (0 to 1):
    /// the glow of a low sun in it.
    pub sun_glow: f32,
}

/// Hook W35b: mist lying in low ground and over water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mist {
    /// Its colour as the sun and sky light it at noon (stored values); it
    /// is lit by the hour's light.
    pub colour: [f32; 3],
    /// How thick it is in its layer, per world unit.
    pub density: f32,
    /// How high it lies over the floor of a hollow (world units). It never
    /// rises over the ground's mean height around (a hill is clear).
    pub depth: f32,
    /// How high it lies over water (world units; 0: none over open water).
    pub over_water: f32,
    /// How far around the land's floor and mean are taken (world units).
    pub reach: f32,
    /// How broken it is (0: an even layer; 1: wisps).
    pub wisps: f32,
    /// How fast the wisps drift (world units per second of game time, x
    /// and z of the map).
    pub drift: [f32; 2],
}

/// Hook W35c: the sun's shafts in the fog, by Bevy's volumetric fog
/// (a ray march through the sun's shadow map per pixel, so the shafts are
/// cut by the houses, trees and hills that cast shadows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shafts {
    /// How bright the lit air is (1: about a third of the sun's light added
    /// over the ground at a density of 0.03).
    pub strength: f32,
    /// How thick the lit air is (Bevy's density factor; 0.03 dims the land
    /// by about a sixth). The hour's fog density scales it.
    pub density: f32,
    /// How much it lights towards the sun rather than away (0 to 0.95).
    pub towards_sun: f32,
    /// The height the lit air reaches (world units).
    pub height: f32,
}

/// Hook W35d: one hour of a project's day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirHour {
    /// The hour, 0 to 24.
    pub hour: f32,
    /// The sun's height over the horizon and its heading (degrees, as the
    /// game's table: 55 the shipped heading).
    pub sun_elevation: f32,
    pub sun_heading: f32,
    /// The sun's colour (0 to 1) and its strength (a factor on it).
    pub sun_colour: [f32; 3],
    pub sun_strength: f32,
    /// The sky's light on everything (the ambient, 0 to 1).
    pub sky: [f32; 3],
    /// The colour behind everything.
    pub background: [f32; 3],
    /// The fog's colour and a factor on its density.
    pub fog_colour: [f32; 3],
    pub fog_density: f32,
    /// How dark the shadows are (0: none, 1: the direct light gone; the
    /// game's table has 0.9).
    pub shadow: f32,
    /// How soft the shadows are, 0 to 1: above 0.5 the shadow map's wider
    /// Gaussian filter (hook W17's), else the game's 2 x 2.
    pub shadow_softness: f32,
}

/// Hook W35d: a weather, as factors on the hour's light. Blended linearly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    /// Factors on the sun's and the sky's light.
    pub sun: f32,
    pub sky: f32,
    /// A colour the light, the sky and the fog are drawn towards, and how
    /// far (0 to 1).
    pub tint: [f32; 3],
    pub tint_amount: f32,
    /// Factors on the fog's and the mist's density.
    pub fog: f32,
    pub mist: f32,
    /// A factor on the shadows' darkness.
    pub shadow: f32,
    /// The clouds' cover (0 to 1) and a factor on their wind.
    pub clouds: f32,
    pub wind: f32,
}

impl Weather {
    pub const CLEAR: Weather = Weather {
        sun: 1.0,
        sky: 1.0,
        tint: [0.5, 0.5, 0.5],
        tint_amount: 0.0,
        fog: 1.0,
        mist: 1.0,
        shadow: 1.0,
        clouds: 0.0,
        wind: 1.0,
    };
    pub const MIST: Weather = Weather {
        sun: 0.75,
        sky: 1.05,
        tint: [0.78, 0.8, 0.82],
        tint_amount: 0.25,
        fog: 2.5,
        mist: 1.8,
        shadow: 0.6,
        clouds: 0.0,
        wind: 0.5,
    };
    pub const OVERCAST: Weather = Weather {
        sun: 0.35,
        sky: 1.1,
        tint: [0.62, 0.64, 0.68],
        tint_amount: 0.35,
        fog: 1.4,
        mist: 1.0,
        shadow: 0.3,
        clouds: 0.85,
        wind: 1.0,
    };
    pub const STORM: Weather = Weather {
        sun: 1.15,
        sky: 0.6,
        tint: [0.32, 0.36, 0.44],
        tint_amount: 0.45,
        fog: 1.6,
        mist: 0.6,
        shadow: 1.0,
        clouds: 0.6,
        wind: 3.0,
    };

    /// The weather `t` of the way from `self` to `other`.
    pub fn mix(&self, other: &Weather, t: f32) -> Weather {
        // The ends exactly, so a finished change is the weather itself.
        if t >= 1.0 {
            return *other;
        } else if t <= 0.0 {
            return *self;
        }
        let m = |a: f32, b: f32| a + (b - a) * t;
        Weather {
            sun: m(self.sun, other.sun),
            sky: m(self.sky, other.sky),
            tint: [0, 1, 2].map(|i| m(self.tint[i], other.tint[i])),
            tint_amount: m(self.tint_amount, other.tint_amount),
            fog: m(self.fog, other.fog),
            mist: m(self.mist, other.mist),
            shadow: m(self.shadow, other.shadow),
            clouds: m(self.clouds, other.clouds),
            wind: m(self.wind, other.wind),
        }
    }
}

impl Default for Weather {
    fn default() -> Self {
        Weather::CLEAR
    }
}

/// Hook W35d: the weather a project sets and the changes it schedules.
/// The resource [`AirWeather`] holds the weather now; a project's system may
/// set it at any time (it then goes there over `change_hours`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeatherPlan {
    /// The weather at the start.
    pub start: Weather,
    /// Changes on the environment clock (hours since the game's start hour,
    /// not wrapped): from each entry's hour on, its weather.
    pub schedule: Vec<(f32, Weather)>,
    /// How many clock hours a change takes (0: at once).
    pub change_hours: f32,
}

impl WeatherPlan {
    /// The weather at clock hour `clock` (not wrapped): the last scheduled
    /// entry at or before it, blended in from the one before over
    /// `change_hours`.
    pub fn at(&self, clock: f32) -> Weather {
        let mut before = self.start;
        let mut now = self.start;
        let mut since = f32::INFINITY;
        let mut entries = self.schedule.clone();
        entries.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (hour, weather) in entries {
            if hour <= clock {
                before = now;
                now = weather;
                since = clock - hour;
            }
        }
        if self.change_hours <= 0.0 || since.is_infinite() {
            return now;
        }
        before.mix(&now, since / self.change_hours)
    }
}

/// Hook W35d: the weather now, a resource while a project's air is on. A
/// project's system may set `target`; the drawn weather goes there over the
/// plan's `change_hours` of the clock.
#[derive(bevy::prelude::Resource, Debug, Clone, Copy, PartialEq)]
pub struct AirWeather {
    /// The weather drawn.
    pub now: Weather,
    /// Where it goes; none: the plan's schedule.
    pub target: Option<Weather>,
}

/// Hook W35e: shadows of clouds moving over the land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloudShadows {
    /// How much of the sky they cover (0 to 1); the weather's `clouds`
    /// takes its place when larger.
    pub cover: f32,
    /// How much of the sun's light they take (0 to 1).
    pub strength: f32,
    /// The size of a cloud (world units).
    pub size: f32,
    /// How high they drift (world units; their shadow falls along the sun).
    pub height: f32,
    /// Their wind (world units per second of game time, x and z).
    pub wind: [f32; 2],
}

/// Hook W35f: lights at night.
#[derive(Debug, Clone, PartialEq)]
pub struct NightLights {
    /// Lights a project marks on its building types' models.
    pub marks: Vec<LightMark>,
    /// The light at the door of a working building of a type with no mark.
    /// None: no door lights.
    pub doors: Option<LightLook>,
    /// The bloom's strength (0: none; Bevy's bloom, 0.15 a soft glow).
    pub bloom: f32,
    /// How dark it must be before they shine fully (the night amount, 0 at
    /// noon of the game's table, 1 at its darkest); they fade in over the
    /// quarter before. 0 shines by day too.
    pub from_dark: f32,
}

/// Hook W35f: a light on a building type's model.
#[derive(Debug, Clone, PartialEq)]
pub struct LightMark {
    /// The building type by its name in the rules (`Woodcutter`, a
    /// project type's own).
    pub building: String,
    /// Where on the model (model units, the door towards -z, before the
    /// building's turn).
    pub at: [f32; 3],
    pub look: LightLook,
}

/// Hook W35f: how a light shines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightLook {
    /// Its colour (0 to 1) and strength (1: the ground next to it lit as by
    /// the noon sun).
    pub colour: [f32; 3],
    pub strength: f32,
    /// How far it reaches (world units).
    pub radius: f32,
    /// How much it flickers (0: steady; 1: a fire).
    pub flicker: f32,
}

/// Hook W35g: the quality of the dear parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AirQuality {
    Low,
    #[default]
    Medium,
    High,
}

impl AirQuality {
    /// The mist's steps along a view ray.
    pub fn mist_steps(self) -> u32 {
        match self {
            AirQuality::Low => 6,
            AirQuality::Medium => 12,
            AirQuality::High => 24,
        }
    }

    /// The shafts' steps (Bevy's volumetric fog, default 64).
    pub fn shaft_steps(self) -> u32 {
        match self {
            AirQuality::Low => 16,
            AirQuality::Medium => 32,
            AirQuality::High => 64,
        }
    }

    /// The most lights drawn (the nearest to the view's middle).
    pub fn max_lights(self) -> usize {
        match self {
            AirQuality::Low => 16,
            AirQuality::Medium => 32,
            AirQuality::High => 64,
        }
    }
}

/// Hook W35d: the project's hours at `hour` (0 to 24): the two entries
/// around it blended linearly (across midnight from the last to the
/// first), the heading the shorter way. None for no hours.
pub fn hour_at(hours: &[AirHour], hour: f32) -> Option<AirHour> {
    let mut entries = hours.to_vec();
    entries.sort_by(|a, b| a.hour.total_cmp(&b.hour));
    let last = *entries.last()?;
    let hour = hour.rem_euclid(24.0);
    let (a, b) = match entries.iter().rposition(|e| e.hour <= hour) {
        Some(i) => (entries[i], *entries.get(i + 1).unwrap_or(&entries[0])),
        None => (last, entries[0]),
    };
    let span = (b.hour - a.hour).rem_euclid(24.0);
    let t = if span == 0.0 {
        0.0
    } else {
        ((hour - a.hour).rem_euclid(24.0) / span).clamp(0.0, 1.0)
    };
    let m = |x: f32, y: f32| x + (y - x) * t;
    let rgb = |x: [f32; 3], y: [f32; 3]| [0, 1, 2].map(|i| m(x[i], y[i]));
    let turn = (b.sun_heading - a.sun_heading + 540.0).rem_euclid(360.0) - 180.0;
    Some(AirHour {
        hour,
        sun_elevation: m(a.sun_elevation, b.sun_elevation),
        sun_heading: a.sun_heading + turn * t,
        sun_colour: rgb(a.sun_colour, b.sun_colour),
        sun_strength: m(a.sun_strength, b.sun_strength),
        sky: rgb(a.sky, b.sky),
        background: rgb(a.background, b.background),
        fog_colour: rgb(a.fog_colour, b.fog_colour),
        fog_density: m(a.fog_density, b.fog_density),
        shadow: m(a.shadow, b.shadow),
        shadow_softness: m(a.shadow_softness, b.shadow_softness),
    })
}

/// Hook W35d: the light of the game's table (`light`) as an hour of a
/// project's, so the weather and the fog apply to it alike.
pub fn hour_of(light: &DayLight, fog_colour: [f32; 3]) -> AirHour {
    AirHour {
        hour: 0.0,
        sun_elevation: light.elevation,
        sun_heading: light.heading,
        sun_colour: light.color,
        sun_strength: 1.0,
        sky: light.ambient,
        background: light.background,
        fog_colour,
        fog_density: 1.0,
        shadow: light.shadow_intensity,
        shadow_softness: 0.0,
    }
}

/// Hook W35d: what the air draws in one frame: the light the materials get
/// (in place of the day table's), and the fog's and weather's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirNow {
    pub light: DayLight,
    pub fog_colour: [f32; 3],
    pub fog_density: f32,
    pub mist: f32,
    pub clouds: f32,
    pub wind: f32,
    pub soft_shadows: bool,
}

/// Hook W35d: an hour under a weather: the light the materials take and
/// the fog's and mist's factors. `base` keeps the parts of the game's light
/// an hour does not carry (the sky cap's entries).
pub fn under_weather(hour: &AirHour, weather: &Weather, base: &DayLight) -> AirNow {
    let tint = |c: [f32; 3], k: f32| {
        [0, 1, 2].map(|i| (c[i] + (weather.tint[i] - c[i]) * weather.tint_amount) * k)
    };
    let light = DayLight {
        elevation: hour.sun_elevation,
        heading: hour.sun_heading,
        ambient: tint(hour.sky, weather.sky),
        color: tint(hour.sun_colour, hour.sun_strength * weather.sun),
        background: tint(hour.background, 1.0),
        shadow_intensity: (hour.shadow * weather.shadow).clamp(0.0, 1.0),
        ..*base
    };
    AirNow {
        light,
        fog_colour: tint(hour.fog_colour, 1.0),
        fog_density: hour.fog_density * weather.fog,
        mist: weather.mist,
        clouds: weather.clouds,
        wind: weather.wind,
        soft_shadows: hour.shadow_softness > 0.5,
    }
}

/// Hook W35f: how much of the night it is, 0 at noon of the game's table
/// to 1 at its darkest, from the light's and the sky's luminances (as the
/// object shader's `night_amount` for a project's buildings, W30b).
pub fn night_amount(light: &DayLight) -> f32 {
    const NIGHT_DAY: f32 = 1.4377;
    const NIGHT_DARK: f32 = 0.5993;
    let lum = world3d::luminance(light.color) + world3d::luminance(light.ambient);
    ((NIGHT_DAY - lum) / (NIGHT_DAY - NIGHT_DARK)).clamp(0.0, 1.0)
}

/// Hook W35f: how strongly the lights shine at night amount `night`: full
/// from `from_dark` on, fading in over the quarter of the night amount
/// before it.
pub fn lights_on(night: f32, from_dark: f32) -> f32 {
    ((night - (from_dark - 0.25)) / 0.25).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hour(h: f32, elevation: f32, heading: f32, c: f32) -> AirHour {
        AirHour {
            hour: h,
            sun_elevation: elevation,
            sun_heading: heading,
            sun_colour: [c; 3],
            sun_strength: 1.0,
            sky: [c * 0.5; 3],
            background: [c; 3],
            fog_colour: [c; 3],
            fog_density: c,
            shadow: 0.9,
            shadow_softness: 0.0,
        }
    }

    #[test]
    fn hours_blend_between_entries() {
        // spec: none (hook W35d: a project's hours, blended linearly, across midnight, the heading the shorter way)
        let hours = [hour(6.0, 10.0, 350.0, 0.2), hour(12.0, 50.0, 10.0, 1.0)];
        let at = hour_at(&hours, 9.0).unwrap();
        assert_eq!(at.sun_elevation, 30.0);
        assert_eq!(at.sun_heading, 360.0);
        assert!((at.fog_density - 0.6).abs() < 1e-6);
        // Across midnight: 12 -> 6 over 18 hours; at 21 half way.
        let night = hour_at(&hours, 21.0).unwrap();
        assert_eq!(night.sun_elevation, 30.0);
        assert!(hour_at(&[], 3.0).is_none());
        assert_eq!(hour_at(&hours[..1], 17.0).unwrap().sun_elevation, 10.0);
    }

    #[test]
    fn weather_follows_its_schedule() {
        // spec: none (hook W35d: the weather set and scheduled, blended in over the change hours)
        let plan = WeatherPlan {
            start: Weather::CLEAR,
            schedule: vec![(14.0, Weather::STORM), (20.0, Weather::OVERCAST)],
            change_hours: 2.0,
        };
        assert_eq!(plan.at(13.0), Weather::CLEAR);
        assert_eq!(plan.at(15.0), Weather::CLEAR.mix(&Weather::STORM, 0.5));
        assert_eq!(plan.at(16.5), Weather::STORM);
        assert_eq!(plan.at(30.0), Weather::OVERCAST);
        let sudden = WeatherPlan {
            change_hours: 0.0,
            ..plan
        };
        assert_eq!(sudden.at(14.0), Weather::STORM);
    }

    #[test]
    fn weather_reaches_the_light() {
        // spec: none (hook W35d: the hour's sun, sky, background, fog and shadows reach the materials' light under the weather)
        let h = AirHour {
            hour: 8.0,
            sun_elevation: 12.0,
            sun_heading: 80.0,
            sun_colour: [1.0, 0.8, 0.5],
            sun_strength: 1.2,
            sky: [0.3, 0.3, 0.4],
            background: [0.5, 0.4, 0.3],
            fog_colour: [0.9, 0.7, 0.5],
            fog_density: 2.0,
            shadow: 0.8,
            shadow_softness: 0.7,
        };
        let clear = under_weather(&h, &Weather::CLEAR, &DayLight::XML);
        assert_eq!(clear.light.elevation, 12.0);
        assert_eq!(clear.light.heading, 80.0);
        assert_eq!(clear.light.color, [1.0, 0.8, 0.5].map(|c: f32| c * 1.2));
        assert_eq!(clear.light.ambient, [0.3, 0.3, 0.4]);
        assert_eq!(clear.light.background, [0.5, 0.4, 0.3]);
        assert_eq!(clear.light.shadow_intensity, 0.8);
        assert_eq!(clear.fog_colour, [0.9, 0.7, 0.5]);
        assert_eq!(clear.fog_density, 2.0);
        assert!(clear.soft_shadows);
        let storm = under_weather(&h, &Weather::STORM, &DayLight::XML);
        assert!(storm.light.ambient[0] < clear.light.ambient[0]);
        assert!(storm.fog_density > clear.fog_density);
        assert_eq!(storm.clouds, Weather::STORM.clouds);
        // The game's own light, taken as an hour, is unchanged by clear weather.
        let game = under_weather(
            &hour_of(&DayLight::XML, [0.5; 3]),
            &Weather::CLEAR,
            &DayLight::XML,
        );
        assert_eq!(game.light, DayLight::XML);
    }

    #[test]
    fn lights_shine_at_night() {
        // spec: none (hook W35f: the lights fade in past `from_dark` of the night amount)
        assert_eq!(night_amount(&DayLight::XML), 0.0);
        let dark = DayLight {
            color: [0.1; 3],
            ambient: [0.2; 3],
            ..DayLight::XML
        };
        assert_eq!(night_amount(&dark), 1.0);
        assert_eq!(lights_on(0.0, 0.5), 0.0);
        assert_eq!(lights_on(0.5, 0.5), 1.0);
        assert!((lights_on(0.375, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(lights_on(0.0, 0.0), 1.0);
    }

    #[test]
    fn the_default_has_no_air() {
        // spec: none (hook W35: off by default; nothing of the air is in the default render options)
        assert!(super::super::RenderOptions::default().air.is_none());
        let air = Air::default();
        assert!(air.fog.is_none() && air.mist.is_none() && air.shafts.is_none());
        assert!(air.hours.is_empty() && air.clouds.is_none() && air.lights.is_none());
        assert_eq!(air.weather.at(100.0), Weather::CLEAR);
    }

    #[test]
    fn a_save_holds_none_of_it() {
        // spec: none (hook W35: drawing only: the saves' mark is the same with the air on, and the air's code makes no command and touches no snapshot)
        let on = super::super::Extensions {
            render: super::super::RenderOptions {
                air: Some(crate::render::air_presets::setting("storm").unwrap()),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(
            s2_ai::save::SaveMark::of(on.project_name.as_deref(), &on.rules_overlays).is_empty()
        );
        for source in [
            include_str!("air.rs"),
            include_str!("../render/air.rs"),
            include_str!("../render/air_presets.rs"),
        ] {
            // The code above its tests.
            let code = source.split("#[cfg(test)]").next().unwrap_or("");
            for word in [
                "s2_sim::Command",
                "Command::",
                "snap::",
                "save::",
                "World::step",
            ] {
                assert!(!code.contains(word), "{word}");
            }
        }
    }
}
