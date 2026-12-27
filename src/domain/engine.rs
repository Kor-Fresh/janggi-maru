use super::board::{Board, Kind, Move, Piece, Side};
use super::scoring::{Score, Scoring, HAN_BONUS_HALF};
use crate::types::Style;
use std::{
    cmp::Reverse,
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod notation;
mod opponent;
mod stockfish;
mod uci;

#[cfg(all(windows, feature = "embedded-engine"))]
mod distribution;
#[cfg(all(windows, feature = "embedded-engine"))]
pub use distribution::export_engine_source;
#[cfg(all(windows, feature = "embedded-engine"))]
pub use uci::prepare_engine;

pub use opponent::{ComputerTurn, EngineSource, SKILL_LEVELS};

const MATE: i32 = 30_000;
const INF: i32 = 32_000;
const OPENING_PLIES: usize = 20;
const GOD_LEVEL: usize = LEVEL_LIMITS.len() - 1;

// 초급부터 신까지 (제한 시간, 최대 깊이, 교환·장군 연장 깊이, 비슷한 수의 선택 변동 폭).
const LEVEL_LIMITS: [(u64, i32, i32, i32); 5] = [
    (180, 2, 0, 24),
    (480, 3, 1, 8),
    (1200, 4, 2, 2),
    (2400, 6, 3, 0),
    (4200, 8, 4, 0),
];

#[derive(Clone, Copy)]
enum Opening {
    Center {
        center: usize,
        piece: Piece,
        ready: bool,
    },
    Irregular,
}

impl Opening {
    fn new(board: &Board, moves: &[Move], style: Style, played: usize) -> Option<Self> {
        if played >= OPENING_PLIES || board.in_check(board.turn) || board.facing() {
            return None;
        }
        let kind = match style {
            Style::Auto => return None,
            Style::Irregular => return Some(Self::Irregular),
            Style::MyeonPo => Kind::Cannon,
            Style::MyeonSang => Kind::Elephant,
        };
        let center = if board.turn == Side::Cho { 67 } else { 22 };
        let piece = Piece {
            side: board.turn,
            kind,
        };
        let ready = moves
            .iter()
            .any(|m| m.to == center && board.cells[m.from] == Some(piece));
        Some(Self::Center {
            center,
            piece,
            ready,
        })
    }

    fn preference(self, board: &Board, mv: Move, next: &Board) -> i32 {
        let Self::Center {
            center,
            piece,
            ready,
        } = self
        else {
            // 변칙에서는 양 끝 졸·병을 트고 측면으로 마나 차를 일찍 꺼낸다.
            let row = if board.turn == Side::Cho {
                9 - mv.from / 9
            } else {
                mv.from / 9
            };
            return match board.cells[mv.from].unwrap().kind {
                Kind::Pawn
                    if row == 3 && matches!(mv.from % 9, 0 | 8) && mv.from / 9 == mv.to / 9 =>
                {
                    96
                }
                Kind::Horse if row == 0 && matches!(mv.to % 9, 0 | 8) => 64,
                Kind::Chariot
                    if row == 0
                        && matches!(mv.from % 9, 0 | 8)
                        && mv.from % 9 == mv.to % 9
                        && mv.from.abs_diff(mv.to) >= 27 =>
                {
                    72
                }
                _ => 0,
            };
        };
        // 완성한 포진은 가급적 유지하되 기물 손해나 외통을 감수하면서 고집하지 않는다.
        if board.cells[center] == Some(piece) {
            // 면상이 서면 양쪽 졸·병을 중앙 졸·병 곁으로 모아 면을 보강한다.
            if piece.kind == Kind::Elephant
                && matches!(mv.to % 9, 3 | 5)
                && matches!(mv.from % 9, 2 | 6)
                && mv.from / 9 == mv.to / 9
                && board.cells[mv.from].unwrap().kind == Kind::Pawn
                && board.cells[mv.to / 9 * 9 + 4] == board.cells[mv.from]
            {
                return 36;
            }
            return if mv.from == center { -80 } else { 0 };
        }
        if ready {
            return if next.cells[center] == Some(piece) {
                112
            } else {
                0
            };
        }
        // 마를 전개해 포의 다리를 놓거나 상의 길목을 비우는 준비 수도 찾는다.
        // 실제 상대 응수 뒤에는 새 국면의 합법수로 다시 판단한다.
        if matches!(board.cells[mv.from].unwrap().kind, Kind::King | Kind::Guard) {
            return 0;
        }
        if next
            .pass()
            .legal_moves()
            .iter()
            .any(|m| m.to == center && next.cells[m.from] == Some(piece))
        {
            80
        } else {
            0
        }
    }
}

/// 현재 차례에서 가장 좋은 수를 최대 세 개 반환한다. 점수 100이 기물 점수 1점이다.
pub fn analyze(board: Board, level: usize, cancel: &AtomicBool) -> Vec<(Move, i32)> {
    analyze_at(board, level, cancel, Scoring::Standard, 0)
}

pub fn analyze_at(
    board: Board,
    level: usize,
    cancel: &AtomicBool,
    scoring: Scoring,
    played: usize,
) -> Vec<(Move, i32)> {
    analyze_with_style(board, level, cancel, scoring, played, Style::Auto)
}

pub fn analyze_with_style(
    board: Board,
    level: usize,
    cancel: &AtomicBool,
    scoring: Scoring,
    played: usize,
    style: Style,
) -> Vec<(Move, i32)> {
    let budget = Duration::from_millis(LEVEL_LIMITS[level.min(GOD_LEVEL)].0);
    analyze_until(
        board,
        level,
        cancel,
        scoring,
        played,
        style,
        Instant::now() + budget,
    )
}

fn analyze_until(
    board: Board,
    level: usize,
    cancel: &AtomicBool,
    scoring: Scoring,
    played: usize,
    style: Style,
    deadline: Instant,
) -> Vec<(Move, i32)> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let (_, max_depth, extra, variation) = LEVEL_LIMITS[level.min(GOD_LEVEL)];
    let mut search = Search {
        deadline,
        cancel,
        scoring,
        played,
        extra: 0,
        killers: vec![None; (max_depth + extra) as usize],
        table: HashMap::new(),
    };
    let salt = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let moves = board.legal_moves();
    let opening = Opening::new(&board, &moves, style, played);
    let mut roots: Vec<_> = moves
        .into_iter()
        .map(|mv| {
            let next = board.after(mv);
            let preference = opening.map_or(0, |o| o.preference(&board, mv, &next));
            (mv, -evaluate(&next) + preference, preference)
        })
        .collect();
    roots.sort_by_key(|&(_, value, _)| Reverse(value));

    // 먼저 모든 후보에 대해 상대가 즉시 잡을 수 있는 기물을 확인한다.
    // 이후 깊이를 늘리며, 도중에 시간이 끝나면 직전의 완성된 결과만 사용한다.
    'deepen: for depth in 2..=max_depth {
        search.extra = if depth == 2 { 0 } else { extra };
        let mut next = Vec::with_capacity(roots.len());
        let mut best = [-INF; 3];
        for &(mv, _, preference) in &roots {
            // 세 번째 후보를 넘어설 수 없는 가지는 일찍 잘라낸다.
            let beta = (-best[2] + variation + preference.max(0)).min(INF);
            let captured = board.cells[mv.to].is_some();
            let after = board.after(mv);
            let Some(reply) = search.negamax(&after, depth - 1, 1, -INF, beta, captured) else {
                break 'deepen;
            };
            let mut score = -reply;
            // 비슷한 수끼리만 선택이 달라지게 하되 외통의 우선순위는 유지한다.
            if (variation > 0 || preference != 0)
                && score.abs() < MATE - 100
                && scoring
                    .trigger(&after, played + 1, captured, false)
                    .is_none()
            {
                let seed = salt ^ ((mv.from * 90 + mv.to) as u32);
                let random = seed.wrapping_mul(0x9e37_79b9).rotate_right(13);
                score += preference + (random % (variation * 2 + 1) as u32) as i32 - variation;
            }
            next.push((mv, score, preference));
            if score > best[2] {
                best[2] = score;
                best.sort_unstable_by_key(|v| Reverse(*v));
            }
        }
        next.sort_by_key(|&(_, score, _)| Reverse(score));
        roots = next;
        if roots.is_empty() || best[0] >= MATE - depth {
            break;
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }
    roots
        .into_iter()
        .take(3)
        .map(|(mv, score, _)| (mv, score))
        .collect()
}

