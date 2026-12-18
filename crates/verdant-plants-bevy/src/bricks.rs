//! Plants far away drawn as voxel bricks, without triangles.
//!
//! Each plant's voxel copy ([`Bricks`]) is a few levels of 4×4×4 bricks, each brick a
//! 64-bit mask. Every frame a compute pass picks, per plant, the level whose cells are
//! about [`BrickScene::detail`] pixels and lists that level's bricks; a second traces
//! each listed brick per pixel, keeping the nearest hit with one 64-bit atomic max of
//! depth over colour; a fullscreen pass then writes the kept colours and depths into the
//! frame after the opaque meshes, so meshes hide bricks behind them and the other way
//! round. Light and haze follow Bevy's: the sun, the ambient light and the camera's
//! [`DistanceFog`].
//!
//! The plants are drawn in bands of distance, nearest first: before each band a compute
//! pass takes the farthest depth over 8×8 pixel tiles of the screen (the meshes' depth and
//! the bricks drawn so far) and a few coarser levels of it, and plants and bricks wholly
//! behind that are skipped. In a forest seen from inside, most of the far trees are.
//!
//! Add [`BrickPlugin`], fill [`BrickScene`] and bump its `generation` when its sets or
//! plants change. The plugin makes 3D cameras' depth readable (`TEXTURE_BINDING`).

use std::sync::Arc;

use bevy::{
    asset::embedded_asset,
    camera::{Camera3d, Exposure},
    core_pipeline::{
        FullscreenShader,
        core_3d::{CORE_3D_DEPTH_FORMAT, main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        render_resource::{
            binding_types::{
                storage_buffer_read_only_sized, storage_buffer_sized, texture_depth_2d,
                texture_depth_2d_multisampled, uniform_buffer_sized,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        sync_world::RenderEntity,
        view::{ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget},
    },
};

use verdant_plants::plant::Bricks;

/// Room in the per-frame list of bricks to trace; bricks past it are dropped.
const ROOM: u32 = 4_000_000;
/// Bytes of the per-frame uniform.
const FRAME_SIZE: u64 = 464;
/// Pixels across a tile of the occlusion levels; must match `TILE` in the shaders.
const TILE: u32 = 8;
/// Coarser occlusion levels past the tiles: each texel of the last is built from 64×64
/// tiles.
const HIZ_LEVELS: u32 = 7;
/// Bands of distance at most: their edges fill 8 slots, 0 first and infinity last.
const MOST_BANDS: usize = 7;
/// Bytes of a set's header.
const SET_SIZE: usize = 112;
/// Levels a set can hold.
const LEVELS: usize = 8;

/// A plant drawn as bricks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickInstance {
    pub position: Vec3,
    /// Turn about the vertical, as `Quat::from_rotation_y`.
    pub yaw: f32,
    pub scale: f32,
    /// Index into [`BrickScene::sets`].
    pub set: u32,
    /// Drawn from this distance (to `position`) ...
    pub near: f32,
    /// ... up to this one.
    pub far: f32,
}

/// What the brick renderer draws.
#[derive(Resource, Clone, Debug)]
pub struct BrickScene {
    pub sets: Arc<Vec<Arc<Bricks>>>,
    pub instances: Arc<Vec<BrickInstance>>,
    /// Bump when `sets` or `instances` change: only then are they sent to the GPU.
    pub generation: u64,
    pub enabled: bool,
    /// Pixels a cell should cover: the level is the finest whose cells are at least
    /// this large on screen.
    pub detail: f32,
    /// The share of the sun's light the leaves let through to the faces turned from it,
    /// as Bevy's diffuse transmission (the voxel material's `translucency`).
    pub translucency: f32,
    /// How much the crown's roundness bends the cells' normals: 0 for flat faces.
    pub roundness: f32,
    /// Distances between the bands drawn one after another, nearest first (at most six):
    /// a band's plants are tested against everything nearer.
    pub bands: Vec<f32>,
}

impl Default for BrickScene {
    fn default() -> Self {
        Self {
            sets: Arc::default(),
            instances: Arc::default(),
            generation: 0,
            enabled: true,
            detail: 1.0,
            translucency: 0.3,
            roundness: 0.6,
            bands: vec![300.0, 420.0, 590.0, 820.0, 1150.0],
        }
    }
}

pub struct BrickPlugin;

impl Plugin for BrickPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/bricks.wgsl");
        embedded_asset!(app, "shaders/bricks_hiz.wgsl");
        embedded_asset!(app, "shaders/bricks_resolve.wgsl");
        app.init_resource::<BrickScene>()
            .add_systems(PostUpdate, readable_depth);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(ExtractSchedule, extract)
            .add_systems(
                Render,
                (upload, prepare_views)
                    .chain()
                    .in_set(RenderSystems::PrepareResources),
            )
            .add_systems(
                Core3d,
                draw_bricks
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d)
                    .in_set(Core3dSystems::MainPass),
            );
    }
}

