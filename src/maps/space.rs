use super::*;

const ICE: Rgb = [108, 231, 255];
const HULL: Rgb = [205, 215, 227];

impl Site {
    fn solar_array(&mut self, p: Vec3) {
        self.solid(p, vec3(10., 4., 0.22), [27, 52, 115]);
        for i in -5..=5 {
            self.trim(p + Vec3::X * i as f32, vec3(0.055, 4., 0.26), STEEL);
        }
        for i in -4..=4 {
            self.trim(p + Vec3::Y * (i as f32 * 0.5), vec3(10., 0.04, 0.26), STEEL);
        }
        for x in [-5., 5.] {
            self.lamp(p + vec3(x, 2., 0.), Vec3::splat(0.16), RED);
        }
    }

    fn hull_ring(&mut self, pos: Vec3, diameter: f32, depth: f32, color: Rgb) {
        self.decor.push(Detail {
            shape: Shape::Cylinder,
            pose: Pose {
                pos,
                rot: Quat::from_rotation_x(FRAC_PI_2),
            },
            size: vec3(diameter, depth, diameter),
            color,
            lit: false,
        });
    }

    pub(super) fn station(&mut self) {
        self.solid(vec3(0., -0.4, 0.), vec3(20., 0.8, 40.), DARK);
        for i in -9..=9 {
            let z = i as f32 * 2.;
            self.trim(vec3(0., 0.003, z), vec3(20., 0.006, 0.045), INK);
            for x in [-3., 3.] {
                self.lamp(vec3(x, 0.01, z), vec3(0.09, 0.02, 1.55), ICE);
            }
        }
        for side in [-1., 1.] {
            let x = 9. * side;
            self.solid(vec3(x, 1., 0.), vec3(2., 2., 40.), HULL);
            self.solid(vec3(x, 11., 0.), vec3(1., 1., 38.), STEEL);
            for z in [-16., 0., 16.] {
                self.solid(vec3(x, 6., z), vec3(1., 10., 1.), HULL);
                self.solid(vec3(x + side * 2., 6., z), vec3(4., 0.6, 0.6), AMBER);
                self.solar_array(vec3(side * 18., 6., z));
                for y in [3., 9.] {
                    self.lamp(vec3(x, y, z), vec3(1.04, 0.28, 1.04), ICE);
                }
            }
            for z in [-8., 8.] {
                let p = vec3(side * 7.4, 3.2, z);
                self.fixtures.push(
                    Body::new(Kind::Cylinder, p)
                        .sized(vec3(4., 10., 4.))
                        .rotated(Quat::from_rotation_x(FRAC_PI_2))
                        .painted(HULL)
                        .fixed(),
                );
                for dz in [-4.6, 0., 4.6] {
                    self.hull_ring(p + Vec3::Z * dz, 4.12, 0.42, BLUE);
                }
                for end in [-1., 1.] {
                    let cap = p + Vec3::Z * end * 5.;
                    self.hull_ring(cap, 3.2, 0.08, DARK);
                    self.hull_ring(cap + Vec3::Z * end * 0.05, 2.45, 0.06, AMBER);
                    self.hull_ring(cap + Vec3::Z * end * 0.09, 2.2, 0.04, INK);
                    self.lamp(cap + vec3(0., 0.6, end * 0.12), vec3(0.8, 0.1, 0.03), ICE);
                }
            }
        }
        // Los ocho tramos de cada esclusa también detienen la carga en vuelo.
        for (z, color) in [(-18., AMBER), (-5., ICE), (18., ICE)] {
            let center = vec3(0., 6., z);
            for i in 0..8 {
                let rot = Quat::from_rotation_z(i as f32 * PI / 4.);
                let p = center + rot * Vec3::Y * 5.5;
                self.fixtures.push(
                    Body::new(Kind::Block, p)
                        .sized(vec3(4.98, 1., 1.4))
                        .rotated(rot)
                        .painted(HULL)
                        .fixed(),
                );
                self.decor.push(Detail {
                    shape: Shape::Box,
                    pose: Pose {
                        pos: p - rot * Vec3::Y * 0.51,
                        rot,
                    },
                    size: vec3(4.14, 0.04, 0.75),
                    color,
                    lit: true,
                });
            }
        }
    }

