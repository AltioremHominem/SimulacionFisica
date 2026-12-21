use engine_physics::{Body, Shape, SimulationConfig, Vec3, World};
use std::num::NonZeroUsize;

#[test]
fn rejects_invalid_configuration() {
    for dt in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(
            World::new(SimulationConfig {
                dt,
                ..Default::default()
            })
            .is_err()
        );
    }
    assert!(
        World::new(SimulationConfig {
            gravity: Vec3::NAN,
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn free_fall_converges_and_conserves_mechanical_energy_within_tolerance() {
    let run = |steps: u32| {
        let config = SimulationConfig {
            dt: 1. / steps as f32,
            ..Default::default()
        };
        let mut world = World::new(config).unwrap();
        let mut ball = Body::new(Shape::Ball, Vec3::ONE, 2.);
        ball.pose.pos.y = 10.;
        world.add(1, &ball);
        for _ in 0..steps {
            world.step();
        }
        let v = world.velocity(1);
        let y = world.pose(1).pos.y;
        assert!(v.distance(config.gravity) < 0.002, "{v:?}");
        let energy = ball.mass * (0.5 * v.length_squared() - config.gravity.y * y);
        let initial = -ball.mass * config.gravity.y * ball.pose.pos.y;
        assert!((energy / initial - 1.).abs() < 0.002, "{energy}");
        (y - (10. + 0.5 * config.gravity.y)).abs()
    };
    let coarse = run(120);
    let fine = run(240);
    assert!(coarse < 0.01 && fine < coarse * 0.7, "{coarse} {fine}");
}

#[test]
fn elastic_collision_preserves_momentum_and_kinetic_energy() {
    let mut world = World::new(SimulationConfig {
        gravity: Vec3::ZERO,
        ..Default::default()
    })
    .unwrap();
    for (id, x, mass, v) in [(1, -1., 1., 2.), (2, 1., 2., -1.)] {
        let mut ball = Body::new(Shape::Ball, Vec3::ONE, mass);
        ball.pose.pos.x = x;
        ball.vel.x = v;
        ball.bounce = 1.;
        ball.friction = 0.;
        world.add(id, &ball);
    }
    for _ in 0..90 {
        world.step();
    }
    let a = world.velocity(1);
    let b = world.velocity(2);
    assert!(a.x < 0. && b.x > 0.);
    assert!((a + 2. * b).length() < 1e-4);
    let kinetic = 0.5 * a.length_squared() + b.length_squared();
    assert!((kinetic - 3.).abs() < 0.003, "{kinetic}");
}

#[test]
fn custom_gravity_step_and_no_game_speed_cap() {
    let config = SimulationConfig {
        gravity: Vec3::X * 2.,
        dt: 0.01,
        solver_iterations: NonZeroUsize::new(8).unwrap(),
        max_ccd_substeps: 2,
    };
    let mut world = World::new(config).unwrap();
    world.add(1, &Body::new(Shape::Box, Vec3::ONE, 1.));
    world.apply_impulse(1, Vec3::Z * 100.);
    for _ in 0..50 {
        world.step();
    }
    assert!(world.velocity(1).distance(Vec3::new(1., 0., 100.)) < 1e-4);
    assert!((world.pose(1).pos.z - 50.).abs() < 0.001);
}
