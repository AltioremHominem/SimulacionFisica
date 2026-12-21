use super::*;
use simulacion::{
    maps::{Map, STABLE_TIME, TASKS},
    model::Kind,
    player::Mode,
    tools::Tool,
};
use std::f32::consts::TAU;

fn box_fill(p: &Painter, r: Rect) {
    p.rect_filled(r, 6, Color32::from_rgba_unmultiplied(10, 22, 31, 228));
    p.rect_stroke(
        r,
        6,
        Stroke::new(1f32, Color32::from_white_alpha(43)),
        StrokeKind::Inside,
    );
}

fn symbol(p: &Painter, c: Pos2, tool: Tool, col: Color32) {
    let s = Stroke::new(1.8f32, col);
    let line = |a: f32, b: f32, x: f32, y: f32| {
        p.line_segment([c + vec2(a, b), c + vec2(x, y)], s);
    };
    match tool {
        Tool::Gravity => {
            p.circle_stroke(c, 7., s);
            p.circle_filled(c, 2.6, col);
            for i in 0..3 {
                let d = Vec2::angled(i as f32 * TAU / 3.);
                p.line_segment([c + d * 9., c + d * 12.], s);
            }
        }
        Tool::Precision => {
            for dx in [-1., 1.] {
                for dy in [-1., 1.] {
                    line(dx * 5., dy * 9., dx * 9., dy * 9.);
                    line(dx * 9., dy * 9., dx * 9., dy * 5.);
                }
            }
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::splat(8.)),
                1,
                s,
                StrokeKind::Middle,
            );
        }
        Tool::Build => {
            for x in [-6., 6.] {
                p.circle_stroke(c + vec2(x, -x * 0.68), 4.5, s);
            }
            line(-6., 4., 6., -4.);
        }
        Tool::Place => {
            for sign in [-1., 1.] {
                line(0., -10., sign * 9., -5.);
                line(sign * 9., -5., sign * 9., 5.);
                line(sign * 9., 5., 0., 10.);
                line(sign * 9., -5., 0., 0.);
            }
            line(0., 0., 0., 10.);
        }
        Tool::Salvage => {
            line(-7., -6., -6., 9.);
            line(7., -6., 6., 9.);
            line(6., 9., -6., 9.);
            line(-10., -6., 10., -6.);
            line(-4., -10., 4., -10.);
            for x in [-2., 2.] {
                line(x, -2., x, 5.);
            }
        }
    }
}

fn context(g: &Game) -> String {
    let key = |a| g.settings.key_label(a);
    if g.sim.scene.player.mode == Mode::Spectator {
        return format!("{}   Volver al jugador", key(Action::Camera));
    }
    let target = g.target();
    if let Some(id) = target
        && let Some(b) = g.sim.scene.parts.bodies.get(&id)
        && b.kind == Kind::ExplosiveDrum
        && matches!(g.tool, Tool::Gravity | Tool::Precision)
    {
        if b.timer > 0. && g.sim.grip.is_none() {
            return "Mecha encendida   ·   Aléjate".into();
        }
        let action = match g.tool {
            Tool::Gravity if !b.frozen => {
                if g.settings.swap_gravity {
                    "Der.   Lanzar"
                } else {
                    "Izq.   Lanzar"
                }
            }
            Tool::Precision if !b.frozen => {
                if g.settings.swap_precision {
                    "Der.   Sujetar / soltar"
                } else {
                    "Izq.   Sujetar / soltar"
                }
            }
            _ => {
                return format!(
                    "{}   Encender    /    {}   Liberar",
                    key(Action::Use),
                    key(Action::Freeze)
                );
            }
        };
        return if b.timer > 0. {
            format!("{action}   ·   Mecha encendida")
        } else {
            format!(
                "{}   Encender ({:.1} s)    /    {action}",
                key(Action::Use),
                b.power
            )
        };
    }
    if g.sim.grip.is_some() {
        return format!(
            "Rueda   Distancia     /     {} + ratón   Girar     /     {}   Fijar",
            key(Action::Rotate),
            key(Action::Freeze)
        );
    }
    if let Some(id) = target
        && (g.sim.scene.parts.bodies[&id].kind.is_device()
            || g.sim
                .scene
                .parts
                .links
                .values()
                .any(|l| (l.a == id || l.b == id) && l.tune.motor))
    {
        return format!(
            "{}   Activar     /     {}   Inspeccionar",
            key(Action::Use),
            key(Action::Inspect)
        );
    }
    match g.tool {
        Tool::Gravity => {
            if g.settings.swap_gravity {
                "Izq.   Atraer    /    Der.   Lanzar".into()
            } else {
                "Der.   Atraer    /    Izq.   Lanzar".into()
            }
        }
        Tool::Precision => format!(
            "{}    /    {}   Selección",
            if g.settings.swap_precision {
                "Der.   Sujetar   ·   Izq.   Fijar"
            } else {
                "Izq.   Sujetar   ·   Der.   Fijar"
            },
            key(Action::Select)
        ),
        Tool::Build => format!(
            "{}    /    {}",
            g.edit.joint.name(),
            if g.edit.anchor.is_some() {
                "Elige otra pieza"
            } else {
                "Elige la base"
            }
        ),
        Tool::Place => format!(
            "{}    /    Izq.   Colocar    /    Rueda   Girar",
            g.edit.entry.name()
        ),
        Tool::Salvage => "Izq.   Borrar pieza     /     Der.   Quitar unión".into(),
    }
}

