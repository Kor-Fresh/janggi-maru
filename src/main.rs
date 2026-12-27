#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod components;
mod router;
mod sound;
mod views;

use eframe::egui::{self, ViewportBuilder};
use std::path::PathBuf;

fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("assets/janggi-maru.png"))
        .expect("장기마루 아이콘을 읽지 못했습니다.")
}

fn main() -> eframe::Result<()> {
    #[cfg(all(windows, feature = "embedded-engine"))]
    {
        use fresh_jangi::{domain::engine, store::Game, types::Setup};
        use std::sync::atomic::AtomicBool;
        let ready = engine::prepare_engine().is_some();
        if std::env::args_os().any(|a| a == "--engine-check") {
            // 실제 장기 한 수를 두고 자체 AI로 대체된 경우에는 실패로 처리한다.
            let game = Game::new(Setup::default());
            let ok = ready
                && matches!(
                    game.computer_turn().choose(&AtomicBool::new(false)),
                    Some((_, engine::EngineSource::FairyStockfish))
                );
            std::process::exit(if ok { 0 } else { 1 });
        }
    }
    let mut args = std::env::args_os().skip(1);
    let shot = args
        .find(|a| a == "--screenshot")
        .and_then(|_| args.next())
        .map(PathBuf::from);
    let mut viewport = ViewportBuilder::default()
        .with_title("장기마루")
        .with_icon(app_icon())
        .with_inner_size([1110., 830.])
        .with_min_inner_size([870., 640.]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    let options = if shot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        eframe::NativeOptions {
            event_loop_builder: Some(Box::new(|builder| {
                builder.with_activate_ignoring_other_apps(false);
            })),
            ..options
        }
    } else {
        options
    };
    eframe::run_native(
        "장기마루",
        options,
        Box::new(move |cc| Ok(Box::new(views::Desktop::new(cc, shot)))),
    )
}
