#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "ipc-bench")]
mod bench;
#[cfg(unix)]
mod chat;
mod commands;
mod dialogs;
mod menu;
mod photo;
mod sculpt;
mod state;
mod transfer;

use state::AppState;
use tauri::{Manager, WindowEvent};

fn main() {
    let context = tauri::generate_context!();
    #[cfg(unix)]
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return chat::serve(&context.config().identifier);
    }
    let builder = tauri::Builder::default();
    #[cfg(unix)]
    let builder = builder.manage(chat::Chat::default());
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            menu::install(app.handle())?;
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
            commands::get_document,
            commands::new_project,
            commands::open_project,
            commands::save_project,
            commands::apply_command,
            commands::undo,
            commands::redo,
            commands::generate_mesh,
            commands::wheel_section,
            commands::fit_wheel,
            photo::load_photo,
            photo::trace_photo,
            photo::keep_photo,
            photo::photo_image,
            commands::inspect_object,
            commands::export_stl,
            commands::check_shape,
            sculpt::sculpt_pick,
            sculpt::sculpt_begin,
            sculpt::sculpt_extend,
            sculpt::sculpt_end,
            commands::list_pieces,
            commands::export_template,
            commands::export_section,
            commands::list_clays,
            commands::save_clay,
            commands::delete_clay,
            commands::list_glazes,
            commands::save_glaze,
            commands::delete_glaze,
            commands::list_materials,
            commands::save_material,
            commands::delete_material,
            commands::list_firings,
            commands::save_firing,
            commands::delete_firing,
            commands::save_picture,
            #[cfg(feature = "ipc-bench")]
            bench::generate_cylinder,
            #[cfg(feature = "ipc-bench")]
            bench::finish_bench,
        ])
        .run(context)
        .expect("앱을 시작하지 못했습니다");
}
