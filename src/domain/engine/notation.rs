use crate::domain::board::{Board, Kind, Move, Side};

// Fairy-Stockfish의 장기 FEN은 위쪽 한 진영부터 읽고 초를 대문자로 쓴다.
pub(super) fn fen(board: &Board, played: usize) -> String {
    let mut placement = String::with_capacity(100);
    for (row, cells) in board.cells.as_chunks::<9>().0.iter().enumerate() {
        if row != 0 {
            placement.push('/');
        }
        let mut empty = 0;
        for cell in cells {
            let Some(piece) = cell else {
                empty += 1;
                continue;
            };
            if empty > 0 {
                placement.push(char::from(b'0' + empty));
                empty = 0;
            }
            let letter = match piece.kind {
                Kind::King => 'k',
                Kind::Guard => 'a',
                Kind::Elephant => 'b',
                Kind::Horse => 'n',
                Kind::Chariot => 'r',
                Kind::Cannon => 'c',
                Kind::Pawn => 'p',
            };
            placement.push(if piece.side == Side::Cho {
                letter.to_ascii_uppercase()
            } else {
                letter
            });
        }
        if empty > 0 {
            placement.push(char::from(b'0' + empty));
        }
    }
    let turn = if board.turn == Side::Cho { 'w' } else { 'b' };
    format!("{placement} {turn} - - 0 {}", played / 2 + 1)
}

pub(super) fn move_name(mv: Move) -> String {
    let file = |sq: usize| char::from(b'a' + (sq % 9) as u8);
    let rank = |sq: usize| 10 - sq / 9;
    format!(
        "{}{}{}{}",
        file(mv.from),
        rank(mv.from),
        file(mv.to),
        rank(mv.to)
    )
}

// 한 수 쉼은 현재 차례의 궁이 제자리로 이동하는 수로 나타낸다.
pub(super) fn pass_name(board: &Board) -> Option<String> {
    let from = board.cells.iter().position(|cell| {
        cell.is_some_and(|piece| piece.side == board.turn && piece.kind == Kind::King)
    })?;
    Some(move_name(Move { from, to: from }))
}

fn parse_square(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let (&file, rest) = bytes.split_first()?;
    if !(b'a'..=b'i').contains(&file) {
        return None;
    }
    let (rank, tail) = match rest {
        [b'1', b'0', tail @ ..] => (10, tail),
        [rank @ b'1'..=b'9', tail @ ..] => (rank - b'0', tail),
        _ => return None,
    };
    Some((usize::from((10 - rank) * 9 + file - b'a'), tail))
}

pub(super) fn parse_move(name: &str) -> Option<Move> {
    let (from, rest) = parse_square(name.as_bytes())?;
    let (to, rest) = parse_square(rest)?;
    rest.is_empty().then_some(Move { from, to })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fen_matches_engine_and_preserves_custom_formations() {
        assert_eq!(
            fen(&Board::new(0, 0), 0),
            "rnba1abnr/4k4/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C5C1/4K4/RNBA1ABNR w - - 0 1"
        );
        let board = Board::new(1, 2).after(Move { from: 54, to: 45 });
        assert_eq!(
            fen(&board, 7),
            "rnba1anbr/4k4/1c5c1/p1p1p1p1p/9/P8/2P1P1P1P/1C5C1/4K4/RBNA1ANBR b - - 0 4"
        );
    }

    #[test]
    fn pass_uses_current_king_square() {
        let board = Board::new(0, 0);
        assert_eq!(pass_name(&board).as_deref(), Some("e2e2"));
        assert_eq!(pass_name(&board.pass()).as_deref(), Some("e9e9"));
        let moved = board.after(Move { from: 76, to: 84 }).pass();
        assert_eq!(pass_name(&moved).as_deref(), Some("d1d1"));
        assert_eq!(pass_name(&Board::empty(Side::Han)), None);
    }

    #[test]
    fn all_coordinates_round_trip_including_rank_ten() {
        assert_eq!(parse_move("a10i1"), Some(Move { from: 0, to: 89 }));
        assert_eq!(parse_move("i10a10"), Some(Move { from: 8, to: 0 }));
        for from in 0..90 {
            for to in 0..90 {
                let mv = Move { from, to };
                assert_eq!(parse_move(&move_name(mv)), Some(mv));
            }
        }
    }

    #[test]
    fn rejects_invalid_engine_coordinates() {
        for name in [
            "", "0000", "(none)", "a1", "a10i", "j1e2", "a1j9", "A1i2", "가1a2", "a1a0", "a11a2",
            "a01a2", "a1a11", "a1a2p", "a1a2 ",
        ] {
            assert_eq!(parse_move(name), None, "{name}");
        }
    }
}
