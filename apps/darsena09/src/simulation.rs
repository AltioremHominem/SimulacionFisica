use crate::{
    DT, Id,
    construction::Assembly,
    destruction,
    maps::{self, Map, Site, Trials},
    materials::Material,
    mechanisms,
    model::{Kind, Pose},
    physics::{Hit, Impact, Physics},
    player::{MoveInput, Player},
    tools::Grip,
};
use bevy::math::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OBJECTS: usize = 1500;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub map: Map,
    pub player: Player,
    pub parts: Assembly,
    pub trials: Trials,
    pub gravity: f32,
    pub rate: f32,
    pub limit: usize,
    pub elapsed: f32,
}

impl Scene {
    pub fn new(map: Map) -> Self {
        let (parts, trials) = maps::populate(map);
        Self {
            map,
            player: map.spawn(),
            parts,
            trials,
            gravity: map.gravity(),
            rate: 1.,
            limit: 600,
            elapsed: 0.,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Contact {
        impact: Impact,
        mat: Material,
        mass: f32,
    },
    Break {
        pos: Vec3,
        mat: Material,
    },
    FuseTick(Vec3),
    Explosion(Vec3),
    Snap(Vec3),
    Completed(usize),
    Rescue(usize),
    Recovery(usize),
}

pub struct Simulation {
    pub scene: Scene,
    pub site: Site,
    pub physics: Physics,
    pub previous: BTreeMap<Id, Pose>,
    pub previous_eye: Vec3,
    pub grip: Option<Grip>,
    pub events: Vec<Event>,
    pub external: BTreeMap<Id, Vec3>,
    pub cargo_mass: f32,
    pub recoveries: usize,
}

fn scene_physics(scene: &Scene, site: &Site) -> Physics {
    let mut physics = Physics::new(&scene.parts, site.fixtures.iter());
    physics.world.set_gravity(Vec3::NEG_Y * scene.gravity);
    physics
}

impl Simulation {
    pub fn new(scene: Scene) -> Self {
        let site = Site::new(scene.map);
        let physics = scene_physics(&scene, &site);
        let previous_eye = scene.player.eye();
        Self {
            scene,
            site,
            physics,
            previous: BTreeMap::new(),
            previous_eye,
            grip: None,
            events: Vec::new(),
            external: BTreeMap::new(),
            cargo_mass: 0.,
            recoveries: 0,
        }
    }

    pub fn rebuild(&mut self) {
        self.physics = scene_physics(&self.scene, &self.site);
        self.previous.clear();
        self.external.clear();
        self.grip = None;
    }

    pub fn hit(&self) -> Option<Hit> {
        self.physics.world.ray(
            self.scene.player.eye(),
            self.scene.player.dir(),
            60.,
            false,
            |_| true,
        )
    }

    pub fn activate(&mut self, id: Id) -> Option<bool> {
        mechanisms::activate(&mut self.scene.parts, &mut self.physics, id)
    }

    pub fn freeze(&mut self, id: Id, frozen: bool) {
        if let Some(b) = self.scene.parts.bodies.get_mut(&id) {
            b.frozen = frozen;
            b.vel = Vec3::ZERO;
            b.spin = Vec3::ZERO;
            self.physics.world.freeze(id, frozen);
            if self.grip.as_ref().is_some_and(|grip| grip.primary == id) {
                self.grip = None;
            }
        }
    }

    pub fn remove(&mut self, id: Id) {
        self.scene.parts.remove(id);
        self.physics.world.remove(id);
        self.previous.remove(&id);
        self.external.remove(&id);
        if self.grip.as_ref().is_some_and(|grip| grip.primary == id) {
            self.grip = None;
        } else if let Some(grip) = &mut self.grip {
            grip.members.retain(|(member, _)| *member != id);
        }
    }

    pub fn add_assembly(&mut self, kit: &Assembly) -> Vec<Id> {
        let last = self.scene.parts.last;
        let ids = self.scene.parts.merge(kit);
        for &id in &ids {
            self.physics.add(id, &self.scene.parts.bodies[&id]);
        }
        for (&id, l) in self.scene.parts.links.range(last + 1..) {
            self.physics.connect(id, l);
        }
        self.physics.world.refresh();
        ids
    }

    pub fn step(&mut self, input: MoveInput, air_control: f32, grid: f32) {
        self.previous_eye = self.scene.player.eye();
        self.scene
            .player
            .step(input, &mut self.physics, self.scene.gravity, air_control);
        let feet = self.scene.player.feet;
        if self.scene.player.mode.collides()
            && ((self.scene.map != Map::Station && feet.y < -5.) || feet.length() > 400.)
        {
            self.scene.player = self.scene.map.spawn();
            self.previous_eye = self.scene.player.eye();
            self.grip = None;
            self.events.push(Event::Rescue(0));
        }
        self.step_bodies(grid);
    }

    /// Avanza el mundo un paso fijo sin procesar el movimiento del jugador.
    pub fn step_bodies(&mut self, grid: f32) {
        let scene = &mut self.scene;
        scene.elapsed += DT;
        for (&id, b) in &scene.parts.bodies {
            self.previous.insert(id, b.pose);
        }
        mechanisms::signals(
            &mut scene.parts,
            &mut self.physics,
            scene.player.feet + Vec3::Y * 0.75,
        );
        self.external.clear();
        mechanisms::forces(&scene.parts, &mut self.physics, &mut self.external);
        if let Some(grip) = &mut self.grip
            && !grip.pull(
                &scene.parts,
                &mut self.physics,
                &scene.player,
                scene.gravity,
                grid,
            )
        {
            self.grip = None;
        }
        self.physics.step(scene.gravity);
        let n = self.physics.sync(&mut scene.parts);
        if n != 0 {
            self.recoveries += n;
            self.events.push(Event::Recovery(n));
        }
        self.contacts();
        self.break_joints();
        self.retrieve();
        if self.scene.map == Map::Trials {
            let before = self.scene.trials.complete;
            let held = self
                .grip
                .as_ref()
                .map(|g| g.members.iter().map(|(id, _)| *id).collect::<Vec<_>>())
                .unwrap_or_default();
            self.cargo_mass = self.scene.trials.update(
                &self.scene.parts,
                &held,
                self.physics.world.supports(Vec3::Y, 0.5, 0.002),
                DT,
            );
            for (i, &done) in self.scene.trials.complete.iter().enumerate() {
                if !before[i] && done {
                    self.events.push(Event::Completed(i));
                }
            }
        }
    }

    fn contacts(&mut self) {
        let mut fractured = BTreeMap::new();
        let mut drum_impulses = BTreeMap::new();
        for hit in self
            .physics
            .world
            .impacts()
            .filter(|hit| hit.impulse >= 0.1)
        {
            let mut sound = None;
            for id in [hit.a, hit.b] {
                if let Some(b) = self.scene.parts.bodies.get_mut(&id) {
                    if b.kind == Kind::Button && hit.impulse > 0.15 {
                        b.timer = b.power;
                    }
                    let mut blow = hit;
                    if b.kind == Kind::ExplosiveDrum {
                        // Al golpear una pila, varias cajas comparten el impulso del mismo paso.
                        let total = drum_impulses.entry(id).or_insert(0.);
                        *total += hit.impulse;
                        blow.impulse = *total;
                    }
                    if destruction::breaks(b, blow) {
                        if b.kind == Kind::ExplosiveDrum {
                            b.ignite(DT);
                        } else {
                            fractured.entry(id).or_insert(hit);
                        }
                    }
                    if hit.impulse > 1. && hit.impulse / b.mass > 0.85 && sound.is_none() {
                        sound = Some((b.material, b.mass));
                    }
                }
            }
            if let Some((mat, mass)) = sound
                && self.events.len() < 48
            {
                self.events.push(Event::Contact {
                    impact: hit,
                    mat,
                    mass,
                });
            }
        }
        self.advance_fuses(&mut fractured);
        if fractured.is_empty() {
            return;
        }
        for (id, hit) in fractured {
            let b = &self.scene.parts.bodies[&id];
            let slots = self
                .scene
                .limit
                .saturating_sub(self.scene.parts.bodies.len())
                + 1;
            let pieces = destruction::fragments(b, id, hit, slots);
            if b.kind == Kind::ExplosiveDrum {
                self.events.push(Event::Explosion(b.pose.pos));
            } else {
                self.events.push(Event::Break {
                    pos: b.pose.pos,
                    mat: b.material,
                });
            }
            if self.scene.trials.panes.contains(&id) {
                self.scene.trials.broken += 1;
            }
            self.remove(id);
            for piece in pieces {
                let new_id = self.scene.parts.add(piece);
                self.physics.add(new_id, &self.scene.parts.bodies[&new_id]);
            }
        }
        self.physics.world.refresh();
    }

    fn advance_fuses(&mut self, fractured: &mut BTreeMap<Id, Impact>) {
        let mut ready = Vec::new();
        for (&id, b) in &mut self.scene.parts.bodies {
            if !b.burning() {
                continue;
            }
            let before = b.timer;
            b.timer = (before - DT).max(0.);
            let period = if before > 1. { 0.5 } else { 0.2 };
            if b.timer == 0. {
                ready.push(id);
                fractured.insert(
                    id,
                    Impact {
                        a: 0,
                        b: id,
                        at: b.pose.pos,
                        impulse: b.mass * 22.,
                        normal: Vec3::Y,
                    },
                );
            } else if (before / period).floor() > (b.timer / period).floor() {
                self.events.push(Event::FuseTick(b.pose.pos));
            }
        }

        // Resolver la tanda antes de retirar cuerpos mantiene la misma cobertura
        // para todas las ondas y aplaza las reacciones en cadena al siguiente paso.
        for id in ready {
            destruction::blast(
                id,
                &mut self.scene.parts,
                &mut self.scene.player,
                &mut self.physics,
                fractured,
            );
        }
    }

    fn break_joints(&mut self) {
        let a = &mut self.scene.parts;
        let broken: Vec<_> = a
            .links
            .iter()
            .filter_map(|(&id, l)| {
                (l.tune.breaking > 0. && self.physics.load(id) > l.tune.breaking).then_some(id)
            })
            .collect();
        for id in broken {
            let link = a.links.remove(&id).unwrap();
            self.events.push(Event::Snap(link.anchors(a).0));
            self.physics.world.unlink(id);
        }
    }

    fn retrieve(&mut self) {
        let a = &mut self.scene.parts;
        let mut lost = BTreeSet::new();
        for (&id, b) in &a.bodies {
            let below = self.scene.map != Map::Station && b.pose.pos.y < -16.;
            if !lost.contains(&id) && (below || b.pose.pos.length() > 420.) {
                lost.extend(a.connected(id));
            }
        }
        if lost.is_empty() {
            return;
        }
        let mut count = 0;
        while let Some(id) = lost.pop_first() {
            let ids = a.connected(id);
            let (low, high) = a.subset(&ids).bounds();
            let center = (low + high) * 0.5;
            let to = Vec3::new(
                -6. + ((id % 5) as f32) * 3.,
                3. + (high.y - low.y) * 0.5,
                if self.scene.map == Map::Station {
                    14.
                } else {
                    18.
                },
            );
            for key in ids {
                lost.remove(&key);
                let b = a.bodies.get_mut(&key).unwrap();
                b.pose.pos += to - center;
                b.spin = Vec3::ZERO;
                b.vel = Vec3::ZERO;
                count += 1;
            }
        }
        self.events.push(Event::Rescue(count));
        self.rebuild();
    }
}
