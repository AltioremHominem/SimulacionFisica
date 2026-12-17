//! Soluciones físicas de los tres encargos. No se editan los contadores de objetivos.
use bevy::math::{Vec3, vec3};
use simulacion::{
    construction::Assembly,
    maps::Map,
    model::{Body, Kind},
    persistence::{decode, encode},
    player::{Mode, MoveInput},
    simulation::{Event, Scene, Simulation},
    tools::{Grip, launch},
};
use std::collections::BTreeSet;

fn tick(s: &mut Simulation, n: usize, forward: f32) {
    for _ in 0..n {
        s.step(
            MoveInput {
                forward,
                ..Default::default()
            },
            3.,
            0.,
        );
    }
    assert_eq!(s.recoveries, 0);
}

fn grab(s: &mut Simulation, x: f32, precision: bool, selected: BTreeSet<u64>) -> u64 {
    let p = &mut s.scene.player;
    p.mode = Mode::Fly;
    p.teleport(vec3(x, 0.1, 8.));
    p.pitch = -0.38;
    let id = s.hit().unwrap().id;
    let grip = Grip::grab(id, &s.scene.parts, &s.scene.player, precision, &selected).unwrap();
    s.grip = Some(grip);
    s.scene.player.pitch = 0.;
    tick(s, 100, 0.);
    id
}

#[test]
fn deliver_ball_and_three_crates_then_launch_cylinders() {
    let mut s = Simulation::new(Scene::new(Map::Trials));
    tick(&mut s, 120, 0.);
    assert_eq!(grab(&mut s, -10., false, BTreeSet::new()), 2);
    tick(&mut s, 191, 1.);
    tick(&mut s, 120, 0.);
    s.grip = None;
    tick(&mut s, 410, 0.);
    assert!(s.scene.trials.complete[0], "{:?}", s.scene.parts.bodies[&2]);
    assert_eq!(grab(&mut s, 0., true, BTreeSet::from([4, 5, 6])), 5);
    for _ in 0..24 {
        s.step(
            MoveInput {
                up: true,
                ..Default::default()
            },
            3.,
            0.,
        );
    }
    tick(&mut s, 190, 1.);
    tick(&mut s, 150, 0.);
    assert!(
        !s.scene.trials.complete[1],
        "La carga sostenida aún no vale"
    );
    s.grip = None;
    tick(&mut s, 260, 0.);
    assert!(s.scene.trials.complete[1], "{} kg", s.cargo_mass);
    assert!((s.cargo_mass - 63.).abs() < 0.01);
    for x in [8.38, 10., 11.62] {
        let id = grab(&mut s, x, false, BTreeSet::new());
        assert_eq!(s.scene.parts.bodies[&id].kind, Kind::Cylinder);
        s.grip = None;
        launch(&mut s.physics, id, Vec3::NEG_Z);
        tick(&mut s, 95, 0.);
    }
    assert_eq!(s.scene.trials.complete, [true; 3]);
    assert_eq!(
        s.events
            .iter()
            .filter(|e| matches!(e, Event::Completed(_)))
            .count(),
        3
    );
    let mut again = Simulation::new(decode(&encode(&s.scene).unwrap()).unwrap());
    tick(&mut again, 130, 0.);
    assert_eq!(again.scene.trials.complete, [true; 3]);
    assert!(
        !again
            .events
            .iter()
            .any(|e| matches!(e, Event::Completed(_)))
    );
}

#[test]
fn suspended_load_does_not_count_then_falling_pieces_solve_all_three() {
    let mut s = Simulation::new(Scene::new(Map::Trials));
    let mut a = Assembly::default();
    a.add(Body::new(Kind::Ball, vec3(-10., 1.45, -6.)).fixed());
    a.add(Body::new(Kind::Plane, vec3(0., 3., -6.)).fixed());
    a.add(
        Body::new(Kind::Beam, vec3(10., 6., -5.25))
            .sized(vec3(5., 0.4, 0.4))
            .fixed(),
    );
    let ids = s.add_assembly(&a);
    tick(&mut s, 250, 0.);
    assert_eq!(s.scene.trials.complete, [false; 3]);
    for id in ids {
        s.freeze(id, false);
    }
    tick(&mut s, 480, 0.);
    assert_eq!(s.scene.trials.complete, [true; 3], "{:?}", s.scene.trials);
}

#[test]
fn floating_objects_need_support_even_when_stationary() {
    let mut scene = Scene::new(Map::Trials);
    scene.gravity = 0.;
    scene.parts.add(Body::new(Kind::Ball, vec3(-10., 1., -6.)));
    scene.parts.add(Body::new(Kind::Plane, vec3(0., 3., -6.)));
    let mut s = Simulation::new(scene);
    tick(&mut s, 150, 0.);
    assert_eq!(s.scene.trials.complete, [false; 3]);
    assert_eq!(s.cargo_mass, 0.);
    s.scene.gravity = 9.81;
    tick(&mut s, 480, 0.);
    assert_eq!(s.scene.trials.complete, [true, true, false]);
}

#[test]
fn pedestal_counts_a_stack_once_including_the_top_crate() {
    let mut scene = Scene::new(Map::Trials);
    for i in 0..3 {
        let y = 2.53 + 1.05 * i as f32;
        scene.parts.add(Body::new(Kind::Crate, vec3(0., y, -6.)));
    }
    let mut s = Simulation::new(scene);
    tick(&mut s, 60, 0.);
    assert!(!s.scene.trials.complete[1]);
    tick(&mut s, 420, 0.);
    assert_eq!(s.cargo_mass, 63.);
    assert!(s.scene.trials.complete[1]);
}
