use bevy::math::{Vec3, vec3};
use simulacion::{
    construction::{Assembly, LinkKind, Tuning},
    kits::Kit,
    maps::Map,
    model::{Body, Kind, Pose},
    physics::v,
    player::{Mode, MoveInput},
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
        if map == Map::Station {
            assert_eq!(s.scene.player.mode, Mode::Fly);
            assert_eq!(s.scene.player.feet, map.spawn().feet);
        } else {
            assert!(s.scene.player.grounded, "{map:?}");
        }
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

#[test]
fn space_maps_apply_gravity_to_free_bodies() {
    for (map, gravity) in [(Map::Station, 0.), (Map::Moon, 1.62)] {
        let mut scene = Scene::new(map);
        assert_eq!(scene.gravity, gravity);
        let id = scene.parts.add(Body::new(Kind::Ball, vec3(0., 8., 8.)));
        let mut s = Simulation::new(scene);
        run(&mut s, simulacion::HZ as usize);
        let ball = &s.scene.parts.bodies[&id];
        assert!((ball.vel.y + gravity).abs() < 0.002, "{map:?}");
        assert!(
            (ball.pose.pos.y - (8. - gravity * 0.5)).abs() < 0.01,
            "{map:?}"
        );
    }
}

#[test]
fn station_flight_and_lunar_jump() {
    let mut s = Simulation::new(Scene::new(Map::Station));
    let up = MoveInput {
        up: true,
        ..Default::default()
    };
    for _ in 0..60 {
        s.step(up, 3., 0.);
    }
    assert!(s.scene.player.feet.y > 5.);
    let mut s = Simulation::new(Scene::new(Map::Moon));
    assert_eq!(s.scene.player.mode, Mode::Walk);
    run(&mut s, 60);
    s.step(
        MoveInput {
            jump: true,
            ..Default::default()
        },
        3.,
        0.,
    );
    run(&mut s, 400);
    assert!((9.1..9.5).contains(&s.scene.player.feet.y));
    run(&mut s, 450);
    assert!(s.scene.player.grounded);
}

#[test]
fn station_allows_flight_under_the_deck_and_recovers_distant_cargo() {
    let mut scene = Scene::new(Map::Station);
    scene.player.teleport(vec3(0., -8., 0.));
    let below = scene.parts.add(Body::new(Kind::Ball, vec3(0., -20., 0.)));
    let lost = scene.parts.add(Body::new(Kind::Crate, vec3(430., 0., 0.)));
    let mut s = Simulation::new(scene);
    run(&mut s, 5);
    assert_eq!(s.scene.player.feet.y, -8.);
    assert_eq!(s.scene.parts.bodies[&below].pose.pos.y, -20.);
    let recovered = &s.scene.parts.bodies[&lost];
    assert!(recovered.pose.pos.length() < 20.);
    assert!(recovered.vel.length() < 0.01);
}

#[test]
fn lunar_rover_drives_up_the_ramp() {
    let mut s = Simulation::new(Scene::new(Map::Moon));
    let (&chassis, _) = s
        .scene
        .parts
        .bodies
        .iter()
        .find(|(_, b)| b.kind == Kind::Plate)
        .unwrap();
    run(&mut s, 120);
    assert_eq!(s.activate(chassis), Some(true));
    let mut peak = 0.0f32;
    for _ in 0..960 {
        s.step_bodies(0.);
        let p = s.scene.parts.bodies[&chassis].pose.pos;
        if (-7.0..-2.0).contains(&p.z) {
            peak = peak.max(p.y);
        }
    }
    assert!(peak > 1.45, "Altura máxima del vehículo: {peak}");
}
