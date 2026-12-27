use super::*;
impl Desktop {
    pub(super) fn practice_panel(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let small = r.height() < 640.;
        left(&p, x, y + 19., "묘수 풀이", 22., INK, true);
        let done = self.solved.iter().filter(|n| **n).count();
        label(
            &p,
            pos2(r.right(), y + 20.),
            Align2::RIGHT_CENTER,
            format!("{} / {} 해결", done, self.problems.len()),
            15.,
            JADE,
            true,
        );
        let pre = rect(x, y + 52., w, if small { 181. } else { 204. });
        card(&p, pre);
        let solved = self.solved_move.is_some();
        let problem = &self.problems[self.problem];
        left(
            &p,
            x + 19.,
            pre.top() + 26.,
            format!("제{}문  ·  한 수 외통", self.problem + 1),
            14.,
            JADE,
            true,
        );
        left(&p, x + 19., pre.top() + 60., problem.name, 21., INK, true);
        let desc = if solved {
            "정답입니다! 한이 외통에 걸렸습니다."
        } else if self.clue {
            problem.hint
        } else {
            "초로 한 수를 두어 한을 외통으로 만드세요."
        };
        let g = p.layout(
            desc.to_owned(),
            font(14., false),
            if solved { JADE } else { GRAY },
            w - 36.,
        );
        p.galley(pos2(x + 19., pre.top() + 83.), g, GRAY);
        let slot = rect(
            x + 17.,
            pre.bottom() - if small { 47. } else { 60. },
            (w - 43.) / 2.,
            if small { 34. } else { 41. },
        );
        if button(
            ui,
            slot,
            if solved { "다시 풀기" } else { "힌트" },
            Some(if solved { Icon::Undo } else { Icon::Hint }),
            Tone::Outline,
            true,
        )
        .clicked()
        {
            self.clue = !solved;
            self.solved_move = None;
            self.arrow = None;
            self.selected = None;
        }
        if button(
            ui,
            slot.translate(vec2(slot.width() + 9., 0.)),
            if solved {
                "다음 문제"
            } else {
                "해답 보기"
            },
            Some(if solved { Icon::Next } else { Icon::Graph }),
            Tone::Primary,
            true,
        )
        .clicked()
        {
            if solved {
                self.set_problem((self.problem + 1) % self.problems.len())
            } else {
                self.selected = None;
                let b = self.problems[self.problem].board;
                self.arrow = b.legal_moves().into_iter().find(|m| {
                    let next = b.after(*m);
                    next.in_check(next.turn) && next.legal_moves().is_empty()
                });
            }
        }
        let list = rect(x, pre.bottom() + 15., w, r.bottom() - pre.bottom() - 15.);
        card(&p, list);
        let step = (list.height() - 22.) / self.problems.len() as f32;
        for idx in 0..self.problems.len() {
            let cell = rect(
                x + 12.,
                list.top() + 11. + step * idx as f32,
                w - 24.,
                step - 2.,
            );
            let res = hit(ui, cell, true);
            let sel = self.problem == idx;
            if res.hovered() || sel {
                p.rect_filled(cell, 8, if sel { MINT } else { BG });
            }
            left(
                &p,
                x + 26.,
                cell.center().y,
                format!("{:02}", idx + 1),
                14.,
                if sel { JADE } else { GRAY },
                true,
            );
            left(
                &p,
                x + 66.,
                cell.center().y,
                self.problems[idx].name,
                15.,
                if sel { JADE } else { INK },
                sel,
            );
            let ok = self.solved[idx];
            icon(
                &p,
                if ok { Icon::Check } else { Icon::Next },
                pos2(r.right() - 35., cell.center().y),
                18.,
                if ok { JADE } else { LIGHT },
            );
            if res.clicked() {
                self.set_problem(idx)
            }
        }
    }
    fn set_problem(&mut self, idx: usize) {
        self.clear();
        self.problem = idx;
        self.solved_move = None;
        self.clue = false;
    }
    pub(super) fn editor_gesture(&mut self, gesture: Gesture) {
        self.notice = None;
        match gesture {
            Gesture::Clear => {
                self.surface.cancel_motion();
                self.selected = None;
                self.tool = EditorTool::Select;
            }
            Gesture::Tap(n) => match self.tool {
                EditorTool::Select => {
                    self.selected =
                        (self.edit.cells[n].is_some() && self.selected != Some(n)).then_some(n);
                }
                EditorTool::Place(piece) => {
                    self.edit.cells[n] = (self.edit.cells[n] != Some(piece)).then_some(piece);
                }
                EditorTool::Erase => self.edit.cells[n] = None,
            },
            Gesture::Drag(from, to) => {
                if from != to && self.edit.cells[from].is_some() {
                    // 편집 중에는 잡지 않고 두 칸을 교환해 기존 기물을 보존한다.
                    self.edit.cells.swap(from, to);
                    self.selected = Some(to);
                    self.tool = EditorTool::Select;
                }
            }
        }
    }

