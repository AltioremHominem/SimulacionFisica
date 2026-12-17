//! Manipulador industrial modular. Se dibuja en una capa propia para evitar recortes.
use crate::{
    Game,
    geometry::{Batch, tint},
};
use bevy::{
    core_pipeline::tonemapping::Tonemapping, math::vec3, pbr::NotShadowCaster, prelude::*,
    render::view::RenderLayers,
};
use simulacion::{AMBER, INK, LIME, PALE, RED, STEEL, TEAL, player::Mode, tools::Tool};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn install(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, display.after(crate::simulate));
}

#[derive(Component)]
enum Module {
    Shell,
    Coils,
    Fingers(f32),
    Led,
}

#[derive(Component)]
struct DeviceCamera;
const DEEP: [u8; 3] = [20, 31, 39];
const PLATE: [u8; 3] = [69, 91, 102];

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let layer = RenderLayers::layer(1);
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 70f32.to_radians(),
            near: 0.025,
            ..default()
        }),
        Msaa::Sample4,
        Tonemapping::TonyMcMapface,
        layer.clone(),
        DeviceCamera,
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 9500.,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-1.6, 3., 1.2).looking_at(Vec3::ZERO, Vec3::Y),
        layer.clone(),
    ));
    let housing = mats.add(StandardMaterial {
        perceptual_roughness: 0.4,
        metallic: 0.28,
        ..default()
    });
    let glow = mats.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    let z = Quat::from_rotation_x(FRAC_PI_2);
    let mut shell = Batch::default();
    let mut lamps = Batch::default();
    let mut coils = Batch::default();
    for (at, diameter, len, paint) in [
        (0.095, 0.191, 0.47, INK),
        (0.22, 0.221, 0.2, PLATE),
        (0.185, 0.235, 0.035, DEEP),
        (0.105, 0.211, 0.097, AMBER),
        (0.038, 0.219, 0.022, DEEP),
        (-0.067, 0.169, 0.18, STEEL),
        (-0.16, 0.226, 0.061, INK),
        (-0.195, 0.228, 0.016, PALE),
        (-0.224, 0.178, 0.038, PLATE),
        (-0.245, 0.135, 0.038, INK),
    ] {
        shell.rod(Vec3::Z * at, z, diameter, len, paint);
    }
    for at in [-0.125, -0.077, -0.029, 0.019] {
        shell.rod(Vec3::Z * at, z, 0.19, 0.012, DEEP);
    }
    for i in 0..12 {
        let angle = i as f32 * TAU / 12.;
        let rot = Quat::from_rotation_z(angle);
        coils.piece(
            rot * vec3(0., 0.097, -0.048),
            rot,
            vec3(0.023, 0.021, 0.144),
            if i % 3 == 0 { AMBER } else { PLATE },
        );
        shell.rod(rot * vec3(0., 0.105, -0.121), z, 0.009, 0.013, STEEL);
    }
    for side in [-1., 1.] {
        shell.cube(vec3(side * 0.099, 0., 0.135), vec3(0.047, 0.139, 0.22), INK);
        shell.cube(vec3(side * 0.118, 0., 0.13), vec3(0.023, 0.103, 0.15), PALE);
        for i in 0..5 {
            shell.cube(
                vec3(side * 0.132, 0., 0.081 + i as f32 * 0.024),
                vec3(0.008, 0.068, 0.012),
                DEEP,
            );
        }
        // Tubos exteriores y racores.
        for (dx, color) in [(0., TEAL), (0.021, STEEL)] {
            let at = |t: f32| {
                vec3(
                    side * (0.088 + 0.072 * (t * std::f32::consts::PI).sin()),
                    0.012 + dx,
                    -0.143 + t * 0.22,
                )
            };
            for i in 0..13 {
                shell.beam(at(i as f32 / 13.), at((i + 1) as f32 / 13.), 0.013, color);
            }
        }
    }
    shell.cube(vec3(0., 0.096, 0.156), vec3(0.143, 0.078, 0.199), DEEP);
    shell.cube(vec3(0., 0.124, 0.139), vec3(0.151, 0.036, 0.15), AMBER);
    shell.cube(vec3(0., 0.143, 0.139), vec3(0.115, 0.012, 0.123), DEEP);
    for i in 0..5 {
        lamps.cube(
            vec3(0., 0.15, 0.095 + i as f32 * 0.021),
            vec3(0.087, 0.006, 0.011),
            [255; 3],
        );
    }
    for at in [-0.106, -0.057, -0.01, 0.051, 0.163] {
        lamps.rod(
            Vec3::Z * at,
            z,
            if at > 0. { 0.215 } else { 0.176 },
            0.019,
            [255; 3],
        );
    }
    for (kind, mesh, mat) in [
        (Module::Shell, shell.finish(), housing.clone()),
        (Module::Coils, coils.finish(), housing.clone()),
        (Module::Led, lamps.finish(), glow),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            layer.clone(),
            kind,
            NotShadowCaster,
        ));
    }
    let mut jaw = Batch::default();
    jaw.cube(vec3(0., 0.115, -0.17), vec3(0.078, 0.072, 0.097), PLATE);
    jaw.rod(
        vec3(0., 0.12, -0.176),
        Quat::from_rotation_z(FRAC_PI_2),
        0.055,
        0.094,
        DEEP,
    );
    jaw.rod(
        vec3(0., 0.12, -0.176),
        Quat::from_rotation_z(FRAC_PI_2),
        0.033,
        0.098,
        STEEL,
    );
    jaw.beam(vec3(0., 0.12, -0.19), vec3(0., 0.168, -0.295), 0.054, AMBER);
    jaw.cube(vec3(0., 0.162, -0.306), vec3(0.065, 0.054, 0.078), INK);
    jaw.cube(vec3(0., 0.158, -0.339), vec3(0.051, 0.046, 0.036), PALE);
    let mesh = meshes.add(jaw.finish());
    for angle in [-1.19, 1.19, std::f32::consts::PI] {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(housing.clone()),
            layer.clone(),
            Module::Fingers(angle),
            NotShadowCaster,
        ));
    }
}

