//! The wind-animated plant material: Bevy's `StandardMaterial` with a vertex shader that
//! moves each vertex by its wind weights (see `assets/shaders/wind.wesl`).

use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{
    plant::WindResponse,
    render::{ATTRIBUTE_LIMB_ACROSS, ATTRIBUTE_LIMB_DIAGONAL},
};

pub type PlantMaterial = ExtendedMaterial<StandardMaterial, WindExtension>;

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct WindUniform {
    /// xy: direction on the ground plane (x, z); z: strength; w: time in seconds.
    pub dir_strength: Vec4,
    /// x: bend; y: sway; z: flutter; w: plant height in metres.
    pub params: Vec4,
    /// x: gust amount; y: gust size; z: gust speed; w: how fast the plant sways.
    pub gust: Vec4,
    /// x: 1 for a plant whose branches swing about the limbs they grow from.
    pub shape: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct WindExtension {
    #[uniform(100)]
    pub wind: WindUniform,
}

impl WindExtension {
    /// The extension for a plant of the given height and wind response.
    pub fn new(response: WindResponse, height: f32) -> Self {
        Self {
            wind: WindUniform {
                params: Vec4::new(response.bend, response.sway, response.flutter, height),
                gust: Vec4::new(0.0, 0.0, 0.0, response.rate),
                shape: Vec4::new(if response.limbs { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0),
                ..default()
            },
        }
    }
}

impl MaterialExtension for WindExtension {
    fn vertex_shader() -> ShaderRef {
        "shaders/plant_vertex.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/plant_prepass.wesl".into()
    }

    /// Both vertex shaders read the limb matrix at locations 10 and 11, after
    /// everything Bevy's own mesh and prepass pipelines use.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let limb = layout.0.get_layout(&[
            ATTRIBUTE_LIMB_DIAGONAL.at_shader_location(10),
            ATTRIBUTE_LIMB_ACROSS.at_shader_location(11),
        ])?;
        if let Some(buffer) = descriptor.vertex.buffers.first_mut() {
            buffer.attributes.extend(limb.attributes);
        }
        Ok(())
    }
}

/// The wind blowing over every plant.
#[derive(Resource, Clone, Debug)]
pub struct Wind {
    /// Direction the wind blows towards, radians around the Y axis (0 is +X).
    pub direction: f32,
    /// 0 is calm, 1 a fresh breeze, 3 a storm.
    pub strength: f32,
    /// How much the strength rises and falls in gusts, 0 to 1.
    pub gust: f32,
    /// Size of the gusts: waves per metre along the wind.
    pub gust_scale: f32,
    /// How fast gusts travel.
    pub gust_speed: f32,
    /// The moment the wind is shown at, in seconds: plants stand still as they are
    /// then. `None` lets the wind run with the clock.
    pub moment: Option<f32>,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            direction: 0.4,
            strength: 1.0,
            gust: 0.6,
            gust_scale: 0.35,
            gust_speed: 1.6,
            moment: None,
        }
    }
}

/// Adds the plant material and keeps its wind uniforms up to date.
pub struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<PlantMaterial>::default())
            .init_resource::<Wind>()
            .add_systems(Update, update_wind);
    }
}

fn update_wind(time: Res<Time>, wind: Res<Wind>, mut materials: ResMut<Assets<PlantMaterial>>) {
    let dir_strength = Vec4::new(
        wind.direction.cos(),
        wind.direction.sin(),
        wind.strength.max(0.0),
        wind.moment.unwrap_or_else(|| time.elapsed_secs()),
    );
    let gust = Vec3::new(wind.gust, wind.gust_scale, wind.gust_speed);
    for (_, material) in materials.iter_mut() {
        material.extension.wind.dir_strength = dir_strength;
        // The fourth value is the plant's own and stays.
        let rate = material.extension.wind.gust.w;
        material.extension.wind.gust = gust.extend(rate);
    }
}
