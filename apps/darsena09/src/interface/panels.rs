use super::*;
use bevy::math::{Quat, Vec3};
use simulacion::{
    Id as BodyId,
    construction::{Assembly, LinkKind, Tuning},
    editor::Axis,
    maps::{Map, TASKS},
    materials::Material,
    model::{Body, Kind, Shape as BodyShape},
    persistence,
    player::Mode,
    settings::Settings,
    simulation::{MAX_OBJECTS, Scene},
    tools::Tool,
};

pub(super) fn page(ui: &mut Ui, g: &mut Game, page: Page) {
    match page {
        Page::Build => build(ui, g),
        Page::Inspect => inspect(ui, g),
        Page::World => world(ui, g),
        Page::Files => files(ui, g),
        Page::Settings => options(ui, g),
        Page::Help => help(ui, g),
        Page::Catalog => {}
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(5.);
    ui.label(RichText::new(text).color(GOLD).size(18.).strong());
    ui.add_space(2.);
}

fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).color(SOFT).size(14.));
}

fn chip(ui: &mut Ui, text: impl Into<String>, active: bool) -> bool {
    ui.add(
        Button::new(RichText::new(text.into()).color(if active { BLACK } else { LIT }))
            .fill(if active { AQUA } else { CARD }),
    )
    .clicked()
}

fn slider(ui: &mut Ui, name: &str, x: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.add_sized([125., 25.], Label::new(name));
        ui.spacing_mut().slider_width = (ui.available_width() - 70.).clamp(65., 250.);
        ui.add(Slider::new(x, range).max_decimals(2));
    });
}

fn tune(ui: &mut Ui, k: LinkKind, t: &mut Tuning) {
    if k.can_drive() {
        ui.checkbox(&mut t.motor, "Motorizar unión");
        if t.motor {
            slider(
                ui,
                if k == LinkKind::Slider {
                    "Velocidad · m/s"
                } else {
                    "Velocidad · rad/s"
                },
                &mut t.speed,
                if k == LinkKind::Slider {
                    0.1..=12.
                } else {
                    -24.0..=24.
                },
            );
            slider(
                ui,
                if k == LinkKind::Slider {
                    "Fuerza · N"
                } else {
                    "Par · N·m"
                },
                &mut t.torque,
                1.0..=8000.,
            );
            slider(ui, "Amortiguación", &mut t.damping, 0.1..=160.);
        }
        if k == LinkKind::Slider {
            slider(ui, "Recorrido · m", &mut t.limit, 0.1..=12.);
        } else {
            slider(ui, "Tope · rad", &mut t.limit, 0.0..=std::f32::consts::PI);
            hint(ui, "Tope cero permite giro libre.");
        }
    }
    if k == LinkKind::Spring {
        slider(ui, "Rigidez · N/m", &mut t.stiffness, 1.0..=5000.);
        slider(ui, "Amortiguación", &mut t.damping, 0.0..=200.);
    }
    if k != LinkKind::Signal {
        slider(ui, "Rotura · N equiv.", &mut t.breaking, 0.0..=20000.);
        hint(ui, "Con rotura en cero, la unión no cede por sobrecarga.");
    }
}

fn history(ui: &mut Ui, g: &mut Game) {
    let (back, next) = g.edit.history();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(back > 0, Button::new(format!("Deshacer  ·  {back}")))
            .clicked()
        {
            g.history(false);
        }
        if ui
            .add_enabled(next > 0, Button::new(format!("Rehacer  ·  {next}")))
            .clicked()
        {
            g.history(true);
        }
    });
}

fn snap(ui: &mut Ui, g: &mut Game) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Cuadrícula");
        for size in [0., 0.1, 0.25, 0.5, 1.] {
            if chip(
                ui,
                if size == 0. {
                    "Libre".into()
                } else {
                    format!("{size} m")
                },
                g.edit.grid == size,
            ) {
                g.edit.grid = size;
            }
        }
    });
}

