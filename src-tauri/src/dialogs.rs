//! 파일 경로는 항상 여기서 사용자가 고른다. 웹 화면에는 파일 접근 권한이 없다.
//! 창을 막지 않도록 `blocking_*`은 비동기 명령에서만 호출한다.

use crate::autosave::Keeper;
use ceramic_io::PROJECT_EXTENSION;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Window};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

const UNSAVED: &str = "저장하지 않은 변경 사항이 있습니다. 계속하면 사라집니다.";

fn discard_buttons() -> MessageDialogButtons {
    MessageDialogButtons::OkCancelCustom("저장하지 않고 계속".into(), "취소".into())
}

pub fn confirm_discard(app: &AppHandle) -> bool {
    app.dialog()
        .message(UNSAVED)
        .kind(MessageDialogKind::Warning)
        .buttons(discard_buttons())
        .blocking_show()
}

pub fn confirm_close(window: Window) {
    window
        .dialog()
        .message(UNSAVED)
        .kind(MessageDialogKind::Warning)
        .buttons(discard_buttons())
        .show(move |discard| {
            if discard {
                window.state::<Keeper>().discard();
                let _ = window.destroy();
            }
        });
}

pub fn tell_error(app: &AppHandle, message: &str) {
    app.dialog()
        .message(message)
        .kind(MessageDialogKind::Error)
        .show(|_| {});
}

pub fn pick_project(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("Ceraform 프로젝트", &[PROJECT_EXTENSION])
        .blocking_pick_file()?
        .into_path()
        .ok()
}

pub fn pick_save_path(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("Ceraform 프로젝트", &[PROJECT_EXTENSION])
        .set_file_name(format!("{name}.{PROJECT_EXTENSION}"))
        .blocking_save_file()?
        .into_path()
        .ok()
}

pub fn pick_template_path(app: &AppHandle, name: &str, extension: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("1:1 도안", &[extension])
        .set_file_name(format!("{name}.{extension}"))
        .blocking_save_file()?
        .into_path()
        .ok()
}

pub fn pick_worksheet_path(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("작업 지시서", &["pdf"])
        .set_file_name(format!("{name}.pdf"))
        .blocking_save_file()?
        .into_path()
        .ok()
}

pub fn pick_picture_path(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("그림", &["png"])
        .set_file_name(format!("{name}.png"))
        .blocking_save_file()?
        .into_path()
        .ok()
}

pub fn pick_export_folder(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title("3D 파일을 저장할 폴더")
        .blocking_pick_folder()?
        .into_path()
        .ok()
}

pub fn pick_backup_path(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("Ceraform 백업", &["json"])
        .set_file_name(format!("{name}.json"))
        .blocking_save_file()?
        .into_path()
        .ok()
}

pub fn pick_backup(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("Ceraform 백업", &["json"])
        .blocking_pick_file()?
        .into_path()
        .ok()
}
