//! Síntesis estéreo sin muestras externas. El hilo del juego solo envía eventos.
use crate::Game;
use bevy::prelude::*;
use simulacion::{materials::Material, simulation::Event as ImpactEvent, tools::Tool};
use std::{
    f32::consts::TAU,
    io::Write,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
};

const RATE: f32 = 48000.;
const CHUNK: usize = 240;
const VOICES: usize = 24;

#[derive(Clone, Copy)]
struct Note {
    pitch: f32,
    bend: f32,
    gain: f32,
    pan: f32,
    decay: f32,
    grit: f32,
    ring: f32,
    delay: f32,
}

impl Note {
    fn tone(pitch: f32, gain: f32, seconds: f32) -> Self {
        Self {
            pitch,
            bend: 0.,
            gain,
            pan: 0.,
            decay: seconds,
            grit: 0.025,
            ring: 2.,
            delay: 0.,
        }
    }

    fn explosion() -> [Self; 3] {
        let mut crack = Self::tone(172., 0.46, 0.16);
        crack.grit = 0.94;
        let mut boom = Self::tone(83., 0.57, 0.86);
        boom.delay = 0.013;
        boom.bend = -0.38;
        boom.ring = 1.35;
        boom.grit = 0.32;
        let mut tail = Self::tone(44., 0.28, 1.35);
        tail.delay = 0.069;
        tail.grit = 0.64;
        [crack, boom, tail]
    }

    fn impact(mat: Material, kg: f32, impulse: f32) -> Self {
        let (decay, grit, ring, bend) = match mat {
            Material::Wood => (0.06, 0.45, 1.62, -0.15),
            Material::Glass => (0.15, 0.24, 2.43, -0.06),
            Material::Metal => (0.26, 0.23, 1.48, -0.03),
            Material::Rubber => (0.078, 0.16, 1.98, -0.38),
            Material::Concrete => (0.082, 0.66, 1.76, -0.14),
            Material::Polymer => (0.09, 0.32, 2.15, -0.25),
        };
        let pitch = mat.properties().pitch * (10. / kg).powf(0.18).clamp(0.5, 1.7);
        let gain = (impulse.sqrt() * 0.038).clamp(0.035, 0.45);
        Self {
            pitch,
            gain,
            decay,
            grit,
            ring,
            bend,
            pan: 0.,
            delay: 0.,
        }
    }
}

struct Voice {
    note: Note,
    age: f32,
    phase: f32,
}

impl Voice {
    fn new(note: Note) -> Self {
        Self {
            note,
            age: -note.delay,
            phase: 0.,
        }
    }

    fn next(&mut self, noise: f32) -> (f32, f32) {
        let n = self.note;
        self.age += 1. / RATE;
        if self.age < 0. {
            return (0., 0.);
        }
        let t = self.age / n.decay;
        self.phase += TAU * n.pitch / RATE * (1. + n.bend * t.min(1.));
        let excitation = (-self.age * 97.).exp();
        let vibration = self.phase.sin() * 0.6
            + (self.phase * n.ring).sin() * 0.24
            + (self.phase * 3.72).sin() * 0.13;
        let amp = n.gain
            * ((-t * 3.1).exp() * vibration * (1. - n.grit * 0.65) + excitation * noise * n.grit);
        (amp * (1. - n.pan).sqrt(), amp * (1. + n.pan).sqrt())
    }
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
    rng: u32,
    hum: f32,
    hum_target: f32,
    phase: f32,
}

impl Mixer {
    fn play(&mut self, n: Note) {
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice::new(n));
    }

    fn render(&mut self) -> [u8; 4 * CHUNK] {
        let mut data = [0; 4 * CHUNK];
        for frame in data.as_chunks_mut::<4>().0 {
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (self.rng as i32) as f32 / i32::MAX as f32;
            self.hum += (self.hum_target - self.hum) * 0.00095;
            self.phase = (self.phase + TAU * 87. / RATE).rem_euclid(TAU);
            let base = self.hum * (self.phase.sin() + (self.phase * 3.).sin() * 0.22);
            let (mut l, mut r) = (base, base);
            for voice in &mut self.voices {
                let (vl, vr) = voice.next(noise);
                l += vl;
                r += vr;
            }
            let pcm = |a: f32| ((a.clamp(-0.98, 0.98) * 32000.) as i16).to_le_bytes();
            frame[..2].copy_from_slice(&pcm(l));
            frame[2..].copy_from_slice(&pcm(r));
        }
        self.voices.retain(|v| v.age < v.note.decay * 2.2);
        data
    }
}

