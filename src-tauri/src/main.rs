#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod transfer;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::generate_cylinder,
            #[cfg(feature = "ipc-bench")]
            commands::finish_bench,
        ])
        .run(tauri::generate_context!())
        .expect("앱을 시작하지 못했습니다");
}
