use super::{worker, Call, Event, Settings, Track};
use std::collections::VecDeque;

const MOVE_COUNT: usize = 4;
const HITS: [&[u8]; 7] = [
    include_bytes!("../assets/audio/move1.wav"),
    include_bytes!("../assets/audio/move2.wav"),
    include_bytes!("../assets/audio/move3.wav"),
    include_bytes!("../assets/audio/move4.wav"),
    include_bytes!("../assets/audio/capture1.wav"),
    include_bytes!("../assets/audio/capture2.wav"),
    include_bytes!("../assets/audio/capture3.wav"),
];

// 내장 WAV는 44바이트 헤더와 모노 44.1kHz 16비트 PCM으로 고정한다.
fn pcm(wav: &[u8]) -> Vec<i16> {
    wav[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(i16::from_le_bytes)
        .collect()
}

struct Layer {
    track: Track,
    pcm: Vec<i16>,
    position: f64,
    weight: f32,
}

impl Layer {
    fn new(track: Track, pcm: Vec<i16>) -> Self {
        Self {
            track,
            pcm,
            position: 0.,
            weight: 0.,
        }
    }
}

pub(super) struct Mixer {
    settings: Settings,
    rng: fastrand::Rng,
    hits: [Vec<i16>; HITS.len()],
    previous: [Option<usize>; 2],
    voices: Vec<(usize, f64)>,
    calls: [[Vec<i16>; 2]; 3],
    next_take: [usize; 3],
    pending: VecDeque<Call>,
    call_position: f64,
    layers: Vec<Layer>,
    selected: Track,
    hit_step: f64,
    background_step: f64,
    fade_step: f32,
    volume: f32,
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        let mut layers = Vec::with_capacity(Track::ALL.len() - 1);
        layers.push(Layer::new(Track::WhiteNoise, Vec::new()));
        Self {
            settings: Settings::default(),
            rng: fastrand::Rng::new(),
            hits: HITS.map(pcm),
            calls: [
                [
                    pcm(include_bytes!("../assets/audio/check.wav")),
                    pcm(include_bytes!("../assets/audio/check2.wav")),
                ],
                [
                    pcm(include_bytes!("../assets/audio/reply.wav")),
                    pcm(include_bytes!("../assets/audio/reply2.wav")),
                ],
                [
                    pcm(include_bytes!("../assets/audio/mate.wav")),
                    pcm(include_bytes!("../assets/audio/mate2.wav")),
                ],
            ],
            next_take: std::array::from_fn(|_| fastrand::usize(0..2)),
            pending: VecDeque::with_capacity(4),
            call_position: 0.,
            previous: [None; 2],
            voices: Vec::with_capacity(16),
            layers,
            selected: Track::None,
            hit_step: 44_100. / rate as f64,
            background_step: worker::RATE as f64 / rate as f64,
            fade_step: 1. / (1.5 * rate as f32),
            volume: 0.,
        }
    }

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Hit { capture } => {
                if self.settings.can_hit() {
                    self.hit(capture);
                }
                return;
            }
            Event::Announce(call) => {
                if self.settings.can_announce() {
                    self.pending.push_back(call);
                }
                return;
            }
            Event::Configure(settings) => {
                self.settings = settings;
                if !settings.can_hit() {
                    self.voices.clear();
                }
                if !settings.can_announce() {
                    self.pending.clear();
                    self.call_position = 0.;
                }
                if settings.muted {
                    for layer in &mut self.layers {
                        layer.weight = 0.;
                    }
                }
            }
            Event::Loaded(track, pcm) => {
                self.layers.push(Layer::new(track, pcm));
            }
        }
        // 새 음원이 준비될 때까지 기존 음원을 유지한다. 늦게 도착한 이전 선택은 저장만 한다.
        if !self.settings.background {
            self.selected = Track::None;
        } else if self.layers.iter().any(|l| l.track == self.settings.track) {
            self.selected = self.settings.track;
        }
    }

    fn hit(&mut self, capture: bool) {
        let (first, count) = if capture {
            (MOVE_COUNT, HITS.len() - MOVE_COUNT)
        } else {
            (0, MOVE_COUNT)
        };
        let last = &mut self.previous[usize::from(capture)];
        let offset = if let Some(prev) = *last {
            (prev + self.rng.usize(1..count)) % count
        } else {
            self.rng.usize(0..count)
        };
        *last = Some(offset);
        self.voices.push((first + offset, 0.));
    }

    pub fn silent(&self) -> bool {
        self.settings.muted
            || (self.voices.is_empty()
                && self.pending.is_empty()
                && self.selected == Track::None
                && self.layers.iter().all(|l| l.weight == 0.))
    }

    pub fn sample(&mut self) -> f32 {
        if self.settings.muted {
            return 0.;
        }
        let mut hits = 0.;
        self.voices.retain_mut(|(id, position)| {
            let pcm = &self.hits[*id];
            hits += sample_at(pcm, *position);
            *position += self.hit_step;
            *position < pcm.len() as f64
        });
        // 빠른 응수에서도 타격음은 바로 내고 음성만 순서대로 읽는다.
        if let Some(&call) = self.pending.front() {
            let take = &mut self.next_take[call as usize];
            let pcm = &self.calls[call as usize][*take];
            hits += sample_at(pcm, self.call_position);
            self.call_position += self.hit_step;
            if self.call_position >= pcm.len() as f64 {
                // 발성을 끝까지 재생한 뒤 같은 알림의 다음 억양으로 전환한다.
                *take = 1 - *take;
                self.pending.pop_front();
                self.call_position = 0.;
            }
        }
        let mut background = 0.;
        for layer in &mut self.layers {
            if layer.track == self.selected {
                layer.weight = (layer.weight + self.fade_step).min(1.);
            } else if layer.weight > 0. {
                layer.weight = (layer.weight - self.fade_step).max(0.);
            } else {
                continue;
            }
            let sample = if layer.track == Track::WhiteNoise {
                (self.rng.f32() - 0.5) * 0.21
            } else {
                let value = sample_at(&layer.pcm, layer.position);
                layer.position += self.background_step;
                if layer.position >= layer.pcm.len() as f64 {
                    layer.position -= layer.pcm.len() as f64;
                }
                value
            };
            // 서로 다른 녹음의 체감 음량이 교차 구간에서 꺼지지 않도록 전력을 맞춘다.
            background += sample * layer.weight.sqrt();
        }
        let target = self.settings.background_volume as f32 * 0.01;
        let delta = self.fade_step * 100.;
        self.volume += (target - self.volume).clamp(-delta, delta);
        (hits * self.settings.effects_volume as f32 * 0.01 + background * self.volume)
            .clamp(-1., 1.)
    }
}