enum Signal {
    Play(Note),
    Hum(f32),
}

#[derive(Resource)]
pub struct Audio {
    tx: Option<SyncSender<Signal>>,
    stride: f32,
    grounded: bool,
    hum: f32,
    cooldown: f32,
}

fn output() -> Option<Child> {
    for (player, args) in [
        (
            "pw-cat",
            &[
                "--playback",
                "--raw",
                "--rate=48000",
                "--channels=2",
                "--format=s16",
                "--latency=24ms",
                "--media-role=Game",
                "-",
            ][..],
        ),
        (
            "pacat",
            &[
                "--playback",
                "--rate=48000",
                "--channels=2",
                "--format=s16le",
                "--latency-msec=30",
                "--client-name=Darsena09",
            ][..],
        ),
    ] {
        if let Ok(child) = Command::new(player)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
        {
            return Some(child);
        }
    }
    None
}

fn worker(rx: Receiver<Signal>) {
    let Some(mut child) = output() else {
        eprintln!("Dársena 09 · Sin pw-cat ni pacat. Audio desactivado.");
        return;
    };
    let mut mixer = Mixer::default();
    let mut pipe = child.stdin.take().unwrap();
    'mix: loop {
        loop {
            match rx.try_recv() {
                Ok(Signal::Play(n)) => mixer.play(n),
                Ok(Signal::Hum(h)) => mixer.hum_target = h,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'mix,
            }
        }
        if pipe.write_all(&mixer.render()).is_err() {
            break;
        }
    }
    drop(pipe);
    let _ = child.wait();
}

impl Audio {
    pub fn start(active: bool) -> Self {
        let tx = if active {
            let (tx, rx) = mpsc::sync_channel(48);
            thread::Builder::new()
                .name("audio-darsena".into())
                .spawn(move || worker(rx))
                .ok()
                .map(|_| tx)
        } else {
            None
        };
        Self {
            tx,
            stride: 0.,
            grounded: false,
            hum: 0.,
            cooldown: 0.,
        }
    }

    fn send(&self, s: Signal) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(s);
        }
    }
}

