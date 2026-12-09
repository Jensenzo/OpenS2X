//! The terrain and water materials and their shaders' parameters (GFX-VIEW-2.4, GFX-WATER-4).

use crate::extend::{self, drawing, Surface};
use crate::files;
use crate::render::textures;
use bevy::asset::{uuid_handle, RenderAssetUsages};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension, VertexFormat,
};
use bevy::shader::{Shader, ShaderRef};

pub(crate) const TERRAIN_SHADER: Handle<Shader> =
    uuid_handle!("6c0f5a52-35c4-4b4e-9a3c-6f8a1d0e2b71");
pub(crate) const WATER_SHADER: Handle<Shader> =
    uuid_handle!("0d3b8f7e-9a14-4c55-8e21-4b7c9e6a3f02");
/// The terrain's depth and normal prepass.
pub(crate) const TERRAIN_PREPASS_SHADER: Handle<Shader> =
    uuid_handle!("8e2a6c1d-5b3f-4a97-b0d4-7f19c2e85a36");

/// The depth haze of a terrain vertex (GFX-WATER-2.2).
pub(crate) const ATTRIBUTE_HAZE: MeshVertexAttribute =
    MeshVertexAttribute::new("Haze", 0x5332_4841_5a45, VertexFormat::Float32x4);

/// Layers of the terrain's array textures; GFX-PAT-4 lists 73 patterns, a
/// map uses far fewer.
pub(crate) const MAX_LAYERS: usize = 64;
/// Texels per side of a layer of the colour array.
pub(crate) const COLOR_SIZE: u32 = 512;
/// GFX-VIEW-2.4b: the normal maps lie at their own size: one array per size
/// (the shipped pattern maps are 128, 256, 512 and 1024 square). A map of
/// another size goes to the smallest array it fits (the largest if none),
/// resampled.
pub(crate) const NORMAL_SIZES: [u32; 4] = [128, 256, 512, 1024];

/// The normal array a `width` x `height` map goes to (GFX-VIEW-2.4b).
pub(crate) fn normal_class(width: u32, height: u32) -> usize {
    let side = width.max(height);
    NORMAL_SIZES
        .iter()
        .position(|&s| s >= side)
        .unwrap_or(NORMAL_SIZES.len() - 1)
}

