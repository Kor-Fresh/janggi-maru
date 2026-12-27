use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub static ENGINE_BYTES: &[u8] = include_bytes!(concat!(
    env!("MARU_ENGINE_DIR"),
    "/fairy-stockfish-largeboard_x86-64.exe"
));

pub(super) fn engine_path() -> Option<PathBuf> {
    Some(
        crate::utils::preferences::settings_dir()?
            .join("Engines/14.0.1-XQ/fairy-stockfish-largeboard_x86-64.exe"),
    )
}

/// 실행 파일 하나만 옮긴 환경에서도 첫 수의 제한 시간 전에 엔진을 준비한다.
pub fn prepare_engine() -> Option<PathBuf> {
    let path = engine_path()?;
    ensure_asset(&path, ENGINE_BYTES).ok()?;
    Some(path)
}

pub(super) fn verified_engine(path: &Path) -> Option<File> {
    if path != engine_path()? {
        return None;
    }
    open_asset(path, ENGINE_BYTES).ok()
}

/// 내장된 원본과 내용이 다르거나 파일이 없을 때만 원자적으로 교체한다.
pub fn ensure_asset(path: &Path, content: &[u8]) -> io::Result<()> {
    open_asset(path, content).map(drop)
}

fn verified_file(path: &Path, content: &[u8]) -> io::Result<File> {
    // 다른 인스턴스의 읽기는 허용하되 쓰기와 삭제는 막는다.
    const FILE_SHARE_READ: u32 = 1;
    let mut options = OpenOptions::new();
    options.read(true).share_mode(FILE_SHARE_READ);
    // 다른 인스턴스가 막 교체한 파일의 이름 변경 핸들이 닫힐 때까지 기다린다.
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let mut attempts = 0;
    let mut file = loop {
        match options.open(path) {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) && attempts < 10 => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => break result?,
        }
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != content.len() as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // 매 수마다 엔진 전체를 복사하지 않고 일정 크기의 버퍼로 대조한다.
    let mut buffer = [0; 65536];
    for chunk in content.chunks(buffer.len()) {
        let block = &mut buffer[..chunk.len()];
        file.read_exact(block)?;
        if block != chunk {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(file)
}

fn open_asset(path: &Path, content: &[u8]) -> io::Result<File> {
    if !path.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    match verified_file(path, content) {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData
            ) => {}
        result => return result,
    }
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let temp = path.with_extension(format!("{:016x}.tmp", fastrand::u64(..)));
    let mut file = File::create_new(&temp)?;
    let written = file.write_all(content).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = written.and_then(|_| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        // 동시에 실행된 다른 인스턴스가 먼저 설치했을 수 있다.
        return verified_file(path, content).map_err(|_| e);
    }
    verified_file(path, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_cache_and_handles_concurrent_first_runs() {
        let dir = std::env::temp_dir().join(format!("장기마루 검사 {:016x}", fastrand::u64(..)));
        let path = dir.join("engine.exe");
        let bytes = b"test asset";
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| ensure_asset(&path, bytes).unwrap());
            }
        });
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        for bad in [b"".as_slice(), b"test asseX", b"test asset!"] {
            fs::write(&path, bad).unwrap();
            ensure_asset(&path, bytes).unwrap();
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let lock = open_asset(&path, bytes).unwrap();
        assert!(fs::write(&path, b"replacement").is_err());
        ensure_asset(&path, bytes).unwrap();
        drop(lock);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn never_writes_to_relative_or_unexpected_engine_paths() {
        let path = Path::new("engine.exe");
        assert!(ensure_asset(path, b"invalid").is_err());
        assert!(verified_engine(&std::env::temp_dir().join(path)).is_none());
    }
}
