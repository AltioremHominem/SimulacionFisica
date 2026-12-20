mod effects;

use crate::{
    Game,
    geometry::{self, Batch, tint, transform},
};
use bevy::math::vec3;
use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    pbr::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
};
use simulacion::{
    AMBER, INK, Id, PALE, RED, Rgb, STEEL, TEAL,
    maps::Map,
    materials::Material,
    model::{Body, Kind, Pose},
};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{FRAC_PI_2, TAU},
};

#[derive(Component)]
pub struct MainCamera;
#[derive(Component)]
struct Landscape;
#[derive(Component)]
struct Sky;
#[derive(Component)]
struct Coastal;
#[derive(Component)]
struct Rotor(f32);
#[derive(Component)]
struct Piece(Id, Key);
#[derive(Component)]
struct Ghost(Id, Key, bool);

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key(Kind, [u32; 3], Rgb, Material, bool);
impl Key {
    fn of(b: &Body) -> Self {
        Self(
            b.kind,
            b.size.to_array().map(f32::to_bits),
            b.color,
            b.material,
            b.enabled,
        )
    }
}

#[derive(Resource)]
struct Palette {
    surfaces: HashMap<Material, Handle<StandardMaterial>>,
    meshes: HashMap<Key, Handle<Mesh>>,
    lights: Handle<StandardMaterial>,
    sky: Handle<StandardMaterial>,
    map: Option<Map>,
    preview: [Handle<StandardMaterial>; 2],
}

pub fn install(app: &mut App) {
    effects::install(app);
    app.insert_resource(ClearColor(tint([194, 226, 236])))
        .insert_resource(AmbientLight {
            color: tint([206, 232, 250]),
            brightness: 510.,
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (landscape, objects, ghosts, camera, wind, overlay)
                .chain()
                .after(crate::capture_run),
        );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut surfaces = HashMap::new();
    for mat in Material::ALL {
        let mut paint = StandardMaterial {
            perceptual_roughness: 0.82,
            metallic: 0.,
            ..default()
        };
        match mat {
            Material::Metal => {
                paint.metallic = 0.16;
                paint.perceptual_roughness = 0.37;
            }
            Material::Glass => {
                paint.base_color = Color::srgba(1., 1., 1., 0.62);
                paint.alpha_mode = AlphaMode::Blend;
                paint.perceptual_roughness = 0.24;
            }
            Material::Polymer => paint.perceptual_roughness = 0.55,
            _ => {}
        }
        surfaces.insert(mat, materials.add(paint));
    }
    let lights = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    let sky = materials.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Coastal,
        Mesh3d(meshes.add(geometry::coast())),
        MeshMaterial3d(surfaces[&Material::Concrete].clone()),
        NotShadowCaster,
    ));
    commands.spawn((
        Coastal,
        Mesh3d(meshes.add(Cuboid::new(490., 0.3, 490.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: tint([16, 133, 154]),
            perceptual_roughness: 0.3,
            ..default()
        })),
        Transform::from_xyz(0., -2.65, 0.),
        NotShadowCaster,
    ));
    let mut ripples = Batch::default();
    for i in 0..680 {
        let t = i as f32 * 2.39996;
        let r = 32. + (i as f32 * 4.711).sin().abs() * 50.;
        let p = vec3(r * t.cos(), -2.49, r * t.sin());
        ripples.cube(
            p,
            vec3(0.62 + 0.54 * (51. * t).cos(), 0.02, 0.1),
            [104, 193, 198],
        );
    }
    commands.spawn((
        Coastal,
        Mesh3d(meshes.add(ripples.finish())),
        MeshMaterial3d(lights.clone()),
        NotShadowCaster,
    ));
    for i in 0..7 {
        let t = 0.16 + i as f32 * 0.63;
        let p = vec3(-t.sin() * 76., -1.9, -t.cos() * 76.);
        let h = 17. + (i as f32 * 5.).sin() * 5.;
        let mut tower = Batch::default();
        tower.cyl(p + Vec3::Y * (h * 0.5), 0.68, h, PALE);
        tower.cyl(p + Vec3::Y * 2., 1., 4., AMBER);
        tower.cube(p + Vec3::Y * h, vec3(1.25, 1.2, 2.45), PALE);
        commands.spawn((
            Coastal,
            Mesh3d(meshes.add(tower.finish())),
            MeshMaterial3d(surfaces[&Material::Concrete].clone()),
            NotShadowCaster,
        ));
        let mut blades = Batch::default();
        for j in 0..3 {
            let q = Quat::from_rotation_z(TAU * j as f32 / 3.);
            blades.piece(q * Vec3::Y * 3.4, q, vec3(0.51, 6.8, 0.16), PALE);
            blades.piece(q * Vec3::Y * 6.71, q, vec3(0.52, 0.79, 0.17), RED);
        }
        blades.rod(
            Vec3::ZERO,
            Quat::from_rotation_x(FRAC_PI_2),
            1.25,
            0.85,
            STEEL,
        );
        commands.spawn((
            Coastal,
            Mesh3d(meshes.add(blades.finish())),
            MeshMaterial3d(surfaces[&Material::Polymer].clone()),
            Transform::from_translation(p + Vec3::Y * h + Vec3::Z * 1.52),
            Rotor(t),
            NotShadowCaster,
        ));
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 13000.,
            shadows_enabled: true,
            color: tint([255, 238, 214]),
            shadow_depth_bias: 0.018,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            first_cascade_far_bound: 10.,
            maximum_distance: 72.,
            ..default()
        }
        .build(),
        Transform::from_xyz(-21., 30., 14.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        MainCamera,
        Tonemapping::TonyMcMapface,
        Projection::Perspective(PerspectiveProjection {
            fov: 72f32.to_radians(),
            near: 0.04,
            far: 900.,
            ..default()
        }),
        Msaa::Sample4,
    ));
    commands.insert_resource(Palette {
        surfaces,
        lights,
        sky,
        meshes: HashMap::new(),
        map: None,
        preview: [
            Color::srgba(0.3, 1., 0.82, 0.55),
            Color::srgba(1., 0.22, 0.11, 0.53),
        ]
        .map(|color| {
            materials.add(StandardMaterial {
                base_color: color,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })
        }),
    });
}