/// The occlusion tests read the cameras' depth.
fn readable_depth(mut cameras: Query<&mut Camera3d, Added<Camera3d>>) {
    for mut camera in &mut cameras {
        let usages = TextureUsages::from_bits_truncate(camera.depth_texture_usages.0)
            | TextureUsages::TEXTURE_BINDING;
        camera.depth_texture_usages = usages.into();
    }
}

/// The scene as last extracted.
#[derive(Resource, Default)]
struct ExtractedBricks {
    scene: Option<BrickScene>,
    /// Towards the sun, and its light (colour times illuminance), if there is a sun.
    sun: Option<(Vec3, Vec3)>,
    ambient: Vec3,
}

/// How a camera sees the bricks: its haze and exposure.
#[derive(Component, Clone)]
struct BrickLook {
    exposure: f32,
    fog: Option<DistanceFog>,
}

fn extract(
    mut commands: Commands,
    scene: Extract<Res<BrickScene>>,
    suns: Extract<Query<(&DirectionalLight, &GlobalTransform, &ViewVisibility)>>,
    ambient: Extract<Option<Res<GlobalAmbientLight>>>,
    cameras: Extract<
        Query<
            (
                RenderEntity,
                &Camera,
                Option<&DistanceFog>,
                Option<&Exposure>,
            ),
            With<Camera3d>,
        >,
    >,
    mut extracted: ResMut<ExtractedBricks>,
) {
    if extracted
        .scene
        .as_ref()
        .is_none_or(|s| s.generation != scene.generation || s.enabled != scene.enabled)
        || scene.is_changed()
    {
        extracted.scene = Some(scene.clone());
    }
    extracted.sun = suns.iter().next().map(|(light, transform, _)| {
        (
            transform.back().as_vec3(),
            Vec3::from_slice(&light.color.to_linear().to_f32_array_no_alpha()) * light.illuminance,
        )
    });
    extracted.ambient = ambient.as_ref().map_or(Vec3::ZERO, |a| {
        Vec3::from_slice(&a.color.to_linear().to_f32_array_no_alpha()) * a.brightness
    });
    for (entity, camera, fog, exposure) in &cameras {
        if !camera.is_active {
            continue;
        }
        commands.entity(entity).insert(BrickLook {
            exposure: exposure.copied().unwrap_or_default().exposure(),
            fog: fog.cloned(),
        });
    }
}

#[derive(Resource)]
struct BrickPipelines {
    compute_layout: BindGroupLayoutDescriptor,
    resolve_layout: BindGroupLayoutDescriptor,
    /// Occlusion levels from multisampled and single-sampled depth.
    hiz_layouts: [BindGroupLayoutDescriptor; 2],
    /// (tiles, coarser levels) for each.
    hiz: [(CachedComputePipelineId, CachedComputePipelineId); 2],
    cull: CachedComputePipelineId,
    args: CachedComputePipelineId,
    raster: CachedComputePipelineId,
    resolve_shader: Handle<Shader>,
    fullscreen: FullscreenShader,
    /// Resolve pipelines by target format and samples.
    resolve: Vec<((TextureFormat, u32), CachedRenderPipelineId)>,
}

