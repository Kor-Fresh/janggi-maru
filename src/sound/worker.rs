use super::{Event, Settings};
use fresh_jangi::utils::preferences::{settings_dir, write_json};
use lewton::inside_ogg::OggStreamReader;
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(super) fn settings_path() -> Option<PathBuf> {
    settings_dir().map(|dir| dir.join("sound.json"))
}

pub(super) fn read(path: Option<&Path>) -> Settings {
    path.and_then(|p| fs::read(p).ok())
        .and_then(|data| serde_json::from_slice::<Settings>(&data).ok())
        .unwrap_or_default()
        .validated()
}

// 화면과 출력 콜백에서 파일 접근이나 긴 음원 디코딩을 수행하지 않는다.
pub(super) struct Worker {
    updates: Option<Sender<(Settings, bool)>>,
    failed: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(
        path: Option<PathBuf>,
        initial: Settings,
        events: Option<Sender<Event>>,
    ) -> Option<Self> {
        let (tx, rx) = channel::<(Settings, bool)>();
        let failed = Arc::new(AtomicBool::new(false));
        let flag = failed.clone();
        let thread = thread::Builder::new()
            .name("sound-assets".into())
            .spawn(move || {
                let mut loaded = Vec::new();
                let mut saved = initial;
                while let Ok(first) = rx.recv() {
                    let (mut settings, mut load) = rx.try_iter().last().unwrap_or(first);
                    loop {
                        let track = settings.track;
                        if load && !loaded.contains(&track) {
                            if let (Some(tx), Some(bytes)) = (&events, track.ogg()) {
                                if let Some(pcm) = decode(bytes) {
                                    let _ = tx.send(Event::Loaded(track, pcm));
                                    loaded.push(track);
                                }
                            }
                        }
                        if settings == saved {
                            break;
                        }
                        // 슬라이더를 움직일 때는 마지막 변경만 기록하고 종료 시에도 저장한다.
                        if let Ok(next) = rx.recv_timeout(Duration::from_millis(180)) {
                            (settings, load) = rx.try_iter().last().unwrap_or(next);
                            continue;
                        }
                        let ok = path
                            .as_deref()
                            .is_some_and(|p| write_json(p, &settings).is_ok());
                        flag.store(!ok, Ordering::Relaxed);
                        if ok {
                            saved = settings;
                        }
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            updates: Some(tx),
            failed,
            thread: Some(thread),
        })
    }

    pub fn update(&self, settings: Settings, load: bool) {
        if let Some(tx) = &self.updates {
            let _ = tx.send((settings, load));
        }
    }

    pub fn save_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.updates.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) const RATE: u32 = 32_000;

fn decode(bytes: &[u8]) -> Option<Vec<i16>> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    if reader.ident_hdr.audio_sample_rate != RATE || reader.ident_hdr.audio_channels != 1 {
        return None;
    }
    let mut pcm = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().ok()? {
        pcm.extend_from_slice(&packet);
    }
    // 원본의 긴 교차 편집과 별개로 코덱의 시작·끝 오차를 80ms 동안 겹쳐 없앤다.
    let overlap = (RATE * 80 / 1000) as usize;
    if pcm.len() <= 2 * overlap {
        return None;
    }
    let tail = pcm.len() - overlap;
    for i in 0..overlap {
        let t = i as f32 / (overlap - 1) as f32;
        pcm[i] = (pcm[tail + i] as f32 * (1. - t).sqrt() + pcm[i] as f32 * t.sqrt()) as i16;
    }
    pcm.truncate(tail);
    pcm.shrink_to_fit();
    Some(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::Track;
    use std::env;

    #[test]
    fn every_recording_decodes_offline_and_wraps_without_a_jump() {
        for track in Track::ALL {
            if matches!(track, Track::None | Track::WhiteNoise) {
                continue;
            }
            let pcm = decode(track.ogg().unwrap()).unwrap();
            assert!(pcm.len() > RATE as usize * 60);
            let end = pcm.len() - 1;
            let seam = pcm[0].abs_diff(pcm[end]);
            let largest = pcm.windows(2).map(|s| s[0].abs_diff(s[1])).max().unwrap();
            assert!(seam < largest, "{track:?} 경계 변화량 {seam}");
            assert!(pcm[..3200]
                .iter()
                .chain(&pcm[end - 3200..])
                .any(|s| s.unsigned_abs() > 10));

            // 기본 볼륨으로 실제 음원을 섞어 페이드인 이후의 출력도 확인한다.
            let mut mixer = crate::sound::Mixer::new(48_000);
            mixer.handle(Event::Configure(Settings {
                background: true,
                track,
                ..Settings::default()
            }));
            mixer.handle(Event::Loaded(track, pcm));
            assert!(!mixer.silent());
            for _ in 0..72_000 {
                mixer.sample();
            }
            let power: f32 = (0..48_000).map(|_| mixer.sample().powi(2)).sum();
            let rms = (power / 48_000.).sqrt();
            assert!(rms > 0.001, "{track:?} 출력 부족 {rms}");
        }
    }

    #[test]
    fn settings_recover_from_invalid_files_and_flush_the_last_change_on_exit() {
        let path = env::temp_dir().join(format!("fresh-jangi-{}.json", fastrand::u64(..)));
        assert_eq!(read(Some(&path)), Settings::default());
        fs::write(&path, b"{").unwrap();
        let initial = read(Some(&path));
        assert!(initial.effects && !initial.muted && !initial.background);
        assert_eq!(
            (initial.effects_volume, initial.background_volume),
            (70, 25)
        );
        fs::write(&path, br#"{"background":true,"effects_volume":200}"#).unwrap();
        assert!(read(Some(&path)).announcements);
        assert_eq!(read(Some(&path)).effects_volume, 100);
        assert!(!read(Some(&path)).background);
        let worker = Worker::start(Some(path.clone()), initial, None).unwrap();
        let mut changed = Settings {
            announcements: false,
            muted: true,
            effects: false,
            background: true,
            track: Track::Gugak,
            ..initial
        };
        for n in 0..=100 {
            changed.background_volume = n;
            worker.update(changed, false);
        }
        drop(worker);
        assert_eq!(read(Some(&path)), changed);
        fs::remove_file(path).unwrap();
    }
}
