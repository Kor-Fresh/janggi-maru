use crate::domain::board::{Board, Kind, Move, Piece, Side};

pub mod gib;
pub mod preferences;
pub mod records;

pub fn coord(n: usize) -> String {
    format!("{}{}", (1 + n / 9) % 10, n % 9 + 1)
}

pub fn korean(piece: Piece) -> &'static str {
    match (piece.side, piece.kind) {
        (_, Kind::King) => piece.side.name(),
        (Side::Han, Kind::Pawn) => "병",
        _ => piece.kind.name(),
    }
}

pub fn notation(board: &Board, m: Move) -> String {
    let piece = board.cells[m.from].map(korean).unwrap_or("");
    format!("{} {}  →  {}", coord(m.from), piece, coord(m.to))
}

pub fn clock(spent: u64, minutes: u32) -> String {
    let s = if minutes == 0 {
        spent / 1000
    } else {
        (minutes as u64 * 60_000)
            .saturating_sub(spent)
            .div_ceil(1000)
    };
    format!("{:02}:{:02}", s / 60, s % 60)
}
