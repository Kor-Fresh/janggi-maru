use crate::{
    domain::board::{Board, Move},
    domain::engine::ComputerTurn,
    domain::scoring::{Score, Scoring, Trigger},
    types::{Action, End, ResultInfo, Setup},
};

#[derive(Debug, Clone)]
pub struct Position {
    pub board: Board,
    pub action: Option<Action>,
    pub spent: [u64; 2],
    pub note: String,
    // 해당 국면에서 다음 수를 둘 때 적용할 점수 방식이다.
    pub scoring: Scoring,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub setup: Setup,
    pub positions: Vec<Position>,
    pub cursor: usize,
    pub spent: [u64; 2],
    pub result: Option<ResultInfo>,
}

impl Game {
    pub fn new(setup: Setup) -> Self {
        let [cho, han] = setup.formation;
        Self::from_board(setup, Board::new(cho, han))
    }
    pub fn from_board(setup: Setup, board: Board) -> Self {
        let mut game = Self {
            setup,
            positions: vec![Position {
                board,
                action: None,
                spent: [0; 2],
                note: String::new(),
                scoring: setup.scoring,
            }],
            cursor: 0,
            spent: [0; 2],
            result: None,
        };
        game.check_end();
        game
    }
    pub fn last(&self) -> usize {
        self.positions.len() - 1
    }
    pub fn here(&self) -> &Position {
        &self.positions[self.cursor]
    }
    pub fn board(&self) -> Board {
        self.here().board
    }
    pub fn scoring(&self) -> Scoring {
        self.here().scoring
    }
    pub fn set_scoring(&mut self, scoring: Scoring) -> bool {
        if !self.active() || self.scoring() == scoring {
            return false;
        }
        self.positions[self.cursor].scoring = scoring;
        if self.cursor == 0 {
            self.setup.scoring = scoring;
        }
        true
    }
    pub fn score(&self) -> Score {
        Score::new(&self.here().board)
    }
    pub fn score_trigger(&self) -> Option<Trigger> {
        let previous = self.positions.get(self.cursor.checked_sub(1)?)?;
        let captured = self
            .last_move()
            .is_some_and(|m| previous.board.cells[m.to].is_some());
        let both_passed =
            previous.action == Some(Action::Pass) && self.here().action == Some(Action::Pass);
        previous
            .scoring
            .trigger(&self.here().board, self.cursor, captured, both_passed)
    }
    pub fn active(&self) -> bool {
        self.cursor == self.last() && self.result.is_none()
    }
    pub fn clock(&self) -> [u64; 2] {
        if self.cursor == self.last() {
            self.spent
        } else {
            self.here().spent
        }
    }
    pub fn ai_turn(&self) -> bool {
        self.active() && self.setup.is_computer(self.board().turn)
    }
    pub fn computer_turn(&self) -> ComputerTurn {
        let board = self.board();
        let (level, style) = self.setup.ai(board.turn);
        let minutes = self.setup.minutes;
        let remaining = (minutes > 0).then(|| {
            let left = (minutes as u64 * 60_000).saturating_sub(self.clock()[board.turn.index()]);
            std::time::Duration::from_millis(left)
        });
        // 반복 국면을 구분할 수 있도록 복기 위치까지 최근 수만 보낸다. 기보 메모는 제외한다.
        let history = self.positions[self.cursor.saturating_sub(100)..=self.cursor]
            .windows(2)
            .filter_map(|pair| Some((pair[0].board, pair[1].action?)))
            .collect();
        ComputerTurn {
            board,
            played: self.cursor,
            level,
            scoring: self.scoring(),
            style,
            remaining,
            history,
        }
    }
    pub fn can_pass(&self) -> bool {
        let b = self.board();
        self.active() && !b.in_check(b.turn)
    }
    pub fn tick(&mut self, ms: u64) {
        if !self.active() {
            return;
        }
        let side = self.board().turn;
        let time = &mut self.spent[side.index()];
        *time = time.saturating_add(ms);
        let max = self.setup.minutes as u64 * 60_000;
        if max > 0 && *time >= max {
            *time = max;
            self.finish(End::Time);
        }
    }
    pub fn finish(&mut self, reason: End) {
        if !self.active() {
            return;
        }
        let board = self.board();
        let winner = match reason {
            End::Facing | End::Draw | End::Repetition => None,
            End::Points => Some(self.score().winner()),
            _ => Some(board.turn.other()),
        };
        self.result = Some(ResultInfo { winner, reason });
    }
    pub fn play(&mut self, action: Action) -> Result<(), String> {
        if !self.active() {
            return Err("끝난 대국이거나 복기 중입니다.".into());
        }
        let board = self.board();
        let next = match action {
            Action::Pass if self.can_pass() && board.facing() => {
                self.finish(End::Facing);
                return Ok(());
            }
            Action::Pass if self.can_pass() => board.pass(),
            Action::Play(m) if board.legal_moves().contains(&m) => board.after(m),
            _ => return Err("현재 놓을 수 없는 수입니다.".into()),
        };
        self.positions.push(Position {
            board: next,
            action: Some(action),
            scoring: self.scoring(),
            spent: self.spent,
            note: String::new(),
        });
        self.cursor += 1;
        self.check_end();
        Ok(())
    }
    fn check_end(&mut self) {
        let b = self.board();
        if b.in_check(b.turn) && b.legal_moves().is_empty() {
            self.finish(End::Mate)
        } else if self.score_trigger().is_some() {
            self.finish(End::Points)
        } else if self.positions.iter().filter(|p| p.board == b).count() >= 3 {
            self.finish(End::Repetition)
        }
    }
    pub fn branch(&mut self) {
        self.spent = self.here().spent;
        self.positions.truncate(self.cursor + 1);
        self.result = None;
        self.check_end();
    }
    pub fn undo(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.cursor -= 1;
        if !self.setup.autoplay_both && self.setup.is_computer(self.board().turn) && self.cursor > 0
        {
            self.cursor -= 1
        }
        self.branch()
    }
    pub fn last_move(&self) -> Option<Move> {
        if let Some(Action::Play(m)) = self.here().action {
            Some(m)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::board::Side, types::Style};

    #[test]
    fn computer_turn_uses_profile_of_side_to_move() {
        let mut setup = Setup::default();
        setup.set_players(true, true);
        setup.set_ai(Side::Cho, 4, Style::MyeonPo);
        setup.set_ai(Side::Han, 0, Style::MyeonSang);
        let mut game = Game::new(setup);
        let cho = game.computer_turn();
        assert_eq!((cho.level, cho.style), (4, Style::MyeonPo));
        game.play(Action::Play(Move { from: 54, to: 45 })).unwrap();
        let han = game.computer_turn();
        assert_eq!((han.level, han.style), (0, Style::MyeonSang));
        game.setup.set_players(false, true);
        game.setup.set_players(true, true);
        assert_eq!(game.setup, setup);
    }
}