fn build(ui: &mut Ui, g: &mut Game) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "Unir dos piezas");
        hint(ui, "Elige una herramienta y haz clic primero en la base y después en la pieza móvil. Clic derecho cancela la elección.");
        ui.horizontal_wrapped(|ui| {
            for kind in LinkKind::ALL {
                if chip(ui, kind.name(), kind == g.edit.joint) {
                    g.edit.joint = kind;
                    g.edit.anchor = None;
                    g.edit.tuning.motor = kind == LinkKind::Axle;
                    g.edit.tuning.limit = if kind == LinkKind::Slider { 2. } else { 0. };
                }
            }
        });
        ui.add_space(8.);
        let info = match g.edit.joint {
            LinkKind::Weld => "Fija la posición y la orientación relativas. Prueba a soldar un impulsor a una placa.",
            LinkKind::Hinge => "Gira sobre el primer punto de contacto. Útil para puertas y palancas.",
            LinkKind::Axle => "El eje atraviesa el centro de la segunda pieza. Fija la base, añade una rueda libre y pulsa E para girar.",
            LinkKind::Slider => "Permite desplazarse en un eje. Con motor, E alterna avance y retorno.",
            LinkKind::Ball => "Permite que ambas piezas giren alrededor del primer punto de contacto.",
            LinkKind::Rope => "Limita la separación de los centros. Permite que se acerquen.",
            LinkKind::Spring => "Recupera la distancia inicial con amortiguación. Prueba a cambiar la masa.",
            LinkKind::Distance => "Mantiene constante la distancia entre centros y permite el giro.",
            LinkKind::Signal => {
                "Empieza por un pulsador, interruptor, sensor o temporizador. Termina en un \
                 motor, impulsor, campo, barril explosivo o pieza motorizada."
            }
        };
        hint(ui, info);
        ui.add_space(6.);
        if button(ui, format!("Usar {}", g.edit.joint.name()), GOLD) {
            g.change_tool(Tool::Build);
            g.close();
        }
        ui.separator();
        title(ui, "Edición");
        ui.horizontal_wrapped(|ui| {
            for t in [Tool::Gravity, Tool::Precision, Tool::Salvage] {
                if chip(ui, t.name(), g.tool == t) {
                    g.change_tool(t);
                    g.close();
                }
            }
        });
        snap(ui, g);
        history(ui, g);

        let ui = &mut cols[1];
        title(ui, "Parámetros de la nueva unión");
        if g.edit.joint.can_drive() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Eje");
                for axis in Axis::ALL {
                    if chip(ui, axis.label(), g.edit.axis == axis) {
                        g.edit.axis = axis;
                    }
                }
            });
            hint(ui, "Cara usa la normal de la base. X, Y y Z usan ejes del mundo.");
        }
        if g.edit.joint == LinkKind::Signal {
            hint(ui, "Ejemplo rápido");
            hint(ui, "1   Coloca un interruptor y un impulsor.");
            hint(ui, "2   Enlaza ambos en ese orden con Señal.");
            hint(ui, format!("3   Pulsa {} en el interruptor para activar el empuje.", g.settings.key_label(Action::Use)));
        }
        tune(ui, g.edit.joint, &mut g.edit.tuning);
        if ui.button("Restaurar parámetros").clicked() {
            g.edit.tuning = Tuning {
                motor: g.edit.joint == LinkKind::Axle,
                ..Tuning::default()
            };
        }
    });
}

