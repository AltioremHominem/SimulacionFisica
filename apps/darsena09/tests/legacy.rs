//! Documento generado por Dársena 09 antes de la extracción del motor.
use simulacion::{
    maps::Map,
    persistence::{decode, encode},
    simulation::{Scene, Simulation},
};

#[test]
fn load_original_scene_and_resume() {
    let bytes = include_bytes!("fixtures/station-v1.json");
    let scene: Scene = decode(bytes).unwrap();
    assert_eq!(scene.map, Map::Station);
    assert_eq!(encode(&scene).unwrap(), bytes);
    let mut sim = Simulation::new(scene);
    for _ in 0..120 {
        sim.step_bodies(0.);
    }
    assert_eq!(sim.recoveries, 0);
    assert!((sim.scene.elapsed - 3.5).abs() < 1e-4);
}
