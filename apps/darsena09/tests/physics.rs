use bevy::math::{Vec3, vec3};
use simulacion::{
    DT,
    construction::{Assembly, LinkKind, Tuning},
    model::{Body, Kind},
    physics::Physics,
    player::{Mode, MoveInput, Player},
    tools::{Grip, launch},
};

fn floor() -> Body {
    Body::new(Kind::Block, Vec3::NEG_Y * 0.5)
        .sized(vec3(16., 1., 16.))
        .fixed()
}

fn empty(parts: &Assembly) -> Physics {
    Physics::new(parts, std::iter::empty())
}

fn tick(physics: &mut Physics, parts: &mut Assembly, gravity: f32, n: usize) {
    for _ in 0..n {
        physics.step(gravity);
        assert_eq!(physics.sync(parts), 0, "estado no finito");
    }
}

#[test]
fn free_fall_from_rest() {
    let mut a = Assembly::default();
    let id = a.add(Body::new(Kind::Ball, Vec3::Y * 8.));
    let mut p = empty(&a);
    tick(&mut p, &mut a, 9.81, 120);
    let b = &a.bodies[&id];
    assert!((b.vel.y + 9.81).abs() < 0.002, "v = {}", b.vel.y);
    assert!(
        (b.pose.pos.y - (8. - 9.81 / 2.)).abs() < 0.05,
        "y = {}",
        b.pose.pos.y
    );
}

#[test]
fn impulse_divided_by_mass() {
    let mut a = Assembly::default();
    let id = a.add(Body::new(Kind::Block, Vec3::ZERO));
    let mut p = empty(&a);
    p.world.apply_impulse(id, Vec3::X * 36.);
    assert!((p.world.velocity(id).x - 3.).abs() < 1e-4);
    launch(&mut p, id, Vec3::Z);
    assert!(p.world.velocity(id).z > 10.);
}

#[test]
fn rebound_and_ccd() {
    let mut a = Assembly::default();
    let id = a.add(Body::new(Kind::Ball, Vec3::Y * 0.33).sized(Vec3::splat(0.1)));
    a.bodies.get_mut(&id).unwrap().vel = Vec3::NEG_Y * 68.;
    let plate = Body::new(Kind::Plate, Vec3::ZERO)
        .sized(vec3(4., 0.06, 4.))
        .fixed();
    let mut p = Physics::new(&a, [&plate].into_iter());
    tick(&mut p, &mut a, 9.81, 5);
    let b = &a.bodies[&id];
    assert!(b.pose.pos.y > 0. && b.vel.y > 0., "{b:?}");
}

#[test]
fn friction_shortens_slide() {
    fn distance(f: f32) -> f32 {
        let mut a = Assembly::default();
        let id = a.add(Body::new(Kind::Block, Vec3::Y * 0.412));
        let b = a.bodies.get_mut(&id).unwrap();
        b.vel.x = 4.;
        b.friction = f;
        b.bounce = 0.;
        let mut ground = floor();
        ground.friction = f;
        ground.bounce = 0.;
        let mut p = Physics::new(&a, [&ground].into_iter());
        tick(&mut p, &mut a, 9.81, 120);
        a.bodies[&id].pose.pos.x
    }
    let rough = distance(0.6);
    let ideal = 4.0 * 4. / (2. * 0.6 * 9.81);
    assert!((rough - ideal).abs() < 0.3, "x = {rough}");
    assert!(distance(0.01) > rough + 1.5);
}

#[test]
fn spring_equilibrium() {
    let mut a = Assembly::default();
    let top = a.add(Body::new(Kind::Block, Vec3::Y * 5.).fixed());
    let load = a.add(Body::new(Kind::Ball, Vec3::Y * 3.));
    let t = Tuning {
        stiffness: 200.,
        damping: 40.,
        ..Default::default()
    };
    a.link(top, load, LinkKind::Spring, Vec3::ZERO, Vec3::Y, t);
    let mut p = empty(&a);
    tick(&mut p, &mut a, 9.81, 360);
    let extension = 3. - a.bodies[&load].pose.pos.y;
    assert!(
        (extension - 4. * 9.81 / 200.).abs() < 0.025,
        "elongación = {extension}"
    );
}

#[test]
fn rigid_and_radial_joints() {
    for kind in [
        LinkKind::Weld,
        LinkKind::Ball,
        LinkKind::Distance,
        LinkKind::Rope,
    ] {
        let mut a = Assembly::default();
        let top = a.add(Body::new(Kind::Block, Vec3::Y * 3.).fixed());
        let load = a.add(Body::new(Kind::Ball, Vec3::Y));
        a.link(top, load, kind, Vec3::Y * 3., Vec3::X, Tuning::default());
        let mut p = empty(&a);
        p.world.apply_impulse(load, Vec3::X * 5.);
        tick(&mut p, &mut a, 9.81, 240);
        let pos = a.bodies[&load].pose.pos;
        assert!(
            (pos.distance(Vec3::Y * 3.) - 2.).abs() < 0.035,
            "{kind:?} {pos}"
        );
        if kind == LinkKind::Weld {
            assert!(pos.x.abs() < 0.01);
        }
        a.remove(top);
        p.world.remove(top);
        p.world.refresh();
        assert_eq!(
            (
                a.links.len(),
                p.world.joint_count(),
                p.world.link_count(),
                p.world.body_count(),
                p.world.collider_count()
            ),
            (0, 0, 0, 1, 1)
        );
    }
}

