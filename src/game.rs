use bevy::prelude::*;
use simulacion::{
    DT, Id,
    catalog::Entry,
    construction::Assembly,
    editor::{EditResult, Editor},
    maps::{Map, TASKS},
    model::Kind,
    persistence::{self, Persist},
    player::{Mode, MoveInput},
    settings::{Action, Settings},
    simulation::{Event as WorldEvent, Scene, Simulation},
    tools::{Grip, Tool, launch},
};
use std::{
    collections::{BTreeSet, VecDeque},
    time::Instant,
};

pub const BLAST_LIFETIME: f32 = 1.6;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    #[default]
    Catalog,
    Build,
    Inspect,
    World,
    Files,
    Settings,
    Help,
}

impl Page {
    pub const ALL: [Self; 7] = [
        Self::Catalog,
        Self::Build,
        Self::Inspect,
        Self::World,
        Self::Files,
        Self::Settings,
        Self::Help,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Catalog => "Catálogo",
            Self::Build => "Ensamble",
            Self::Inspect => "Inspector",
            Self::World => "Mundo",
            Self::Files => "Archivos",
            Self::Settings => "Ajustes",
            Self::Help => "Guía",
        }
    }
}

#[derive(Default)]
pub struct Panel {
    pub body_edit: Option<(Id, simulacion::model::Body)>,
    pub link_edit: Option<(Id, simulacion::construction::Link)>,
    pub open: bool,
    pub held: bool,
    pub page: Page,
    pub category: usize,
    pub query: String,
    pub index: usize,
    pub binding: Option<Action>,
    pub slot: usize,
    pub target: Option<Id>,
    pub last_saved: Settings,
    pub lock_input: bool,
    pub exit: bool,
}

#[derive(Resource)]
pub struct Game {
    pub sim: Simulation,
    pub tool: Tool,
    pub edit: Editor,
    pub settings: Settings,
    pub panel: Panel,
    pub input: MoveInput,
    pub paused: bool,
    pub once: bool,
    pub diagnostics: bool,
    pub accumulator: f32,
    pub step_ms: f32,
    pub frame_ms: f32,
    pub notice: String,
    pub message_time: f32,
    pub pulse: f32,
    pub focused: bool,
    pub last_action: Option<Tool>,
    pub hide_hud: bool,
    pub time_played: f32,
    pub blasts: VecDeque<(Vec3, f32)>,
}

impl Game {
    pub fn new(map: Map) -> Self {
        let path = persistence::path::<Settings>(1);
        let options = if path.exists() {
            persistence::load::<Settings>(&path)
        } else {
            Ok(Settings::default())
        };
        let error = options.as_ref().err().cloned();
        let settings = options.unwrap_or_default();
        let mut game = Self {
            sim: Simulation::new(Scene::new(map)),
            tool: Tool::Gravity,
            edit: Editor::default(),
            input: MoveInput::default(),
            paused: false,
            once: false,
            diagnostics: false,
            accumulator: 0.,
            step_ms: 0.,
            frame_ms: 0.,
            notice: String::new(),
            message_time: 0.,
            pulse: 0.,
            focused: true,
            last_action: None,
            hide_hud: false,
            time_played: 0.,
            blasts: VecDeque::new(),
            panel: Panel {
                slot: 1,
                last_saved: settings.clone(),
                ..Default::default()
            },
            settings,
        };
        if let Some(e) = error {
            game.say(format!("Opciones predeterminadas · {e}"));
        }
        game
    }

