use crate::{
    DT, Id,
    construction::{Assembly, LinkKind},
    model::Kind,
    physics::{Physics, v},
};
use bevy::math::Vec3;
use std::collections::BTreeMap;

fn output(b: &crate::model::Body) -> bool {
    match b.kind {
        Kind::Timer => b.enabled && b.timer < b.power * 0.5,
        _ => b.enabled,
    }
}

/// Una señal se propaga en el mismo paso. Varias entradas equivalen a una compuerta O.
pub fn signals(a: &mut Assembly, p: &mut Physics, player: Vec3) {
    let sensors: Vec<_> = a
        .bodies
        .iter()
        .filter_map(|(&id, b)| {
            if b.kind != Kind::Sensor {
                return None;
            }
            let radius = b.power;
            let active = b.pose.pos.distance(player) <= radius
                || a.bodies.iter().any(|(&other, x)| {
                    other != id
                        && !x.frozen
                        && !x.kind.is_device()
                        && b.pose.pos.distance(x.pose.pos) <= radius
                });
            Some((id, active))
        })
        .collect();
    for (id, value) in sensors {
        a.bodies.get_mut(&id).unwrap().enabled = value;
    }
    for b in a.bodies.values_mut() {
        match b.kind {
            Kind::Timer if b.enabled => b.timer = (b.timer + DT) % b.power.max(0.1),
            Kind::Button => {
                b.timer = (b.timer - DT).max(0.);
                b.enabled = b.timer > 0.;
            }
            _ => {}
        }
    }
    let mut targets = BTreeMap::new();
    for link in a.links.values().filter(|l| l.kind == LinkKind::Signal) {
        let on = output(&a.bodies[&link.a]);
        *targets.entry(link.b).or_insert(false) |= on;
    }
    for (&id, &on) in &targets {
        let b = a.bodies.get_mut(&id).unwrap();
        if b.kind == Kind::ExplosiveDrum {
            if on {
                b.ignite(b.power);
            }
        } else {
            b.enabled = on;
        }
    }
    for (&id, link) in &mut a.links {
        if !link.tune.motor || !link.kind.can_drive() {
            continue;
        }
        if let Some(on) = targets.get(&link.a).or_else(|| targets.get(&link.b))
            && link.active != *on
        {
            link.active = *on;
            p.update_link(id, link);
        }
    }
}

pub fn activate(a: &mut Assembly, p: &mut Physics, id: Id) -> Option<bool> {
    let b = a.bodies.get_mut(&id)?;
    if b.kind == Kind::ExplosiveDrum {
        b.ignite(b.power);
        return Some(true);
    }
    let input = b.kind.is_input();
    let group = a.connected(id);
    let switch = if input {
        Some(id)
    } else {
        group.iter().copied().find(|i| a.bodies[i].kind.is_input())
    };
    if let Some(sw) = switch {
        let b = a.bodies.get_mut(&sw)?;
        match b.kind {
            Kind::Sensor => return None,
            Kind::Button => {
                b.timer = b.power;
                b.enabled = true;
            }
            _ => {
                b.enabled = !b.enabled;
                b.timer = 0.;
            }
        }
        return Some(b.enabled);
    }
    let mut status = None;
    for (&key, l) in &mut a.links {
        if l.kind.can_drive() && l.tune.motor && group.contains(&l.a) {
            let on = *status.get_or_insert(!l.active);
            l.active = on;
            p.update_link(key, l);
        }
    }
    for i in group {
        let b = a.bodies.get_mut(&i).unwrap();
        if b.kind.is_device() && b.kind != Kind::ExplosiveDrum {
            let on = *status.get_or_insert(!b.enabled);
            b.enabled = on;
        }
    }
    status
}

pub fn forces(a: &Assembly, p: &mut Physics, external: &mut BTreeMap<Id, Vec3>) {
    let mut fields = Vec::new();
    for (&id, b) in &a.bodies {
        if b.enabled && b.kind == Kind::Magnet {
            fields.push((id, b.pose.pos, b.power));
        }
        if b.frozen {
            continue;
        }
        if b.kind == Kind::Thruster && b.enabled {
            external.insert(id, b.pose.rot * Vec3::Y * b.power);
        }
        if b.kind == Kind::Motor
            && b.enabled
            && !a
                .links
                .values()
                .any(|l| l.tune.motor && (l.a == id || l.b == id))
        {
            let axis = b.pose.rot * Vec3::Y;
            let torque = (b.power - b.spin.dot(axis)).clamp(-16., 16.) * 12.;
            p.get_mut(id)
                .apply_torque_impulse(v(axis * torque * DT), true);
        }
        if b.kind == Kind::Wing {
            let normal = b.pose.rot * Vec3::Y;
            let speed = b.vel.length();
            let normal_speed = b.vel.dot(normal);
            let pressure = -normal_speed * speed * 1.35 * b.size.x * b.size.z;
            let drag = -b.vel * (speed * 0.024 * b.size.x);
            external.insert(
                id,
                (normal * pressure + drag).clamp_length_max(80. * b.mass),
            );
        }
    }
    for (source, pos, power) in fields {
        for (&id, b) in &a.bodies {
            if id == source || b.frozen {
                continue;
            }
            let d = pos - b.pose.pos;
            let r = d.length();
            if (0.35..7.).contains(&r) {
                *external.entry(id).or_default() += d / r * power * b.mass * (1. - r / 7.);
            }
        }
    }
    for (&id, &f) in external.iter() {
        if f.length_squared() > 0.0001 {
            p.get_mut(id)
                .apply_impulse(v(f.clamp_length_max(180. * a.bodies[&id].mass) * DT), true);
        }
    }
}
