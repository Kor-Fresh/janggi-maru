//! 게임 규칙과 독립적으로 앱 한 개의 사운드 설정과 출력 장치를 관리한다.
mod mixer;
mod worker;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mixer::Mixer;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, Sender},
    Arc,
};
use worker::Worker;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Track {
    #[default]
    None,
    Rain,
    Wind,
    Forest,
    Stream,
    Fire,
    WhiteNoise,
    Gugak,
}

impl Track {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Rain,
        Self::Wind,
        Self::Forest,
        Self::Stream,
        Self::Fire,
        Self::WhiteNoise,
        Self::Gugak,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "배경음 없음",
            Self::Rain => "잔잔한 빗소리",
            Self::Wind => "부드러운 바람 소리",
            Self::Forest => "숲속 자연 소리",
            Self::Stream => "시냇물 흐르는 소리",
            Self::Fire => "장작 타는 소리",
            Self::WhiteNoise => "백색소음",
            Self::Gugak => "잔잔한 전통 국악 연주",
        }
    }

    fn ogg(self) -> Option<&'static [u8]> {
        Some(match self {
            Self::None | Self::WhiteNoise => return None,
            Self::Rain => include_bytes!("../assets/audio/rain.ogg"),
            Self::Wind => include_bytes!("../assets/audio/wind.ogg"),
            Self::Forest => include_bytes!("../assets/audio/forest.ogg"),
            Self::Stream => include_bytes!("../assets/audio/stream.ogg"),
            Self::Fire => include_bytes!("../assets/audio/fire.ogg"),
            Self::Gugak => include_bytes!("../assets/audio/gugak.ogg"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub muted: bool,
    pub effects: bool,
    pub announcements: bool,
    pub effects_volume: u8,
    pub background: bool,
    pub background_volume: u8,
    pub track: Track,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            muted: false,
            effects: true,
            announcements: true,
            effects_volume: 70,
            background: false,
            background_volume: 25,
            track: Track::None,
        }
    }
}

impl Settings {
    fn validated(mut self) -> Self {
        self.effects_volume = self.effects_volume.min(100);
        self.background_volume = self.background_volume.min(100);
        self.background &= self.track != Track::None;
        self
    }

    fn can_hit(self) -> bool {
        !self.muted && self.effects && self.effects_volume > 0
    }

    fn can_announce(self) -> bool {
        !self.muted && self.announcements && self.effects_volume > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Check,
    Reply,
    Mate,
}

#[derive(Debug)]
pub(crate) enum Event {
    Hit { capture: bool },
    Announce(Call),
    Configure(Settings),
    Loaded(Track, Vec<i16>),
}

#[derive(Default)]
pub struct Sound {
    settings: Settings,
    preview: bool,
    events: Option<Sender<Event>>,
    _stream: Option<cpal::Stream>,
    failed: Arc<AtomicBool>,
    worker: Option<Worker>,
}

impl Sound {
    pub fn open() -> Self {
        let path = worker::settings_path();
        let settings = worker::read(path.as_deref());
        let (tx, rx) = channel();
        let failed = Arc::new(AtomicBool::new(false));
        let stream = output(rx, failed.clone());
        let events = stream.as_ref().map(|_| tx);
        let worker = Worker::start(path, settings, events.clone());
        let sound = Self {
            settings,
            preview: false,
            events,
            _stream: stream,
            failed,
            worker,
        };
        sound.sync();
        sound
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn available(&self) -> bool {
        self.events.is_some() && !self.failed.load(Ordering::Relaxed)
    }

    pub fn save_failed(&self) -> bool {
        self.worker.as_ref().is_some_and(Worker::save_failed)
    }

    pub fn hit(&self, capture: bool) {
        if self.settings.can_hit() {
            if let Some(tx) = &self.events {
                let _ = tx.send(Event::Hit { capture });
            }
        }
    }

    pub fn announce(&self, call: Call) {
        if self.settings.can_announce() {
            if let Some(tx) = &self.events {
                let _ = tx.send(Event::Announce(call));
            }
        }
    }

    pub fn apply(&mut self, settings: Settings) {
        self.settings = settings.validated();
        if !self.can_preview() {
            self.preview = false;
        }
        self.sync();
    }

    fn can_preview(&self) -> bool {
        self.available()
            && !self.settings.muted
            && self.settings.background_volume > 0
            && self.settings.track != Track::None
            && !self.settings.background
    }

    pub fn previewing(&self) -> bool {
        self.preview
    }

    pub fn toggle_preview(&mut self) {
        self.preview = !self.preview && self.can_preview();
        self.sync();
    }

    pub fn stop_preview(&mut self) {
        if self.preview {
            self.preview = false;
            self.sync();
        }
    }

    fn sync(&self) {
        // 미리 듣기는 실제 출력에만 반영하며 저장할 설정은 바꾸지 않는다.
        let mut live = self.settings;
        live.background |= self.preview;
        if let Some(tx) = &self.events {
            let _ = tx.send(Event::Configure(live));
        }
        if let Some(worker) = &self.worker {
            let load = live.background && !live.muted && self.available();
            worker.update(self.settings, load);
        }
    }

    #[cfg(test)]
    pub fn monitor(&mut self) -> Receiver<Event> {
        let (tx, rx) = channel();
        self.events = Some(tx);
        rx
    }
}

fn output(rx: Receiver<Event>, failed: Arc<AtomicBool>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let builder = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>,
        cpal::SampleFormat::I16 => build::<i16>,
        cpal::SampleFormat::U16 => build::<u16>,
        cpal::SampleFormat::I32 => build::<i32>,
        _ => return None,
    };
    let stream = builder(&device, &config.config(), rx, failed).ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    rx: Receiver<Event>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let mut mixer = Mixer::new(config.sample_rate.0);
    let channels = config.channels as usize;
    device.build_output_stream(
        config,
        move |samples: &mut [T], _| {
            for event in rx.try_iter() {
                mixer.handle(event);
            }
            if mixer.silent() {
                samples.fill(T::EQUILIBRIUM);
                return;
            }
            for frame in samples.chunks_exact_mut(channels) {
                frame.fill(T::from_sample(mixer.sample()));
            }
        },
        move |_| failed.store(true, Ordering::Relaxed),
        None,
    )
}
