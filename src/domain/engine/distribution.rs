use super::uci::ENGINE_BYTES;
use std::{fs, io, path::Path};

// 공식 14.0.1 XQ x86-64에 포함된 신경망을 그대로 꺼내 중복 저장을 피한다.
const NETWORKS: [(&str, usize); 2] = [
    ("janggi-85de3dae670a.nnue", 12_902_896),
    ("xiangqi-83f16c17fe26.nnue", 1_640_960),
];
const NETWORK_SIZE: usize = 11_261_915;

pub fn export_engine_source(parent: &Path) -> io::Result<()> {
    let dir = parent.join("Fairy-Stockfish-14.0.1-XQ");
    // 사용자가 수정한 소스가 있으면 기존 폴더를 덮어쓰지 않는다.
    fs::create_dir(&dir)?;
    let files: [(&str, &[u8]); 4] = [
        ("시작하기.txt", include_bytes!("../../../docs/portable.txt")),
        (
            "AUTHORS",
            include_bytes!(concat!(env!("MARU_ENGINE_DIR"), "/AUTHORS")),
        ),
        (
            "Copying.txt",
            include_bytes!(concat!(env!("MARU_ENGINE_DIR"), "/Copying.txt")),
        ),
        (
            "source.zip",
            include_bytes!(concat!(env!("MARU_ENGINE_DIR"), "/source.zip")),
        ),
    ];
    for (name, bytes) in files {
        fs::write(dir.join(name), bytes)?;
    }
    for (name, offset) in NETWORKS {
        fs::write(dir.join(name), &ENGINE_BYTES[offset..offset + NETWORK_SIZE])?;
    }
    Ok(())
}

#[test]
fn exported_files_match_official_assets() {
    let temp = std::env::temp_dir().join(format!("maru-source-{}", fastrand::u64(..)));
    fs::create_dir(&temp).unwrap();
    export_engine_source(&temp).unwrap();
    assert_eq!(
        export_engine_source(&temp).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    let dir = temp.join("Fairy-Stockfish-14.0.1-XQ");
    for name in [
        "source.zip",
        "AUTHORS",
        "Copying.txt",
        NETWORKS[0].0,
        NETWORKS[1].0,
    ] {
        let original = fs::read(Path::new(env!("MARU_ENGINE_DIR")).join(name)).unwrap();
        assert!(fs::read(dir.join(name)).unwrap() == original, "{name}");
    }
    fs::remove_dir_all(temp).unwrap();
}