fn properties(ui: &mut Ui, b: &mut Body) {
    ui.horizontal_wrapped(|ui| {
        for mat in Material::ALL {
            if chip(ui, mat.properties().label, b.material == mat) {
                b.apply_material(mat);
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Pintura");
        ui.color_edit_button_srgb(&mut b.color);
        if ui.button("Color del material").clicked() {
            b.color = b.material.properties().color;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Masa");
        ui.add(
            DragValue::new(&mut b.mass)
                .range(0.1..=5000.)
                .speed(0.15)
                .suffix(" kg"),
        );
        if ui.button("Usar densidad").clicked() {
            b.mass = (b.volume() * b.material.properties().density).clamp(0.1, 5000.);
        }
        ui.label(format!("{:.0} kg/m³", b.mass / b.volume()));
    });
    let shape = b.kind.spec().shape;
    ui.horizontal_wrapped(|ui| {
        ui.label("Tamaño · m");
        for (i, name) in ["X ", "Y ", "Z "].into_iter().enumerate() {
            if i > 0 && shape == BodyShape::Ball
                || i == 2 && matches!(shape, BodyShape::Cylinder | BodyShape::Capsule)
            {
                continue;
            }
            ui.add(
                DragValue::new(&mut b.size[i])
                    .range(0.06..=16.)
                    .speed(0.015)
                    .prefix(name)
                    .max_decimals(2),
            );
        }
    });
    b.normalize_size();
    slider(ui, "Fricción", &mut b.friction, 0.0..=2.);
    slider(ui, "Restitución", &mut b.bounce, 0.0..=1.);
    slider(ui, "Resistencia · m/s", &mut b.strength, 0.0..=35.);
    if b.kind == Kind::ExplosiveDrum {
        slider(ui, "Mecha · s", &mut b.power, 0.25..=6.);
        hint(
            ui,
            "Con resistencia cero, los golpes no lo encienden. Cortar la señal no apaga la mecha.",
        );
    } else if b.strength == 0. {
        hint(ui, "Sin fractura por impacto");
    }
    match b.kind {
        Kind::Thruster => slider(ui, "Empuje · N", &mut b.power, 5.0..=5000.),
        Kind::Timer => slider(ui, "Periodo · s", &mut b.power, 0.1..=30.),
        Kind::Button => slider(ui, "Pulso · s", &mut b.power, 0.1..=15.),
        Kind::Sensor => slider(ui, "Radio · m", &mut b.power, 0.25..=18.),
        Kind::Magnet => slider(ui, "Campo · m/s²", &mut b.power, 0.1..=60.),
        Kind::Motor => slider(ui, "Giro libre · rad/s", &mut b.power, 0.1..=40.),
        _ => {}
    }
}

fn apply_properties(b: &mut Body, old: &Body, new: &Body) {
    if old.material != new.material {
        b.apply_material(new.material);
    }
    if old.color != new.color {
        b.color = new.color;
    }
    if old.mass != new.mass {
        b.mass = new.mass;
    }
    if old.friction != new.friction {
        b.friction = new.friction;
    }
    if old.bounce != new.bounce {
        b.bounce = new.bounce;
    }
    if old.strength != new.strength {
        b.strength = new.strength;
    }
    if old.power != new.power && b.kind == new.kind {
        b.power = new.power;
    }
    if old.size != new.size {
        let bottom = b.pose.pos.y - b.support(Vec3::Y);
        b.size = new.size;
        b.normalize_size();
        b.pose.pos.y = bottom + b.support(Vec3::Y) + 0.012;
    }
}

fn inspect(ui: &mut Ui, g: &mut Game) {
    let target = g
        .panel
        .target
        .filter(|id| g.sim.scene.parts.bodies.contains_key(id))
        .or_else(|| g.edit.selected.first().copied());
    let Some(id) = target else {
        title(ui, "Inspector de piezas");
        hint(
            ui,
            format!(
                "Apunta a un objeto y pulsa {}. Para editar varios a la vez márcalos con {}.",
                g.settings.key_label(Action::Inspect),
                g.settings.key_label(Action::Select)
            ),
        );
        history(ui, g);
        return;
    };
    let b = g.sim.scene.parts.bodies[&id].clone();
    if !g.edit.selected.is_empty() && !g.edit.selected.contains(&id) {
        g.panel.target = g.edit.selected.first().copied();
        return;
    }
    let ids = g.chosen();
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(
            ui,
            &format!(
                "{}   /   #{id}   ·   {} en edición",
                b.kind.spec().name,
                ids.len()
            ),
        );
        hint(
            ui,
            format!(
                "Posición   {:.2}    {:.2}    {:.2} m     ·     {:.2} m/s",
                b.pose.pos.x,
                b.pose.pos.y,
                b.pose.pos.z,
                b.vel.length()
            ),
        );
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "Toda la construcción", false) {
                g.edit.select_connected(&g.sim, id);
            }
            if ui.button("Solo esta pieza").clicked() {
                g.edit.selected.clear();
            }
        });
        if g.panel.body_edit.as_ref().is_some_and(|(k, _)| *k != id) {
            g.panel.body_edit = None;
        }
        let (_, draft) = g.panel.body_edit.get_or_insert_with(|| (id, b.clone()));
        properties(ui, draft);
        let new = draft.clone();
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Aplicar cambios", GOLD) {
                let result = g
                    .edit
                    .modify(&mut g.sim, &ids, |x| apply_properties(x, &b, &new));
                if result.is_ok() {
                    g.panel.body_edit = None;
                }
                g.report(result, "Propiedades actualizadas");
            }
            if ui.button("Descartar").clicked() {
                g.panel.body_edit = None;
            }
            if ui
                .button(if b.frozen { "Liberar" } else { "Fijar" })
                .clicked()
            {
                g.freeze();
            }
        });
        hint(
            ui,
            "Se aplican los campos modificados a la selección. La altura se ajusta desde la base.",
        );

        let ui = &mut cols[1];
        title(ui, "Transformar");
        snap(ui, g);
        let step = if g.edit.grid > 0. { g.edit.grid } else { 0.1 };
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                let axis = [Vec3::X, Vec3::Y, Vec3::Z][i];
                for sign in [-1., 1.] {
                    if ui
                        .small_button(format!("{}{}", if sign > 0. { "+" } else { "−" }, name))
                        .clicked()
                    {
                        let r =
                            g.edit
                                .move_group(&mut g.sim, &ids, axis * step * sign, Quat::IDENTITY);
                        g.report(r, "Posición actualizada");
                    }
                }
                if ui
                    .small_button(format!("↻ {name}"))
                    .on_hover_text("Girar 15 grados")
                    .clicked()
                {
                    let r = g.edit.move_group(
                        &mut g.sim,
                        &ids,
                        Vec3::ZERO,
                        Quat::from_axis_angle(axis, 15f32.to_radians()),
                    );
                    g.report(r, "Giro aplicado");
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Activar").clicked() {
                g.activate(id);
            }
            if ui.button("Copiar").clicked() {
                g.copy(false);
            }
            if ui.button("Duplicar").clicked() {
                g.copy(true);
            }
            if button(ui, "Borrar", CORAL) {
                g.delete(ids.clone());
            }
        });
        history(ui, g);
        title(ui, "Uniones de la pieza");
        links(ui, g, id);
    });
}

