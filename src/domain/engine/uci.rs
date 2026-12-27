use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[cfg(all(windows, feature = "embedded-engine"))]
mod embedded;

#[cfg(all(windows, feature = "embedded-engine"))]
pub use embedded::{prepare_engine, ENGINE_BYTES};

#[cfg(all(windows, feature = "embedded-engine"))]
pub(super) fn installed_engine() -> Option<PathBuf> {
    embedded::engine_path()
}

#[cfg(all(windows, not(feature = "embedded-engine")))]
pub(super) fn installed_engine() -> Option<PathBuf> {
    find_engine(std::env::current_exe().ok().as_deref(), Path::is_file)
}

#[cfg(any(all(windows, not(feature = "embedded-engine")), test))]
fn find_engine(executable: Option<&Path>, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    // 개발 빌드에서는 실행 파일 옆의 엔진만 사용한다.
    let root = executable?.parent().filter(|root| root.is_absolute())?;
    let path = root
        .join("Engines")
        .join("fairy-stockfish-largeboard_x86-64.exe");
    is_file(&path).then_some(path)
}

#[cfg(not(windows))]
pub(super) fn installed_engine() -> Option<PathBuf> {
    None
}

pub(super) struct Session {
    child: Child,
    lines: Option<Receiver<String>>,
    reader: Option<JoinHandle<()>>,
}

impl Session {
    pub(super) fn start(path: &Path) -> Option<Self> {
        if !path.is_absolute() {
            return None;
        }
        // 검사한 실행 파일이 프로세스 생성 전에 변경되지 않도록 읽기 핸들을 유지한다.
        #[cfg(all(windows, feature = "embedded-engine"))]
        let _verified = embedded::verified_engine(path)?;
        let mut command = Command::new(path);
        command
            .current_dir(path.parent()?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let (tx, rx) = mpsc::sync_channel(64);
        // 읽기 스레드 생성에 실패해도 Drop에서 자식 프로세스를 회수한다.
        let mut session = Self {
            child: command.spawn().ok()?,
            lines: Some(rx),
            reader: None,
        };
        let stdout = session.child.stdout.take()?;
        session.reader = Some(
            thread::Builder::new()
                .name("uci-reader".into())
                .spawn(move || forward_lines(BufReader::new(stdout), tx))
                .ok()?,
        );
        Some(session)
    }

    pub(super) fn send(&mut self, command: &str) -> Option<()> {
        let stdin = self.child.stdin.as_mut()?;
        writeln!(stdin, "{command}").ok()?;
        stdin.flush().ok()
    }

    pub(super) fn read(&self, deadline: Instant, cancel: &AtomicBool) -> Option<String> {
        receive(self.lines.as_ref()?, deadline, cancel)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // 채널 전송과 파이프 읽기 중 어느 쪽에서 대기하고 있어도 스레드를 깨운다.
        drop(self.lines.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

fn forward_lines(mut input: impl BufRead, output: SyncSender<String>) {
    // 개행이 누락된 응답에서도 메모리 사용량을 제한한다.
    const MAX_LINE: u64 = 64 * 1024;
    loop {
        let mut line = String::new();
        if input.by_ref().take(MAX_LINE).read_line(&mut line).is_err() || !line.ends_with('\n') {
            break;
        }
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
        if output.send(line).is_err() {
            break;
        }
    }
}

fn receive(lines: &Receiver<String>, deadline: Instant, cancel: &AtomicBool) -> Option<String> {
    while !cancel.load(Ordering::Relaxed) {
        let left = deadline.checked_duration_since(Instant::now())?;
        match lines.recv_timeout(left.min(Duration::from_millis(20))) {
            Ok(line) => {
                return (!cancel.load(Ordering::Relaxed) && Instant::now() < deadline)
                    .then_some(line)
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_checks_the_engine_next_to_the_app() {
        let root = Path::new(if cfg!(windows) { "C:/" } else { "/" });
        let app = root.join("장기마루/장기마루.exe");
        let bundled = root.join("장기마루/Engines/fairy-stockfish-largeboard_x86-64.exe");
        assert_eq!(find_engine(Some(&app), |_| true), Some(bundled));
        assert_eq!(find_engine(Some(&app), |_| false), None);
        assert_eq!(find_engine(None, |_| true), None);
    }

    #[test]
    fn relative_roots_are_never_probed() {
        let engine = find_engine(Some(Path::new("장기마루.exe")), |_| {
            panic!("상대 경로를 검사했습니다.")
        });
        assert_eq!(engine, None);
    }
    #[test]
    fn reads_complete_lines_until_engine_exits() {
        let (tx, rx) = mpsc::sync_channel(4);
        forward_lines(&b"uciok\r\nreadyok\nbestmove a1"[..], tx);
        let cancel = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(1);
        assert_eq!(receive(&rx, deadline, &cancel).as_deref(), Some("uciok"));
        assert_eq!(receive(&rx, deadline, &cancel).as_deref(), Some("readyok"));
        assert_eq!(receive(&rx, deadline, &cancel), None);
    }

    #[test]
    fn canceled_or_expired_search_ignores_queued_reply() {
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send("bestmove e2e2".into()).unwrap();
        let future = Instant::now() + Duration::from_secs(1);
        assert_eq!(receive(&rx, future, &AtomicBool::new(true)), None);
        assert_eq!(receive(&rx, Instant::now(), &AtomicBool::new(false)), None);
    }

    #[test]
    fn silent_engine_times_out() {
        let (_tx, rx) = mpsc::sync_channel(1);
        let deadline = Instant::now() + Duration::from_millis(5);
        assert_eq!(receive(&rx, deadline, &AtomicBool::new(false)), None);
        assert!(Instant::now() >= deadline);
    }
}