fn display(
    g: Res<Game>,
    mut modules: Query<(&Module, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut cam: Single<&mut Camera, With<DeviceCamera>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sun: Query<&mut DirectionalLight, Without<RenderLayers>>,
    mut turn: Local<f32>,
    time: Res<Time<Real>>,
) {
    for mut light in &mut sun {
        if light.shadows_enabled != g.settings.shadows {
            light.shadows_enabled = g.settings.shadows;
        }
    }
    let enabled = g.settings.show_tool && g.sim.scene.player.mode != Mode::Spectator && !g.hide_hud;
    if cam.is_active != enabled {
        cam.is_active = enabled;
    }
    if !enabled {
        return;
    }
    let color = tint(match g.tool {
        Tool::Gravity => [255, 180, 40],
        Tool::Precision => [64, 250, 219],
        Tool::Build => [107, 175, 255],
        Tool::Place => LIME,
        Tool::Salvage => RED,
    });
    let holding = g.sim.grip.is_some();
    let m = g.settings.motion;
    let t = g.time_played;
    let sway = if g.sim.scene.player.grounded {
        (g.sim.scene.player.vel.length() / 7.).min(1.)
    } else {
        0.
    };
    let step = m * sway;
    let pulse = m * g.pulse;
    let base = vec3(
        0.477 + (t * 7.8).sin() * 0.012 * step,
        -0.334 + (t * 2.3).sin() * 0.003 * m + (t * 15.6).cos() * 0.008 * step,
        -0.637 + 0.047 * pulse,
    );
    let rot = Quat::from_euler(
        EulerRot::YXZ,
        0.34,
        0.16 + pulse * 0.07,
        -0.08 + (t * 7.8).sin() * 0.026 * step,
    );
    if !g.paused && !g.panel.open {
        *turn = (*turn + time.delta_secs() * if holding { 2.3 } else { 0.3 } * m).rem_euclid(TAU);
    }
    for (part, mut tr, mat) in &mut modules {
        let (offset, q) = match *part {
            Module::Coils => (Vec3::ZERO, Quat::from_rotation_z(*turn)),
            Module::Fingers(angle) => {
                let q = Quat::from_rotation_z(angle);
                let open = match g.tool {
                    Tool::Gravity => 0.,
                    Tool::Precision => -0.12,
                    Tool::Build => -0.3,
                    Tool::Place => 0.18,
                    Tool::Salvage => -0.36,
                };
                let bend =
                    Quat::from_rotation_x(open + 0.18 * pulse - if holding { 0.22 } else { 0. });
                let hinge = vec3(0., 0.12, -0.17);
                (q * (hinge - bend * hinge), q * bend)
            }
            Module::Led => {
                if let Some(mat) = materials.get_mut(&mat.0) {
                    let new = if holding {
                        color.mix(&Color::WHITE, 0.44)
                    } else {
                        color
                    };
                    if mat.base_color != new {
                        mat.base_color = new;
                    }
                }
                (Vec3::ZERO, Quat::IDENTITY)
            }
            Module::Shell => (Vec3::ZERO, Quat::IDENTITY),
        };
        *tr = Transform::from_translation(base + rot * offset).with_rotation(rot * q);
    }
}
