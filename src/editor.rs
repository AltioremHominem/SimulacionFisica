use crate::{
    Id,
    catalog::Entry,
    construction::{Assembly, LinkKind, Tuning},
    maps::Map,
    model::{Body, Kind, Pose},
    physics::{Hit, iso, shape},
    simulation::{Scene, Simulation},
};
use bevy::math::{Quat, Vec3};
use rapier3d::{
    parry::query::intersection_test,
    prelude::{Capsule, QueryFilter},
};
use std::collections::{BTreeSet, VecDeque};

const UNDO_DEPTH: usize = 40;

pub type EditResult<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Surface,
    X,
    Y,
    Z,
}

impl Axis {
    pub fn direction(self, normal: Vec3) -> Vec3 {
        match self {
            Self::Surface => normal,
            Self::X => Vec3::X,
            Self::Y => Vec3::Y,
            Self::Z => Vec3::Z,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Surface => "Cara",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }

    pub const ALL: [Self; 4] = [Self::Surface, Self::X, Self::Y, Self::Z];
}

pub struct Anchor {
    pub id: Id,
    pub local: Vec3,
    pub normal: Vec3,
}

pub struct Preview {
    pub parts: Assembly,
    pub blocked: Option<&'static str>,
}

pub struct Editor {
    pub selected: BTreeSet<Id>,
    pub anchor: Option<Anchor>,
    pub joint: LinkKind,
    pub axis: Axis,
    pub tuning: Tuning,
    pub grid: f32,
    pub align: bool,
    pub fixed: bool,
    pub rotation: Quat,
    pub range: f32,
    pub entry: Entry,
    pub clipboard: Option<Assembly>,
    pub preview: Option<Preview>,
    undo: VecDeque<Scene>,
    redo: Vec<Scene>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            selected: BTreeSet::new(),
            anchor: None,
            joint: LinkKind::Weld,
            axis: Axis::Surface,
            tuning: Tuning::default(),
            grid: 0.,
            align: false,
            fixed: false,
            rotation: Quat::IDENTITY,
            range: 12.,
            entry: Entry::Part(Kind::Crate),
            clipboard: None,
            preview: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }
}

impl Editor {
    pub fn history(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub fn remember(&mut self, scene: &Scene) {
        if self.undo.len() >= UNDO_DEPTH {
            self.undo.pop_front();
        }
        self.undo.push_back(scene.clone());
        self.redo.clear();
    }

    fn restore(&mut self, sim: &mut Simulation, scene: Scene) {
        *sim = Simulation::new(scene);
        self.selected.clear();
        self.anchor = None;
        self.preview = None;
    }

    pub fn replace(&mut self, sim: &mut Simulation, scene: Scene) {
        self.remember(&sim.scene);
        self.restore(sim, scene);
    }

    pub fn reset(&mut self, sim: &mut Simulation, map: Map) {
        self.replace(sim, Scene::new(map));
    }

    pub fn undo(&mut self, sim: &mut Simulation) -> EditResult<()> {
        let scene = self.undo.pop_back().ok_or("Nada que deshacer")?;
        self.redo.push(sim.scene.clone());
        self.restore(sim, scene);
        Ok(())
    }

    pub fn redo(&mut self, sim: &mut Simulation) -> EditResult<()> {
        let scene = self.redo.pop().ok_or("Nada que rehacer")?;
        self.undo.push_back(sim.scene.clone());
        self.restore(sim, scene);
        Ok(())
    }

    pub fn refresh(&mut self, sim: &Simulation) {
        self.selected
            .retain(|id| sim.scene.parts.bodies.contains_key(id));
        if let Some(x) = &self.anchor
            && !sim.scene.parts.bodies.contains_key(&x.id)
        {
            self.anchor = None;
        }
    }

    pub fn toggle(&mut self, id: Id) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
    }

    pub fn group(&self, target: Option<Id>) -> BTreeSet<Id> {
        if !self.selected.is_empty() {
            return self.selected.clone();
        }
        target.into_iter().collect()
    }

    pub fn select_connected(&mut self, sim: &Simulation, id: Id) {
        self.selected = sim.scene.parts.connected(id);
    }

