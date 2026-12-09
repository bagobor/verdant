//! A grove of plants spawned as components with `PlantsPlugin`.
//!
//! ```text
//! cargo run --release -p verdant-plants-bevy --example grove
//! cargo run --release -p verdant-plants-bevy --example grove -- --screenshot grove.png
//! ```
//!
//! Space grows every plant again from a new seed. `--screenshot <file>` renders off
//! screen, with no window, saves the picture once every plant has grown and quits.

use std::path::PathBuf;

use bevy::{
    camera::RenderTarget,
    light::CascadeShadowConfigBuilder,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
};
use verdant_plants::plant::PlantKind;
use verdant_plants_bevy::{
    spawn::{GrownPlant, PlantsPlugin, VerdantPlant},
    wind::Wind,
};

/// Kind, preset and place of every plant.
const GROVE: [(PlantKind, &str, f32, f32); 7] = [
    (PlantKind::Tree, "oak", -5.0, -6.0),
    (PlantKind::Tree, "birch", 4.5, -7.0),
    (PlantKind::Conifer, "scots", 9.0, -12.0),
    (PlantKind::Bush, "berry", -1.5, -1.5),
    (PlantKind::Flower, "poppy", 1.2, 1.5),
    (PlantKind::Fern, "forest", -3.2, 0.5),
    (PlantKind::Grass, "meadow", 2.8, -0.5),
];

#[derive(Resource)]
struct Shot {
    path: Option<PathBuf>,
    target: Option<Handle<Image>>,
    frames_grown: u32,
    taken: bool,
}

fn main() {
    let mut path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => match args.next() {
                Some(file) => path = Some(PathBuf::from(file)),
                None => {
                    eprintln!("--screenshot needs a file");
                    std::process::exit(2);
                }
            },
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }

    // The shaders are in the repository's assets folder, two up from this crate.
    let assets = AssetPlugin {
        file_path: "../../assets".into(),
        ..default()
    };
    let mut app = App::new();
    if path.is_some() {
        app.add_plugins(
            DefaultPlugins
                .set(assets)
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: bevy::window::ExitCondition::DontExit,
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>(),
        )
        .add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
    } else {
        app.add_plugins(DefaultPlugins.set(assets));
    }
    app.add_plugins(PlantsPlugin::default())
        .insert_resource(ClearColor(Color::srgb(0.62, 0.75, 0.9)))
        .insert_resource(Wind {
            strength: 0.8,
            ..default()
        })
        .insert_resource(Shot {
            path,
            target: None,
            frames_grown: 0,
            taken: false,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, (reseed, screenshot))
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut shot: ResMut<Shot>,
) {
    for (i, (kind, name, x, z)) in GROVE.into_iter().enumerate() {
        let plant = VerdantPlant::named(kind, name, 1 + i as u32).expect("a preset");
        commands.spawn((
            plant,
            Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(i as f32)),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(80.0, 80.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.32, 0.42, 0.22))),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 11_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 2.3, -0.85, 0.0)),
        CascadeShadowConfigBuilder {
            maximum_distance: 60.0,
            first_cascade_far_bound: 10.0,
            ..default()
        }
        .build(),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.78, 0.86, 1.0),
        brightness: 900.0,
        ..default()
    });
    let mut camera = commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 4.0, 15.0).looking_at(Vec3::new(0.0, 3.5, -4.0), Vec3::Y),
    ));
    if shot.path.is_some() {
        let target = images.add(Image::new_target_texture(
            1600,
            900,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        camera.insert(RenderTarget::Image(target.clone().into()));
        shot.target = Some(target);
    }
}

/// Space: every plant again, from a new seed.
fn reseed(keys: Res<ButtonInput<KeyCode>>, mut plants: Query<&mut VerdantPlant>) {
    if keys.just_pressed(KeyCode::Space) {
        for mut plant in &mut plants {
            plant.spec.seed = plant.spec.seed.wrapping_add(100);
        }
    }
}

/// With `--screenshot`: the picture, a little after every plant has grown, then quit.
fn screenshot(
    mut commands: Commands,
    mut shot: ResMut<Shot>,
    waiting: Query<(), (With<VerdantPlant>, Without<GrownPlant>)>,
) {
    let (Some(path), Some(target)) = (shot.path.clone(), shot.target.clone()) else {
        return;
    };
    if !waiting.is_empty() || shot.taken {
        return;
    }
    // Shaders and textures reach the GPU some frames after the meshes appear.
    shot.frames_grown += 1;
    if shot.frames_grown < 60 {
        return;
    }
    shot.taken = true;
    commands
        .spawn(Screenshot::image(target))
        .observe(move |captured: On<ScreenshotCaptured>| {
            save_to_disk(path.clone())(captured);
            // Leaving through `AppExit` can hang while the render thread shuts down.
            std::process::exit(0);
        });
}