pub fn feedback(mut audio: ResMut<Audio>, mut game: ResMut<Game>, time: Res<Time<Real>>) {
    let action = game.last_action.take();
    if audio.tx.is_none() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let player = &game.sim.scene.player;
    let volume = if game.focused {
        game.settings.volume
    } else {
        0.
    };
    let hum = if !game.panel.open && !game.paused && game.sim.grip.is_some() {
        0.047 * volume
    } else {
        0.
    };
    if hum != audio.hum {
        audio.hum = hum;
        audio.send(Signal::Hum(hum));
    }
    if volume == 0. {
        return;
    }
    let spatial = |mut n: Note, pos: Vec3| {
        let delta = pos - player.eye();
        n.gain *= volume / (1. + delta.length_squared() * 0.009);
        n.pan = delta
            .normalize_or_zero()
            .dot(player.rotation() * Vec3::X)
            .clamp(-0.9, 0.9);
        n
    };
    if let Some(tool) = action {
        let mut sound = Note::tone(
            match tool {
                Tool::Gravity => 194.,
                Tool::Precision => 418.,
                Tool::Build => 606.,
                Tool::Place => 346.,
                Tool::Salvage => 132.,
            },
            0.29 * volume,
            0.16,
        );
        sound.bend = if game.sim.grip.is_some() { 1.2 } else { -0.63 };
        sound.grit = 0.18;
        audio.send(Signal::Play(sound));
    }
    audio.cooldown -= dt;
    let mut best = None;
    let mut nearest_blast = None;
    let mut tick = None;
    for event in &game.sim.events {
        match *event {
            ImpactEvent::FuseTick(pos) => {
                let n = spatial(Note::tone(920., 0.16, 0.08), pos);
                if tick.is_none_or(|b: Note| n.gain > b.gain) {
                    tick = Some(n);
                }
            }
            ImpactEvent::Explosion(pos) => {
                if nearest_blast.is_none_or(|p: Vec3| {
                    p.distance_squared(player.eye()) > pos.distance_squared(player.eye())
                }) {
                    nearest_blast = Some(pos);
                }
            }
            ImpactEvent::Contact { impact, mat, mass } if audio.cooldown <= 0. => {
                let n = spatial(Note::impact(mat, mass, impact.impulse), impact.at);
                if best.is_none_or(|b: Note| b.gain < n.gain) {
                    best = Some(n);
                }
            }
            ImpactEvent::Snap(pos) => audio.send(Signal::Play(spatial(
                Note::impact(Material::Metal, 60., 150.),
                pos,
            ))),
            ImpactEvent::Break { pos, mat } => {
                for i in 0..4 {
                    let mut n = Note::impact(mat, 3. + i as f32 * 4., 66.);
                    n.delay = 0.025 * i as f32;
                    n.grit = 0.69;
                    n.pitch *= 1.4;
                    audio.send(Signal::Play(spatial(n, pos)));
                }
            }
            ImpactEvent::Completed(_) => {
                for (i, pitch) in [392., 493.88, 587.33, 784.].into_iter().enumerate() {
                    let mut n = Note::tone(pitch, 0.23 * volume, 0.33);
                    n.delay = i as f32 * 0.092;
                    audio.send(Signal::Play(n));
                }
            }
            _ => {}
        }
    }
    if let Some(pos) = nearest_blast {
        for n in Note::explosion() {
            audio.send(Signal::Play(spatial(n, pos)));
        }
        audio.cooldown = 0.1;
    } else if let Some(n) = tick {
        audio.send(Signal::Play(n));
    } else if let Some(n) = best
        && n.gain > 0.008
    {
        audio.send(Signal::Play(n));
        audio.cooldown = 0.055;
    }
    if !game.paused && !game.panel.open {
        audio.stride += player.vel.with_y(0.).length() * dt;
        if player.grounded && (audio.stride > 2.03 || !audio.grounded) {
            audio.stride = 0.;
            let mut n = Note::impact(
                Material::Concrete,
                42.,
                if audio.grounded { 4. } else { 9. },
            );
            n.gain *= volume;
            audio.send(Signal::Play(n));
        }
        audio.grounded = player.grounded;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explosion_has_an_attack_and_fades_to_silence() {
        let mut mixer = Mixer::default();
        for note in Note::explosion() {
            mixer.play(note);
        }
        assert!(mixer.render().iter().any(|&byte| byte != 0));
        for _ in 0..100 {
            mixer.render();
        }
        assert!(mixer.render().iter().any(|&byte| byte != 0));
        for _ in 0..520 {
            mixer.render();
        }
        assert!(mixer.voices.is_empty());
        assert!(mixer.render().iter().all(|&byte| byte == 0));
    }

    #[test]
    fn stereo_tones_have_finite_duration_and_pan() {
        let mut mixer = Mixer::default();
        let mut tone = Note::impact(Material::Metal, 3., 18.);
        tone.pan = 1.;
        mixer.play(tone);
        let data = mixer.render();
        assert!(
            data.as_chunks::<4>()
                .0
                .iter()
                .all(|s| s[0] == 0 && s[1] == 0)
        );
        assert!(
            data.as_chunks::<4>()
                .0
                .iter()
                .any(|s| s[2] != 0 || s[3] != 0)
        );
        for _ in 0..140 {
            mixer.render();
        }
        assert!(mixer.render().iter().all(|&n| n == 0));
    }
}
