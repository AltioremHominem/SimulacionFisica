use bevy::math::vec3;
// Geometría original, agrupada por material y con color de vértice.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{mesh::VertexAttributeValues, render_resource::PrimitiveTopology},
};
use simulacion::{
    AMBER, BLUE, INK, LIME, PALE, RED, Rgb, STEEL,
    model::{Body, Kind, Pose, Shape},
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub fn tint(c: Rgb) -> Color {
    Color::srgb_u8(c[0], c[1], c[2])
}

pub fn shade(c: Rgb, amount: f32) -> Rgb {
    c.map(|v| (v as f32 * amount) as u8)
}

pub fn transform(p: Pose) -> Transform {
    Transform::from_translation(p.pos).with_rotation(p.rot)
}

pub fn basic(shape: Shape, s: Vec3) -> Mesh {
    match shape {
        Shape::Box => Cuboid::from_size(s).into(),
        Shape::Ball => Sphere::new(s.x * 0.5).mesh().uv(24, 16),
        Shape::Cylinder => Cylinder::new(s.x * 0.5, s.y).mesh().resolution(24).build(),
        Shape::Capsule => Capsule3d::new(s.x * 0.5, (s.y - s.x).max(0.001)).into(),
        Shape::Wedge => {
            let h = s * 0.5;
            let points = [
                [-h.x, -h.y, -h.z],
                [h.x, -h.y, -h.z],
                [-h.x, h.y, -h.z],
                [h.x, h.y, -h.z],
                [-h.x, -h.y, h.z],
                [h.x, -h.y, h.z],
            ];
            let indices = [
                0, 2, 3, 0, 3, 1, 0, 1, 5, 0, 5, 4, 0, 4, 2, 1, 3, 5, 2, 4, 5, 2, 5, 3,
            ];
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_POSITION,
                indices.map(|i| points[i]).to_vec(),
            );
            mesh.compute_flat_normals();
            mesh
        }
    }
}

#[derive(Default)]
pub struct Batch(Option<Mesh>);
impl Batch {
    pub fn add(&mut self, mut mesh: Mesh, pose: Pose, c: Rgb) {
        mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
        mesh.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
        mesh.duplicate_vertices();
        mesh.transform_by(transform(pose));
        let color = tint(c).to_linear().to_f32_array();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![color; mesh.count_vertices()]);
        if let Some(all) = &mut self.0 {
            all.merge(&mesh);
        } else {
            self.0 = Some(mesh);
        }
    }

    pub fn part(&mut self, shape: Shape, pose: Pose, s: Vec3, c: Rgb) {
        self.add(basic(shape, s), pose, c);
    }

    pub fn cube(&mut self, p: Vec3, s: Vec3, c: Rgb) {
        self.part(Shape::Box, Pose::at(p), s, c);
    }

    pub fn cyl(&mut self, p: Vec3, d: f32, h: f32, c: Rgb) {
        self.part(Shape::Cylinder, Pose::at(p), vec3(d, h, d), c);
    }

    pub fn piece(&mut self, p: Vec3, q: Quat, s: Vec3, c: Rgb) {
        self.part(Shape::Box, Pose { pos: p, rot: q }, s, c);
    }

    pub fn rod(&mut self, p: Vec3, q: Quat, d: f32, h: f32, c: Rgb) {
        self.part(Shape::Cylinder, Pose { pos: p, rot: q }, vec3(d, h, d), c);
    }

    pub fn beam(&mut self, a: Vec3, b: Vec3, width: f32, c: Rgb) {
        let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
        self.piece((a + b) * 0.5, q, vec3(width, a.distance(b), width), c);
    }

    pub fn finish(self) -> Mesh {
        self.0.expect("Lote geométrico vacío")
    }

    pub fn take(self) -> Option<Mesh> {
        self.0
    }
}

fn hazard_marks(m: &mut Batch, s: Vec3) {
    for y in [-0.26, 0.26] {
        m.cyl(Vec3::Y * y * s.y, s.x * 1.03, s.y * 0.105, INK);
        for i in 0..16 {
            let q = Quat::from_rotation_y(TAU * i as f32 / 16.);
            m.piece(
                q * (vec3(0., y, 0.517) * s),
                q * Quat::from_rotation_z(-0.5),
                vec3(0.09, 0.096, 0.018) * s,
                AMBER,
            );
        }
    }

    let width = s.x.min(s.y * 0.72);
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
        let face = |depth| q * Vec3::Z * s.x * depth;
        let diamond = q * Quat::from_rotation_z(PI * 0.25);
        for (z, scale, color) in [(0.502, 0.35, PALE), (0.513, 0.29, INK)] {
            m.piece(
                face(z),
                diamond,
                vec3(width * scale, width * scale, 0.013 * s.z),
                color,
            );
        }
        for ray in 0..4 {
            let rot = q * Quat::from_rotation_z(ray as f32 * PI * 0.25);
            m.piece(
                face(0.523),
                rot,
                vec3(width * 0.22, width * 0.037, 0.01 * s.z),
                AMBER,
            );
        }
    }
    let cap = vec3(0.23, 0.51, 0.) * s;
    m.cyl(cap, s.x * 0.23, s.y * 0.045, INK);
    m.cyl(cap + Vec3::Y * s.y * 0.025, s.x * 0.13, s.y * 0.025, AMBER);
}

