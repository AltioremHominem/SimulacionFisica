//! Adaptación del grafo editable y de las reglas de Dársena 09 al mundo de Newton.
use crate::Id;
use crate::construction::{Assembly, Link, LinkKind};
use crate::model::Body;
use bevy::math::Vec3;
pub use engine_physics::{Hit, Impact};
use engine_physics::{Joint, JointKind, Motor, SimulationConfig, World};
use std::collections::BTreeMap;

impl From<&Body> for engine_physics::Body {
    fn from(b: &Body) -> Self {
        Self {
            solids: b.solids(),
            pose: b.pose,
            vel: b.vel,
            spin: b.spin,
            mass: b.mass,
            friction: b.friction,
            bounce: b.bounce,
            frozen: b.frozen,
        }
    }
}

fn joint(link: &Link) -> Option<Joint> {
    use LinkKind::*;
    let t = &link.tune;
    let kind = match link.kind {
        Weld => JointKind::Weld,
        Hinge | Axle => JointKind::Hinge,
        Slider => JointKind::Slider,
        Ball => JointKind::Ball,
        Rope => JointKind::Rope,
        Spring => JointKind::Spring {
            stiffness: t.stiffness,
            damping: t.damping,
        },
        Distance => JointKind::Distance,
        Signal => return None,
    };
    let slider = link.kind == Slider;
    let drive = link.kind.can_drive();
    let limits = (drive && t.limit > 0.).then(|| {
        let limit = if slider {
            t.limit
        } else {
            t.limit.min(std::f32::consts::PI - 0.001)
        };
        [if slider && t.motor { 0. } else { -limit }, limit]
    });
    let motor = (drive && t.motor).then(|| Motor {
        speed: match (slider, link.active) {
            (true, true) => t.speed.abs(),
            (true, false) => -t.speed.abs(),
            (false, true) => t.speed,
            (false, false) => 0.,
        },
        damping: t.damping.max(0.1),
        max_force: t.torque,
    });
    Some(Joint {
        kind,
        a: link.a,
        b: link.b,
        local_a: link.local_a,
        local_b: link.local_b,
        length: link.length,
        contacts: link.kind.spans(),
        limits,
        motor,
    })
}

pub struct Physics {
    pub world: World,
    shock: BTreeMap<Id, f32>,
}

impl Physics {
    pub fn new<'a>(parts: &Assembly, scenery: impl Iterator<Item = &'a Body>) -> Self {
        let mut sim = Self {
            shock: BTreeMap::new(),
            world: World::new(SimulationConfig::DEFAULT).expect("Configuración de Dársena"),
        };
        for fixture in scenery {
            sim.world.add_fixture(&fixture.into());
        }
        for (&id, body) in &parts.bodies {
            sim.add(id, body);
        }
        for (&id, link) in &parts.links {
            sim.connect(id, link);
        }
        sim.world.refresh();
        sim
    }

    pub fn add(&mut self, id: Id, body: &Body) {
        self.world.add(id, &body.into());
    }

    pub fn connect(&mut self, id: Id, link: &Link) {
        if let Some(j) = joint(link) {
            self.world.connect(id, &j);
        }
    }

    pub fn update_link(&mut self, id: Id, link: &Link) {
        if let Some(j) = joint(link) {
            self.world.update_link(id, &j);
        }
    }

    pub fn step(&mut self, gravity: f32) {
        self.world.set_gravity(Vec3::NEG_Y * gravity);
        // Estimación de choques breves usada exclusivamente para la rotura.
        self.shock.clear();
        let dt = self.world.config().dt;
        for (id, speed, inv_mass) in self.world.joint_motion() {
            self.shock.insert(id, speed / (inv_mass * dt));
        }
        self.world.step();
    }

    /// Indicador de sobrecarga del juego, sin interpretación de fuerza exacta.
    pub fn load(&self, id: Id) -> f32 {
        let Some((constraint, limit, motor)) = self.world.joint_impulses(id) else {
            return 0.;
        };
        let config = self.world.config();
        let steady =
            (constraint + limit + motor) * config.solver_iterations.get() as f32 / config.dt;
        steady.max(*self.shock.get(&id).unwrap_or(&0.))
    }

    pub fn sync(&mut self, parts: &mut Assembly) -> usize {
        let mut recoveries = 0;
        for (&id, body) in &mut parts.bodies {
            let p = self.world.pose(id);
            let vel = self.world.velocity(id);
            let spin = self.world.angular_velocity(id);
            if !p.valid() || !vel.is_finite() || !spin.is_finite() {
                self.world.set_pose(id, body.pose);
                self.world.set_velocity(id, Vec3::ZERO);
                self.world.set_angular_velocity(id, Vec3::ZERO);
                body.vel = Vec3::ZERO;
                body.spin = Vec3::ZERO;
                recoveries += 1;
                continue;
            }
            body.pose = p;
            body.vel = vel.clamp_length_max(75.);
            body.spin = spin.clamp_length_max(55.);
            if vel != body.vel {
                self.world.set_velocity(id, body.vel);
            }
            if spin != body.spin {
                self.world.set_angular_velocity(id, body.spin);
            }
        }
        recoveries
    }
}
