use bevy::math::{Vec3, vec3};
use simulacion::{
    construction::{Assembly, LinkKind, Tuning},
    kits::Kit,
    maps::Map,
    model::{Body, Kind, Pose},
    physics::v,
    player::MoveInput,
    simulation::{Scene, Simulation},
};

fn run(sim: &mut Simulation, steps: usize) {
    for _ in 0..steps {
        sim.step(MoveInput::default(), 3., 0.);
    }
    assert_eq!(sim.recoveries, 0);
}

fn kit(k: Kit) -> Simulation {
    let mut scene = Scene::new(Map::Pier);
    scene.parts = k.assemble();
    scene.parts.transform(Pose::at(Vec3::Y * 0.02));
    Simulation::new(scene)
}

#[test]
fn initial_maps_are_stable() {
    for map in Map::ALL {
        let mut s = Simulation::new(Scene::new(map));
        let before = (s.scene.parts.bodies.len(), s.scene.parts.links.len());
        run(&mut s, 360);
        let after = (s.scene.parts.bodies.len(), s.scene.parts.links.len());
        assert_eq!(before, after, "{map:?} {:?}", s.events);
        assert!(s.scene.player.grounded);
        assert!(
            s.scene
                .parts
                .bodies
                .values()
                .all(|b| b.pose.valid() && b.vel.length() < 1.),
            "{map:?} {:?}",
            s.scene
                .parts
                .bodies
                .values()
                .filter(|b| b.vel.length() >= 1.)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn every_kit_stays_finite() {
    for k in Kit::ALL {
        let mut s = kit(k);
        let before = s.scene.parts.bodies.len();
        run(&mut s, 240);
        assert_eq!(before, s.scene.parts.bodies.len(), "{k:?}");
        assert!(
            s.scene
                .parts
                .bodies
                .values()
                .all(|b| b.pose.valid() && b.vel.length() < 15.),
            "{k:?}"
        );
    }
}

#[test]
fn wired_control_can_start_and_stop() {
    let mut s = kit(Kit::Rotor);
    assert_eq!(s.activate(1), Some(true));
    run(&mut s, 240);
    assert!(s.scene.parts.bodies[&2].spin.y > 2.);
    assert_eq!(s.activate(1), Some(false));
    run(&mut s, 240);
    assert!(s.scene.parts.bodies[&2].spin.y.abs() < 0.1);
}

#[test]
fn buggy_moves() {
    let mut s = kit(Kit::Buggy);
    s.activate(2);
    run(&mut s, 240);
    let b = &s.scene.parts.bodies[&1];
    assert!(b.pose.pos.z < -2., "{b:?}");
}

#[test]
fn glass_breaks_without_mass_loss() {
    let mut s = Simulation::new(Scene::new(Map::Trials));
    let id = s.scene.trials.panes[1];
    let pos = s.scene.parts.bodies[&id].pose.pos;
    let mut add = Assembly::default();
    let mut b = Body::new(Kind::Cylinder, pos + Vec3::Z * 2.);
    b.vel = Vec3::NEG_Z * 25.;
    add.add(b);
    s.add_assembly(&add);
    run(&mut s, 32);
    assert_eq!(s.scene.trials.broken, 1);
    assert!(!s.scene.parts.bodies.contains_key(&id));
    let kg = s
        .scene
        .parts
        .bodies
        .values()
        .filter(|b| b.kind == Kind::Shard)
        .map(|b| b.mass)
        .sum::<f32>();
    assert!((kg - 11.).abs() < 1e-4);
}

#[test]
fn weld_breaks_under_load() {
    let mut s = kit(Kit::Spring);
    let l = s.scene.parts.links.values_mut().next().unwrap();
    l.tune.breaking = 100.;
    l.kind = LinkKind::Weld;
    l.local_a.pos = Vec3::NEG_Y * 2.8;
    s.rebuild();
    run(&mut s, 15);
    assert_eq!(s.physics.joints.len(), 1);
    s.physics
        .get_mut(2)
        .apply_impulse(v(vec3(40., 0., 0.)), true);
    run(&mut s, 1);
    assert_eq!(s.physics.joints.len(), 0);
}

#[test]
fn sensor_drives_gate() {
    let mut s = kit(Kit::Gate);
    let mut a = Assembly::default();
    a.add(Body::new(Kind::Crate, vec3(0., 0.53, 1.9)));
    s.add_assembly(&a);
    run(&mut s, 240);
    assert!(s.scene.parts.bodies[&2].pose.pos.y > 3.3);
    s.remove(s.scene.parts.last);
    s.physics.refresh();
    run(&mut s, 240);
    assert!(s.scene.parts.bodies[&2].pose.pos.y < 1.4);
}

#[test]
fn connected_copy_and_delete() {
    let mut scene = Scene::new(Map::Pier);
    let mut a = Assembly::default();
    let base = a.add(Body::new(Kind::Motor, Vec3::ZERO).fixed());
    let plate = a.add(Body::new(Kind::Plate, Vec3::Y));
    a.link(
        base,
        plate,
        LinkKind::Axle,
        Vec3::Y,
        Vec3::Y,
        Tuning::default(),
    );
    scene.parts = a.clone();
    let mut s = Simulation::new(scene);
    let mut copy = a.subset(&a.connected(plate));
    copy.transform(Pose::at(Vec3::X * 5.));
    let ids = s.add_assembly(&copy);
    assert_eq!(s.physics.joints.len(), 2);
    assert!(!s.scene.parts.connected(ids[0]).contains(&plate));
    for id in ids {
        s.remove(id);
    }
    assert_eq!(s.physics.joints.len(), 1);
    assert_eq!(s.physics.bodies.len(), 2);
}

#[test]
fn unloaded_frame_has_margin() {
    let mut s = Simulation::new(Scene::new(Map::Works));
    let mut peak = 0.0f32;
    let mut step = 0;
    for l in s.scene.parts.links.values_mut() {
        l.tune.breaking = 0.;
    }
    for tick in 0..480 {
        s.step_bodies(0.);
        for (&id, l) in &s.scene.parts.links {
            if l.kind == LinkKind::Weld && s.scene.parts.bodies[&l.a].kind == Kind::Beam {
                let load = s.physics.load(id);
                if load > peak {
                    peak = load;
                    step = tick;
                }
            }
        }
    }
    println!("Pico del pórtico en reposo = {peak:.2} a los {step} pasos");
    assert!(peak < 2100.);
}
