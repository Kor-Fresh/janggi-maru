use super::*;
use crate::sound::Track;

fn toggle(ui: &mut Ui, title: &str, value: &mut bool) {
    let (row, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *value, title));
    let p = ui.painter();
    let y = row.center().y;
    let track = rect(row.right() - 42., y - 11., 42., 22.);
    if response.hovered() || response.has_focus() {
        p.rect_filled(row.expand2(vec2(6., 1.)), 8, BG);
    }
    left(p, row.left(), y, title, 16., INK, true);
    left(
        p,
        track.left() - 28.,
        y,
        if *value { "켬" } else { "끔" },
        14.,
        if *value { JADE } else { GRAY },
        true,
    );
    p.rect_filled(track, 11, if *value { JADE } else { LIGHT });
    let x = if *value {
        track.right() - 11.
    } else {
        track.left() + 11.
    };
    p.circle_filled(pos2(x, y), 8., WHITE);
    response.on_hover_cursor(CursorIcon::PointingHand);
}

fn volume(ui: &mut Ui, title: &str, value: &mut u8) {
    ui.horizontal(|ui| {
        let caption = ui.label(RichText::new(title).font(font(14., false)).color(GRAY));
        ui.spacing_mut().slider_width = ui.available_width() - 58.;
        ui.visuals_mut().selection.bg_fill = JADE;
        ui.visuals_mut().widgets.inactive.bg_fill = LINE;
        ui.add(
            Slider::new(value, 0..=100)
                .show_value(false)
                .trailing_fill(true),
        )
        .labelled_by(caption.id);
        label(
            ui.painter(),
            ui.max_rect().right_center(),
            Align2::RIGHT_CENTER,
            format!("{}%", *value),
            15.,
            JADE,
            true,
        );
    });
}

impl Desktop {
    pub(super) fn sound_settings(&mut self, ui: &mut Ui) {
        let mut settings = self.sound.settings();
        toggle(ui, "전체 음소거", &mut settings.muted);
        ui.separator();
        toggle(ui, "장기알 효과음", &mut settings.effects);
        toggle(ui, "장군·멍군·외통 음성", &mut settings.announcements);
        volume(ui, "효과음 볼륨", &mut settings.effects_volume);
        ui.separator();
        toggle(ui, "배경음", &mut settings.background);
        if settings.background && settings.track == Track::None {
            settings.track = Track::Rain;
        }
        volume(ui, "배경음 볼륨", &mut settings.background_volume);

        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        left(
            ui.painter(),
            row.left(),
            row.center().y,
            "배경음 종류",
            14.,
            GRAY,
            true,
        );
        let playing = self.sound.previewing();
        let audible = !settings.muted
            && settings.background_volume > 0
            && settings.track != Track::None
            && self.sound.available();
        let (text, symbol) = if playing {
            ("정지", Icon::Pause)
        } else if settings.muted {
            ("음소거 중", Icon::Sound)
        } else if settings.background_volume == 0 {
            ("볼륨 0%", Icon::Sound)
        } else if audible && settings.background {
            ("재생 중", Icon::Sound)
        } else {
            ("미리 듣기", Icon::Play)
        };
        if button(
            ui,
            rect(row.right() - 113., row.top(), 113., row.height()),
            text,
            Some(symbol),
            Tone::Outline,
            playing || (audible && !settings.background),
        )
        .clicked()
        {
            self.sound.toggle_preview();
        }

        for tracks in Track::ALL.chunks(2) {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            let width = (row.width() - 8.) / 2.;
            for (i, &track) in tracks.iter().enumerate() {
                let slot = rect(
                    row.left() + (width + 8.) * i as f32,
                    row.top(),
                    width,
                    row.height(),
                );
                let selected = track == settings.track;
                let tone = if selected {
                    Tone::Selected
                } else {
                    Tone::Outline
                };
                let response = button(
                    ui,
                    slot,
                    track.label(),
                    selected.then_some(Icon::Check),
                    tone,
                    true,
                );
                response.widget_info(|| {
                    WidgetInfo::selected(WidgetType::RadioButton, true, selected, track.label())
                });
                if response.clicked() {
                    settings.track = track;
                    settings.background = track != Track::None;
                }
            }
        }
        if settings != self.sound.settings() {
            self.sound.apply(settings);
        }
        if !self.sound.available() {
            ui.colored_label(RED, "오디오 출력 장치를 사용할 수 없습니다.");
        }
        if self.sound.save_failed() {
            ui.colored_label(RED, "사운드 설정을 저장하지 못했습니다.");
        }
    }
}
