use crate::{Game, Run, game::Page};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel},
    prelude::*,
    window::{CursorGrabMode, PrimaryWindow},
};
use bevy_egui::EguiContextSettings;
use simulacion::{
    catalog::Entry,
    maps::Map,
    player::{Mode, MoveInput},
    settings::Action as A,
    tools::Tool,
};

/// Procesa primero el menú y los atajos. El movimiento se consume en el paso físico.
pub fn control(
    mut game: ResMut<Game>,
    run: Res<Run>,
    mut window: Single<(&mut Window, &mut EguiContextSettings), With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: EventReader<MouseWheel>,
) {
    let g = &mut *game;
    let scroll = wheel
        .read()
        .map(|w| {
            if w.unit == MouseScrollUnit::Line {
                w.y
            } else {
                w.y / 42.
            }
        })
        .sum::<f32>()
        .clamp(-6., 6.);

    let focus = window.0.focused || run.capture || run.measure;
    if !focus && g.focused {
        g.open(Page::World, false);
    }
    g.focused = focus;
    window.1.scale_factor = g
        .settings
        .ui_scale
        .min(window.0.width() / 825.)
        .min(window.0.height() / 465.)
        .max(0.52);

    if run.measure || run.capture {
        return;
    }

    if let Some(action) = g.panel.binding {
        if let Some(&code) = keys.get_just_pressed().next() {
            if code == KeyCode::Escape {
                g.panel.binding = None;
            } else if g.settings.bind(action, code) {
                g.panel.binding = None;
                g.say("Tecla reasignada");
            } else {
                g.say("Tecla reservada · Elige otra");
            }
        }
        return;
    }

    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let settings = &g.settings;
    let k = |a| keys.just_pressed(settings.key(a));
    let held = |a| keys.pressed(settings.key(a));
    let was_open = g.panel.open;

    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::Tab) {
        if g.panel.open {
            g.close();
        } else if keys.just_pressed(KeyCode::Escape) && g.edit.anchor.is_some() {
            g.edit.anchor = None;
        } else {
            g.open(
                if keys.just_pressed(KeyCode::Escape) {
                    Page::World
                } else {
                    Page::Catalog
                },
                false,
            );
        }
    } else if g.panel.open {
        if g.panel.held && !held(A::Menu) {
            g.close();
        }
    } else if k(A::Menu) {
        g.open(Page::Catalog, true);
    } else if k(A::Inspect) {
        g.open(Page::Inspect, false);
    } else if k(A::Tutorial) {
        g.open(Page::Help, false);
    }

    let active = focus && !g.panel.open;
    window.0.cursor_options.visible = !active;
    window.0.cursor_options.grab_mode = if active {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };

    // El clic que cierra un panel no debe disparar la herramienta.
    if !active || was_open || g.panel.lock_input {
        g.input = MoveInput::default();
        g.panel.lock_input = false;
        return;
    }

    use KeyCode::*;
    let just = |key| keys.just_pressed(key);
    if just(F5) {
        g.save_scene();
    }
    if just(F9) {
        g.load_scene(false);
    }
    if just(F6) {
        g.save_kit();
    }
    if just(F7) {
        g.load_kit(false);
        return;
    }

    if just(F8) {
        g.hide_hud = !g.hide_hud;
    }
    if just(F11) {
        use bevy::window::{MonitorSelection, WindowMode};
        window.0.mode = if window.0.mode == WindowMode::Windowed {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
    }

    for (key, map) in [(F1, Map::Pier), (F2, Map::Works), (F3, Map::Trials)] {
        if just(key) {
            g.map(map);
            return;
        }
    }

    if ctrl {
        if just(KeyZ) {
            g.history(false);
            return;
        }
        if just(KeyY) {
            g.history(true);
            return;
        }
        if just(KeyC) {
            g.copy(false);
            return;
        }
        if just(KeyV) {
            if g.edit.clipboard.is_some() {
                g.choose(Entry::Clipboard);
            } else {
                g.say("Primero copia una construcción");
            }
            return;
        }
    }

    if keys.pressed(AltLeft) || keys.pressed(AltRight) {
        if just(KeyD) {
            g.copy(true);
            return;
        }
        if just(KeyA) {
            if let Some(id) = g.target() {
                g.edit.select_connected(&g.sim, id);
            } else {
                g.edit.selected.clear();
            }
            return;
        }
    }

    let k = |a| keys.just_pressed(g.settings.key(a));
    let down = |a| keys.pressed(g.settings.key(a));
    let axis = |a, b| f32::from(down(a)) - f32::from(down(b));

    let select = k(A::Select) || mouse.just_pressed(MouseButton::Middle);
    let use_action = k(A::Use);
    let freeze = k(A::Freeze);
    let erase = k(A::Erase);
    let warp = k(A::Warp);
    let rotate = down(A::Rotate);
    let snap = keys.pressed(ShiftLeft) || keys.pressed(ShiftRight);

    let select_tool = [
        (A::Gravity, Tool::Gravity),
        (A::Precision, Tool::Precision),
        (A::Build, Tool::Build),
        (A::Spawn, Tool::Place),
        (A::Remove, Tool::Salvage),
    ]
    .into_iter()
    .find(|&(a, _)| k(a));
    let mode = [
        (A::Fly, Mode::Fly),
        (A::Noclip, Mode::Noclip),
        (A::Camera, Mode::Spectator),
    ]
    .into_iter()
    .find(|&(a, _)| k(a));

    g.input = MoveInput {
        forward: axis(A::WalkForward, A::WalkBack),
        right: axis(A::Right, A::Left),
        up: down(A::Jump),
        // Puede haber varios cuadros de entrada antes del siguiente paso físico.
        jump: k(A::Jump) || g.input.jump,
        crouch: down(A::Low),
        sprint: down(A::Run),
    };

    if k(A::Pause) {
        g.paused = !g.paused;
    }
    if k(A::Step) {
        g.once = true;
        g.paused = true;
    }
    if k(A::Diagnostics) {
        g.diagnostics = !g.diagnostics;
    }
    if k(A::Grid) {
        g.edit.grid = if g.edit.grid > 0. { 0. } else { 0.25 };
    }

    if let Some((_, t)) = select_tool {
        g.change_tool(t);
    }
    if let Some((_, m)) = mode {
        g.mode(m);
    }
    if warp {
        g.teleport();
    }

    let mut delta = motion.delta * g.settings.sensitivity;
    if g.settings.invert_y {
        delta.y = -delta.y;
    }

    let mut turn = true;
    if let Some(grip) = &mut g.sim.grip {
        if rotate {
            grip.rotate(
                &g.sim.scene.player,
                -delta.x * 2.,
                -delta.y * 2.,
                scroll * 0.14,
            );
            turn = false;
        } else {
            grip.scroll(scroll);
        }
        if keys.just_released(g.settings.key(A::Rotate)) && snap {
            grip.snap_rotation(15f32.to_radians());
        }
    } else if g.tool == Tool::Place {
        if rotate {
            turn = false;
            let q = Quat::from_rotation_y(-delta.x * 2.)
                * Quat::from_rotation_x(-delta.y * 2.)
                * Quat::from_rotation_z(scroll * 0.16);
            g.edit.rotation = (q * g.edit.rotation).normalize();
        } else if snap {
            g.edit.range = (g.edit.range + scroll).clamp(1.5, 32.);
        } else if scroll != 0. {
            g.edit.rotation =
                (Quat::from_rotation_y(scroll * 15f32.to_radians()) * g.edit.rotation).normalize();
        }

        if just(ArrowLeft) || just(ArrowRight) {
            let angle = if just(ArrowLeft) { 1. } else { -1. };
            g.edit.rotation = (g.edit.rotation
                * Quat::from_rotation_z(angle * std::f32::consts::FRAC_PI_2))
            .normalize();
        }
        if just(ArrowUp) || just(ArrowDown) {
            let angle = if just(ArrowUp) { 1. } else { -1. };
            g.edit.rotation = (g.edit.rotation
                * Quat::from_rotation_x(angle * std::f32::consts::FRAC_PI_2))
            .normalize();
        }
    }

    if turn {
        g.sim.scene.player.look(delta.x, delta.y);
    }
    if g.sim.scene.player.mode == Mode::Spectator {
        return;
    }

    if select {
        if let Some(id) = g.target() {
            g.edit.toggle(id);
        } else {
            g.edit.selected.clear();
        }
    }
    if freeze {
        g.freeze();
    }
    if erase {
        g.delete(g.chosen());
    }
    if use_action && let Some(id) = g.target() {
        g.activate(id);
    }

    g.hand(
        mouse.just_pressed(MouseButton::Left),
        mouse.just_pressed(MouseButton::Right),
    );
}
