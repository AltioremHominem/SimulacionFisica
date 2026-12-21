use bevy::math::{Quat, Vec3, vec3};
use simulacion::{
    construction::{Assembly, LinkKind, Tuning},
    kits::Kit,
    maps::Map,
    model::{Body, Kind, Pose},
    player::{Mode, MoveInput, Player},
    simulation::{Scene, Simulation},
    tools::Grip,
};

fn empty() -> Simulation {
    let mut scene = Scene::new(Map::Pier);
    scene.parts = Assembly::default();
    Simulation::new(scene)
}

fn advance(sim: &mut Simulation, input: MoveInput, n: usize) {
    for _ in 0..n {
        sim.step(input, 3., 0.);
        assert!(sim.scene.player.valid());
    }
    assert_eq!(sim.recoveries, 0);
}

#[test]
fn ramp_and_steps_are_walkable() {
    let mut s = empty();
    s.scene.player.teleport(vec3(-13., 0.04, 11.2));
    let walk = MoveInput {
        forward: 1.,
        ..MoveInput::default()
    };
    advance(&mut s, walk, 250);
    let player = &s.scene.player;
    assert!(player.grounded && player.vel.z < -5.2);
    assert!(
        (player.feet.y - 2.65).abs() < 0.05 && player.feet.z < 2.8,
        "subida: {player:?}"
    );
    advance(&mut s, walk, 335);
    assert!(s.scene.player.feet.y < 0.2, "bajada: {:?}", s.scene.player);
    s.scene.player.yaw = std::f32::consts::PI;
    advance(&mut s, walk, 275);
    assert!(s.scene.player.feet.y > 2.55, "rampa: {:?}", s.scene.player);
    advance(&mut s, walk, 250);
    assert!(
        s.scene.player.feet.y < 0.1 && s.scene.player.feet.z > 9.8,
        "bajada: {:?}",
        s.scene.player
    );
}

#[test]
fn crouch_cannot_stand_through_roof() {
    let mut s = empty();
    let roof = Body::new(Kind::Plate, vec3(0., 1.48, 7.))
        .sized(vec3(4., 0.28, 2.))
        .fixed();
    let mut a = Assembly::default();
    a.add(roof);
    s.add_assembly(&a);
    advance(
        &mut s,
        MoveInput {
            forward: 1.,
            crouch: true,
            ..Default::default()
        },
        150,
    );
    advance(&mut s, MoveInput::default(), 10);
    assert!(s.scene.player.low);
    assert!(
        (s.scene.player.feet.z - 7.).abs() < 0.8,
        "{:?}",
        s.scene.player
    );
    advance(
        &mut s,
        MoveInput {
            forward: 1.,
            ..Default::default()
        },
        100,
    );
    assert!(!s.scene.player.low);
}

#[test]
fn free_camera_returns_to_saved_view() {
    let mut s = empty();
    let eyes = s.scene.player.eye();
    s.scene.player.set_mode(Mode::Spectator, &s.physics);
    advance(
        &mut s,
        MoveInput {
            up: true,
            forward: 1.,
            ..Default::default()
        },
        180,
    );
    assert!(s.scene.player.eye().distance(eyes) > 5.);
    s.scene.player.set_mode(Mode::Spectator, &s.physics);
    assert_eq!(s.scene.player.mode, Mode::Walk);
    assert_eq!(s.scene.player.eye(), eyes);
}

#[test]
fn jump_buffer_and_air_control() {
    let mut s = empty();
    let mut p = Player::new(Vec3::Y * 0.03);
    p.step(
        MoveInput {
            jump: true,
            ..Default::default()
        },
        &mut s.physics,
        9.81,
        0.,
    );
    let right = MoveInput {
        right: 1.,
        ..Default::default()
    };
    for _ in 0..40 {
        p.step(MoveInput::default(), &mut s.physics, 9.81, 0.);
    }
    assert!(p.feet.y > 0.95);
    let mut steer = p.clone();
    for _ in 0..40 {
        p.step(right, &mut s.physics, 9.81, 0.);
        steer.step(right, &mut s.physics, 9.81, 4.);
    }
    assert!(p.feet.x.abs() < 1e-4);
    assert!(steer.feet.x > 0.45);
}

#[test]
fn slow_stack_sleeps_without_drift() {
    let mut s = empty();
    let mut a = Assembly::default();
    for i in 0..8 {
        a.add(Body::new(Kind::Block, Vec3::Y * (0.401 + i as f32 * 0.8)));
    }
    s.add_assembly(&a);
    advance(&mut s, MoveInput::default(), 1200);
    let top = s.scene.parts.bodies[&8].pose.pos;
    assert!(top.distance(Vec3::Y * 6.) < 0.1, "cima = {top}");
    assert!(
        s.scene
            .parts
            .bodies
            .keys()
            .all(|&id| s.physics.world.is_sleeping(id))
    );
}