/// GFX-VIEW-2.4 inputs of the terrain shader, laid out as `terrain.wesl`
/// reads them.
#[derive(Debug, Clone, Copy, ShaderType)]
pub struct TerrainParams {
    pub(crate) layers: [Vec4; MAX_LAYERS],
    /// Per layer: render type, priority (GFX-PAT-5.1), mask set (5.4), and
    /// where its normal map lies (GFX-VIEW-2.4b: array << 8 | layer).
    pub(crate) kinds: [UVec4; MAX_LAYERS],
    /// GFX-VIEW-2.4a: per layer the highlight's intensity (x) and power (y).
    pub(crate) specular: [Vec4; MAX_LAYERS],
    pub(crate) lattice: Vec4,
    pub(crate) world_rect: Vec4,
    pub(crate) light_dir: Vec4,
    pub(crate) light_color: Vec4,
    pub(crate) ambient: Vec4,
    /// GFX-WATER-2.5: x 1 while the caustics pass is drawn.
    pub(crate) caustics: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TerrainMaterial {
    #[uniform(0)]
    pub(crate) params: TerrainParams,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    pub(crate) colors: Handle<Image>,
    /// GFX-VIEW-2.4b: the normal maps, one array per size of
    /// [`NORMAL_SIZES`]; a layer's `kinds.w` names its array (bits 8 and up)
    /// and its layer there (bits 0 to 7). All share the sampler of the first.
    #[texture(3, dimension = "2d_array")]
    #[sampler(4)]
    pub(crate) normals: Handle<Image>,
    #[texture(12, dimension = "2d_array")]
    pub(crate) normals_256: Handle<Image>,
    #[texture(13, dimension = "2d_array")]
    pub(crate) normals_512: Handle<Image>,
    #[texture(14, dimension = "2d_array")]
    pub(crate) normals_1024: Handle<Image>,
    #[texture(5, sample_type = "u_int")]
    pub(crate) fields: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    pub(crate) world: Handle<Image>,
    /// The transition masks, one layer per set (GFX-PAT-5.3, 5.4).
    #[texture(8, dimension = "2d_array")]
    #[sampler(9)]
    pub(crate) masks: Handle<Image>,
    /// The caustics strip (GFX-WATER-2.5).
    #[texture(10)]
    #[sampler(11)]
    pub(crate) caustics: Handle<Image>,
    /// The scene's buffer (`models3d::scene_light`), which carries a
    /// project's values after the light (`extend::SceneValues`); the game's
    /// shader does not read it.
    #[storage(15, read_only)]
    pub(crate) scene: Handle<bevy::render::storage::ShaderBuffer>,
}

/// The transition mask sets in the order of `graphics.xml`'s `<Transitions>`
/// (GFX-PAT-5.4).
pub(crate) const TRANSITIONS: [&str; 7] = [
    "data/map/transitions/transition00.dds",
    "data/map/transitions/transition01.dds",
    "data/map/transitions/transition02.dds",
    "data/map/transitions/transitionC.dds",
    "data/map/transitions/transitionB.dds",
    "data/map/transitions/transitionA.dds",
    "data/map/transitions/transition03.dds",
];
/// Texels of a mask layer: two square cells side by side.
pub(crate) const MASK_HEIGHT: u32 = 128;

/// The transition masks as an array of 256 x 128 layers, clamped at the
/// edges; a missing file is an opaque layer of neutral brightness.
pub(crate) fn mask_image(root: Option<&std::path::Path>) -> Image {
    let (w, h) = (MASK_HEIGHT * 2, MASK_HEIGHT);
    let mut data = Vec::new();
    for file in TRANSITIONS {
        let texture = root
            .and_then(|root| extend::find(root, file).ok())
            .and_then(|path| {
                let bytes = files::read(&path).ok()?;
                s2_assets::dds::load(&path.to_string_lossy(), &bytes)
                    .map_err(|e| eprintln!("{file}: {e}"))
                    .ok()
            });
        match texture {
            Some(t) => data.extend(textures::resample_2d(&t, w, h)),
            None => data.extend([128, 128, 128, 255].repeat((w * h) as usize)),
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: TRANSITIONS.len() as u32,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

impl Material for TerrainMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Handle(TERRAIN_SHADER)
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(TERRAIN_SHADER)
    }
    /// The depth and normal prepass of a map camera a project has given one
    /// (no camera of the game's has a prepass, so it is never drawn there).
    fn enable_prepass() -> bool {
        true
    }
    fn prepass_vertex_shader() -> ShaderRef {
        ShaderRef::Handle(TERRAIN_PREPASS_SHADER)
    }
    fn prepass_fragment_shader() -> ShaderRef {
        ShaderRef::Handle(TERRAIN_PREPASS_SHADER)
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            ATTRIBUTE_HAZE.at_shader_location(2),
            // GFX-VIEW-2.1a (b): the vertex's decoded tangent bytes.
            Mesh::ATTRIBUTE_TANGENT.at_shader_location(3),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        // GFX-WATER-2.6a 3: the shader culls back faces itself, reversed in
        // the mirror view.
        descriptor.primitive.cull_mode = None;
        drawing::specialized(Surface::Terrain, &TERRAIN_SHADER, descriptor);
        Ok(())
    }
}

/// GFX-WATER-4, 5 inputs of the water shader, as `water.wesl` reads them.
#[derive(Debug, Clone, Copy, ShaderType)]
pub struct WaterParams {
    pub(crate) water_color: Vec4,
    pub(crate) wave_color: Vec4,
    pub(crate) opacity: Vec4,
    pub(crate) rotation: Vec4,
    pub(crate) drift: Vec4,
    pub(crate) world_rect: Vec4,
    pub(crate) light_dir: Vec4,
    pub(crate) light_color: Vec4,
    pub(crate) ambient: Vec4,
    pub(crate) mirror: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct WaterMaterial {
    #[uniform(0)]
    pub(crate) params: WaterParams,
    #[texture(1)]
    #[sampler(2)]
    pub(crate) wave0: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub(crate) wave1: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    pub(crate) world: Handle<Image>,
    /// The mirror image (`mirror.rs`), or a 1 x 1 stand-in while the mirror is
    /// off (GFX-WATER-2.6).
    #[texture(7)]
    #[sampler(8)]
    pub(crate) mirror: Handle<Image>,
    /// The scene's buffer, as the terrain's: for a project's shader.
    #[storage(9, read_only)]
    pub(crate) scene: Handle<bevy::render::storage::ShaderBuffer>,
}

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Handle(WATER_SHADER)
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(WATER_SHADER)
    }
    // GFX-WATER-4.1: alpha blending, depth tested, not written.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        drawing::specialized(Surface::Water, &WATER_SHADER, descriptor);
        Ok(())
    }
}

