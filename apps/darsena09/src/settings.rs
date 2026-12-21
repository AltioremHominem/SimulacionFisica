use crate::catalog::Entry;
use bevy_input::keyboard::KeyCode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! bindings {
    ($($name:ident $key:ident $label:literal),+ $(,)?) => {
        #[derive(PartialEq, Eq, PartialOrd, Ord, Debug, Clone, Copy, Serialize, Deserialize)]
        pub enum Action {
            $($name),+
        }

        impl Action {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            pub fn label(self) -> &'static str {
                match self {
                    $(Self::$name => $label),+
                }
            }

            pub fn default_key(self) -> KeyCode {
                match self {
                    $(Self::$name => KeyCode::$key),+
                }
            }
        }
    }
}

bindings!(
    Menu KeyQ "Mantener menú",
    WalkForward KeyW "Avanzar",
    WalkBack KeyS "Retroceder",
    Left KeyA "Izquierda",
    Right KeyD "Derecha",
    Jump Space "Saltar / subir",
    Low ControlLeft "Agacharse / bajar",
    Run ShiftLeft "Correr",
    Gravity Digit1 "Gravedad",
    Precision Digit2 "Precisión",
    Build Digit3 "Ensamble",
    Spawn Digit4 "Colocar",
    Remove Digit5 "Desmontaje",
    Use KeyE "Activar",
    Freeze KeyF "Fijar / liberar",
    Rotate KeyR "Rotar",
    Select KeyG "Alternar selección",
    Inspect KeyI "Inspeccionar",
    Fly KeyV "Vuelo",
    Noclip KeyN "Noclip",
    Camera KeyC "Cámara libre",
    Warp KeyT "Teletransporte",
    Pause KeyP "Pausa física",
    Step Period "Avanzar un paso",
    Grid KeyB "Cuadrícula",
    Erase Delete "Borrar",
    Diagnostics F4 "Diagnóstico",
    Tutorial KeyH "Guía breve",
);

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub keys: BTreeMap<Action, KeyCode>,
    pub sensitivity: f32,
    pub invert_y: bool,
    pub fov: f32,
    pub air: f32,
    pub volume: f32,
    pub motion: f32,
    pub ui_scale: f32,
    pub shadows: bool,
    pub hints: bool,
    pub swap_gravity: bool,
    pub swap_precision: bool,
    pub show_tool: bool,
    pub favorites: Vec<Entry>,
    pub recent: Vec<Entry>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: Action::ALL.iter().map(|&a| (a, a.default_key())).collect(),
            sensitivity: 0.002,
            invert_y: false,
            fov: 70.,
            air: 3.,
            volume: 0.55,
            motion: 0.55,
            ui_scale: 1.,
            shadows: true,
            hints: true,
            swap_gravity: false,
            swap_precision: false,
            show_tool: true,
            favorites: Vec::new(),
            recent: Vec::new(),
        }
    }
}

impl Settings {
    pub fn key(&self, action: Action) -> KeyCode {
        self.keys
            .get(&action)
            .copied()
            .unwrap_or_else(|| action.default_key())
    }

    pub fn bind(&mut self, action: Action, key: KeyCode) -> bool {
        use KeyCode::*;
        if matches!(
            key,
            Escape
                | Tab
                | F1
                | F2
                | F3
                | F5
                | F6
                | F7
                | F8
                | F9
                | F10
                | F11
                | F12
                | Unidentified(_)
        ) {
            return false;
        }
        let prev = self.key(action);
        if let Some(&conflict) = Action::ALL.iter().find(|&&a| self.key(a) == key) {
            self.keys.insert(conflict, prev);
        }
        self.keys.insert(action, key);
        true
    }

    pub fn key_label(&self, action: Action) -> String {
        let raw = format!("{:?}", self.key(action));
        raw.strip_prefix("Key")
            .or_else(|| raw.strip_prefix("Digit"))
            .unwrap_or(&raw)
            .replace("ControlLeft", "Ctrl")
            .replace("ShiftLeft", "Mayús")
            .replace("Space", "Espacio")
            .replace("Delete", "Supr")
            .replace("Period", ".")
    }

    pub fn choose(&mut self, entry: Entry) {
        if entry == Entry::Clipboard {
            return;
        }
        self.recent.retain(|&e| e != entry);
        self.recent.insert(0, entry);
        self.recent.truncate(12);
    }
}
