use crate::{
    Id,
    model::{Body, Kind},
    physics::Impact,
};
use bevy::math::Vec3;

pub fn breaks(body: &Body, impact: Impact) -> bool {
    body.strength > 0. && body.kind != Kind::Shard && impact.impulse / body.mass > body.strength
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
                    .sized(size * 0.94)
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
