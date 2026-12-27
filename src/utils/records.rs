use crate::{
    domain::board::{Board, Piece, Side},
    domain::scoring::Scoring,
    store::Game,
    types::{Action, End, ResultInfo, Setup, FORMATIONS},
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub const MAX_SIZE: usize = 4 * 1024 * 1024;

/// 새 기보는 UTF-8로 읽고, 이전 장기 프로그램에서 저장한 한글 기보는 CP949도 허용한다.
pub fn read_bytes(bytes: &[u8], is_gib: bool) -> Result<Game, String> {
    if bytes.len() > MAX_SIZE {
        return Err("기보가 너무 큽니다.".into());
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(text.trim_start_matches('\u{feff}')),
        Err(_) if is_gib => encoding_rs::EUC_KR
            .decode_without_bom_handling_and_without_replacement(bytes)
            .ok_or("기보를 UTF-8 또는 한글(CP949)로 저장해 주세요.")?,
        Err(_) => return Err("장기마루 기보의 글자를 읽을 수 없습니다.".into()),
    };
    if is_gib {
        super::gib::decode(&text)
    } else {
        decode(&text)
    }
}

#[derive(Serialize, Deserialize)]
struct Record {
    version: u32,
    setup: Setup,
    first: Vec<Option<Piece>>,
    turn: Side,
    steps: Vec<(Action, [u64; 2])>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scoring_changes: Vec<(usize, Scoring)>,
    notes: Vec<String>,
    spent: [u64; 2],
    result: Option<ResultInfo>,
}

pub fn encode(game: &Game) -> String {
    let start = game.positions[0].board;
    serde_json::to_string_pretty(&Record {
        version: 1,
        setup: game.setup,
        first: start.cells.to_vec(),
        turn: start.turn,
        steps: game
            .positions
            .iter()
            .filter_map(|p| p.action.map(|a| (a, p.spent)))
            .collect(),
        scoring_changes: game
            .positions
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0].scoring != pair[1].scoring)
            .map(|(i, pair)| (i + 1, pair[1].scoring))
            .collect(),
        notes: game.positions.iter().map(|p| p.note.clone()).collect(),
        spent: game.spent,
        result: game.result,
    })
    .expect("기보 직렬화")
}

pub fn decode(text: &str) -> Result<Game, String> {
    if text.len() > MAX_SIZE {
        return Err("기보가 너무 큽니다.".into());
    }
    let r: Record = serde_json::from_str(text).map_err(|_| "장기마루 기보를 선택해 주세요.")?;
    if r.version != 1
        || !r.setup.valid_levels()
        || r.setup.minutes > 180
        || r.setup.formation.iter().any(|n| *n >= FORMATIONS.len())
        || r.steps.len() > 4096
        || r.scoring_changes.len() > r.steps.len()
        || r.notes.len() != r.steps.len() + 1
        || r.notes.iter().any(|n| n.len() > 4096)
    {
        return Err("지원하지 않는 기보 설정입니다.".into());
    }
    let first = Board {
        cells: r
            .first
            .try_into()
            .map_err(|_| "장기판 크기가 잘못되었습니다.")?,
        turn: r.turn,
    };
    first.validate()?;
    let mut game = Game::from_board(r.setup, first);
    let mut changes = r.scoring_changes.into_iter().peekable();
    // 외부 파일의 좌표를 직접 쓰지 않고 매 수를 규칙에 맞게 다시 둔다.
    for (i, (action, spent)) in r.steps.into_iter().enumerate() {
        game.spent = spent;
        game.play(action)
            .map_err(|_| format!("{}번째 수를 확인해 주세요.", i + 1))?;
        if game.cursor != i + 1 {
            return Err("잘못된 빅장 기록입니다.".into());
        }
        // 점수 방식을 바꾼 다음 수부터 새 기준으로 판정한다.
        if let Some((_, mode)) = changes.next_if(|(ply, _)| *ply == i + 1) {
            if !game.set_scoring(mode) {
                return Err("점수 방식 변경 시점이 잘못되었습니다.".into());
            }
        }
    }
    if changes.next().is_some() {
        return Err("기보에 없는 수에 점수 방식이 지정되었습니다.".into());
    }
    if let Some(result) = r.result {
        match result.reason {
            End::Resigned | End::Points | End::Draw => game.finish(result.reason),
            End::Time
                if game.setup.minutes > 0
                    && r.spent[game.board().turn.index()] >= game.setup.minutes as u64 * 60_000 =>
            {
                game.finish(End::Time)
            }
            End::Facing if game.board().facing() && game.can_pass() => game.finish(End::Facing),
            _ => {}
        }
    }
    if r.result != game.result {
        return Err("기보의 종료 상태가 일치하지 않습니다.".into());
    }
    for (p, n) in game.positions.iter_mut().zip(r.notes) {
        p.note = n
    }
    game.spent = r.spent;
    Ok(game)
}
