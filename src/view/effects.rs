use crate::{Game, game::BLAST_LIFETIME, geometry::tint};
use bevy::{pbr::NotShadowCaster, prelude::*, render::mesh::VertexAttributeValues};

#[derive(Component)]
struct Particle;

#[derive(Component)]
struct Flash;

type FlashFilter = (With<Flash>, Without<Particle>);

#[derive(Resource)]
struct Palette {
    mesh: Handle<Mesh>,
    core: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
    ember: Handle<StandardMaterial>,
    smoke: Handle<StandardMaterial>,
    halo: Handle<StandardMaterial>,
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, draw.after(crate::simulate));
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |rgb, alpha, glow: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: tint(rgb).with_alpha(alpha),
            alpha_mode: AlphaMode::Blend,
            emissive: glow,
            perceptual_roughness: 1.,
            ..default()
        })
    };
    let mut mesh = Sphere::new(1.).mesh().ico(2).unwrap();
    if let Some(VertexAttributeValues::Float32x3(vertices)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for (i, point) in vertices.iter_mut().enumerate() {
            *point = (Vec3::from_array(*point) * (1. + 0.16 * (i as f32 * 17.31).sin())).to_array();
        }
    }
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    commands.insert_resource(Palette {
        mesh: meshes.add(mesh),
        core: paint([255, 210, 94], 0.94, LinearRgba::rgb(9., 4., 0.75)),
        flame: paint([255, 109, 18], 0.78, LinearRgba::rgb(4., 0.76, 0.015)),
        ember: paint([222, 62, 15], 0.57, LinearRgba::rgb(1.85, 0.11, 0.01)),
        smoke: paint([55, 52, 56], 0.34, LinearRgba::BLACK),
        halo: materials.add(StandardMaterial {
            base_color: Color::linear_rgba(1., 0.38, 0.04, 0.22),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            ..default()
        }),
    });
    commands.spawn((
        Flash,
        PointLight {
            color: tint([255, 135, 48]),
            intensity: 0.,
            range: 8.,
            ..default()
        },
    ));
}

fn draw(
    mut commands: Commands,
    game: Res<Game>,
    palette: Res<Palette>,
    mut particles: Query<
        (
            Entity,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<Particle>,
    >,
    mut flash: Single<(&mut Transform, &mut PointLight), FlashFilter>,
) {
    let sim = &game.sim;
    let now = sim.scene.elapsed;
    let mut pool = particles.iter_mut();

    // Todas las partículas comparten malla y reutilizan las entidades del cuadro anterior.
    let mut particle = |pos, scale, rotation, color: &Handle<StandardMaterial>| {
        let tr = Transform::from_translation(pos)
            .with_scale(scale)
            .with_rotation(rotation);
        if let Some((_, mut transform, mut paint)) = pool.next() {
            transform.set_if_neq(tr);
            if paint.0 != *color {
                paint.0 = color.clone();
            }
        } else {
            commands.spawn((
                Particle,
                Mesh3d(palette.mesh.clone()),
                MeshMaterial3d(color.clone()),
                tr,
                NotShadowCaster,
            ));
        }
    };

    let burning = sim
        .scene
        .parts
        .bodies
        .iter()
        .filter(|(_, b)| b.burning())
        .take(32);
    for (&id, b) in burning {
        let pose = sim
            .previous
            .get(&id)
            .map_or(b.pose, |p| p.lerp(b.pose, game.alpha()));
        let cap = pose.transform(Vec3::new(0.23, 0.55, 0.) * b.size);
        let heat = 0.075 + 0.02 * (b.timer * 40.).sin();
        particle(cap, Vec3::splat(heat), Quat::IDENTITY, &palette.core);
        for i in 0..7 {
            let phase = (now * 4. + i as f32 / 7.).fract();
            let angle = i as f32 * 2.4 + id as f32;
            let dir = Vec3::new(angle.cos(), 1.8, angle.sin());
            let pos = cap + dir * phase * 0.22 - Vec3::Y * phase * phase * 0.17;
            particle(
                pos,
                Vec3::splat((1. - phase) * 0.044),
                Quat::IDENTITY,
                &palette.flame,
            );
        }
    }

    let mut light = 0.;
    for &(center, start) in &game.blasts {
        let t = now - start;
        let expansion = 1. - (-12. * t).exp();
        if t < 0.32 {
            flash.0.translation = center + Vec3::Y * 0.55;
            light = 840_000. * (1. - t / 0.32).powi(2);
            let radius = (0.38 + 1.45 * expansion) * (1. - t / 0.32).sqrt();
            let at = center + Vec3::Y * t * 2.5;
            particle(at, Vec3::splat(radius), Quat::IDENTITY, &palette.core);
            particle(at, Vec3::splat(radius * 1.9), Quat::IDENTITY, &palette.halo);
        }

        for i in 0..18 {
            let angle = i as f32 * 2.4;
            let height = (i * 7 % 18) as f32 / 18.;
            let dir = Vec3::new(angle.cos(), height * 1.8 - 0.35, angle.sin());
            let rot = Quat::from_rotation_y(angle + t * 1.5);
            let spread = expansion * (0.55 + height * 0.8);
            let pos = center + dir * spread + Vec3::Y * t * (1.4 + height);
            let life = 0.26 + 0.24 * height;

            if t < life {
                let radius = (0.16 + spread * 0.67) * (1. - (t / life).powi(2));
                let color = if i % 3 == 0 {
                    &palette.flame
                } else {
                    &palette.ember
                };
                particle(pos, Vec3::new(1., 1.3, 1.) * radius, rot, color);
            }

            if t > 0.14 && i % 2 == 0 {
                let age = (t - 0.14) / (BLAST_LIFETIME - 0.14);
                let radius = (age * 5.).min(1.) * (1. - age).sqrt() * (0.82 + 0.48 * height);
                particle(pos, Vec3::new(1.2, 0.94, 1.1) * radius, rot, &palette.smoke);
            }

            if t < 0.62 {
                let velocity = dir.normalize() * (16. + 12. * height);
                let drag = (-4. * t).exp();
                let at = center + velocity * (1. - drag) * 0.25 - Vec3::Y * 5. * t * t;
                let tangent = (velocity * drag - Vec3::Y * 10. * t).normalize();
                let scale = Vec3::new(0.035, 0.52, 0.035) * (1. - t / 0.62);
                particle(
                    at,
                    scale,
                    Quat::from_rotation_arc(Vec3::Y, tangent),
                    &palette.flame,
                );
            }
        }
    }
    if flash.1.intensity != light {
        flash.1.intensity = light;
    }
    for (entity, _, _) in pool {
        commands.entity(entity).despawn();
    }
}
