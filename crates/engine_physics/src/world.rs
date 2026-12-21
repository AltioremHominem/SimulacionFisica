use crate::{
    Body, Id, Joint, JointKind, Motion, MotionOptions, Pose, Shape, SimulationConfig, Solid,
};
use glam::{Quat, Vec3};
use rapier3d::{na, prelude::*};
use std::collections::BTreeMap;

fn v(x: Vec3) -> Vector<f32> {
    vector![x.x, x.y, x.z]
}

fn g(x: Vector<f32>) -> Vec3 {
    Vec3::new(x.x, x.y, x.z)
}

fn iso(p: Pose) -> Isometry<f32> {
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

fn shape(body: &Body) -> SharedShape {
    let solids = &body.solids;
    if solids.len() == 1 && solids[0].offset == Pose::default() {
        return solid_shape(&solids[0]);
    }
    SharedShape::compound(
        solids
            .iter()
            .map(|s| (iso(s.offset), solid_shape(s)))
            .collect(),
    )
}

fn joint(link: &Joint) -> GenericJoint {
    use JointAxesMask as Mask;
    use JointKind::*;

    let mut j = match link.kind {
        Weld => GenericJoint::new(Mask::LOCKED_FIXED_AXES),
        Hinge => GenericJoint::new(Mask::LOCKED_REVOLUTE_AXES),
        Slider => GenericJoint::new(Mask::LOCKED_PRISMATIC_AXES),
        Ball => GenericJoint::new(Mask::LOCKED_SPHERICAL_AXES),
        Spring { stiffness, damping } => SpringJoint::new(link.length, stiffness, damping).data,
        Rope => RopeJoint::new(link.length).data,
        Distance => {
            let mut j = RopeJoint::new(link.length).data;
            j.set_limits(JointAxis::LinX, [link.length, link.length]);
            j
        }
    };
    j.set_local_frame1(iso(link.local_a))
        .set_local_frame2(iso(link.local_b));
    j.set_contacts_enabled(link.contacts);
    let axis = if link.kind == Slider {
        JointAxis::LinX
    } else {
        JointAxis::AngX
    };
    if let Some(limits) = link.limits {
        j.set_limits(axis, limits);
    }
    if let Some(motor) = &link.motor {
        j.set_motor_velocity(axis, motor.speed, motor.damping)
            .set_motor_max_force(axis, motor.max_force);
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

/// Mundo de cuerpos rígidos. Las operaciones por identificador de cuerpo
/// requieren un cuerpo ya insertado. Usa [Self::contains] si puede haberse retirado.
pub struct World {
    bodies: RigidBodySet,
    colliders: ColliderSet,
    query: QueryPipeline,
    joints: ImpulseJointSet,
    handles: BTreeMap<Id, RigidBodyHandle>,
    links: BTreeMap<Id, ImpulseJointHandle>,
    config: SimulationConfig,
    pipeline: PhysicsPipeline,
    settings: IntegrationParameters,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
}

impl World {
    /// Rechaza intervalos no positivos o no finitos y gravedades no finitas.
    pub fn new(config: SimulationConfig) -> Result<Self, &'static str> {
        if !config.gravity.is_finite()
            || !config.dt.is_finite()
            || config.dt <= 0.
            || !config.dt.recip().is_finite()
        {
            return Err("Paso temporal o gravedad inválidos");
        }
        Ok(Self {
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            query: QueryPipeline::new(),
            joints: ImpulseJointSet::new(),
            handles: BTreeMap::new(),
            links: BTreeMap::new(),
            config,
            pipeline: PhysicsPipeline::new(),
            settings: IntegrationParameters {
                dt: config.dt,
                max_ccd_substeps: config.max_ccd_substeps,
                num_solver_iterations: config.solver_iterations,
                ..Default::default()
            },
            islands: IslandManager::new(),
            broad: BroadPhaseMultiSap::new(),
            narrow: NarrowPhase::new(),
            multi: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
        })
    }

    pub fn config(&self) -> SimulationConfig {
        self.config
    }

    /// Inserta geometría inmóvil con identificador cero, sin masa ni velocidad.
    pub fn add_fixture(&mut self, fixture: &Body) {
        self.colliders.insert(
            ColliderBuilder::new(shape(fixture))
                .position(iso(fixture.pose))
                .friction(fixture.friction)
                .restitution(fixture.bounce),
        );
    }

    /// Actualiza las consultas espaciales tras editar el mundo sin avanzar el tiempo.
    pub fn refresh(&mut self) {
        self.bodies
            .propagate_modified_body_positions_to_colliders(&mut self.colliders);
        self.query.update(&self.colliders);
    }

    /// Inserta un cuerpo con un identificador único distinto de cero.
    /// Llama a [Self::refresh] antes de consultar rayos sin avanzar un paso.
    pub fn add(&mut self, id: Id, body: &Body) {
        assert!(
            id != 0 && !self.handles.contains_key(&id),
            "Identificador de cuerpo reservado o duplicado"
        );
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

    /// Une dos cuerpos existentes mediante un identificador de unión único.
    pub fn connect(&mut self, id: Id, link: &Joint) {
        assert!(!self.links.contains_key(&id));
        let handle = self.joints.insert(
            self.handles[&link.a],
            self.handles[&link.b],
            joint(link),
            true,
        );
        self.links.insert(id, handle);
    }

    pub fn update_link(&mut self, id: Id, link: &Joint) {
        if let Some(h) = self.links.get(&id)
            && let Some(j) = self.joints.get_mut(*h, true)
        {
            j.data = joint(link);
        }
    }

    pub fn unlink(&mut self, id: Id) {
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

    fn get(&self, id: Id) -> &RigidBody {
        &self.bodies[self.handles[&id]]
    }

    fn get_mut(&mut self, id: Id) -> &mut RigidBody {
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

    pub fn ray(
        &self,
        origin: Vec3,
        dir: Vec3,
        max: f32,
        fixed_only: bool,
        allow: impl Fn(Id) -> bool,
    ) -> Option<Hit> {
        let predicate = |_, c: &Collider| allow(c.user_data as Id);
        let filter = if fixed_only {
            QueryFilter::only_fixed()
        } else {
            QueryFilter::default()
        }
        .predicate(&predicate);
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

    pub fn overlaps(&self, b: &Body, allow: impl Fn(Id) -> bool) -> bool {
        let predicate = |_, c: &Collider| allow(c.user_data as Id);
        let filter = QueryFilter::default().predicate(&predicate);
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

    pub fn set_gravity(&mut self, gravity: Vec3) {
        assert!(gravity.is_finite());
        if self.config.gravity != gravity {
            for (_, rb) in self.bodies.iter_mut().filter(|(_, b)| b.is_dynamic()) {
                rb.wake_up(true);
            }
            self.config.gravity = gravity;
        }
    }

    /// Por unión, velocidad relativa en los ejes lineales bloqueados (m/s)
    /// y suma de masas inversas (1/kg). Omite pares sin movilidad.
    pub fn joint_motion(&self) -> impl Iterator<Item = (Id, f32, f32)> + '_ {
        self.links.iter().filter_map(|(&id, &h)| {
            let j = self.joints.get(h)?;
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
                return None;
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
            Some((id, blocked.norm(), inv))
        })
    }

    /// Avanza exactamente un paso, sin aplicar límites de velocidad externos.
    pub fn step(&mut self) {
        self.pipeline.step(
            &v(self.config.gravity),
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

    /// (base, carga, punto en la base). El id 0 representa el escenario.
    /// A diferencia de los impactos, el apoyo persiste cuando la pila duerme.
    /// `up` es la dirección unitaria de apoyo, `max_gap` se expresa en metros.
    pub fn supports(
        &self,
        up: Vec3,
        min_cosine: f32,
        max_gap: f32,
    ) -> impl Iterator<Item = (Id, Id, Vec3)> + '_ {
        self.narrow.contact_pairs().filter_map(move |pair| {
            if !pair.has_any_active_contact {
                return None;
            }
            let (manifold, contact) = pair.find_deepest_contact()?;
            let y = g(manifold.data.normal).dot(up);
            if y.abs() < min_cosine || contact.dist > max_gap {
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

            let (manifold, contact) = pair.find_deepest_contact()?;
            let a = self.colliders.get(pair.collider1)?;
            let b = self.colliders.get(pair.collider2)?;
            Some(Impact {
                a: a.user_data as Id,
                b: b.user_data as Id,
                at: g((a.position() * contact.local_p1).coords),
                impulse,
                normal: g(manifold.data.normal),
            })
        })
    }

    /// Norma de los impulsos de restricción y magnitudes de límites y motores
    /// en el último subpaso. Pueden mezclar componentes lineales y angulares.
    pub fn joint_impulses(&self, id: Id) -> Option<(f32, f32, f32)> {
        let j = self.joints.get(*self.links.get(&id)?)?;
        let limit = j.data.limits.iter().map(|l| l.impulse.abs()).sum();
        let motor = j.data.motors.iter().map(|m| m.impulse.abs()).sum();
        Some((j.impulses.norm(), limit, motor))
    }

    pub fn contains(&self, id: Id) -> bool {
        self.handles.contains_key(&id)
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    pub fn link_count(&self) -> usize {
        self.links.len()
    }

    pub fn collider_count(&self) -> usize {
        self.colliders.len()
    }

    pub fn active_count(&self) -> usize {
        self.bodies
            .iter()
            .filter(|(_, b)| b.is_dynamic() && !b.is_sleeping())
            .count()
    }

    pub fn disable_sleep(&mut self) {
        for (_, rb) in self.bodies.iter_mut() {
            *rb.activation_mut() = RigidBodyActivation::cannot_sleep();
        }
    }

    pub fn is_sleeping(&self, id: Id) -> bool {
        self.get(id).is_sleeping()
    }

    pub fn is_dynamic(&self, id: Id) -> bool {
        self.get(id).is_dynamic()
    }

    pub fn mass(&self, id: Id) -> f32 {
        self.get(id).mass()
    }

    pub fn center_of_mass(&self, id: Id) -> Vec3 {
        g(self.get(id).center_of_mass().coords)
    }

    pub fn pose(&self, id: Id) -> Pose {
        pose(self.get(id).position())
    }

    pub fn velocity(&self, id: Id) -> Vec3 {
        g(*self.get(id).linvel())
    }

    pub fn angular_velocity(&self, id: Id) -> Vec3 {
        g(*self.get(id).angvel())
    }

    pub fn set_pose(&mut self, id: Id, p: Pose) {
        self.get_mut(id).set_position(iso(p), true);
    }

    pub fn set_velocity(&mut self, id: Id, velocity: Vec3) {
        self.get_mut(id).set_linvel(v(velocity), true);
    }

    pub fn set_angular_velocity(&mut self, id: Id, spin: Vec3) {
        self.get_mut(id).set_angvel(v(spin), true);
    }

    /// Impulso lineal en N·s aplicado en el centro de masa.
    pub fn apply_impulse(&mut self, id: Id, impulse: Vec3) {
        self.get_mut(id).apply_impulse(v(impulse), true);
    }

    /// Impulso angular en N·m·s.
    pub fn apply_torque_impulse(&mut self, id: Id, impulse: Vec3) {
        self.get_mut(id).apply_torque_impulse(v(impulse), true);
    }

    pub fn torque_for_acceleration(&self, id: Id, angular: Vec3) -> Vec3 {
        g(self.get(id).mass_properties().effective_angular_inertia() * v(angular))
    }

    pub fn capsule_clear(&self, c: crate::Capsule) -> bool {
        self.query
            .intersection_with_shape(
                &self.bodies,
                &self.colliders,
                &iso(Pose::at(c.center)),
                &c.shape(),
                QueryFilter::default(),
            )
            .is_none()
    }

    /// Desplaza una cápsula cinemática y transmite impulsos a los cuerpos en contacto.
    pub fn move_capsule(
        &mut self,
        c: crate::Capsule,
        delta: Vec3,
        options: MotionOptions,
    ) -> Motion {
        use rapier3d::control::{
            CharacterAutostep, CharacterLength::Absolute, KinematicCharacterController,
        };
        let shape = c.shape();
        let sliding = KinematicCharacterController {
            offset: Absolute(options.offset),
            autostep: options.autostep.map(|(height, width)| CharacterAutostep {
                max_height: Absolute(height),
                min_width: Absolute(width),
                include_dynamic_bodies: false,
            }),
            snap_to_ground: options.snap_to_ground.map(Absolute),
            ..Default::default()
        };
        let mut hits = Vec::new();
        let movement = sliding.move_shape(
            self.config.dt,
            &self.bodies,
            &self.colliders,
            &self.query,
            &shape,
            &iso(Pose::at(c.center)),
            v(delta),
            QueryFilter::default(),
            |hit| hits.push(hit),
        );
        if !hits.is_empty() {
            sliding.solve_character_collision_impulses(
                self.config.dt,
                &mut self.bodies,
                &self.colliders,
                &self.query,
                &shape,
                options.mass,
                &hits,
                QueryFilter::default(),
            );
        }
        Motion {
            delta: g(movement.translation),
            grounded: movement.grounded,
            normals: hits.into_iter().map(|h| g(*h.hit.normal1)).collect(),
        }
    }
}

impl crate::Capsule {
    fn shape(self) -> Capsule {
        Capsule::new_y(self.height * 0.5 - self.radius, self.radius)
    }

    pub fn intersects(self, body: &Body) -> bool {
        rapier3d::parry::query::intersection_test(
            &iso(Pose::at(self.center)),
            &self.shape(),
            &iso(body.pose),
            shape(body).as_ref(),
        )
        .unwrap_or(true)
    }
}
