use super::{analyze_until, stockfish, uci, Board, Scoring, Style, GOD_LEVEL, LEVEL_LIMITS};
use crate::types::Action;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

// 초급부터 신까지 각 난이도에 대응하는 엔진 기력이다.
pub const SKILL_LEVELS: [i32; 5] = [-2, 2, 6, 12, 20];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineSource {
    FairyStockfish,
    BuiltIn,
}

/// 대국 진행 중 화면과 별도로 한 수를 계산하는 데 필요한 국면과 설정이다.
pub struct ComputerTurn {
    pub(crate) board: Board,
    pub(crate) played: usize,
    pub(crate) level: usize,
    pub(crate) scoring: Scoring,
    pub(crate) style: Style,
    pub(crate) remaining: Option<Duration>,
    pub(crate) history: Vec<(Board, Action)>,
}

impl ComputerTurn {
    pub fn choose(&self, cancel: &AtomicBool) -> Option<(Action, EngineSource)> {
        self.choose_with(uci::installed_engine().as_deref(), cancel)
    }

    fn choose_with(
        &self,
        path: Option<&Path>,
        cancel: &AtomicBool,
    ) -> Option<(Action, EngineSource)> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let started = Instant::now();
        let level = self.level.min(GOD_LEVEL);
        let think = Duration::from_millis(LEVEL_LIMITS[level].0);
        // 저단계도 장기 신경망을 불러올 여유를 둔다. 실제 수읽기 시간은 단계별 상한을 지킨다.
        let mut budget = think.max(Duration::from_millis(1000));
        if let Some(left) = self.remaining {
            budget = budget
                .min((left / 24).max(Duration::from_millis(100)))
                .min(left.saturating_sub(Duration::from_millis(100)));
        }
        let deadline = started + budget;
        if let Some(path) = path.filter(|_| budget >= Duration::from_millis(100)) {
            if let Some(reply) =
                stockfish::search(path, self, SKILL_LEVELS[level], think, deadline, cancel)
            {
                return (!cancel.load(Ordering::Relaxed))
                    .then_some((reply, EngineSource::FairyStockfish));
            }
        }
        // 외부 응답을 기다린 시간을 다시 쓰지 않고 남은 시간 안에서 자체 엔진이 이어 둔다.
        let picks = analyze_until(
            self.board,
            level,
            cancel,
            self.scoring,
            self.played,
            self.style,
            deadline.min(Instant::now() + think),
        );
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let can_pass = !self.board.in_check(self.board.turn);
        let action = match picks.first() {
            Some((_, score)) if can_pass && self.board.facing() && *score < 0 => Action::Pass,
            Some((mv, _)) => Action::Play(*mv),
            None if can_pass => Action::Pass,
            None => return None,
        };
        Some((action, EngineSource::BuiltIn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        store::Game,
        types::{Setup, LEVELS},
    };

    #[test]
    fn levels_and_missing_engine_fallback() {
        assert_eq!(SKILL_LEVELS.len(), LEVELS.len());
        assert_eq!(SKILL_LEVELS, [-2, 2, 6, 12, 20]);
        let game = Game::new(Setup {
            level: GOD_LEVEL,
            ..Setup::default()
        });
        let mut turn = game.computer_turn();
        turn.remaining = Some(Duration::from_secs(3));
        let cancel = AtomicBool::new(false);
        for path in [None, Some(Path::new("missing-engine.exe"))] {
            let (action, source) = turn.choose_with(path, &cancel).unwrap();
            assert_eq!(source, EngineSource::BuiltIn);
            assert!(matches!(action, Action::Play(mv) if game.board().legal_moves().contains(&mv)));
        }
        assert!(turn.choose_with(None, &AtomicBool::new(true)).is_none());
    }
}
