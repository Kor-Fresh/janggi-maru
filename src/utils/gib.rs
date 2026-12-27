use crate::{
    domain::board::{Kind, Move},
    domain::scoring::Scoring,
    store::Game,
    types::{Action, Setup, FORMATIONS},
};

fn square(s: &str) -> Option<usize> {
    let (row, file) = match s.as_bytes() {
        [file] => (0, *file),
        [row @ b'0'..=b'9', file] => (row - b'0', *file),
        _ => return None,
    };
    // 열 번째 행은 0이며, 숫자로 저장하면 앞의 0이 생략되기도 한다.
    (b'1'..=b'9')
        .contains(&file)
        .then(|| ((row + 9) % 10 * 9 + file - b'1') as usize)
}

fn piece_kind(c: char) -> Option<Kind> {
    match c {
        '차' | '車' | '俥' => Some(Kind::Chariot),
        '포' | '包' | '炮' | '砲' => Some(Kind::Cannon),
        '마' | '馬' | '傌' => Some(Kind::Horse),
        '상' | '象' | '相' => Some(Kind::Elephant),
        '사' | '士' | '仕' => Some(Kind::Guard),
        '궁' | '장' | '초' | '한' | '楚' | '漢' | '宮' | '將' => Some(Kind::King),
        '졸' | '병' | '卒' | '兵' => Some(Kind::Pawn),
        _ => None,
    }
}

struct Step {
    action: Action,
    kind: Option<Kind>,
    capture: Option<Kind>,
    seconds: Option<u32>,
}

fn parse_move(token: &str) -> Option<Step> {
    let token = token
        .trim_end_matches(['!', '?', '+', '#'])
        .trim_end_matches("장군");
    if matches!(token, "한수쉼" | "한수쉬기" | "쉼" | "----" | "0000") {
        return Some(Step {
            action: Action::Pass,
            kind: None,
            capture: None,
            seconds: None,
        });
    }
    // 긴 표기는 기물 앞에 진영을 붙이고, 도착점 뒤에 잡힌 기물을 덧붙인다.
    let capture = token.chars().last().and_then(piece_kind);
    let token = if capture.is_some() {
        token.strip_suffix(token.chars().last()?)?
    } else {
        token
    };
    let (from, kind, to) = if let Some(index) = token.find(|c: char| !c.is_ascii_digit()) {
        let (from, rest) = token.split_at(index);
        let (label, to) = rest.split_at(rest.find(|c: char| c.is_ascii_digit())?);
        let kind = match label {
            "-" | "→" | "x" | "×" => None,
            _ => {
                let mut chars = label.chars();
                let first = chars.next()?;
                let piece = match chars.next() {
                    None => first,
                    Some(second)
                        if matches!(first, '초' | '한' | '楚' | '漢') && chars.next().is_none() =>
                    {
                        second
                    }
                    _ => return None,
                };
                Some(piece_kind(piece)?)
            }
        };
        (from, kind, to)
    } else if token.len() == 4 {
        (&token[..2], None, &token[2..])
    } else {
        return None;
    };
    Some(Step {
        action: Action::Play(Move {
            from: square(from)?,
            to: square(to)?,
        }),
        kind,
        capture,
        seconds: None,
    })
}

fn add_note(note: &mut String, text: &str) -> Result<(), String> {
    if !note.is_empty() {
        note.push('\n');
    }
    note.push_str(text.trim());
    if note.len() > 4096 {
        return Err("기보의 메모가 너무 깁니다.".into());
    }
    Ok(())
}

