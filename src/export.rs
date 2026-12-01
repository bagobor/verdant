//! Writes a plant as a binary glTF (`.glb`) file: one mesh with a primitive per part,
//! PBR materials, and the colour and normal textures embedded as PNGs.
//!
//! The wind weights go into the custom vertex attribute `_WIND` (or `COLOR_0` for
//! engines that only read standard attributes) and the limb matrix
//! ([`Limb`](crate::meshdata::Limb)) into `_LIMB_DIAGONAL` (xx, yy, zz) and `_LIMB_ACROSS`
//! (xy, xz, yz); the node's `extras` hold the plant's wind response and the full
//! [`PlantSpec`](crate::plant::PlantSpec) it was built from.
//!
//! Levels of detail ([`Lod`]) are further meshes in the same file that share the
//! materials and textures of the full one, tied together with the `MSFT_lod` extension,
//! or a file each ([`ExportOptions::lod_files`]).

use std::{
    io,
    path::{Path, PathBuf},
};

use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use serde_json::{Value, json};

use crate::{
    plant::{Lod, Plant},
    texture::{self, TextureSpec},
};

#[derive(Clone, Debug)]
pub struct ExportOptions {
    /// Width and height of the textures, pixels.
    pub texture_size: u32,
    /// Store the wind weights as `COLOR_0` instead of `_WIND`.
    pub wind_as_color: bool,
    /// Number of levels of detail, the full plant included (1 to 6); 1 writes the full
    /// plant only.
    pub lods: usize,
    /// Write each lower level to a file of its own (`name_lod1.glb`, ...) instead of
    /// into the same file. Only [`write_glb`] looks at this.
    pub lod_files: bool,
    /// Also write the plant's parameters next to the model, as `name.json`. Only
    /// [`write_glb`] looks at this.
    pub params_file: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            texture_size: 512,
            wind_as_color: false,
            lods: 4,
            lod_files: false,
            params_file: false,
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

/// The plant as the bytes of a `.glb` file, with [`ExportOptions::lods`] levels of
/// detail in it. `plant` has to be the full plant.
pub fn glb(plant: &Plant, options: &ExportOptions) -> io::Result<Vec<u8>> {
    let levels: Vec<(Lod, Plant)> = Lod::levels(options.lods)
        .into_iter()
        .map(|lod| (lod, plant.at_lod(&lod)))
        .collect();
    glb_levels(&levels, options)
}

/// One `.glb` holding `levels`, the most detailed first.
pub fn glb_levels(levels: &[(Lod, Plant)], options: &ExportOptions) -> io::Result<Vec<u8>> {
    let Some((_, plant)) = levels.first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no level to export",
        ));
    };
    let mut doc = Document::default();
    let mut images = Vec::new();
    let mut samplers = Vec::new();
    let mut textures = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    // Levels share the material of a part, and parts with the same texture share its
    // images: (spec, colour texture, normal texture).
    let mut material_of: Vec<(&str, usize)> = Vec::new();
    let mut rendered: Vec<(&TextureSpec, usize, usize)> = Vec::new();
    let wind_attribute = if options.wind_as_color {
        "COLOR_0"
    } else {
        "_WIND"
    };
    let name = format!("{}_{}", plant.spec.kind().slug(), plant.spec.seed);
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut summary = Vec::new();

    for (index, (lod, level)) in levels.iter().enumerate() {
        let mut primitives = Vec::new();
        for part in &level.parts {
            let material = match material_of.iter().find(|(n, _)| *n == part.name) {
                Some(&(_, material)) => material,
                None => {
                    let spec = &part.material.texture;
                    let (color, normal) = match rendered.iter().find(|(s, ..)| *s == spec) {
                        Some(&(_, color, normal)) => (color, normal),
                        None => {
                            let data = texture::render(spec, options.texture_size);
                            let wrap = if data.tiles { 10497 } else { 33071 };
                            samplers.push(json!({
                                "magFilter": 9729, "minFilter": 9987, "wrapS": wrap, "wrapT": wrap
                            }));
                            let sampler = samplers.len() - 1;
                            let mut add = |pixels: &[u8], suffix: &str| -> io::Result<usize> {
                                let view = doc.view(&png(pixels, data.size)?, None);
                                images.push(json!({
                                    "name": format!("{}_{}_{suffix}", part.name, spec.name()),
                                    "mimeType": "image/png",
                                    "bufferView": view,
                                }));
                                textures.push(
                                    json!({ "sampler": sampler, "source": images.len() - 1 }),
                                );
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
                    material_of.push((part.name, materials.len() - 1));
                    materials.len() - 1
                }
            };

            let mesh = &part.mesh;
            let position = doc.floats(&mesh.positions, true);
            let normal = doc.floats(&mesh.normals, false);
            let uv = doc.floats(&mesh.uvs, false);
            let wind = doc.floats(&mesh.wind, false);
            let limb_diagonal = doc.floats(&mesh.limb_diagonal(), false);
            let limb_across = doc.floats(&mesh.limb_across(), false);
            let indices = doc.indices(&mesh.indices);
            let mut attributes = json!({
                "POSITION": position,
                "NORMAL": normal,
                "TEXCOORD_0": uv,
                "_LIMB_DIAGONAL": limb_diagonal,
                "_LIMB_ACROSS": limb_across,
            });
            attributes[wind_attribute] = json!(wind);
            primitives.push(json!({
                "attributes": attributes,
                "indices": indices,
                "material": material,
                "mode": 4,
            }));
        }
        // The names engines pair up into LOD groups on import.
        let level_name = if levels.len() > 1 {
            format!("{name}_LOD{index}")
        } else {
            name.clone()
        };
        meshes.push(json!({ "name": level_name, "primitives": primitives }));
        nodes.push(json!({ "name": level_name, "mesh": index }));
        summary.push(json!({
            "node": index,
            "triangles": level.triangle_count(),
            "mesh": lod.mesh,
            "keep": lod.keep,
            "screen_height": lod.screen_height,
            "simplify": lod.simplify,
        }));
    }

    nodes[0]["extras"] = json!({ "verdant": {
        "height": plant.height,
        "radius": plant.radius,
        "mass": plant.mass,
        "wind": plant.wind,
        "wind_attribute": wind_attribute,
        "limb_attributes": ["_LIMB_DIAGONAL", "_LIMB_ACROSS"],
        "lods": summary,
        "spec": plant.spec,
    } });
    let mut root = json!({
        "asset": { "version": "2.0", "generator": concat!("verdant ", env!("CARGO_PKG_VERSION")) },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "meshes": meshes,
        "materials": materials,
        "textures": textures,
        "images": images,
        "samplers": samplers,
        "accessors": doc.accessors,
        "bufferViews": doc.views,
        "buffers": [{ "byteLength": doc.bin.len() }],
    });
    if levels.len() > 1 {
        // MSFT_lod: the full plant is the node in the scene and lists the lower levels;
        // the coverage values say how much of the screen the plant fills when each
        // level, and at last nothing, takes over.
        nodes[0]["extensions"] =
            json!({ "MSFT_lod": { "ids": (1..levels.len()).collect::<Vec<_>>() } });
        nodes[0]["extras"]["MSFT_screencoverage"] = json!(
            levels
                .iter()
                .map(|(lod, _)| lod.screen_height * lod.screen_height)
                .collect::<Vec<_>>()
        );
        root["extensionsUsed"] = json!(["MSFT_lod"]);
    }
    root["nodes"] = json!(nodes);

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

/// Writes the plant to `path`, creating the folder if needed, and returns the files
/// written: the model, then one per lower level with [`ExportOptions::lod_files`]
/// (`name_lod1.glb`, ...), then the parameter file with [`ExportOptions::params_file`].
/// `plant` has to be the full plant.
pub fn write_glb(plant: &Plant, path: &Path, options: &ExportOptions) -> io::Result<Vec<PathBuf>> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut written = Vec::new();
    if options.lod_files {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        for (index, lod) in Lod::levels(options.lods).into_iter().enumerate() {
            let file = if index == 0 {
                path.to_path_buf()
            } else {
                path.with_file_name(format!("{stem}_lod{index}.glb"))
            };
            std::fs::write(&file, glb_levels(&[(lod, plant.at_lod(&lod))], options)?)?;
            written.push(file);
        }
    } else {
        std::fs::write(path, glb(plant, options)?)?;
        written.push(path.to_path_buf());
    }
    if options.params_file {
        let file = path.with_extension("json");
        plant.spec.save(&file)?;
        written.push(file);
    }
    Ok(written)
}
