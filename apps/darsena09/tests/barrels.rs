use bevy::math::{Vec3, vec3};
use simulacion::{
    DT,
    catalog::{Entry, filtered},
    construction::{Assembly, LinkKind, Tuning},
    editor::Editor,
    maps::Map,
    materials::Material,
    model::{Body, Kind},
    persistence::{decode, encode},
    player::Mode,
    simulation::{Event, Scene, Simulation},
    tools::{Grip, launch},
};
use std::collections::BTreeSet;

fn empty() -> Scene {
    let mut scene = Scene::new(Map::Pier);
    scene.parts = Assembly::default();
    scene.gravity = 0.;
    scene
}

fn drum(x: f32) -> Body {
    Body::new(Kind::ExplosiveDrum, vec3(x, 1.5, 0.))
}

fn advance(sim: &mut Simulation, steps: usize) {
    for _ in 0..steps {
        sim.step_bodies(0.);
    }
    assert_eq!(sim.recoveries, 0);
    assert!(sim.scene.player.valid());
}

fn explosions(sim: &Simulation) -> usize {
    sim.events
        .iter()
        .filter(|e| matches!(e, Event::Explosion(_)))
        .count()
}

#[test]
fn catalog_keeps_plain_drums_and_a_gentle_drop_is_safe() {
    assert_eq!(
        filtered(2, "barril", &[], &[]),
        [Entry::Part(Kind::Drum), Entry::Part(Kind::ExplosiveDrum)]
    );
    let mut scene = empty();
    scene.gravity = 9.81;
    let id = scene.parts.add(drum(0.));
    let plain = scene.parts.add(Body::new(Kind::Drum, vec3(2., 1.5, 0.)));
    let mut sim = Simulation::new(scene);
    assert_eq!(sim.activate(plain), None);
    advance(&mut sim, 480);
    assert_eq!(sim.scene.parts.bodies[&id].timer, 0.);
    assert_eq!(explosions(&sim), 0);
}

#[test]
fn gravity_launch_detonates_on_collision_and_conserves_fragment_mass() {
    let mut scene = empty();
    let id = scene.parts.add(drum(0.));
    scene.parts.add(
        Body::new(Kind::Barrier, vec3(0., 1.5, -4.))
            .sized(vec3(5., 3., 0.3))
            .fixed(),
    );
    let mut sim = Simulation::new(scene);
    launch(&mut sim.physics, id, Vec3::NEG_Z);
    advance(&mut sim, 10);
    assert_eq!(explosions(&sim), 0);
    advance(&mut sim, 30);
    assert_eq!(explosions(&sim), 1, "{:?}", sim.events);
    assert!(!sim.scene.parts.bodies.contains_key(&id));
    assert!(!sim.physics.world.contains(id));
    let mass: f32 = sim
        .scene
        .parts
        .bodies
        .values()
        .filter(|b| b.kind == Kind::Shard)
        .map(|b| b.mass)
        .sum();
    assert_eq!(mass, 24.);
}

#[test]
fn launch_into_the_seam_between_two_crates_counts_as_one_blow() {
    let mut scene = empty();
    let id = scene.parts.add(drum(0.));
    for x in [-0.54, 0.54] {
        scene.parts.add(Body::new(Kind::Crate, vec3(x, 1.5, -4.)));
    }
    let mut sim = Simulation::new(scene);
    launch(&mut sim.physics, id, Vec3::NEG_Z);
    advance(&mut sim, 30);
    assert_eq!(explosions(&sim), 1, "{:?}", sim.events);
}

#[test]
fn signal_starts_one_fuse_and_saving_preserves_the_time_left() {
    let mut scene = empty();
    scene.player.pitch = -0.42;
    let mut sim = Simulation::new(scene);
    let mut editor = Editor::default();
    editor.entry = Entry::Part(Kind::ExplosiveDrum);
    let id = editor.place(&mut sim).unwrap()[0];
    sim.scene.player.feet.x = -7.;
    editor.entry = Entry::Part(Kind::Switch);
    let switch = editor.place(&mut sim).unwrap()[0];
    editor.joint = LinkKind::Signal;
    editor.first(&sim, sim.hit().unwrap()).unwrap();
    editor.second(&mut sim, id).unwrap();

    assert_eq!(sim.activate(switch), Some(true));
    advance(&mut sim, 120);
    let left = sim.scene.parts.bodies[&id].timer;
    assert!((left - 1.5).abs() < DT);
    assert_eq!(sim.activate(switch), Some(false));
    let mut restored = Simulation::new(decode(&encode(&sim.scene).unwrap()).unwrap());
    assert_eq!(restored.scene.parts.bodies[&id].timer, left);
    assert_eq!(restored.activate(id), Some(true));
    assert_eq!(restored.scene.parts.bodies[&id].timer, left);
    advance(&mut restored, 175);
    assert_eq!(explosions(&restored), 0);
    advance(&mut restored, 15);
    assert_eq!(explosions(&restored), 1);
    assert!(restored.scene.parts.links.is_empty());
}

#[test]
fn chain_is_staggered_and_stops_out_of_range() {
    let mut scene = empty();
    let ids = [0., 3., 6., 13.].map(|x| scene.parts.add(drum(x).fixed()));
    let mut sim = Simulation::new(scene);
    sim.activate(ids[0]);
    advance(&mut sim, 303);
    assert_eq!(explosions(&sim), 1);
    assert!(sim.scene.parts.bodies[&ids[1]].timer > 0.);
    assert_eq!(sim.scene.parts.bodies[&ids[2]].timer, 0.);
    advance(&mut sim, 30);
    assert_eq!(explosions(&sim), 2);
    advance(&mut sim, 130);
    assert_eq!(explosions(&sim), 3);
    assert_eq!(sim.scene.parts.bodies[&ids[3]].timer, 0.);
}

