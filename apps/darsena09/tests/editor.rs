use bevy::{input::keyboard::KeyCode, math::Vec3};
use simulacion::{
    catalog::{Entry, filtered},
    construction::{Assembly, LinkKind},
    editor::{Axis, Editor},
    kits::Kit,
    maps::Map,
    model::Kind,
    persistence::{Persist, backup, decode, encode, load, save},
    settings::{Action, Settings},
    simulation::{Scene, Simulation},
};
use std::fs;

fn sandbox() -> Simulation {
    let mut scene = Scene::new(Map::Pier);
    scene.parts = Assembly::default();
    scene.player.pitch = -0.42;
    Simulation::new(scene)
}

#[test]
fn round_trip_scenes_and_kits() {
    for map in Map::ALL {
        let mut sim = Simulation::new(Scene::new(map));
        for _ in 0..160 {
            sim.step_bodies(0.);
        }
        let scene = sim.scene;
        let bytes = encode(&scene).unwrap();
        let restored: Scene = decode(&bytes).unwrap();
        assert_eq!(restored.map, map);
        assert_eq!(restored.gravity, scene.gravity);
        assert_eq!(restored.player.mode, scene.player.mode);
        assert_eq!(restored.parts.bodies.len(), scene.parts.bodies.len());
        assert_eq!(restored.parts.links.len(), scene.parts.links.len());
        for (i, body) in &scene.parts.bodies {
            let other = &restored.parts.bodies[i];
            assert!(body.pose.pos.distance(other.pose.pos) < 1e-5);
            assert!(body.vel.distance(other.vel) < 1e-5);
            assert!(body.pose.rot.dot(other.pose.rot).abs() > 0.99999);
        }
        let mut sim = Simulation::new(restored);
        for _ in 0..20 {
            sim.step_bodies(0.);
        }
        assert_eq!(sim.recoveries, 0);
    }
    for kit in Kit::ALL {
        let a = kit.assemble();
        let b: Assembly = decode(&encode(&a).unwrap()).unwrap();
        assert_eq!(a.links.len(), b.links.len());
        assert_eq!(a.bodies.len(), b.bodies.len());
    }
}

