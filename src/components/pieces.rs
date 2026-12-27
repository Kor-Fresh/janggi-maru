use super::*;
use fresh_jangi::{
    domain::board::{Kind, Piece},
    utils::korean,
};

// 사용자가 제공한 장기판 예시에서 글씨의 획만 골라 담은 8비트 불투명도 표다.
// 초와 한을 각각 한 줄로 두고 글자마다 사방에 여백을 둔다.
const CELL: usize = 64;
const WIDTH: usize = CELL * 7;
const HEIGHT: usize = CELL * 2;
const BRUSH: &[u8; WIDTH * HEIGHT] = include_bytes!("../assets/pieces/brush.alpha");

pub fn stone_color(side: Side) -> Color32 {
    match side {
        Side::Cho => rgb(0x091cd7),
        Side::Han => rgb(0xd6080a),
    }
}

fn brush_texture(ctx: &Context) -> TextureId {
    let key = Id::new("장기알 글씨");
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        return handle.id();
    }
    let mask = ColorImage {
        size: [WIDTH, HEIGHT],
        pixels: BRUSH
            .iter()
            .copied()
            .map(Color32::from_white_alpha)
            .collect(),
    };
    let texture = ctx.load_texture(
        "초·한 붓글씨",
        mask,
        TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
    );
    let id = texture.id();
    ctx.data_mut(|d| d.insert_temp(key, texture));
    id
}

fn cell(piece: Piece) -> Rect {
    let column = match piece.kind {
        Kind::King => 0,
        Kind::Guard => 1,
        Kind::Elephant => 2,
        Kind::Horse => 3,
        Kind::Chariot => 4,
        Kind::Cannon => 5,
        Kind::Pawn => 6,
    };
    Rect::from_min_size(
        pos2(column as f32 / 7., piece.side.index() as f32 / 2.),
        vec2(1. / 7., 0.5),
    )
}

pub fn glyph(p: &Painter, o: Pos2, r: f32, piece: Piece, hangul: bool, ink: Color32) {
    if hangul {
        p.text(
            o,
            Align2::CENTER_CENTER,
            korean(piece),
            font(r * 1.18, true),
            ink,
        );
        return;
    }
    // 예시의 실제 기물 지름으로 글씨 크기를 환산한다.
    let diameter = match piece.kind {
        Kind::King => 85.,
        Kind::Guard | Kind::Pawn => 52.,
        _ => 70.,
    };
    let size = CELL as f32 * 2. * r / diameter;
    let dest = Rect::from_center_size(o, Vec2::splat(size));
    p.image(brush_texture(p.ctx()), dest, cell(piece), ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn each_glyph_has_visible_ink_and_clear_edges() {
        for side in [Side::Cho, Side::Han] {
            for kind in [King, Guard, Elephant, Horse, Chariot, Cannon, Pawn] {
                let origin = cell(Piece { side, kind }).min;
                let x = (origin.x * WIDTH as f32).round() as usize;
                let y = (origin.y * HEIGHT as f32).round() as usize;
                let mut ink = 0;
                for row in 0..CELL {
                    let start = (y + row) * WIDTH + x;
                    let pixels = &BRUSH[start..start + CELL];
                    assert_eq!(pixels[0], 0);
                    assert_eq!(pixels[CELL - 1], 0);
                    if row == 0 || row == CELL - 1 {
                        assert!(pixels.iter().all(|&a| a == 0));
                    }
                    ink += pixels.iter().filter(|&&a| a > 128).count();
                }
                assert!(ink > 150, "{side:?} {kind:?}");
            }
        }
    }
}
