use super::board::{Board, Kind, Piece, Side};

pub struct Problem {
    pub name: &'static str,
    pub hint: &'static str,
    pub board: Board,
}

// 왼쪽 위를 (0, 0)으로 하여 기물 종류와 가로·세로 좌표로 배치한다.
fn position(cho: &[(Kind, usize, usize)], han: &[(Kind, usize, usize)]) -> Board {
    let mut board = Board::empty(Side::Cho);
    for (side, pieces) in [(Side::Cho, cho), (Side::Han, han)] {
        for &(kind, x, y) in pieces {
            let square = &mut board.cells[y * 9 + x];
            assert!(square.is_none());
            *square = Some(Piece { side, kind });
        }
    }
    board
}

/// 모든 문제는 초가 한 수를 두어 한을 외통으로 몰면 풀린다.
pub fn problems() -> Vec<Problem> {
    use Kind::{Cannon, Chariot, Elephant, Guard, Horse, King, Pawn};

    vec![
        Problem {
            name: "두 줄의 그물",
            hint: "차 두 대로 맨 위 두 줄을 나란히 막아 보세요.",
            board: position(
                &[(King, 5, 8), (Chariot, 8, 6), (Chariot, 1, 1)],
                &[(King, 3, 0)],
            ),
        },
        Problem {
            name: "한 칸의 힘",
            hint: "차가 지켜 주는 졸을 궁성 안으로 밀어 보세요.",
            board: position(
                &[(King, 3, 8), (Pawn, 4, 2), (Chariot, 4, 6)],
                &[(King, 4, 0)],
            ),
        },
        Problem {
            name: "닫힌 퇴로",
            hint: "차가 퇴로를 막았어요. 궁성 밖에서 마로 공격해 보세요.",
            board: position(
                &[(King, 5, 8), (Horse, 6, 4), (Chariot, 5, 2)],
                &[(King, 3, 1)],
            ),
        },
        Problem {
            name: "두 개의 다리",
            hint: "포가 움직일 때와 장군을 부를 때 넘는 말이 달라요.",
            board: position(
                &[(King, 4, 8), (Cannon, 0, 4), (Pawn, 5, 3), (Chariot, 4, 4)],
                &[(King, 5, 0)],
            ),
        },
        Problem {
            name: "궁성의 길목",
            hint: "마가 지키는 궁성 한가운데로 졸이 갈 수 있어요.",
            board: position(
                &[(King, 4, 8), (Pawn, 3, 2), (Horse, 2, 0)],
                &[(King, 3, 0), (Guard, 4, 1)],
            ),
        },
        Problem {
            name: "멀리 돌아서",
            hint: "상을 왼쪽 끝으로 빼서 긴 공격로를 만들어 보세요.",
            board: position(
                &[(King, 5, 8), (Elephant, 2, 1), (Horse, 5, 2), (Pawn, 4, 3)],
                &[(King, 3, 2), (Guard, 4, 1)],
            ),
        },
        Problem {
            name: "숨은 공격수",
            hint: "마를 옮겨 차의 길을 열고 한의 퇴로도 막아 보세요.",
            board: position(
                &[(King, 5, 8), (Horse, 3, 3), (Chariot, 3, 6)],
                &[(King, 3, 2), (Guard, 4, 1)],
            ),
        },
        Problem {
            name: "모서리의 비밀",
            hint: "궁성의 대각선에서도 포는 가운데 말을 넘을 수 있어요.",
            board: position(
                &[
                    (King, 4, 8),
                    (Cannon, 6, 2),
                    (Horse, 4, 1),
                    (Elephant, 1, 2),
                    (Pawn, 5, 2),
                ],
                &[(King, 5, 0)],
            ),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_position_has_one_intended_mate() {
        let answers = [
            ((8, 6), (8, 0)),
            ((4, 2), (4, 1)),
            ((6, 4), (4, 3)),
            ((0, 4), (5, 4)),
            ((3, 2), (4, 1)),
            ((2, 1), (0, 4)),
            ((3, 3), (5, 4)),
            ((6, 2), (3, 2)),
        ];
        let problems = problems();
        assert_eq!(problems.len(), answers.len());
        for (problem, answer) in problems.into_iter().zip(answers) {
            let board = problem.board;
            board.validate().expect(problem.name);
            assert!(
                !board.in_check(board.turn) && !board.facing(),
                "{}",
                problem.name
            );
            let solutions: Vec<_> = board
                .legal_moves()
                .into_iter()
                .filter(|&mv| {
                    let next = board.after(mv);
                    !next.facing() && next.in_check(next.turn) && next.legal_moves().is_empty()
                })
                .map(|mv| ((mv.from % 9, mv.from / 9), (mv.to % 9, mv.to / 9)))
                .collect();
            assert_eq!(solutions, [answer], "{}", problem.name);
        }
    }
}
