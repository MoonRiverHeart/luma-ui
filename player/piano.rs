//! A seekable synthetic piano for the six bundled public-domain scores.
//! No soundfont or recorded samples. See assets/SOURCES.md for the editions.
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::{f32::consts::TAU, sync::Arc, time::Duration};

pub const RATE: u32 = 32_000;
const TAIL: u32 = RATE * 9 / 10;

struct Note {
    start: u32,
    release: u32,
    phase: f32,
    level: f32,
    decay: f32,
}

#[derive(Clone)]
pub struct Piano {
    notes: Arc<[Note]>,
    frame: u32,
    end: u32,
    first: usize,
    next: usize,
}

impl Piano {
    // Only used for trusted, embedded metrical scores. A tempo event on one
    // track also changes the conversion from ticks to samples on every other.
    pub fn score(data: &[u8]) -> Self {
        let midi = Smf::parse(data).expect("bundled MIDI");
        let Timing::Metrical(ppq) = midi.header.timing else {
            unreachable!()
        };
        let mut events = Vec::new();
        for (track, part) in midi.tracks.iter().enumerate() {
            let mut tick = 0;
            for event in part {
                tick += event.delta.as_int();
                events.push((tick, track, event.kind));
            }
        }
        events.sort_by_key(|event| event.0);
        let (mut prev, mut tempo, mut frame) = (0, 500_000., 0.);
        let mut notes = Vec::new();
        let mut held = std::collections::HashMap::new();
        for (tick, track, event) in events {
            frame += (tick - prev) as f64 * tempo * RATE as f64 / (ppq.as_int() as f64 * 1e6);
            prev = tick;
            match event {
                TrackEventKind::Meta(MetaMessage::Tempo(us)) => tempo = us.as_int() as f64,
                TrackEventKind::Midi { channel, message } => {
                    let (key, velocity) = match message {
                        MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int()),
                        MidiMessage::NoteOff { key, .. } => (key.as_int(), 0),
                        _ => continue,
                    };
                    let id = (track, channel, key);
                    if let Some((start, vel)) = held.remove(&id) {
                        let hz = 440. * 2.0_f32.powf((key as f32 - 69.) / 12.);
                        notes.push(Note {
                            start,
                            release: frame as u32,
                            phase: hz * TAU / RATE as f32,
                            level: vel as f32 / 440.,
                            decay: 0.54 + hz * 0.00115,
                        });
                    }
                    if velocity > 0 {
                        held.insert(id, (frame as u32, velocity));
                    }
                }
                _ => (),
            }
        }
        notes.sort_by_key(|n| n.start);
        let end = notes.iter().map(|n| n.release).max().unwrap() + TAIL;
        Self {
            notes: notes.into(),
            frame: 0,
            end,
            first: 0,
            next: 0,
        }
    }
}

impl Iterator for Piano {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let i = self.frame;
        if i >= self.end {
            return None;
        }
        self.frame += 1;
        while self.next < self.notes.len() && self.notes[self.next].start <= i {
            self.next += 1;
        }
        while self.first < self.next && self.notes[self.first].release + TAIL <= i {
            self.first += 1;
        }

        let mut mix = 0.;
        for n in &self.notes[self.first..self.next] {
            if i >= n.release + TAIL {
                continue;
            }
            let age = i - n.start;
            let t = age as f32 / RATE as f32;
            let x = n.phase * age as f32;
            // Paired strings beat slightly. Upper partials die away first.
            let bright = (-3.8 * t).exp();
            let body = 0.63 * x.sin()
                + 0.37 * (x * 1.0013).sin()
                + (0.26 + 0.21 * bright) * (x * 2.0006).sin()
                + bright
                    * (0.22 * (x * 3.002).sin()
                        + 0.1 * (x * 4.006).sin()
                        + 0.045 * (x * 6.014).sin());
            let damping = i.saturating_sub(n.release) as f32 / TAIL as f32;
            mix += n.level * body * (t * 220.).min(1.) * (-n.decay * t - 6.5 * damping).exp();
        }
        Some(mix.tanh())
    }
}

impl Piano {
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.end as f64 / RATE as f64)
    }
    pub fn seek(&mut self, pos: Duration) {
        self.frame = ((pos.as_secs_f64() * RATE as f64).round() as u32).min(self.end);
        self.first = 0;
        self.next = self.notes.partition_point(|n| n.start < self.frame);
    }
}
// Trim the louder scores to reduce jumps between solo and chordal passages.
pub const GAINS: [f32; 6] = [1., 0.70, 0.64, 0.95, 0.70, 0.46];
pub const PIECES: [(&str, &str, &str, &[u8]); 6] = [
    (
        "致爱丽丝",
        "Ludwig van Beethoven",
        "WoO 59",
        include_bytes!("assets/931.mid"),
    ),
    (
        "梦幻曲",
        "Robert Schumann",
        "Op. 15, No. 7",
        include_bytes!("assets/504.mid"),
    ),
    (
        "E 小调前奏曲",
        "Frédéric Chopin",
        "Op. 28, No. 4",
        include_bytes!("assets/468.mid"),
    ),
    (
        "C 大调前奏曲",
        "Johann Sebastian Bach",
        "BWV 846",
        include_bytes!("assets/2206.mid"),
    ),
    (
        "第一号阿拉伯风格曲",
        "Claude Debussy",
        "L. 66, No. 1",
        include_bytes!("assets/1777.mid"),
    ),
    (
        "枫叶拉格",
        "Scott Joplin",
        "1899",
        include_bytes!("assets/23.mid"),
    ),
];
