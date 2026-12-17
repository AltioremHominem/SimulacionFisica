use crate::{
    DT, Id,
    construction::Assembly,
    model::Pose,
    physics::{Physics, g, v},
    player::Player,
};
use bevy::math::{Quat, Vec3};
use rapier3d::prelude::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Gravity,
    Precision,
    Build,
    Place,
    Salvage,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gravity => "Gravedad",
            Self::Precision => "Precisión",
            Self::Build => "Ensamble",
            Self::Place => "Colocación",
            Self::Salvage => "Desmontaje",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Grip {
    pub primary: Id,
    pub members: Vec<(Id, Pose)>,
    pub precision: bool,
    pub distance: f32,
    pub min_distance: f32,
    pub rotation: Quat,
    pub target: Vec3,
}

impl Grip {
    pub fn grab(
        id: Id,
        parts: &Assembly,
        player: &Player,
        precision: bool,
        selection: &BTreeSet<Id>,
    ) -> Result<Self, &'static str> {
        let b = parts.bodies.get(&id).ok_or("Apunta a una pieza")?;
        if b.frozen {
            return Err("Pieza fija · F para liberar");
        }
        if !precision && b.mass > 210. {
            return Err("Demasiado peso · Usa precisión [2]");
        }
        let mut members = vec![(id, Pose::default())];
        if precision && selection.contains(&id) {
            for other in selection {
                if *other != id
                    && let Some(m) = parts.bodies.get(other)
                    && !m.frozen
                {
                    members.push((*other, b.pose.inverse().compose(m.pose)));
                }
            }
        }
        let min_distance = (b.size.max_element() * 0.5 + 0.95).max(1.55);
        let distance = if precision {
            player.eye().distance(b.pose.pos).clamp(min_distance, 35.)
        } else {
            min_distance.max(2.8)
        };
        Ok(Self {
            primary: id,
            members,
            precision,
            distance,
            min_distance,
            rotation: b.pose.rot,
            target: b.pose.pos,
        })
    }

    pub fn scroll(&mut self, amount: f32) {
        self.distance = (self.distance + amount * (0.12 * self.distance).max(0.25))
            .clamp(self.min_distance, if self.precision { 35. } else { 12. });
    }

    pub fn rotate(&mut self, player: &Player, dx: f32, dy: f32, roll: f32) {
        let right = player.rotation() * Vec3::X;
        self.rotation = (Quat::from_axis_angle(player.dir(), roll)
            * Quat::from_axis_angle(right, dy)
            * Quat::from_rotation_y(dx)
            * self.rotation)
            .normalize();
    }

    pub fn snap_rotation(&mut self, increment: f32) {
        let (y, x, z) = self.rotation.to_euler(bevy::math::EulerRot::YXZ);
        let round = |a: f32| (a / increment).round() * increment;
        self.rotation = Quat::from_euler(bevy::math::EulerRot::YXZ, round(y), round(x), round(z));
    }

    pub fn pull(
        &mut self,
        parts: &Assembly,
        physics: &mut Physics,
        player: &Player,
        gravity: f32,
        grid: f32,
    ) -> bool {
        let Some(primary) = parts.bodies.get(&self.primary) else {
            return false;
        };
        if primary.frozen || primary.pose.pos.distance(player.eye()) > 48. {
            return false;
        }
        let dir = player.dir();
        let allows = |_: ColliderHandle, c: &Collider| {
            !self.members.iter().any(|(id, _)| *id == c.user_data as Id)
        };
        let wall = physics.ray(
            player.eye(),
            dir,
            self.distance + primary.size.length(),
            QueryFilter::default().predicate(&allows),
        );
        let mut target = player.eye() + dir * self.distance;
        if self.precision && grid > 0. {
            target = (target / grid).round() * grid;
        }
        if let Some(hit) = wall {
            let extent = primary.support(hit.normal) + 0.055;
            let gap = (target - hit.point).dot(hit.normal);
            if gap < extent {
                target += hit.normal * (extent - gap);
            }
        }
        self.target = target;
        let reference = Pose {
            pos: target,
            rot: self.rotation,
        };
        for &(id, offset) in &self.members {
            let Some(body) = parts.bodies.get(&id) else {
                continue;
            };
            if body.frozen {
                continue;
            }
            let goal = reference.compose(offset);
            let rb = physics.get_mut(id);
            let weight = body.mass;
            let (omega, limit, max_vel) = if self.precision {
                (28., weight * 190., 18.)
            } else {
                ((15. * (20. / weight).powf(0.15)).clamp(8., 19.), 2400., 15.)
            };
            // PD amortiguado, saturación tanto de velocidad deseada como de impulso.
            let delta = goal.pos - body.pose.pos;
            let desired = (delta * (omega * 0.5)).clamp_length_max(max_vel);
            let acceleration = (desired - g(*rb.linvel())) * (2. * omega) + Vec3::Y * gravity;
            let force = (acceleration * weight).clamp_length_max(limit.min(weight * 210.));
            rb.apply_impulse(v(force * DT), true);
            let mut error = goal.rot * body.pose.rot.inverse();
            if error.w < 0. {
                error = -error;
            }
            let angular = (error.to_scaled_axis() * omega * omega - g(*rb.angvel()) * (2. * omega))
                .clamp_length_max(180.);
            let inertia = rb.mass_properties().effective_angular_inertia();
            let torque = g(inertia * v(angular)).clamp_length_max(if self.precision {
                weight * 220.
            } else {
                720.
            });
            rb.apply_torque_impulse(v(torque * DT), true);
        }
        true
    }
}

pub fn launch(physics: &mut Physics, id: Id, dir: Vec3) {
    let rb = physics.get_mut(id);
    if !rb.is_dynamic() {
        return;
    }
    let speed = (110. / rb.mass().sqrt()).clamp(3., 34.);
    let impulse = ((dir * speed - g(*rb.linvel())) * rb.mass()).clamp_length_max(710.);
    rb.apply_impulse(v(impulse), true);
}
