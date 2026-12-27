use eframe::egui::{vec2, Vec2};
use fresh_jangi::domain::board::{Move, Piece};

/// 화면을 돌리거나 창 크기를 바꿔도 이동 경로가 판과 함께 바뀌도록 칸 단위로 계산한다.
pub(super) struct Motion {
    pub mv: Move,
    captured: Option<Piece>,
    offset: Vec2,
    dropped: bool,
    start: Option<f64>,
    duration: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub to: usize,
    pub offset: Vec2,
    pub lift: f32,
    pub scale: f32,
    pub captured: Option<Piece>,
    pub visibility: f32,
}

impl Motion {
    pub fn new(mv: Move, captured: Option<Piece>, drop: Option<Vec2>) -> Self {
        let square = |n: usize| vec2((n % 9) as f32, (n / 9) as f32);
        let offset = drop.unwrap_or_else(|| square(mv.from) - square(mv.to));
        let duration = if drop.is_some() {
            0.12
        } else {
            (0.18 + 0.02 * f64::from(offset.length())).min(0.36)
        };
        Self {
            mv,
            captured,
            offset,
            dropped: drop.is_some(),
            start: None,
            duration,
        }
    }

    pub fn sample(&mut self, now: f64) -> Option<Frame> {
        let elapsed = now - *self.start.get_or_insert(now);
        if elapsed >= self.duration {
            return None;
        }
        // 양 끝에서 속도가 0인 곡선을 사용한다. 드래그는 이미 들어 올린 상태에서 내려놓는다.
        let t = (elapsed / self.duration).max(0.) as f32;
        let progress = t * t * (3. - 2. * t);
        let lift = if self.dropped {
            0.
        } else {
            4. * progress * (1. - progress)
        };
        let scale = 1. + 0.065 * if self.dropped { 1. - progress } else { lift };
        Some(Frame {
            to: self.mv.to,
            offset: self.offset * (1. - progress),
            lift,
            scale,
            captured: self.captured,
            visibility: ((1. - progress) / 0.30).min(1.),
        })
    }
}
