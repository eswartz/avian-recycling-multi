use std::time::Duration;

use avian3d::prelude::*;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin};
use bevy::dev_tools::diagnostics_overlay::DiagnosticsOverlay;
use bevy::diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin};
use bevy::input::common_conditions::input_just_pressed;
use bevy::mesh::PlaneMeshBuilder;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use bevy::world_serialization::WorldInstanceReady;
use log::info;

#[derive(Component)]
struct WorldMarker;

fn main() -> AppExit {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins,
        FreeCameraPlugin,
        PhysicsPlugins::default(),
        PhysicsDiagnosticsPlugin,
        PhysicsDiagnosticsUiPlugin,
        FrameTimeDiagnosticsPlugin::default(),
        LogDiagnosticsPlugin::default(),
    ))
    .insert_resource(PhysicsDiagnosticsUiSettings {
        enabled: true,
        ..default()
    })
    .add_plugins(avian3d::debug_render::PhysicsDebugPlugin::default())
    .insert_gizmo_config(
        PhysicsGizmos::default(),
        GizmoConfig {
            enabled: false,
            ..default()
        },
    )
    ;

    app.insert_state(ProgramState::default())
        .add_systems(Startup, setup)
        .add_systems(OnEnter(ProgramState::InGame), make_world)
        // .add_systems(
        //     Update,
        //     start_scene.run_if(input_just_pressed(KeyCode::Space)),
        // )
        .add_systems(
            FixedPreUpdate,
            update.run_if(in_state(ProgramState::InGame)),
        )
    ;

    app.run()
}


fn start_scene(mut commands: Commands) {
    commands.set_state(ProgramState::InGame);
}

fn setup(mut commands: Commands) {
    // If not set up in Update above...
    start_scene(commands.reborrow());

    commands.spawn(DiagnosticsOverlay::fps());

    commands.spawn((
        WorldMarker,
        Visibility::Inherited,
        Transform::IDENTITY,
        children![
            (
                DirectionalLight {
                    illuminance: 5000.0,
                    shadow_maps_enabled: true,
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, 5.0, 0.0))
                    .looking_at(Vec3::ZERO, Vec3::Y),
            ),
            (
                Camera3d::default(),
                Transform::from_translation(Vec3::new(0.0, 25.0, 100.0))
                    .looking_at(Vec3::ZERO, Vec3::Y),
                FreeCamera::default(),
            )
        ],
    ));
}

#[derive(States, Reflect, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[states(scoped_entities)]
#[reflect(State, Default)]
#[type_path = "game"]
pub enum ProgramState {
    #[default]
    Initializing,
    InGame,
    Teardown,
}

#[derive(Component)]
struct Target;
#[derive(Component)]
struct Thing;

fn make_world(
    mut commands: Commands,
    world_q: Single<Entity, With<WorldMarker>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let world = *world_q;

    commands.insert_resource(Gravity(Vec3::new(0.0, -9.8, 0.0)));

    // Floor
    let floor_mesh = PlaneMeshBuilder::from_size(Vec2::splat(100.0))
        .subdivisions(256)
        .build();
    commands.spawn((
        ChildOf(world),
        WorldAssetRoot(assets.load("blob_surface.glb#Scene0")),
        Transform::from_xyz(0.0, -3.0, 0.0).with_scale(Vec3::splat(10.0)),
        Friction::new(0.75),
        RigidBody::Static,
    ))
    .observe(|event: On<WorldInstanceReady>, mut commands: Commands| {
        commands.entity(event.entity).insert(
            ColliderConstructorHierarchy::new(
            ColliderConstructor::TrimeshFromMesh)
        );
    })
    ;

    // Target
    commands.spawn((
        ChildOf(world),
        Target,
        Mesh3d(meshes.add(Sphere::default())),
        MeshMaterial3d(mats.add(Color::hsla(0.0, 1.0, 1.0, 1.0))),
        Transform::IDENTITY,
        Collider::sphere(1.0),
        Friction::new(0.75),
        Mass(10.0),
        RigidBody::Dynamic,
    ));

    // Followers
    let sphere = meshes.add(Sphere::new(1.0));
    for z in -10..10 {
        for x in -10..10 {
            let pos = Vec3::new((x as f32) * 2.0, 1.0, (z as f32) * 2.0);
            commands.spawn((
                ChildOf(world),
                Thing,
                Mass(1.0),
                Mesh3d(sphere.clone()),
                MeshMaterial3d(mats.add(Color::hsl(((x*z) % 360) as f32, 1.0, 1.0))),
                Transform::from_translation(pos),
                // Collider::cuboid(1.0, 1.0, 1.0),
                Collider::sphere(1.0),
                RigidBody::Dynamic,
            ));
        }
    }
}

fn update(
    mut commands: Commands,
    time: Res<Time<Physics>>,
    mut target_q: Single<Forces, (With<Target>, Without<Thing>)>,
    mut thing_q: Query<(Entity, Forces), With<Thing>>,
) {
    // Move target around in a circle
    let mut target_forces = target_q.into_inner();
    let target_pos = target_forces.position();

    let (tx, tz) = time.elapsed_secs().sin_cos();
    let target_target = Vec3::new(tx * 10.0, 5.0, tz * 10.0);
    let target_offs = target_target - target_pos;
    target_forces.apply_linear_impulse(target_offs);

    // Have followers track.
    for (ent, mut thing_forces) in thing_q.iter_mut() {
        let thing_pos = thing_forces.position();
        let dir = (target_pos - thing_pos).normalize_or_zero();
        thing_forces.apply_linear_impulse(dir);
    }
}
