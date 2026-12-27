use crate::{
    domain::{board::Side, scoring::Scoring},
    types::{Setup, Style},
};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn settings_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    };
    base.filter(|p| p.is_absolute())
        .map(|p| p.join("fresh-jangi"))
}

pub fn game_path() -> Option<PathBuf> {
    settings_dir().map(|dir| dir.join("game.json"))
}

// 쓰기가 끝난 파일만 교체해 저장에 실패해도 직전 설정을 유지한다.
pub fn write_json(path: &Path, settings: &impl Serialize) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(settings)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("{}.tmp", fastrand::u64(..)));
    let mut file = fs::File::create_new(&temp)?;
    let written = file.write_all(&data);
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePreferences {
    pub level: usize,
    #[serde(default)]
    pub style: Style,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cho_ai: Option<(usize, Style)>,
    pub scoring: Scoring,
}

impl Default for GamePreferences {
    fn default() -> Self {
        let setup = Setup::default();
        Self {
            level: setup.level,
            style: setup.style,
            cho_ai: setup.cho_ai,
            scoring: setup.scoring,
        }
    }
}

impl GamePreferences {
    pub fn apply_to(&self, setup: Setup) -> Setup {
        Setup {
            level: self.level,
            style: self.style,
            cho_ai: self.cho_ai,
            scoring: self.scoring,
            ..setup
        }
    }

    pub fn ai(&self, side: Side) -> (usize, Style) {
        self.apply_to(Setup::default()).ai(side)
    }

    pub fn set_ai(&mut self, side: Side, level: usize, style: Style) {
        let mut setup = self.apply_to(Setup::default());
        setup.set_ai(side, level, style);
        self.level = setup.level;
        self.style = setup.style;
        self.cho_ai = setup.cho_ai;
    }

    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok())
            .filter(|value| value.apply_to(Setup::default()).valid_levels())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if !self.apply_to(Setup::default()).valid_levels() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "잘못된 기력 단계입니다.",
            ));
        }
        write_json(path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LEVELS;

    #[test]
    fn preferences_round_trip_and_recover_from_invalid_files() {
        let dir = env::temp_dir().join(format!("fresh-jangi-{}", fastrand::u64(..)));
        let path = dir.join("game.json");
        let initial = GamePreferences::default();
        assert_eq!((initial.level, initial.scoring), (1, Scoring::Kakao));
        assert_eq!(GamePreferences::load(&path), initial);
        let changed = GamePreferences {
            level: 4,
            style: Style::MyeonPo,
            cho_ai: Some((0, Style::Irregular)),
            scoring: Scoring::Standard,
        };
        initial.save(&path).unwrap();
        changed.save(&path).unwrap();
        assert_eq!(GamePreferences::load(&path), changed);
        let invalid = GamePreferences {
            level: LEVELS.len(),
            ..changed
        };
        assert!(invalid.save(&path).is_err());
        assert!(GamePreferences {
            cho_ai: Some((5, Style::Auto)),
            ..changed
        }
        .save(&path)
        .is_err());
        assert_eq!(GamePreferences::load(&path), changed);
        fs::write(&path, r#"{"level":2,"scoring":"Standard"}"#).unwrap();
        let mut legacy = GamePreferences::load(&path);
        legacy.set_ai(Side::Han, 4, Style::MyeonSang);
        assert_eq!(legacy.ai(Side::Cho), (2, Style::Auto));
        assert_eq!(legacy.ai(Side::Han), (4, Style::MyeonSang));
        assert_eq!(legacy.scoring, Scoring::Standard);
        for damaged in [
            "{",
            "{}",
            r#"{"level":5,"scoring":"Standard"}"#,
            r#"{"level":2,"cho_ai":[5,"Auto"],"scoring":"Standard"}"#,
            r#"{"level":0,"scoring":"unknown"}"#,
        ] {
            fs::write(&path, damaged).unwrap();
            assert_eq!(GamePreferences::load(&path), initial);
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