fn landscape(
    mut commands: Commands,
    game: Res<Game>,
    mut palette: ResMut<Palette>,
    cur: Query<Entity, With<Landscape>>,
    camera: Single<Entity, With<MainCamera>>,
    mut coast: Query<&mut Visibility, With<Coastal>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let map = game.sim.scene.map;
    if palette.map == Some(map) {
        return;
    }
    let space = matches!(map, Map::Station | Map::Moon);
    for mut visibility in &mut coast {
        *visibility = if space {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let sky = if space {
        commands.entity(*camera).remove::<DistanceFog>();
        geometry::space_sky(map == Map::Station)
    } else {
        commands.entity(*camera).insert(DistanceFog {
            color: tint([187, 221, 232]),
            falloff: FogFalloff::Linear {
                start: 28.,
                end: 161.,
            },
            ..default()
        });
        geometry::sky_mesh()
    };
    commands.spawn((
        Landscape,
        Sky,
        Mesh3d(meshes.add(sky)),
        MeshMaterial3d(palette.sky.clone()),
        NotShadowCaster,
    ));
    palette.map = Some(map);
    for e in &cur {
        commands.entity(e).despawn();
    }
    let mut solid = Batch::default();
    if map == Map::Moon {
        geometry::lunar_terrain(&mut solid);
    }
    let mut lamps = Batch::default();
    for b in &game.sim.site.fixtures {
        solid.part(b.kind.spec().shape, b.pose, b.size, b.color);
    }
    for d in &game.sim.site.decor {
        let target = if d.lit { &mut lamps } else { &mut solid };
        target.part(d.shape, d.pose, d.size, d.color);
    }
    commands.spawn((
        Landscape,
        Mesh3d(meshes.add(solid.finish())),
        MeshMaterial3d(palette.surfaces[&Material::Concrete].clone()),
    ));
    if let Some(mesh) = lamps.take() {
        commands.spawn((
            Landscape,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(palette.lights.clone()),
            NotShadowCaster,
        ));
    }
}

fn objects(
    mut commands: Commands,
    game: Res<Game>,
    mut objects: Query<(Entity, &Piece, &mut Transform)>,
    mut palette: ResMut<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let sim = &game.sim;
    let mut shown = HashSet::with_capacity(sim.scene.parts.bodies.len());
    for (entity, part, mut tr) in &mut objects {
        let id = part.0;
        if let Some(b) = sim.scene.parts.bodies.get(&id)
            && Key::of(b) == part.1
        {
            let next = sim
                .previous
                .get(&id)
                .map_or(b.pose, |p| p.lerp(b.pose, game.alpha()));
            tr.set_if_neq(transform(next));
            shown.insert(id);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (&id, b) in &sim.scene.parts.bodies {
        if shown.contains(&id) {
            continue;
        }
        let key = Key::of(b);
        let mesh = palette
            .meshes
            .entry(key.clone())
            .or_insert_with(|| meshes.add(geometry::body_mesh(b)))
            .clone();
        let mat = palette.surfaces[&b.material].clone();
        commands.spawn((
            Piece(id, key),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            transform(b.pose),
        ));
    }
    if palette.meshes.len() > 192 {
        let used: HashSet<_> = sim.scene.parts.bodies.values().map(Key::of).collect();
        palette.meshes.retain(|k, _| used.contains(k));
    }
}

fn ghosts(
    mut commands: Commands,
    game: Res<Game>,
    mut query: Query<(Entity, &Ghost, &mut Transform)>,
    mut palette: ResMut<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let preview = game.edit.preview.as_ref().filter(|_| !game.panel.open);
    let mut shown = HashSet::new();
    for (e, ghost, mut tr) in &mut query {
        if let Some(preview) = preview
            && let Some(b) = preview.parts.bodies.get(&ghost.0)
            && Key::of(b) == ghost.1
            && ghost.2 == preview.blocked.is_some()
        {
            *tr = transform(b.pose);
            shown.insert(ghost.0);
        } else {
            commands.entity(e).despawn();
        }
    }
    let Some(preview) = preview else {
        return;
    };
    for (&id, b) in &preview.parts.bodies {
        if shown.contains(&id) {
            continue;
        }
        let key = Key::of(b);
        let mesh = palette
            .meshes
            .entry(key.clone())
            .or_insert_with(|| meshes.add(geometry::body_mesh(b)))
            .clone();
        let blocked = preview.blocked.is_some();
        commands.spawn((
            Ghost(id, key, blocked),
            Mesh3d(mesh),
            MeshMaterial3d(palette.preview[blocked as usize].clone()),
            transform(b.pose),
            NotShadowCaster,
        ));
    }
}

fn camera(
    game: Res<Game>,
    mut camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<MainCamera>)>,
) {
    let p = &game.sim.scene.player;
    let pos = game.sim.previous_eye.lerp(p.eye(), game.alpha());
    camera.0.translation = pos;
    camera.0.rotation = p.rotation();
    sky.translation = pos;
    if let Projection::Perspective(proj) = camera.1.as_mut() {
        proj.fov = game.settings.fov.to_radians();
    }
}

fn wind(game: Res<Game>, mut q: Query<(&Rotor, &mut Transform)>) {
    for (r, mut tr) in &mut q {
        tr.rotation = Quat::from_rotation_z(game.sim.scene.elapsed * 0.53 + r.0);
    }
}

fn overlay(game: Res<Game>, mut gizmos: Gizmos) {
    let a = &game.sim.scene.parts;
    let edit = &game.edit;
    let axes = |g: &mut Gizmos, p: Pose| {
        for (ax, c) in [
            (Vec3::X, RED),
            (Vec3::Y, [98, 240, 125]),
            (Vec3::Z, [69, 159, 249]),
        ] {
            g.arrow(p.pos, p.pos + p.rot * ax * 0.92, tint(c));
        }
    };
    if let Some(preview) = &edit.preview
        && !game.panel.open
    {
        for b in preview.parts.bodies.values() {
            bounds(
                &mut gizmos,
                b.pose,
                b.size,
                tint(if preview.blocked.is_some() {
                    RED
                } else {
                    [63, 255, 211]
                }),
            );
            axes(&mut gizmos, b.pose);
        }
    }
    for id in &edit.selected {
        if let Some(b) = a.bodies.get(id) {
            bounds(&mut gizmos, b.pose, b.size, tint([63, 255, 211]));
            axes(&mut gizmos, b.pose);
        }
    }
    if let Some(anchor) = &edit.anchor
        && let Some(base) = a.bodies.get(&anchor.id)
    {
        let from = base.pose.transform(anchor.local);
        let to = game.sim.hit().map_or(
            game.sim.scene.player.eye() + game.sim.scene.player.dir() * 6.,
            |h| h.point,
        );
        gizmos.line(from, to, tint(AMBER));
        gizmos.arrow(
            from,
            from + edit.axis.direction(base.pose.rot * anchor.normal) * 0.7,
            tint(TEAL),
        );
        bounds(&mut gizmos, base.pose, base.size, tint(AMBER));
    }
    if let Some(grip) = &game.sim.grip
        && let Some(body) = a.bodies.get(&grip.primary)
    {
        let p = &game.sim.scene.player;
        let start = p.eye() + p.rotation() * vec3(0.26, -0.25, -0.55);
        let color = tint(if grip.precision { TEAL } else { AMBER });
        gizmos.line(start, body.pose.pos, color);
        bounds(&mut gizmos, body.pose, body.size, color);
    }
    for l in a.links.values() {
        use simulacion::construction::LinkKind::*;
        let (from, to) = l.anchors(a);
        match l.kind {
            Spring => {
                let Some(axis) = (to - from).try_normalize() else {
                    continue;
                };
                let u = axis.any_orthonormal_vector();
                let w = axis.cross(u);
                let point = |i: usize| {
                    let t = i as f32 / 80.;
                    let phase = TAU * 8. * t;
                    from.lerp(to, t) + (u * phase.cos() + w * phase.sin()) * 0.11
                };
                gizmos.linestrip((0..=80).map(point), tint(AMBER));
            }
            Rope | Distance => gizmos.line(from, to, tint(INK)),
            Signal if game.diagnostics || game.tool == simulacion::tools::Tool::Build => {
                gizmos.line(from, to, tint(TEAL))
            }
            _ if game.diagnostics => {
                gizmos.sphere(Isometry3d::from_translation(from), 0.06, tint(AMBER));
            }
            _ => {}
        }
    }
    if game.diagnostics {
        for (&id, b) in &a.bodies {
            let center = simulacion::physics::g(game.sim.physics.get(id).center_of_mass().coords);
            gizmos.sphere(Isometry3d::from_translation(center), 0.045, tint(RED));
            gizmos.arrow(center, center + b.vel * 0.24, tint(TEAL));
            let force = game.sim.external.get(&id).copied().unwrap_or_default()
                - Vec3::Y * b.mass * game.sim.scene.gravity;
            if !b.frozen {
                gizmos.arrow(center, center + force * 0.003, tint(AMBER));
            }
        }
    }
}

pub fn bounds(g: &mut Gizmos, p: Pose, size: Vec3, color: Color) {
    g.cuboid(transform(p).with_scale(size + 0.035), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_maps_replaces_the_sky_and_restores_the_coast() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Game::new(Map::Pier))
            .add_systems(Startup, setup)
            .add_systems(Update, landscape);

        for map in [Map::Pier, Map::Station, Map::Moon, Map::Works] {
            app.world_mut().resource_mut::<Game>().map(map);
            app.update();
            let world = app.world_mut();
            let terrestrial = matches!(map, Map::Pier | Map::Works);
            let fog = world
                .query_filtered::<Option<&DistanceFog>, With<MainCamera>>()
                .single(world);
            assert_eq!(fog.is_some(), terrestrial, "{map:?}");
            let mut coast = world.query_filtered::<&Visibility, With<Coastal>>();
            assert!(coast.iter(world).count() > 0);
            assert!(
                coast
                    .iter(world)
                    .all(|v| (*v != Visibility::Hidden) == terrestrial)
            );
            assert_eq!(world.query::<&Sky>().iter(world).count(), 1);
        }
    }
}
