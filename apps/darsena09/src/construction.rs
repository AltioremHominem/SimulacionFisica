use crate::Id;
use crate::model::{Body, Pose};
use bevy::math::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkKind {
    Weld,
    Hinge,
    Axle,
    Slider,
    Ball,
    Rope,
    Spring,
    Distance,
    Signal,
}

impl LinkKind {
    pub const ALL: [Self; 9] = [
        Self::Weld,
        Self::Hinge,
        Self::Axle,
        Self::Slider,
        Self::Ball,
        Self::Rope,
        Self::Spring,
        Self::Distance,
        Self::Signal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Weld => "Soldadura",
            Self::Hinge => "Bisagra",
            Self::Axle => "Eje motorizado",
            Self::Slider => "Corredera",
            Self::Ball => "Rótula",
            Self::Rope => "Cuerda",
            Self::Spring => "Resorte",
            Self::Distance => "Distancia",
            Self::Signal => "Señal",
        }
    }

    pub fn can_drive(self) -> bool {
        matches!(self, Self::Hinge | Self::Axle | Self::Slider)
    }

    pub fn spans(self) -> bool {
        matches!(
            self,
            Self::Rope | Self::Spring | Self::Distance | Self::Signal
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tuning {
    pub speed: f32,
    pub torque: f32,
    pub damping: f32,
    pub stiffness: f32,
    pub limit: f32,
    pub breaking: f32,
    pub motor: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            speed: 3.,
            torque: 500.,
            damping: 16.,
            stiffness: 350.,
            limit: 0.,
            breaking: 0.,
            motor: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub a: Id,
    pub b: Id,
    pub kind: LinkKind,
    pub local_a: Pose,
    pub local_b: Pose,
    pub length: f32,
    pub tune: Tuning,
    pub active: bool,
}

impl Link {
    pub fn axis(&self, parts: &Assembly) -> Vec3 {
        parts.bodies[&self.a].pose.rot * self.local_a.rot * Vec3::X
    }

    pub fn anchors(&self, parts: &Assembly) -> (Vec3, Vec3) {
        (
            parts.bodies[&self.a].pose.transform(self.local_a.pos),
            parts.bodies[&self.b].pose.transform(self.local_b.pos),
        )
    }
}

/// Tanto una escena como un prefabricado se representan con este grafo.
/// El 0 se reserva para el escenario fijo. Los identificadores no son handles de Rapier.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Assembly {
    pub bodies: BTreeMap<Id, Body>,
    pub links: BTreeMap<Id, Link>,
    pub last: Id,
}

impl Assembly {
    pub fn add(&mut self, body: Body) -> Id {
        self.last += 1;
        self.bodies.insert(self.last, body);
        self.last
    }

    pub fn link(
        &mut self,
        a: Id,
        b: Id,
        kind: LinkKind,
        pivot: Vec3,
        axis: Vec3,
        mut tune: Tuning,
    ) -> Id {
        let pa = self.bodies[&a].pose;
        let pb = self.bodies[&b].pose;
        let basis = Pose {
            pos: pivot,
            rot: Quat::from_rotation_arc(Vec3::X, axis.try_normalize().unwrap_or(Vec3::Y)),
        };
        let (local_a, local_b) = if kind.spans() {
            (Pose::default(), Pose::default())
        } else {
            (pa.inverse().compose(basis), pb.inverse().compose(basis))
        };
        if kind == LinkKind::Axle {
            tune.motor = true;
        }
        if kind == LinkKind::Slider && tune.limit == 0. {
            tune.limit = 2.;
        }
        let length = pa.pos.distance(pb.pos).max(0.03);
        self.last += 1;
        self.links.insert(
            self.last,
            Link {
                a,
                b,
                kind,
                local_a,
                local_b,
                length,
                tune,
                active: false,
            },
        );
        self.last
    }

    pub fn remove(&mut self, id: Id) {
        self.bodies.remove(&id);
        self.links.retain(|_, link| link.a != id && link.b != id);
    }

    pub fn connected(&self, start: Id) -> BTreeSet<Id> {
        let mut result = BTreeSet::from([start]);
        let mut frontier = vec![start];
        while let Some(id) = frontier.pop() {
            for l in self.links.values() {
                let other = if l.a == id {
                    l.b
                } else if l.b == id {
                    l.a
                } else {
                    continue;
                };
                if result.insert(other) {
                    frontier.push(other);
                }
            }
        }
        result
    }

    pub fn subset(&self, ids: &BTreeSet<Id>) -> Self {
        let mut out = self.clone();
        out.bodies.retain(|i, _| ids.contains(i));
        out.links
            .retain(|_, l| ids.contains(&l.a) && ids.contains(&l.b));
        out
    }

    pub fn transform(&mut self, pose: Pose) {
        for body in self.bodies.values_mut() {
            body.pose = pose.compose(body.pose);
            body.vel = pose.rot * body.vel;
            body.spin = pose.rot * body.spin;
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = -low;
        for b in self.bodies.values() {
            let r = Vec3::new(b.support(Vec3::X), b.support(Vec3::Y), b.support(Vec3::Z));
            low = low.min(b.pose.pos - r);
            high = high.max(b.pose.pos + r);
        }
        (low, high)
    }

    pub fn recenter(&mut self) {
        if self.bodies.is_empty() {
            return;
        }
        let (low, high) = self.bounds();
        self.transform(Pose::at(-(low + high) * 0.5));
        for b in self.bodies.values_mut() {
            b.spin = Vec3::ZERO;
            b.vel = Vec3::ZERO;
        }
    }

    pub fn merge(&mut self, other: &Self) -> Vec<Id> {
        let mut remap = BTreeMap::new();
        for (&id, b) in &other.bodies {
            remap.insert(id, self.add(b.clone()));
        }
        for link in other.links.values() {
            self.last += 1;
            self.links.insert(
                self.last,
                Link {
                    a: remap[&link.a],
                    b: remap[&link.b],
                    ..link.clone()
                },
            );
        }
        remap.into_values().collect()
    }
}
