use crate::{
    Id,
    construction::Assembly,
    model::{Body, Kind},
    physics::{Impact, Physics, g, v},
    player::Player,
};
use bevy::math::Vec3;
use rapier3d::prelude::QueryFilter;
use std::collections::BTreeMap;

const BLAST_RADIUS: f32 = 6.;
const CHAIN_RADIUS: f32 = 3.6;

pub fn breaks(body: &Body, impact: Impact) -> bool {
    body.strength > 0. && body.kind != Kind::Shard && impact.impulse / body.mass > body.strength
}

fn exposure(physics: &Physics, source: Id, target: Option<Id>, origin: Vec3, delta: Vec3) -> f32 {
    let distance = delta.length();
    if distance >= BLAST_RADIUS {
        return 0.;
    }
    let other = |_, c: &rapier3d::prelude::Collider| c.user_data as Id != source;
    let filter = QueryFilter::only_fixed().predicate(&other);
    if let Some(hit) = physics.ray(origin, delta, distance, filter)
        && Some(hit.id) != target
    {
        return 0.;
    }
    (1. - distance / BLAST_RADIUS).powi(2)
}

/// Onda de juego con alcance limitado. Los obstáculos fijos dan cobertura
/// y los cuerpos móviles reciben un impulso que disminuye con la distancia.
pub(crate) fn blast(
    source: Id,
    parts: &mut Assembly,
    player: &mut Player,
    physics: &mut Physics,
    fractured: &mut BTreeMap<Id, Impact>,
) {
    let origin = parts.bodies[&source].pose.pos;

    for (&id, body) in &mut parts.bodies {
        if fractured.contains_key(&id) {
            continue;
        }
        let delta = body.pose.pos - origin;
        let factor = exposure(physics, source, Some(id), origin, delta);
        if factor == 0. {
            continue;
        }
        let direction = (delta.normalize_or_zero() + Vec3::Y * 0.35).normalize_or_zero();
        let impulse = 540. * factor;
        let hit = Impact {
            a: source,
            b: id,
            at: origin,
            impulse,
            normal: direction,
        };
        if body.kind == Kind::ExplosiveDrum {
            let distance = delta.length();
            if distance <= CHAIN_RADIUS {
                body.ignite(0.12 + 0.04 * distance);
            }
        } else if breaks(body, hit) {
            fractured.insert(id, hit);
        }

        if !body.frozen {
            let rb = physics.get_mut(id);
            let dv = direction * (impulse / body.mass).min(26.);
            let next = (body.vel + dv).clamp_length_max(75.);
            rb.apply_impulse(v((next - body.vel) * body.mass), true);
            body.vel = g(*rb.linvel());
        }
    }

    if player.mode.collides() {
        let delta = player.feet + Vec3::Y * player.height() * 0.5 - origin;
        let factor = exposure(physics, source, None, origin, delta);
        if factor > 0. {
            let push = delta.normalize_or_zero() * 11. + Vec3::Y * 4.;
            player.vel = (player.vel + push * factor).clamp_length_max(30.);
            player.grounded = false;
        }
    }
}

/// Partición ortogonal en los dos ejes más largos. La suma de masas se conserva.
/// Una escena al límite mantiene al menos un resto físico por pieza.
pub fn fragments(b: &Body, id: Id, impact: Impact, slots: usize) -> Vec<Body> {
    let mut axes = [0, 1, 2];
    axes.sort_by(|&a, &c| b.size[c].total_cmp(&b.size[a]));
    let mut dims = Vec3::ONE;
    for i in axes.into_iter().take(2) {
        if b.size[i] >= 0.14
            && dims.element_product() * 2. <= slots as f32
            && b.mass / (dims.element_product() * 2.) >= 0.1
        {
            dims[i] = 2.;
        }
    }
    let mut pieces = Vec::new();
    let size = b.size / dims;
    let scale = if b.kind == Kind::ExplosiveDrum {
        0.5
    } else {
        0.94
    };
    let difference = (impact.impulse / b.mass).min(22.);
    let normal = if impact.a == id {
        -impact.normal
    } else {
        impact.normal
    };
    for x in 0..dims.x as i32 {
        for y in 0..dims.y as i32 {
            for z in 0..dims.z as i32 {
                let offset = (Vec3::new(x as f32, y as f32, z as f32) + 0.5 - dims * 0.5) * size;
                let world = b.pose.transform(offset);
                let mut chunk = Body::new(Kind::Shard, world)
                    .sized(size * scale)
                    .painted(b.color)
                    .rotated(b.pose.rot);
                chunk.apply_material(b.material);
                chunk.mass = b.mass / dims.element_product();
                chunk.strength = 0.;
                let scatter = (world - impact.at).normalize_or_zero();
                chunk.vel = (b.vel * 0.72
                    + b.spin.cross(world - b.pose.pos)
                    + (normal * 0.2 + scatter * 0.14) * difference)
                    .clamp_length_max(45.);
                chunk.spin = (b.spin + scatter.cross(normal) * difference).clamp_length_max(23.);
                pieces.push(chunk);
            }
        }
    }
    pieces
}