fn links(ui: &mut Ui, g: &mut Game, id: BodyId) {
    let options: Vec<_> = g
        .sim
        .scene
        .parts
        .links
        .iter()
        .filter(|(_, l)| l.a == id || l.b == id)
        .map(|(&key, l)| (key, l.clone()))
        .collect();
    if options.is_empty() {
        hint(ui, "Sin uniones. Elige una herramienta en Ensamble.");
        if button(ui, "Ir a Ensamble", AQUA) {
            g.panel.page = Page::Build;
        }
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (key, l) in &options {
            if chip(
                ui,
                format!("{} · #{key}", l.kind.name()),
                g.panel.link_edit.as_ref().is_some_and(|(k, _)| k == key),
            ) {
                g.panel.link_edit = Some((*key, l.clone()));
            }
        }
    });
    let (key, l) = g.panel.link_edit.get_or_insert_with(|| options[0].clone());
    let key = *key;
    if !options.iter().any(|x| x.0 == key) {
        g.panel.link_edit = None;
        return;
    }
    hint(
        ui,
        format!(
            "#{}  /  #{}    ·    Carga estimada {:.1} N equiv.",
            l.a,
            l.b,
            g.sim.physics.load(key)
        ),
    );
    if l.kind.spans() && l.kind != LinkKind::Signal {
        slider(ui, "Longitud · m", &mut l.length, 0.05..=40.);
    }
    tune(ui, l.kind, &mut l.tune);
    let edited = l.clone();
    ui.horizontal_wrapped(|ui| {
        if edited.kind != LinkKind::Signal && button(ui, "Actualizar unión", AQUA) {
            g.edit.remember(&g.sim.scene);
            g.sim.physics.update_link(key, &edited);
            g.sim.scene.parts.links.insert(key, edited);
            g.say("Unión actualizada");
        }
        if ui.button("Desconectar").clicked() {
            let result = g.edit.unlink(&mut g.sim, key);
            g.panel.link_edit = None;
            g.report(result, "Unión retirada");
        }
    });
}

