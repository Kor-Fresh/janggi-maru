use super::line;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub enum Icon {
    Logo,
    Human,
    Monitor,
    Board,
    Study,
    Pen,
    Folder,
    Save,
    Sound,
    Muted,
    Gear,
    Help,
    Plus,
    Flip,
    Hint,
    Flag,
    Undo,
    Pass,
    Start,
    Prev,
    Play,
    Pause,
    Next,
    End,
    Record,
    Graph,
    Close,
    Check,
    Clock,
    Notes,
}

pub fn icon(p: &Painter, i: Icon, o: Pos2, size: f32, c: Color32) {
    let s = size / 24.;
    let xy = |x: f32, y: f32| o + vec2(x - 12., y - 12.) * s;
    let w = (1.9 * s).max(1.2);
    let poly = |a: &[(f32, f32)]| {
        p.add(Shape::line(
            a.iter().map(|&(x, y)| xy(x, y)).collect(),
            Stroke::new(w, c),
        ));
    };
    let seg = |a, b, x, y| line(p, xy(a, b), xy(x, y), w, c);
    let ring = |x, y, r| {
        p.circle_stroke(xy(x, y), s * r, Stroke::new(w, c));
    };
    let dot = |x, y, r| {
        p.circle_filled(xy(x, y), s * r, c);
    };
    let box_at = |x, y, a, b, rad| {
        p.rect_stroke(
            Rect::from_two_pos(xy(x, y), xy(a, b)),
            rad,
            Stroke::new(w, c),
            StrokeKind::Middle,
        );
    };
    use Icon::*;
    match i {
        Logo => {
            let id = Id::new("janggi-maru-logo");
            let logo = p
                .ctx()
                .data_mut(|d| d.get_temp::<TextureHandle>(id))
                .unwrap_or_else(|| {
                    let icon = crate::app_icon();
                    let image = image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba)
                        .expect("앱 아이콘");
                    let small = image::imageops::resize(
                        &image,
                        72,
                        72,
                        image::imageops::FilterType::Lanczos3,
                    );
                    let texture = p.ctx().load_texture(
                        "장기마루",
                        ColorImage::from_rgba_unmultiplied([72, 72], &small),
                        TextureOptions::LINEAR,
                    );
                    p.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
                    texture
                });
            p.image(
                logo.id(),
                Rect::from_center_size(o, Vec2::splat(size)),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        Human => {
            ring(12., 7., 4.);
            p.add(epaint::CubicBezierShape::from_points_stroke(
                [xy(4., 21.), xy(4., 11.), xy(20., 11.), xy(20., 21.)],
                false,
                Color32::TRANSPARENT,
                Stroke::new(w, c),
            ));
            seg(4., 21., 20., 21.);
        }
        Monitor => {
            box_at(2., 4., 22., 17., 2);
            seg(12., 17., 12., 21.);
            seg(7., 21., 17., 21.);
        }
        Board => {
            box_at(3., 3., 21., 21., 3);
            for x in [9., 15.] {
                seg(x, 3., x, 21.);
                seg(3., x, 21., x);
            }
        }
        Study => {
            poly(&[
                (3., 4.),
                (8., 4.),
                (12., 6.),
                (16., 4.),
                (21., 4.),
                (21., 19.),
                (16., 19.),
                (12., 21.),
                (8., 19.),
                (3., 19.),
                (3., 4.),
            ]);
            seg(12., 6., 12., 21.);
        }
        Pen => {
            poly(&[
                (3., 21.),
                (4., 16.),
                (17., 3.),
                (21., 7.),
                (8., 20.),
                (3., 21.),
            ]);
            seg(14., 6., 18., 10.);
        }
        Folder => {
            poly(&[
                (2., 18.),
                (2., 5.),
                (9., 5.),
                (11., 8.),
                (20., 8.),
                (20., 11.),
            ]);
            poly(&[(2., 19.), (5., 11.), (22., 11.), (19., 19.), (2., 19.)]);
        }
        Save => {
            poly(&[
                (3., 3.),
                (17., 3.),
                (21., 7.),
                (21., 21.),
                (3., 21.),
                (3., 3.),
            ]);
            box_at(7., 13., 17., 21., 1);
            poly(&[(8., 3.), (8., 8.), (16., 8.), (16., 3.)]);
        }
        Sound | Muted => {
            poly(&[
                (2., 9.),
                (6., 9.),
                (11., 5.),
                (11., 19.),
                (6., 15.),
                (2., 15.),
                (2., 9.),
            ]);
            if matches!(i, Muted) {
                seg(15., 9., 21., 15.);
                seg(21., 9., 15., 15.);
            } else {
                poly(&[
                    (15., 8.5),
                    (16.2, 10.),
                    (16.6, 12.),
                    (16.2, 14.),
                    (15., 15.5),
                ]);
                poly(&[(18., 5.), (20.2, 8.), (21., 12.), (20.2, 16.), (18., 19.)]);
            }
        }
        Gear => {
            ring(12., 12., 3.3);
            let pts = (0..32)
                .map(|j| {
                    let a = (j as f32 + 0.5) * std::f32::consts::TAU / 32.;
                    o + Vec2::angled(a) * s * if j % 4 == 0 || j % 4 == 3 { 10. } else { 7.9 }
                })
                .collect();
            p.add(Shape::closed_line(pts, Stroke::new(w, c)));
        }
        Help => {
            ring(12., 12., 9.5);
            poly(&[
                (9., 9.),
                (10., 7.3),
                (12.5, 7.),
                (14.5, 8.),
                (14.8, 10.),
                (12., 13.),
                (12., 14.),
            ]);
            dot(12., 17., 1.1);
        }
        Plus => {
            seg(4., 12., 20., 12.);
            seg(12., 4., 12., 20.);
        }
        Flip => {
            poly(&[(3., 11.), (3., 8.), (5., 6.), (20., 6.), (16., 2.)]);
            poly(&[(21., 13.), (21., 16.), (19., 18.), (4., 18.), (8., 22.)]);
        }
        Hint => {
            ring(12., 9., 7.);
            seg(8., 18., 16., 18.);
            seg(10., 21., 14., 21.);
            poly(&[(9., 9.), (12., 12.), (15., 9.)]);
            seg(12., 12., 12., 16.);
        }
        Flag => {
            seg(5., 22., 5., 3.);
            poly(&[
                (5., 4.),
                (10., 3.),
                (15., 5.),
                (20., 4.),
                (20., 14.),
                (15., 15.),
                (10., 13.),
                (5., 14.),
            ]);
        }
        Undo => {
            poly(&[(9., 4.), (3., 10.), (9., 16.)]);
            poly(&[
                (3., 10.),
                (14., 10.),
                (18., 11.),
                (20., 14.),
                (20., 17.),
                (19., 20.),
            ]);
        }
        Pass => {
            ring(12., 12., 9.);
            seg(10., 8., 10., 16.);
            seg(14., 8., 14., 16.);
        }
        Start | Prev | Next | End => {
            let dir = if matches!(i, Next | End) { 1. } else { -1. };
            if matches!(i, Start | End) {
                seg(12. + dir * 7., 5., 12. + dir * 7., 19.);
            }
            poly(&[
                (12. - dir * 4., 5.),
                (12. + dir * 3., 12.),
                (12. - dir * 4., 19.),
            ]);
        }
        Play => {
            p.add(Shape::convex_polygon(
                vec![xy(6., 4.), xy(20., 12.), xy(6., 20.)],
                c,
                Stroke::NONE,
            ));
        }
        Pause => {
            for x in [8., 16.] {
                line(p, xy(x, 5.), xy(x, 19.), s * 3.5, c);
            }
        }
        Record => {
            for y in [6., 12., 18.] {
                dot(4., y, 1.35);
                seg(8., y, 21., y);
            }
        }
        Graph => {
            for (x, y) in [(5., 13.), (12., 4.), (19., 9.)] {
                box_at(x - 2., y, x + 2., 20., 1);
            }
        }
        Close => {
            seg(5., 5., 19., 19.);
            seg(5., 19., 19., 5.);
        }
        Check => poly(&[(3., 12.), (9., 18.), (21., 5.)]),
        Clock => {
            ring(12., 12., 9.);
            poly(&[(12., 6.), (12., 12.), (16., 14.)]);
        }
        Notes => {
            box_at(4., 3., 20., 21., 2);
            seg(8., 8., 16., 8.);
            seg(8., 12., 16., 12.);
            seg(8., 16., 13., 16.);
        }
    }
}
