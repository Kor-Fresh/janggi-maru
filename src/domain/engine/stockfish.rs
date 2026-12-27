use super::{
    notation::{fen, move_name, parse_move, pass_name},
    uci::Session,
    ComputerTurn, Move, Opening, Score,
};
use crate::types::Action;
use std::{
    cmp::Reverse,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

const MAX_CHOICES: usize = 5;

#[cfg(test)]
mod tests;

fn position(turn: &ComputerTurn) -> Option<String> {
    let Some((first, _)) = turn.history.first() else {
        return Some(format!("position fen {}", fen(&turn.board, turn.played)));
    };
    let mut command = format!(
        "position fen {} moves",
        fen(first, turn.played - turn.history.len())
    );
    for (board, action) in &turn.history {
        let name = match action {
            Action::Play(mv) => move_name(*mv),
            Action::Pass => pass_name(board)?,
        };
        command.push(' ');
        command.push_str(&name);
    }
    Some(command)
}

fn ready(session: &Session, deadline: Instant, cancel: &AtomicBool) -> Option<()> {
    while session.read(deadline, cancel)? != "readyok" {}
    Some(())
}

fn configure(
    session: &mut Session,
    skill: i32,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Option<()> {
    session.send("uci")?;
    let mut fairy = false;
    let mut janggi = false;
    let mut strength = false;
    loop {
        let line = session.read(deadline, cancel)?;
        if line == "uciok" {
            break;
        }
        fairy |= line.starts_with("id name Fairy-Stockfish");
        janggi |= line.starts_with("option name UCI_Variant ")
            && line.split_whitespace().any(|v| v == "janggi");
        if line.starts_with("option name Skill Level type spin ") {
            let fields: Vec<_> = line.split_whitespace().collect();
            let bound = |name| {
                fields
                    .windows(2)
                    .find(|v| v[0] == name)?
                    .get(1)?
                    .parse::<i32>()
                    .ok()
            };
            strength = (bound("min")?..=bound("max")?).contains(&skill);
        }
    }
    if !fairy || !janggi || !strength {
        return None;
    }
    session.send("setoption name UCI_Variant value janggi")?;
    session.send(&format!("setoption name Skill Level value {skill}"))?;
    session.send("setoption name Use NNUE value true")?;
    session.send("ucinewgame")?;
    session.send("isready")?;
    ready(session, deadline, cancel)
}

// 엔진의 한 수 쉼은 궁의 제자리 이동이다. 일반 착수와 쉼 모두 앱의 규칙으로 재검사한다.
fn action(turn: &ComputerTurn, name: &str, legal: &[Move]) -> Option<Action> {
    let board = &turn.board;
    let mv = parse_move(name)?;
    if mv.from == mv.to {
        if board.in_check(board.turn) || pass_name(board)?.as_str() != name {
            return None;
        }
        let both_passed = turn.history.last().is_some_and(|&(_, a)| a == Action::Pass);
        if !board.facing()
            && turn
                .scoring
                .trigger(&board.pass(), turn.played + 1, false, both_passed)
                .is_some()
            && Score::new(board).winner() != board.turn
            && !legal.is_empty()
        {
            return None;
        }
        return Some(Action::Pass);
    }
    legal.contains(&mv).then_some(Action::Play(mv))
}

fn ends_on_points(turn: &ComputerTurn, mv: Move) -> bool {
    turn.scoring
        .trigger(
            &turn.board.after(mv),
            turn.played + 1,
            turn.board.cells[mv.to].is_some(),
            false,
        )
        .is_some()
}

pub(super) fn search(
    path: &Path,
    turn: &ComputerTurn,
    skill: i32,
    think: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Option<Action> {
    let mut session = Session::start(path)?;
    configure(
        &mut session,
        skill,
        deadline.min(Instant::now() + Duration::from_secs(1)),
        cancel,
    )?;
    let legal = turn.board.legal_moves();
    let opening = Opening::new(&turn.board, &legal, turn.style, turn.played);
    let mut preferred = Vec::new();
    if let Some(opening) = opening {
        for &mv in &legal {
            let pref = opening.preference(&turn.board, mv, &turn.board.after(mv));
            if pref != 0 && !ends_on_points(turn, mv) {
                preferred.push((mv, pref));
            }
        }
    }
    session.send(&position(turn)?)?;
    let available = think.min(
        deadline
            .checked_duration_since(Instant::now())?
            .saturating_sub(Duration::from_millis(60)),
    );
    if available < Duration::from_millis(10) {
        return None;
    }
    // 자동과 전술 국면은 한 번에 전부 읽는다. 기풍 후보가 있으면 일부 시간을 비교에 남긴다.
    let compare = preferred.iter().any(|&(_, pref)| pref > 0);
    let primary = if compare {
        available * 2 / 3
    } else {
        available
    };
    session.send(&format!("go movetime {}", primary.as_millis()))?;
    let mut mate = false;
    let best = loop {
        let line = session.read(deadline, cancel)?;
        if let Some(reply) = line.strip_prefix("bestmove ") {
            break action(turn, reply.split_whitespace().next()?, &legal)?;
        }
        if line.starts_with("info depth ") && line.contains(" score ") {
            mate = line.contains(" score mate ");
        }
    };
    let Action::Play(mv) = best else {
        return Some(best);
    };
    if ends_on_points(turn, mv) {
        // 외부 엔진이 모르는 앱 전용 판정으로 즉시 지는 수는 자체 엔진에서 다시 읽는다.
        return (Score::new(&turn.board.after(mv)).winner() == turn.board.turn).then_some(best);
    }
    if !compare || mate {
        return Some(best);
    }
    let base = preferred.iter().find(|p| p.0 == mv).map_or(0, |p| p.1);
    preferred.retain(|p| p.1 > base);
    if preferred.is_empty() {
        return Some(best);
    }
    preferred.sort_by_key(|&(_, bonus)| Reverse(bonus));
    preferred.truncate(MAX_CHOICES - 1);
    preferred.insert(0, (mv, base));
    let selected = compare_opening(
        &mut session,
        &preferred,
        available - primary,
        deadline,
        cancel,
    );
    Some(Action::Play(selected.unwrap_or(mv)))
}

// 기풍을 지원하지 않는 UCI에서는 원래 응수와 포진 후보를 같은 깊이로 다시 읽는다.
fn compare_opening(
    session: &mut Session,
    choices: &[(Move, i32)],
    budget: Duration,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Option<Move> {
    session.send(&format!("setoption name MultiPV value {}", choices.len()))?;
    session.send("isready")?;
    ready(session, deadline, cancel)?;
    let time = budget.min(
        deadline
            .checked_duration_since(Instant::now())?
            .saturating_sub(Duration::from_millis(30)),
    );
    if time < Duration::from_millis(10) {
        return None;
    }
    let names = choices
        .iter()
        .map(|&(mv, _)| move_name(mv))
        .collect::<Vec<_>>()
        .join(" ");
    session.send(&format!(
        "go movetime {} searchmoves {names}",
        time.as_millis()
    ))?;
    let mut scores = OpeningScores::default();
    loop {
        let line = session.read(deadline, cancel)?;
        if line.starts_with("bestmove ") {
            return scores.select(choices);
        }
        scores.update(&line, choices);
    }
}

#[derive(Default)]
struct OpeningScores {
    depth: usize,
    current: [Option<i32>; MAX_CHOICES],
    complete: Option<[Option<i32>; MAX_CHOICES]>,
}

impl OpeningScores {
    fn update(&mut self, line: &str, choices: &[(Move, i32)]) -> Option<()> {
        if !line.starts_with("info depth ") || line.contains("bound ") {
            return None;
        }
        if line.contains(" score mate ") {
            self.complete = None;
            self.current.fill(None);
            return None;
        }
        let field = |prefix| line.split_once(prefix)?.1.split_whitespace().next();
        let depth = field(" depth ")?.parse().ok()?;
        let score = field(" score cp ")?.parse::<i32>().ok()?;
        let mv = parse_move(field(" pv ")?)?;
        let index = choices.iter().position(|p| p.0 == mv)?;
        if depth < self.depth || score.unsigned_abs() > 100_000 {
            return None;
        }
        if depth > self.depth {
            self.current.fill(None);
            self.depth = depth;
        }
        self.current[index] = Some(score);
        if self.current[..choices.len()].iter().all(Option::is_some) {
            self.complete = Some(self.current);
        }
        Some(())
    }

    fn select(&self, choices: &[(Move, i32)]) -> Option<Move> {
        let scores = &self.complete?;
        let best = scores.iter().flatten().max()?;
        // 장기마루의 기물 점수와 엔진의 cp는 단위가 다르다. 기풍 때문에 60cp 넘게 양보하지 않는다.
        let mut ranked = choices
            .iter()
            .enumerate()
            .filter_map(|(i, &(mv, pref))| {
                let cp = scores[i]?;
                (best - cp <= 60).then_some((mv, cp + pref / 2, pref))
            })
            .collect::<Vec<_>>();
        ranked.sort_by_key(|p| Reverse(p.1));
        let &(_, top, preference) = ranked.first()?;
        ranked.retain(|p| p.2 == preference && top - p.1 <= 10);
        // 비슷한 전개가 여럿이면 높은 순위에 더 많은 비중을 둔다.
        let n = ranked.len();
        let mut ticket = fastrand::usize(..n * (n + 1) / 2);
        for (i, (mv, _, _)) in ranked.into_iter().enumerate() {
            if ticket < n - i {
                return Some(mv);
            }
            ticket -= n - i;
        }
        None
    }
}
