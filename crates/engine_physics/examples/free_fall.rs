//! Caída libre desde 10 m, sin suelo ni resistencia del aire.
use engine_physics::{Body, Shape, SimulationConfig, Vec3, World};

fn main() -> Result<(), &'static str> {
    let config = SimulationConfig {
        dt: 1. / 240.,
        ..Default::default()
    };
    let mut world = World::new(config)?;
    let mut ball = Body::new(Shape::Ball, Vec3::splat(0.2), 1.);
    ball.pose.pos.y = 10.;
    world.add(1, &ball);

    let steps = 240;
    for _ in 0..steps {
        world.step();
    }
    let t = steps as f32 * config.dt;
    let y = world.pose(1).pos.y;
    let vy = world.velocity(1).y;
    let exact = ball.pose.pos.y + 0.5 * config.gravity.y * t * t;
    println!("t = {t:.3} s, y = {y:.6} m, vy = {vy:.6} m/s");
    println!(
        "Altura analítica = {exact:.6} m, error absoluto = {:.6} m",
        (y - exact).abs()
    );
    Ok(())
}