fn sample_at(pcm: &[i16], position: f64) -> f32 {
    let i = position as usize;
    let a = pcm[i] as f32;
    let b = pcm.get(i + 1).unwrap_or(&pcm[0]);
    (a + (*b as f32 - a) * (position - i as f64) as f32) / 32768.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_queue_without_delaying_hits_and_mute_clears_the_queue() {
        let mut mixer = Mixer::new(44_100);
        for call in [Call::Check, Call::Reply, Call::Mate] {
            mixer.handle(Event::Announce(call));
        }
        assert!(!mixer.silent());
        for call in [Call::Check, Call::Reply, Call::Mate] {
            assert_eq!(mixer.pending.front(), Some(&call));
            let take = mixer.next_take[call as usize];
            let len = mixer.calls[call as usize][take].len();
            let energy = (0..len).map(|_| mixer.sample().abs()).sum::<f32>();
            assert!(energy > 100.);
            assert_ne!(take, mixer.next_take[call as usize]);
        }
        assert!(mixer.silent());
        mixer.handle(Event::Announce(Call::Check));
        mixer.handle(Event::Hit { capture: false });
        assert_eq!(mixer.voices.len(), 1);
        let mut settings = Settings {
            announcements: false,
            ..Settings::default()
        };
        mixer.handle(Event::Configure(settings));
        assert!(mixer.pending.is_empty());
        assert!(!mixer.voices.is_empty());
        settings.announcements = true;
        settings.effects = false;
        mixer.handle(Event::Configure(settings));
        mixer.handle(Event::Announce(Call::Reply));
        assert!(mixer.voices.is_empty() && !mixer.silent());
        settings.muted = true;
        mixer.handle(Event::Configure(settings));
        mixer.handle(Event::Announce(Call::Mate));
        assert!(mixer.pending.is_empty() && mixer.silent());
    }

    #[test]
    fn hits_are_ready_and_overlap_without_immediate_repeats() {
        let mut mixer = Mixer::new(48_000);
        assert!(mixer.silent());
        for (file, pcm) in HITS.iter().zip(&mixer.hits) {
            assert_eq!(&file[8..16], b"WAVEfmt ");
            assert_eq!(&file[20..24], &[1, 0, 1, 0]);
            assert_eq!(&file[24..28], &44_100u32.to_le_bytes());
            assert_eq!(&file[34..40], b"\x10\x00data");
            assert!(pcm[..44].iter().any(|v| v.unsigned_abs() > 500));
        }
        for capture in [false, true] {
            let mut last = None;
            for _ in 0..12 {
                mixer.handle(Event::Hit { capture });
                let id = mixer.voices.last().unwrap().0;
                assert_eq!(id >= MOVE_COUNT, capture);
                assert_ne!(Some(id), last);
                last = Some(id);
                for _ in 0..240 {
                    assert!(mixer.sample().abs() <= 1.);
                }
            }
        }
        assert_eq!(mixer.voices.len(), 24);
        assert!(!mixer.silent());
        for _ in 0..12_100 {
            mixer.sample();
        }
        assert!(mixer.silent());
    }

    #[test]
    fn switch_waits_for_the_requested_audio_then_fades_over_one_and_a_half_seconds() {
        let mut mixer = Mixer::new(48_000);
        let mut settings = Settings {
            background: true,
            track: Track::WhiteNoise,
            effects: false,
            ..Settings::default()
        };
        mixer.handle(Event::Configure(settings));
        mixer.handle(Event::Hit { capture: true });
        assert!(mixer.voices.is_empty());
        assert!((0..72_100).map(|_| mixer.sample().abs()).sum::<f32>() > 0.);
        settings.track = Track::Wind;
        mixer.handle(Event::Configure(settings));
        settings.track = Track::Rain;
        mixer.handle(Event::Configure(settings));
        mixer.handle(Event::Loaded(Track::Wind, vec![10; 100]));
        assert_eq!(mixer.selected, Track::WhiteNoise);
        mixer.handle(Event::Loaded(Track::Rain, vec![2000; 100]));
        for _ in 0..36_000 {
            mixer.sample();
        }
        assert!((mixer.layers[0].weight - 0.5).abs() < 0.01);
        assert_eq!(mixer.layers[1].weight, 0.);
        assert!((mixer.layers[2].weight - 0.5).abs() < 0.01);
        for _ in 0..36_200 {
            mixer.sample();
        }
        assert_eq!(mixer.layers[0].weight, 0.);
        assert_eq!(mixer.layers[2].weight, 1.);
        assert!((mixer.sample() - 500. / 32768.).abs() < 0.0001);
        settings.muted = true;
        settings.effects = true;
        mixer.handle(Event::Configure(settings));
        mixer.handle(Event::Hit { capture: false });
        assert_eq!(mixer.sample(), 0.);
        assert!(mixer.voices.is_empty());
    }

    #[test]
    fn effects_volume_does_not_depend_on_background_volume() {
        let mut mixer = Mixer::new(44_100);
        let mut settings = Settings {
            background_volume: 0,
            ..Settings::default()
        };
        for volume in [0, 1, 70, 100] {
            settings.effects_volume = volume;
            mixer.handle(Event::Configure(settings));
            mixer.handle(Event::Hit { capture: false });
            if volume == 0 {
                assert!(mixer.voices.is_empty());
            } else {
                let index = mixer.voices[0].0;
                for i in 0..100 {
                    let expected = mixer.hits[index][i] as f32 / 32768. * volume as f32 / 100.;
                    assert!((mixer.sample() - expected).abs() < 0.00001);
                }
                mixer.voices.clear();
            }
        }
    }
}
