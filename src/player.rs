use crate::{
    DT,
    model::Pose,
    physics::{Physics, g, iso, v},
};
use bevy::math::{Quat, Vec3};
use rapier3d::{
    control::{CharacterAutostep, CharacterLength::Absolute, KinematicCharacterController},
    prelude::*,
};
use serde::{Deserialize, Serialize};

pub const HEIGHT: f32 = 1.8;
pub const LOW: f32 = 1.12;
const RADIUS: f32 = 0.31;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Walk,
    Fly,
    Noclip,
    Spectator,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Walk => "A pie",
            Self::Fly => "Vuelo",
            Self::Noclip => "Noclip",
            Self::Spectator => "Cámara libre",
        }
    }

    pub fn collides(self) -> bool {
        matches!(self, Self::Walk | Self::Fly)
    }
}

#[derive(Default, Clone, Copy)]
pub struct MoveInput {
    pub forward: f32,
    pub right: f32,
    pub up: bool,
    pub crouch: bool,
    pub sprint: bool,
    pub jump: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub mode: Mode,
    pub vel: Vec3,
    pub low: bool,
    pub grounded: bool,
    pub return_to: Option<(Vec3, f32, f32, Mode)>,
    grace: f32,
    jump_buffer: f32,
    eye_height: f32,
    step_offset: f32,
}

impl Player {
    pub fn valid(&self) -> bool {
        let pose_ok =
            |p: Vec3, y: f32, x: f32| p.length() < 1000. && y.is_finite() && x.abs() <= 1.56;
        pose_ok(self.feet, self.yaw, self.pitch)
            && self.vel.length() < 80.
            && (0.3..2.2).contains(&self.eye_height)
            && self.step_offset.abs() < 0.5
            && self.jump_buffer.is_finite()
            && self.grace.is_finite()
            && self.return_to.is_none_or(|(p, y, x, _)| pose_ok(p, y, x))
    }

