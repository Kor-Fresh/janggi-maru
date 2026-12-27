use super::*;

fn mode_name(mode: Scoring) -> &'static str {
    match mode {
        Scoring::Standard => "기본",
        Scoring::Kakao => "카카오장기",
    }
}

impl Desktop {
    pub(super) fn score_bar(&mut self, ui: &mut Ui, r: Rect) {
        let response =
            hit(ui, r, true).on_hover_text("기물별 점수와 한의 덤 1.5점을 포함한 판정 점수 보기");
        let p = ui.painter();
        let mode = self.game.scoring();
        let score = self.game.score();
        let y = r.center().y;
        if response.hovered() {
            p.rect_filled(r.shrink(2.), 9, MINT);
        }
        line(
            p,
            r.left_top() + vec2(1., 0.),
            r.right_top() - vec2(1., 0.),
            1.,
            LINE,
        );
        let caption = left(p, r.left() + 17., y, "점수 계산", 13.5, GRAY, true);
        let tag = rect(
            caption.right() + 8.,
            y - 11.,
            if mode == Scoring::Kakao { 80. } else { 43. },
            22.,
        );
        p.rect_filled(tag, 6, MINT);
        center(p, tag, mode_name(mode), 13., JADE, true);
        let advantage = format!(
            "{} {} 우세",
            score.winner().name(),
            points(score.margin_half())
        );
        label(
            p,
            pos2(r.right() - 36., y),
            Align2::RIGHT_CENTER,
            advantage,
            13.5,
            side_color(score.winner()),
            true,
        );
        icon(p, Icon::Next, pos2(r.right() - 19., y), 15., GRAY);
        if response.clicked() {
            self.dialog = Some(Dialog::Scores);
        }
    }

    pub(super) fn select_scoring(&mut self, ui: &mut Ui) -> bool {
        let mut index = usize::from(self.setup.scoring == Scoring::Kakao);
        let picked = choices(ui, &["기본", "카카오장기"], &mut index);
        self.setup.scoring = [Scoring::Standard, Scoring::Kakao][index];
        picked
    }

    pub(super) fn apply_scoring(&mut self) {
        if self.editing_game() && self.game.set_scoring(self.setup.scoring) {
            self.clear();
            self.analysis = false;
            self.dirty |= self.game.last() > 0;
        }
    }

