use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Side {
    Cho,
    Han,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Cho => Self::Han,
            Self::Han => Self::Cho,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cho => "초",
            Self::Han => "한",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Kind {
    King,
    Guard,
    Elephant,
    Horse,
    Chariot,
    Cannon,
    Pawn,
}

impl Kind {
    pub fn symbol(self, side: Side) -> &'static str {
        match (self, side) {
            (Self::King, Side::Cho) => "楚",
            (Self::King, Side::Han) => "漢",
            (Self::Guard, _) => "士",
            (Self::Elephant, _) => "象",
            (Self::Horse, _) => "馬",
            (Self::Chariot, _) => "車",
            (Self::Cannon, Side::Cho) => "包",
            (Self::Cannon, Side::Han) => "砲",
            (Self::Pawn, Side::Cho) => "卒",
            (Self::Pawn, Side::Han) => "兵",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::King => "궁",
            Self::Guard => "사",
            Self::Elephant => "상",
            Self::Horse => "마",
            Self::Chariot => "차",
            Self::Cannon => "포",
            Self::Pawn => "졸",
        }
    }

    pub fn value(self) -> i32 {
        match self {
            Self::King => 0,
            Self::Guard | Self::Elephant => 3,
            Self::Horse => 5,
            Self::Chariot => 13,
            Self::Cannon => 7,
            Self::Pawn => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub struct Piece {
    pub side: Side,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub struct Move {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    pub cells: [Option<Piece>; 90],
    pub turn: Side,
}

fn palace(sq: usize) -> Option<Side> {
    match (sq % 9, sq / 9) {
        (3..=5, 0..=2) => Some(Side::Han),
        (3..=5, 7..=9) => Some(Side::Cho),
        _ => None,
    }
}

fn offset(sq: usize, dx: i8, dy: i8) -> Option<usize> {
    let x = (sq % 9) as i8 + dx;
    let y = (sq / 9) as i8 + dy;
    ((0..9).contains(&x) && (0..10).contains(&y)).then(|| (9 * y + x) as usize)
}

#[derive(Clone, Copy)]
enum Path {
    Direct,
    Horse(usize),
    Elephant(usize, usize),
}

impl Path {
    fn clear(self, board: &Board) -> bool {
        match self {
            Self::Direct => true,
            Self::Horse(a) => board.cells[a].is_none(),
            Self::Elephant(a, b) => board.cells[a].is_none() && board.cells[b].is_none(),
        }
    }
}

#[derive(Default)]
struct Routes {
    lines: Vec<Vec<usize>>,
    steps: [Vec<(Kind, usize, Path)>; 2],
    threats: [Vec<(Kind, usize, Path)>; 2],
}

// 차와 포의 직선, 나머지 기물의 길목을 한 번만 계산한다.
// 장군 여부를 확인할 때는 도착점인 궁에서 출발점을 역으로 찾는다.
static ROUTES: LazyLock<[Routes; 90]> = LazyLock::new(|| {
    let mut all = std::array::from_fn(|_| Routes::default());
    for from in 0..90 {
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                let mut line = Vec::new();
                let mut sq = from;
                while let Some(to) = offset(sq, dx, dy) {
                    // 궁성 사선은 반드시 중앙 교차점을 거친다.
                    if diagonal && !matches!(sq, 13 | 76) && !matches!(to, 13 | 76) {
                        break;
                    }
                    line.push(to);
                    sq = to;
                }
                let Some(&to) = line.first() else { continue };
                all[from].lines.push(line);
                for side in [Side::Cho, Side::Han] {
                    let mut add = |kind, dest: usize, path| {
                        all[from].steps[side.index()].push((kind, dest, path));
                        all[dest].threats[side.index()].push((kind, from, path));
                    };
                    if palace(from) == Some(side) && palace(to) == Some(side) {
                        add(Kind::King, to, Path::Direct);
                        add(Kind::Guard, to, Path::Direct);
                    }
                    let forward = if side == Side::Cho { -1 } else { 1 };
                    if (dy == 0 || dy == forward)
                        && (!diagonal || palace(from) == Some(side.other()))
                    {
                        add(Kind::Pawn, to, Path::Direct);
                    }
                    if !diagonal {
                        // 마와 상은 먼저 한 칸 직진한 뒤 같은 방향의 사선으로 꺾는다.
                        for sign in [-1, 1] {
                            let (x, y) = (dx + sign * dy, dy + sign * dx);
                            if let Some(mid) = offset(to, x, y) {
                                add(Kind::Horse, mid, Path::Horse(to));
                                if let Some(end) = offset(mid, x, y) {
                                    add(Kind::Elephant, end, Path::Elephant(to, mid));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    all
});

impl Board {
    pub fn empty(turn: Side) -> Self {
        Self {
            cells: [None; 90],
            turn,
        }
    }

    pub fn new(cho: usize, han: usize) -> Self {
        use Kind::*;
        let mut board = Self::empty(Side::Cho);
        let formations = [
            [Horse, Elephant, Elephant, Horse],
            [Elephant, Horse, Horse, Elephant],
            [Horse, Elephant, Horse, Elephant],
            [Elephant, Horse, Elephant, Horse],
        ];
        for (side, formation) in [(Side::Cho, cho), (Side::Han, han)] {
            let mut put = |x: usize, row: usize, kind| {
                let y = if side == Side::Cho { 9 - row } else { row };
                board.cells[9 * y + x] = Some(Piece { side, kind });
            };
            for (x, kind) in [1, 2, 6, 7].into_iter().zip(formations[formation % 4]) {
                put(x, 0, kind);
            }
            for x in [0, 8] {
                put(x, 0, Chariot);
            }
            for x in [3, 5] {
                put(x, 0, Guard);
            }
            put(4, 1, King);
            for x in [1, 7] {
                put(x, 2, Cannon);
            }
            for x in [0, 2, 4, 6, 8] {
                put(x, 3, Pawn);
            }
        }
        board
    }

    pub fn score(&self, side: Side) -> i32 {
        self.cells
            .iter()
            .flatten()
            .filter(|p| p.side == side)
            .map(|p| p.kind.value())
            .sum()
    }

    pub fn validate(&self) -> Result<(), String> {
        for side in [Side::Cho, Side::Han] {
            let mut counts = [0; 7];
            for (sq, cell) in self.cells.iter().enumerate() {
                let Some(piece) = cell else { continue };
                if piece.side != side {
                    continue;
                }
                let kind = piece.kind;
                if matches!(kind, Kind::King | Kind::Guard) && palace(sq) != Some(side) {
                    return Err(format!(
                        "{}의 궁과 사는 자기 궁성 안에 놓아 주세요.",
                        side.name()
                    ));
                }
                let max = match kind {
                    Kind::King => 1,
                    Kind::Pawn => 5,
                    _ => 2,
                };
                counts[kind as usize] += 1;
                if counts[kind as usize] > max {
                    return Err(format!(
                        "{} 진영에는 {} 기물을 최대 {max}개까지 놓을 수 있습니다.",
                        side.name(),
                        if kind == Kind::Pawn && side == Side::Han {
                            "병"
                        } else {
                            kind.name()
                        }
                    ));
                }
            }
            if counts[Kind::King as usize] != 1 {
                return Err(format!("{}의 궁을 놓아 주세요.", side.name()));
            }
        }
        if self.in_check(self.turn.other()) {
            return Err("장군을 받은 쪽을 둘 차례로 지정해 주세요.".to_owned());
        }
        Ok(())
    }

    pub fn after(&self, mv: Move) -> Self {
        let mut next = self.pass();
        next.cells[mv.to] = next.cells[mv.from].take();
        next
    }

    pub fn pass(&self) -> Self {
        Self {
            turn: self.turn.other(),
            ..*self
        }
    }

    fn king(&self, side: Side) -> Option<usize> {
        let king = Some(Piece {
            side,
            kind: Kind::King,
        });
        self.cells.iter().position(|&cell| cell == king)
    }

    fn face_each_other(&self, a: usize, b: usize) -> bool {
        a % 9 == b % 9
            && (a.min(b) + 9..a.max(b))
                .step_by(9)
                .all(|s| self.cells[s].is_none())
    }

    pub fn facing(&self) -> bool {
        match (self.king(Side::Cho), self.king(Side::Han)) {
            (Some(a), Some(b)) => self.face_each_other(a, b),
            _ => false,
        }
    }

    pub fn in_check(&self, side: Side) -> bool {
        self.king(side)
            .is_some_and(|sq| self.attacked(sq, side.other()))
    }

    fn attacked(&self, sq: usize, enemy: Side) -> bool {
        let routes = &ROUTES[sq];
        for line in &routes.lines {
            let mut occupied = line.iter().filter_map(|&p| self.cells[p]);
            let Some(first) = occupied.next() else {
                continue;
            };
            if first.kind == Kind::Chariot && first.side == enemy {
                return true;
            }
            if first.kind != Kind::Cannon
                && occupied.next()
                    == Some(Piece {
                        side: enemy,
                        kind: Kind::Cannon,
                    })
            {
                return true;
            }
        }
        routes.threats[enemy.index()]
            .iter()
            .any(|&(kind, from, path)| {
                self.cells[from] == Some(Piece { side: enemy, kind }) && path.clear(self)
            })
    }

    // 한 수 쉼과 빅장 수락은 기물 이동과 별개인 대국 진행 명령이다.
    pub fn legal_moves(&self) -> Vec<Move> {
        let side = self.turn;
        let (Some(king), Some(opponent)) = (self.king(side), self.king(side.other())) else {
            return Vec::new();
        };
        let facing = self.face_each_other(king, opponent);
        let mut moves = Vec::with_capacity(48);
        for (from, cell) in self.cells.iter().enumerate() {
            let Some(piece) = cell else { continue };
            if piece.side != side {
                continue;
            }
            let mut add = |to: usize| {
                if self.cells[to].is_some_and(|p| p.side == side || p.kind == Kind::King) {
                    return;
                }
                let mv = Move { from, to };
                let next = self.after(mv);
                let own = if king == from { to } else { king };
                if !(next.attacked(own, side.other())
                    || facing && next.face_each_other(own, opponent))
                {
                    moves.push(mv);
                }
            };
            let routes = &ROUTES[from];
            if matches!(piece.kind, Kind::Chariot | Kind::Cannon) {
                for line in &routes.lines {
                    let mut needs_screen = piece.kind == Kind::Cannon;
                    for &to in line {
                        let target = self.cells[to];
                        if piece.kind == Kind::Cannon
                            && target.is_some_and(|p| p.kind == Kind::Cannon)
                        {
                            break;
                        }
                        if needs_screen {
                            needs_screen = target.is_none();
                            continue;
                        }
                        add(to);
                        if target.is_some() {
                            break;
                        }
                    }
                }
            } else {
                for &(kind, to, path) in &routes.steps[side.index()] {
                    if kind == piece.kind && path.clear(self) {
                        add(to);
                    }
                }
            }
        }
        moves
    }
}

#[cfg(test)]
mod tests {
    use super::{Board, Kind::*, Move, Piece, Side::*};

    fn position() -> Board {
        let mut b = Board::empty(Cho);
        b.cells[75] = Some(Piece {
            side: Cho,
            kind: King,
        });
        b.cells[5] = Some(Piece {
            side: Han,
            kind: King,
        });
        b
    }

    fn allows(b: &Board, from: usize, to: usize) -> bool {
        b.legal_moves().contains(&Move { from, to })
    }

    #[test]
    fn all_opening_orders_are_valid_and_balanced() {
        for cho in 0..4 {
            for han in 0..4 {
                let b = Board::new(cho, han);
                assert_eq!(b.validate(), Ok(()));
                assert_eq!((b.score(Cho), b.score(Han)), (72, 72));
                assert_eq!(b.turn, Cho);
                assert!(!b.facing() && !b.in_check(Cho));
                for mv in b.legal_moves() {
                    let next = b.after(mv);
                    assert_eq!(next.turn, Han);
                    assert_eq!(next.validate(), Ok(()));
                }
            }
        }
        let b = Board::new(0, 0);
        assert_eq!(b.legal_moves().len(), 31);
        assert_eq!(b.pass().legal_moves().len(), 31);
    }

    #[test]
    fn horse_and_elephant_cannot_cross_a_blocked_path() {
        let mut b = position();
        let pawn = Some(Piece {
            side: Han,
            kind: Pawn,
        });
        b.cells[40] = Some(Piece {
            side: Cho,
            kind: Horse,
        });
        assert!(allows(&b, 40, 23));
        b.cells[31] = pawn;
        assert!(!allows(&b, 40, 23));
        b.cells[40] = Some(Piece {
            side: Cho,
            kind: Elephant,
        });
        assert!(!allows(&b, 40, 15));
        b.cells[31] = None;
        b.cells[23] = pawn;
        assert!(!allows(&b, 40, 15));
        b.cells[23] = None;
        assert!(allows(&b, 40, 15));
    }

    #[test]
    fn cannon_needs_one_non_cannon_screen_and_cannot_capture_a_cannon() {
        let mut b = position();
        b.cells[36] = Some(Piece {
            side: Cho,
            kind: Cannon,
        });
        b.cells[40] = Some(Piece {
            side: Han,
            kind: Pawn,
        });
        assert!(!allows(&b, 36, 39));
        assert!(!allows(&b, 36, 40));
        assert!(allows(&b, 36, 41));
        b.cells[42] = Some(Piece {
            side: Han,
            kind: Cannon,
        });
        assert!(!allows(&b, 36, 42));
        assert!(!allows(&b, 36, 43));
        b.cells[42] = Some(Piece {
            side: Han,
            kind: Horse,
        });
        assert!(allows(&b, 36, 42));
        b.cells[40] = Some(Piece {
            side: Cho,
            kind: Cannon,
        });
        assert!(!allows(&b, 36, 41));
    }

    #[test]
    fn palace_crossings_follow_the_drawn_diagonals() {
        let mut b = position();
        b.cells[3] = Some(Piece {
            side: Cho,
            kind: Chariot,
        });
        assert!(allows(&b, 3, 23));
        assert!(!allows(&b, 3, 33));
        b.cells[3] = Some(Piece {
            side: Cho,
            kind: Cannon,
        });
        assert!(!allows(&b, 3, 23));
        b.cells[13] = Some(Piece {
            side: Han,
            kind: Guard,
        });
        assert!(allows(&b, 3, 23));
        b.cells[3] = None;
        b.cells[23] = Some(Piece {
            side: Cho,
            kind: Pawn,
        });
        assert!(allows(&b, 23, 13));
        assert!(!allows(&b, 23, 32));
        b.cells[66] = Some(Piece {
            side: Cho,
            kind: Guard,
        });
        assert!(allows(&b, 66, 76));
        assert!(!allows(&b, 66, 65));
        assert!(!allows(&b, 75, 67));
    }

    #[test]
    fn exposed_king_and_checkmate_are_detected() {
        let mut b = position();
        b.cells[3] = Some(Piece {
            side: Han,
            kind: Chariot,
        });
        assert!(b.in_check(Cho));
        b.cells[39] = Some(Piece {
            side: Cho,
            kind: Pawn,
        });
        assert!(!b.in_check(Cho));
        assert!(!allows(&b, 39, 40));
        assert!(allows(&b, 39, 30));
        b.cells[3] = Some(Piece {
            side: Han,
            kind: Cannon,
        });
        assert!(b.in_check(Cho));
        assert!(allows(&b, 39, 40));
        b.cells[39] = Some(Piece {
            side: Cho,
            kind: Cannon,
        });
        assert!(!b.in_check(Cho));

        let mut mate = position().pass();
        mate.cells[4] = mate.cells[5].take();
        for x in [0, 9] {
            mate.cells[x] = Some(Piece {
                side: Cho,
                kind: Chariot,
            });
        }
        assert_eq!(mate.validate(), Ok(()));
        assert!(mate.in_check(Han));
        assert!(mate.legal_moves().is_empty());
    }

    #[test]
    fn facing_is_an_offer_and_must_be_broken_if_playing_on() {
        let mut b = position();
        b.cells[76] = b.cells[75].take();
        b.cells[13] = b.cells[5].take();
        b.cells[40] = Some(Piece {
            side: Cho,
            kind: Pawn,
        });
        assert!(!b.facing());
        assert!(allows(&b, 40, 39));
        let faced = b.after(Move { from: 40, to: 39 });
        assert!(faced.facing());
        assert!(!faced.in_check(Han));
        assert!(!allows(&faced, 13, 22));
        assert!(allows(&faced, 13, 12));
    }

    #[test]
    fn editing_rejects_invalid_palaces_counts_and_turns() {
        let mut b = position();
        assert!(b.validate().is_ok());
        b.cells[40] = Some(Piece {
            side: Cho,
            kind: Guard,
        });
        assert!(b.validate().is_err());
        b.cells[40] = None;
        for sq in [36, 37, 38] {
            b.cells[sq] = Some(Piece {
                side: Han,
                kind: Horse,
            });
        }
        assert!(b.validate().is_err());
        b.cells[38] = Some(Piece {
            side: Cho,
            kind: Horse,
        });
        assert!(b.validate().is_ok());
        b.cells[14] = Some(Piece {
            side: Cho,
            kind: Pawn,
        });
        assert!(b.validate().is_err());
        assert!(b.pass().validate().is_ok());
        b.cells[5] = None;
        assert!(b.validate().is_err());
    }
}
