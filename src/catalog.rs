use crate::{
    construction::Assembly,
    kits::Kit,
    model::{Body, Kind},
};
use bevy::math::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Entry {
    Part(Kind),
    Prefab(Kit),
    Clipboard,
}

pub const CATEGORIES: [&str; 8] = [
    "Todo",
    "Formas",
    "Objetos",
    "Mecánica",
    "Control",
    "Conjuntos",
    "Favoritos",
    "Recientes",
];

impl Entry {
    pub fn all() -> impl Iterator<Item = Self> {
        Kind::ALL
            .into_iter()
            .map(Self::Part)
            .chain(Kit::ALL.into_iter().map(Self::Prefab))
    }

    pub fn category(self) -> usize {
        match self {
            Self::Part(k) => k.spec().category + 1,
            Self::Prefab(_) => 5,
            Self::Clipboard => 0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Part(k) => k.spec().name,
            Self::Prefab(k) => k.name(),
            Self::Clipboard => "Copia local",
        }
    }

    pub fn hint(self) -> &'static str {
        use Kind::*;
        match self {
            Self::Prefab(k) => k.hint(),
            Self::Part(k) => match k {
                ExplosiveDrum => {
                    "Lánzalo contra una superficie o enciende la mecha con Activar o Señal. Puede encender otros barriles."
                }
                Button => "Un toque o impacto da un pulso. Conecta con Señal a un actuador.",
                Switch => "Conecta con Señal y pulsa E para encender o apagar.",
                Sensor => "Detecta al jugador y cargas cercanas. Ajusta el radio en el inspector.",
                Timer => "Pulsa E para emitir pulsos periódicos en una conexión de señal.",
                Motor => "Conecta un eje motorizado entre la base y el rotor y usa E.",
                Door | Piston => "Añade una corredera motorizada a una base fija y usa E.",
                Thruster => "Empuja hacia su eje Y local. Suelda a una carga y usa E.",
                Magnet => "Campo de atracción ficticio de 7 m. Pulsa E para activarlo.",
                Gear => "Los dientes tienen colisión. Monta dos ejes a la misma altura.",
                Pulley => {
                    "La ranura es física. Elige Eje para sujetarla y Cuerda para suspender una carga."
                }
                Wing => "Genera fuerza normal y resistencia al desplazarse por el aire.",
                Ramp => "Fíjala para rodar con esferas o subir a una plataforma.",
                Window => "El vidrio se divide en fragmentos al superar su resistencia.",
                Wheel => {
                    "El eje de giro local es Y. Usa la rotación de colocación o alinea con una cara."
                }
                _ => {
                    "Apunta a una superficie y haz clic para colocar. Puedes repetir sin abrir el menú."
                }
            },
            Self::Clipboard => "Conserva las uniones internas, los materiales y la orientación.",
        }
    }

    pub fn assembly(self, clipboard: Option<&Assembly>) -> Option<Assembly> {
        let mut a = match self {
            Self::Part(kind) => {
                let mut a = Assembly::default();
                a.add(Body::new(kind, Vec3::ZERO));
                a
            }
            Self::Prefab(k) => k.assemble(),
            Self::Clipboard => clipboard?.clone(),
        };
        if a.bodies.is_empty() {
            return None;
        }
        a.recenter();
        Some(a)
    }
}

pub fn searchable(s: &str) -> String {
    s.to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
}

pub fn filtered(category: usize, query: &str, favorites: &[Entry], recent: &[Entry]) -> Vec<Entry> {
    let q = searchable(query);
    let entries = match category {
        6 => favorites.to_vec(),
        7 => recent.to_vec(),
        _ => Entry::all()
            .filter(|e| category == 0 || e.category() == category)
            .collect(),
    };
    entries
        .into_iter()
        .filter(|e| searchable(e.name()).contains(&q))
        .collect()
}
