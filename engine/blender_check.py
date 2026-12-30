# Checks a plant exported with `verdant export --wind-bake` in Blender: the file loads,
# the animation plays, and the vertices are where the wind puts them.
#
#   /Applications/Blender.app/Contents/MacOS/Blender -b --python engine/blender_check.py -- oak.glb willow.glb
#
# The wind here is a second port of the Rust one (verdant_plants::wind), in numpy. It is
# checked against engine/wind_samples.json first, then used to say where each vertex of
# each file should be at each keyframe looked at. The files have to hold `_WIND` and the
# limb attributes (no --wind-uvs) and one level (--lods 1): Blender brings in every level
# of a file as an object of its own, all in one place.
import json
import os
import struct
import sys

import numpy as np

TAU = 6.2831853


def wind_offset(position, normal, weights, limb, response, height, wind, time, origin=(0.0, 0.0, 0.0), plant=None):
    """How far the wind moves vertices, metres. Arrays are one row per vertex; `limb`
    is xx, yy, zz, xy, xz, yz."""
    strength = wind["strength"]
    if strength <= 0.0:
        return np.zeros_like(position)
    d = np.array([np.cos(wind["direction"]), 0.0, np.sin(wind["direction"])])
    side = np.array([-d[2], 0.0, d[0]])
    origin = np.asarray(origin, dtype=np.float64)
    along, across = origin @ d, origin @ side
    k = wind["gust_scale"]
    roll = time * wind["gust_speed"]
    wave = 0.6 * np.sin(along * k - roll) + 0.4 * np.sin(along * k * 0.43 + across * k * 0.71 - roll * 0.67 + 1.7)
    gusty = strength * max(1.0 + wind["gust"] * wave, 0.0)
    if plant is None:
        hashed = np.sin(origin[0] * 12.9898 + origin[2] * 78.233) * 43758.5453
        plant = (hashed - np.floor(hashed)) * TAU

    rate = response.get("rate", 1.0)
    limbs = response.get("limbs", False)
    rock = 1.0 + 0.18 * np.sin(time * 1.3 * rate + plant)
    offset = d[None, :] * (gusty * rock * response["bend"] * height * weights[:, 0] ** 2)[:, None]
    lean = offset.copy()

    phase = weights[:, 3] * TAU + plant
    swaying = 1.0 + 0.6 * np.tanh((gusty - 1.0) / 0.6) if (limbs and gusty > 1.0) else gusty
    swing = (
        d[None, :] * (0.7 * np.sin(time * 1.9 * rate + phase))[:, None]
        + side[None, :] * (0.5 * np.sin(time * 1.4 * rate + phase * 1.7))[:, None]
    )
    swing[:, 1] += 0.3 * np.sin(time * 2.3 * rate + phase * 0.6)
    xx, yy, zz, xy, xz, yz = (limb[:, i] for i in range(6))
    turned = np.stack(
        [
            xx * swing[:, 0] + xy * swing[:, 1] + xz * swing[:, 2],
            xy * swing[:, 0] + yy * swing[:, 1] + yz * swing[:, 2],
            xz * swing[:, 0] + yz * swing[:, 1] + zz * swing[:, 2],
        ],
        axis=1,
    )
    offset += (swing * weights[:, 1:2] - turned) * (response["sway"] * height * swaying)

    flutter = weights[:, 2] * response["flutter"] * min(gusty, 3.0)
    jitter = position @ np.array([9.0, 13.0, 7.0])
    offset += normal * (flutter * np.sin(time * 11.0 + phase * 3.0 + jitter))[:, None]
    offset += d[None, :] * (flutter * 0.5 * np.sin(time * 8.3 + phase * 5.0 + jitter * 0.7))[:, None]

    h = np.maximum(weights[:, 0] * height, 0.0001)
    over = lean if limbs else offset
    over_x, over_z = over[:, 0].copy(), over[:, 2].copy()
    u = np.hypot(over_x, over_z) / h
    bent = u > 1e-4
    v = np.minimum(u, 0.5)
    past = u - v
    across_arc = np.sin(v) ** 2 + past * np.sin(2.0 * v)
    up = 0.5 * np.sin(2.0 * v) + past * np.cos(2.0 * v)
    safe = np.where(bent, u, 1.0)
    less = np.where(bent, 1.0 - across_arc / (safe * safe), 0.0)
    offset[:, 0] -= over_x * less
    offset[:, 2] -= over_z * less
    offset[:, 1] -= np.where(bent, h * (1.0 - up / safe), 0.0)
    return offset


def looped_offset(args, response, height, wind, time, seconds):
    """The wind as the bake plays it: over the loop's last stretch it turns into the wind
    a loop earlier, so that the end meets the beginning (wind::bake in the Rust code)."""
    blend = min(1.0, seconds / 4.0)
    now = wind_offset(*args, response, height, wind, time)
    into = (time - (seconds - blend)) / blend
    if into <= 0.0:
        return now
    share = into * into * (3.0 - 2.0 * into)
    return now * (1.0 - share) + wind_offset(*args, response, height, wind, time - seconds) * share


