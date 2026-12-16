mod geometry;
mod view;
use bevy::{
    input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{CursorGrabMode, PrimaryWindow},
};
use bevy_egui::{EguiContexts, EguiPlugin, egui};
use simulacion::{
    DT, Id,
    maps::Map,
    player::{Mode, MoveInput},
    simulation::{Scene, Simulation},
    tools::{Grip, Tool, launch},
};
use std::{collections::BTreeSet, time::Instant};

#[derive(Resource)]
struct Game {
    sim: Simulation,
    tool: Tool,
    selection: BTreeSet<Id>,
    input: MoveInput,
    paused: bool,
    once: bool,
    diagnostics: bool,
    menu: bool,
    cursor: bool,
    fov: f32,
    accumulator: f32,
    step_ms: f32,
    frame_ms: f32,
    notice: String,
    message_time: f32,
}
impl Game {
    fn new(map: Map) -> Self {
        Self {
            sim: Simulation::new(Scene::new(map)),
            tool: Tool::Gravity,
            selection: BTreeSet::new(),
            input: MoveInput::default(),
            paused: false,
            once: false,
            diagnostics: false,
            menu: false,
            cursor: false,
            fov: 70.,
            accumulator: 0.,
            step_ms: 0.,
            frame_ms: 0.,
            notice: String::new(),
            message_time: 0.,
        }
    }
    fn alpha(&self) -> f32 {
        if self.paused {
            1.
        } else {
            (self.accumulator / DT).clamp(0., 1.)
        }
    }
    fn say(&mut self, msg: impl Into<String>) {
        self.notice = msg.into();
        self.message_time = 2.4;
    }
    fn change_tool(&mut self, t: Tool) {
        self.tool = t;
        self.sim.grip = None;
    }
    fn target(&self) -> Option<Id> {
        self.sim
            .grip
            .as_ref()
            .map(|g| g.primary)
            .or_else(|| self.sim.hit().filter(|hit| hit.id != 0).map(|hit| hit.id))
    }
    fn hand(&mut self, primary: bool, secondary: bool) {
        if self.sim.scene.player.mode == Mode::Spectator {
            return;
        }
        let Some(id) = self.target() else {
            return;
        };
        if self.tool == Tool::Gravity && primary {
            self.sim.grip = None;
            launch(&mut self.sim.physics, id, self.sim.scene.player.dir());
        } else if (self.tool == Tool::Gravity && secondary)
            || (self.tool == Tool::Precision && primary)
        {
            if self.sim.grip.take().is_none() {
                match Grip::grab(
                    id,
                    &self.sim.scene.parts,
                    &self.sim.scene.player,
                    self.tool == Tool::Precision,
                    &self.selection,
                ) {
                    Ok(g) => self.sim.grip = Some(g),
                    Err(e) => self.say(e),
                }
            }
        } else if self.tool == Tool::Precision && secondary {
            let frozen = !self.sim.scene.parts.bodies[&id].frozen;
            self.sim.freeze(id, frozen);
        }
    }
}

#[derive(Resource, Default)]
struct Run {
    capture: bool,
    frame: u32,
    done: bool,
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let has = |s: &str| args.iter().any(|a| a == s);
    let map = if has("--taller") {
        Map::Works
    } else if has("--retos") {
        Map::Trials
    } else {
        Map::Pier
    };
    let capture = has("--captura");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Dársena 09   /   Taller de física".into(),
            resolution: (1280f32, 720f32).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin)
    .insert_resource(Game::new(map))
    .insert_resource(Run {
        capture,
        ..default()
    })
    .add_systems(Update, (control, simulate, hud, capture_run).chain());
    view::install(&mut app);
    if capture {
        use bevy::render::{
            Render, RenderApp, RenderSet,
            view::{ExtractedWindows, ViewTarget},
        };
        // egui dibuja directamente en la ventana. Al capturar, apuntarlo también
        // a la textura temporal que Bevy usa para la cámara principal.
        fn include_hud(views: Query<&ViewTarget>, mut windows: ResMut<ExtractedWindows>) {
            if let Some(target) = views.iter().next()
                && let Some(window) = windows.values_mut().next()
            {
                window.swap_chain_texture_view = Some(target.out_texture().clone());
            }
        }
        app.sub_app_mut(RenderApp)
            .add_systems(Render, include_hud.in_set(RenderSet::Prepare));
    }
    app.run();
}