/// 문자 인코딩을 변환한 신좌표 GIB 한 판을 합법수 검증 후 복기용으로 연다.
pub fn decode(text: &str) -> Result<Game, String> {
    if text.len() > super::records::MAX_SIZE {
        return Err("기보가 너무 큽니다.".into());
    }
    let mut rest = text.trim_start_matches('\u{feff}').trim();
    let mut formation = [None; 2];
    let mut result = "";
    let mut count = None;
    let mut moves: Vec<Step> = Vec::new();
    let mut notes = vec![String::new()];
    let mut numbered = false;
    while !rest.is_empty() {
        if let Some(tag) = rest.strip_prefix('[') {
            if !moves.is_empty() || numbered {
                return Err("한 판씩 나눈 GIB 파일을 열어 주세요.".into());
            }
            let (header, after) = tag
                .split_once(']')
                .ok_or("기보 머리말을 읽을 수 없습니다.")?;
            let (key, value) = header
                .trim()
                .split_once(char::is_whitespace)
                .ok_or("기보 항목에 값이 없습니다.")?;
            let value = value.trim().trim_matches('"').trim();
            match key {
                "초차림" | "한차림" => {
                    let slot = &mut formation[usize::from(key == "한차림")];
                    if slot.is_some() {
                        return Err("차림이 중복되었습니다. 한 판만 선택해 주세요.".into());
                    }
                    *slot = Some(
                        FORMATIONS
                            .iter()
                            .position(|&f| f == value)
                            .ok_or_else(|| format!("{key}을 확인해 주세요."))?,
                    );
                }
                "기보형식" if value.contains("구좌표") => {
                    return Err("신좌표로 저장된 기보만 열 수 있습니다.".into())
                }
                "판" if !value.is_empty() => {
                    return Err("편집한 판으로 시작하는 GIB는 열 수 없습니다.".into())
                }
                "총수" if !value.is_empty() => {
                    count = Some(
                        value
                            .trim_end_matches('수')
                            .parse::<usize>()
                            .map_err(|_| "총수가 잘못되었습니다.")?,
                    )
                }
                "대국결과" => result = value,
                _ => {}
            }
            rest = after.trim_start();
            continue;
        }
        if rest.starts_with(['{', '(']) {
            let close = if rest.starts_with('{') { '}' } else { ')' };
            let (comment, after) = rest[1..]
                .split_once(close)
                .ok_or("닫히지 않은 기보 주석입니다.")?;
            add_note(&mut notes[moves.len()], comment)?;
            rest = after.trim_start();
            continue;
        }
        if let Some(time) = rest.strip_prefix('<') {
            let (seconds, after) = time
                .split_once('>')
                .ok_or("소비 시간 표기가 잘못되었습니다.")?;
            let step = moves
                .last_mut()
                .filter(|s| !numbered && s.seconds.is_none())
                .ok_or("소비 시간의 위치가 잘못되었습니다.")?;
            step.seconds = Some(
                seconds
                    .trim()
                    .parse()
                    .map_err(|_| "소비 시간은 초 단위 숫자여야 합니다.")?,
            );
            rest = after.trim_start();
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with('.') {
            if numbered || rest[..digits].parse::<usize>() != Ok(moves.len() + 1) {
                return Err(format!(
                    "{}번째 수의 번호가 맞지 않습니다.",
                    moves.len() + 1
                ));
            }
            numbered = true;
            rest = rest[digits + 1..].trim_start();
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '{' | '(' | '[' | '<'))
            .unwrap_or(rest.len());
        let (token, after) = rest.split_at(end);
        rest = after.trim_start();
        if matches!(token, "장군" | "멍군" | "빅장") && !moves.is_empty() && !numbered {
            continue;
        }
        if moves.len() == 4096 {
            return Err("기보가 4096수를 넘습니다.".into());
        }
        moves.push(
            parse_move(token)
                .ok_or_else(|| format!("{}번째 수의 표기를 읽을 수 없습니다.", moves.len() + 1))?,
        );
        notes.push(String::new());
        numbered = false;
    }
    if moves.is_empty() || numbered || count.is_some_and(|n| n != moves.len()) {
        return Err("기보의 수가 비어 있거나 총수와 맞지 않습니다.".into());
    }
    if !result.is_empty() {
        // 외부 판정은 임의로 재현하지 않고 기록자의 표현을 남긴다.
        add_note(&mut notes[moves.len()], &format!("기보 결과 · {result}"))?;
    }
    let [cho, han] = formation.map(|f| f.unwrap_or_default());
    // 한의 차림을 한 대국자 쪽에서 적은 파일은 기본 방향으로 재현되지 않을 때만 뒤집는다.
    let mut furthest = 0;
    let mirrored = match han {
        2 => Some(3),
        3 => Some(2),
        _ => None,
    };
    for h in std::iter::once(han).chain(mirrored) {
        let mut game = Game::new(Setup {
            computer: None,
            formation: [cho, h],
            // 점수 방식이 없는 GIB는 200수 이후에도 원래 수순을 이어서 읽는다.
            scoring: Scoring::Standard,
            ..Default::default()
        });
        for step in &moves {
            if let Action::Play(m) = step.action {
                let b = game.board();
                if step
                    .kind
                    .is_some_and(|k| b.cells[m.from].map(|p| p.kind) != Some(k))
                    || step
                        .capture
                        .is_some_and(|k| b.cells[m.to].map(|p| p.kind) != Some(k))
                {
                    break;
                }
            }
            if let Some(seconds) = step.seconds {
                game.tick(u64::from(seconds) * 1000);
            }
            if game.play(step.action).is_err() {
                break;
            }
        }
        if game.last() == moves.len() {
            for (position, note) in game.positions.iter_mut().zip(notes) {
                position.note = note;
            }
            return Ok(game);
        }
        furthest = furthest.max(game.last());
    }
    Err(format!(
        "{}번째 수를 둘 수 없습니다. 차림과 좌표를 확인해 주세요.",
        furthest + 1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_notation_and_notes() {
        let s = "\u{feff}[초차림 \"마상상마\"]\r\n[한차림 \"상마마상\"] [총수 \"4\"] [대국결과 \"초 승\"]\n1.71졸72 {첫 수}\n2. 49兵48 3. 0283 4. 한수쉼";
        let game = decode(s).unwrap();
        assert_eq!(game.setup.computer, None);
        assert_eq!(game.setup.formation, [0, 1]);
        assert_eq!(game.positions[1].note, "첫 수");
        assert_eq!(game.here().action, Some(Action::Pass));
        assert!(game.here().note.contains("초 승"));
        assert!(crate::utils::records::decode(&crate::utils::records::encode(&game)).is_ok());
    }

    #[test]
    fn opposing_perspective_and_omitted_zero() {
        let game = decode("[한차림 \"마상마상\"] 1. 2마83 2. 13馬34").unwrap();
        assert_eq!(game.setup.formation, [0, 3]);
        assert_eq!(game.last(), 2);
    }

    #[test]
    fn long_gib_moves_validate_captures_and_accumulate_time() {
        let text = "1. 71초졸61 <2> 2. 41漢兵51<9> 3. 61卒51병 <1>";
        let game = decode(text).unwrap();
        assert_eq!(game.positions[1].spent, [2000, 0]);
        assert_eq!(game.spent, [3000, 9000]);
        assert!(decode(&text.replace("51병", "51차")).is_err());
        assert!(decode("1. 71졸61 <1> <2>").is_err());
    }

    #[test]
    fn rejects_truncated_illegal_and_unsupported_input() {
        for s in [
            "",
            "1. 71차72",
            "71졸70",
            "71졸73",
            "71졸72 2.",
            "71졸72 {",
            "1. 71졸72 1. 41병42",
            "71졸72 [대회명 \"다음\"]",
            "[총수 \"2\"] 71졸72",
            "[기보형식 \"구좌표\"] 71졸72",
            "[판 \"배치\"] 71졸72",
        ] {
            assert!(decode(s).is_err(), "{s}");
        }
    }
}