struct Search<'a> {
    deadline: Instant,
    cancel: &'a AtomicBool,
    scoring: Scoring,
    played: usize,
    extra: i32,
    killers: Vec<Option<Move>>,
    table: HashMap<(Board, usize), Entry>,
}

// 수순만 다른 같은 국면에서는 이미 읽은 수를 우선한다. 점수는 그 깊이의 탐색을
// 끝낸 경우에만 재사용하고, 수 제한과 외통 점수를 위해 경과 수도 구분한다.
struct Entry {
    depth: i32,
    first: Move,
    exact: Option<i32>,
}

impl Search<'_> {
    fn negamax(
        &mut self,
        board: &Board,
        depth: i32,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        captured: bool,
    ) -> Option<i32> {
        if self.cancel.load(Ordering::Relaxed) || Instant::now() >= self.deadline {
            return None;
        }
        // 자동 판정이 끝난 국면은 배치 가중치 없이 실제 점수 차로 평가한다.
        if self
            .scoring
            .trigger(board, self.played + ply, captured, false)
            .is_some()
        {
            let score = Score::new(board);
            return Some(
                (score.total_half(board.turn) - score.total_half(board.turn.other())) * 50,
            );
        }
        let previous = (depth > 0)
            .then(|| self.table.get(&(*board, ply)))
            .flatten();
        if let Some(entry) = previous {
            if entry.depth == depth && entry.exact.is_some() {
                return entry.exact;
            }
        }
        let original_alpha = alpha;
        let checked = board.in_check(board.turn);
        let mut best = if !checked && board.facing() { 0 } else { -INF };
        // 수읽기 끝에서 교환이 이어지면 잡는 수와 장군에 응수하는 수를 더 살핀다.
        if depth <= 0 && !checked {
            best = best.max(evaluate(board));
            if depth <= -self.extra || best >= beta {
                return Some(best);
            }
        }
        alpha = alpha.max(best);
        if alpha >= beta {
            return Some(best);
        }
        let mut moves = board.legal_moves();
        if moves.is_empty() {
            return Some(if checked { -MATE + ply as i32 } else { 0 });
        }
        if depth <= -self.extra {
            return Some(evaluate(board));
        }
        if depth <= 0 && !checked {
            moves.retain(|m| board.cells[m.to].is_some());
        }
        // 비싼 기물을 싼 기물로 잡는 수와 같은 깊이에서 효과가 좋았던 응수를 먼저 읽는다.
        moves.sort_unstable_by_key(|m| {
            Reverse(if previous.is_some_and(|entry| entry.first == *m) {
                400
            } else if let Some(victim) = board.cells[m.to] {
                100 + victim.kind.value() * 16 - board.cells[m.from].unwrap().kind.value()
            } else if self.killers[ply] == Some(*m) {
                50
            } else {
                0
            })
        });
        let mut first = None;
        for mv in moves {
            let score = -self.negamax(
                &board.after(mv),
                depth - 1,
                ply + 1,
                -beta,
                -alpha,
                board.cells[mv.to].is_some(),
            )?;
            if score > best {
                best = score;
                first = Some(mv);
            }
            alpha = alpha.max(best);
            if alpha >= beta {
                if board.cells[mv.to].is_none() {
                    self.killers[ply] = Some(mv);
                }
                break;
            }
        }
        if depth > 0 && self.table.len() < 32_768 {
            if let Some(first) = first {
                self.table.insert(
                    (*board, ply),
                    Entry {
                        depth,
                        first,
                        exact: (original_alpha < best && best < beta).then_some(best),
                    },
                );
            }
        }
        Some(best)
    }
}