def check_samples():
    """The numpy wind against the sample file the Rust wind wrote."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "wind_samples.json")
    samples = json.load(open(path))
    worst, count = 0.0, 0
    for case in samples["cases"]:
        for vertex in case["vertices"]:
            row = lambda name: np.array([vertex[name]], dtype=np.float64)
            offset = wind_offset(
                row("position"),
                row("normal"),
                row("weights"),
                row("limb"),
                vertex["plant"]["response"],
                vertex["plant"]["height"],
                case["wind"],
                case["time"],
                case["origin"],
                plant=case["moment"]["plant"],
            )
            worst = max(worst, float(np.abs(offset[0] - np.array(vertex["offset"])).max()))
            count += 1
    print(f"numpy wind against wind_samples.json: {count} samples, worst {worst * 1000:.4f} mm")
    assert worst < 2e-5, "the numpy wind is not the Rust wind"


def read_glb(path):
    data = open(path, "rb").read()
    length = struct.unpack_from("<I", data, 12)[0]
    root = json.loads(data[20 : 20 + length])
    start = 20 + length + 8

    def accessor(index):
        a = root["accessors"][index]
        view = root["bufferViews"][a["bufferView"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        kind = {5126: "<f4", 5125: "<u4"}[a["componentType"]]
        return np.frombuffer(data, kind, a["count"] * width, start + view.get("byteOffset", 0)).reshape(-1, width)

    parts = {name: [] for name in ("POSITION", "NORMAL", "_WIND", "_LIMB_DIAGONAL", "_LIMB_ACROSS")}
    for primitive in root["meshes"][0]["primitives"]:
        for name, rows in parts.items():
            rows.append(accessor(primitive["attributes"][name]))
    position, normal, weights, diagonal, across = (np.concatenate(rows).astype(np.float64) for rows in parts.values())
    return root, position, normal, weights, np.concatenate([diagonal, across], axis=1)


def check_file(path):
    import bpy

    root, position, normal, weights, limb = read_glb(path)
    verdant = root["nodes"][0]["extras"]["verdant"]
    baked = verdant["wind_bake"]
    seconds, frames, fps = baked["seconds"], baked["frames"], baked["fps"]
    args = (position, normal, weights, limb)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    # Keyframes on whole frames: the importer places them by the scene's rate.
    scene.render.fps = round(fps)
    bpy.ops.import_scene.gltf(filepath=path)
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    assert len(meshes) == 1, f"{path}: {len(meshes)} mesh objects"
    plant = meshes[0]
    keys = plant.data.shape_keys
    assert keys is not None, f"{path}: no shape keys"
    assert len(keys.key_blocks) == baked["targets"] + 1, f"{path}: {len(keys.key_blocks)} shape keys"
    action = keys.animation_data.action if keys.animation_data else None
    assert action is not None, f"{path}: the shape keys are not animated"
    first, last = action.frame_range
    assert abs((last - first) - frames) < 1e-3, f"{path}: the action runs {first} to {last}"

    def shown(frame):
        """The plant's vertices at a frame, in the file's axes (Y up)."""
        scene.frame_set(int(round(first + frame)))
        graph = bpy.context.evaluated_depsgraph_get()
        mesh = plant.evaluated_get(graph).to_mesh()
        at = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", at)
        plant.evaluated_get(graph).to_mesh_clear()
        world = np.array(plant.matrix_world)
        at = at.reshape(-1, 3).astype(np.float64) @ world[:3, :3].T + world[:3, 3]
        return np.stack([at[:, 0], at[:, 2], -at[:, 1]], axis=1)

    # Blender keeps the file's vertices and their order: the rest pose is the file's.
    for block in keys.key_blocks:
        block.value = 0.0
    assert len(plant.data.vertices) == len(position), f"{path}: {len(plant.data.vertices)} vertices, the file has {len(position)}"

    looked = sorted(set(list(range(0, frames, max(frames // 24, 1))) + [frames - 2, frames - 1, frames]))
    blend = min(1.0, seconds / 4.0)
    squares, worst, count = 0.0, 0.0, 0
    plain_squares, plain_worst, plain_count = 0.0, 0.0, 0
    furthest = 0.0
    start = None
    for frame in looked:
        time = frame / fps
        moved = shown(frame) - position
        if frame == 0:
            start = moved
        off = np.linalg.norm(moved - looped_offset(args, verdant["wind"], verdant["height"], baked["wind"], time, seconds), axis=1)
        squares += float((off**2).sum())
        worst = max(worst, float(off.max()))
        count += len(off)
        furthest = max(furthest, float(np.linalg.norm(moved, axis=1).max()))
        if time <= seconds - blend:
            # Before the last stretch the loop is the wind itself.
            off = np.linalg.norm(moved - wind_offset(*args, verdant["wind"], verdant["height"], baked["wind"], time), axis=1)
            plain_squares += float((off**2).sum())
            plain_worst = max(plain_worst, float(off.max()))
            plain_count += len(off)
    closes = float(np.linalg.norm(shown(frames) - position - start, axis=1).max())
    size = os.path.getsize(path)
    print(
        f"{os.path.basename(path)}: {len(position)} vertices, {size / 1e6:.2f} MB, {baked['targets']} shape keys, "
        f"{frames} frames at {fps:g} fps; the plant moves up to {furthest * 100:.1f} cm\n"
        f"   against the looped wind, {len(looked)} keyframes: rms {np.sqrt(squares / count) * 1000:.3f} mm, worst {worst * 1000:.3f} mm\n"
        f"   against the wind itself, before the last {blend:g} s: rms {np.sqrt(plain_squares / max(plain_count, 1)) * 1000:.3f} mm, worst {plain_worst * 1000:.3f} mm\n"
        f"   last keyframe against the first: {closes * 1000:.4f} mm; the file says rms {baked['error']['rms'] * 1000:.3f} mm, worst {baked['error']['worst'] * 1000:.3f} mm"
    )


if __name__ == "__main__":
    check_samples()
    files = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    for file in files:
        check_file(file)
