use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager};

/// 기본 메뉴의 실행 취소는 글자 입력에만 동작하므로 문서 편집용 메뉴로 바꾼다.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, label: &str, key: &str| {
        MenuItemBuilder::with_id(id, label)
            .accelerator(format!("CmdOrCtrl+{key}"))
            .build(app)
    };
    // 기본 종료 항목은 저장 확인을 건너뛰므로 창 닫기를 거치게 한다.
    let studio = SubmenuBuilder::new(app, "Ceraform")
        .about(None)
        .separator()
        .item(&item("settings", "설정…", ",")?)
        .separator()
        .item(&item("quit", "종료", "Q")?)
        .build()?;
    let file = SubmenuBuilder::new(app, "파일")
        .item(&item("new", "새 프로젝트", "N")?)
        .item(&item("open", "열기…", "O")?)
        .separator()
        .item(&item("save", "저장", "S")?)
        .item(&item("saveAs", "다른 이름으로 저장…", "Shift+S")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "편집")
        .item(&item("undo", "실행 취소", "Z")?)
        .item(&item("redo", "다시 실행", "Shift+Z")?)
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let help = SubmenuBuilder::new(app, "도움말")
        .item(&MenuItemBuilder::with_id("tutorial", "따라 하며 배우기").build(app)?)
        .item(&item("guide", "사용 가이드", "/")?)
        .build()?;
    app.set_menu(
        MenuBuilder::new(app)
            .items(&[&studio, &file, &edit, &help])
            .build()?,
    )?;
    app.on_menu_event(|app, event| {
        let result = match event.id().as_ref() {
            "quit" => app
                .webview_windows()
                .values()
                .try_for_each(|window| window.close()),
            id => app.emit("menu", id),
        };
        if let Err(e) = result {
            eprintln!("메뉴 처리 실패: {e}");
        }
    });
    Ok(())
}
