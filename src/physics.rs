use crate::construction::{Assembly, Link, LinkKind};
use crate::model::{Body, Pose, Shape, Solid};
use crate::{DT, Id};
use bevy::math::{Quat, Vec3};
use rapier3d::{na, prelude::*};
use std::collections::BTreeMap;

pub fn v(x: Vec3) -> Vector<f32> {
    vector![x.x, x.y, x.z]
}

pub fn g(x: Vector<f32>) -> Vec3 {
    Vec3::new(x.x, x.y, x.z)
}

pub fn iso(p: Pose) -> Isometry<f32> {
    let q = p.rot;
    Isometry::from_parts(
        v(p.pos).into(),
        na::UnitQuaternion::new_normalize(na::Quaternion::new(q.w, q.x, q.y, q.z)),
    )
}

fn pose(t: &Isometry<f32>) -> Pose {
    let q = t.rotation.quaternion();
    Pose {
        pos: g(t.translation.vector),
        rot: Quat::from_xyzw(q.i, q.j, q.k, q.w).normalize(),
    }
}

fn solid_shape(s: &Solid) -> SharedShape {
    let h = s.size * 0.5;
    match s.shape {
        Shape::Box => SharedShape::cuboid(h.x, h.y, h.z),
        Shape::Ball => SharedShape::ball(h.x),
        Shape::Cylinder => SharedShape::cylinder(h.y, h.x),
        Shape::Capsule => SharedShape::capsule_y((h.y - h.x).max(0.), h.x),
        Shape::Wedge => SharedShape::convex_hull(&[
            point![-h.x, -h.y, -h.z],
            point![h.x, -h.y, -h.z],
            point![-h.x, h.y, -h.z],
            point![h.x, h.y, -h.z],
            point![-h.x, -h.y, h.z],
            point![h.x, -h.y, h.z],
        ])
        .expect("Dimensiones no nulas"),
    }
}

pub fn shape(body: &Body) -> SharedShape {
    let solids = body.solids();
    if solids.len() == 1 {
        return solid_shape(&solids[0]);
    }
    SharedShape::compound(
        solids
            .iter()
            .map(|s| (iso(s.offset), solid_shape(s)))
            .collect(),
    )
}

pub fn joint(link: &Link) -> GenericJoint {
    use JointAxesMask as Mask;
    use LinkKind::*;
    let t = &link.tune;
    let mut j = match link.kind {
        Weld => GenericJoint::new(Mask::LOCKED_FIXED_AXES),
        Hinge | Axle => GenericJoint::new(Mask::LOCKED_REVOLUTE_AXES),
        Slider => GenericJoint::new(Mask::LOCKED_PRISMATIC_AXES),
        Ball => GenericJoint::new(Mask::LOCKED_SPHERICAL_AXES),
        Spring => SpringJoint::new(link.length, t.stiffness, t.damping).data,
        Rope => RopeJoint::new(link.length).data,
        Distance => {
            let mut j = RopeJoint::new(link.length).data;
            j.set_limits(JointAxis::LinX, [link.length, link.length]);
            j
        }
        Signal => unreachable!("La señal no tiene restricción física"),
    };
    j.set_local_frame1(iso(link.local_a))
        .set_local_frame2(iso(link.local_b));
    j.set_contacts_enabled(link.kind.spans());
    if link.kind.can_drive() {
        let axis = if link.kind == Slider {
            JointAxis::LinX
        } else {
            JointAxis::AngX
        };
        if t.limit > 0. {
            let limit = if link.kind == Slider {
                t.limit
            } else {
                t.limit.min(std::f32::consts::PI - 0.001)
            };
            let lower = if link.kind == Slider && t.motor {
                0.
            } else {
                -limit
            };
            j.set_limits(axis, [lower, limit]);
        }
        if t.motor {
            let target = if link.kind == Slider {
                if link.active {
                    t.speed.abs()
                } else {
                    -t.speed.abs()
                }
            } else if link.active {
                t.speed
            } else {
                0.
            };
            j.set_motor_velocity(axis, target, t.damping.max(0.1))
                .set_motor_max_force(axis, t.torque);
        }
    }
    j
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: Id,
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub a: Id,
    pub b: Id,
    pub at: Vec3,
    pub impulse: f32,
    pub normal: Vec3,
}

pub struct Physics {
    pub bodies: RigidBodySet,
    pub colliders: ColliderSet,
    pub query: QueryPipeline,
    pub joints: ImpulseJointSet,
    pub handles: BTreeMap<Id, RigidBodyHandle>,
    pub links: BTreeMap<Id, ImpulseJointHandle>,
    shock: BTreeMap<Id, f32>,
    last_gravity: f32,
    pipeline: PhysicsPipeline,
    settings: IntegrationParameters,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
}

