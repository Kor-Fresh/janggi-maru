use super::*;

impl Desktop {
    pub(super) fn sound_credits(&mut self, ui: &mut Ui) {
        ui.visuals_mut().hyperlink_color = JADE;
        section(ui, "장군·멍군·외통 음성");
        ui.label("장기마루용으로 OpenAI Sound에서 만든 한국어 합성 음성입니다.");
        ui.separator();
        section(ui, "전통 국악  ·  국립국악원");
        ui.label("국립국악원이 2022년에 녹음한 최옥삼류 가야금 짧은 산조 중 8개 악구를 공공누리 제1유형에 따라 이용했습니다. 악구를 연결하고 음량과 잔향을 조절했습니다.");
        ui.horizontal_wrapped(|ui| {
            ui.label("Gayageum_SJ");
            for n in 1..=8 {
                let url = format!(
                    "https://www.kogl.or.kr/recommend/recommendDivView.do?division=audio&recommendIdx={}",
                    51592 + n
                );
                ui.hyperlink_to(format!("{n:03}"), url);
            }
        });
        ui.separator();
        section(ui, "장기알 효과음과 자연 환경음");
        ui.label("Freesound의 녹음에서 일부를 발췌하고 음색과 음량을 조절했습니다. 백색소음은 앱에서 직접 만듭니다.");
        ui.hyperlink_to(
            "CC0 1.0 이용 조건",
            "https://creativecommons.org/publicdomain/zero/1.0/deed.ko",
        );
        for (source, author, id) in [
            ("착수", "el_boss", 546119),
            ("잡기", "el_boss", 546120),
            ("기물", "MattyCauldron", 765866),
            ("나무 블록", "xowbrknw", 791852),
            ("나무 조각", "vibe_crc", 59319),
            ("숲에 내리는 비", "AlanCat", 383064),
            ("빗소리", "Q.K.", 56311),
            ("바람", "deleted_user_229898", 150174),
            ("숲과 새", "bajko", 385280),
            ("시냇물", "askeseverin", 376202),
            ("장작", "moxobna", 145774),
        ] {
            ui.hyperlink_to(
                format!("{source}  ·  {author}"),
                format!("https://freesound.org/people/{author}/sounds/{id}/"),
            );
        }
    }
}