fn evaluate(board: &Board) -> i32 {
    // 한의 덤 1.5점과 기물의 전개, 궁성 수비, 졸의 전진을 함께 평가한다.
    let mut score = -HAN_BONUS_HALF * 50;
    for (index, &cell) in board.cells.iter().enumerate() {
        let Some(Piece { side, kind }) = cell else {
            continue;
        };
        let file = (index as i32 % 9 - 4).abs();
        let row = index as i32 / 9;
        let advance = if side == Side::Cho { 9 - row } else { row };
        let placement = match kind {
            Kind::King => -10 * (file + (advance - 1).abs()),
            Kind::Guard => -3 * advance,
            Kind::Elephant => 3 * advance.min(4) - file,
            Kind::Horse => 6 * advance.min(4) - 3 * file,
            Kind::Chariot => 4 * advance.min(3) - 2 * file,
            Kind::Cannon => 2 * advance.min(4) - 2 * file,
            Kind::Pawn => {
                let attack = if advance >= 7 && file <= 2 { 20 } else { 0 };
                5 * advance.min(8) - 2 * file + attack
            }
        };
        let value = kind.value() * 100 + placement;
        score += if side == Side::Cho { value } else { -value };
    }
    if board.turn == Side::Cho {
        score
    } else {
        -score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;
    use Side::*;

    fn position(extra: &[(usize, Side, Kind)]) -> Board {
        let mut board = Board::empty(Cho);
        for &(at, side, kind) in [(4, Han, King), (76, Cho, King), (49, Cho, Pawn)]
            .iter()
            .chain(extra)
        {
            board.cells[at] = Some(Piece { side, kind });
        }
        board
    }

    #[test]
    fn cancellation_and_ranked_results() {
        let board = Board::new(0, 0);
        assert!(analyze(board, 2, &AtomicBool::new(true)).is_empty());
        let top = analyze(board, 0, &AtomicBool::new(false));
        assert_eq!(top.len(), 3);
        assert!(top.windows(2).all(|w| w[0].1 >= w[1].1));
        let legal = board.legal_moves();
        assert!(top.iter().all(|(mv, _)| legal.contains(mv)));
    }

    fn play_opening(board: Board, style: Style, played: usize) -> Board {
        let (mv, _) = analyze_with_style(
            board,
            0,
            &AtomicBool::new(false),
            Scoring::Standard,
            played,
            style,
        )[0];
        assert!(board.legal_moves().contains(&mv));
        board.after(mv)
    }

    #[test]
    fn both_sides_develop_the_chosen_center_piece() {
        for side in [Cho, Han] {
            let center = if side == Cho { 67 } else { 22 };
            for (style, kind) in [(Style::MyeonPo, Cannon), (Style::MyeonSang, Elephant)] {
                // 양쪽 상이 모두 안에 있으면 한 번의 마 전개로는 면상을 만들 수 없다.
                let first = usize::from(kind == Elephant);
                for formation in first..4 {
                    let mut b = Board::new(formation, formation);
                    b.turn = side;
                    let prepared = play_opening(b, style, 0);
                    let finished = play_opening(prepared.pass(), style, 2);
                    assert_eq!(finished.cells[center], Some(Piece { side, kind }));
                }
            }
        }
    }

    #[test]
    fn opening_does_not_offer_a_cannon_to_a_pawn() {
        let board = position(&[(64, Cho, Cannon), (65, Cho, Horse), (58, Han, Pawn)]);
        let center = Move { from: 64, to: 67 };
        assert!(board.legal_moves().contains(&center));
        assert!(board
            .after(center)
            .legal_moves()
            .contains(&Move { from: 58, to: 67 }));
        assert_ne!(play_opening(board, Style::MyeonPo, 2), board.after(center));
    }

    #[test]
    fn irregular_plays_on_a_flank_and_all_styles_expire() {
        for b in [Board::new(0, 0), Board::new(1, 1).pass()] {
            let next = play_opening(b, Style::Irregular, 0);
            let taken = (0..90)
                .find(|&sq| b.cells[sq].is_some() && next.cells[sq].is_none())
                .unwrap();
            assert!(matches!(taken % 9, 0 | 1 | 2 | 6 | 7 | 8));
            assert!(matches!(b.cells[taken].unwrap().kind, Horse | Pawn));
            let moves = b.legal_moves();
            assert!(Opening::new(&b, &moves, Style::Auto, 0).is_none());
            for style in [Style::MyeonSang, Style::MyeonPo, Style::Irregular] {
                assert!(Opening::new(&b, &moves, style, 19).is_some());
                assert!(Opening::new(&b, &moves, style, 20).is_none());
            }
        }
    }

    #[test]
    fn stronger_levels_read_deeper_and_all_prioritize_mate() {
        assert_eq!(LEVEL_LIMITS.len(), crate::types::LEVELS.len());
        for pair in LEVEL_LIMITS.windows(2) {
            let (time, depth, extra, variation) = pair[0];
            let (time2, depth2, extra2, variation2) = pair[1];
            assert!(time < time2 && depth < depth2 && extra < extra2 && variation >= variation2);
        }
        let board = position(&[(9, Cho, Chariot), (28, Cho, Chariot)]);
        for level in 0..LEVEL_LIMITS.len() {
            let (_, score) = analyze_with_style(
                board,
                level,
                &AtomicBool::new(false),
                Scoring::Standard,
                1,
                Style::Irregular,
            )[0];
            assert_eq!(score, MATE - 1);
        }
    }

    #[test]
    fn finds_immediate_mate() {
        let board = position(&[(9, Cho, Chariot), (28, Cho, Chariot)]);
        let (mv, score) = analyze(board, 0, &AtomicBool::new(false))[0];
        let next = board.after(mv);
        assert!(next.in_check(Han));
        assert!(next.legal_moves().is_empty());
        assert_eq!(score, MATE - 1);
    }

    #[test]
    fn avoids_losing_chariot_for_pawn() {
        let board = position(&[(45, Cho, Chariot), (27, Han, Pawn), (35, Han, Chariot)]);
        let (mv, _) = analyze(board, 0, &AtomicBool::new(false))[0];
        assert_ne!(mv, Move { from: 45, to: 27 });
    }
}
