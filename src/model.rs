use crate::materials::Material;
use crate::{AMBER, BLUE, INK, LIME, PALE, RED, Rgb, STEEL, TEAL};
use bevy::math::{Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Kind {
    Block,
    Ball,
    Cylinder,
    Capsule,
    Plane,
    Ramp,
    Crate,
    Drum,
    ExplosiveDrum,
    Beam,
    Plate,
    Rail,
    Table,
    Chair,
    Window,
    Barrier,
    Wheel,
    Gear,
    Axle,
    Pulley,
    Motor,
    Piston,
    Thruster,
    Wing,
    Button,
    Switch,
    Timer,
    Sensor,
    Magnet,
    Door,
    Shard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Box,
    Ball,
    Cylinder,
    Capsule,
    Wedge,
}

pub struct Spec {
    pub name: &'static str,
    pub shape: Shape,
    pub size: Vec3,
    pub material: Material,
    pub color: Rgb,
    pub mass: f32,
    pub category: usize,
}

impl Kind {
    pub const ALL: [Kind; 30] = {
        use Kind::*;
        [
            Block,
            Ball,
            Cylinder,
            Capsule,
            Plane,
            Ramp,
            Crate,
            Drum,
            ExplosiveDrum,
            Beam,
            Plate,
            Rail,
            Table,
            Chair,
            Window,
            Barrier,
            Wheel,
            Gear,
            Axle,
            Pulley,
            Motor,
            Piston,
            Thruster,
            Wing,
            Button,
            Switch,
            Timer,
            Sensor,
            Magnet,
            Door,
        ]
    };

    pub fn spec(self) -> Spec {
        use Kind::*;
        use Material::*;
        use Shape::Box;
        let (name, shape, size, material, color, mass, category) = match self {
            Block => ("Cubo", Box, [0.8; 3], Polymer, PALE, 12., 0),
            Ball => ("Esfera", Shape::Ball, [0.78; 3], Rubber, AMBER, 4., 0),
            Cylinder => (
                "Cilindro",
                Shape::Cylinder,
                [0.75, 1., 0.75],
                Metal,
                BLUE,
                22.,
                0,
            ),
            Capsule => (
                "Cápsula",
                Shape::Capsule,
                [0.56, 1.25, 0.56],
                Polymer,
                TEAL,
                8.,
                0,
            ),
            Plane => (
                "Plano",
                Box,
                [3., 0.12, 3.],
                Concrete,
                [165, 177, 174],
                85.,
                0,
            ),
            Ramp => ("Rampa", Shape::Wedge, [2.5, 1.1, 3.5], Metal, AMBER, 62., 0),
            Crate => ("Caja", Box, [1.05; 3], Wood, [202, 146, 79], 21., 1),
            Drum => (
                "Barril",
                Shape::Cylinder,
                [0.76, 1.18, 0.76],
                Metal,
                RED,
                26.,
                1,
            ),
            ExplosiveDrum => (
                "Barril explosivo",
                Shape::Cylinder,
                [0.8, 1.18, 0.8],
                Metal,
                [225, 54, 31],
                24.,
                1,
            ),
            Beam => ("Viga", Box, [3.8, 0.24, 0.32], Metal, AMBER, 43., 1),
            Plate => ("Placa", Box, [2., 0.16, 1.1], Metal, STEEL, 34., 1),
            Rail => ("Raíl", Box, [0.21, 0.22, 4.], Metal, INK, 49., 1),
            Table => ("Mesa", Box, [1.8, 0.88, 1.], Wood, [165, 105, 56], 28., 1),
            Chair => ("Silla", Box, [0.58, 1.05, 0.58], Polymer, TEAL, 7., 1),
            Window => (
                "Cristal",
                Box,
                [1.6, 1.8, 0.12],
                Glass,
                [102, 210, 228],
                11.,
                1,
            ),
            Barrier => (
                "Barrera",
                Box,
                [2.4, 0.85, 0.48],
                Concrete,
                [191, 184, 163],
                155.,
                1,
            ),
            Wheel => (
                "Rueda",
                Shape::Cylinder,
                [1., 0.32, 1.],
                Rubber,
                INK,
                11.,
                2,
            ),
            Gear => (
                "Engranaje",
                Shape::Cylinder,
                [1.1, 0.21, 1.1],
                Metal,
                AMBER,
                16.,
                2,
            ),
            Axle => (
                "Eje",
                Shape::Cylinder,
                [0.16, 1.5, 0.16],
                Metal,
                STEEL,
                8.,
                2,
            ),
            Pulley => (
                "Polea",
                Shape::Cylinder,
                [0.73, 0.31, 0.73],
                Metal,
                BLUE,
                8.,
                2,
            ),
            Motor => (
                "Motor",
                Shape::Cylinder,
                [0.66, 0.59, 0.66],
                Metal,
                TEAL,
                23.,
                2,
            ),
            Piston => (
                "Pistón",
                Shape::Cylinder,
                [0.31, 1.1, 0.31],
                Metal,
                PALE,
                14.,
                2,
            ),
            Thruster => (
                "Impulsor",
                Shape::Cylinder,
                [0.53, 0.72, 0.53],
                Metal,
                AMBER,
                12.,
                2,
            ),
            Wing => ("Ala", Box, [3.5, 0.09, 0.9], Polymer, PALE, 8., 2),
            Button => (
                "Pulsador",
                Shape::Cylinder,
                [0.58, 0.16, 0.58],
                Polymer,
                LIME,
                3.,
                3,
            ),
            Switch => ("Interruptor", Box, [0.48, 0.44, 0.26], Polymer, RED, 3., 3),
            Timer => ("Temporizador", Box, [0.5; 3], Polymer, BLUE, 4., 3),
            Sensor => ("Sensor", Box, [0.46, 0.45, 0.46], Polymer, TEAL, 3., 3),
            Magnet => (
                "Campo local",
                Shape::Ball,
                [0.58; 3],
                Metal,
                [146, 99, 229],
                14.,
                3,
            ),
            Door => ("Compuerta", Box, [2.2, 2.4, 0.23], Metal, BLUE, 75., 3),
            Shard => ("Fragmento", Box, [0.2; 3], Glass, PALE, 1., 1),
        };
        Spec {
            name,
            shape,
            size: Vec3::from_array(size),
            material,
            color,
            mass,
            category,
        }
    }

    pub fn is_input(self) -> bool {
        matches!(
            self,
            Self::Button | Self::Switch | Self::Timer | Self::Sensor
        )
    }

    pub fn is_device(self) -> bool {
        self.is_input()
            || matches!(
                self,
                Self::Motor
                    | Self::Thruster
                    | Self::Magnet
                    | Self::Door
                    | Self::Piston
                    | Self::ExplosiveDrum
            )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Body {
    pub kind: Kind,
    pub pose: Pose,
    pub vel: Vec3,
    pub spin: Vec3,
    pub size: Vec3,
    pub material: Material,
    pub color: Rgb,
    pub mass: f32,
    pub friction: f32,
    pub bounce: f32,
    pub strength: f32,
    pub frozen: bool,
    pub enabled: bool,
    /// Intensidad, radio, periodo o duración de la mecha, según el dispositivo.
    pub power: f32,
    pub timer: f32,
}

#[derive(Clone, Copy)]
pub struct Solid {
    pub offset: Pose,
    pub size: Vec3,
    pub shape: Shape,
}

impl Body {
    pub fn new(kind: Kind, pos: Vec3) -> Self {
        let spec = kind.spec();
        let props = spec.material.properties();
        Self {
            kind,
            pose: Pose::at(pos),
            vel: Vec3::ZERO,
            spin: Vec3::ZERO,
            size: spec.size,
            material: spec.material,
            color: spec.color,
            mass: spec.mass,
            friction: props.friction,
            bounce: props.bounce,
            strength: if kind == Kind::ExplosiveDrum {
                8.
            } else {
                props.strength
            },
            frozen: kind.is_input(),
            enabled: false,
            timer: 0.,
            power: match kind {
                Kind::Timer => 2.,
                Kind::Sensor => 2.5,
                Kind::Button => 0.75,
                Kind::Magnet => 12.,
                Kind::Thruster => 400.,
                Kind::ExplosiveDrum => 2.5,
                _ => 5.,
            },
        }
    }

    pub fn burning(&self) -> bool {
        self.kind == Kind::ExplosiveDrum && self.timer > 0.
    }

    /// Una segunda ignición puede acortar la mecha, nunca reiniciarla.
    pub fn ignite(&mut self, delay: f32) {
        if self.kind == Kind::ExplosiveDrum
            && delay > 0.
            && (self.timer == 0. || delay < self.timer)
        {
            self.timer = delay;
        }
    }

    pub fn fixed(mut self) -> Self {
        self.frozen = true;
        self
    }

    pub fn painted(mut self, color: Rgb) -> Self {
        self.color = color;
        self
    }

    pub fn rotated(mut self, rot: Quat) -> Self {
        self.pose.rot = rot;
        self
    }

    pub fn sized(mut self, size: Vec3) -> Self {
        self.size = size;
        self.normalize_size();
        self
    }

    pub fn normalize_size(&mut self) {
        self.size = self.size.clamp(Vec3::splat(0.06), Vec3::splat(16.));
        match self.kind.spec().shape {
            Shape::Ball => self.size = Vec3::splat(self.size.x),
            Shape::Cylinder => self.size.z = self.size.x,
            Shape::Capsule => {
                self.size.z = self.size.x;
                self.size.y = self.size.y.max(self.size.x + 0.01).min(16.);
            }
            _ => {}
        }
    }

    pub fn volume(&self) -> f32 {
        let s = self.size;
        s.x * s.y
            * s.z
            * match self.kind.spec().shape {
                Shape::Ball => PI / 6.,
                Shape::Cylinder => PI / 4.,
                Shape::Capsule => PI / 4. * (1. - s.x / (3. * s.y)),
                Shape::Wedge => 0.5,
                Shape::Box => match self.kind {
                    Kind::Table => 0.18,
                    Kind::Chair => 0.21,
                    _ => 1.,
                },
            }
    }

    pub fn apply_material(&mut self, mat: Material) {
        let props = mat.properties();
        self.material = mat;
        self.friction = props.friction;
        self.bounce = props.bounce;
        if self.kind != Kind::ExplosiveDrum {
            self.strength = props.strength;
        }
    }

    /// Volúmenes físicos compartidos por el render y los colliders.
    pub fn solids(&self) -> Vec<Solid> {
        let s = self.size;
        let mut parts = Vec::with_capacity(1);
        let mut add = |shape, size: Vec3, p: Vec3, rot| {
            parts.push(Solid {
                shape,
                size: size * s,
                offset: Pose { pos: p * s, rot },
            })
        };
        let id = Quat::IDENTITY;
        match self.kind {
            Kind::Table | Kind::Chair => {
                let chair = self.kind == Kind::Chair;
                let h = if chair { 0.45 } else { 1. };
                add(Shape::Box, vec3(1., 0.1, 1.), vec3(0., h - 0.55, 0.), id);
                for x in [-0.42, 0.42] {
                    for z in [-0.4, 0.4] {
                        add(
                            Shape::Box,
                            vec3(0.095, h - 0.1, 0.14),
                            vec3(x, (h - 1.1) * 0.5, z),
                            id,
                        );
                    }
                }
                if chair {
                    add(Shape::Box, vec3(1., 0.55, 0.12), vec3(0., 0.225, -0.44), id);
                }
            }
            Kind::Gear => {
                add(Shape::Cylinder, vec3(0.83, 1., 0.83), Vec3::ZERO, id);
                for i in 0..12 {
                    let rot = Quat::from_rotation_y(TAU * i as f32 / 12.);
                    add(
                        Shape::Box,
                        vec3(0.117, 0.92, 0.11),
                        rot * Vec3::Z * 0.44,
                        rot,
                    );
                }
            }
            Kind::Pulley => {
                add(Shape::Cylinder, vec3(0.66, 0.7, 0.66), Vec3::ZERO, id);
                for y in [-0.415, 0.415] {
                    add(Shape::Cylinder, vec3(1., 0.17, 1.), Vec3::Y * y, id);
                }
            }
            _ => add(self.kind.spec().shape, Vec3::ONE, Vec3::ZERO, id),
        }
        parts
    }

    pub fn support(&self, normal: Vec3) -> f32 {
        let local = (self.pose.rot.inverse() * normal).abs();
        let r = self.size.x * 0.5;
        match self.kind.spec().shape {
            Shape::Ball => r,
            Shape::Cylinder => r * local.x.hypot(local.z) + self.size.y * 0.5 * local.y,
            Shape::Capsule => r + (self.size.y * 0.5 - r) * local.y,
            _ => self.size.dot(local) * 0.5,
        }
    }
}

pub fn wheel_rotation() -> Quat {
    Quat::from_rotation_z(-FRAC_PI_2)
}
