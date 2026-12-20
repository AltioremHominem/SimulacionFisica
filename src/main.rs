mod audio;
mod instrument;
mod stress;
use bevy_egui::EguiPlugin;
mod controls;
mod game;
mod geometry;
mod interface;
mod view;
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use controls::control;
use game::{Game, Page};
use simulacion::maps::Map;

fn simulate(
    mut game: ResMut<Game>,
    time: Res<Time<Real>>,
    mut benchmark: ResMut<stress::Bench>,
    window: Single<&Window>,
    mut exit: EventWriter<AppExit>,
) {
    if benchmark.active {
        stress::graphical(&mut game, &mut benchmark, &window, &mut exit);
        return;
    }
    game.sim.events.clear();
    game.simulate(time.delta_secs());
}

#[derive(Resource, Default)]
struct Run {
    capture: bool,
    measure: bool,
    frame: u32,
    done: bool,
    gallery: bool,
    index: usize,
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let has = |s: &str| args.iter().any(|a| a == s);
    if has("--ayuda") || has("--help") || has("-h") {
        println!(
            "Dársena 09 · Taller de física
Uso: simulacion [opciones]
  --taller | --retos     Iniciar en la nave o en el patio (por defecto, muelle)
  --estacion | --luna    Iniciar en la estación espacial o la colonia lunar
  --menu | --inspector | --ensamble | --mundo
                         Abrir una pestaña al iniciar
  --silencio             Desactivar el audio
  --captura              Guardar la vista inicial en capturas/ y salir
  --galeria              Capturar los mapas y las herramientas y salir
  --estres               Medir la simulación sin ventana
  --rendimiento          Medir la simulación y los cuadros con ventana
En el juego, pulsa H para consultar la guía y Tab para abrir el catálogo."
        );
        return;
    }
    if has("--estres") {
        stress::headless();
        return;
    }
    let measure = has("--rendimiento");
    let gallery = !measure && has("--galeria");
    let capture = gallery || (!measure && has("--captura"));
    let map = if gallery || measure {
        Map::Pier
    } else if has("--taller") {
        Map::Works
    } else if has("--retos") {
        Map::Trials
    } else if has("--estacion") {
        Map::Station
    } else if has("--luna") {
        Map::Moon
    } else {
        Map::Pier
    };
    let mut state = Game::new(map);
    if !gallery && !measure {
        for (flag, page) in [
            ("--mundo", Page::World),
            ("--ensamble", Page::Build),
            ("--inspector", Page::Inspect),
            ("--menu", Page::Catalog),
        ] {
            if has(flag) {
                state.open(page, false);
                break;
            }
        }
    }
    let mut benchmark = stress::Bench::default();
    if measure {
        benchmark.start(&mut state.sim);
        state.settings = simulacion::settings::Settings::default();
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Dársena 09   /   Taller de física".into(),
            present_mode: if measure {
                bevy::window::PresentMode::AutoNoVsync
            } else {
                bevy::window::PresentMode::AutoVsync
            },
            resolution: (1280f32, 720f32).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin)
    .insert_resource(state)
    .insert_resource(benchmark)
    .insert_resource(audio::Audio::start(
        !capture && !measure && !has("--silencio"),
    ))
    .insert_resource(Run {
        capture,
        measure,
        gallery,
        ..default()
    })
    .add_systems(
        Update,
        (
            control,
            simulate,
            audio::feedback,
            interface::draw,
            capture_run,
        )
            .chain(),
    );
    view::install(&mut app);
    instrument::install(&mut app);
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

fn capture_run(
    mut game: ResMut<Game>,
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut exit: EventWriter<AppExit>,
) {
    if !run.capture {
        return;
    }
    run.frame += 1;
    const LAST_VIEW: usize = 14;
    if run.frame == if run.index == 0 { 50 } else { 12 } {
        let name = match run.index {
            2 => "conjuntos",
            11 => "previsualizacion",
            12 => "agarre",
            _ if game.panel.open => match game.panel.page {
                Page::Catalog => "catalogo",
                Page::Inspect => "inspector",
                Page::Build => "ensamble",
                Page::World => "mundo",
                Page::Files => "archivos",
                Page::Settings => "ajustes",
                Page::Help => "ayuda",
            },
            _ => match game.sim.scene.map {
                Map::Pier => "puerto",
                Map::Works => "taller",
                Map::Trials => "retos",
                Map::Station => "estacion",
                Map::Moon => "luna",
            },
        };
        let _ = std::fs::create_dir_all("capturas");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("capturas/{name}.png")))
            .observe(
                |_: Trigger<bevy::render::view::screenshot::ScreenshotCaptured>,
                 mut run: ResMut<Run>| run.done = true,
            );
    }
    if run.done && run.gallery && run.index < LAST_VIEW {
        run.done = false;
        run.frame = 0;
        run.index += 1;
        match run.index {
            1 => game.open(Page::Catalog, false),
            2 => game.panel.category = 5,
            3 => game.open(Page::Inspect, false),
            4 => game.open(Page::Build, false),
            5 => game.open(Page::World, false),
            6 => game.open(Page::Files, false),
            7 => game.open(Page::Settings, false),
            8 => game.open(Page::Help, false),
            9 => {
                game.panel.open = false;
                game.map(Map::Works);
            }
            10 => game.map(Map::Trials),
            11 => {
                game.map(Map::Pier);
                game.sim.scene.player.pitch = -0.47;
                game.change_tool(simulacion::tools::Tool::Place);
            }
            12 => {
                game.map(Map::Pier);
                game.hand(false, true);
            }
            13 => game.map(Map::Station),
            14 => game.map(Map::Moon),
            _ => {}
        }
        game.message_time = 0.;
    }
    if run.done || run.frame > 450 {
        exit.send(AppExit::Success);
    }
}