fn world(ui: &mut Ui, g: &mut Game) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "Mapa y movimiento");
        for map in Map::ALL {
            ui.horizontal_wrapped(|ui| {
                if chip(
                    ui,
                    format!("{:?}   {}", map.shortcut(), map.name()),
                    g.sim.scene.map == map,
                ) {
                    g.map(map);
                    g.close();
                }
                hint(ui, map.description());
            });
        }
        hint(
            ui,
            "Elegir un mapa reinicia su contenido. Ctrl+Z recupera el estado anterior.",
        );
        ui.horizontal_wrapped(|ui| {
            for m in [Mode::Walk, Mode::Fly, Mode::Noclip, Mode::Spectator] {
                if chip(ui, m.name(), g.sim.scene.player.mode == m) && g.sim.scene.player.mode != m
                {
                    g.mode(m);
                    g.close();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Regresar al inicio").clicked() {
                g.sim.scene.player = g.sim.scene.map.spawn();
                g.sim.grip = None;
                g.close();
            }
            if ui.button("Teletransporte").clicked() {
                g.teleport();
                g.close();
            }
        });
        title(ui, "Limpiar");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Fragmentos").clicked() {
                let ids = g
                    .sim
                    .scene
                    .parts
                    .bodies
                    .iter()
                    .filter(|(_, b)| b.kind == Kind::Shard)
                    .map(|(&id, _)| id)
                    .collect();
                g.delete(ids);
            }
            if ui.button("Selección").clicked() {
                g.delete(g.edit.selected.clone());
            }
            if button(ui, "Vaciar mapa", CORAL) {
                g.delete(g.sim.scene.parts.bodies.keys().copied().collect());
            }
        });
        history(ui, g);

        let ui = &mut cols[1];
        title(ui, "Simulación");
        slider(ui, "Gravedad · m/s²", &mut g.sim.scene.gravity, -20.0..=40.);
        ui.horizontal_wrapped(|ui| {
            for (val, name) in [
                (0., "Cero"),
                (Map::Moon.gravity(), "Luna"),
                (
                    -engine_physics::SimulationConfig::DEFAULT.gravity.y,
                    "Tierra",
                ),
                (19.62, "Doble"),
            ] {
                if chip(ui, name, g.sim.scene.gravity == val) {
                    g.sim.scene.gravity = val;
                }
            }
        });
        slider(ui, "Ritmo", &mut g.sim.scene.rate, 0.05..=2.);
        ui.horizontal_wrapped(|ui| {
            if chip(ui, if g.paused { "Continuar" } else { "Pausar" }, g.paused) {
                g.paused = !g.paused;
            }
            if ui.button("Un paso").clicked() {
                g.paused = true;
                g.once = true;
                g.close();
            }
            if ui.button("Tiempo real").clicked() {
                g.sim.scene.rate = 1.;
                g.paused = false;
            }
        });
        let n = g.sim.scene.parts.bodies.len();
        let min = n.max(g.sim.scene.parts.links.len().div_ceil(4)).max(1);
        ui.add(Slider::new(&mut g.sim.scene.limit, min..=MAX_OBJECTS).text("Límite de piezas"));
        ui.checkbox(&mut g.diagnostics, "Mostrar fuerzas, cargas y tiempos");
        hint(
            ui,
            "El menú pausa la física. Al cerrarlo se restaura el ritmo elegido.",
        );
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Volver al juego", GOLD) {
                g.close();
            }
            if ui.button("Guardar y salir").clicked() {
                let path = persistence::path::<Scene>(g.panel.slot);
                match persistence::save(&path, &g.sim.scene) {
                    Ok(()) => g.panel.exit = true,
                    Err(e) => g.say(format!("No se guardó · {e}")),
                }
            }
            if ui.button("Salir sin guardar").clicked() {
                g.panel.exit = true;
            }
        });
    });
}

