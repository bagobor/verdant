//! Writes a plant as a binary glTF (`.glb`) file: one mesh with a primitive per part,
//! PBR materials, and the colour and normal textures embedded as PNGs.
//!
//! The wind weights go into the custom vertex attribute `_WIND` (or `COLOR_0` for
//! engines that only read standard attributes), and the node's `extras` hold the plant's
//! wind response and the full [`PlantSpec`](crate::plant::PlantSpec) it was built from.

use std::{io, path::Path};

use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use serde_json::{Value, json};

use crate::{
    plant::Plant,
    texture::{self, TextureSpec},
};

#[derive(Clone, Debug)]
pub struct ExportOptions {
    /// Width and height of the textures, pixels.
    pub texture_size: u32,
    /// Store the wind weights as `COLOR_0` instead of `_WIND`.
    pub wind_as_color: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            texture_size: 512,
            wind_as_color: false,
        }
    }
}

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

#[derive(Default)]
struct Document {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Document {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let mut view =
            json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len() });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    fn floats<const N: usize>(&mut self, data: &[[f32; N]], bounds: bool) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        let kind = match N {
            2 => "VEC2",
            3 => "VEC3",
            _ => "VEC4",
        };
        let mut accessor = json!({ "bufferView": view, "componentType": FLOAT, "count": data.len(), "type": kind });
        if bounds {
            let mut lo = [f32::MAX; N];
            let mut hi = [f32::MIN; N];
            for v in data {
                for i in 0..N {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
            accessor["min"] = json!(lo.as_slice());
            accessor["max"] = json!(hi.as_slice());
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.accessors.push(json!({
            "bufferView": view, "componentType": UNSIGNED_INT, "count": data.len(), "type": "SCALAR"
        }));
        self.accessors.len() - 1
    }
}

fn png(rgba: &[u8], size: u32) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(rgba, size, size, ExtendedColorType::Rgba8)
        .map_err(io::Error::other)?;
    Ok(out)
}

/// The plant as the bytes of a `.glb` file.
pub fn glb(plant: &Plant, options: &ExportOptions) -> io::Result<Vec<u8>> {
    let mut doc = Document::default();
    let mut images = Vec::new();
    let mut samplers = Vec::new();
    let mut textures = Vec::new();
    let mut materials = Vec::new();
    let mut primitives = Vec::new();
    // Parts with the same texture share its images: (spec, colour texture, normal texture).
    let mut rendered: Vec<(&TextureSpec, usize, usize)> = Vec::new();
    let wind_attribute = if options.wind_as_color {
        "COLOR_0"
    } else {
        "_WIND"
    };

    for part in &plant.parts {
        let spec = &part.material.texture;
        let (color, normal) = match rendered.iter().find(|(s, ..)| *s == spec) {
            Some(&(_, color, normal)) => (color, normal),
            None => {
                let data = texture::render(spec, options.texture_size);
                let wrap = if data.tiles { 10497 } else { 33071 };
                samplers.push(
                    json!({ "magFilter": 9729, "minFilter": 9987, "wrapS": wrap, "wrapT": wrap }),
                );
                let sampler = samplers.len() - 1;
                let mut add = |pixels: &[u8], suffix: &str| -> io::Result<usize> {
                    let view = doc.view(&png(pixels, data.size)?, None);
                    images.push(json!({
                        "name": format!("{}_{}_{suffix}", part.name, spec.name()),
                        "mimeType": "image/png",
                        "bufferView": view,
                    }));
                    textures.push(json!({ "sampler": sampler, "source": images.len() - 1 }));
                    Ok(textures.len() - 1)
                };
                let color = add(&data.rgba, "color")?;
                let normal = add(&data.normal, "normal")?;
                rendered.push((spec, color, normal));
                (color, normal)
            }
        };

        let mut material = json!({
            "name": part.name,
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": color },
                "metallicFactor": 0.0,
                "roughnessFactor": part.material.roughness,
            },
            "normalTexture": { "index": normal },
            "doubleSided": part.material.thin,
        });
        if spec.masked() {
            material["alphaMode"] = json!("MASK");
            material["alphaCutoff"] = json!(0.5);
        }
        materials.push(material);

        let mesh = &part.mesh;
        let position = doc.floats(&mesh.positions, true);
        let normal = doc.floats(&mesh.normals, false);
        let uv = doc.floats(&mesh.uvs, false);
        let wind = doc.floats(&mesh.wind, false);
        let indices = doc.indices(&mesh.indices);
        let mut attributes = json!({ "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv });
        attributes[wind_attribute] = json!(wind);
        primitives.push(json!({
            "attributes": attributes,
            "indices": indices,
            "material": materials.len() - 1,
            "mode": 4,
        }));
    }

    let name = format!("{}_{}", plant.spec.kind().slug(), plant.spec.seed);
    let root = json!({
        "asset": { "version": "2.0", "generator": concat!("verdant ", env!("CARGO_PKG_VERSION")) },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{
            "name": name,
            "mesh": 0,
            "extras": { "verdant": {
                "height": plant.height,
                "radius": plant.radius,
                "mass": plant.mass,
                "wind": plant.wind,
                "wind_attribute": wind_attribute,
                "spec": plant.spec,
            } },
        }],
        "meshes": [{ "name": name, "primitives": primitives }],
        "materials": materials,
        "textures": textures,
        "images": images,
        "samplers": samplers,
        "accessors": doc.accessors,
        "bufferViews": doc.views,
        "buffers": [{ "byteLength": doc.bin.len() }],
    });

    let mut text = serde_json::to_vec(&root).map_err(io::Error::other)?;
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut bin = doc.bin;
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    Ok(out)
}

/// Writes the plant to `path`, creating the folder if needed.
pub fn write_glb(plant: &Plant, path: &Path, options: &ExportOptions) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, glb(plant, options)?)
}
