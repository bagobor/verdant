//! Glue between the generator's plain buffers and Bevy's assets.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexFormat},
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};

use verdant_plants::{
    meshdata::MeshData,
    plant::MaterialSpec,
    texture::{TextureData, mip_chain_from},
};

/// The xx, yy and zz of a vertex's limb matrix, see [`verdant_plants::meshdata::Limb`].
pub const ATTRIBUTE_LIMB_DIAGONAL: MeshVertexAttribute =
    MeshVertexAttribute::new("Limb_Diagonal", 0x7665_7264_0001, VertexFormat::Float32x3);
/// The xy, xz and yz of a vertex's limb matrix.
pub const ATTRIBUTE_LIMB_ACROSS: MeshVertexAttribute =
    MeshVertexAttribute::new("Limb_Across", 0x7665_7264_0002, VertexFormat::Float32x3);
/// How much of the sky's light reaches a vertex past the crown, see
/// [`MeshData::shade`]; 1 where the plant has no crown shade.
pub const ATTRIBUTE_SHADE: MeshVertexAttribute =
    MeshVertexAttribute::new("Shade", 0x7665_7264_0003, VertexFormat::Float32);

/// A Bevy mesh with the wind weights in the colour attribute, the limb matrix in two
/// attributes of its own, how much each vertex glows in the x of the second texture
/// coordinate and how far it has turned to the gradient colour in its y, the crown
/// shade in an attribute of its own, and tangents for normal maps.
pub fn mesh(data: &MeshData) -> Mesh {
    // Always there, so that one shader serves every plant: the vertex shader writes the
    // pulse into it.
    let glow: Vec<[f32; 2]> = (0..data.positions.len())
        .map(|i| {
            [
                data.glow.get(i).copied().unwrap_or(1.0),
                data.tint.get(i).copied().unwrap_or(0.0),
            ]
        })
        .collect();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, glow)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, data.wind.clone())
    .with_inserted_attribute(ATTRIBUTE_LIMB_DIAGONAL, data.limb_diagonal())
    .with_inserted_attribute(ATTRIBUTE_LIMB_ACROSS, data.limb_across())
    .with_inserted_attribute(
        ATTRIBUTE_SHADE,
        (0..data.positions.len())
            .map(|i| data.shade.get(i).copied().unwrap_or(1.0))
            .collect::<Vec<f32>>(),
    )
    .with_inserted_indices(Indices::U32(data.indices.clone()));
    if let Err(error) = mesh.generate_tangents() {
        warn!("no tangents: {error}");
    }
    mesh
}

/// An image of `levels`: the picture, then any smaller levels of it that are drawn.
fn image(levels: &[&[u8]], size: u32, format: TextureFormat, masked: bool, tiles: bool) -> Image {
    let (data, mips) = mip_chain_from(levels, size, masked);
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        levels[0].to_vec(),
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = mips;
    let address = if tiles {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// The colour and normal images of a rendered texture, with mip maps.
pub fn images(texture: &TextureData) -> (Image, Image) {
    let mut colour = vec![texture.rgba.as_slice()];
    let mut normal = vec![texture.normal.as_slice()];
    for level in &texture.levels {
        colour.push(&level.rgba);
        normal.push(&level.normal);
    }
    (
        image(
            &colour,
            texture.size,
            TextureFormat::Rgba8UnormSrgb,
            texture.masked,
            texture.tiles,
        ),
        image(
            &normal,
            texture.size,
            TextureFormat::Rgba8Unorm,
            false,
            texture.tiles,
        ),
    )
}

/// The image of a glow map from [`verdant_plants::texture::render_glow`], with mip maps.
pub fn glow_image(rgba: &[u8], size: u32, tiles: bool) -> Image {
    image(&[rgba], size, TextureFormat::Rgba8UnormSrgb, false, tiles)
}

/// The PBR material of one plant part. `glow` is its glow map, for a glow pattern that
/// has one.
pub fn standard_material(
    spec: &MaterialSpec,
    color: Handle<Image>,
    normal: Handle<Image>,
    glow: Option<Handle<Image>>,
) -> StandardMaterial {
    let emissive = if spec.glow.is_on() {
        let [r, g, b] = spec.glow.color;
        Color::srgb(r, g, b).to_linear() * spec.glow.strength
    } else {
        LinearRgba::BLACK
    };
    StandardMaterial {
        emissive,
        emissive_texture: glow.filter(|_| spec.glow.is_on()),
        base_color_texture: Some(color),
        normal_map_texture: Some(normal),
        perceptual_roughness: spec.roughness,
        metallic: 0.0,
        reflectance: 0.35,
        alpha_mode: if spec.texture.masked() {
            AlphaMode::Mask(0.5)
        } else {
            AlphaMode::Opaque
        },
        // Thin parts show both faces but keep their own normals: the generator rounds the
        // normals of a crown so that it shades as one volume.
        cull_mode: if spec.thin { None } else { Some(Face::Back) },
        double_sided: false,
        diffuse_transmission: spec.translucency(),
        ..default()
    }
}
