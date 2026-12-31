#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autosave;
mod backup;
#[cfg(feature = "ipc-bench")]
mod bench;
#[cfg(unix)]
mod chat;
mod commands;
mod dialogs;
mod examples;
mod menu;
mod photo;
mod sculpt;
mod settings;
mod shelf;
mod state;
mod transfer;

use state::AppState;
use tauri::{Manager, RunEvent, WindowEvent};

fn main() {
    let context = tauri::generate_context!();
    #[cfg(unix)]
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return chat::serve(&context.config().identifier);
    }
    let builder = tauri::Builder::default();
    #[cfg(unix)]
    let builder = builder
        .manage(chat::Chat::default())
        .manage(chat::talk::Talk::default());
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            menu::install(app.handle())?;
            settings::begin(app.handle());
            autosave::install(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<AppState>().document().is_dirty() {
                    api.prevent_close();
                    dialogs::confirm_close(window.clone());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(unix)]
            chat::chat_ready,
            #[cfg(unix)]
            chat::chat_reply,
            #[cfg(unix)]
            chat::desktop::chat_setup,
            #[cfg(unix)]
            chat::desktop::connect_claude_desktop,
            #[cfg(unix)]
            chat::talk::chat_account,
            #[cfg(unix)]
            chat::talk::chat_login,
            #[cfg(unix)]
            chat::talk::chat_send,
            #[cfg(unix)]
            chat::talk::chat_stop,
            #[cfg(unix)]
            chat::talk::load_talks,
            #[cfg(unix)]
            chat::talk::save_talks,
            commands::get_document,
            commands::new_project,
            commands::open_project,
            commands::save_project,
            examples::open_example,
            autosave::list_leftovers,
            autosave::recover_leftover,
            autosave::delete_leftover,
            commands::apply_command,
            commands::undo,
            commands::redo,
            commands::generate_mesh,
            commands::wheel_section,
            commands::tray_view,
            commands::coil_view,
            commands::into_freeform,
            commands::fit_wheel,
            commands::keep_wheel_sizes,
            photo::load_photo,
            photo::trace_photo,
            photo::keep_photo,
            photo::photo_image,
            commands::inspect_object,
            commands::touched_points,
            commands::touch_limits,
            commands::export_model,
            commands::mold_mesh,
            commands::mold_report,
            commands::export_mold,
            commands::check_shape,
            sculpt::sculpt_pick,
            sculpt::sculpt_begin,
            sculpt::sculpt_extend,
            sculpt::sculpt_end,
            commands::list_pieces,
            commands::export_template,
            commands::export_section,
            commands::making,
            commands::worksheet_pages,
            commands::save_worksheet,
            shelf::list_clays,
            shelf::save_clay,
            shelf::delete_clay,
            shelf::list_glazes,
            shelf::save_glaze,
            shelf::delete_glaze,
            shelf::list_materials,
            shelf::save_material,
            shelf::delete_material,
            shelf::list_firings,
            shelf::save_firing,
            shelf::delete_firing,
            shelf::rename_item,
            settings::get_settings,
            settings::save_settings,
            backup::save_backup,
            backup::restore_backup,
            commands::save_picture,
            #[cfg(feature = "ipc-bench")]
            bench::generate_cylinder,
            #[cfg(feature = "ipc-bench")]
            bench::finish_bench,
        ])
        .build(context)
        .expect("앱을 시작하지 못했습니다")
        .run(|app, event| match event {
            RunEvent::Exit => {
                #[cfg(unix)]
                app.state::<chat::talk::Talk>().stop();
                // 로그아웃처럼 묻지 않고 끝날 때도 저장하지 않은 작업을 남긴다.
                if let Err(e) = autosave::update_now(app) {
                    eprintln!("자동 저장 실패: {e}");
                }
            }
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => {
                // 창 하나가 프로젝트 하나를 편집하므로 첫 파일만 연다.
                if let Some(path) = urls.iter().find_map(|url| url.to_file_path().ok()) {
                    let app = app.clone();
                    std::thread::spawn(move || commands::open_from_system(&app, path));
                }
            }
            _ => {}
        });
}
