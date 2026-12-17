//! Dársena 09. Núcleo determinista por paso y presentación por separado.
pub mod catalog;
pub mod construction;
pub mod destruction;
pub mod editor;
pub mod kits;
pub mod maps;
pub mod materials;
pub mod mechanisms;
pub mod model;
pub mod persistence;
pub mod physics;
pub mod player;
pub mod settings;
pub mod simulation;
pub mod tools;

pub const HZ: f32 = 120.0;
pub const DT: f32 = 1.0 / HZ;

pub type Id = u64;
pub type Rgb = [u8; 3];

pub const AMBER: Rgb = [255, 165, 47];
pub const TEAL: Rgb = [23, 176, 165];
pub const BLUE: Rgb = [48, 98, 145];
pub const RED: Rgb = [221, 77, 52];
pub const INK: Rgb = [32, 48, 61];
pub const PALE: Rgb = [227, 235, 222];
pub const STEEL: Rgb = [111, 135, 141];
pub const LIME: Rgb = [179, 233, 82];