pub fn body_mesh(b: &Body) -> Mesh {
    use Kind::*;
    let mut m = Batch::default();
    let s = b.size;
    let color = b.color;
    let dark = shade(color, 0.64);
    let light = shade(color, 1.16);
    let led = if b.enabled { LIME } else { RED };
    for solid in b.solids() {
        let c = match b.kind {
            Crate => shade(color, 0.8),
            Chair | Table if solid.size.x < s.x * 0.5 => INK,
            Gear if solid.shape == Shape::Box => light,
            _ => color,
        };
        m.part(solid.shape, solid.offset, solid.size, c);
    }
    match b.kind {
        Crate => {
            for side in [-1., 1.] {
                for face in 0..2 {
                    let rot = Quat::from_rotation_y(FRAC_PI_2 * face as f32);
                    let a = if face == 0 { s.x } else { s.z };
                    let depth = if face == 0 { s.z } else { s.x };
                    let face_p =
                        |x: f32, y: f32, z: f32| rot * vec3(x * a, y * s.y, z * depth * side);
                    for i in -2..=2 {
                        m.piece(
                            face_p(i as f32 * 0.164, 0., 0.502),
                            rot,
                            vec3(0.154 * a, s.y * 0.85, depth * 0.009),
                            shade(color, if i % 2 == 0 { 0.91 } else { 0.97 }),
                        );
                    }
                    for sign in [-1., 1.] {
                        m.piece(
                            face_p(0., 0.448 * sign, 0.514),
                            rot,
                            vec3(a * 1.022, s.y * 0.11, depth * 0.038),
                            light,
                        );
                        m.piece(
                            face_p(0.447 * sign, 0., 0.513),
                            rot,
                            vec3(a * 0.112, s.y * 0.81, depth * 0.036),
                            color,
                        );
                        for y in [-0.44, 0.44] {
                            m.piece(
                                face_p(0.447 * sign, y, 0.539),
                                rot,
                                vec3(a * 0.036, s.y * 0.036, depth * 0.012),
                                INK,
                            );
                        }
                    }
                    m.beam(
                        face_p(-0.36, -0.35, 0.519),
                        face_p(0.36, 0.35, 0.519),
                        0.066 * a.min(s.y),
                        color,
                    );
                    m.piece(
                        face_p(-0.19, 0.19, 0.518),
                        rot,
                        vec3(a * 0.25, s.y * 0.15, depth * 0.019),
                        PALE,
                    );
                    for i in 0..5 {
                        m.piece(
                            face_p(-0.265 + 0.034 * i as f32, 0.192, 0.53),
                            rot,
                            vec3(
                                a * (0.009 + 0.01 * (i % 2) as f32),
                                s.y * 0.08,
                                depth * 0.008,
                            ),
                            INK,
                        );
                    }
                }
                for i in [-0.42, 0.42] {
                    m.cube(
                        vec3(s.x * i, side * s.y * 0.506, 0.),
                        vec3(s.x * 0.12, 0.02 * s.y, s.z),
                        color,
                    );
                }
            }
        }
        Drum | ExplosiveDrum | Cylinder | Motor | Piston | Thruster => {
            for y in [-0.48, -0.23, 0.23, 0.48] {
                m.cyl(
                    Vec3::Y * (s.y * y),
                    s.x * 1.039,
                    s.y * 0.042,
                    if y.abs() > 0.4 { INK } else { dark },
                );
            }
            if b.kind == ExplosiveDrum {
                hazard_marks(&mut m, s);
            } else if b.kind == Drum {
                m.cyl(Vec3::ZERO, s.x * 1.009, s.y * 0.24, PALE);
                m.cyl(vec3(0.26, 0.51, 0.) * s, s.x * 0.19, s.y * 0.048, INK);
                for side in [-1., 1.] {
                    m.piece(
                        vec3(0., 0., 0.509 * side) * s,
                        Quat::from_rotation_z(PI * 0.25),
                        Vec3::splat(0.192) * vec3(s.x, s.x, 0.045 * s.z),
                        AMBER,
                    );
                    m.cube(
                        vec3(0., 0., 0.519 * side) * s,
                        vec3(s.x * 0.036, s.x * 0.135, 0.011 * s.z),
                        INK,
                    );
                }
            } else if b.kind.is_device() {
                m.cyl(Vec3::ZERO, s.x * 1.025, s.y * 0.1, led);
                for y in [-1., 1.] {
                    m.cyl(Vec3::Y * s.y * y * 0.513, s.x * 0.72, 0.042 * s.y, INK);
                    m.cyl(
                        Vec3::Y * s.y * y * 0.54,
                        s.x * 0.47,
                        0.04 * s.y,
                        if b.enabled { LIME } else { STEEL },
                    );
                }
                for i in 0..12 {
                    let q = Quat::from_rotation_y(i as f32 * TAU / 12.);
                    m.piece(
                        q * vec3(0., 0.27 * s.y, 0.49 * s.x),
                        q,
                        vec3(s.x * 0.055, s.y * 0.39, s.x * 0.064),
                        DARK_STEEL,
                    );
                }
            }
        }
        Ball => {
            m.cyl(Vec3::ZERO, s.x * 1.003, s.y * 0.049, INK);
            for y in [-0.079, 0.079] {
                m.cyl(Vec3::Y * y * s.y, s.x * 0.996, s.y * 0.019, PALE);
            }
            for side in [-1., 1.] {
                m.cyl(Vec3::Y * s.y * 0.493 * side, s.x * 0.213, s.y * 0.03, dark);
            }
        }
        Wheel | Pulley | Gear => {
            if b.kind == Wheel {
                for i in 0..28 {
                    let rot = Quat::from_rotation_y(TAU * i as f32 / 28.);
                    m.piece(
                        rot * Vec3::Z * s.x * 0.496,
                        rot,
                        vec3(s.x * 0.075, s.y * 0.98, s.x * 0.026),
                        light,
                    );
                }
            }
            for side in [-1., 1.] {
                m.cyl(Vec3::Y * s.y * 0.51 * side, s.x * 0.58, s.y * 0.04, STEEL);
                m.cyl(Vec3::Y * s.y * 0.535 * side, s.x * 0.43, s.y * 0.05, INK);
                m.cyl(Vec3::Y * s.y * 0.58 * side, s.x * 0.14, s.y * 0.11, AMBER);
                for i in 0..6 {
                    let rot = Quat::from_rotation_y(TAU * i as f32 / 6.);
                    m.cyl(
                        rot * vec3(0., s.y * 0.56 * side, s.x * 0.167),
                        s.x * 0.044,
                        s.y * 0.06,
                        PALE,
                    );
                }
            }
        }

        Sensor | Timer | Switch | Door | Barrier | Beam | Rail | Plate | Wing | Window => {
            for side in [-1., 1.] {
                if b.kind.is_input() {
                    m.cube(
                        vec3(0., 0., 0.5 * side) * s,
                        vec3(0.82, 0.78, 0.045) * s,
                        INK,
                    );
                    m.cube(
                        vec3(0., 0.245, 0.53 * side) * s,
                        vec3(0.62, 0.075, 0.035) * s,
                        led,
                    );
                    let q = Quat::from_rotation_x(FRAC_PI_2);
                    if b.kind == Switch {
                        m.piece(
                            vec3(0., -0.05, 0.58 * side) * s,
                            Quat::from_rotation_x(if b.enabled { -0.38 } else { 0.38 }),
                            vec3(0.32, 0.43, 0.22) * s,
                            led,
                        );
                    } else {
                        m.rod(
                            vec3(0., -0.074, 0.54 * side) * s,
                            q,
                            s.x * 0.38,
                            s.z * 0.08,
                            STEEL,
                        );
                        m.rod(
                            vec3(0., -0.074, 0.59 * side) * s,
                            q,
                            s.x * 0.27,
                            s.z * 0.07,
                            if b.enabled { LIME } else { BLUE },
                        );
                    }
                } else if matches!(b.kind, Door | Barrier) {
                    m.cube(
                        vec3(0., 0., 0.503 * side) * s,
                        vec3(0.99, 0.22, 0.025) * s,
                        INK,
                    );
                    for i in -3..=3 {
                        m.piece(
                            vec3(i as f32 * 0.134, 0., 0.521 * side) * s,
                            Quat::from_rotation_z(-0.5),
                            vec3(0.053, 0.212, 0.017) * s,
                            AMBER,
                        );
                    }
                    m.cube(
                        vec3(0., 0.41, 0.502 * side) * s,
                        vec3(0.9, 0.04, 0.025) * s,
                        dark,
                    );
                } else if b.kind == Window {
                    m.cube(
                        vec3(0.485 * side, 0., 0.) * s,
                        vec3(0.036, 1.02, 1.08) * s,
                        INK,
                    );
                    m.cube(
                        vec3(0., 0.483 * side, 0.) * s,
                        vec3(1.01, 0.035, 1.08) * s,
                        INK,
                    );
                    for i in 0..2 {
                        m.piece(
                            vec3(0.21 + 0.059 * i as f32, 0.17, 0.51 * side) * s,
                            Quat::from_rotation_z(-0.56),
                            vec3(0.021, 0.32, 0.035) * s,
                            PALE,
                        );
                    }
                } else {
                    m.cube(
                        vec3(0.41 * side, 0., 0.) * s,
                        vec3(0.052, 1.02, 1.025) * s,
                        dark,
                    );
                    m.cube(
                        vec3(0.475 * side, 0., 0.) * s,
                        vec3(0.046, 1.024, 1.026) * s,
                        INK,
                    );
                }
            }
        }
        Button => {
            m.cyl(Vec3::ZERO, s.x * 1.02, s.y * 0.84, INK);
            m.cyl(
                Vec3::Y * s.y * 0.52,
                s.x * 0.73,
                s.y * 0.18,
                if b.enabled { AMBER } else { LIME },
            );
        }
        Magnet => {
            for i in 0..3 {
                m.rod(
                    Vec3::ZERO,
                    Quat::from_rotation_z(PI * i as f32 / 3.),
                    s.x * 1.04,
                    0.035,
                    if b.enabled { LIME } else { INK },
                );
            }
        }
        Ramp => {
            let rot = Quat::from_rotation_x((s.y / s.z).atan());
            for side in [-1., 1.] {
                m.piece(
                    vec3(side * s.x * 0.445, 0.009, 0.),
                    rot,
                    vec3(0.078 * s.x, 0.018, s.y.hypot(s.z)),
                    INK,
                );
            }
            for i in -3..=3 {
                let t = i as f32 * 0.12;
                m.piece(
                    vec3(0., -t * s.y + 0.009, t * s.z),
                    rot,
                    vec3(s.x * 0.74, 0.013, 0.038),
                    light,
                );
            }
        }
        _ => {}
    }
    m.finish()
}

