pub use super::pieces::{glyph, stone_color};
use super::*;
use fresh_jangi::domain::board::{Board, Kind, Move, Piece};
mod motion;
use motion::Motion;

#[derive(Clone)]
pub struct Display {
    pub flipped: bool,
    pub hangul: bool,
    pub coords: bool,
    pub moves: bool,
    pub last: bool,
    pub wood: usize,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            flipped: false,
            hangul: false,
            coords: true,
            moves: true,
            last: true,
            wood: 0,
        }
    }
}

#[derive(Default)]
pub struct Surface {
    grain: Option<(usize, TextureHandle)>,
    dragging: Option<usize>,
    release: Option<(Move, Vec2)>,
    motion: Option<Motion>,
}

fn radius(step: f32, piece: Piece) -> f32 {
    step * match piece.kind {
        Kind::King => 0.47,
        Kind::Guard | Kind::Pawn => 0.325,
        _ => 0.414,
    }
}

fn timber(ctx: &Context, palette: usize) -> TextureHandle {
    // 나뭇결을 층별 곡선과 밝기 변화로 만들어 한 번만 그린다.
    let (w, h) = (1024, 1024);
    let mut data = Vec::with_capacity(w * h * 3);
    let mut seed = 7245_u32;
    let color = [[236., 193., 130.], [239., 219., 178.], [212., 163., 112.]][palette];
    let rand = |v: &mut u32| {
        *v = v.wrapping_mul(1664525).wrapping_add(1013904223);
        (*v >> 8) as f32 / 16777216. - 0.5
    };
    for j in 0..h {
        let streak = rand(&mut seed) * 2.3;
        let y = j as f32 / h as f32;
        for i in 0..w {
            let x = i as f32 / w as f32;
            let f = y * 700.
                + (7. * x + 16. * y).sin() * 2.2
                + (9. * x - 23. * y).cos() * 1.4
                + 0.5 * (13. * x + 36. * y).sin();
            let fiber = (f * 1.57 + 2.8 * (f * 0.17).sin()).sin();
            let wave = (f * 0.25).cos() * 1.65 + (f * 0.7).cos() * 0.75 + fiber * 1.15
                - fiber.powi(8) * 2.;
            let grain = rand(&mut seed) * 6.
                + wave
                + streak
                + 2.7 * (y * 39. + x).sin()
                + 2.5 * (y * 83. - x * 3.).cos();
            let light = 8.5 - (x - 0.46).powi(2) * 22. - (y - 0.38).powi(2) * 19.;
            for (k, weight) in [0.65, 1., 1.1].into_iter().enumerate() {
                data.push((color[k] + (grain + light) * weight) as u8);
            }
        }
    }
    ctx.load_texture(
        "단풍나무",
        ColorImage::from_rgb([w, h], &data),
        TextureOptions::LINEAR,
    )
}

fn oct(p: &Painter, o: Pos2, r: f32, fill: Color32, stroke: Stroke) {
    let k = std::f32::consts::SQRT_2 - 1.;
    let points = [
        (-k, -1.),
        (k, -1.),
        (1., -k),
        (1., k),
        (k, 1.),
        (-k, 1.),
        (-1., k),
        (-1., -k),
    ]
    .into_iter()
    .map(|(x, y)| o + vec2(x * r, y * r * 0.9))
    .collect();
    p.add(Shape::convex_polygon(points, fill, stroke));
}