fn files(ui: &mut Ui, g: &mut Game) {
    title(ui, "Archivos locales");
    hint(
        ui,
        "Elige una ranura. Guardar conserva la versión anterior en un archivo .bak. Cargar una escena se puede deshacer.",
    );
    ui.horizontal_wrapped(|ui| {
        for i in 1..=6 {
            if chip(ui, format!("Ranura {i}"), g.panel.slot == i) {
                g.panel.slot = i;
            }
        }
    });
    ui.separator();
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "Escena completa");
        let path = persistence::path::<Scene>(g.panel.slot);
        ui.monospace(path.display().to_string());
        hint(ui, if path.exists() { "Hay una partida guardada." } else { "Ranura libre." });
        hint(ui, "Incluye mapa, jugador, retos, velocidades, parámetros del mundo, conexiones y dispositivos.");
        ui.horizontal_wrapped(|ui| {
            if button(ui, "F5   Guardar escena", GOLD) {
                g.save_scene();
            }
            if ui.add_enabled(path.exists(), Button::new("F9   Cargar")).clicked() {
                g.load_scene(false);
            }
        });
        if ui
            .add_enabled(persistence::backup(&path).exists(), Button::new("Recuperar versión anterior"))
            .clicked()
        {
            g.load_scene(true);
        }

        let ui = &mut cols[1];
        title(ui, "Construcción");
        let path = persistence::path::<Assembly>(g.panel.slot);
        ui.monospace(path.display().to_string());
        hint(ui, if path.exists() { "Hay un conjunto guardado." } else { "Ranura libre." });
        hint(ui, "Exporta la selección o todo lo conectado a la pieza apuntada. Al importar, elige dónde colocarlo.");
        ui.horizontal_wrapped(|ui| {
            if button(ui, "F6   Exportar", AQUA) {
                g.save_kit();
            }
            if ui.add_enabled(path.exists(), Button::new("F7   Importar")).clicked() {
                g.load_kit(false);
            }
        });
        if ui
            .add_enabled(persistence::backup(&path).exists(), Button::new("Importar versión anterior"))
            .clicked()
        {
            g.load_kit(true);
        }
    });
    ui.separator();
    title(ui, "Compartir");
    hint(
        ui,
        "Para intercambiar un conjunto, copia su JSON a una ranura libre de la carpeta partidas del otro equipo. El archivo conserva las uniones y el estado de los mandos.",
    );
}

fn options(ui: &mut Ui, g: &mut Game) {
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "Vista y respuesta");
        let s = &mut g.settings;
        slider(ui, "Campo visual · °", &mut s.fov, 48.0..=105.);
        let mut gain = s.sensitivity * 1000.;
        slider(ui, "Sensibilidad", &mut gain, 0.25..=10.);
        s.sensitivity = gain / 1000.;
        slider(ui, "Control aéreo", &mut s.air, 0.0..=15.);
        slider(ui, "Balanceo", &mut s.motion, 0.0..=1.);
        slider(ui, "Volumen", &mut s.volume, 0.0..=1.);
        slider(ui, "Escala del menú", &mut s.ui_scale, 0.75..=1.45);
        ui.checkbox(&mut s.invert_y, "Invertir eje vertical");
        ui.checkbox(&mut s.shadows, "Sombras dinámicas");
        ui.checkbox(&mut s.show_tool, "Mostrar herramienta en primera persona");
        ui.checkbox(&mut s.hints, "Mostrar pistas de uso");
        ui.checkbox(&mut s.swap_gravity, "Intercambiar clics en Gravedad");
        ui.checkbox(&mut s.swap_precision, "Intercambiar clics en Precisión");
        hint(ui, "La configuración, favoritos e historial se guardan al cerrar el menú.");
        if ui.button("Restaurar controles y vista").clicked() {
            g.settings = Settings {
                favorites: g.settings.favorites.clone(),
                recent: g.settings.recent.clone(),
                ..Settings::default()
            };
        }

        let ui = &mut cols[1];
        title(ui, "Controles");
        hint(ui, "Pulsa una tecla en la lista y luego su reemplazo. Si está en uso, se intercambian. Esc cancela.");
        Grid::new("controles")
            .num_columns(2)
            .min_col_width(122.)
            .striped(true)
            .show(ui, |ui| {
                for &a in Action::ALL {
                    ui.label(a.label());
                    let active = g.panel.binding == Some(a);
                    if chip(
                        ui,
                        if active {
                            "Pulsa una tecla".into()
                        } else {
                            g.settings.key_label(a)
                        },
                        active
                    ) {
                        g.panel.held = false;
                        g.panel.binding = Some(a);
                    }
                    ui.end_row();
                }
            });
    });
}