/// The `Default` water style, the only one the release maps use, and the global
/// wave settings of `graphics.xml` (GFX-WATER-5.2, GFX-WATER-4.2).
pub(crate) const WATER_COLOR: [f32; 3] = [0.3, 0.55, 0.7];
pub(crate) const WAVE_COLOR: [f32; 3] = [0.92, 0.97, 1.0];
pub(crate) const OPACITY: [f32; 2] = [0.85, 0.94];
pub(crate) const WAVE_ROTATION: [f32; 2] = [206.0, 145.0];
pub(crate) const WAVE_DRIFT: [f32; 2] = [0.015, 0.017];
/// The `Default` style's reflection factor and noise (GFX-WATER-5.2).
pub(crate) const REFLECTION_FACTOR: f32 = 0.8;
pub(crate) const REFLECTION_NOISE: [f32; 2] = [1.2, 1.2];
pub(crate) const WAVE_MAPS: [&str; 2] = [
    "data/map/textures/WaveBump1.dds",
    "data/map/textures/WaveBump2.dds",
];

#[cfg(test)]
mod tests {
    /// The field names of `struct NAME { ... }` in `source`, in order
    /// (Rust or WGSL; comments and attributes skipped).
    fn fields(source: &str, name: &str) -> Vec<String> {
        let start = source
            .find(&format!("struct {name} {{"))
            .unwrap_or_else(|| panic!("struct {name}"));
        let body = &source[start..];
        let body = &body[body.find('{').unwrap() + 1..body.find('}').unwrap()];
        body.lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("//") && !l.starts_with('#') && l.contains(':'))
            .map(|l| {
                let l = l
                    .trim_start_matches("pub(crate) ")
                    .trim_start_matches("pub ");
                l[..l.find(':').unwrap()].trim().to_string()
            })
            .collect()
    }

    // The terrain material's uniform is laid out by the Rust struct; the
    // shader must list the same fields in the same order, or it reads them
    // from the wrong bytes (the terrain was not drawn at all with the type-3
    // highlight's array placed differently, GFX-VIEW-2.4a).
    // spec: none (the shader's interface)
    #[test]
    fn uniform_fields_match_the_shaders() {
        let rust = fields(include_str!("materials.rs"), "TerrainParams");
        let wgsl = fields(include_str!("../shaders/terrain.wesl"), "TerrainParams");
        assert_eq!(rust, wgsl);
        assert!(rust.contains(&"specular".to_string()));
        let rust = fields(include_str!("materials.rs"), "WaterParams");
        let wgsl = fields(include_str!("../shaders/water.wesl"), "WaterParams");
        assert_eq!(rust, wgsl);
        let rust = fields(include_str!("../models3d/mod.rs"), "ObjectParams");
        for shader in [
            include_str!("../shaders/object.wesl"),
            include_str!("../shaders/object_shadow.wesl"),
        ] {
            assert_eq!(rust, fields(shader, "ObjectParams"));
        }
    }

    // GFX-OBJ-2.1 (GFX-OBJ T31): the house pass (a house, not its site's frame
    // pass, which marks itself with extra.w = 1 + f) lights the normal turned
    // by its bone matrix only, not by the building's heading; every other
    // family and the frame pass light the world normal.
    // spec: GFX-OBJ-2.1
    #[test]
    fn the_house_pass_lights_the_models_own_normal() {
        let src = include_str!("../shaders/object.wesl");
        let vertex = &src[src.find("fn vertex").unwrap()..src.find("fn shadow_at").unwrap()];
        assert!(vertex.contains("out.light_normal = out.normal;"));
        assert!(vertex.contains("if f == HOUSE && params.extra.w < 1.0 {"));
        assert!(vertex.contains("out.light_normal = normal;"));
        let fragment = &src[src.find("fn fragment").unwrap()..];
        assert!(fragment.contains("let lambert = saturate(dot(ln, to_light));"));
        // The shadow still looks up with the world normal, at the pixel's
        // own place for the original's families.
        assert!(fragment.contains("var shadow_point = in.world_position;"));
        assert!(fragment.contains("shadow_at(shadow_point, n, in.clip)"));
    }

    // A replaced model (the stripes on a project model's flat faces edge-on to
    // the sun, shadow acne): only a project model's face looks up the shadow
    // map 1.5 texels of its cascade out along its own normal; every family of
    // the original's at its own place.
    // spec: GFX-VIEW-2.5
    #[test]
    fn a_project_models_face_is_tested_off_its_plane() {
        let src = include_str!("../shaders/object.wesl");
        let fragment = &src[src.find("fn fragment").unwrap()..];
        assert!(fragment.contains(
            "if f == REPLACED || f == REPLACED_TREE || f == REPLACED_OBJECT || f == REPLACED_FIGURE {\n        shadow_point = replaced_shadow_point(in.world_position, n);"
        ));
        let offset = &src[src.find("fn replaced_shadow_point").unwrap()..];
        assert!(offset.contains("REPLACED_NORMAL_OFFSET * texel * normal"));
        assert!(src.contains("const REPLACED_NORMAL_OFFSET: f32 = 1.5;"));
    }

    // GFX-OBJ-2.6a (GFX-OBJ T37), 2.2a (6): a site's frame piece is (ambient +
    // light x N . L x s) x texel, N . L per vertex from the world normal, the
    // same whatever the slot: its pass samples no colour map and no light map
    // and has no alpha test; the rising house of the same site (the house pass,
    // extra.w < 1) keeps its slot's column and light map.
    // spec: GFX-OBJ-2.6a, GFX-OBJ-2.2a
    #[test]
    fn a_sites_frame_piece_reads_no_colour_column() {
        let src = include_str!("../shaders/object.wesl");
        let vertex = &src[src.find("fn vertex").unwrap()..src.find("fn shadow_at").unwrap()];
        let per_vertex = &vertex[vertex
            .find("if f == HOUSE && params.extra.w >= 1.0 {")
            .unwrap()..];
        assert!(per_vertex
            .contains("let lambert = saturate(dot(normalize(out.normal), -light.light_dir.xyz));"));
        assert!(per_vertex.contains("out.color = vec4<f32>(lambert, 0.0, 0.0, 1.0);"));
        let fragment = &src[src.find("fn fragment").unwrap()..];
        let house = &fragment[fragment.find("if f == HOUSE {").unwrap()..];
        let house = &house[..house.find("} else if f == TREE {").unwrap()];
        let frame = &house[house.find("if params.extra.w >= 1.0 {").unwrap()..];
        let (frame, rest) = frame.split_at(frame.find("} else {").unwrap());
        // The ambient is the light's.
        assert!(
            frame.contains("let frame = light.light_color.rgb * in.color.x * shadow + ambient;")
        );
        assert!(fragment.contains("let ambient = light.ambient.rgb;"));
        assert!(frame.contains("rgb = frame * tex.rgb;"));
        assert!(frame.contains("alpha_test = false;"));
        for sampled in ["second", "third", "params.extra.x"] {
            assert!(!frame.contains(sampled), "the frame pass reads {sampled}");
        }
        // The house pass: the column (extra.x) and the light map.
        assert!(rest.contains("vec2<f32>(in.uv2.x + params.extra.x, in.uv2.y) + half"));
        assert!(rest.contains("textureSample(third, third_sampler, in.uv1)"));
    }

    // GFX-WATER-4.2 (GFX-WATER T16b): the surface normal is the plain mean of
    // the two wave texels' normals, not normalised: (0.6, 0.5, 1.0) and (0.5,
    // 0.6, 1.0) give (0.1, 1.0, 0.1) in the game frame (x from red, up from
    // blue, z from green), length 1.01; the shader's wave_normal and mean, done
    // here on the CPU, and the shader's own lines.
    // spec: GFX-WATER-4.2
    #[test]
    fn the_wave_normal_is_the_plain_mean() {
        let src = include_str!("../shaders/water.wesl");
        assert!(src.contains("let n = 0.5 * (n0 + n1);"));
        assert!(!src.contains("normalize(n0 + n1)"));
        assert!(src.contains("return vec3<f32>(n.x, n.z, -n.y);"));
        // wave_normal: Bevy (x, y, z) = (r, b, -g) x 2 - 1.
        let bevy = |[r, g, b]: [f32; 3]| [r * 2.0 - 1.0, b * 2.0 - 1.0, -(g * 2.0 - 1.0)];
        let (n0, n1) = (bevy([0.6, 0.5, 1.0]), bevy([0.5, 0.6, 1.0]));
        let mean: [f32; 3] = std::array::from_fn(|i| 0.5 * (n0[i] + n1[i]));
        let game = [mean[0], mean[1], -mean[2]];
        for (got, want) in game.iter().zip([0.1, 1.0, 0.1]) {
            assert!((got - want).abs() < 1e-6, "{game:?}");
        }
    }

    // GFX-WATER-4.5a (GFX-WATER T19): a surface pixel with colour (0.6, 0.7,
    // 0.8) and alpha 0.3 after 4.3 / 4.4, highlight S = 0.1. (i) lit: colour
    // 0.64, 0.73, 0.82, alpha 0.335; (ii) in a shadow at noon (s = 0.1): x 0.9
    // first, colour 0.586, 0.667, 0.748, alpha 0.305; (iii) in a shadow at hour
    // 0 (s = 0.8): as (i); (iv) shadows off (the lookup gives lit): as (i). The
    // map border's material in (ii): as (i). The shader's tail done here on the
    // CPU, and the shader's own lines and their order.
    // spec: GFX-WATER-4.5a
    #[test]
    fn the_water_takes_shadows() {
        let src = include_str!("../shaders/water.wesl");
        let fragment = &src[src.find("fn fragment").unwrap()..];
        assert!(fragment.contains("if params.opacity.z > 0.5 {"));
        assert!(fragment.contains("let shadow = mix(params.light_dir.w, 1.0, shadow_lit(tap));"));
        assert!(fragment.contains("let factor = saturate(shadow + 0.8);"));
        // (d): the depth factor, then the shadow on colour and alpha, then
        // the highlight, then the fog of war.
        let at = |line: &str| fragment.find(line).unwrap_or_else(|| panic!("{line}"));
        assert!(at("* saturate(1.2 - depth);") < at("colour *= factor;"));
        assert!(at("alpha *= factor;") < at("colour += s * (1.0 - colour);"));
        assert!(at("alpha += 0.35 * s;") < at("colour *= visible;"));
        // (b): one point-sampled tap, no percentage-closer filter; (a) only
        // while the frame draws shadows.
        let tap = &src[src.find("fn shadow_lit").unwrap()..src.find("@fragment").unwrap()];
        assert!(tap.contains("textureLoad(directional_shadow_textures, texel, layer, 0)"));
        assert!(!tap.contains("fetch_directional_shadow"));
        assert!(!tap.contains("textureSampleCompare"));
        assert!(tap.contains("DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u"));

        // The tail as the shader runs it: lit 1 or 0, s, the surface's test.
        let tail = |lit: f32, s: f32, test: bool| {
            let (mut colour, mut alpha) = ([0.6f32, 0.7, 0.8], 0.3f32);
            if test {
                let shadow = s + (1.0 - s) * lit;
                let factor = (shadow + 0.8).clamp(0.0, 1.0);
                colour = colour.map(|c| c * factor);
                alpha *= factor;
            }
            let h = 0.1;
            (colour.map(|c| c + h * (1.0 - c)), alpha + 0.35 * h)
        };
        let close = |(c, a): ([f32; 3], f32), want: [f32; 4]| {
            for (got, want) in c.iter().chain([a].iter()).zip(want) {
                assert!((got - want).abs() < 5e-4, "{c:?} {a} against {want:?}");
            }
        };
        let lit = [0.64, 0.73, 0.82, 0.335];
        close(tail(1.0, 0.1, true), lit);
        close(tail(0.0, 0.1, true), [0.586, 0.667, 0.748, 0.305]);
        close(tail(0.0, 0.8, true), lit);
        close(tail(0.0, 0.1, false), lit);
    }

    // GFX-WATER-4.5a (b), GFX-WATER T21: the default camera at tick 1500, eye
    // (-331.05, 67.02, -222.47), the water point under the picture's centre p =
    // (-331.0, -172.1), N_x = 0.1, N_z = 0.2, reflectionNoise 1.2: c = eye +
    // (63.0, 19.9) = (-268.05, -202.57), D = (0.160, 0.164) + (0.476, -0.230) =
    // (0.64, -0.07), the tap at (-330.4, -172.2); with N_x = N_z = 0 the point
    // itself. The shader's function done here on the CPU in Bevy's frame, and
    // the shader's constants and call.
    // spec: GFX-WATER-4.5a
    #[test]
    fn the_water_takes_its_shadow_at_the_shifted_point() {
        use super::REFLECTION_NOISE;
        let src = include_str!("../shaders/water.wesl");
        assert!(src.contains("const SHADOW_SHIFT_X: vec2<f32> = vec2<f32>(1.33, 1.37);"));
        assert!(src.contains("const SHADOW_SHIFT_K: f32 = 0.0315;"));
        assert!(src.contains("const SHADOW_SHIFT_C: vec2<f32> = vec2<f32>(63.0, 19.9);"));
        let fragment = &src[src.find("fn fragment").unwrap()..];
        assert!(fragment.contains(
            "let tap = shadow_point(in.world_position, view.world_position.xyz,\n            vec2<f32>(n.x, -n.z), params.mirror.zw);"
        ));
        assert!(!src.contains("Q-1039"));
        // The shader's `shadow_point`, Bevy frame in and out.
        let shift = |p: [f32; 3], eye: [f32; 3], n: [f32; 2], r: [f32; 2]| {
            let (px, pz) = (p[0], -p[2]);
            let (cx, cz) = (eye[0] + 63.0, -eye[2] + 19.9);
            let dx = r[0] * n[0] * 1.33 + r[1] * n[1] * 0.0315 * (cx - px);
            let dz = r[0] * n[0] * 1.37 + r[1] * n[1] * 0.0315 * (cz - pz);
            [p[0] + dx, p[1], p[2] - dz]
        };
        let bevy = |[x, y, z]: [f32; 3]| [x, y, -z];
        let (eye, p) = (bevy([-331.05, 67.02, -222.47]), bevy([-331.0, 3.3, -172.1]));
        let got = bevy(shift(p, eye, [0.1, 0.2], REFLECTION_NOISE));
        assert!(
            (got[0] + 330.36).abs() < 0.01 && (got[2] + 172.17).abs() < 0.01,
            "{got:?}"
        );
        assert_eq!(shift(p, eye, [0.0, 0.0], REFLECTION_NOISE), p);
    }

    // GFX-WATER-4.5a (a), 6.1: the map border's water is the surface's
    // material with the shadow test off; everything else the same.
    // spec: GFX-WATER-4.5a, GFX-WATER-6.2
    #[test]
    fn the_map_border_takes_no_shadows() {
        use super::*;
        use crate::render::view3d::skirt_material;
        let surface = WaterMaterial {
            params: WaterParams {
                water_color: Vec4::ONE,
                wave_color: Vec4::ONE,
                opacity: Vec4::new(0.85, 0.94, 1.0, 0.0),
                rotation: Vec4::ZERO,
                drift: Vec4::ZERO,
                world_rect: Vec4::ZERO,
                light_dir: Vec4::ZERO,
                light_color: Vec4::ONE,
                ambient: Vec4::ZERO,
                mirror: Vec4::ZERO,
            },
            wave0: Handle::default(),
            wave1: Handle::default(),
            world: Handle::default(),
            mirror: Handle::default(),
            scene: Handle::default(),
        };
        let border = skirt_material(surface.clone());
        assert_eq!(border.params.opacity, Vec4::new(0.85, 0.94, 0.0, 0.0));
        assert_eq!(border.world, surface.world);
        assert_eq!(border.params.light_dir, surface.params.light_dir);
    }

    // GFX-VIEW-2.1a: the terrain shader takes the vertex's decoded tangent
    // and normal as they come (no tangent made from the normal, no
    // renormalising), the bitangent cross(n, t) (T x N of the game frame,
    // `terrain3d::tests::the_shaders_bitangent_is_t_cross_n`), and lights
    // the normal map with the light turned into (T, B, N) and normalised.
    // spec: GFX-VIEW-2.1a
    #[test]
    fn the_terrain_shader_takes_the_vertex_frame() {
        let src = include_str!("../shaders/terrain.wesl");
        assert!(src.contains("@location(3) tangent: vec4<f32>,"));
        assert!(src.contains("let n = in.normal;"));
        assert!(src.contains("let t = in.tangent;"));
        assert!(src.contains("let b = cross(n, t);"));
        assert!(src.contains(
            "let l_ts = normalize(vec3<f32>(dot(to_light, t), dot(to_light, b), dot(to_light, n)));"
        ));
        assert!(src.contains("saturate(dot(n_ts, l_ts))"));
        let rust = include_str!("materials.rs");
        let terrain = &rust[rust.find("impl Material for TerrainMaterial").unwrap()..];
        let layout = &terrain[..terrain.find("Ok(())").unwrap()];
        assert!(layout.contains("Mesh::ATTRIBUTE_TANGENT.at_shader_location(3)"));
    }

    /// The install's `data/settings/graphics.xml`, decoded; `None` without
    /// `S2_GAME_DIR`.
    fn graphics_xml() -> Option<String> {
        let Ok(root) = std::env::var("S2_GAME_DIR") else {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            return None;
        };
        let path = crate::extend::find(std::path::Path::new(&root), "data/settings/graphics.xml")
            .expect("graphics.xml");
        let data = crate::game::read_game_file(&path).expect("graphics.xml");
        Some(String::from_utf8_lossy(&data).into_owned())
    }

    /// The attributes after the first `open` (an element's name, or an
    /// attribute that tells the element), up to the element's closing `>`.
    fn attributes(text: &str, open: &str) -> std::collections::HashMap<String, String> {
        let start = text.find(open).unwrap_or_else(|| panic!("{open}"));
        let body = &text[start + open.len()..];
        let body = &body[..body.find('>').expect("the element's end")];
        let mut out = std::collections::HashMap::new();
        let mut rest = body;
        while let Some(eq) = rest.find('=') {
            let key = rest[..eq]
                .split_whitespace()
                .last()
                .unwrap_or("")
                .to_owned();
            let after = &rest[eq + 1..];
            let q = after.find('"').expect("a quoted value");
            let value_start = &after[q + 1..];
            let end = value_start.find('"').expect("the value's end");
            out.insert(key, value_start[..end].to_owned());
            rest = &value_start[end + 1..];
        }
        out
    }

    fn numbers(value: &str) -> Vec<f32> {
        value
            .split_whitespace()
            .map(|n| n.parse().expect("a number"))
            .collect()
    }

    /// The install's `<Map>` scaling is the world frame the view is built
    /// in: 1.5 world units per sample step along a row, 0.001 per raw height
    /// unit, 1.2990375 per sample row.
    // spec: MAP-GRID-5.1
    #[test]
    fn the_map_scaling_is_the_installs() {
        use crate::render::world3d::{HEIGHT_SCALE, SAMPLE_ROW_STEP, SAMPLE_STEP};
        let Some(text) = graphics_xml() else { return };
        let map = attributes(&text, "<Map");
        assert_eq!(
            numbers(&map["scaling"]),
            [SAMPLE_STEP, HEIGHT_SCALE, SAMPLE_ROW_STEP]
        );
    }

    /// GFX-OBJ-6.1: the install's `<Street>` settings are the ones the road
    /// meshes are built with: numSegments 8, width 1.0, texStretch 0.25,
    /// crossingRadius 2.25, buoyDistance 1.7, the street, crossing and buoy
    /// textures and `street_shader.fx`.
    // spec: GFX-OBJ-6.1
    #[test]
    fn the_street_settings_are_the_installs() {
        use crate::world::{roads, scene3d};
        let Some(text) = graphics_xml() else { return };
        let street = attributes(&text, "<Street");
        let number = |k: &str| street[k].trim().parse::<f32>().expect(k);
        assert_eq!(number("numSegments") as usize, roads::SEGMENTS);
        assert_eq!(number("width"), scene3d::STREET_WIDTH);
        assert_eq!(number("texStretch"), scene3d::STREET_TEX_STRETCH);
        assert_eq!(number("crossingRadius"), scene3d::CROSSING_RADIUS);
        assert_eq!(number("buoyDistance"), scene3d::BUOY_DISTANCE);
        let file = |k: &str| street[k].rsplit('\\').next().expect(k).to_ascii_lowercase();
        let parts = scene3d::STREET_PARTS;
        assert_eq!(
            (file("texture0").as_str(), file("normal0").as_str()),
            parts[1]
        );
        assert_eq!(
            (file("texture1").as_str(), file("normal1").as_str()),
            parts[0]
        );
        assert_eq!(
            (
                file("crossingTexture0").as_str(),
                file("crossingNormal0").as_str()
            ),
            parts[2]
        );
        assert_eq!(
            (
                file("crossingTexture1").as_str(),
                file("crossingNormal1").as_str()
            ),
            parts[3]
        );
        assert_eq!(file("buoyTexture"), "street_buoy.dds");
        assert_eq!(street["shader"].to_ascii_lowercase(), "street_shader.fx");
    }

    /// GFX-WATER-5.2: the install's `Default` water style is the one the
    /// water is drawn with: water (0.3, 0.55, 0.7), waves (0.92, 0.97, 1.0),
    /// opacity (0.85, 0.94), reflection 0.8, noise (1.2, 1.2), shallow
    /// (0, 0.8, 0.3), deep (0, 0, 0.05).
    // spec: GFX-WATER-5.2
    #[test]
    fn the_default_water_style_is_the_installs() {
        use crate::render::terrain::{DEEP_COLOR, SHALLOW_COLOR};
        let Some(text) = graphics_xml() else { return };
        let style = attributes(&text, "name=\"Default\"");
        let n = |k: &str| numbers(&style[k]);
        assert_eq!(n("waterColor"), super::WATER_COLOR);
        assert_eq!(n("waveColor"), super::WAVE_COLOR);
        assert_eq!(n("opacity"), super::OPACITY);
        assert_eq!(n("reflectionFactor"), [super::REFLECTION_FACTOR]);
        assert_eq!(n("reflectionNoise"), super::REFLECTION_NOISE);
        assert_eq!(n("shallowColor"), SHALLOW_COLOR);
        assert_eq!(n("deepColor"), DEEP_COLOR);
    }

    /// GFX-PAT-5.4: a pattern's `transition` value picks its mask set by
    /// position in `<Transitions>` (transition00, 01, 02, C, B, A, 03): 0 ->
    /// transition00, 1 -> transition01, 2 -> transition02, 6 ->
    /// transition03; the list is the install's, in its order.
    // spec: GFX-PAT-5.4
    #[test]
    fn a_transition_value_picks_its_mask_set_by_position() {
        let name = |n: usize| super::TRANSITIONS[n].rsplit('/').next().unwrap();
        assert_eq!(name(0), "transition00.dds");
        assert_eq!(name(1), "transition01.dds");
        assert_eq!(name(2), "transition02.dds");
        assert_eq!(name(6), "transition03.dds");
        assert_eq!(
            [3, 4, 5].map(name),
            ["transitionC.dds", "transitionB.dds", "transitionA.dds"]
        );
        let Some(text) = graphics_xml() else { return };
        let list = &text[text.find("<Transitions>").expect("the list")..];
        let list = &list[..list.find("</Transitions>").expect("its end")];
        let installed: Vec<String> = list
            .split("texture=\"")
            .skip(1)
            .map(|t| {
                t[..t.find('"').unwrap()]
                    .replace('\\', "/")
                    .to_ascii_lowercase()
            })
            .collect();
        let ours: Vec<String> = super::TRANSITIONS
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        assert_eq!(installed, ours);
    }
}