pub fn stone(p: &Painter, o: Pos2, r: f32, piece: Piece, hangul: bool, selected: bool) {
    let color = stone_color(piece.side);
    let (face, ink) = if selected {
        (color, WHITE)
    } else {
        (WHITE, color)
    };
    // 윗면과 아랫면을 교차점에서 같은 거리만큼 옮겨, 두께를 포함한 중심을 맞춘다.
    let depth = vec2(0., r * 0.10);
    let top = o - depth;
    for (offset, spread, alpha) in [(0.085, 0.065, 18), (0.05, 0.022, 38)] {
        oct(
            p,
            o + depth + vec2(0., offset * r),
            r * (1. + spread),
            Color32::from_black_alpha(alpha),
            Stroke::NONE,
        );
    }
    let shade = |brightness| {
        let c = face.gamma_multiply(brightness);
        Color32::from_rgb(c.r(), c.g(), c.b())
    };
    oct(p, o + depth, r, shade(0.74), Stroke::NONE);
    // 아래쪽 모서리 두 면에 서로 다른 밝기를 주어 팔각형의 입체감을 살린다.
    let k = std::f32::consts::SQRT_2 - 1.;
    for (side, brightness) in [(-1., 0.84), (1., 0.65)] {
        let a = top + vec2(side, 0.9 * k) * r;
        let b = top + vec2(side * k, 0.9) * r;
        let (a, b) = if side < 0. { (a, b) } else { (b, a) };
        p.add(Shape::convex_polygon(
            vec![a, b, b + depth * 2., a + depth * 2.],
            shade(brightness),
            Stroke::NONE,
        ));
    }
    oct(p, top, r, face, Stroke::NONE);
    glyph(p, top, r, piece, hangul, ink);
}

pub struct PositionView<'a> {
    pub board: Board,
    pub style: &'a Display,
    pub selected: Option<usize>,
    pub targets: &'a [usize],
    pub last: Option<Move>,
    pub arrow: Option<Move>,
    pub active: bool,
    pub editing: bool,
}
pub enum Gesture {
    Tap(usize),
    Drag(usize, usize),
    Clear,
}

impl Surface {
    pub fn cancel_motion(&mut self) {
        self.motion = None;
        self.dragging = None;
    }