    pub fn copy(&mut self, sim: &Simulation, target: Option<Id>) -> EditResult<usize> {
        let ids = if self.selected.is_empty() {
            sim.scene
                .parts
                .connected(target.ok_or("Apunta a una construcción")?)
        } else {
            self.selected.clone()
        };
        let mut copy = sim.scene.parts.subset(&ids);
        if copy.bodies.is_empty() {
            return Err("Selecciona al menos una pieza");
        }
        copy.recenter();
        let count = copy.bodies.len();
        self.clipboard = Some(copy);
        Ok(count)
    }

    pub fn delete(&mut self, sim: &mut Simulation, ids: &BTreeSet<Id>) -> EditResult<usize> {
        if ids.is_empty() {
            return Err("No hay piezas seleccionadas");
        }
        self.remember(&sim.scene);
        for &id in ids {
            sim.remove(id);
        }
        self.refresh(sim);
        sim.physics.refresh();
        Ok(ids.len())
    }

    pub fn freeze(
        &mut self,
        sim: &mut Simulation,
        ids: &BTreeSet<Id>,
        frozen: bool,
    ) -> EditResult<()> {
        if ids.is_empty() {
            return Err("Selecciona una pieza");
        }
        self.remember(&sim.scene);
        for &id in ids {
            sim.freeze(id, frozen);
        }
        sim.grip = None;
        Ok(())
    }

    pub fn aim(&mut self, sim: &Simulation) {
        let Some(mut parts) = self.entry.assembly(self.clipboard.as_ref()) else {
            self.preview = None;
            return;
        };
        let player = &sim.scene.player;
        let hit = sim.hit().filter(|h| h.distance <= self.range);
        let normal = hit.map_or(Vec3::Y, |h| h.normal);
        let align = if self.align {
            Quat::from_rotation_arc(Vec3::Y, normal)
        } else {
            Quat::IDENTITY
        };
        parts.transform(Pose {
            pos: Vec3::ZERO,
            rot: (align * self.rotation).normalize(),
        });
        let mut center = hit.map_or_else(
            || player.eye() + player.dir() * self.range.min(5.5),
            |h| h.point,
        );
        if self.grid > 0. {
            center = (center / self.grid).round() * self.grid;
        }
        if let Some(h) = hit {
            let min = parts
                .bodies
                .values()
                .map(|b| normal.dot(b.pose.pos) - b.support(normal))
                .fold(f32::INFINITY, f32::min);
            center += normal * (0.023 - min - normal.dot(center - h.point));
        }
        parts.transform(Pose::at(center));
        if self.fixed {
            for b in parts.bodies.values_mut() {
                b.frozen = true;
            }
        }
        let blocked = if parts.bodies.len() + sim.scene.parts.bodies.len() > sim.scene.limit {
            Some("Límite de piezas · Ajusta el máximo en Mundo")
        } else if parts
            .bodies
            .values()
            .any(|b| occupied(sim, b, &BTreeSet::new()))
        {
            Some("Sin espacio · Desplaza o gira la pieza")
        } else {
            None
        };
        self.preview = Some(Preview { parts, blocked });
    }

    pub fn place(&mut self, sim: &mut Simulation) -> EditResult<Vec<Id>> {
        self.aim(sim);
        let preview = self.preview.take().ok_or("El portapapeles está vacío")?;
        if let Some(e) = preview.blocked {
            return Err(e);
        }
        self.remember(&sim.scene);
        let ids = sim.add_assembly(&preview.parts);
        Ok(ids)
    }

    pub fn modify(
        &mut self,
        sim: &mut Simulation,
        ids: &BTreeSet<Id>,
        mut edit: impl FnMut(&mut Body),
    ) -> EditResult<()> {
        if ids.is_empty() {
            return Err("Selecciona una pieza");
        }
        let mut modified = sim.scene.parts.subset(ids);
        for (&id, b) in &mut modified.bodies {
            edit(b);
            b.normalize_size();
            let old = &sim.scene.parts.bodies[&id];
            if (b.pose != old.pose || b.size != old.size) && occupied(sim, b, ids) {
                return Err("La modificación ocuparía otro cuerpo");
            }
        }
        self.remember(&sim.scene);
        sim.scene.parts.bodies.extend(modified.bodies);
        sim.rebuild();
        Ok(())
    }