    pub(super) fn scoring_details(&mut self, ui: &mut Ui, ending: bool) {
        let mode = self.game.scoring();
        section(
            ui,
            &format!("{}수  ·  {} 방식", self.game.cursor, mode_name(mode)),
        );
        let detail = match mode {
            Scoring::Standard => "양쪽이 연달아 쉬면 남은 기물로 판정합니다.\n한에는 덤 1.5점을 더합니다. 수 제한은 없습니다.".to_owned(),
            Scoring::Kakao => format!(
                "연속 쉼, 한쪽 기물 {MATERIAL_LIMIT}점 이하(덤 제외), {MOVE_LIMIT}수에 판정합니다. 포획·장군 때는 연장합니다. 일부 조건은 추정입니다."
            ),
        };
        let galley = ui
            .painter()
            .layout(detail, font(14., false), GRAY, ui.available_width());
        let (info, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), galley.size().y.max(46.)),
            Sense::hover(),
        );
        ui.painter().galley(info.min, galley, GRAY);
        let score = self.game.score();
        let board = self.game.board();
        let row_h = if ui.ctx().screen_rect().height() < 720. {
            26.
        } else {
            30.
        };
        let rows = if ending { 1. } else { 9. };
        let (table, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), row_h * rows + 4.),
            Sense::hover(),
        );
        let p = ui.painter();
        let x = table.left();
        let y = table.top() + 2. + row_h * 0.5;
        let col = |i: usize| x + table.width() * [0.39, 0.78][i];
        if !ending {
            p.rect_filled(rect(x, table.top(), table.width(), row_h + 2.), 6, BG);
            left(p, x + 13., y, "기물", 14., GRAY, true);
            for side in [Side::Cho, Side::Han] {
                label(
                    p,
                    pos2(col(side.index()) + 29., y),
                    Align2::CENTER_CENTER,
                    side.name(),
                    14.,
                    side_color(side),
                    true,
                );
            }
            let items = [
                Kind::Chariot,
                Kind::Cannon,
                Kind::Horse,
                Kind::Elephant,
                Kind::Guard,
                Kind::Pawn,
            ];
            for (i, k) in items.into_iter().enumerate() {
                let ty = y + (i + 1) as f32 * row_h;
                left(
                    p,
                    x + 13.,
                    ty,
                    if k == Kind::Pawn {
                        "졸·병"
                    } else {
                        k.name()
                    },
                    14.,
                    INK,
                    false,
                );
                left(p, x + 71., ty, format!("{}점", k.value()), 13., GRAY, false);
                for side in [Side::Cho, Side::Han] {
                    let count = board
                        .cells
                        .iter()
                        .flatten()
                        .filter(|q| q.kind == k && q.side == side)
                        .count();
                    let tx = col(side.index());
                    left(p, tx - 10., ty, format!("{count}개"), 13., GRAY, false);
                    label(
                        p,
                        pos2(tx + 68., ty),
                        Align2::RIGHT_CENTER,
                        format!("{}점", count as i32 * k.value()),
                        14.,
                        INK,
                        true,
                    );
                }
            }
            let ty = y + 7. * row_h;
            line(
                p,
                pos2(x, ty - row_h * 0.5),
                pos2(table.right(), ty - row_h * 0.5),
                1.,
                LINE,
            );
            left(p, x + 13., ty, "덤", 14., INK, false);
            for (i, v) in [0, HAN_BONUS_HALF].into_iter().enumerate() {
                label(
                    p,
                    pos2(col(i) + 68., ty),
                    Align2::RIGHT_CENTER,
                    points(v),
                    14.,
                    INK,
                    false,
                );
            }
        }
        let total = rect(x, table.bottom() - row_h - 2., table.width(), row_h + 2.);
        p.rect_filled(total, 7, MINT);
        left(p, x + 13., total.center().y, "합계", 14., JADE, true);
        for side in [Side::Cho, Side::Han] {
            label(
                p,
                pos2(col(side.index()) + 68., total.center().y),
                Align2::RIGHT_CENTER,
                format!("{}  {}", side.name(), points(score.total_half(side))),
                15.,
                side_color(side),
                true,
            );
        }
        let info = if mode == Scoring::Kakao && self.game.active() && !self.reviewing {
            let late = self.game.cursor >= MOVE_LIMIT
                || [Side::Cho, Side::Han]
                    .into_iter()
                    .any(|s| board.score(s) <= MATERIAL_LIMIT);
            if late {
                "다음 수부터 판정 조건 확인".to_owned()
            } else {
                format!("{} / {MOVE_LIMIT}수", self.game.cursor)
            }
        } else {
            format!("{}수", self.game.cursor)
        };
        let (line_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
        left(
            ui.painter(),
            line_r.left() + 4.,
            line_r.center().y,
            info,
            13.,
            GRAY,
            false,
        );
        label(
            ui.painter(),
            line_r.right_center() - vec2(4., 0.),
            Align2::RIGHT_CENTER,
            format!(
                "{} {} 우세",
                score.winner().name(),
                points(score.margin_half())
            ),
            15.,
            side_color(score.winner()),
            true,
        );
    }

    pub(super) fn result_label(&self, result: fresh_jangi::types::ResultInfo) -> String {
        if result.reason != End::Points {
            return result.label();
        }
        let why = match self.game.score_trigger() {
            Some(Trigger::Material) => format!("기물 {MATERIAL_LIMIT}점 이하"),
            Some(Trigger::MoveLimit) => format!("{MOVE_LIMIT}수 도달"),
            Some(Trigger::BothPassed) => "연속 한 수 쉼".to_owned(),
            None => "점수 판정".to_owned(),
        };
        let score = self.game.score();
        format!(
            "{} {} 차 승리 · {why}",
            score.winner().name(),
            points(score.margin_half())
        )
    }
}