const DARK_STEEL: Rgb = [52, 72, 78];

pub fn sky_mesh() -> Mesh {
    let mut mesh = Sphere::new(620.).mesh().uv(64, 64);
    let vertices = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let colors = vertices
        .iter()
        .map(|p| {
            let y = (p[1] / 620.).max(0.);
            let top = tint([44, 133, 201]).to_linear();
            let base = tint([209, 234, 236]).to_linear();
            base.mix(&top, (y * 1.85).sqrt().min(1.)).to_f32_array()
        })
        .collect::<Vec<_>>();
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        VertexAttributeValues::Float32x4(colors),
    );
    mesh
}

/// Relieve de la costa, pintado por caras, fuera del espacio jugable.
pub fn coast() -> Mesh {
    let mut m = Batch::default();
    for i in 0..52 {
        let t = TAU * i as f32 / 52.;
        let radius = 110. + (i as f32 * 17.7).cos() * 23.;
        let height = 15. + (t * 5.0).sin() * 8. + (t * 21.).cos() * 6.;
        let p = vec3(t.cos() * radius, -4., t.sin() * radius);
        let mut peak = Sphere::new(1.).mesh().ico(1).unwrap();
        peak.duplicate_vertices();
        if let Some(VertexAttributeValues::Float32x3(verts)) =
            peak.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for v in verts {
                *v = (Vec3::from_array(*v) * vec3(32., height, 28.)).to_array();
            }
        }
        peak.compute_flat_normals();
        m.add(
            peak,
            Pose {
                pos: p,
                rot: Quat::from_rotation_y(t * 2.),
            },
            if i % 2 == 0 {
                [87, 127, 137]
            } else {
                [92, 139, 147]
            },
        );
    }
    for i in 0..24 {
        let t = TAU * i as f32 / 24.;
        let radius = 59. + (t * 8.).cos() * 7.;
        let p = vec3(t.cos() * radius, -2.9, t.sin() * radius);
        if i % 3 == 0 && i != 18 {
            m.cube(p, vec3(20., 2., 9.), [86, 107, 118]);
            for n in [-1., 1.] {
                let base = p + vec3(n * 4., 3., 0.);
                m.cyl(base, 4.5, 8., [188, 201, 197]);
                m.cyl(base + Vec3::Y * 2.5, 4.6, 0.65, RED);
                m.cyl(base + Vec3::Y * 4., 4.7, 0.3, DARK_STEEL);
            }
            m.cyl(p + vec3(0., 7., -1.), 1.3, 16., PALE);
            for k in 0..3 {
                m.cyl(p + vec3(0., 14. - k as f32 * 2., -1.), 1.32, 1., RED);
            }
        }
    }
    m.finish()
}