    pub fn animate(&mut self, mv: Move, captured: Option<Piece>) {
        let drop = self
            .release
            .take()
            .filter(|(m, _)| *m == mv)
            .map(|(_, offset)| offset);
        self.motion = Some(Motion::new(mv, captured, drop));
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, v: PositionView<'_>) -> Option<Gesture> {
        self.release = None;
        if self.grain.as_ref().map(|i| i.0) != Some(v.style.wood) {
            self.grain = Some((v.style.wood, timber(ui.ctx(), v.style.wood)));
        }
        let resp = ui.interact(r, Id::new("janggi-board"), Sense::click_and_drag());
        let p = ui.painter();
        let b = v.board;
        let scale = (r.width() / 655.).min(r.height() / 690.);
        let tx = if v.style.coords { 0.84 } else { 0.68 };
        let sy = r.height() / (9. + 2. * tx);
        let sx = r.width() / (8. + 2. * tx);
        let step = sx.min(sy);
        let spacing = vec2(sx, sy) * if v.style.flipped { -1. } else { 1. };
        let at = |n: usize| {
            let n = if v.style.flipped { 89 - n } else { n };
            r.center() + vec2((n % 9) as f32 - 4., 0.) * sx + vec2(0., (n / 9) as f32 - 4.5) * sy
        };
        let square = |o: Pos2| {
            let x = ((o.x - r.center().x) / sx + 4.).round() as i32;
            let y = ((o.y - r.center().y) / sy + 4.5).round() as i32;
            if (0..=8).contains(&x) && (0..=9).contains(&y) {
                let n = (y * 9 + x) as usize;
                Some(if v.style.flipped { 89 - n } else { n })
            } else {
                None
            }
        };
        let pointer = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
        let under = pointer.and_then(square);
        let pickable = |n: usize| {
            v.editing || b.cells[n].is_some_and(|q| q.side == b.turn) || v.targets.contains(&n)
        };
        if resp.hovered() && v.active && under.is_some_and(pickable) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
        }
        let mut event = None;
        if !v.active {
            self.dragging = None;
        }
        let drag_started = if v.editing {
            resp.drag_started_by(PointerButton::Primary)
        } else {
            resp.drag_started()
        };
        if v.active && drag_started {
            self.dragging = ui
                .input(|i| i.pointer.press_origin())
                .and_then(square)
                .filter(|n| b.cells[*n].is_some_and(|q| v.editing || q.side == b.turn));
        }
        if resp.drag_stopped() {
            if let (Some(from), Some(to), Some(pos)) = (self.dragging, under, pointer) {
                if !v.editing {
                    // 놓은 지점을 판 좌표로 기록해, 놓는 프레임 뒤에도 출발점으로 되돌아가지 않게 한다.
                    self.release = Some((Move { from, to }, (pos - at(to)) / spacing));
                }
                event = Some(Gesture::Drag(from, to));
            } else if v.editing {
                self.dragging = None;
            }
        } else if v.active && resp.clicked() {
            event = Some(under.map_or(Gesture::Clear, Gesture::Tap))
        }
        if resp.secondary_clicked() && (!v.editing || v.active) {
            event = Some(Gesture::Clear)
        }
        for (a, alpha) in [(5., 5), (3., 8), (1., 18)] {
            p.rect_filled(
                r.translate(vec2(0., 4.)).expand(a),
                16,
                Color32::from_black_alpha(alpha),
            );
        }
        p.rect_filled(r.translate(vec2(0., 3.)), 14, rgb(0xa97640));
        p.rect_filled(r, 14, rgb(0xca965a));
        p.add(
            eframe::egui::epaint::RectShape::filled(r.shrink(1.), 13, WHITE).with_texture(
                self.grain.as_ref().unwrap().1.id(),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            ),
        );
        border(p, r, 14, rgb(0xc89354));
        border(p, r.shrink(2.), 13, Color32::from_white_alpha(95));
        border(
            p,
            r.shrink(7.),
            9,
            Color32::from_rgba_unmultiplied(126, 77, 30, 92),
        );
        let ink = rgb(0x754e2d);
        let grid = Rect::from_two_pos(at(0), at(89));
        for y in 0..10 {
            line(p, at(y * 9), at(y * 9 + 8), 1.32 * scale.max(0.85), ink);
            if v.style.coords {
                let x = grid.left() - (grid.left() - r.left()) * 0.66;
                label(
                    p,
                    pos2(x, at(y * 9).y),
                    Align2::CENTER_CENTER,
                    (y + 1) % 10,
                    13. * scale.max(0.9),
                    ink,
                    true,
                );
            }
        }
        for x in 0..9 {
            line(p, at(x), at(81 + x), 1.32 * scale.max(0.85), ink);
            if v.style.coords {
                let y = grid.top() - (grid.top() - r.top()) * 0.66;
                label(
                    p,
                    pos2(at(x).x, y),
                    Align2::CENTER_CENTER,
                    x + 1,
                    13. * scale.max(0.9),
                    ink,
                    true,
                );
            }
        }
        p.rect_stroke(
            grid.expand(4. * scale),
            0,
            Stroke::new(2.1 * scale, ink),
            StrokeKind::Outside,
        );
        for k in [3, 66] {
            line(p, at(k), at(k + 20), 1.5 * scale, ink);
            line(p, at(k + 2), at(k + 18), 1.5 * scale, ink);
        }
        for n in [19, 25, 27, 29, 31, 33, 35, 54, 56, 58, 60, 62, 64, 70] {
            let o = at(n);
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let corner = o + vec2(x, y) * scale * 4.;
                    if grid.contains(corner) {
                        line(
                            p,
                            corner,
                            corner + vec2(x * 6., 0.) * scale,
                            scale * 1.4,
                            ink,
                        );
                        line(
                            p,
                            corner,
                            corner + vec2(0., y * 6.) * scale,
                            scale * 1.4,
                            ink,
                        );
                    }
                }
            }
        }
        let selected = self.dragging.or(v.selected);
        let moving = self
            .motion
            .as_mut()
            .filter(|motion| Some(motion.mv) == v.last && self.dragging != Some(motion.mv.to))
            .and_then(|motion| motion.sample(ui.input(|i| i.time)));
        if moving.is_some() || event.is_some() {
            ui.ctx().request_repaint();
        }
        if moving.is_none() {
            self.motion = None;
        }
        let dragging_moves = if self.dragging.is_some() && !v.editing {
            b.legal_moves()
        } else {
            vec![]
        };
        let check = b.in_check(b.turn);
        for (n, cell) in b.cells.iter().enumerate() {
            let o = at(n);
            if v.editing && self.dragging.is_some() && under == Some(n) {
                border(p, Rect::from_center_size(o, Vec2::splat(step)), 8, JADE);
            }
            if v.style.last && v.last.is_some_and(|m| m.from == n) {
                p.circle_filled(o, step * 0.075, JADE);
            }
            let target = if self.dragging.is_some() {
                dragging_moves
                    .iter()
                    .any(|m| Some(m.from) == self.dragging && m.to == n)
            } else {
                v.targets.contains(&n)
            };
            if let Some(frame) = moving.filter(|frame| frame.to == n) {
                // 수는 이미 기보에 반영됐다. 움직이는 동안 도착점에는 잡히는 기물만 그린다.
                if let Some(piece) = frame.captured {
                    let mut victim = p.clone();
                    victim.set_opacity(frame.visibility);
                    stone(
                        &victim,
                        o,
                        radius(step, piece),
                        piece,
                        v.style.hangul,
                        false,
                    );
                }
                continue;
            }
            if let Some(piece) = cell {
                let radius = radius(step, *piece);
                let sel = selected == Some(n);
                let color = if piece.kind == Kind::King && piece.side == b.turn && check {
                    Some(RED)
                } else if target && v.style.moves {
                    Some(rgb(0xd25b23))
                } else {
                    None
                };
                if let Some(c) = color {
                    oct(p, o, radius + 4., c, Stroke::new(1.4_f32, WHITE))
                }
                if self.dragging != Some(n) {
                    let lift = if sel {
                        2.
                    } else if v.active && under == Some(n) && pickable(n) {
                        1.5
                    } else {
                        0.
                    };
                    stone(p, o - vec2(0., lift), radius, *piece, v.style.hangul, sel);
                }
            } else if target && v.style.moves {
                p.circle_filled(o, step * 0.151, Color32::from_white_alpha(220));
                p.circle_filled(o, step * 0.122, JADE);
            }
        }
        if let Some(frame) = moving {
            if let Some(piece) = b.cells[frame.to] {
                let center = at(frame.to) + frame.offset * spacing;
                let size = radius(step, piece);
                let lift = frame.lift * step * 0.085;
                oct(
                    p,
                    center + vec2(0., size * 0.16),
                    size * 1.06,
                    Color32::from_black_alpha((frame.lift * 40.) as u8),
                    Stroke::NONE,
                );
                stone(
                    p,
                    center - vec2(0., lift),
                    size * frame.scale,
                    piece,
                    v.style.hangul,
                    false,
                );
            }
        }
        if let Some(m) = v.arrow {
            let (a, z) = (at(m.from), at(m.to));
            let u = (z - a).normalized();
            let ring = |n: usize| {
                b.cells[n].map_or(step * 0.24, |piece| {
                    (radius(step, piece) + step * 0.07).min(step * 0.48)
                })
            };
            let (from, to) = (ring(m.from), ring(m.to));
            // 인접한 기물을 잡을 때는 두 원의 중심선에서 비켜 화살촉 자리를 확보한다.
            let offset = if a.distance(z) - from - to < step * 0.25 {
                step * 0.32
            } else {
                0.
            };
            let edge = |r: f32| (r * r - offset * offset).max(0.).sqrt();
            let shift = u.rot90() * offset;
            let start = a + shift + u * edge(from);
            let end = z + shift - u * edge(to);
            for (w, c) in [(7., WHITE), (4., rgb(0x097e71))] {
                p.circle_stroke(a, from, Stroke::new(w * scale, c));
                p.circle_stroke(z, to, Stroke::new(w * scale, c));
                line(p, start, end, w * scale, c);
                for side in [-1., 1.] {
                    line(
                        p,
                        end + u * scale,
                        end - u * (step * 0.19) + u.rot90() * (side * step * 0.14),
                        w * scale,
                        c,
                    );
                }
            }
        }
        if let (Some(n), Some(o)) = (self.dragging, pointer) {
            if let Some(piece) = b.cells[n] {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                stone(
                    p,
                    o,
                    radius(step, piece) * 1.065,
                    piece,
                    v.style.hangul,
                    true,
                )
            }
        }
        if resp.drag_stopped() {
            self.dragging = None;
        }
        event
    }
}
