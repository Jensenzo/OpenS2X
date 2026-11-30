// Hook W35: the air (`render/air.rs`, `extend/air.rs`; off by default, and
// then this pass does not run). One pass over the map camera's picture
// after the 3D passes and Bevy's volumetric fog (the sun's shafts, W35c),
// before the bloom, on the stored colour values (GFX-VIEW-2.6 c1). From the
// main depth it finds each pixel's world point (Bevy's frame) and adds, in
// this order: the cloud shadows (W35e), the lights at night (W35f), the
// mist (W35b) and the fog (W35a).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

const MAX_LIGHTS: u32 = 64u;

struct AirParams {
    view_from_clip: mat4x4<f32>,
    world_from_view: mat4x4<f32>,
    // x, y, z: fog, mist, clouds on; w: the lights' count.
    flags: vec4<f32>,
    // rgb the fog's colour, a its density per unit.
    fog_colour: vec4<f32>,
    // start, height, falloff, sun glow.
    fog_shape: vec4<f32>,
    // Toward the sun, w its share of the light.
    sun: vec4<f32>,
    // rgb the sun's colour, a the sky's luminance.
    sun_colour: vec4<f32>,
    // rgb the mist's lit colour, a its density.
    mist_colour: vec4<f32>,
    // depth, wisps, steps, the highest top.
    mist_shape: vec4<f32>,
    // The drift's offset (x, z), the texel size, the time.
    mist_drift: vec4<f32>,
    // The first texel's x and z, the grid's width and height.
    mist_grid: vec4<f32>,
    // cover, strength, 1 / size, height.
    clouds: vec4<f32>,
    // The wind's offset (x, z), the lights' strength, the scene's light.
    clouds_wind: vec4<f32>,
    // Per light: place and radius, then colour times strength.
    lights: array<vec4<f32>, 128>,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@if(MULTISAMPLED) @group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var mist_top: texture_2d<f32>;
@group(0) @binding(3) var<uniform> air: AirParams;

fn depth_at(p: vec2<i32>) -> f32 {
    return textureLoad(depth, p, 0);
}

// The world point of a pixel at a depth (reverse z: 0 is infinitely far).
fn world_at(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let v = air.view_from_clip * ndc;
    let w = air.world_from_view * vec4<f32>(v.xyz / v.w, 1.0);
    return w.xyz;
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * value_noise(q);
        q = q * 2.03 + vec2<f32>(17.1, 9.7);
        a *= 0.5;
    }
    return s / 0.9375;
}