fn init_pipelines(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    pipeline_cache: Res<PipelineCache>,
    fullscreen: Res<FullscreenShader>,
) {
    let compute_layout = BindGroupLayoutDescriptor::new(
        "bricks",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let hiz_layout = |multisampled: bool| {
        BindGroupLayoutDescriptor::new(
            if multisampled {
                "bricks occlusion ms"
            } else {
                "bricks occlusion"
            },
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::COMPUTE,
                (
                    (0, uniform_buffer_sized(false, None)),
                    (1, storage_buffer_read_only_sized(false, None)),
                    (2, storage_buffer_sized(false, None)),
                    (
                        if multisampled { 3 } else { 4 },
                        if multisampled {
                            texture_depth_2d_multisampled()
                        } else {
                            texture_depth_2d()
                        },
                    ),
                ),
            ),
        )
    };
    let hiz_layouts = [hiz_layout(true), hiz_layout(false)];
    let hiz_shader: Handle<Shader> =
        asset_server.load("embedded://verdant_plants_bevy/shaders/bricks_hiz.wgsl");
    let hiz = |i: usize, entry: &'static str| {
        pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("bricks occlusion {entry}").into()),
            layout: vec![hiz_layouts[i].clone()],
            shader: hiz_shader.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    let hiz_pipelines = [
        (hiz(0, "level0_ms"), hiz(0, "mips")),
        (hiz(1, "level0_single"), hiz(1, "mips")),
    ];
    let resolve_layout = BindGroupLayoutDescriptor::new(
        "bricks resolve",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer_sized(false, None),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let shader: Handle<Shader> =
        asset_server.load("embedded://verdant_plants_bevy/shaders/bricks.wgsl");
    let compute = |entry: &'static str| {
        pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("bricks {entry}").into()),
            layout: vec![compute_layout.clone()],
            shader: shader.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    commands.insert_resource(BrickPipelines {
        cull: compute("cull"),
        args: compute("args"),
        raster: compute("raster"),
        compute_layout: compute_layout.clone(),
        resolve_layout,
        hiz: hiz_pipelines,
        hiz_layouts,
        resolve_shader: asset_server
            .load("embedded://verdant_plants_bevy/shaders/bricks_resolve.wgsl"),
        fullscreen: fullscreen.clone(),
        resolve: Vec::new(),
    });
    commands.init_resource::<ExtractedBricks>();
}

impl BrickPipelines {
    fn resolve_for(
        &mut self,
        pipeline_cache: &PipelineCache,
        format: TextureFormat,
        samples: u32,
    ) -> CachedRenderPipelineId {
        if let Some((_, id)) = self.resolve.iter().find(|(k, _)| *k == (format, samples)) {
            return *id;
        }
        let id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("bricks resolve".into()),
            layout: vec![self.resolve_layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState {
                count: samples,
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.resolve_shader.clone(),
                entry_point: Some("resolve".into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        });
        self.resolve.push(((format, samples), id));
        id
    }
}

/// The scene on the GPU.
#[derive(Resource)]
struct BrickBuffers {
    generation: u64,
    sets: Buffer,
    bricks: Buffer,
    colours: Buffer,
    instances: Buffer,
    instance_count: u32,
    work: Buffer,
    counter: Buffer,
    /// The raster's dispatch, copied out of `counter`: a buffer bound for writing can't
    /// also drive a dispatch.
    dispatch: Buffer,
    /// A cleared counter for each band, naming the band: copied over `counter` before it.
    bands: Buffer,
}

fn storage(device: &RenderDevice, label: &str, bytes: &[u8]) -> Buffer {
    // Empty bindings are not allowed: keep a word.
    let padded;
    let contents = if bytes.is_empty() {
        padded = [0u8; 16];
        &padded[..]
    } else {
        bytes
    };
    device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
    })
}

