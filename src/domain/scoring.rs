use super::board::{Board, Side};
use serde::{Deserialize, Serialize};

// 덤을 포함한 점수는 0.5점 단위 정수로 다룬다.
pub const HAN_BONUS_HALF: i32 = 3;
pub const MOVE_LIMIT: usize = 200;
pub const MATERIAL_LIMIT: i32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scoring {
    #[default]
    Standard,
    Kakao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    BothPassed,
    Material,
    MoveLimit,
}

impl Scoring {
    /// 방금 둔 수로 자동 점수 판정을 시작할지 확인한다. 외통 판정은 호출자가 먼저 처리한다.
    pub fn trigger(
        self,
        board: &Board,
        ply: usize,
        captured: bool,
        both_passed: bool,
    ) -> Option<Trigger> {
        if ply == 0 {
            return None;
        }
        if both_passed {
            return Some(Trigger::BothPassed);
        }
        // 기물 교환과 장군이 이어지는 동안에는 판정을 미룬다.
        if self == Self::Standard || captured || board.in_check(board.turn) {
            return None;
        }
        // 한의 덤은 승자 결정에만 사용하고 기물 점수 하한에는 포함하지 않는다.
        if board.score(Side::Cho) <= MATERIAL_LIMIT || board.score(Side::Han) <= MATERIAL_LIMIT {
            Some(Trigger::Material)
        } else if ply >= MOVE_LIMIT {
            Some(Trigger::MoveLimit)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    cho_half: i32,
    han_half: i32,
}

impl Score {
    pub fn new(board: &Board) -> Self {
        Self {
            cho_half: 2 * board.score(Side::Cho),
            han_half: 2 * board.score(Side::Han) + HAN_BONUS_HALF,
        }
    }

    pub fn total_half(&self, side: Side) -> i32 {
        match side {
            Side::Cho => self.cho_half,
            Side::Han => self.han_half,
        }
    }

    pub fn winner(&self) -> Side {
        if self.cho_half > self.han_half {
            Side::Cho
        } else {
            Side::Han
        }
    }

    pub fn margin_half(&self) -> i32 {
        (self.cho_half - self.han_half).abs()
    }
}

pub fn points(half: i32) -> String {
    let sign = if half < 0 { "-" } else { "" };
    let value = half.unsigned_abs();
    let fraction = if value % 2 == 1 { ".5" } else { "" };
    format!("{sign}{}{fraction}점", value / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::board::{Kind, Piece};
    use Scoring::{Kakao, Standard};
    use Side::{Cho, Han};

    #[test]
    fn bonus_and_half_point_margin() {
        let mut b = Board::new(0, 0);
        let opening = Score::new(&b);
        assert_eq!(points(opening.total_half(Cho)), "72점");
        assert_eq!(points(opening.total_half(Han)), "73.5점");
        assert_eq!(opening.winner(), Han);
        assert_eq!(points(opening.margin_half()), "1.5점");
        b.cells[27] = None;
        let after = Score::new(&b);
        assert_eq!(after.winner(), Cho);
        assert_eq!(points(after.margin_half()), "0.5점");
    }

    #[test]
    fn both_passes_take_precedence_over_move_limit() {
        let b = Board::new(0, 0);
        for mode in [Standard, Kakao] {
            assert_eq!(
                mode.trigger(&b, 200, false, true),
                Some(Trigger::BothPassed)
            );
        }
        assert_eq!(Standard.trigger(&b, 200, false, false), None);
        assert_eq!(Kakao.trigger(&b, 199, false, false), None);
        assert_eq!(
            Kakao.trigger(&b, 200, false, false),
            Some(Trigger::MoveLimit)
        );
    }

    #[test]
    fn ten_piece_points_exclude_bonus_and_initial_position() {
        let mut b = Board::new(0, 0);
        // 한에 궁, 포, 병 둘만 남기면 기물 점수는 11점이다.
        for (n, cell) in b.cells.iter_mut().enumerate() {
            if cell.is_some_and(|p| p.side == Han) && !matches!(n, 13 | 19 | 27 | 29) {
                *cell = None;
            }
        }
        assert_eq!(b.score(Han), 11);
        assert_eq!(Kakao.trigger(&b, 50, false, false), None);
        b.cells[27] = None;
        b.cells[29] = None;
        b.cells[3] = Some(Piece {
            side: Han,
            kind: Kind::Guard,
        });
        assert_eq!(b.score(Han), 10);
        assert_eq!(Kakao.trigger(&b, 0, false, false), None);
        assert_eq!(Standard.trigger(&b, 51, false, false), None);
        assert_eq!(Kakao.trigger(&b, 51, true, false), None);
        assert_eq!(Kakao.trigger(&b, 52, false, false), Some(Trigger::Material));
    }

    #[test]
    fn captures_and_checks_extend_play_beyond_two_hundred() {
        let mut b = Board::new(0, 0);
        assert_eq!(Kakao.trigger(&b, 200, true, false), None);
        b.cells[67] = b.cells[0].take();
        assert!(b.in_check(Cho));
        assert_eq!(Kakao.trigger(&b, 201, false, false), None);
        b.cells[67] = None;
        assert_eq!(
            Kakao.trigger(&b, 202, false, false),
            Some(Trigger::MoveLimit)
        );
    }
}