// W35b: the mist's top at a world point (bilinear over the grid).
fn mist_top_at(x: f32, z: f32) -> f32 {
    let size = vec2<i32>(air.mist_grid.zw);
    // The grid's rows run towards -z (Bevy's frame).
    let g = vec2<f32>(x - air.mist_grid.x, air.mist_grid.y - z) / air.mist_drift.z;
    let i = vec2<i32>(floor(g));
    let f = fract(g);
    let lo = vec2<i32>(0);
    let hi = size - vec2<i32>(1);
    let a = textureLoad(mist_top, clamp(i, lo, hi), 0).r;
    let b = textureLoad(mist_top, clamp(i + vec2<i32>(1, 0), lo, hi), 0).r;
    let c = textureLoad(mist_top, clamp(i + vec2<i32>(0, 1), lo, hi), 0).r;
    let d = textureLoad(mist_top, clamp(i + vec2<i32>(1, 1), lo, hi), 0).r;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.position.xy);
    var colour = textureLoad(screen, p, 0).rgb;
    let d = depth_at(p);
    let sky = d <= 0.0;
    let camera = air.world_from_view[3].xyz;
    // The point drawn; the sky's at the far plane's distance.
    let far = world_at(in.uv, 1.0);
    let dir = normalize(far - camera);
    var point = camera + dir * 500.0;
    if !sky {
        point = world_at(in.uv, d);
    }
    let dist = distance(point, camera);
    // A surface normal from the neighbouring points (for the lights).
    let n_raw = cross(dpdy(point), dpdx(point));
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    if dot(n_raw, n_raw) > 1e-12 {
        normal = normalize(n_raw);
    }
    if dot(normal, camera - point) < 0.0 {
        normal = -normal;
    }

    // W35e: the cloud shadows, along the sun from the clouds' height; they
    // take the sun's share of the light.
    if air.flags.z > 0.5 && !sky {
        let up = max(air.sun.y, 0.15);
        let at = point.xz + air.sun.xz / up * (air.clouds.w - point.y) + air.clouds_wind.xy;
        let n = fbm(at * air.clouds.z);
        let cover = air.clouds.x;
        let shade = smoothstep(1.0 - cover - 0.12, 1.0 - cover + 0.12, n);
        colour *= 1.0 - air.clouds.y * shade * air.sun.w;
    }

    // W35f: the lights at night on the ground and the houses, and their
    // halo along the view ray.
    let count = u32(air.flags.w);
    var halo = vec3<f32>(0.0);
    if count > 0u {
        let albedo = colour / max(air.clouds_wind.w, 0.2);
        var lit = vec3<f32>(0.0);
        for (var i = 0u; i < min(count, MAX_LIGHTS); i++) {
            let at = air.lights[2u * i];
            let c = air.lights[2u * i + 1u].rgb * air.clouds_wind.z;
            let l = at.xyz - point;
            let r2 = dot(l, l);
            let reach = at.w * at.w;
            if !sky && r2 < reach {
                let k = 1.0 - r2 / reach;
                let lambert = saturate(dot(normal, l * inverseSqrt(max(r2, 1e-4)))) * 0.8 + 0.2;
                lit += c * k * k * lambert;
            }
            // The halo where the ray passes the light in front of the point.
            let t = dot(at.xyz - camera, dir);
            if t > 0.0 && t < dist + 0.3 {
                let off = distance(camera + dir * t, at.xyz);
                let size = 0.06 * at.w;
                halo += c * 0.9 * exp(-off * off / (size * size));
            }
        }
        colour += albedo * lit;
    }

    // W35b: the mist, a ray march below its highest top.
    if air.flags.y > 0.5 {
        let ceiling = air.mist_shape.w;
        var t0 = 0.0;
        var t1 = dist;
        if camera.y > ceiling {
            if dir.y < 0.0 {
                t0 = (camera.y - ceiling) / -dir.y;
            } else {
                t0 = t1;
            }
        } else if dir.y > 0.0 {
            t1 = min(t1, (ceiling - camera.y) / dir.y);
        }
        t1 = min(t1, 400.0);
        if t1 > t0 {
            let steps = max(air.mist_shape.z, 1.0);
            let step = (t1 - t0) / steps;
            // Interleaved gradient noise hides the steps.
            let jitter = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
            var tau = 0.0;
            let depth_soft = max(air.mist_shape.x * 0.6, 0.05);
            for (var s = 0.0; s < steps; s += 1.0) {
                let q = camera + dir * (t0 + (s + jitter) * step);
                let top = mist_top_at(q.x, q.z);
                let k = saturate((top - q.y) / depth_soft);
                let w = fbm(q.xz * 0.12 + air.mist_drift.xy * 0.12 + vec2<f32>(q.y * 0.3, 0.0));
                let wisp = mix(1.0, saturate(w * 2.0 - 0.3), air.mist_shape.y);
                tau += air.mist_colour.a * k * wisp * step;
            }
            let through = exp(-tau);
            colour = colour * through + air.mist_colour.rgb * (1.0 - through);
            halo *= mix(1.0, through, 0.5);
        }
    }

    // W35a: the fog by distance and height, in closed form along the ray.
    if air.flags.x > 0.5 {
        let start = air.fog_shape.x;
        let h = air.fog_shape.y;
        let b = air.fog_shape.z;
        let run = max(dist - start, 0.0);
        let y0 = max(camera.y + dir.y * min(start, dist) - h, 0.0);
        let y1 = max(point.y - h, 0.0);
        var amount = air.fog_colour.a * run;
        if b > 0.0 {
            let dy = y1 - y0;
            if abs(dy) > 1e-3 {
                amount *= (exp(-b * y0) - exp(-b * y1)) / (b * dy);
            } else {
                amount *= exp(-b * y0);
            }
        }
        let through = exp(-amount);
        let glow = air.fog_shape.w * pow(saturate(dot(dir, air.sun.xyz)), 6.0);
        let fog = mix(air.fog_colour.rgb, air.sun_colour.rgb, glow);
        colour = colour * through + fog * (1.0 - through);
        halo *= mix(1.0, through, 0.6);
    }

    return vec4<f32>(colour + halo, 1.0);
}