    pub fn move_group(
        &mut self,
        sim: &mut Simulation,
        ids: &BTreeSet<Id>,
        shift: Vec3,
        rot: Quat,
    ) -> EditResult<()> {
        if ids.is_empty() {
            return Err("Selecciona una pieza");
        }
        let (lo, hi) = sim.scene.parts.subset(ids).bounds();
        let center = (lo + hi) * 0.5;
        self.modify(sim, ids, |b| {
            b.pose.pos = center + rot * (b.pose.pos - center) + shift;
            b.pose.rot = (rot * b.pose.rot).normalize();
            b.vel = Vec3::ZERO;
            b.spin = Vec3::ZERO;
        })
    }

    pub fn first(&mut self, sim: &Simulation, hit: Hit) -> EditResult<()> {
        let b = sim
            .scene
            .parts
            .bodies
            .get(&hit.id)
            .ok_or("Elige una pieza del taller")?;
        if self.joint == LinkKind::Signal && !b.kind.is_input() {
            return Err("Empieza por pulsador, interruptor, sensor o temporizador");
        }
        self.anchor = Some(Anchor {
            id: hit.id,
            local: b.pose.inverse().transform(hit.point),
            normal: b.pose.rot.inverse() * hit.normal,
        });
        Ok(())
    }

    pub fn second(&mut self, sim: &mut Simulation, id: Id) -> EditResult<Id> {
        let anchor = self.anchor.as_ref().ok_or("Elige primero la base")?;
        let a = anchor.id;
        if a == id {
            return Err("Elige una segunda pieza diferente");
        }
        let parts = &sim.scene.parts;
        let base = parts.bodies.get(&a).ok_or("Ya no existe la base")?;
        let other = parts.bodies.get(&id).ok_or("Apunta a la segunda pieza")?;
        if parts.links.len() >= sim.scene.limit * 4 {
            return Err("Demasiadas uniones");
        }
        if parts.links.values().any(|l| {
            ((l.a == a && l.b == id) || (l.a == id && l.b == a))
                && (l.kind == LinkKind::Signal) == (self.joint == LinkKind::Signal)
        }) {
            return Err("Estas piezas ya están unidas");
        }
        if self.joint == LinkKind::Signal
            && (other.kind.is_input()
                || !(other.kind.is_device()
                    || parts
                        .links
                        .values()
                        .any(|l| (l.a == id || l.b == id) && l.tune.motor)))
        {
            return Err("El destino debe ser un actuador o una pieza motorizada");
        }
        let axis = self.axis.direction(base.pose.rot * anchor.normal);
        let pivot = match self.joint {
            LinkKind::Axle | LinkKind::Slider => other.pose.pos,
            LinkKind::Weld => (base.pose.pos + other.pose.pos) * 0.5,
            _ => base.pose.transform(anchor.local),
        };
        self.remember(&sim.scene);
        let key = sim
            .scene
            .parts
            .link(a, id, self.joint, pivot, axis, self.tuning.clone());
        sim.physics.connect(key, &sim.scene.parts.links[&key]);
        self.anchor = None;
        Ok(key)
    }

    pub fn unlink(&mut self, sim: &mut Simulation, id: Id) -> EditResult<()> {
        if !sim.scene.parts.links.contains_key(&id) {
            return Err("Sin unión");
        }
        self.remember(&sim.scene);
        sim.scene.parts.links.remove(&id);
        sim.physics.unlink(id);
        Ok(())
    }
}

fn occupied(sim: &Simulation, b: &Body, exclude: &BTreeSet<Id>) -> bool {
    let p = &sim.scene.player;
    if p.mode.collides() {
        let capsule = Capsule::new_y(p.height() * 0.5 - 0.31, 0.31);
        let center = iso(Pose::at(p.feet + Vec3::Y * (p.height() * 0.5)));
        if intersection_test(&center, &capsule, &iso(b.pose), shape(b).as_ref()).unwrap_or(true) {
            return true;
        }
    }
    sim.physics.overlaps(
        b,
        QueryFilter::default().predicate(&|_, c| !exclude.contains(&(c.user_data as Id))),
    )
}
