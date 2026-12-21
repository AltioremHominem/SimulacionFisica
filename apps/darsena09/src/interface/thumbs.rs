use bevy::{
    math::{vec2, vec3},
    prelude::*,
    render::mesh::VertexAttributeValues,
};
use bevy_egui::egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use simulacion::catalog::Entry;
use std::collections::HashMap;

#[derive(Default)]
pub struct Thumbnails(HashMap<Entry, TextureHandle>);
impl Thumbnails {
    pub fn get(&mut self, ctx: &Context, item: Entry) -> &TextureHandle {
        self.0
            .entry(item)
            .or_insert_with(|| ctx.load_texture(item.name(), render(item), TextureOptions::LINEAR))
    }
}

// Rasterización ortográfica con búfer de profundidad solo al abrir cada ficha.
// La geometría y el color proceden directamente de las mallas de juego.
fn render(item: Entry) -> ColorImage {
    const W: usize = 256;
    const H: usize = 174;
    let mut image = ColorImage::new([W, H], Color32::TRANSPARENT);
    let Some(parts) = item.assembly(None) else {
        return image;
    };
    let view = vec3(0.56, 0.56, 1.).normalize();
    let right = Vec3::Y.cross(view).normalize();
    let up = view.cross(right);
    let project = |p: Vec3| vec3(p.dot(right), p.dot(-up), p.dot(view));
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = -low;
    let mut tris = Vec::new();
    let light = vec3(-0.43, 0.86, 0.45).normalize();
    for b in parts.bodies.values() {
        let mesh = crate::geometry::body_mesh(b);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            continue;
        };
        for (i, tri) in positions.as_chunks::<3>().0.iter().enumerate() {
            let n = b.pose.rot * Vec3::from_array(normals[3 * i]);
            if n.dot(view) < -0.12 {
                continue;
            }
            let [r, g, blue, _] = colors[3 * i];
            let k = 0.46 + 0.8 * light.dot(n).max(0.);
            let shade = |v: f32| ((v * k).powf(1. / 2.2) * 255.) as u8;
            let color = Color32::from_rgb(shade(r), shade(g), shade(blue));
            let pts = [0, 1, 2].map(|j| project(b.pose.transform(Vec3::from_array(tri[j]))));
            for pt in pts {
                low = low.min(pt);
                high = high.max(pt);
            }
            tris.push((pts, color));
        }
    }
    for l in parts.links.values() {
        use simulacion::construction::LinkKind;
        if !matches!(l.kind, LinkKind::Spring | LinkKind::Rope) {
            continue;
        }
        let (from, to) = l.anchors(&parts);
        let coil = l.kind == LinkKind::Spring;
        let pt = |i: usize| {
            let t = i as f32 / 72.;
            let wave = t * std::f32::consts::TAU * 7.;
            let offset = if coil {
                vec3(wave.cos(), 0., wave.sin()) * 0.15
            } else {
                Vec3::ZERO
            };
            project(from.lerp(to, t) + offset)
        };
        let color = if coil {
            Color32::from_rgb(255, 186, 65)
        } else {
            Color32::from_gray(188)
        };
        for i in 0..72 {
            let a = pt(i);
            let b = pt(i + 1);
            let d = vec3(b.y - a.y, a.x - b.x, 0.).normalize_or_zero() * 0.038;
            tris.push(([a - d, a + d, b + d], color));
            tris.push(([a - d, b - d, b + d], color));
        }
    }
    let extent = high - low;
    let size = vec2(W as f32, H as f32);
    let scale = 0.92 * (size / extent.truncate()).min_element();
    let center = (low + high) * 0.5;
    let mut depth = vec![f32::NEG_INFINITY; W * H];
    for (pts, color) in tris {
        let [a, b, c] = pts.map(|p| (p - center) * scale + (size * 0.5).extend(0.));
        let start = a.min(b).min(c).floor().max(Vec3::ZERO);
        let end = a.max(b).max(c).ceil().min(size.extend(0.));
        let (ab, ac) = ((b - a).truncate(), (c - a).truncate());
        let det = ab.perp_dot(ac);
        if det.abs() < 1e-5 {
            continue;
        }
        for y in start.y as usize..end.y as usize {
            for x in start.x as usize..end.x as usize {
                let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let u = d.perp_dot(ac) / det;
                let v = ab.perp_dot(d) / det;
                if u >= 0. && v >= 0. && u + v <= 1. {
                    let z = a.z + (b.z - a.z) * u + (c.z - a.z) * v;
                    let index = y * W + x;
                    if z > depth[index] {
                        depth[index] = z;
                        image.pixels[index] = color;
                    }
                }
            }
        }
    }
    image
}
