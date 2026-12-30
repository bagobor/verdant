//! The wind-animated plant material: Bevy's `StandardMaterial` with a vertex shader that
//! moves each vertex by its wind weights (see `shaders/wind.wesl`) and a fragment
//! shader that scales the glow by what each vertex gives off.

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::{Shader, ShaderRef},
};

use crate::render::{ATTRIBUTE_LIMB_ACROSS, ATTRIBUTE_LIMB_DIAGONAL, ATTRIBUTE_SHADE};
use verdant_plants::{
    plant::{MaterialSpec, Pulse, WindResponse},
    texture::TextureSpec,
};

pub type PlantMaterial = ExtendedMaterial<StandardMaterial, WindExtension>;

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct WindUniform {
    /// xy: direction on the ground plane (x, z); z: strength; w: seconds added to the
    /// clock, the whole moment while the wind is held.
    pub dir_strength: Vec4,
    /// x: bend; y: sway; z: flutter; w: plant height in metres.
    pub params: Vec4,
    /// x: gust amount; y: gust size; z: gust speed; w: how fast the plant sways.
    pub gust: Vec4,
    /// x: 1 for a plant whose branches swing about the limbs they grow from; y: 1 for
    /// branch cards, which fade out as they turn edge-on to the eye; z: 1 while the
    /// wind runs with the clock (`globals.time` in the shaders), 0 while it is held; w: 1
    /// for leaves whose underside has a look of its own, see
    /// [`TextureSpec::veined_below`], and up to 2 the whiter it is with down, see
    /// [`TextureSpec::felted_below`].
    pub shape: Vec4,
    /// x: how much brighter or dimmer than set every glow is shown, see [`GlowView`];
    /// y: 1 on the cards and voxels of a far level that stand for leaves with an underside
    /// of their own, see [`verdant_plants::texture::TextureSpec::far_below`]; z: on voxels, the share of the sun's light on them that is shown,
    /// see [`verdant_plants::plant::VoxelPalette::sun`], and 0 on everything else.
    pub glow: Vec4,
    /// The plant's [`Pulse`]: rate, depth, travel, scatter.
    pub pulse: Vec4,
    /// The colour a gradient along the plant turns to, in linear values, and in w how
    /// much of it the far end takes. Each vertex says how far along it is.
    pub tint: Vec4,
    /// x: iridescence, 0 to 1; y: thickness of its film in nanometres; z: how light
    /// the part's own colour is, which the gradient colour is shaded against; w: how
    /// pale the underside of a leaf is, see [`crate::texture::LeafShape::pale_below`].
    pub look: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(WindKey)]
pub struct WindExtension {
    #[uniform(100)]
    pub wind: WindUniform,
}

/// What of a [`WindExtension`] its pipelines are built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindKey {
    /// Branch cards, which fade out edge-on: only their fragment shader has that test.
    /// A shader that may drop a pixel is drawn more slowly, whether it drops one or not.
    pub cards: bool,
    /// Leaves whose underside is lit apart from their top, which costs a second sum over
    /// the lights where it shows.
    pub undersides: bool,
    /// Cards or voxels that stand for such leaves: tops and undersides mixed in one pixel,
    /// lit in one sum.
    pub far: bool,
    /// Voxels, which receive no shadows.
    pub voxels: bool,
}

impl From<&WindExtension> for WindKey {
    fn from(extension: &WindExtension) -> Self {
        Self {
            cards: extension.wind.shape.y > 0.0,
            undersides: extension.wind.shape.w > 0.0 && extension.wind.glow.y <= 0.0,
            far: extension.wind.glow.y > 0.0,
            voxels: extension.wind.glow.z > 0.0,
        }
    }
}

impl WindExtension {
    /// The extension for a plant of the given height and wind response.
    pub fn new(response: WindResponse, height: f32) -> Self {
        Self {
            wind: WindUniform {
                params: Vec4::new(response.bend, response.sway, response.flutter, height),
                gust: Vec4::new(0.0, 0.0, 0.0, response.rate),
                shape: Vec4::new(if response.limbs { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0),
                glow: Vec4::new(1.0, 0.0, 0.0, 0.0),
                ..default()
            },
        }
    }

    /// The same with the plant's glow breathing as `pulse` says.
    pub fn with_pulse(mut self, pulse: Pulse) -> Self {
        self.wind.pulse = Vec4::new(
            pulse.rate.max(0.0),
            pulse.depth.clamp(0.0, 1.0),
            pulse.travel,
            pulse.scatter,
        );
        self
    }

    /// The same with the gradient and sheen of a part's material.
    pub fn with_look(mut self, spec: &MaterialSpec) -> Self {
        let linear = |[r, g, b]: [f32; 3]| Color::srgb(r, g, b).to_linear();
        let look = &spec.look;
        let tint = linear(look.gradient.color);
        let own = linear(spec.texture.main_color());
        self.wind.tint = Vec4::new(
            tint.red,
            tint.green,
            tint.blue,
            look.gradient.amount.clamp(0.0, 1.0),
        );
        self.wind.look = Vec4::new(
            look.iridescence.clamp(0.0, 1.0),
            look.film.clamp(50.0, 1200.0),
            0.3 * own.red + 0.55 * own.green + 0.15 * own.blue,
            spec.texture.pale_below(),
        );
        self.wind.shape.w = if spec.texture.veined_below() {
            1.0 + spec.texture.felted_below()
        } else {
            0.0
        };
        self.wind.glow.y = if spec.texture.far_below().is_some() {
            1.0
        } else {
            0.0
        };
        self.wind.glow.z = match &spec.texture {
            TextureSpec::Voxels(palette) => palette.sun(),
            _ => 0.0,
        };
        self.wind.shape.y = if matches!(spec.texture, TextureSpec::Cards(_)) {
            1.0
        } else {
            0.0
        };
        self
    }
}

impl MaterialExtension for WindExtension {
    fn vertex_shader() -> ShaderRef {
        "embedded://verdant_plants_bevy/shaders/plant_vertex.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://verdant_plants_bevy/shaders/plant_prepass.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://verdant_plants_bevy/shaders/plant_fragment.wesl".into()
    }

