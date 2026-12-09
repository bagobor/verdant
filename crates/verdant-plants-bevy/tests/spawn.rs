//! Plants grown from components in an app without a window or a GPU.

use std::time::{Duration, Instant};

use bevy::{asset::AssetPlugin, image::ImagePlugin, mesh::MeshPlugin, prelude::*};
use verdant_plants::plant::{Lod, PlantKind, generate};
use verdant_plants_bevy::{
    spawn::{GrownPlant, PlantPart, PlantsPlugin, VerdantPlant, preset_index},
    wind::PlantMaterial,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        MeshPlugin,
        ImagePlugin::default(),
        PlantsPlugin {
            texture_size: 32,
            ..default()
        },
    ));
    app
}

/// Runs frames until every plant shows what its component asks for.
fn settle(app: &mut App) {
    let start = Instant::now();
    loop {
        app.update();
        let waiting = app
            .world_mut()
            .query_filtered::<(), (With<VerdantPlant>, Without<GrownPlant>)>()
            .iter(app.world())
            .count();
        if waiting == 0 {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "plants never grew"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn parts(world: &mut World, plant: Entity) -> Vec<Entity> {
    let Some(children) = world.get::<Children>(plant) else {
        return Vec::new();
    };
    let children: Vec<Entity> = children.iter().collect();
    children
        .into_iter()
        .filter(|c| world.get::<PlantPart>(*c).is_some())
        .collect()
}

fn grass() -> VerdantPlant {
    VerdantPlant::named(PlantKind::Grass, "lawn", 3).expect("a lawn tuft preset")
}

#[test]
fn a_plant_grows_its_parts_as_children() {
    let mut app = app();
    let entity = app.world_mut().spawn(grass()).id();
    settle(&mut app);

    let expected = generate(&grass().spec);
    let world = app.world_mut();
    let grown = world.get::<GrownPlant>(entity).expect("grown").clone();
    assert_eq!(grown.height, expected.height);
    assert_eq!(grown.triangles, expected.triangle_count());
    let parts = parts(world, entity);
    assert_eq!(parts.len(), expected.parts.len());
    for (part, made) in parts.iter().zip(&expected.parts) {
        assert_eq!(world.get::<PlantPart>(*part).unwrap().name, made.name);
        assert!(world.get::<Mesh3d>(*part).is_some());
        assert!(world.get::<MeshMaterial3d<PlantMaterial>>(*part).is_some());
    }
}

#[test]
fn a_changed_plant_grows_again_and_keeps_other_children() {
    let mut app = app();
    let entity = app.world_mut().spawn(grass()).id();
    let own = app.world_mut().spawn(Name::new("label")).id();
    app.world_mut().entity_mut(entity).add_child(own);
    settle(&mut app);
    let before = parts(app.world_mut(), entity);

    let tree = VerdantPlant::named(PlantKind::Tree, "birch", 9)
        .unwrap()
        .with_lod(Lod::levels(4)[3]);
    *app.world_mut().get_mut::<VerdantPlant>(entity).unwrap() = tree.clone();
    settle(&mut app);

    let world = app.world_mut();
    let after = parts(world, entity);
    assert!(
        before.iter().all(|e| world.get_entity(*e).is_err()),
        "old parts left"
    );
    let expected = generate(&tree.spec).at_lod(&tree.lod);
    assert_eq!(after.len(), expected.parts.len());
    let grown = world.get::<GrownPlant>(entity).unwrap();
    assert_eq!(grown.triangles, expected.triangle_count());
    // A level keeps the full plant's height.
    assert_eq!(grown.height, generate(&tree.spec).height);
    assert!(world.get_entity(own).is_ok());
    assert_eq!(world.get::<ChildOf>(own).unwrap().parent(), entity);
}

#[test]
fn a_part_can_be_drawn_in_a_material_of_ones_own() {
    let mut app = app();
    // A game has these from Bevy's PBR plugin, which needs a GPU.
    app.init_asset::<StandardMaterial>();
    let mine = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial::default());
    let plant = grass();
    let first = generate(&plant.spec).parts[0].name;
    let entity = app
        .world_mut()
        .spawn(plant.with_material(first, mine.clone()))
        .id();
    settle(&mut app);

    let world = app.world_mut();
    for part in parts(world, entity) {
        let name = world.get::<PlantPart>(part).unwrap().name;
        let own = world.get::<MeshMaterial3d<StandardMaterial>>(part);
        let generated = world.get::<MeshMaterial3d<PlantMaterial>>(part);
        if name == first {
            assert_eq!(own.map(|m| m.0.id()), Some(mine.id()));
            assert!(generated.is_none());
        } else {
            assert!(own.is_none() && generated.is_some());
        }
    }
}

#[test]
fn a_plant_taken_off_takes_its_parts_along() {
    let mut app = app();
    let entity = app.world_mut().spawn(grass()).id();
    let own = app.world_mut().spawn(Name::new("label")).id();
    app.world_mut().entity_mut(entity).add_child(own);
    settle(&mut app);
    let grown = parts(app.world_mut(), entity);
    assert!(!grown.is_empty());

    // One taken off when grown, one while it still grows.
    app.world_mut().entity_mut(entity).remove::<VerdantPlant>();
    let growing = app.world_mut().spawn(grass()).id();
    app.update();
    app.world_mut().entity_mut(growing).remove::<VerdantPlant>();
    for _ in 0..3 {
        app.update();
    }

    let world = app.world_mut();
    assert!(grown.iter().all(|e| world.get_entity(*e).is_err()));
    assert!(parts(world, entity).is_empty());
    assert!(world.get::<GrownPlant>(entity).is_none());
    assert!(world.get_entity(own).is_ok());
    assert!(parts(world, growing).is_empty());
    assert!(world.get::<GrownPlant>(growing).is_none());
}

#[test]
fn plants_of_one_preset_share_their_textures() {
    let mut app = app();
    let a = app.world_mut().spawn(grass()).id();
    let mut other = grass();
    other.spec.seed = 4;
    let b = app.world_mut().spawn(other).id();
    settle(&mut app);

    let world = app.world_mut();
    let color = |world: &mut World, plant: Entity| {
        let part = parts(world, plant)[0];
        let material = world
            .get::<MeshMaterial3d<PlantMaterial>>(part)
            .unwrap()
            .0
            .clone();
        let materials = world.resource::<Assets<PlantMaterial>>();
        materials
            .get(&material)
            .unwrap()
            .base
            .base_color_texture
            .clone()
            .unwrap()
    };
    let (ca, cb) = (color(world, a), color(world, b));
    assert_eq!(ca.id(), cb.id());
}

#[test]
fn presets_are_found_by_name() {
    assert_eq!(preset_index(PlantKind::Tree, "Willow"), Some(5));
    // An exact name before one that only contains it.
    assert_eq!(preset_index(PlantKind::Tree, "willow"), Some(5));
    assert_eq!(preset_index(PlantKind::Tree, "moon"), Some(6));
    assert_eq!(preset_index(PlantKind::Conifer, "scots"), Some(4));
    assert_eq!(preset_index(PlantKind::Tree, "baobab"), None);
    assert_eq!(preset_index(PlantKind::Tree, " "), None);
}
