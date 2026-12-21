use crate::{
    AMBER, BLUE, INK, Id, LIME, PALE, RED, TEAL,
    construction::{Assembly, LinkKind, Tuning},
    model::{Body, Kind, Pose, wheel_rotation},
};
use bevy::math::{Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kit {
    Rotor,
    Buggy,
    Chain,
    Pendulum,
    Spring,
    Elevator,
    Gate,
    Mannequin,
    Seesaw,
    Crane,
    Glider,
}

impl Kit {
    pub const ALL: [Self; 11] = [
        Self::Rotor,
        Self::Buggy,
        Self::Chain,
        Self::Pendulum,
        Self::Spring,
        Self::Elevator,
        Self::Gate,
        Self::Mannequin,
        Self::Seesaw,
        Self::Crane,
        Self::Glider,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rotor => "Carrusel",
            Self::Buggy => "Carro",
            Self::Chain => "Cadena",
            Self::Pendulum => "Péndulo",
            Self::Spring => "Suspensión",
            Self::Elevator => "Elevador",
            Self::Gate => "Portón",
            Self::Mannequin => "Maniquí",
            Self::Seesaw => "Balancín",
            Self::Crane => "Grúa",
            Self::Glider => "Planeador",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Rotor => "Pulsa E en el mando para hacer girar la viga.",
            Self::Buggy => "Pulsa E en el carro para ponerlo en marcha.",
            Self::Chain => "El primer eslabón queda fijo. Tira del extremo.",
            Self::Pendulum => "Levanta la esfera y suéltala para iniciar la oscilación.",
            Self::Spring => "Estira el resorte y compara masas desde el inspector.",
            Self::Elevator => "Pulsa E para subir o bajar la plataforma.",
            Self::Gate => "Acerca una pieza al sensor y observa la compuerta.",
            Self::Mannequin => "Diez cuerpos articulados. Agárralo por una extremidad.",
            Self::Seesaw => "Pon pesos a ambos lados para buscar el equilibrio.",
            Self::Crane => "Activa el carro con E y mueve la carga suspendida.",
            Self::Glider => "Pulsa E en el impulsor y suelta el planeador desde altura.",
        }
    }

    pub fn assemble(self) -> Assembly {
        use Kind::*;
        use LinkKind::{Axle as Drive, Ball as Joint, Hinge, Rope, Signal, Slider, Spring, Weld};
        let mut a = Assembly::default();
        let tune = Tuning::default();
        let add = |k, x, y, z| Body::new(k, vec3(x, y, z));
        match self {
            Self::Rotor => {
                let base = a.add(
                    add(Motor, 0., 0.45, 0.)
                        .sized(vec3(0.72, 0.9, 0.72))
                        .fixed(),
                );
                let beam = a.add(add(Beam, 0., 1.08, 0.));
                a.link(
                    base,
                    beam,
                    Drive,
                    Vec3::Y,
                    Vec3::Y,
                    Tuning {
                        torque: 360.,
                        speed: 2.6,
                        ..tune
                    },
                );
                let sw = a.add(add(Switch, 0., 0.36, 0.53).fixed());
                a.link(sw, base, Signal, Vec3::ZERO, Vec3::Y, Tuning::default());
            }
            Self::Buggy => {
                let chassis = a.add(
                    add(Plate, 0., 0.6, 0.)
                        .sized(vec3(1.58, 0.32, 2.92))
                        .painted(AMBER),
                );
                let cab = a.add(
                    add(Block, 0., 1., 0.18)
                        .sized(vec3(1.34, 0.49, 1.35))
                        .painted(TEAL),
                );
                a.link(chassis, cab, Weld, Vec3::Y, Vec3::Y, Tuning::default());
                for x in [-0.98, 0.98] {
                    for z in [-0.94, 0.94] {
                        let p = vec3(x, 0.51, z);
                        let wheel = a.add(Body::new(Wheel, p).rotated(wheel_rotation()));
                        a.bodies.get_mut(&wheel).unwrap().bounce = 0.08;
                        a.link(
                            chassis,
                            wheel,
                            Drive,
                            p,
                            Vec3::X,
                            Tuning {
                                speed: -10.,
                                torque: 90.,
                                ..Tuning::default()
                            },
                        );
                    }
                }
            }
            Self::Spring | Self::Pendulum => {
                let top = a.add(
                    add(Plate, 0., 3.9, 0.)
                        .sized(vec3(0.85, 0.18, 0.85))
                        .fixed(),
                );
                let bob = a.add(add(Ball, 0., 1.1, 0.).painted(RED));
                let link = a.link(
                    top,
                    bob,
                    if self == Self::Spring { Spring } else { Rope },
                    Vec3::ZERO,
                    Vec3::Y,
                    tune,
                );
                if self == Self::Spring {
                    a.links.get_mut(&link).unwrap().length = 2.15;
                }
            }
            Self::Chain => {
                let mut prev = 0;
                for n in 0..9 {
                    let p = Vec3::Y * (3.65 - 0.4 * n as f32);
                    let mut link = Body::new(Capsule, p)
                        .sized(vec3(0.15, 0.36, 0.15))
                        .painted(if n % 2 == 0 { AMBER } else { INK });
                    link.frozen = n == 0;
                    link.mass = 1.8;
                    let id = a.add(link);
                    if prev != 0 {
                        a.link(
                            prev,
                            id,
                            Joint,
                            p + Vec3::Y * 0.2,
                            Vec3::Y,
                            Tuning::default(),
                        );
                    }
                    prev = id;
                }
            }
            Self::Elevator | Self::Gate => {
                let gate = self == Self::Gate;
                let x = if gate { -1.3 } else { -1.2 };
                let base = a.add(add(Beam, x, 2.55, 0.).sized(vec3(0.32, 5.1, 0.32)).fixed());
                let moving = if gate {
                    add(Door, 0., 1.23, 0.)
                } else {
                    add(Plate, 0., 0.19, 0.)
                        .sized(vec3(2., 0.22, 2.))
                        .painted(TEAL)
                };
                let pivot = moving.pose.pos;
                let id = a.add(moving);
                a.link(
                    base,
                    id,
                    Slider,
                    pivot,
                    Vec3::Y,
                    Tuning {
                        speed: 2.,
                        torque: 4500.,
                        motor: true,
                        limit: 2.65,
                        damping: 60.,
                        ..tune
                    },
                );
                let switch = if gate {
                    add(Sensor, x, 0.32, 1.65)
                } else {
                    add(Button, x, 0.75, 0.32).rotated(Quat::from_rotation_x(FRAC_PI_2))
                };
                let sw = a.add(switch.fixed());
                a.link(sw, id, Signal, Vec3::ZERO, Vec3::Y, Tuning::default());
            }
            Self::Mannequin => {
                let torso = a.add(
                    add(Block, 0., 1.33, 0.)
                        .sized(vec3(0.49, 0.63, 0.3))
                        .painted(TEAL),
                );
                let head = a.add(
                    add(Ball, 0., 1.88, 0.)
                        .sized(Vec3::splat(0.41))
                        .painted(AMBER),
                );
                a.link(
                    torso,
                    head,
                    Joint,
                    Vec3::Y * 1.655,
                    Vec3::X,
                    Tuning::default(),
                );
                for side in [-1., 1.] {
                    for (x, y, len) in [(0.36, 1.6, 0.38), (0.14, 1., 0.48)] {
                        let mut last = torso;
                        for n in 0..2 {
                            let pivot = vec3(x * side, y - len * n as f32, 0.);
                            let limb = a.add(
                                Body::new(Capsule, pivot - Vec3::Y * len * 0.5)
                                    .sized(vec3(0.195, len - 0.018, 0.195))
                                    .painted(if n == 0 { PALE } else { INK }),
                            );
                            a.link(
                                last,
                                limb,
                                if n == 0 { Joint } else { Hinge },
                                pivot,
                                Vec3::X,
                                Tuning {
                                    limit: 1.45,
                                    ..Tuning::default()
                                },
                            );
                            last = limb;
                        }
                    }
                }
            }
            Self::Seesaw => {
                let base = a.add(
                    add(Block, 0., 0.49, 0.)
                        .sized(vec3(0.5, 0.98, 1.1))
                        .fixed()
                        .painted(BLUE),
                );
                let board = a.add(
                    add(Plate, 0., 1.1, 0.)
                        .sized(vec3(5.8, 0.19, 1.1))
                        .painted(AMBER),
                );
                a.link(
                    base,
                    board,
                    Hinge,
                    Vec3::Y * 1.1,
                    Vec3::Z,
                    Tuning {
                        limit: 0.36,
                        ..tune
                    },
                );
            }
            Self::Crane => {
                let rail = a.add(add(Beam, 0., 4.9, 0.).sized(vec3(6., 0.29, 0.38)).fixed());
                let trolley =
                    a.add(add(Pulley, 0., 4.3, 0.).rotated(Quat::from_rotation_x(FRAC_PI_2)));
                a.link(
                    rail,
                    trolley,
                    Slider,
                    Vec3::Y * 4.3,
                    Vec3::X,
                    Tuning {
                        limit: 2.5,
                        motor: true,
                        speed: 1.6,
                        ..tune
                    },
                );
                let load = a.add(add(Crate, 0., 1., 0.));
                a.link(trolley, load, Rope, Vec3::ZERO, Vec3::Y, Tuning::default());
            }
            Self::Glider => {
                let main = a.add(
                    add(Beam, 0., 0.42, 0.)
                        .sized(vec3(0.22, 0.25, 2.7))
                        .painted(PALE),
                );
                a.bodies.get_mut(&main).unwrap().mass = 7.;
                for (size, z) in [(3.9, -0.43), (1.45, 1.11)] {
                    let wing = a.add(
                        add(Wing, 0., 0.6, z)
                            .sized(vec3(size, 0.09, size * 0.21))
                            .rotated(Quat::from_rotation_x(0.1))
                            .painted(LIME),
                    );
                    a.link(
                        main,
                        wing,
                        Weld,
                        vec3(0., 0.55, z),
                        Vec3::Y,
                        Tuning::default(),
                    );
                }
                let thrust =
                    a.add(add(Thruster, 0., 0.43, 1.75).rotated(Quat::from_rotation_x(-PI / 2.)));
                a.link(
                    main,
                    thrust,
                    Weld,
                    vec3(0., 0.43, 1.39),
                    Vec3::Z,
                    Tuning::default(),
                );
            }
        }
        a
    }
}

pub fn place_kit(a: &mut Assembly, kit: Kit, pos: Vec3) -> Vec<Id> {
    let mut other = kit.assemble();
    other.transform(Pose::at(pos));
    a.merge(&other)
}
