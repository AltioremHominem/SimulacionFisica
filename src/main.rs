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
    if has("--estres") {
        stress::headless();
        return;
    }
    let map = if has("--taller") {
        Map::Works
    } else if has("--retos") {
        Map::Trials
    } else {
        Map::Pier
    };
    let capture = has("--captura");
    let mut state = Game::new(map);
    if has("--menu") {
        state.open(Page::Catalog, false);
    }
    if has("--inspector") {
        state.open(Page::Inspect, false);
    }
    if has("--ensamble") {
        state.open(Page::Build, false);
    }
    if has("--mundo") {
        state.open(Page::World, false);
    }
    let mut benchmark = stress::Bench::default();
    let measure = has("--rendimiento");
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
        gallery: has("--galeria"),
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
    let names = [
        "puerto",
        "catalogo",
        "conjuntos",
        "inspector",
        "ensamble",
        "mundo",
        "archivos",
        "ajustes",
        "ayuda",
        "taller",
        "retos",
        "previsualizacion",
        "agarre",
    ];
    if run.frame == if run.index == 0 { 50 } else { 12 } {
        let _ = std::fs::create_dir_all("capturas");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("capturas/{}.png", names[run.index])))
            .observe(
                |_: Trigger<bevy::render::view::screenshot::ScreenshotCaptured>,
                 mut run: ResMut<Run>| run.done = true,
            );
    }
    if run.done && run.gallery && run.index + 1 < names.len() {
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
            _ => {}
        }
        game.message_time = 0.;
    }
    if run.done || run.frame > 450 {
        exit.send(AppExit::Success);
    }
}
