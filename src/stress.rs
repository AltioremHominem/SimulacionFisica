//! Escenario repetible con 100, 250 y 500 cuerpos despiertos y dos pasos por cuadro.
use bevy::{math::vec3, prelude::*};
use rapier3d::prelude::RigidBodyActivation;
use simulacion::{
    AMBER, BLUE, PALE, TEAL,
    construction::Assembly,
    maps::Map,
    model::{Body, Kind},
    player::MoveInput,
    simulation::{Scene, Simulation},
};
use std::time::Instant;

const COUNTS: [usize; 3] = [100, 250, 500];
const WARM: usize = 60;
const FRAMES: usize = 360;

pub fn create(count: usize) -> Simulation {
    let mut scene = Scene::new(Map::Pier);
    scene.parts = Assembly::default();
    scene.player.feet = vec3(0., 0.03, 11.);
    scene.player.pitch = -0.12;
    for i in 0..count {
        let row = i / 10 % 10;
        let layer = i / 100;
        let col = i % 10;
        let pos = vec3(
            (col as f32 - 4.5) * 0.79,
            0.52 + layer as f32 * 0.85,
            (row as f32 - 4.5) * 0.79,
        );
        let mut b = Body::new(if i % 5 == 0 { Kind::Ball } else { Kind::Block }, pos)
            .sized(Vec3::splat(0.68))
            .painted([AMBER, TEAL, BLUE, PALE][i % 4]);
        b.strength = 0.;
        b.bounce = if i % 5 == 0 { 0.62 } else { 0.08 };
        b.vel = vec3(
            (i as f32 * 2.4).cos() * 0.22,
            0.,
            (i as f32 * 1.9).sin() * 0.22,
        );
        scene.parts.add(b);
    }
    let mut sim = Simulation::new(scene);
    for (_, rb) in sim.physics.bodies.iter_mut() {
        *rb.activation_mut() = RigidBodyActivation::cannot_sleep();
    }
    sim
}

#[derive(Default)]
struct Samples(Vec<f64>);
impl Samples {
    fn summary(&mut self) -> (f64, f64, f64) {
        self.0.sort_unstable_by(f64::total_cmp);
        let n = self.0.len();
        let avg = self.0.iter().sum::<f64>() / n as f64;
        (avg, self.0[n * 95 / 100], self.0[n * 99 / 100])
    }
}

#[derive(Resource, Default)]
pub struct Bench {
    pub active: bool,
    index: usize,
    frame: usize,
    steps: Samples,
    frames: Samples,
    min_active: usize,
    last: Option<Instant>,
}

impl Bench {
    pub fn start(&mut self, sim: &mut Simulation) {
        self.active = true;
        *sim = create(COUNTS[self.index]);
        self.min_active = COUNTS[self.index];
        self.frame = 0;
        self.frames.0.clear();
        self.steps.0.clear();
        self.last = None;
    }

    fn step(&mut self, sim: &mut Simulation) {
        sim.events.clear();
        for _ in 0..2 {
            let start = Instant::now();
            sim.step(MoveInput::default(), 3., 0.);
            let cost = start.elapsed().as_secs_f64() * 1000.;
            if self.frame >= WARM {
                self.steps.0.push(cost);
            }
        }
        let awake = sim
            .physics
            .bodies
            .iter()
            .filter(|(_, b)| b.is_dynamic() && !b.is_sleeping())
            .count();
        self.min_active = self.min_active.min(awake);
        self.frame += 1;
    }

    fn report(&mut self, sim: &Simulation) {
        let (mean, p95, p99) = self.steps.summary();
        println!(
            "n={} activos_min={} pasos={} paso_ms media={mean:.3} p95={p95:.3} p99={p99:.3} recuperaciones={}",
            COUNTS[self.index],
            self.min_active,
            self.steps.0.len(),
            sim.recoveries
        );
        if !self.frames.0.is_empty() {
            let (mean, p95, p99) = self.frames.summary();
            println!(
                "n={} cuadros={} frame_ms media={mean:.3} p95={p95:.3} p99={p99:.3} FPS={:.1}",
                COUNTS[self.index],
                self.frames.0.len(),
                1000. / mean
            );
        }
        assert_eq!(self.min_active, COUNTS[self.index]);
        assert_eq!(sim.recoveries, 0);
    }
}

pub fn headless() {
    let mut b = Bench::default();
    for (index, &count) in COUNTS.iter().enumerate() {
        b.index = index;
        b.frame = 0;
        b.steps.0.clear();
        b.min_active = count;
        let mut sim = create(count);
        for _ in 0..WARM + FRAMES {
            b.step(&mut sim);
        }
        b.report(&sim);
    }
}

pub fn graphical(
    g: &mut crate::Game,
    b: &mut Bench,
    window: &Window,
    exit: &mut EventWriter<AppExit>,
) {
    if b.frame == WARM {
        println!(
            "Ventana {} × {} · {:?} · 2 pasos por cuadro",
            window.physical_width(),
            window.physical_height(),
            window.present_mode
        );
    }
    let now = Instant::now();
    if let Some(last) = b.last.replace(now)
        && b.frame > WARM
    {
        b.frames.0.push((now - last).as_secs_f64() * 1000.);
    }
    if b.frame == WARM + FRAMES {
        b.report(&g.sim);
        b.index += 1;
        if b.index == COUNTS.len() {
            b.active = false;
            exit.send(AppExit::Success);
            return;
        }
        b.start(&mut g.sim);
    }
    b.step(&mut g.sim);
    g.time_played += 1. / 60.;
}