fn fuse_warning(p: &Painter, screen: Rect, g: &Game) {
    let scene = &g.sim.scene;
    let center = screen.center();
    let eye = scene.player.eye();
    let warning = scene
        .parts
        .bodies
        .iter()
        .filter(|(_, b)| b.burning())
        .filter(|&(id, b)| {
            eye.distance_squared(b.pose.pos) < 100.
                || g.sim.grip.as_ref().is_some_and(|grip| grip.primary == *id)
        })
        .min_by(|(_, a), (_, b)| a.timer.total_cmp(&b.timer));
    if let Some((_, drum)) = warning {
        let distance = eye.distance(drum.pose.pos);
        let at = if screen.width() > 1020. && !g.paused {
            screen.center_top() + vec2(0., 42.)
        } else {
            center - vec2(0., 79.)
        };
        let rect = Rect::from_center_size(at, vec2(250., 37.));
        box_fill(p, rect);
        let color = if drum.timer < 1. { CORAL } else { GOLD };
        let line = rect.left_bottom() + vec2(6., -3.);
        let fraction = (drum.timer / drum.power).min(1.);
        p.line_segment(
            [line, line + vec2((rect.width() - 12.) * fraction, 0.)],
            Stroke::new(2f32, color),
        );
        mono(
            p,
            rect.center(),
            Align2::CENTER_CENTER,
            format!(
                "MECHA  {:.1} s    /    {:.1} m",
                drum.timer.max(0.1),
                distance
            ),
            15.,
            color,
        );
    }
}

