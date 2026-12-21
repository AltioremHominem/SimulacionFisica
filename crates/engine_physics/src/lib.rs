//! Newton. Dinámica tridimensional sin reloj de pared ni dependencias gráficas.
//! Unidades SI. Cada llamada a [World::step] avanza un intervalo fijo.
mod world;
pub use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;
pub use world::{Hit, Impact, World};

/// El identificador cero representa la geometría estática.
pub type Id = u64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimulationConfig {
    /// Aceleración uniforme en m/s².
    pub gravity: Vec3,
    /// Duración de un paso en segundos.
    pub dt: f32,
    /// Iteraciones del solver por paso. Debe haber al menos una.
    pub solver_iterations: NonZeroUsize,
    /// Máximo de subpasos para la detección continua de colisiones.
    pub max_ccd_substeps: usize,
}

impl SimulationConfig {
    pub const DEFAULT_HZ: f32 = 120.;
    pub const DEFAULT: Self = Self {
        gravity: Vec3::new(0., -9.81, 0.),
        dt: 1. / Self::DEFAULT_HZ,
        solver_iterations: NonZeroUsize::new(6).unwrap(),
        max_ccd_substeps: 4,
    };
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub pos: Vec3,
    pub rot: Quat,
}

impl Default for Pose {
    fn default() -> Self {
        Self::at(Vec3::ZERO)
    }
}

impl Pose {
    pub fn at(pos: Vec3) -> Self {
        Self {
            pos,
            rot: Quat::IDENTITY,
        }
    }

    pub fn transform(self, point: Vec3) -> Vec3 {
        self.pos + self.rot * point
    }

    pub fn compose(self, child: Self) -> Self {
        Self {
            pos: self.transform(child.pos),
            rot: (self.rot * child.rot).normalize(),
        }
    }

    pub fn inverse(self) -> Self {
        let rot = self.rot.inverse();
        Self {
            pos: rot * -self.pos,
            rot,
        }
    }

    pub fn lerp(self, next: Self, t: f32) -> Self {
        Self {
            pos: self.pos.lerp(next.pos, t),
            rot: self.rot.slerp(next.rot, t),
        }
    }

    pub fn valid(self) -> bool {
        self.pos.is_finite() && self.rot.is_finite() && self.rot.is_normalized()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Box,
    Ball,
    Cylinder,
    Capsule,
    Wedge,
}

#[derive(Clone, Copy)]
pub struct Solid {
    pub offset: Pose,
    /// Dimensiones completas en metros. X es el diámetro de las formas
    /// redondas, Y es la altura total de cilindros y cápsulas.
    pub size: Vec3,
    pub shape: Shape,
}

/// Geometría en coordenadas locales, masa en kg y velocidades en m/s y rad/s.
pub struct Body {
    pub solids: Vec<Solid>,
    pub pose: Pose,
    pub vel: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    pub friction: f32,
    pub bounce: f32,
    pub frozen: bool,
}

impl Body {
    /// Sólido centrado, inicialmente en reposo.
    pub fn new(shape: Shape, size: Vec3, mass: f32) -> Self {
        Self {
            solids: vec![Solid {
                shape,
                size,
                offset: Pose::default(),
            }],
            pose: Pose::default(),
            vel: Vec3::ZERO,
            spin: Vec3::ZERO,
            mass,
            friction: 0.5,
            bounce: 0.,
            frozen: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointKind {
    Weld,
    Hinge,
    Slider,
    Ball,
    Rope,
    Spring { stiffness: f32, damping: f32 },
    Distance,
}

pub struct Motor {
    pub speed: f32,
    pub damping: f32,
    pub max_force: f32,
}

pub struct Joint {
    pub a: Id,
    pub b: Id,
    pub kind: JointKind,
    pub local_a: Pose,
    pub local_b: Pose,
    pub length: f32,
    pub contacts: bool,
    pub limits: Option<[f32; 2]>,
    pub motor: Option<Motor>,
}

/// Cápsula vertical. La altura incluye los dos extremos redondeados.
#[derive(Clone, Copy)]
pub struct Capsule {
    pub center: Vec3,
    pub height: f32,
    pub radius: f32,
}

pub struct MotionOptions {
    pub offset: f32,
    /// Altura máxima y ancho mínimo de escalón, en metros.
    pub autostep: Option<(f32, f32)>,
    pub snap_to_ground: Option<f32>,
    pub mass: f32,
}

pub struct Motion {
    pub delta: Vec3,
    pub grounded: bool,
    pub normals: Vec<Vec3>,
}