fn words(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn floats(out: &mut Vec<u8>, values: &[f32]) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Linear colour as rgb9e5, as the shaders unpack it.
fn rgb9e5(c: Vec3) -> u32 {
    let v = c.clamp(Vec3::ZERO, Vec3::splat(65408.0));
    let top = v.max_element();
    let mut e = (top.max(1e-30).log2().floor() as i32).max(-16) + 16;
    let mut unit = (2.0f32).powi(e - 24);
    if (top / unit + 0.5).floor() >= 512.0 {
        e += 1;
        unit *= 2.0;
    }
    let m = (v / unit + 0.5).floor().min(Vec3::splat(511.0));
    m.x as u32 | (m.y as u32) << 9 | (m.z as u32) << 18 | (e as u32) << 27
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn upload(
    mut commands: Commands,
    device: Res<RenderDevice>,
    extracted: Res<ExtractedBricks>,
    buffers: Option<Res<BrickBuffers>>,
) {
    let Some(scene) = &extracted.scene else {
        return;
    };
    if buffers
        .as_ref()
        .is_some_and(|b| b.generation == scene.generation)
    {
        return;
    }
    let mut sets = Vec::with_capacity(scene.sets.len() * SET_SIZE);
    let mut bricks = Vec::new();
    let mut colours = Vec::new();
    let (mut brick_count, mut colour_count) = (0u32, 0u32);
    for set in scene.sets.iter() {
        // Bounding sphere of the finest level.
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        if let Some(level) = set.levels.first() {
            for b in &level.bricks {
                let at = b.at.as_vec3() * 4.0;
                low = low.min(at);
                high = high.max(at + 4.0);
            }
        }
        if low.x > high.x {
            (low, high) = (Vec3::ZERO, Vec3::ZERO);
        }
        let centre = set.origin + (low + high) * 0.5 * set.cell;
        let radius = (high - low).length() * 0.5 * set.cell;
        let levels = set.levels.len().min(LEVELS);
        floats(&mut sets, &set.origin.to_array());
        floats(&mut sets, &[set.cell]);
        floats(&mut sets, &set.middle.to_array());
        words(&mut sets, &[levels.max(1) as u32]);
        floats(&mut sets, &[centre.x, centre.y, centre.z, radius]);
        for l in 0..LEVELS {
            let Some(level) = set.levels.get(l) else {
                words(&mut sets, &[brick_count, 0]);
                continue;
            };
            words(&mut sets, &[brick_count, level.bricks.len() as u32]);
            for b in &level.bricks {
                let p = (b.at + IVec3::splat(512)).clamp(IVec3::ZERO, IVec3::splat(1023));
                words(
                    &mut bricks,
                    &[
                        p.x as u32 | (p.y as u32) << 10 | (p.z as u32) << 20,
                        b.mask as u32,
                        (b.mask >> 32) as u32,
                        colour_count + b.first,
                    ],
                );
            }
            brick_count += level.bricks.len() as u32;
            for c in &level.colours {
                let linear = Vec3::new(
                    srgb_to_linear(c[0]),
                    srgb_to_linear(c[1]),
                    srgb_to_linear(c[2]),
                );
                words(&mut colours, &[rgb9e5(linear)]);
            }
            colour_count += level.colours.len() as u32;
        }
    }
    let mut instances = Vec::with_capacity(scene.instances.len() * 32);
    for i in scene.instances.iter() {
        floats(
            &mut instances,
            &[i.position.x, i.position.y, i.position.z, i.yaw, i.scale],
        );
        words(&mut instances, &[i.set]);
        floats(&mut instances, &[i.near, i.far]);
    }
    let (work, counter, dispatch, bands) = match &buffers {
        Some(b) => (
            b.work.clone(),
            b.counter.clone(),
            b.dispatch.clone(),
            b.bands.clone(),
        ),
        None => (
            device.create_buffer(&BufferDescriptor {
                label: Some("bricks work"),
                size: ROOM as u64 * 8,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            device.create_buffer(&BufferDescriptor {
                label: Some("bricks counter"),
                size: 32,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            device.create_buffer(&BufferDescriptor {
                label: Some("bricks dispatch"),
                size: 12,
                usage: BufferUsages::INDIRECT | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("bricks bands"),
                contents: &(0..MOST_BANDS as u32)
                    .flat_map(|b| [0, 0, 0, 0, b, 0, 0, 0])
                    .flat_map(u32::to_le_bytes)
                    .collect::<Vec<u8>>(),
                usage: BufferUsages::COPY_SRC,
            }),
        ),
    };
    commands.insert_resource(BrickBuffers {
        generation: scene.generation,
        sets: storage(&device, "brick sets", &sets),
        bricks: storage(&device, "bricks", &bricks),
        colours: storage(&device, "brick colours", &colours),
        instances: storage(&device, "brick plants", &instances),
        instance_count: scene.instances.len() as u32,
        work,
        counter,
        dispatch,
        bands,
    });
}

/// A view's frame uniform, visibility buffer and bind groups.
#[derive(Component)]
struct BrickView {
    frame: Buffer,
    visibility: Buffer,
    /// Occlusion levels: tiles, then each coarser level.
    hiz: Buffer,
    tiles: UVec2,
    /// Texels of the levels past the tiles.
    mip_texels: u32,
    bands: u32,
    multisampled: bool,
    size: UVec2,
    compute: BindGroup,
    resolve: BindGroup,
    resolve_pipeline: CachedRenderPipelineId,
    instances: u32,
}

fn prepare_views(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    pipeline_cache: Res<PipelineCache>,
    mut pipelines: ResMut<BrickPipelines>,
    extracted: Res<ExtractedBricks>,
    buffers: Option<Res<BrickBuffers>>,
    mut views: Query<(
        Entity,
        &ExtractedView,
        &ViewTarget,
        &Msaa,
        Option<&BrickLook>,
        Option<&mut BrickView>,
    )>,
) {
    let scene = extracted.scene.as_ref();
    let live = scene.is_some_and(|s| s.enabled && !s.instances.is_empty());
    for (entity, view, target, msaa, look, existing) in &mut views {
        let (Some(buffers), Some(look), Some(scene), true) = (&buffers, look, scene, live) else {
            if existing.is_some() {
                commands.entity(entity).remove::<BrickView>();
            }
            continue;
        };
        let size = view.viewport.zw().max(UVec2::ONE);
        let levels = Levels::of(size);
        let frame = frame_bytes(
            view,
            look,
            &extracted,
            scene,
            buffers.instance_count,
            &levels,
        );
        let resolve_pipeline = pipelines.resolve_for(
            &pipeline_cache,
            target.main_texture_format(),
            msaa.samples(),
        );
        let (frame_buffer, visibility, hiz) = match &existing {
            Some(v) if v.size == size => (v.frame.clone(), v.visibility.clone(), v.hiz.clone()),
            _ => (
                device.create_buffer(&BufferDescriptor {
                    label: Some("bricks frame"),
                    size: FRAME_SIZE,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                device.create_buffer(&BufferDescriptor {
                    label: Some("bricks visibility"),
                    size: size.x as u64 * size.y as u64 * 8,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                device.create_buffer(&BufferDescriptor {
                    label: Some("bricks occlusion"),
                    size: levels.texels as u64 * 4,
                    usage: BufferUsages::STORAGE,
                    mapped_at_creation: false,
                }),
            ),
        };
        queue.write_buffer(&frame_buffer, 0, &frame);
        let compute = device.create_bind_group(
            "bricks",
            &pipeline_cache.get_bind_group_layout(&pipelines.compute_layout),
            &BindGroupEntries::sequential((
                frame_buffer.as_entire_binding(),
                buffers.sets.as_entire_binding(),
                buffers.bricks.as_entire_binding(),
                buffers.colours.as_entire_binding(),
                buffers.instances.as_entire_binding(),
                buffers.work.as_entire_binding(),
                buffers.counter.as_entire_binding(),
                visibility.as_entire_binding(),
                hiz.as_entire_binding(),
            )),
        );
        let resolve = device.create_bind_group(
            "bricks resolve",
            &pipeline_cache.get_bind_group_layout(&pipelines.resolve_layout),
            &BindGroupEntries::sequential((
                frame_buffer.as_entire_binding(),
                visibility.as_entire_binding(),
            )),
        );
        commands.entity(entity).insert(BrickView {
            frame: frame_buffer,
            visibility,
            hiz,
            tiles: levels.tiles,
            mip_texels: levels.texels - levels.tiles.x * levels.tiles.y,
            bands: scene.bands.len().min(MOST_BANDS - 1) as u32 + 1,
            multisampled: msaa.samples() > 1,
            size,
            compute,
            resolve,
            resolve_pipeline,
            instances: buffers.instance_count,
        });
    }
}

/// The occlusion levels of a view.
struct Levels {
    tiles: UVec2,
    count: u32,
    offsets: [u32; 16],
    texels: u32,
}

impl Levels {
    fn of(size: UVec2) -> Self {
        let tiles = UVec2::new(size.x.div_ceil(TILE), size.y.div_ceil(TILE));
        let mut offsets = [0; 16];
        let mut texels = 0;
        let mut count = 0;
        for level in 0..HIZ_LEVELS {
            let dims = (tiles + UVec2::splat((1 << level) - 1)) >> level;
            offsets[level as usize] = texels;
            texels += dims.x * dims.y;
            count = level + 1;
            if dims == UVec2::ONE {
                break;
            }
        }
        Self {
            tiles,
            count,
            offsets,
            texels,
        }
    }
}

fn frame_bytes(
    view: &ExtractedView,
    look: &BrickLook,
    extracted: &ExtractedBricks,
    scene: &BrickScene,
    instances: u32,
    levels: &Levels,
) -> Vec<u8> {
    let world_from_view = view.world_from_view.to_matrix();
    let clip_from_world = view
        .clip_from_world
        .unwrap_or_else(|| view.clip_from_view * world_from_view.inverse());
    let viewport = view.viewport.as_vec4();
    let (w, h) = (viewport.z.max(1.0), viewport.w.max(1.0));
    let p = view.clip_from_view;
    let (sx, sy) = (p.x_axis.x, p.y_axis.y);
    let row = |i: usize| clip_from_world.row(i);
    let planes = [
        row(3) + row(0),
        row(3) - row(0),
        row(3) + row(1),
        row(3) - row(1),
        row(3) - row(2),
    ]
    .map(|p| p / p.truncate().length().max(1e-12));
    let eye = view.world_from_view.translation();
    // A ray through pixel (x, y), for pixel centres: view direction (ndc.x / sx,
    // ndc.y / sy, -1) turned into the world.
    let turn = |v: Vec3| world_from_view.transform_vector3(v);
    let ray_a = turn(Vec3::new((1.0 / w - 1.0) / sx, (1.0 - 1.0 / h) / sy, -1.0));
    let ray_b = turn(Vec3::new(2.0 / (w * sx), 0.0, 0.0));
    let ray_c = turn(Vec3::new(0.0, -2.0 / (h * sy), 0.0));
    let exposure = look.exposure;
    let (sun_dir, sun_light) = extracted.sun.unwrap_or((Vec3::Y, Vec3::ZERO));
    let sun = sun_light * exposure / std::f32::consts::PI;
    let ambient = extracted.ambient * exposure;
    let (fog_on, fog_colour, fog_sun, exponent, extinction, inscattering) = match &look.fog {
        Some(fog) => {
            let (ext, ins) = match fog.falloff {
                FogFalloff::Atmospheric {
                    extinction,
                    inscattering,
                } => (extinction, inscattering),
                FogFalloff::Exponential { density } => (Vec3::splat(density), Vec3::splat(density)),
                _ => (Vec3::ZERO, Vec3::ZERO),
            };
            let colour = fog.color.to_linear();
            let glow = fog.directional_light_color.to_linear();
            (
                1.0,
                Vec3::new(colour.red, colour.green, colour.blue) * colour.alpha,
                Vec3::new(glow.red, glow.green, glow.blue) * glow.alpha * sun_light * exposure,
                fog.directional_light_exponent,
                ext,
                ins,
            )
        }
        None => (0.0, Vec3::ZERO, Vec3::ZERO, 1.0, Vec3::ZERO, Vec3::ZERO),
    };
    let mut out = Vec::with_capacity(FRAME_SIZE as usize);
    floats(&mut out, &clip_from_world.to_cols_array());
    for p in planes {
        floats(&mut out, &p.to_array());
    }
    let pixels_per_metre = h * sy * 0.5;
    floats(&mut out, &[eye.x, eye.y, eye.z, pixels_per_metre]);
    floats(&mut out, &[ray_a.x, ray_a.y, ray_a.z, 0.0]);
    floats(&mut out, &[ray_b.x, ray_b.y, ray_b.z, 0.0]);
    floats(&mut out, &[ray_c.x, ray_c.y, ray_c.z, 0.0]);
    floats(&mut out, &viewport.to_array());
    floats(
        &mut out,
        &[sun_dir.x, sun_dir.y, sun_dir.z, scene.translucency],
    );
    floats(&mut out, &[sun.x, sun.y, sun.z, scene.roundness]);
    floats(&mut out, &[ambient.x, ambient.y, ambient.z, scene.detail]);
    floats(
        &mut out,
        &[fog_colour.x, fog_colour.y, fog_colour.z, fog_on],
    );
    floats(&mut out, &[fog_sun.x, fog_sun.y, fog_sun.z, exponent]);
    floats(&mut out, &[extinction.x, extinction.y, extinction.z, 0.0]);
    floats(
        &mut out,
        &[inscattering.x, inscattering.y, inscattering.z, 0.0],
    );
    words(&mut out, &[instances, ROOM, 0, 0]);
    words(&mut out, &[levels.tiles.x, levels.tiles.y, levels.count, 0]);
    words(&mut out, &levels.offsets);
    let mut edges = [f32::INFINITY; 8];
    edges[0] = 0.0;
    for (i, e) in scene.bands.iter().take(MOST_BANDS - 1).enumerate() {
        edges[i + 1] = *e;
    }
    floats(&mut out, &edges);
    debug_assert_eq!(out.len() as u64, FRAME_SIZE);
    out
}

fn draw_bricks(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &BrickView)>,
    pipelines: Res<BrickPipelines>,
    pipeline_cache: Res<PipelineCache>,
    buffers: Option<Res<BrickBuffers>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, depth, bricks) = view.into_inner();
    let Some(buffers) = buffers else {
        return;
    };
    let variant = if bricks.multisampled { 0 } else { 1 };
    let (hiz_tiles, hiz_mips) = pipelines.hiz[variant];
    let (Some(cull), Some(args), Some(raster), Some(resolve), Some(hiz_tiles), Some(hiz_mips)) = (
        pipeline_cache.get_compute_pipeline(pipelines.cull),
        pipeline_cache.get_compute_pipeline(pipelines.args),
        pipeline_cache.get_compute_pipeline(pipelines.raster),
        pipeline_cache.get_render_pipeline(bricks.resolve_pipeline),
        pipeline_cache.get_compute_pipeline(hiz_tiles),
        pipeline_cache.get_compute_pipeline(hiz_mips),
    ) else {
        return;
    };
    let hiz_group = device.create_bind_group(
        "bricks occlusion",
        &pipeline_cache.get_bind_group_layout(&pipelines.hiz_layouts[variant]),
        &BindGroupEntries::with_indices((
            (0, bricks.frame.as_entire_binding()),
            (1, bricks.visibility.as_entire_binding()),
            (2, bricks.hiz.as_entire_binding()),
            (
                if bricks.multisampled { 3 } else { 4 },
                &depth.attachment.texture.default_view,
            ),
        )),
    );
    let encoder = ctx.command_encoder();
    encoder.clear_buffer(&bricks.visibility, 0, None);
    for band in 0..bricks.bands {
        encoder.copy_buffer_to_buffer(&buffers.bands, band as u64 * 32, &buffers.counter, 0, 32);
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("bricks"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &hiz_group, &[]);
            pass.set_pipeline(hiz_tiles);
            pass.dispatch_workgroups(bricks.tiles.x.div_ceil(8), bricks.tiles.y.div_ceil(8), 1);
            pass.set_pipeline(hiz_mips);
            pass.dispatch_workgroups(bricks.mip_texels.div_ceil(64).max(1), 1, 1);
            pass.set_bind_group(0, &bricks.compute, &[]);
            pass.set_pipeline(cull);
            pass.dispatch_workgroups(bricks.instances.div_ceil(64), 1, 1);
            pass.set_pipeline(args);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&buffers.counter, 4, &buffers.dispatch, 0, 12);
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("bricks raster"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &bricks.compute, &[]);
        pass.set_pipeline(raster);
        pass.dispatch_workgroups_indirect(&buffers.dispatch, 0);
    }
    let color_attachments = [Some(target.get_color_attachment())];
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("bricks resolve"),
        color_attachments: &color_attachments,
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_render_pipeline(resolve);
    pass.set_bind_group(0, &bricks.resolve, &[]);
    pass.draw(0..3, 0..1);
}
