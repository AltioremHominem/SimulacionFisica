//! Archivos JSON versionados. Se valida el documento completo antes de modificar la escena.
use crate::{
    construction::{Assembly, LinkKind},
    settings::{Action, Settings},
    simulation::{MAX_OBJECTS, Scene},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const VERSION: u32 = 1;
pub const DIR: &str = "partidas";
const MAX_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Document<T> {
    darsena: u32,
    tipo: String,
    datos: T,
}

pub trait Persist: Serialize + DeserializeOwned {
    const KIND: &'static str;

    fn validate(&self) -> Result<(), String>;
}

fn check(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.into()) }
}

impl Persist for Assembly {
    const KIND: &'static str = "conjunto";

    fn validate(&self) -> Result<(), String> {
        check(
            self.bodies.len() <= MAX_OBJECTS && self.links.len() <= MAX_OBJECTS * 4,
            "Conjunto demasiado grande",
        )?;
        check(self.last < u64::MAX / 2, "Identificador agotado")?;
        for (&id, b) in &self.bodies {
            check(id > 0 && id <= self.last, "Identificador de pieza inválido")?;
            check(
                b.pose.valid()
                    && b.pose.pos.length() < 1000.
                    && b.vel.length() < 100.
                    && b.spin.length() < 80.,
                "Transformación o velocidad inválida",
            )?;
            let mut candidate = b.clone();
            candidate.normalize_size();
            check(
                b.size.is_finite() && candidate.size == b.size,
                "Dimensiones inválidas",
            )?;
            check(
                (0.1..=5000.).contains(&b.mass)
                    && (0.0..=3.).contains(&b.friction)
                    && (0.0..=1.).contains(&b.bounce)
                    && (0.0..=1000.).contains(&b.strength)
                    && (0.01..=20000.).contains(&b.power)
                    && (0.0..=20000.).contains(&b.timer),
                "Propiedades físicas fuera de rango",
            )?;
        }
        for (&id, l) in &self.links {
            check(
                id > 0
                    && id <= self.last
                    && !self.bodies.contains_key(&id)
                    && l.a != l.b
                    && self.bodies.contains_key(&l.a)
                    && self.bodies.contains_key(&l.b),
                "Unión con extremos inválidos",
            )?;
            check(
                l.local_a.valid()
                    && l.local_b.valid()
                    && l.local_a.pos.length() <= 1000.
                    && l.local_b.pos.length() <= 1000.,
                "Anclaje inválido",
            )?;
            if l.kind == LinkKind::Signal {
                check(
                    self.bodies[&l.a].kind.is_input() && !self.bodies[&l.b].kind.is_input(),
                    "Señal sin origen o destino válido",
                )?;
            }
            let t = &l.tune;
            check(
                (0.01..=1000.).contains(&l.length)
                    && t.speed.abs() <= 100.
                    && (0.0..=1e6).contains(&t.torque)
                    && (0.0..=5000.).contains(&t.damping)
                    && (0.0..=1e6).contains(&t.stiffness)
                    && (0.0..=200.).contains(&t.limit)
                    && (0.0..=1e8).contains(&t.breaking),
                "Ajuste de unión fuera de rango",
            )?;
        }
        Ok(())
    }
}

impl Persist for Scene {
    const KIND: &'static str = "escena";

    fn validate(&self) -> Result<(), String> {
        self.parts.validate()?;
        check(
            (1..=MAX_OBJECTS).contains(&self.limit)
                && self.parts.bodies.len() <= self.limit
                && self.parts.links.len() <= 4 * self.limit,
            "El mundo excede sus límites",
        )?;
        check(
            (-30.0..=60.).contains(&self.gravity)
                && (0.05..=2.).contains(&self.rate)
                && self.elapsed.is_finite()
                && self.elapsed >= 0.,
            "Tiempo o gravedad inválidos",
        )?;
        check(self.player.valid(), "Estado de jugador inválido")?;
        check(
            self.trials.broken <= 3
                && self.trials.panes.len() <= 3
                && self.trials.stable.iter().all(|t| t.is_finite() && *t >= 0.),
            "Estado de retos inválido",
        )
    }
}

impl Persist for Settings {
    const KIND: &'static str = "opciones";

    fn validate(&self) -> Result<(), String> {
        check(
            (0.0002..=0.02).contains(&self.sensitivity)
                && (45.0..=110.).contains(&self.fov)
                && (0.0..=20.).contains(&self.air)
                && (0.0..=1.).contains(&self.volume)
                && (0.0..=1.).contains(&self.motion)
                && (0.7..=2.).contains(&self.ui_scale)
                && self.recent.len() <= 12
                && self.favorites.len() <= 64,
            "Opciones inválidas",
        )?;
        let mut set = std::collections::HashSet::new();
        for &action in Action::ALL {
            check(set.insert(self.key(action)), "Teclas repetidas")?;
        }
        Ok(())
    }
}

pub fn encode<T: Persist>(value: &T) -> Result<Vec<u8>, String> {
    value.validate()?;
    let encoded = serde_json::to_vec_pretty(&Document {
        darsena: VERSION,
        tipo: T::KIND.to_owned(),
        datos: value,
    })
    .map_err(|e| e.to_string())?;
    check(
        encoded.len() as u64 <= MAX_BYTES,
        "Archivo demasiado grande",
    )?;
    Ok(encoded)
}

pub fn decode<T: Persist>(bytes: &[u8]) -> Result<T, String> {
    check(bytes.len() as u64 <= MAX_BYTES, "Archivo demasiado grande")?;
    let doc: Document<T> =
        serde_json::from_slice(bytes).map_err(|e| format!("Archivo inválido · {e}"))?;
    check(doc.darsena == VERSION, "Versión de archivo incompatible")?;
    check(doc.tipo == T::KIND, "Tipo de archivo incorrecto")?;
    doc.datos.validate()?;
    Ok(doc.datos)
}

pub fn path<T: Persist>(slot: usize) -> PathBuf {
    Path::new(DIR).join(format!("{}-{}.json", T::KIND, slot))
}

pub fn backup(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

pub fn load<T: Persist>(path: &Path) -> Result<T, String> {
    let mut data = Vec::new();
    let file = File::open(path).map_err(|e| format!("{} · {e}", path.display()))?;
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    decode(&data)
}

pub fn save<T: Persist>(path: &Path, value: &T) -> Result<(), String> {
    let data = encode(value)?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(&data)?;
        file.sync_all()?;
        if path.exists() && load::<T>(path).is_ok() {
            let old = temp.with_extension("bak.tmp");
            fs::hard_link(path, &old)?;
            if let Err(e) = fs::rename(&old, backup(path)) {
                let _ = fs::remove_file(&old);
                return Err(e);
            }
        }
        fs::rename(&temp, path)?;
        File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| e.to_string())
}