    fn toggle_editor_tool(&mut self, tool: EditorTool) {
        self.selected = None;
        self.tool = if self.tool == tool {
            EditorTool::Select
        } else {
            tool
        };
    }

    pub(super) fn editor_panel(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let x = r.left();
        let y = r.top();
        let w = r.width();
        left(&p, x, y + 19., "판 편집", 22., INK, true);
        if button(
            ui,
            rect(r.right() - 110., y, 110., 38.),
            "판 뒤집기",
            Some(Icon::Flip),
            Tone::Outline,
            true,
        )
        .clicked()
        {
            self.style.flipped = !self.style.flipped
        }
        let area = rect(x, y + 55., w, r.height() - 121.);
        card(&p, area);
        let (inset, top) = (x + 18., area.top());
        left(&p, inset, top + 29., "놓을 기물", 17., INK, true);
        left(
            &p,
            inset,
            top + 57.,
            match self.tool {
                EditorTool::Select => "드래그로 이동 · 선택 후 Delete로 삭제",
                EditorTool::Place(_) => "판을 눌러 기물 놓기 · Esc로 해제",
                EditorTool::Erase => "기물을 눌러 지우기 · Esc로 해제",
            },
            14.,
            GRAY,
            false,
        );
        let unit = (w - 36.) / 7.;
        let gap = ((area.height() - 277.) / 4.).clamp(36., 68.);
        for side in [Side::Cho, Side::Han] {
            let label_y = top + 94. + (gap + 37.) * side.index() as f32;
            left(&p, inset, label_y, side.name(), 15., side_color(side), true);
            for (idx, kind) in [
                Kind::King,
                Kind::Guard,
                Kind::Elephant,
                Kind::Horse,
                Kind::Chariot,
                Kind::Cannon,
                Kind::Pawn,
            ]
            .into_iter()
            .enumerate()
            {
                let pc = Piece { side, kind };
                let slot = rect(inset + idx as f32 * unit, label_y + 14., unit, gap);
                let res = hit(ui, slot, true);
                if self.tool == EditorTool::Place(pc) || res.hovered() {
                    p.rect_filled(slot, 7, MINT);
                    border(&p, slot, 7, JADE);
                }
                board::stone(
                    &p,
                    slot.center() - vec2(0., 1.),
                    unit.min(gap) * 0.40,
                    pc,
                    self.style.hangul,
                    false,
                );
                if res.clicked() {
                    self.toggle_editor_tool(EditorTool::Place(pc))
                }
            }
        }
        let row = rect(
            inset,
            top + 94. + (gap + 37.) * 2. - 4.,
            (w - 52.) / 3.,
            38.,
        );
        for (i, t) in ["지우개", "모두 비우기", "기본 배치"].iter().enumerate() {
            if button(
                ui,
                row.translate(vec2((row.width() + 8.) * i as f32, 0.)),
                t,
                None,
                if self.tool == EditorTool::Erase && i == 0 {
                    Tone::Selected
                } else {
                    Tone::Outline
                },
                true,
            )
            .clicked()
            {
                if i == 0 {
                    self.toggle_editor_tool(EditorTool::Erase);
                } else {
                    self.editor_gesture(Gesture::Clear);
                    self.edit = if i == 1 {
                        Board::empty(self.edit.turn)
                    } else {
                        Board::new(0, 0)
                    };
                }
            }
        }
        let by = area.bottom() - 69.;
        left(&p, inset, by - 21., "먼저 둘 진영", 15., INK, true);
        for side in [Side::Cho, Side::Han] {
            let bw = (w - 44.) / 2.;
            if button(
                ui,
                rect(inset + side.index() as f32 * (bw + 8.), by, bw, 40.),
                side.name(),
                None,
                if self.edit.turn == side {
                    Tone::Selected
                } else {
                    Tone::Outline
                },
                true,
            )
            .clicked()
            {
                self.edit.turn = side;
            }
        }
        if button(
            ui,
            rect(x, r.bottom() - 50., w, 50.),
            "이 배치로 대국",
            Some(Icon::Play),
            Tone::Primary,
            true,
        )
        .clicked()
        {
            match self.edit.validate() {
                Ok(()) => {
                    self.setup = Setup {
                        computer: None,
                        autoplay_both: false,
                        ..self.new_setup()
                    };
                    self.dialog = Some(Dialog::FromEditor)
                }
                Err(msg) => self.toast(msg),
            }
        }
    }
}