#[test]
fn blast_depends_on_mass_and_cover_and_shatters_glass() {
    let mut scene = empty();
    scene.player.teleport(vec3(0., 0.6, -3.));
    let mut source = drum(0.);
    source.ignite(DT);
    scene.parts.add(source.fixed());
    let light = scene.parts.add(Body::new(Kind::Block, vec3(2., 1.5, 0.)));
    let mut heavy = Body::new(Kind::Block, vec3(-2., 1.5, 0.));
    heavy.mass *= 10.;
    let heavy = scene.parts.add(heavy);
    let glass = scene
        .parts
        .add(Body::new(Kind::Window, vec3(0., 1.5, 2.)).fixed());
    let wall = scene.parts.add(
        Body::new(Kind::Block, vec3(0., 1.5, -1.))
            .sized(vec3(4., 3., 0.2))
            .fixed(),
    );
    let protected = scene
        .parts
        .add(Body::new(Kind::ExplosiveDrum, vec3(0., 1.5, -2.)));
    let far = scene.parts.add(Body::new(Kind::Ball, vec3(6.5, 1.5, 0.)));
    let mut sim = Simulation::new(scene);
    advance(&mut sim, 1);
    let bodies = &sim.scene.parts.bodies;
    let speed = bodies[&light].vel.x;
    assert!(speed > 1.);
    assert!((speed + 10. * bodies[&heavy].vel.x).abs() < 1e-4);
    assert_eq!(bodies[&light].vel, sim.physics.world.velocity(light));
    assert!(!bodies.contains_key(&glass));
    assert_eq!(bodies[&protected].timer, 0.);
    for id in [protected, wall, far] {
        assert_eq!(bodies[&id].vel, Vec3::ZERO);
    }
    assert_eq!(sim.scene.player.vel, Vec3::ZERO);
}

#[test]
fn held_barrel_can_explode_at_the_piece_limit_and_undo_cleanly() {
    let mut scene = empty();
    scene.limit = 1;
    scene.player.teleport(vec3(0., 0., 2.8));
    scene.player.pitch = 0.;
    let id = scene.parts.add(drum(0.));
    let mut sim = Simulation::new(scene);
    let mut editor = Editor::default();
    editor.remember(&sim.scene);
    sim.grip = Some(
        Grip::grab(
            id,
            &sim.scene.parts,
            &sim.scene.player,
            false,
            &BTreeSet::new(),
        )
        .unwrap(),
    );
    sim.activate(id);
    advance(&mut sim, 302);
    assert!(sim.grip.is_none());
    assert!(sim.scene.player.vel.z > 1.);
    assert_eq!(sim.scene.parts.bodies.len(), 1);
    assert_eq!(sim.physics.world.body_count(), 1);
    assert_eq!(explosions(&sim), 1);
    assert!(encode(&sim.scene).is_ok());
    editor.undo(&mut sim).unwrap();
    assert_eq!(sim.scene.parts.bodies[&id].timer, 0.);
    assert_eq!(sim.scene.parts.bodies[&id].kind, Kind::ExplosiveDrum);
    assert_eq!(explosions(&sim), 0);
    sim.scene.player.mode = Mode::Spectator;
    sim.activate(id);
    advance(&mut sim, 302);
    assert_eq!(sim.scene.player.vel, Vec3::ZERO);
}

#[test]
fn disabled_impact_trigger_still_accepts_manual_ignition() {
    let mut scene = empty();
    scene.gravity = 9.81;
    let mut barrel = drum(0.);
    barrel.strength = 0.;
    barrel.apply_material(Material::Wood);
    assert_eq!(barrel.strength, 0.);
    barrel.power = 0.5;
    let id = scene.parts.add(barrel);
    let mut sim = Simulation::new(scene);
    launch(&mut sim.physics, id, Vec3::NEG_Y);
    advance(&mut sim, 180);
    assert_eq!(explosions(&sim), 0);
    sim.activate(id);
    advance(&mut sim, 61);
    assert_eq!(explosions(&sim), 1);
}

#[test]
fn simultaneous_blasts_stay_bounded_and_drop_broken_connections() {
    let mut scene = empty();
    scene.limit = 80;
    for row in 0..8 {
        for col in 0..8 {
            let mut b = drum(col as f32 - 4.);
            b.pose.pos.z = row as f32 - 4.;
            b.ignite(DT);
            scene.parts.add(b);
        }
    }
    scene
        .parts
        .link(1, 2, LinkKind::Weld, Vec3::Y, Vec3::Y, Tuning::default());
    let mut sim = Simulation::new(scene);
    advance(&mut sim, 1);
    assert_eq!(explosions(&sim), 64);
    assert!(sim.scene.parts.links.is_empty());
    assert!(sim.physics.world.link_count() == 0);
    assert!(sim.physics.world.joint_count() == 0);
    assert_eq!(sim.physics.world.body_count(), sim.scene.limit);
    assert_eq!(sim.scene.parts.bodies.len(), sim.scene.limit);
    advance(&mut sim, 120);
    assert_eq!(explosions(&sim), 64);
    assert!(encode(&sim.scene).is_ok());
}