#[test]
fn hinge_motor_turns_and_stays_on_axis() {
    let mut a = Assembly::default();
    let base = a.add(Body::new(Kind::Motor, Vec3::ZERO).fixed());
    let rotor = a.add(Body::new(Kind::Beam, Vec3::Y));
    let id = a.link(
        base,
        rotor,
        LinkKind::Axle,
        Vec3::Y,
        Vec3::Y,
        Tuning::default(),
    );
    let mut p = empty(&a);
    a.links.get_mut(&id).unwrap().active = true;
    p.update_link(id, &a.links[&id]);
    tick(&mut p, &mut a, 9.81, 240);
    let b = &a.bodies[&rotor];
    assert!(b.pose.pos.distance(Vec3::Y) < 0.015);
    assert!((b.spin.y - 3.).abs() < 0.1, "{b:?}");
}

#[test]
fn grip_respects_wall_and_weight() {
    let player = Player::new(Vec3::ZERO);
    let wall = Body::new(Kind::Block, vec3(0., 1., -5.))
        .sized(vec3(10., 4., 0.1))
        .fixed();
    let travel = |mass: f32, precision: bool| {
        let mut a = Assembly::default();
        let id = a.add(Body::new(Kind::Block, player.eye() + player.dir() * 2.));
        a.bodies.get_mut(&id).unwrap().mass = mass;
        let mut p = Physics::new(&a, [&wall].into_iter());
        let mut grip = Grip::grab(id, &a, &player, precision, &Default::default()).unwrap();
        grip.distance = 7.;
        for _ in 0..10 {
            grip.pull(&a, &mut p, &player, 9.81, 0.);
            tick(&mut p, &mut a, 9.81, 1);
        }
        let travel = -a.bodies[&id].pose.pos.z;
        for _ in 0..180 {
            grip.pull(&a, &mut p, &player, 9.81, 0.);
            tick(&mut p, &mut a, 9.81, 1);
            assert!(a.bodies[&id].pose.pos.z > -4.62);
        }
        travel
    };
    assert!(travel(8., false) > travel(180., false) + 0.15);
    assert!(travel(180., true) > travel(180., false) + 0.15);
}

#[test]
fn walk_jump_and_flight_modes() {
    let mut player = Player::new(Vec3::Y * 0.06);
    let wall = Body::new(Kind::Block, vec3(0., 1., -3.)).sized(vec3(6., 4., 0.2));
    let mut p = Physics::new(&Assembly::default(), [&floor(), &wall].into_iter());
    let mut input = MoveInput::default();
    for _ in 0..60 {
        player.step(input, &mut p, 9.81, 3.);
    }
    assert!(player.grounded);
    input.jump = true;
    player.step(input, &mut p, 9.81, 3.);
    input.jump = false;
    for _ in 0..60 {
        player.step(input, &mut p, 9.81, 3.);
    }
    assert!(player.feet.y > 1.3);
    player.set_mode(Mode::Fly, &p);
    input.forward = 1.;
    for _ in 0..120 {
        player.step(input, &mut p, 9.81, 3.);
    }
    assert!(player.feet.z > -2.61 && player.feet.z < -2.);
    player.set_mode(Mode::Noclip, &p);
    for _ in 0..120 {
        player.step(input, &mut p, 9.81, 3.);
    }
    assert!(player.feet.z < -6.);
    assert_eq!(DT, 1. / 120.);
}

#[test]
fn lunar_scene_matches_independent_world_step_by_step() {
    use engine_physics::{Shape, SimulationConfig, World};
    use simulacion::{
        maps::Map,
        simulation::{Scene, Simulation},
    };

    let mut scene = Scene::new(Map::Moon);
    scene.parts = Assembly::default();
    let ball = Body::new(Kind::Ball, vec3(0., 8., 8.));
    let mut independent = engine_physics::Body::new(Shape::Ball, ball.size, ball.mass);
    independent.pose = ball.pose;
    let id = scene.parts.add(ball);
    let config = SimulationConfig {
        gravity: Vec3::NEG_Y * scene.gravity,
        ..Default::default()
    };
    let mut world = World::new(config).unwrap();
    world.add(id, &independent);
    let mut game = Simulation::new(scene);
    assert_eq!(game.physics.world.config(), config);
    for _ in 0..120 {
        world.step();
        game.step_bodies(0.);
        let piece = &game.scene.parts.bodies[&id];
        assert!(piece.pose.pos.distance(world.pose(id).pos) < 1e-5);
        assert!(piece.vel.distance(world.velocity(id)) < 1e-5);
    }
    game.scene.gravity = 0.;
    game.rebuild();
    assert_eq!(game.physics.world.config().gravity, Vec3::ZERO);
}
