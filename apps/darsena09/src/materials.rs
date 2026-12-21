use crate::{Rgb, STEEL};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Material {
    Wood,
    Metal,
    Rubber,
    Glass,
    Concrete,
    Polymer,
}

#[derive(Clone, Copy)]
pub struct Properties {
    pub label: &'static str,
    pub color: Rgb,
    pub density: f32,
    pub friction: f32,
    pub bounce: f32,
    /// Umbral de impulso normal por masa, en m/s. Cero desactiva la fractura.
    pub strength: f32,
    pub pitch: f32,
}

impl Material {
    pub const ALL: [Self; 6] = [
        Self::Wood,
        Self::Metal,
        Self::Rubber,
        Self::Glass,
        Self::Concrete,
        Self::Polymer,
    ];

    pub fn properties(self) -> Properties {
        let (label, color, density, friction, bounce, strength, pitch) = match self {
            Self::Wood => ("Madera", [197, 139, 78], 550., 0.55, 0.15, 14., 165.),
            Self::Metal => ("Acero", STEEL, 7800., 0.34, 0.12, 0., 610.),
            Self::Rubber => ("Goma", [47, 57, 65], 1100., 1.18, 0.83, 0., 99.),
            Self::Glass => ("Vidrio", [94, 210, 226], 2450., 0.23, 0.21, 3.7, 1150.),
            Self::Concrete => ("Hormigón", [169, 168, 154], 2350., 0.84, 0.06, 10., 115.),
            Self::Polymer => ("Polímero", [236, 231, 211], 930., 0.41, 0.31, 0., 235.),
        };
        Properties {
            label,
            color,
            density,
            friction,
            bounce,
            strength,
            pitch,
        }
    }
}