pub(super) fn draw(ctx: &Context, g: &Game) {
    let p = &ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("hud")));
    let screen = ctx.screen_rect();
    let center = screen.center();
    let key = |a| g.settings.key_label(a);
    let header = Rect::from_min_size(screen.min + vec2(20., 19.), vec2(204., 56.));
    box_fill(p, header);
    mark(p, header.min + vec2(11., 10.), 36.);
    mono(
        p,
        header.min + vec2(59., 19.),
        Align2::LEFT_CENTER,
        "DÁRSENA  09",
        16.,
        LIT,
    );
    label(
        p,
        header.min + vec2(59., 38.),
        Align2::LEFT_CENTER,
        g.sim.scene.map.name(),
        14.,
        SOFT,
    );
    let corner = screen.right_top() + vec2(-20., 19.);
    let scene = &g.sim.scene;
    if scene.map == Map::Trials {
        let block = Rect::from_min_size(corner - vec2(345., 0.), vec2(345., 142.));
        box_fill(p, block);
        for (i, task) in TASKS.iter().enumerate() {
            let done = scene.trials.complete[i];
            let color = if done { AQUA } else { [GOLD, AQUA, CORAL][i] };
            let pt = block.min + vec2(15., 17. + 34. * i as f32);
            mono(
                p,
                pt,
                Align2::LEFT_CENTER,
                if done {
                    "✓".to_owned()
                } else {
                    format!("0{}", i + 1)
                },
                14.,
                color,
            );
            label(
                p,
                pt + vec2(30., 0.),
                Align2::LEFT_CENTER,
                task,
                14.,
                if done { AQUA } else { LIT },
            );
            let progress = if done {
                1.
            } else if i < 2 {
                scene.trials.stable[i] / STABLE_TIME
            } else {
                scene.trials.broken as f32 / 3.
            };
            let track = Rect::from_min_size(pt + vec2(30., 12.), vec2(285., 3.));
            p.rect_filled(track, 1, BORDER);
            if progress > 0. {
                let fill = vec2(track.width() * progress.min(1.), track.height());
                p.rect_filled(Rect::from_min_size(track.min, fill), 1, color);
            }
        }
        let finished = scene.trials.complete.iter().all(|&done| done);
        mono(
            p,
            block.left_bottom() + vec2(15., -19.),
            Align2::LEFT_CENTER,
            if finished {
                "3/3 cumplidos    F3 · Repetir patio".into()
            } else {
                format!(
                    "Carga {:.1} / 55 kg    Vidrio {} / 3",
                    g.sim.cargo_mass, scene.trials.broken
                )
            },
            13.,
            if finished { AQUA } else { GOLD },
        );
    } else if g.settings.hints {
        let shortcuts = Rect::from_min_size(corner - vec2(231., 0.), vec2(231., 37.));
        box_fill(p, shortcuts);
        mono(
            p,
            shortcuts.center(),
            Align2::CENTER_CENTER,
            format!(
                "[{}]  Taller   ·   [{}]  Guía",
                key(Action::Menu),
                key(Action::Tutorial)
            ),
            14.,
            LIT,
        );
    }
    if g.paused {
        let r = Rect::from_center_size(screen.center_top() + vec2(0., 38.), vec2(196., 34.));
        p.rect_filled(r, 4, GOLD);
        mono(
            p,
            r.center(),
            Align2::CENTER_CENTER,
            format!("PAUSA   /   {}  Seguir", key(Action::Pause)),
            14.,
            BLACK,
        );
    }
    let state = scene.player.mode;
    let accent = match g.tool {
        Tool::Gravity => GOLD,
        Tool::Salvage => CORAL,
        _ => AQUA,
    };
    if state != Mode::Spectator {
        fuse_warning(p, screen, g);
        let r = 7. + g.pulse * 5.;
        let hit = g.target();
        let col = if hit.is_some() { accent } else { LIT };
        p.circle_stroke(
            center,
            r,
            Stroke::new(3.8f32, Color32::from_black_alpha(155)),
        );
        p.circle_stroke(center, r, Stroke::new(1.7f32, col));
        p.circle_filled(center, 2.7, BLACK);
        p.circle_filled(center, 1.6, LIT);
        if let Some(id) = hit
            && g.tool != Tool::Place
        {
            let b = &scene.parts.bodies[&id];
            let info = format!(
                "{}   /   {:.1} kg{}",
                b.kind.spec().name,
                b.mass,
                if b.frozen { "   ·   FIJO" } else { "" }
            );
            let rect = Rect::from_center_size(
                center + vec2(0., 47.),
                vec2(22. + info.chars().count() as f32 * 7.6, 26.),
            );
            box_fill(p, rect);
            mono(p, rect.center(), Align2::CENTER_CENTER, info, 13., LIT);
        }
        let dock = Rect::from_min_size(screen.left_bottom() + vec2(20., -111.), vec2(274., 91.));
        box_fill(p, dock);
        label(
            p,
            dock.min + vec2(13., 19.),
            Align2::LEFT_CENTER,
            g.tool.name(),
            17.,
            LIT,
        );
        let mode = if !g.edit.selected.is_empty() {
            format!("{} marcadas", g.edit.selected.len())
        } else if g.edit.grid > 0. {
            format!("Paso {} m", g.edit.grid)
        } else {
            state.name().to_string()
        };
        mono(
            p,
            dock.right_top() + vec2(-12., 20.),
            Align2::RIGHT_CENTER,
            mode,
            13.,
            SOFT,
        );
        let tools = [
            (Tool::Gravity, Action::Gravity),
            (Tool::Precision, Action::Precision),
            (Tool::Build, Action::Build),
            (Tool::Place, Action::Spawn),
            (Tool::Salvage, Action::Remove),
        ];
        for (i, (t, a)) in tools.into_iter().enumerate() {
            let r = Rect::from_min_size(dock.min + vec2(11. + 51. * i as f32, 37.), vec2(47., 43.));
            let active = t == g.tool;
            let color = if active { BLACK } else { SOFT };
            p.rect_filled(r, 4, if active { accent } else { CARD });
            mono(
                p,
                r.min + vec2(4., 2.),
                Align2::LEFT_TOP,
                key(a),
                11.,
                color,
            );
            symbol(p, r.center() + vec2(3., 2.), t, color);
        }
    }
    let blocked = g.edit.preview.as_ref().and_then(|preview| preview.blocked);
    if g.settings.hints || blocked.is_some() || g.message_time > 0. {
        let hint = if g.message_time > 0. {
            g.notice.clone()
        } else if let Some(e) = blocked {
            e.into()
        } else {
            context(g)
        };
        let pos = if screen.width() < 1040. {
            screen.center_bottom() - vec2(0., 139.)
        } else {
            screen.center_bottom() - vec2(0., 43.)
        };
        let w = (hint.chars().count() as f32 * 7.5 + 32.).min(screen.width() - 40.);
        let r = Rect::from_center_size(pos, vec2(w, 36.));
        box_fill(p, r);
        label(
            p,
            r.center(),
            Align2::CENTER_CENTER,
            hint,
            15.,
            if blocked.is_some() {
                CORAL
            } else if g.message_time > 0. {
                GOLD
            } else {
                LIT
            },
        );
    }
    if g.diagnostics {
        let rect = Rect::from_min_size(header.left_bottom() + vec2(0., 8.), vec2(264., 103.));
        box_fill(p, rect);
        let stats = [
            format!(
                "{:>3.0} FPS   /   {:.2} ms por frame",
                1000. / g.frame_ms.max(0.01),
                g.frame_ms
            ),
            format!("Paso  {:.3} ms   /   {} Hz", g.step_ms, simulacion::HZ),
            format!(
                "{} piezas   ·   {} uniones",
                scene.parts.bodies.len(),
                scene.parts.links.len()
            ),
            format!(
                "v  {:.2} m/s    g  {:.2} m/s²",
                scene.player.vel.length(),
                scene.gravity
            ),
        ];
        for (i, line) in stats.iter().enumerate() {
            mono(
                p,
                rect.min + vec2(11., 17. + i as f32 * 22.),
                Align2::LEFT_CENTER,
                line,
                13.,
                AQUA,
            );
        }
    }
}