    pub fn alpha(&self) -> f32 {
        if self.paused || self.panel.open {
            1.
        } else {
            (self.accumulator / DT).clamp(0., 1.)
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.notice = s.into();
        self.message_time = 2.7;
    }

    pub fn feedback(&mut self) {
        self.pulse = 1.;
        self.last_action = Some(self.tool);
    }

    pub fn change_tool(&mut self, t: Tool) {
        self.tool = t;
        self.sim.grip = None;
        self.edit.anchor = None;
        self.edit.preview = None;
    }

    pub fn report<T>(&mut self, result: EditResult<T>, success: &str) {
        match result {
            Ok(_) => {
                self.say(success);
                self.feedback();
            }
            Err(e) => self.say(e),
        }
    }

    pub fn target(&self) -> Option<Id> {
        self.sim
            .grip
            .as_ref()
            .map(|g| g.primary)
            .or_else(|| self.sim.hit().filter(|hit| hit.id != 0).map(|hit| hit.id))
    }

    pub fn chosen(&self) -> BTreeSet<Id> {
        self.edit.group(if self.panel.open {
            self.panel.target
        } else {
            self.target()
        })
    }

    pub fn open(&mut self, page: Page, held: bool) {
        self.panel.body_edit = None;
        self.panel.link_edit = None;
        self.panel.target = self
            .target()
            .or_else(|| self.edit.selected.first().copied());
        self.panel.open = true;
        self.panel.page = page;
        self.panel.held = held;
        self.input = MoveInput::default();
    }

    pub fn close(&mut self) {
        self.panel.open = false;
        self.panel.binding = None;
        self.panel.lock_input = true;
        if self.panel.last_saved != self.settings {
            self.save_settings();
        }
    }

    pub fn save_settings(&mut self) {
        match persistence::save(&persistence::path::<Settings>(1), &self.settings) {
            Ok(()) => self.panel.last_saved = self.settings.clone(),
            Err(e) => self.say(format!("No se pudo guardar la configuración · {e}")),
        }
    }

    pub fn choose(&mut self, item: Entry) {
        self.settings.choose(item);
        self.edit.entry = item;
        self.edit.rotation = Quat::IDENTITY;
        self.edit.range = 12.;
        self.change_tool(Tool::Place);
        self.close();
        self.say(format!("{}  ·  Clic para colocar", item.name()));
    }

    pub fn map(&mut self, map: Map) {
        self.blasts.clear();
        self.edit.reset(&mut self.sim, map);
        self.change_tool(Tool::Gravity);
        self.paused = false;
        self.accumulator = 0.;
        self.panel.target = None;
        self.say(map.name());
    }

    pub fn history(&mut self, redo: bool) {
        self.panel.body_edit = None;
        self.panel.link_edit = None;
        let result = if redo {
            self.edit.redo(&mut self.sim)
        } else {
            self.edit.undo(&mut self.sim)
        };
        if result.is_ok() {
            self.blasts.clear();
        }
        self.panel.target = self.target();
        self.report(result, if redo { "Rehecho" } else { "Deshecho" });
    }

    pub fn freeze(&mut self) {
        let ids = self.chosen();
        let freeze = ids
            .iter()
            .filter_map(|id| self.sim.scene.parts.bodies.get(id))
            .any(|b| !b.frozen);
        let result = self.edit.freeze(&mut self.sim, &ids, freeze);
        self.report(result, if freeze { "Fijado" } else { "Liberado" });
    }

    pub fn delete(&mut self, ids: BTreeSet<Id>) {
        let result = self.edit.delete(&mut self.sim, &ids);
        self.panel.target = self.target();
        self.report(result, "Eliminado · Ctrl+Z para recuperar");
    }

    pub fn copy(&mut self, paste: bool) {
        let target = if self.panel.open {
            self.panel.target
        } else {
            self.target()
        };
        match self.edit.copy(&self.sim, target) {
            Ok(n) => {
                if paste {
                    self.choose(Entry::Clipboard);
                } else {
                    self.say(format!("Copia de {n} piezas · Ctrl+V para pegar"));
                }
            }
            Err(e) => self.say(e),
        }
    }

    pub fn save_scene(&mut self) {
        let path = persistence::path::<Scene>(self.panel.slot);
        self.write_file(path, &self.sim.scene.clone());
    }

    fn write_file<T: Persist>(&mut self, path: std::path::PathBuf, data: &T) {
        match persistence::save(&path, data) {
            Ok(()) => self.say(format!("Guardado · {}", path.display())),
            Err(e) => self.say(format!("No se guardó · {e}")),
        }
    }

    pub fn save_kit(&mut self) {
        let target = if self.panel.open {
            self.panel.target
        } else {
            self.target()
        };
        match self.edit.copy(&self.sim, target) {
            Ok(_) => self.write_file(
                persistence::path::<Assembly>(self.panel.slot),
                &self.edit.clipboard.clone().unwrap(),
            ),
            Err(e) => self.say(e),
        }
    }

    pub fn load_scene(&mut self, backup: bool) {
        let mut path = persistence::path::<Scene>(self.panel.slot);
        if backup {
            path = persistence::backup(&path);
        }
        match persistence::load::<Scene>(&path) {
            Ok(scene) => {
                self.blasts.clear();
                self.edit.replace(&mut self.sim, scene);
                self.change_tool(Tool::Gravity);
                self.panel.target = None;
                self.say(format!("Escena cargada · {}", path.display()));
            }
            Err(e) => self.say(format!("No se cargó · {e}")),
        }
    }

    pub fn load_kit(&mut self, backup: bool) {
        let mut path = persistence::path::<Assembly>(self.panel.slot);
        if backup {
            path = persistence::backup(&path);
        }
        match persistence::load::<Assembly>(&path) {
            Ok(a) if !a.bodies.is_empty() => {
                self.edit.clipboard = Some(a);
                self.choose(Entry::Clipboard);
            }
            Ok(_) => self.say("El conjunto está vacío"),
            Err(e) => self.say(format!("No se cargó · {e}")),
        }
    }

    pub fn activate(&mut self, id: Id) {
        let Some(body) = self.sim.scene.parts.bodies.get(&id) else {
            return;
        };
        if body.burning() {
            return;
        }
        let lighting = body.kind == Kind::ExplosiveDrum;
        let before = self.sim.scene.clone();
        let state = self.sim.activate(id);
        if state.is_some() {
            self.edit.remember(&before);
            self.feedback();
        }
        if lighting {
            self.message_time = 0.;
            return;
        }
        self.say(match state {
            Some(true) => "En marcha",
            Some(false) => "Detenido",
            None => "Sin mando manual",
        });
    }

    pub fn mode(&mut self, mode: Mode) {
        self.sim.grip = None;
        if !self.sim.scene.player.set_mode(mode, &self.sim.physics) {
            self.say("Busca un lugar despejado para volver");
        } else {
            self.say(self.sim.scene.player.mode.name());
        }
    }

    pub fn teleport(&mut self) {
        if let Some(hit) = self.sim.hit() {
            let dest = hit.point + hit.normal * 0.37 + Vec3::Y * 0.05;
            if self.sim.scene.player.clear_at(dest, 1.8, &self.sim.physics) {
                self.sim.grip = None;
                self.sim.scene.player.teleport(dest);
                self.sim.previous_eye = self.sim.scene.player.eye();
            } else {
                self.say("Destino ocupado");
            }
        }
    }

    pub fn hand(&mut self, left: bool, right: bool) {
        if self.sim.scene.player.mode == Mode::Spectator || !(left || right) {
            return;
        }
        let swap = match self.tool {
            Tool::Gravity => self.settings.swap_gravity,
            Tool::Precision => self.settings.swap_precision,
            _ => false,
        };
        let primary = if swap { right } else { left };
        if self.tool == Tool::Place {
            if primary {
                let placed = self.edit.place(&mut self.sim);
                let entry = self.edit.entry;
                self.report(
                    placed,
                    if let Entry::Prefab(_) = entry {
                        entry.hint()
                    } else {
                        "Pieza colocada"
                    },
                );
            } else {
                self.change_tool(Tool::Precision);
            }
            return;
        }
        if self.tool == Tool::Build && !primary {
            self.edit.anchor = None;
            self.say("Punto de unión cancelado");
            return;
        }
        let Some(id) = self.target() else {
            self.say("Apunta a una pieza");
            return;
        };
        match self.tool {
            Tool::Gravity if primary => {
                if self.sim.scene.parts.bodies[&id].frozen {
                    self.say("Primero libera la pieza");
                    return;
                }
                if self.sim.grip.is_none() {
                    self.edit.remember(&self.sim.scene);
                }
                self.sim.grip = None;
                launch(&mut self.sim.physics, id, self.sim.scene.player.dir());
                self.feedback();
            }
            Tool::Precision if !primary => self.freeze(),
            Tool::Gravity | Tool::Precision => {
                if self.sim.grip.take().is_none() {
                    match Grip::grab(
                        id,
                        &self.sim.scene.parts,
                        &self.sim.scene.player,
                        self.tool == Tool::Precision,
                        &self.edit.selected,
                    ) {
                        Ok(grip) => {
                            self.edit.remember(&self.sim.scene);
                            self.sim.grip = Some(grip);
                            self.feedback();
                        }
                        Err(e) => self.say(e),
                    }
                } else {
                    self.feedback();
                }
            }
            Tool::Build => {
                if self.edit.anchor.is_none() {
                    if let Some(hit) = self.sim.hit() {
                        let result = self.edit.first(&self.sim, hit);
                        self.report(result, "Base elegida · Apunta al segundo cuerpo");
                    }
                } else {
                    let result = self.edit.second(&mut self.sim, id);
                    self.report(result, "Unión creada · E para activar motores");
                }
            }
            Tool::Salvage if primary => {
                let ids = if self.edit.selected.contains(&id) {
                    self.edit.selected.clone()
                } else {
                    BTreeSet::from([id])
                };
                self.delete(ids);
            }
            Tool::Salvage => {
                let key = self
                    .sim
                    .scene
                    .parts
                    .links
                    .iter()
                    .rev()
                    .find(|(_, l)| l.a == id || l.b == id)
                    .map(|(&k, _)| k);
                if let Some(key) = key {
                    let result = self.edit.unlink(&mut self.sim, key);
                    self.report(result, "Última unión retirada");
                } else {
                    self.say("Sin uniones");
                }
            }
            Tool::Place => {}
        }
    }

    pub fn simulate(&mut self, dt: f32) {
        self.message_time -= dt;
        self.pulse = (self.pulse - dt * 5.8).max(0.);
        self.frame_ms = self.frame_ms * 0.94 + dt * 60.;
        let running = self.focused && !self.panel.open && !self.paused;
        if running || self.once {
            self.accumulator += if self.once {
                DT
            } else {
                dt.min(0.1) * self.sim.scene.rate
            };
            self.once = false;
            let start = Instant::now();
            let mut n = 0;
            while self.accumulator >= DT && n < 24 {
                self.sim.step(self.input, self.settings.air, self.edit.grid);
                self.input.jump = false;
                self.accumulator -= DT;
                n += 1;
            }
            self.time_played += dt;
            if n != 0 {
                self.step_ms = self.step_ms * 0.9 + 100. * start.elapsed().as_secs_f32() / n as f32;
            }
        }
        self.edit.refresh(&self.sim);
        if self.tool == Tool::Place && !self.panel.open {
            self.edit.aim(&self.sim);
        }
        let now = self.sim.scene.elapsed;
        self.blasts
            .retain(|&(_, start)| now - start < BLAST_LIFETIME);
        for i in 0..self.sim.events.len() {
            match self.sim.events[i] {
                WorldEvent::Explosion(pos) => {
                    if self.blasts.len() == 8 {
                        self.blasts.pop_front();
                    }
                    self.blasts.push_back((pos, now));
                }
                WorldEvent::Completed(j) => {
                    self.say(format!("Encargo {} cumplido · {}", j + 1, TASKS[j]))
                }
                WorldEvent::Rescue(0) => self.say("Regreso al muelle"),
                WorldEvent::Rescue(n) => {
                    self.say(format!("{n} piezas recuperadas en el extremo sur"))
                }
                WorldEvent::Recovery(n) => self.say(format!("Se estabilizaron {n} piezas")),
                WorldEvent::Snap(_) => self.say("Unión rota por sobrecarga"),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(game: &mut Game, count: usize) {
        for _ in 0..count {
            game.sim.events.clear();
            game.simulate(1. / 60.);
        }
    }

    #[test]
    fn pier_chain_respects_pause_and_undo() {
        let mut game = Game::new(Map::Pier);
        game.sim.scene.player.yaw = -0.313;
        game.sim.scene.player.pitch = -0.174;
        frames(&mut game, 30);
        let id = game.target().unwrap();
        assert_eq!(game.sim.scene.parts.bodies[&id].kind, Kind::ExplosiveDrum);
        game.activate(id);
        game.paused = true;
        frames(&mut game, 165);
        assert_eq!(game.sim.scene.parts.bodies[&id].timer, 2.5);
        game.once = true;
        frames(&mut game, 3);
        assert_eq!(game.sim.scene.parts.bodies[&id].timer, 2.5 - DT);
        game.paused = false;
        frames(&mut game, 170);
        assert_eq!(game.blasts.len(), 2);
        assert_eq!(game.sim.recoveries, 0);
        game.history(false);
        assert!(game.blasts.is_empty());
        assert_eq!(game.sim.scene.parts.bodies[&id].timer, 0.);
    }
}