/// Fondo centrado en la cámara. Las estrellas y la Tierra no tienen paralaje.
pub fn space_sky(orbit: bool) -> Mesh {
    let mut sky = Batch::default();
    sky.add(
        Sphere::new(640.).mesh().uv(32, 16),
        Pose::at(Vec3::ZERO),
        [4, 7, 18],
    );
    for i in 0..3200 {
        let t = i as f32 * 2.39996;
        let y = (i as f32 + 0.5) / 1600. - 1.;
        let r = (1. - y * y).sqrt();
        let dir = vec3(r * t.cos(), y, r * t.sin());
        let size = 0.55 + 1.15 * (t * 17.).cos().powi(12);
        let color = [[154, 185, 227], [255, 247, 214], [215, 234, 255]][i % 3];
        sky.add(
            Rectangle::new(size, size).into(),
            Pose {
                pos: dir * 580.,
                rot: Quat::from_rotation_arc(Vec3::Z, dir),
            },
            color,
        );
    }

    let mut earth = Sphere::new(1.).mesh().uv(192, 96);
    let vertices = earth
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let colors = vertices
        .iter()
        .map(|v| {
            let n = Vec3::from_array(*v);
            let field = |f: f32| {
                (f * n.x + (f * n.y * 0.8).sin()).sin()
                    + (f * n.z + (f * n.x).cos()).cos()
                    + (f * n.y).sin()
            };
            let land = field(8.) + field(19.) * 0.4 + field(46.) * 0.2;
            let clouds = field(25.) + field(51.) * 0.55;
            let surface = if land > 1. {
                tint([97, 146, 126])
            } else {
                tint([22, 99, 190])
            };
            let cover = ((clouds - 0.8) * 0.6)
                .max((n.y.abs() - 0.76) * 6.)
                .clamp(0., 1.);
            let light = (n.dot(vec3(-0.65, 0.55, 0.51)) * 1.8 + 0.12).clamp(0.025, 1.);
            let mut c = surface.to_linear().mix(&LinearRgba::WHITE, cover);
            c = c.mix(&tint([109, 205, 255]).to_linear(), (1. - n.z.abs()).powi(3));
            [c.red * light, c.green * light, c.blue * light, 1.]
        })
        .collect::<Vec<_>>();
    earth.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    earth.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    earth.duplicate_vertices();
    let (pos, radius) = if orbit {
        (vec3(65., 65., -405.), 99.)
    } else {
        (vec3(0., 122., -410.), 37.)
    };
    earth.transform_by(Transform::from_translation(pos).with_scale(Vec3::splat(radius)));
    let mut mesh = sky.finish();
    mesh.merge(&earth);
    mesh
}