    pub fn new(feet: Vec3) -> Self {
        Self {
            feet,
            yaw: 0.,
            pitch: -0.16,
            mode: Mode::Walk,
            vel: Vec3::ZERO,
            low: false,
            grounded: false,
            return_to: None,
            grace: 0.,
            jump_buffer: 0.,
            eye_height: HEIGHT - 0.15,
            step_offset: 0.,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * (self.eye_height + self.step_offset)
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }

    pub fn dir(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    pub fn height(&self) -> f32 {
        if self.low { LOW } else { HEIGHT }
    }

    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw - dx).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - dy).clamp(-1.55, 1.55);
    }

    pub fn clear_at(&self, pos: Vec3, height: f32, physics: &Physics) -> bool {
        let capsule = Capsule::new_y(height * 0.5 - RADIUS, RADIUS);
        let center = iso(Pose::at(pos + Vec3::Y * (height * 0.5)));
        physics
            .query
            .intersection_with_shape(
                &physics.bodies,
                &physics.colliders,
                &center,
                &capsule,
                QueryFilter::default(),
            )
            .is_none()
    }

    pub fn set_mode(&mut self, target: Mode, physics: &Physics) -> bool {
        if self.mode == Mode::Spectator
            && let Some((p, y, pitch, m)) = self.return_to.take()
        {
            self.teleport(p);
            self.yaw = y;
            self.pitch = pitch;
            self.mode = m;
            if target == Mode::Spectator {
                return true;
            }
        }
        if target == Mode::Spectator {
            self.return_to = Some((self.feet, self.yaw, self.pitch, self.mode));
        }
        let next = if target == self.mode {
            Mode::Walk
        } else {
            target
        };
        if next.collides() && !self.clear_at(self.feet, self.height(), physics) {
            return false;
        }
        self.mode = next;
        self.teleport(self.feet);
        true
    }

    pub fn teleport(&mut self, p: Vec3) {
        self.feet = p;
        self.vel = Vec3::ZERO;
        self.jump_buffer = 0.;
        self.grace = 0.;
        self.step_offset = 0.;
        self.grounded = false;
    }

    pub fn step(
        &mut self,
        input: MoveInput,
        physics: &mut Physics,
        gravity: f32,
        air_control: f32,
    ) {
        if input.jump {
            self.jump_buffer = 0.13;
        } else {
            self.jump_buffer -= DT;
        }
        let walking = self.mode == Mode::Walk;
        if input.crouch && walking {
            self.low = true;
        } else if self.low && (!self.mode.collides() || self.clear_at(self.feet, HEIGHT, physics)) {
            self.low = false;
        }
        self.eye_height += (self.height() - 0.15 - self.eye_height) * (DT * 16.);
        self.step_offset *= 1. - DT * 14.;
        let yaw = Quat::from_rotation_y(self.yaw);
        let forward = if walking {
            yaw * Vec3::NEG_Z
        } else {
            self.dir()
        };
        let vertical = if walking {
            0.
        } else {
            f32::from(input.up) - f32::from(input.crouch)
        };
        let wish = (forward * input.forward + yaw * Vec3::X * input.right + Vec3::Y * vertical)
            .clamp_length_max(1.);
        if walking {
            let max_speed = if self.low {
                2.45
            } else if input.sprint {
                8.6
            } else {
                5.25
            };
            if self.grounded {
                self.grace = 0.09;
            } else {
                self.grace -= DT;
            }
            if self.grace > 0. && self.jump_buffer > 0. {
                self.vel.y = 5.5;
                self.grace = 0.;
                self.jump_buffer = 0.;
                self.grounded = false;
            }
            let mut horizontal = self.vel.with_y(0.);
            if self.grounded {
                let speed = horizontal.length();
                let drop = speed.max(2.) * 8. * DT;
                horizontal *= ((speed - drop) / speed.max(0.001)).max(0.);
            }
            let gain = if self.grounded { 12. } else { air_control };
            let cap = if self.grounded {
                max_speed
            } else {
                max_speed * 0.58
            };
            let extra = (cap - horizontal.dot(wish)).clamp(0., gain * max_speed * DT);
            horizontal = (horizontal + wish * extra).clamp_length_max(12.);
            self.vel = horizontal.with_y((self.vel.y - gravity * DT).clamp(-38., 38.));
        } else {
            let speed = if input.sprint { 23. } else { 7. };
            self.vel = self.vel.lerp(wish * speed, DT * 15.);
        }
        if !self.mode.collides() {
            self.feet += self.vel * DT;
            self.feet = self.feet.clamp(Vec3::splat(-450.), Vec3::splat(450.));
            return;
        }
        let h = self.height();
        let shape = Capsule::new_y(h * 0.5 - RADIUS, RADIUS);
        let pos = iso(Pose::at(self.feet + Vec3::Y * (h * 0.5)));
        let sliding = KinematicCharacterController {
            offset: Absolute(0.012),
            autostep: (walking && self.grounded).then_some(CharacterAutostep {
                max_height: Absolute(0.36),
                min_width: Absolute(0.17),
                include_dynamic_bodies: false,
            }),
            snap_to_ground: (walking && self.grounded && self.vel.y <= 0.)
                .then_some(Absolute(0.32)),
            ..Default::default()
        };
        let mut hits = Vec::new();
        let movement = sliding.move_shape(
            DT,
            &physics.bodies,
            &physics.colliders,
            &physics.query,
            &shape,
            &pos,
            v(self.vel * DT),
            QueryFilter::default(),
            |hit| hits.push(hit),
        );
        let delta = g(movement.translation);
        if self.grounded && movement.grounded && delta.y.abs() > 0.035 {
            self.step_offset = (self.step_offset - delta.y).clamp(-0.35, 0.35);
        }
        self.feet += delta;
        self.grounded = walking && movement.grounded && self.vel.y <= 0.;
        if self.grounded || (self.vel.y > 0. && delta.y < self.vel.y * DT * 0.25) {
            self.vel.y = 0.;
        }
        for hit in &hits {
            let normal = g(*hit.hit.normal1);
            // El controlador ya superó el escalón. Proyectar otra vez sobre
            // la arista frenaría al jugador y convertiría el avance en salto.
            if normal.y.abs() < 0.08 && delta.y < 0.0005 {
                let wall = normal.with_y(0.).normalize_or_zero();
                if delta.dot(wall) > self.vel.dot(wall) * DT * 0.5 {
                    self.vel -= wall * self.vel.dot(wall).min(0.);
                }
            }
        }
        if !hits.is_empty() {
            sliding.solve_character_collision_impulses(
                DT,
                &mut physics.bodies,
                &physics.colliders,
                &physics.query,
                &shape,
                68.,
                &hits,
                QueryFilter::default(),
            );
        }
    }
}