#[test]
fn rejected_data_does_not_replace_a_good_save() {
    let dir = std::env::temp_dir().join(format!("darsena-09-test-{}", std::process::id()));
    let path = dir.join("test.json");
    let mut scene = Scene::new(Map::Pier);
    save(&path, &scene).unwrap();
    scene.gravity = 2.;
    save(&path, &scene).unwrap();
    let previous: Scene = load(&backup(&path)).unwrap();
    assert_eq!(previous.gravity, 9.81);
    scene.parts.bodies.get_mut(&1).unwrap().mass = f32::NAN;
    assert!(save(&path, &scene).is_err());
    let loaded: Scene = load(&path).unwrap();
    assert_eq!(loaded.gravity, 2.);
    fs::write(&path, b"{").unwrap();
    assert!(load::<Scene>(&path).is_err());
    save(&path, &loaded).unwrap();
    assert_eq!(load::<Scene>(&backup(&path)).unwrap().gravity, 9.81);
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, b"guardado incompleto").unwrap();
    assert!(save(&path, &previous).is_err());
    assert_eq!(load::<Scene>(&path).unwrap().gravity, 2.);
    fs::remove_file(temp).unwrap();
    fs::remove_file(backup(&path)).unwrap();
    fs::remove_file(&path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn invalid_links_versions_and_physics_are_rejected() {
    let mut a = Kit::Rotor.assemble();
    let bytes = encode(&a).unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["darsena"] = serde_json::json!(22);
    assert!(decode::<Assembly>(&serde_json::to_vec(&json).unwrap()).is_err());
    a.links.values_mut().next().unwrap().b = 555;
    assert!(a.validate().is_err());
    let mut s = Scene::new(Map::Works);
    s.parts.bodies.values_mut().next().unwrap().size.x = -0.9;
    assert!(s.validate().is_err());
}

#[test]
fn placement_copy_undo_and_clean() {
    let mut s = sandbox();
    let mut editor = Editor::default();
    editor.entry = Entry::Prefab(Kit::Rotor);
    let ids = editor.place(&mut s).unwrap();
    assert_eq!(ids.len(), 3);
    assert_eq!(editor.copy(&s, Some(ids[1])), Ok(3));
    s.scene.player.feet.x = 6.;
    editor.entry = Entry::Clipboard;
    let copied = editor.place(&mut s).unwrap();
    assert_eq!(s.scene.parts.links.len(), 4);
    assert!(
        s.scene
            .parts
            .connected(copied[0])
            .is_disjoint(&s.scene.parts.connected(ids[0]))
    );
    let all = s.scene.parts.bodies.keys().copied().collect();
    editor.delete(&mut s, &all).unwrap();
    assert_eq!(s.physics.world.collider_count(), s.site.fixtures.len());
    assert_eq!(s.physics.world.body_count(), 0);
    assert_eq!(s.physics.world.joint_count(), 0);
    editor.undo(&mut s).unwrap();
    assert_eq!(s.physics.world.body_count(), 6);
    assert_eq!(s.physics.world.joint_count(), 2);
    editor.redo(&mut s).unwrap();
    assert!(s.scene.parts.bodies.is_empty());
    editor.undo(&mut s).unwrap();
    editor.undo(&mut s).unwrap();
    assert_eq!(s.physics.world.body_count(), 3);
    editor
        .freeze(&mut s, &ids.into_iter().collect(), true)
        .unwrap();
    assert_eq!(editor.history().1, 0);
}

#[test]
fn build_activate_break_and_restore() {
    let mut s = sandbox();
    let mut ed = Editor::default();
    ed.entry = Entry::Part(Kind::Motor);
    ed.fixed = true;
    let base = ed.place(&mut s).unwrap()[0];
    s.scene.player.pitch = -0.36;
    let hit = s.hit().unwrap();
    assert_eq!(hit.id, base);
    ed.entry = Entry::Part(Kind::Beam);
    ed.fixed = false;
    let rotor = ed.place(&mut s).unwrap()[0];
    ed.joint = LinkKind::Axle;
    ed.axis = Axis::Y;
    ed.first(&s, hit).unwrap();
    let link = ed.second(&mut s, rotor).unwrap();
    assert_eq!(s.activate(base), Some(true));
    for _ in 0..150 {
        s.step_bodies(0.);
    }
    assert!(s.scene.parts.bodies[&rotor].spin.y > 2.);
    ed.unlink(&mut s, link).unwrap();
    assert_eq!(s.physics.world.joint_count(), 0);
    ed.undo(&mut s).unwrap();
    assert_eq!(s.physics.world.joint_count(), 1);
    assert!(s.scene.parts.links[&link].active);
}

#[test]
fn occupancy_and_object_limits() {
    let mut s = sandbox();
    let mut ed = Editor::default();
    ed.entry = Entry::Part(Kind::Block);
    let first = ed.place(&mut s).unwrap()[0];
    s.scene.player.feet.x = 2.;
    let second = ed.place(&mut s).unwrap()[0];
    let from = s.scene.parts.bodies[&first].pose;
    let to = s.scene.parts.bodies[&second].pose;
    assert!(
        ed.modify(&mut s, &[first].into_iter().collect(), |b| b.pose = to)
            .is_err()
    );
    assert_eq!(s.scene.parts.bodies[&first].pose, from);
    s.scene.limit = 2;
    assert!(ed.place(&mut s).is_err());
    s.scene.limit = 600;
    ed.entry = Entry::Part(Kind::Plane);
    s.scene.player.pitch = -1.54;
    assert!(ed.place(&mut s).is_err());
    assert_eq!(s.scene.parts.bodies.len(), 2);
}

#[test]
fn search_and_preferences() {
    assert_eq!(filtered(0, "piston", &[], &[]), [Entry::Part(Kind::Piston)]);
    let mut s = Settings::default();
    assert!(s.bind(Action::Menu, KeyCode::KeyF));
    assert_eq!(s.key(Action::Freeze), KeyCode::KeyQ);
    assert!(!s.bind(Action::Menu, KeyCode::Escape));
    for e in Entry::all() {
        s.choose(e);
    }
    s.choose(Entry::Part(Kind::Ball));
    s.choose(Entry::Part(Kind::Ball));
    assert_eq!(s.recent.len(), 12);
    assert_eq!(decode::<Settings>(&encode(&s).unwrap()).unwrap(), s);
    assert_eq!(Vec3::Y, Axis::Y.direction(Vec3::X));
}

#[test]
fn map_reset_and_history_preserve_gravity_choices() {
    let mut sim = Simulation::new(Scene::new(Map::Station));
    let mut editor = Editor::default();
    sim.scene.gravity = 3.;
    editor.reset(&mut sim, Map::Moon);
    assert_eq!(sim.scene.gravity, 1.62);
    editor.undo(&mut sim).unwrap();
    assert_eq!(sim.scene.map, Map::Station);
    assert_eq!(sim.scene.gravity, 3.);
    editor.redo(&mut sim).unwrap();
    assert_eq!(sim.scene.map, Map::Moon);
    assert_eq!(sim.scene.gravity, 1.62);
    editor.reset(&mut sim, Map::Pier);
    assert_eq!(sim.scene.gravity, 9.81);
}