#[test]
fn angle_and_distance_control_of_group() {
    let mut s = empty();
    let mut a = Assembly::default();
    let at = s.scene.player.eye() + Vec3::NEG_Z * 4.;
    a.add(Body::new(Kind::Block, at));
    a.add(Body::new(Kind::Block, at + Vec3::X * 1.5));
    let ids = s.add_assembly(&a);
    s.scene.player.pitch = 0.;
    let mut grip = Grip::grab(
        ids[0],
        &s.scene.parts,
        &s.scene.player,
        true,
        &ids.iter().copied().collect(),
    )
    .unwrap();
    grip.rotate(&s.scene.player, 1.59, 0., 0.);
    grip.snap_rotation(15f32.to_radians());
    grip.scroll(2.);
    let distance = grip.distance;
    s.grip = Some(grip);
    advance(&mut s, MoveInput::default(), 180);
    let (p, q) = (
        s.scene.parts.bodies[&ids[0]].pose,
        s.scene.parts.bodies[&ids[1]].pose,
    );
    assert!(
        p.pos
            .distance(s.scene.player.eye() + Vec3::NEG_Z * distance)
            < 0.025
    );
    assert!((p.rot * Vec3::X).distance(Vec3::NEG_Z) < 0.015);
    assert!((p.pos - q.pos).distance(Vec3::Z * 1.5) < 0.03);
}

#[test]
fn switch_timer_and_thruster_work() {
    let mut s = empty();
    let mut a = Assembly::default();
    let src = a.add(Body::new(Kind::Timer, vec3(5., 1., 1.)));
    let dest = a.add(Body::new(Kind::Thruster, Vec3::Y));
    a.link(
        src,
        dest,
        LinkKind::Signal,
        Vec3::ZERO,
        Vec3::Y,
        Tuning::default(),
    );
    s.add_assembly(&a);
    assert_eq!(s.activate(src), Some(true));
    advance(&mut s, MoveInput::default(), 30);
    assert!(s.scene.parts.bodies[&dest].enabled);
    assert!(s.physics.world.velocity(dest).y > 4.);
    advance(&mut s, MoveInput::default(), 100);
    assert!(!s.scene.parts.bodies[&dest].enabled);
    advance(&mut s, MoveInput::default(), 120);
    assert!(s.scene.parts.bodies[&dest].enabled);
}

#[test]
fn automatic_rescue_keeps_whole_assembly() {
    let mut s = empty();
    let mut a = Kit::Buggy.assemble();
    a.transform(Pose {
        pos: Vec3::NEG_Y * 17.,
        rot: Quat::from_rotation_y(0.32),
    });
    let ids = s.add_assembly(&a);
    advance(&mut s, MoveInput::default(), 2);
    assert_eq!(s.scene.parts.connected(ids[0]).len(), 6);
    assert!(s.scene.parts.bodies.values().all(|b| b.pose.pos.y > 0.));
}

#[test]
fn collision_stops_walking_and_flying_but_not_noclip() {
    for mode in [Mode::Walk, Mode::Fly, Mode::Noclip] {
        let mut s = empty();
        let mut barrier = Assembly::default();
        barrier.add(
            Body::new(Kind::Block, vec3(0., 1.5, 7.))
                .sized(vec3(12., 3., 0.25))
                .fixed(),
        );
        s.add_assembly(&barrier);
        s.scene.player.mode = mode;
        s.scene.player.pitch = 0.;
        advance(
            &mut s,
            MoveInput {
                forward: 1.,
                sprint: true,
                ..Default::default()
            },
            120,
        );
        let p = &s.scene.player;
        if mode == Mode::Noclip {
            assert!(p.feet.z < 0.);
        } else {
            assert!(
                (7.42..7.48).contains(&p.feet.z) && p.vel.z.abs() < 0.3,
                "{p:?}"
            );
        }
    }
}

#[test]
fn gravity_change_wakes_floating_objects() {
    let mut s = empty();
    s.scene.gravity = 0.;
    let mut a = Assembly::default();
    a.add(Body::new(Kind::Block, Vec3::Y * 5.));
    s.add_assembly(&a);
    advance(&mut s, MoveInput::default(), 500);
    assert!(s.physics.world.is_sleeping(1));
    s.scene.gravity = 9.81;
    advance(&mut s, MoveInput::default(), 60);
    assert!((3.7..3.9).contains(&s.scene.parts.bodies[&1].pose.pos.y));
}