pub fn lunar_terrain(m: &mut Batch) {
    // Grava pequeña y dispersa sobre el regolito, sin interferir con las ruedas.
    for i in 0..1600 {
        let t = i as f32 * 2.39996;
        let radius = 2. + 44. * (t * 3.7).sin().abs();
        let p = vec3(radius * t.cos(), 0., radius * t.sin());
        let d = (0.04 + 0.18 * (t * 2.8).sin().powi(2)) * if p.x.abs() < 6. { 0.45 } else { 1. };
        m.piece(
            p,
            Quat::from_rotation_y(t * 5.),
            vec3(d, d * 0.42, d * 1.6),
            shade([118, 121, 132], 0.9 + 0.26 * (t * 13.).cos()),
        );
    }

    for i in 0..64 {
        let t = TAU * i as f32 / 64.;
        let radius = 98. + 6. * (t * 13.).sin();
        let height = 16. + 7. * (t * 7.).cos() + 4. * (t * 23.).sin();
        let p = vec3(radius * t.cos(), -5., radius * t.sin());
        let mut peak = Sphere::new(1.).mesh().ico(1).unwrap();
        peak.duplicate_vertices();
        peak.transform_by(Transform::from_scale(vec3(35., height, 35.)));
        peak.compute_flat_normals();
        m.add(
            peak,
            Pose::at(p),
            shade([117, 115, 121], 0.93 + 0.1 * (t * 13.).cos()),
        );
    }
}
