use crate::domain::board::{Move, Side};
use crate::domain::scoring::Scoring;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Action {
    Play(Move),
    Pass,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum End {
    Mate,
    Resigned,
    Time,
    Repetition,
    Facing,
    Points,
    Draw,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ResultInfo {
    pub winner: Option<Side>,
    pub reason: End,
}

impl ResultInfo {
    pub fn label(self) -> String {
        let why = match self.reason {
            End::Mate => "외통",
            End::Resigned => "기권",
            End::Time => "시간 초과",
            End::Repetition => "동일 국면 반복",
            End::Facing => "빅장",
            End::Points => "점수 판정",
            End::Draw => "합의",
        };
        match self.winner {
            Some(s) => format!("{} 승리 · {why}", s.name()),
            None => format!("무승부 · {why}"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Auto,
    MyeonPo,
    MyeonSang,
    Irregular,
}

impl Style {
    pub const ALL: [Self; 4] = [Self::Auto, Self::MyeonPo, Self::MyeonSang, Self::Irregular];

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "자동",
            Self::MyeonPo => "면포",
            Self::MyeonSang => "면상",
            Self::Irregular => "변칙",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub computer: Option<Side>,
    // 옛 기보의 한쪽 컴퓨터 설정을 유지하고 양쪽 자동 대국만 추가로 표시한다.
    #[serde(default)]
    pub autoplay_both: bool,
    pub level: usize,
    #[serde(default)]
    pub style: Style,
    // 초 전용 값이 없는 옛 기보는 양쪽 모두 기존 기력과 기풍을 사용한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cho_ai: Option<(usize, Style)>,
    pub formation: [usize; 2],
    pub minutes: u32,
    // 점수 방식이 없는 옛 기보는 새 대국 설정과 별개로 Scoring::Standard로 읽는다.
    #[serde(default)]
    pub scoring: Scoring,
}

impl Setup {
    pub fn ai(&self, side: Side) -> (usize, Style) {
        match side {
            Side::Cho => self.cho_ai.unwrap_or((self.level, self.style)),
            Side::Han => (self.level, self.style),
        }
    }

    pub fn set_ai(&mut self, side: Side, level: usize, style: Style) {
        match side {
            Side::Cho => self.cho_ai = Some((level, style)),
            Side::Han => {
                // 한을 먼저 변경해도 초는 변경 전의 공통 설정을 유지한다.
                self.cho_ai.get_or_insert((self.level, self.style));
                self.level = level;
                self.style = style;
            }
        }
    }

    pub(crate) fn valid_levels(&self) -> bool {
        [Side::Cho, Side::Han]
            .into_iter()
            .all(|side| self.ai(side).0 < LEVELS.len())
    }

    pub fn is_computer(&self, side: Side) -> bool {
        self.computer
            .is_some_and(|s| self.autoplay_both || side == s)
    }

    pub fn set_players(&mut self, cho_pc: bool, han_pc: bool) {
        self.computer = match (cho_pc, han_pc) {
            (_, true) => Some(Side::Han),
            (true, false) => Some(Side::Cho),
            (false, false) => None,
        };
        self.autoplay_both = cho_pc && han_pc;
    }
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            computer: Some(Side::Han),
            autoplay_both: false,
            level: 1,
            style: Style::Auto,
            cho_ai: None,
            formation: [0; 2],
            minutes: 0,
            scoring: Scoring::Kakao,
        }
    }
}

pub const LEVELS: [&str; 5] = ["초급", "중급", "고수", "초고수", "신"];
pub const FORMATIONS: [&str; 4] = ["마상상마", "상마마상", "마상마상", "상마상마"];