fn control(
    mut game: ResMut<Game>,
    run: Res<Run>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: EventReader<MouseWheel>,
) {
    use KeyCode::*;
    let game = &mut *game;
    let k = |key| keys.just_pressed(key);
    let down = |key| keys.pressed(key);
    if k(Escape) {
        game.cursor = !game.cursor;
    }
    let active = window.focused && !game.menu && !game.cursor && !run.capture;
    window.cursor_options.visible = !active;
    window.cursor_options.grab_mode = if active {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    let scroll = wheel
        .read()
        .map(|w| {
            if w.unit == MouseScrollUnit::Line {
                w.y
            } else {
                w.y / 42.
            }
        })
        .sum::<f32>();
    if !active {
        game.input = MoveInput::default();
        return;
    }
    if k(Digit1) {
        game.change_tool(Tool::Gravity);
    }
    if k(Digit2) {
        game.change_tool(Tool::Precision);
    }
    if k(KeyP) {
        game.paused = !game.paused;
    }
    if k(Period) {
        game.once = true;
    }
    if k(F4) {
        game.diagnostics = !game.diagnostics;
    }
    for (key, map) in [(F1, Map::Pier), (F2, Map::Works), (F3, Map::Trials)] {
        if k(key) {
            *game = Game::new(map);
        }
    }
    for (key, mode) in [
        (KeyV, Mode::Fly),
        (KeyN, Mode::Noclip),
        (KeyC, Mode::Spectator),
    ] {
        if k(key) {
            game.sim.grip = None;
            if !game.sim.scene.player.set_mode(mode, &game.sim.physics) {
                game.say("Busca un lugar despejado para volver");
            }
        }
    }
    let delta = motion.delta * 0.002;
    if let Some(grip) = &mut game.sim.grip {
        if down(KeyR) {
            grip.rotate(
                &game.sim.scene.player,
                -delta.x * 2.,
                -delta.y * 2.,
                scroll * 0.14,
            );
        } else {
            grip.scroll(scroll);
        }
    }
    if !(down(KeyR) && game.sim.grip.is_some()) {
        game.sim.scene.player.look(delta.x, delta.y);
    }
    if k(KeyT)
        && let Some(hit) = game.sim.hit()
    {
        let dest = hit.point + hit.normal * 0.37 + Vec3::Y * 0.05;
        if game.sim.scene.player.clear_at(dest, 1.8, &game.sim.physics) {
            game.sim.scene.player.teleport(dest);
        } else {
            game.say("Destino ocupado");
        }
    }
    if let Some(id) = game.target() {
        if k(KeyF) {
            game.sim
                .freeze(id, !game.sim.scene.parts.bodies[&id].frozen);
        }
        if k(KeyE) {
            let state = game.sim.activate(id);
            game.say(match state {
                Some(true) => "En marcha",
                Some(false) => "Detenido",
                None => "Sin mando manual",
            });
        }
    }
    game.hand(
        mouse.just_pressed(MouseButton::Left),
        mouse.just_pressed(MouseButton::Right),
    );
    let axis = |a, b| f32::from(down(a)) - f32::from(down(b));
    game.input = MoveInput {
        forward: axis(KeyW, KeyS),
        right: axis(KeyD, KeyA),
        up: down(Space),
        jump: k(Space) || game.input.jump,
        crouch: down(ControlLeft),
        sprint: down(ShiftLeft),
    };
}
fn simulate(mut g: ResMut<Game>, time: Res<Time<Real>>) {
    let g = &mut *g;
    let dt = time.delta_secs();
    g.message_time -= dt;
    g.frame_ms = g.frame_ms * 0.94 + dt * 60.;
    if g.paused && !g.once {
        return;
    }
    g.accumulator += if g.paused {
        DT
    } else {
        dt.min(0.1) * g.sim.scene.rate
    };
    g.once = false;
    let start = Instant::now();
    let mut n = 0;
    while g.accumulator >= DT && n < 24 {
        g.sim.step(g.input, 3., 0.);
        g.input.jump = false;
        g.accumulator -= DT;
        n += 1;
    }
    if n != 0 {
        g.step_ms = g.step_ms * 0.9 + 100. * start.elapsed().as_secs_f32() / n as f32;
    }
    g.sim.events.clear();
}
fn hud(mut ctx: EguiContexts, game: Res<Game>) {
    use egui::*;
    let Some(ctx) = ctx.try_ctx_mut() else {
        return;
    };
    let p = ctx.debug_painter();
    let screen = ctx.screen_rect();
    let middle = screen.center();
    let text = |pos, anchor, t: String, size| {
        p.text(pos, anchor, t, FontId::proportional(size), Color32::WHITE);
    };
    p.circle_stroke(middle, 7., Stroke::new(2f32, Color32::WHITE));
    p.circle_filled(middle, 2., Color32::WHITE);
    let left = pos2(18., 18.);
    p.rect_filled(
        Rect::from_min_size(left, vec2(264., 68.)),
        5.,
        Color32::from_black_alpha(170),
    );
    text(
        left + vec2(14., 8.),
        Align2::LEFT_TOP,
        format!("DÁRSENA 09    /    {}", game.sim.scene.map.name()),
        17.,
    );
    text(
        left + vec2(14., 37.),
        Align2::LEFT_TOP,
        format!(
            "{}   ·   {}   ·   {} piezas",
            game.tool.name(),
            game.sim.scene.player.mode.name(),
            game.sim.scene.parts.bodies.len()
        ),
        15.,
    );
    if let Some(id) = game.target() {
        let b = &game.sim.scene.parts.bodies[&id];
        text(
            middle + vec2(0., 23.),
            Align2::CENTER_TOP,
            format!("{}  ·  {:.1} kg", b.kind.spec().name, b.mass),
            16.,
        );
    }
    let message = if game.cursor {
        "Esc para volver"
    } else if game.paused {
        "Pausa   ·   P para continuar"
    } else if game.message_time > 0. {
        &game.notice
    } else {
        "Clic derecho para atraer   ·   Izquierdo para lanzar   ·   2 Precisión"
    };
    p.rect_filled(
        Rect::from_center_size(screen.center_bottom() - vec2(0., 45.), vec2(542., 42.)),
        5.,
        Color32::from_black_alpha(165),
    );
    text(
        screen.center_bottom() - vec2(0., 45.),
        Align2::CENTER_CENTER,
        message.to_owned(),
        16.,
    );
}
fn capture_run(mut commands: Commands, mut run: ResMut<Run>, mut exit: EventWriter<AppExit>) {
    if !run.capture {
        return;
    }
    run.frame += 1;
    if run.frame == 50 {
        let _ = std::fs::create_dir_all("capturas");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("capturas/puerto.png"))
            .observe(
                |_: Trigger<bevy::render::view::screenshot::ScreenshotCaptured>,
                 mut run: ResMut<Run>| run.done = true,
            );
    }
    if run.done || run.frame > 450 {
        exit.send(AppExit::Success);
    }
}