impl Physics {
    pub fn new<'a>(parts: &Assembly, scenery: impl Iterator<Item = &'a Body>) -> Self {
        let mut sim = Self {
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            query: QueryPipeline::new(),
            joints: ImpulseJointSet::new(),
            handles: BTreeMap::new(),
            links: BTreeMap::new(),
            shock: BTreeMap::new(),
            last_gravity: 9.81,
            pipeline: PhysicsPipeline::new(),
            settings: IntegrationParameters {
                dt: DT,
                max_ccd_substeps: 4,
                num_solver_iterations: 6.try_into().unwrap(),
                ..Default::default()
            },
            islands: IslandManager::new(),
            broad: BroadPhaseMultiSap::new(),
            narrow: NarrowPhase::new(),
            multi: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
        };
        for fixture in scenery {
            sim.colliders.insert(
                ColliderBuilder::new(shape(fixture))
                    .position(iso(fixture.pose))
                    .friction(fixture.friction)
                    .restitution(fixture.bounce),
            );
        }
        for (&id, body) in &parts.bodies {
            sim.add(id, body);
        }
        for (&id, link) in &parts.links {
            sim.connect(id, link);
        }
        sim.refresh();
        sim
    }

    pub fn refresh(&mut self) {
        self.bodies
            .propagate_modified_body_positions_to_colliders(&mut self.colliders);
        self.query.update(&self.colliders);
    }

    pub fn add(&mut self, id: Id, body: &Body) {
        let builder = if body.frozen {
            RigidBodyBuilder::fixed()
        } else {
            RigidBodyBuilder::dynamic()
        };
        let handle = self.bodies.insert(
            builder
                .position(iso(body.pose))
                .user_data(id as u128)
                .linvel(v(body.vel))
                .angvel(v(body.spin))
                .ccd_enabled(true),
        );
        self.colliders.insert_with_parent(
            ColliderBuilder::new(shape(body))
                .user_data(id as u128)
                .mass(body.mass)
                .friction(body.friction)
                .restitution(body.bounce),
            handle,
            &mut self.bodies,
        );
        self.handles.insert(id, handle);
    }

    pub fn connect(&mut self, id: Id, link: &Link) {
        if link.kind != LinkKind::Signal {
            let handle = self.joints.insert(
                self.handles[&link.a],
                self.handles[&link.b],
                joint(link),
                true,
            );
            self.links.insert(id, handle);
        }
    }

    pub fn update_link(&mut self, id: Id, link: &Link) {
        if let Some(h) = self.links.get(&id)
            && let Some(j) = self.joints.get_mut(*h, true)
        {
            j.data = joint(link);
        }
    }

    pub fn unlink(&mut self, id: Id) {
        self.shock.remove(&id);
        if let Some(h) = self.links.remove(&id) {
            self.joints.remove(h, true);
        }
    }

    pub fn remove(&mut self, id: Id) {
        if let Some(h) = self.handles.remove(&id) {
            self.bodies.remove(
                h,
                &mut self.islands,
                &mut self.colliders,
                &mut self.joints,
                &mut self.multi,
                true,
            );
            self.links.retain(|_, j| self.joints.get(*j).is_some());
        }
    }

    pub fn get(&self, id: Id) -> &RigidBody {
        &self.bodies[self.handles[&id]]
    }

    pub fn get_mut(&mut self, id: Id) -> &mut RigidBody {
        &mut self.bodies[self.handles[&id]]
    }

    pub fn freeze(&mut self, id: Id, frozen: bool) {
        let b = self.get_mut(id);
        if frozen {
            b.set_linvel(Vector::zeros(), true);
            b.set_angvel(Vector::zeros(), true);
        }
        b.set_body_type(
            if frozen {
                RigidBodyType::Fixed
            } else {
                RigidBodyType::Dynamic
            },
            true,
        );
    }

    pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32, filter: QueryFilter) -> Option<Hit> {
        let dir = dir.try_normalize()?;
        let ray = Ray::new(v(origin).into(), v(dir));
        let (h, hit) = self.query.cast_ray_and_get_normal(
            &self.bodies,
            &self.colliders,
            &ray,
            max,
            true,
            filter,
        )?;
        Some(Hit {
            id: self.colliders[h].user_data as Id,
            point: origin + dir * hit.time_of_impact,
            distance: hit.time_of_impact,
            normal: g(hit.normal).try_normalize().unwrap_or(-dir),
        })
    }

    pub fn overlaps(&self, b: &Body, filter: QueryFilter) -> bool {
        self.query
            .intersection_with_shape(
                &self.bodies,
                &self.colliders,
                &iso(b.pose),
                shape(b).as_ref(),
                filter,
            )
            .is_some()
    }

    pub fn step(&mut self, gravity: f32) {
        if self.last_gravity != gravity {
            for (_, rb) in self.bodies.iter_mut() {
                if rb.is_dynamic() {
                    rb.wake_up(true);
                }
            }
            self.last_gravity = gravity;
        }
        // Rapier devuelve el impulso del último subpaso. Estimar también los choques
        // breves a partir de la velocidad relativa que la unión debe cancelar.
        self.shock.clear();
        for (&id, &h) in &self.links {
            let Some(j) = self.joints.get(h) else {
                continue;
            };
            let a = &self.bodies[j.body1];
            let b = &self.bodies[j.body2];
            let inv_mass = |rb: &RigidBody| {
                if rb.is_dynamic() {
                    rb.mass().recip()
                } else {
                    0.
                }
            };
            let inv = inv_mass(a) + inv_mass(b);
            if inv == 0. {
                continue;
            }
            let fa = a.position() * j.data.local_frame1;
            let fb = b.position() * j.data.local_frame2;
            let dv = b.velocity_at_point(&fb.translation.vector.into())
                - a.velocity_at_point(&fa.translation.vector.into());
            let mut blocked = fa.rotation.inverse_transform_vector(&dv);
            for i in 0..3 {
                if j.data.locked_axes.bits() & (1 << i) == 0 {
                    blocked[i] = 0.;
                }
            }
            self.shock.insert(id, blocked.norm() / (inv * DT));
        }
        self.pipeline.step(
            &vector![0., -gravity, 0.],
            &self.settings,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            &mut self.ccd,
            Some(&mut self.query),
            &(),
            &(),
        );
    }

    pub fn sync(&mut self, parts: &mut Assembly) -> usize {
        let mut recoveries = 0;
        for (&id, body) in &mut parts.bodies {
            let rb = self.get_mut(id);
            let p = pose(rb.position());
            let vel = g(*rb.linvel());
            let spin = g(*rb.angvel());
            if !p.valid() || !vel.is_finite() || !spin.is_finite() {
                rb.set_position(iso(body.pose), true);
                rb.set_linvel(Vector::zeros(), true);
                rb.set_angvel(Vector::zeros(), true);
                body.vel = Vec3::ZERO;
                body.spin = Vec3::ZERO;
                recoveries += 1;
                continue;
            }
            body.pose = p;
            body.vel = vel.clamp_length_max(75.);
            body.spin = spin.clamp_length_max(55.);
            if vel != body.vel {
                rb.set_linvel(v(body.vel), true);
            }
            if spin != body.spin {
                rb.set_angvel(v(body.spin), true);
            }
        }
        recoveries
    }

    /// (base, carga, punto en la base). El id 0 representa el escenario.
    /// A diferencia de los impactos, el apoyo persiste cuando la pila duerme.
    pub fn supports(&self) -> impl Iterator<Item = (Id, Id, Vec3)> + '_ {
        self.narrow.contact_pairs().filter_map(|pair| {
            if !pair.has_any_active_contact {
                return None;
            }
            let (manifold, contact) = pair.find_deepest_contact()?;
            let y = manifold.data.normal.y;
            if y.abs() < 0.5 || contact.dist > 0.002 {
                return None;
            }
            let (base, load, point) = if y > 0. {
                (pair.collider1, pair.collider2, contact.local_p1)
            } else {
                (pair.collider2, pair.collider1, contact.local_p2)
            };
            // Una fractura puede haber retirado un collider en este mismo paso.
            let base = self.colliders.get(base)?;
            let load = self.colliders.get(load)?;
            Some((
                base.user_data as Id,
                load.user_data as Id,
                g((base.position() * point).coords),
            ))
        })
    }

    pub fn impacts(&self) -> impl Iterator<Item = Impact> + '_ {
        self.narrow.contact_pairs().filter_map(|pair| {
            if !pair.has_any_active_contact {
                return None;
            }
            let impulse = pair.total_impulse_magnitude();
            if impulse < 0.1 {
                return None;
            }
            let (manifold, contact) = pair.find_deepest_contact()?;
            let a = &self.colliders[pair.collider1];
            let b = &self.colliders[pair.collider2];
            Some(Impact {
                a: a.user_data as Id,
                b: b.user_data as Id,
                at: g((a.position() * contact.local_p1).coords),
                impulse,
                normal: g(manifold.data.normal),
            })
        })
    }

    pub fn load(&self, id: Id) -> f32 {
        self.links
            .get(&id)
            .and_then(|h| self.joints.get(*h))
            .map_or(0., |j| {
                let m = &j.data;
                let limit = m.limits.iter().map(|l| l.impulse.abs()).sum::<f32>();
                let motor = m.motors.iter().map(|m| m.impulse.abs()).sum::<f32>();
                let steady = (j.impulses.norm() + limit + motor)
                    * self.settings.num_solver_iterations.get() as f32
                    / DT;
                steady.max(*self.shock.get(&id).unwrap_or(&0.))
            })
    }
}