fn help(ui: &mut Ui, g: &mut Game) {
    let key = |a| g.settings.key_label(a);
    let use_key = key(Action::Use);
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        title(ui, "01   /   Mueve una caja");
        let (grab, launch) = if g.settings.swap_gravity {
            ("izquierdo", "derecho")
        } else {
            ("derecho", "izquierdo")
        };
        hint(
            ui,
            format!(
                "Pulsa {}. Usa el clic {grab} para atraer la caja del centro y repite para soltar. Muévela con la rueda. Mantén {} y mueve el ratón para girarla. Con el clic {launch} puedes lanzarla.",
                key(Action::Gravity),
                key(Action::Rotate)
            )
        );

        title(ui, "02   /   Prueba el taller");
        hint(
            ui,
            format!(
                "Mantén {} o pulsa Tab. En Conjuntos, elige Carrusel. Apunta al suelo libre y haz clic para colocarlo. Pulsa {use_key} en el interruptor. El clic derecho sale de colocación.",
                key(Action::Menu)
            )
        );

        title(ui, "03   /   Construye un rotor");
        hint(
            ui,
            format!(
                "Coloca un motor y fíjalo con {}. Añade una viga encima, sin fijar. En Ensamble elige Eje motorizado y el eje Y. Haz clic en el motor y después en la viga. Pulsa {use_key} para arrancar o frenar.",
                key(Action::Freeze)
            )
        );

        title(ui, "04   /   Modifica y guarda");
        hint(
            ui,
            format!(
                "Usa {} para seleccionar varias piezas y {} para editar. Sin selección, Ctrl+C copia el mecanismo apuntado. Ctrl+V lo coloca. Ctrl+Z deshace y Ctrl+Y rehace. F5 guarda y F9 carga.",
                key(Action::Select),
                key(Action::Inspect)
            )
        );

        title(ui, "05   /   Prueba una reacción en cadena");
        hint(
            ui,
            format!(
                "En el muelle, apunta al barril de franjas negras y ámbar. Pulsa {use_key} para \
                 encender la mecha o lánzalo contra una pared con Gravedad. Un barril cercano \
                 también puede estallar. Ctrl+Z deshace la activación."
            ),
        );

        let ui = &mut cols[1];
        title(ui, "Retos del patio   /   F3");
        for (i, task) in TASKS.iter().enumerate() {
            ui.label(RichText::new(format!("{}   {task}", i + 1)).color(AQUA));
        }
        hint(ui, "Para los dos primeros deja estable la carga durante 0,8 s, libre de la herramienta y sin fijarla. Se permiten objetos nuevos. Prueba rampas, una grúa o una solución propia.");

        title(ui, "Atajos útiles");
        for (keys, text) in [
            ("F1 / F2 / F3", "Muelle, nave y patio"),
            ("F10 / F12", "Estación espacial y colonia lunar"),
            ("Esc / Tab", "Mundo y catálogo"),
            ("Alt+A", "Seleccionar lo conectado"),
            ("Alt+D", "Duplicar y colocar"),
            ("F6 / F7", "Exportar e importar"),
            ("F8 / F11", "Ocultar interfaz y pantalla completa"),
            ("Flechas", "Girar 90° al colocar"),
            ("Mayús + rueda", "Alcance de colocación"),
            ("Mayús al soltar R", "Ajustar giro a 15°"),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(keys);
                hint(ui, text);
            });
        }
    });
}