    /// Both vertex shaders read the limb matrix at locations 10 and 11, after
    /// everything Bevy's own mesh and prepass pipelines use. The fragment shader of
    /// branch cards is told so (`PLANT_CARDS`), that of leaves with an underside of
    /// their own (`PLANT_UNDERSIDES`), that of the cards and voxels that stand for such
    /// leaves (`PLANT_FAR_UNDERSIDES`), and that of voxels (`PLANT_VOXELS`).
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            if key.bind_group_data.cards {
                fragment.shader_defs.push("PLANT_CARDS".into());
            }
            if key.bind_group_data.undersides {
                fragment.shader_defs.push("PLANT_UNDERSIDES".into());
            }
            if key.bind_group_data.far {
                fragment.shader_defs.push("PLANT_FAR_UNDERSIDES".into());
            }
            if key.bind_group_data.voxels {
                fragment.shader_defs.push("PLANT_VOXELS".into());
            }
        }
        let limb = layout.0.get_layout(&[
            ATTRIBUTE_LIMB_DIAGONAL.at_shader_location(10),
            ATTRIBUTE_LIMB_ACROSS.at_shader_location(11),
            ATTRIBUTE_SHADE.at_shader_location(12),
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

/// How the viewer shows glow: every plant's glow is multiplied by `gain`, to judge a
/// plant brighter or dimmer without changing it.
#[derive(Resource, Clone, Copy, Debug)]
pub struct GlowView {
    pub gain: f32,
}

impl Default for GlowView {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

/// Adds the plant material and its shaders, which the crate carries: a game needs no
/// shader files of its own. [`WindPlugin`] adds this one; add it alone for plants that
/// hold still.
pub struct PlantMaterialPlugin;

impl Plugin for PlantMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/wind.wesl");
        embedded_asset!(app, "shaders/plant_vertex.wesl");
        embedded_asset!(app, "shaders/plant_prepass.wesl");
        embedded_asset!(app, "shaders/plant_fragment.wesl");
        app.add_plugins(MaterialPlugin::<PlantMaterial>::default());
    }

    /// Loads the shared wind library once every plugin is in, so the plant shaders can
    /// import it. An app without a renderer (a test, a server) has no shader assets and
    /// skips it.
    fn finish(&self, app: &mut App) {
        if app.world().contains_resource::<Assets<Shader>>() {
            let library: Handle<Shader> = load_embedded_asset!(app, "shaders/wind.wesl");
            std::mem::forget(library);
        }
    }
}

/// Adds the plant material and keeps its wind uniforms up to date.
pub struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PlantMaterialPlugin)
            .init_resource::<Wind>()
            .init_resource::<GlowView>()
            .add_systems(Update, update_wind);
    }
}

/// Writes the wind into the materials whose wind isn't the current one: new materials,
/// and every material after the wind or the glow gain changes. The shaders read the
/// clock themselves, so a running wind changes no material from frame to frame; a
/// thousand plants rewritten every frame cost more than drawing them.
fn update_wind(
    wind: Res<Wind>,
    glow: Res<GlowView>,
    mut materials: ResMut<Assets<PlantMaterial>>,
    mut stale: Local<Vec<AssetId<PlantMaterial>>>,
) {
    let dir_strength = Vec4::new(
        wind.direction.cos(),
        wind.direction.sin(),
        wind.strength.max(0.0),
        wind.moment.unwrap_or(0.0),
    );
    let running = if wind.moment.is_some() { 0.0 } else { 1.0 };
    let gust = Vec3::new(wind.gust, wind.gust_scale, wind.gust_speed);
    let gain = glow.gain.max(0.0);
    // The fourth gust value and the other shape values are the plant's own and stay.
    let current = |w: &WindUniform| {
        w.dir_strength == dir_strength
            && w.gust.truncate() == gust
            && w.shape.z == running
            && w.glow.x == gain
    };
    stale.clear();
    stale.extend(
        materials
            .iter()
            .filter(|(_, m)| !current(&m.extension.wind))
            .map(|(id, _)| id),
    );
    for id in stale.drain(..) {
        if let Some(mut material) = materials.get_mut(id) {
            let w = &mut material.extension.wind;
            w.dir_strength = dir_strength;
            w.gust = gust.extend(w.gust.w);
            w.shape.z = running;
            w.glow.x = gain;
        }
    }
}
