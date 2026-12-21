mod space;

use crate::{
    AMBER, BLUE, INK, Id, LIME, PALE, RED, Rgb, STEEL, TEAL,
    construction::{Assembly, LinkKind, Tuning},
    kits::{Kit, place_kit},
    materials::Material,
    model::{Body, Kind, Pose, Shape},
    player::{Mode, Player},
};
use bevy::input::keyboard::KeyCode;
use bevy::math::{Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Map {
    #[default]
    Pier,
    Works,
    Trials,
    Station,
    Moon,
}

impl Map {
    pub const ALL: [Map; 5] = [
        Self::Pier,
        Self::Works,
        Self::Trials,
        Self::Station,
        Self::Moon,
    ];

    pub fn shortcut(self) -> KeyCode {
        match self {
            Self::Pier => KeyCode::F1,
            Self::Works => KeyCode::F2,
            Self::Trials => KeyCode::F3,
            Self::Station => KeyCode::F10,
            Self::Moon => KeyCode::F12,
        }
    }

    pub fn gravity(self) -> f32 {
        match self {
            Self::Station => 0.,
            Self::Moon => 1.62,
            _ => -crate::SimulationConfig::DEFAULT.gravity.y,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pier => "Muelle libre",
            Self::Works => "Nave de montaje",
            Self::Trials => "Patio de pruebas",
            Self::Station => "Estación espacial",
            Self::Moon => "Colonia lunar",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Pier => "Puerto abierto, rampas y piezas sueltas",
            Self::Works => "Estructura desmontable, grúa y carro",
            Self::Trials => "Tres encargos de física opcionales",
            Self::Station => "Vuelo y carga flotante · 0 m/s²",
            Self::Moon => "Rover y saltos largos · 1,62 m/s²",
        }
    }

    pub fn spawn(self) -> Player {
        let mut p = Player::new(vec3(0., 0.04, if self == Self::Trials { 12. } else { 10. }));
        p.pitch = if self == Self::Pier { -0.155 } else { -0.1 };
        if self == Self::Station {
            p.mode = Mode::Fly;
            p.feet.y = 3.;
            p.pitch = 0.;
        }
        p
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Detail {
    pub shape: Shape,
    pub pose: Pose,
    pub size: Vec3,
    pub color: Rgb,
    pub lit: bool,
}

#[derive(Default)]
pub struct Site {
    pub fixtures: Vec<Body>,
    pub decor: Vec<Detail>,
}

const DECK: Rgb = [145, 157, 157];
const PAINT: Rgb = [234, 223, 186];
const DARK: Rgb = [53, 73, 83];
const ORANGE: Rgb = [221, 95, 36];

impl Site {
    fn solid(&mut self, p: Vec3, s: Vec3, color: Rgb) {
        let mut b = Body::new(Kind::Block, p).painted(color).fixed();
        b.size = s;
        b.apply_material(Material::Concrete);
        self.fixtures.push(b);
    }

    fn trim(&mut self, p: Vec3, s: Vec3, color: Rgb) {
        self.decor.push(Detail {
            shape: Shape::Box,
            pose: Pose::at(p),
            size: s,
            color,
            lit: false,
        });
    }

    fn rod(&mut self, p: Vec3, s: Vec3, color: Rgb) {
        self.decor.push(Detail {
            shape: Shape::Cylinder,
            pose: Pose::at(p),
            size: s,
            color,
            lit: false,
        });
    }

    fn lamp(&mut self, p: Vec3, s: Vec3, color: Rgb) {
        self.decor.push(Detail {
            shape: Shape::Box,
            pose: Pose::at(p),
            size: s,
            color,
            lit: true,
        });
    }

    fn girder(&mut self, from: Vec3, to: Vec3, r: f32, color: Rgb) {
        let dir = to - from;
        let rot = Quat::from_rotation_arc(Vec3::Y, dir.normalize());
        self.decor.push(Detail {
            shape: Shape::Box,
            pose: Pose {
                pos: (from + to) * 0.5,
                rot,
            },
            size: vec3(r, dir.length(), r),
            color,
            lit: false,
        });
    }
    // Tipografía industrial de siete segmentos pintada en los travesaños.
    fn digit(&mut self, pos: Vec3, scale: f32, digit: u8, color: Rgb) {
        let mask = [0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f][digit as usize];
        for (i, (x, y)) in [
            (0., 1.),
            (0.5, 0.5),
            (0.5, -0.5),
            (0., -1.),
            (-0.5, -0.5),
            (-0.5, 0.5),
            (0., 0.),
        ]
        .into_iter()
        .enumerate()
        {
            if mask & (1 << i) != 0 {
                let size = if x == 0. {
                    vec3(0.93, 0.19, 0.04)
                } else {
                    vec3(0.19, 0.91, 0.04)
                };
                self.trim(pos + vec3(x, y, 0.) * scale, size * scale, color);
            }
        }
    }

    fn container(&mut self, p: Vec3, color: Rgb) {
        self.solid(p, vec3(5.9, 2.55, 2.47), color);
        let edge = color.map(|v| (v as f32 * 0.77) as u8);
        for side in [-1., 1.] {
            let z = p.z + 1.24 * side;
            for n in -11..=11 {
                self.trim(
                    vec3(p.x + n as f32 * 0.245, p.y, z),
                    vec3(0.095, 2.35, 0.052),
                    edge,
                );
            }
            for dy in [-1.19, 1.19] {
                self.trim(vec3(p.x, p.y + dy, z), vec3(6., 0.18, 0.11), edge);
            }
            for x in [-2.84, 2.84] {
                self.trim(p + vec3(x, 0., side * 1.23), vec3(0.18, 2.62, 0.15), DARK);
            }
            for z in [-0.95, -0.28, 0.28, 0.95] {
                self.trim(p + vec3(2.97 * side, 0., z), vec3(0.09, 2.35, 0.055), STEEL);
            }
        }
        self.trim(p + vec3(-1.9, 0.7, 1.29), vec3(1.12, 0.47, 0.055), PALE);
        for i in 0..3 {
            self.trim(
                p + vec3(-2.1, 0.82 - i as f32 * 0.11, 1.33),
                vec3(0.52, 0.042, 0.025),
                DARK,
            );
        }
    }

    fn gantry(&mut self, p: Vec3, w: f32, h: f32) {
        for side in [-1., 1.] {
            let x = side * w * 0.5;
            self.solid(p + vec3(x, 0.37, 0.), vec3(1.5, 0.74, 4.2), INK);
            self.solid(p + vec3(x, h * 0.5, 0.), vec3(0.81, h, 0.91), ORANGE);
            for z in [-1.55, 1.55] {
                self.girder(p + vec3(x, 0.75, z), p + vec3(x, h * 0.73, 0.), 0.34, AMBER);
                self.trim(p + vec3(x, 0.88, z), vec3(1., 0.26, 0.64), ORANGE);
            }
            for y in [1., 1.5, 2.] {
                self.trim(p + vec3(x, y, 0.), vec3(0.84, 0.23, 0.96), INK);
            }
            self.girder(
                p + vec3(x, h - 2.55, 0.),
                p + vec3(x - side * 2.5, h, 0.),
                0.42,
                ORANGE,
            );
            self.lamp(p + vec3(x, h - 2.9, 0.49), vec3(0.46, 0.18, 0.12), PALE);
            self.rod(p + vec3(x, h + 1.15, 0.), vec3(0.13, 1.7, 0.13), INK);
            self.lamp(p + vec3(x, h + 2.1, 0.), vec3(0.23, 0.25, 0.23), RED);
        }
        self.solid(p + Vec3::Y * h, vec3(w + 2.7, 1.04, 1.48), ORANGE);
        for y in [h - 0.51, h + 0.53] {
            self.trim(p + Vec3::Y * y, vec3(w + 2.85, 0.13, 1.57), AMBER);
        }
        for i in 0..=12 {
            self.trim(
                p + vec3(w * (i as f32 / 12. - 0.5), h + 1., 0.59),
                vec3(0.055, 0.95, 0.055),
                AMBER,
            );
        }
        self.trim(
            p + vec3(0., h + 1.48, 0.59),
            vec3(w + 0.2, 0.065, 0.065),
            AMBER,
        );
        let x = w * 0.27;
        self.solid(p + vec3(x, h - 1.24, 0.), vec3(2.5, 1.55, 1.87), DARK);
        self.trim(
            p + vec3(x, h - 1.17, 0.955),
            vec3(2.12, 0.86, 0.1),
            [56, 142, 159],
        );
        for offset in [-0.7, 0., 0.7] {
            self.trim(
                p + vec3(x + offset, h - 1.17, 1.03),
                vec3(0.075, 0.99, 0.075),
                INK,
            );
        }
        self.trim(p + vec3(-w * 0.24, h, 0.82), vec3(3., 1.64, 0.18), INK);
        self.digit(p + vec3(-w * 0.24 - 0.5, h, 0.94), 0.61, 0, PALE);
        self.digit(p + vec3(-w * 0.24 + 0.5, h, 0.94), 0.61, 9, PALE);
        for dx in [-0.29, 0.29] {
            self.rod(p + vec3(1.8 + dx, h - 2.2, 0.), vec3(0.04, 3.5, 0.04), INK);
        }
        self.solid(p + vec3(1.8, h - 4., 0.), vec3(1., 0.59, 0.63), AMBER);
        self.rod(p + vec3(1.8, h - 4.55, 0.), vec3(0.2, 0.6, 0.2), INK);
    }

    fn deck(&mut self) {
        self.solid(vec3(0., -1.3, 0.), vec3(64., 2.6, 64.), DECK);
        for i in -8..=8 {
            let n = i as f32 * 4.;
            self.trim(vec3(n, 0.001, 0.), vec3(0.025, 0.003, 64.), [104, 121, 125]);
            self.trim(vec3(0., 0.001, n), vec3(64., 0.003, 0.025), [104, 121, 125]);
        }
        for x in [-4.5, 4.5] {
            self.trim(vec3(x, 0.003, 0.), vec3(0.12, 0.006, 62.), PAINT);
            self.trim(vec3(x * 1.05, 0.003, 0.), vec3(0.045, 0.006, 62.), PAINT);
            for i in -10..=10 {
                self.trim(
                    vec3(x * 0.91, 0.003, i as f32 * 3.),
                    vec3(0.37, 0.006, 0.065),
                    PAINT,
                );
            }
        }
        for side in [-1., 1.] {
            self.trim(vec3(31. * side, 0.004, 0.), vec3(0.31, 0.008, 63.), AMBER);
            self.trim(vec3(0., 0.004, 31. * side), vec3(63., 0.008, 0.31), AMBER);
            for i in -5..=5 {
                let z = i as f32 * 6.;
                for p in [vec3(31.48 * side, 0., z), vec3(z, 0., 31.48 * side)] {
                    self.solid(p + Vec3::Y * 0.3, vec3(0.54, 0.6, 0.54), DARK);
                    self.trim(p + Vec3::Y * 0.62, vec3(0.63, 0.12, 0.63), AMBER);
                }
            }
        }
    }

    fn stairs(&mut self, p: Vec3) {
        for i in 0..12 {
            let h = 0.22 * (i + 1) as f32;
            let c = p + vec3(0., h * 0.5, -0.47 * i as f32);
            self.solid(c, vec3(3., h, 0.47), DARK);
            self.trim(c + vec3(0., h * 0.5, 0.21), vec3(3., 0.008, 0.045), AMBER);
        }
        self.solid(
            p + vec3(0., 1.32, -8.405),
            vec3(6., 2.64, 6.),
            [120, 140, 146],
        );
        let b = Body::new(Kind::Ramp, p + vec3(0., 1.32, -15.405))
            .sized(vec3(4., 2.64, 8.))
            .rotated(Quat::from_rotation_y(PI))
            .painted(STEEL)
            .fixed();
        self.fixtures.push(b);
    }

    fn shed(&mut self) {
        for side in [-1., 1.] {
            self.solid(vec3(17. * side, 2.8, 0.), vec3(0.34, 5.6, 42.), DARK);
            self.solid(vec3(17. * side, 10., 0.), vec3(0.36, 1., 42.), BLUE);
            self.solid(vec3(11. * side, 5., -21.), vec3(12., 10., 0.39), STEEL);
            self.solid(vec3(11. * side, 5., 21.), vec3(12., 10., 0.39), STEEL);
            self.solid(
                vec3(12. * side, 10.6, 0.),
                vec3(10., 0.25, 42.),
                [108, 126, 132],
            );
            for i in -3..=3 {
                let z = i as f32 * 7.;
                self.solid(vec3(16.6 * side, 5.1, z), vec3(0.66, 10.2, 0.54), BLUE);
                self.girder(
                    vec3(16.6 * side, 8., z),
                    vec3(12. * side, 10., z),
                    0.23,
                    AMBER,
                );
                self.lamp(vec3(13. * side, 9.8, z), vec3(3., 0.12, 0.38), PALE);
            }
        }
        for i in -3..=3 {
            self.solid(vec3(0., 10.2, 7. * i as f32), vec3(34., 0.55, 0.38), INK);
        }
        self.gantry(vec3(0., 0., -11.), 19., 7.25);
    }

    fn targets(&mut self) {
        for (i, color) in [AMBER, TEAL, RED].into_iter().enumerate() {
            let x = (i as f32 - 1.) * 10.;
            let h = if i == 1 { 2. } else { 0.1 };
            self.solid(vec3(x, h * 0.5, -6.), vec3(4.8, h, 4.8), color);
            for sign in [-1., 1.] {
                self.trim(
                    vec3(x + 2.22 * sign, h + 0.007, -6.),
                    vec3(0.11, 0.014, 4.5),
                    PALE,
                );
                self.trim(
                    vec3(x, h + 0.007, -6. + 2.22 * sign),
                    vec3(4.5, 0.014, 0.11),
                    PALE,
                );
                self.solid(vec3(x + 2.58 * sign, 2., -8.4), vec3(0.35, 4., 0.35), INK);
                self.trim(
                    vec3(x + 2.58 * sign, 2., -8.2),
                    vec3(0.11, 3.5, 0.05),
                    color,
                );
            }
            self.solid(vec3(x, 4., -8.4), vec3(5.5, 1.18, 0.36), INK);
            self.digit(vec3(x, 4., -8.19), 0.43, i as u8 + 1, color);
            self.lamp(vec3(x, 3.36, -8.38), vec3(4.7, 0.16, 0.26), color);
            for j in -2..=3 {
                self.trim(
                    vec3(x, 0.009, j as f32 * 1.8 + 1.),
                    vec3(0.18, 0.01, 1.1),
                    color,
                );
            }
        }
        for z in [-8.3, -3.7] {
            self.solid(vec3(-10., 0.24, z), vec3(4.8, 0.29, 0.16), INK);
        }
        for x in [-12.32, -7.68] {
            self.solid(vec3(x, 0.24, -6.), vec3(0.16, 0.29, 4.8), INK);
        }
    }

    pub fn new(map: Map) -> Self {
        let mut s = Self::default();
        if matches!(map, Map::Pier | Map::Works | Map::Trials) {
            s.deck();
        }
        match map {
            Map::Station => s.station(),
            Map::Moon => s.moon(),
            Map::Pier => {
                s.gantry(vec3(0., 0., -9.), 17., 8.5);
                s.stairs(vec3(-13., 0., 9.));
                for (x, y, z, tint) in [
                    (-11., 1.28, -13., TEAL),
                    (-16.95, 1.28, -13., BLUE),
                    (-13., 3.87, -13., ORANGE),
                    (12.75, 1.28, -12., BLUE),
                    (18.76, 1.28, -12., TEAL),
                    (15., 3.87, -12., RED),
                    (14., 1.28, 4., TEAL),
                    (20., 1.28, 4., ORANGE),
                    (-16., 1.28, 17., RED),
                ] {
                    s.container(vec3(x, y, z), tint);
                }
            }
            Map::Works => {
                s.shed();
                s.stairs(vec3(-12., 0., 13.));
            }
            Map::Trials => {
                s.targets();
                s.gantry(vec3(0., 0., -18.), 23., 8.);
            }
        }
        s
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Trials {
    pub complete: [bool; 3],
    pub stable: [f32; 2],
    pub panes: Vec<Id>,
    pub broken: usize,
}

pub const STABLE_TIME: f32 = 0.8;
pub const TASKS: [&str; 3] = [
    "Deja una esfera en la diana ámbar",
    "Deja 55 kg sobre el pedestal turquesa",
    "Rompe los tres cristales rojos por impacto",
];

impl Trials {
    pub fn update(
        &mut self,
        a: &Assembly,
        held: &[Id],
        supports: impl Iterator<Item = (Id, Id, Vec3)>,
        dt: f32,
    ) -> f32 {
        let mut goal = false;
        let mut above = BTreeMap::<Id, Vec<Id>>::new();
        let mut stack = Vec::new();
        for (base, id, point) in supports {
            let Some(b) = a.bodies.get(&id) else { continue };
            let p = b.pose.pos;
            if b.frozen
                || held.contains(&id)
                || b.vel.length_squared() > 0.3
                || (p.z + 6.).abs() > 2.2
            {
                continue;
            }
            if base == 0
                && (point.y - 0.1).abs() < 0.01
                && b.kind == Kind::Ball
                && (p.x + 10.).abs() < 2.2
            {
                goal = true;
            }
            if p.x.abs() < 2.2 {
                if base != 0 {
                    above.entry(base).or_default().push(id);
                } else if (point.y - 2.).abs() < 0.01 {
                    stack.push(id);
                }
            }
        }
        // Solo recorrer apoyos que parten del pedestal. Una placa sobre dos
        // cajas transmite su peso por ambos caminos, pero su masa cuenta una vez.
        let mut counted = BTreeSet::new();
        let mut mass = 0.;
        while let Some(id) = stack.pop() {
            if counted.insert(id) {
                mass += a.bodies[&id].mass;
                if let Some(next) = above.get(&id) {
                    stack.extend(next);
                }
            }
        }
        for (i, active) in [goal, mass >= 55.].into_iter().enumerate() {
            if active {
                self.stable[i] = (self.stable[i] + dt).min(STABLE_TIME);
            } else {
                self.stable[i] = 0.;
            }
            if self.stable[i] >= STABLE_TIME {
                self.complete[i] = true;
            }
        }
        self.complete[2] = self.broken >= 3;
        mass
    }
}

pub fn populate(map: Map) -> (Assembly, Trials) {
    let mut a = Assembly::default();
    let mut tasks = Trials::default();
    let at = |k, x, y, z| Body::new(k, vec3(x, y, z));
    match map {
        Map::Station => space::station_cargo(&mut a),
        Map::Moon => space::moon_cargo(&mut a),
        Map::Pier => {
            a.add(at(Kind::Crate, 0., 0.54, 4.85).rotated(Quat::from_rotation_y(0.24)));
            a.add(at(Kind::Ball, -1.65, 0.41, 5.38));
            a.add(at(Kind::ExplosiveDrum, 1.88, 0.6, 4.2));
            a.add(at(Kind::Drum, 2.73, 0.6, 3.92).painted(TEAL));
            a.add(at(Kind::Ramp, -3.7, 0.56, 0.9).fixed());
            for i in 0..3 {
                for j in 0..(3 - i) {
                    a.add(at(
                        Kind::Crate,
                        (j as f32 * 1.08 + 0.54 * i as f32) - 1.1,
                        0.54 + 1.06 * i as f32,
                        -3.,
                    ));
                }
            }
            a.add(at(Kind::Cylinder, 3.6, 0.51, -0.4));
            a.add(at(Kind::Ball, -2.93, 0.4, 4.1).painted(TEAL));
            place_kit(&mut a, Kit::Rotor, vec3(6.75, 0.02, 1.3));
            place_kit(&mut a, Kit::Seesaw, vec3(-7.4, 0.02, 3.7));
            place_kit(&mut a, Kit::Buggy, vec3(7.2, 0.03, 9.));
            a.add(at(Kind::Table, -3., 0.46, 12.));
            a.add(at(Kind::Chair, -3., 0.55, 13.));
            a.add(at(Kind::Gear, -3.2, 1.03, 11.9));
            a.add(at(Kind::ExplosiveDrum, 1.54, 0.6, 1.65));
        }
        Map::Works => {
            place_kit(&mut a, Kit::Crane, vec3(0., 0., -5.));
            place_kit(&mut a, Kit::Buggy, vec3(5., 0.03, 8.));
            place_kit(&mut a, Kit::Gate, vec3(7.2, 0., -5.));
            place_kit(&mut a, Kit::Elevator, vec3(-5., 0., 6.));
            place_kit(&mut a, Kit::Mannequin, vec3(2.3, 0., 6.));
            a.add(at(Kind::Ball, 0., 0.43, 6.25));
            a.add(at(Kind::Drum, -2., 0.62, 5.2));
            a.add(at(Kind::ExplosiveDrum, 1.85, 0.6, 4.6));
            // Dos pórticos desmontables soportan una plataforma con carga.
            let mut supports = vec![];
            for x in [-2.3, 2.3] {
                for z in [-0.3, 2.3] {
                    let post = a.add(
                        at(Kind::Beam, x, 1.4, z)
                            .sized(vec3(0.34, 2.8, 0.34))
                            .painted(AMBER),
                    );
                    supports.push(post);
                }
            }
            let deck = a.add(at(Kind::Plate, 0., 2.91, 1.).sized(vec3(5.2, 0.22, 3.25)));
            for id in supports {
                let pivot = a.bodies[&id].pose.pos + Vec3::Y * 1.4;
                a.link(
                    id,
                    deck,
                    LinkKind::Weld,
                    pivot,
                    Vec3::Y,
                    Tuning {
                        breaking: 2100.,
                        ..Default::default()
                    },
                );
            }
            for i in -1..=1 {
                a.add(at(Kind::Crate, i as f32 * 1.15, 3.545, 1.));
                a.add(at(Kind::Window, i as f32 * 1.61, 0.92, 2.72).fixed());
            }
        }
        Map::Trials => {
            for x in [-11., -10., -9.] {
                a.add(at(Kind::Ball, x, 0.41, 5.));
            }
            for x in [-1.5, 0., 1.5] {
                a.add(at(Kind::Crate, x, 0.54, 5.));
            }
            for x in [8.38, 10., 11.62] {
                let id = a.add(
                    at(Kind::Window, x, 1.01, -5.25)
                        .fixed()
                        .painted([255, 125, 107]),
                );
                tasks.panes.push(id);
                a.add(at(Kind::Cylinder, x, 0.52, 5.).painted(RED));
            }
            a.add(at(Kind::Ramp, -10., 0.56, 0.).fixed());
            a.add(
                at(Kind::Beam, 3., 0.13, 1.)
                    .painted(LIME)
                    .rotated(Quat::from_rotation_y(FRAC_PI_2)),
            );
            a.add(at(Kind::Ball, 10., 0.42, 7.));
        }
    }
    (a, tasks)
}