    fn habitat(&mut self, p: Vec3, number: u8) {
        let mut dome = Body::new(Kind::Ball, p)
            .sized(Vec3::splat(11.))
            .painted(HULL)
            .fixed();
        dome.apply_material(Material::Metal);
        self.fixtures.push(dome);
        self.rod(p + Vec3::Y * 0.65, vec3(11.2, 1.3, 11.2), DARK);
        self.rod(p + Vec3::Y * 2.2, vec3(10.35, 0.42, 10.35), BLUE);
        self.rod(p + Vec3::Y * 5.45, vec3(2., 0.25, 2.), STEEL);
        self.rod(p + Vec3::Y * 6.65, vec3(0.12, 2.2, 0.12), INK);
        self.lamp(p + Vec3::Y * 7.8, Vec3::splat(0.24), RED);
        self.solid(p + vec3(0., 1.75, 5.), vec3(3.6, 3.5, 3.), ORANGE);
        self.trim(p + vec3(0., 1.42, 6.51), vec3(2.55, 2.84, 0.04), INK);
        self.digit(p + vec3(0., 1.45, 6.56), 0.62, number, PALE);
        self.lamp(p + vec3(0., 3.15, 6.52), vec3(2.7, 0.15, 0.08), ICE);
    }

    pub(super) fn moon(&mut self) {
        self.solid(vec3(0., -2., 0.), vec3(160., 4., 160.), [131, 134, 145]);
        // Rocas con colisión alrededor de la zona de montaje y la pista.
        for i in 0..70 {
            let t = i as f32 * 2.39996;
            let r = 31. + 32. * (t * 2.7).sin().abs();
            let d = 0.6 + 3.2 * (t * 0.7).cos().powi(4);
            let p = vec3(t.cos() * r, -0.18 * d, t.sin() * r);
            self.fixtures.push(
                Body::new(Kind::Block, p)
                    .sized(vec3(d, d * 0.85, d * 1.35))
                    .rotated(Quat::from_rotation_y(t) * Quat::from_rotation_z(0.45 * t.sin()))
                    .painted([96, 99, 110])
                    .fixed(),
            );
        }
        self.habitat(vec3(-12., 0., -14.), 1);
        self.habitat(vec3(12., 0., -14.), 2);
        self.solid(vec3(0., 1.35, -14.), vec3(16., 2.7, 3.6), HULL);
        for x in -3..=3 {
            self.trim(vec3(x as f32 * 2., 1.36, -14.), vec3(0.2, 2.75, 3.7), DARK);
        }
        for side in [-1., 1.] {
            for z in [-26., 0., 15.] {
                let x = side * 23.;
                self.solid(vec3(x, 1.5, z), vec3(0.4, 3., 0.4), STEEL);
                self.solar_array(vec3(x, 3.5, z));
            }
            for i in -3..=3 {
                let p = vec3(side * 6., 0., i as f32 * 4.);
                self.trim(p + Vec3::Y * 0.005, vec3(0.15, 0.01, 3.), PAINT);
                self.lamp(p + Vec3::Y * 0.04, vec3(0.4, 0.08, 0.35), AMBER);
            }
        }
    }
}

pub(super) fn station_cargo(a: &mut Assembly) {
    for (kind, x, y, z) in [
        (Kind::Crate, 0., 4.65, 4.),
        (Kind::Ball, -1.7, 4., 5.),
        (Kind::Drum, 2.1, 5.3, 4.),
        (Kind::Gear, -3., 6., 1.),
        (Kind::Beam, 3.4, 3., -1.),
        (Kind::Cylinder, -1., 7., -8.),
    ] {
        a.add(Body::new(kind, vec3(x, y, z)).rotated(Quat::from_euler(
            bevy::math::EulerRot::XYZ,
            y * 0.1,
            z * 0.1,
            x * 0.4,
        )));
    }
}

pub(super) fn moon_cargo(a: &mut Assembly) {
    place_kit(a, Kit::Buggy, vec3(-3.3, 0.03, 4.));
    a.add(Body::new(Kind::Ramp, vec3(-3.3, 0.55, -3.)).fixed());
    a.add(Body::new(Kind::Ball, vec3(0., 0.41, 4.8)));
    a.add(Body::new(Kind::Drum, vec3(3.7, 0.6, 4.)));
    for x in [1.6, 2.7] {
        a.add(Body::new(Kind::Crate, vec3(x, 0.54, 3.)));
    }
}
