use crate::dialogs;
use crate::settings;
use crate::state::AppState;
use crate::transfer::encode_mesh;
use ceramic_application::{
    build_glazed, build_surface, export_mesh, small_section, unfold, wheel_drawings, Basis,
    CoilRowView, Document, DocumentView, Edit, Inspection, Making, MoldOutput, MoldReport,
    MoldShape, SeamChoice, ShapeCheck, TrayView, WheelMeasure, WheelSection,
};
use ceramic_domain::{Clay, Generator, Mold, SceneObject, Texture, Touch};
use ceramic_geometry::{Drawing, Outline, Piece, TriangleMesh};
use ceramic_io::{Paper, Sheet, TemplateInfo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, State};

pub type Result<T> = std::result::Result<T, String>;

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub fn get_document(state: State<AppState>) -> DocumentView {
    state.document().view()
}

/// 취소하면 `None`.
#[tauri::command(async)]
pub fn new_project(app: AppHandle, state: State<AppState>) -> Option<DocumentView> {
    if !may_discard(&app, &state) {
        return None;
    }
    let (clay, firing) = settings::starting(&app);
    let mut document = state.document();
    *document = Document::start(clay, firing);
    Some(document.view())
}

/// 취소하면 `None`.
#[tauri::command(async)]
pub fn open_project(app: AppHandle, state: State<AppState>) -> Result<Option<DocumentView>> {
    if !may_discard(&app, &state) {
        return Ok(None);
    }
    let Some(path) = dialogs::pick_project(&app) else {
        return Ok(None);
    };
    open_path(&state, path).map(Some)
}

fn open_path(state: &AppState, path: PathBuf) -> Result<DocumentView> {
    let project = ceramic_io::load_project(&path).map_err(text)?;
    let opened = Document::open(project, path).map_err(text)?;
    let mut document = state.document();
    *document = opened;
    Ok(document.view())
}

/// Finder에서 연 파일. 대화상자를 띄울 수 있으므로 화면 스레드에서 부르지 않는다.
#[cfg(target_os = "macos")]
pub fn open_from_system(app: &AppHandle, path: PathBuf) {
    let state = app.state::<AppState>();
    if state.document().path() == Some(&path) || !may_discard(app, &state) {
        return;
    }
    match open_path(&state, path) {
        // 화면이 아직 뜨지 않았으면 시작하면서 이 문서를 읽는다.
        Ok(view) => drop(app.emit("document-opened", view)),
        Err(e) => dialogs::tell_error(app, &e),
    }
}

pub fn may_discard(app: &AppHandle, state: &AppState) -> bool {
    let dirty = state.document().is_dirty();
    !dirty || dialogs::confirm_discard(app)
}

/// 취소하면 `None`.
#[tauri::command(async)]
pub fn save_project(
    app: AppHandle,
    state: State<AppState>,
    choose_path: bool,
) -> Result<Option<DocumentView>> {
    let (snapshot, current) = {
        let document = state.document();
        (document.project().clone(), document.path().cloned())
    };
    let path = match current.filter(|_| !choose_path) {
        Some(path) => path,
        None => match dialogs::pick_save_path(&app, &file_name(&snapshot.name)) {
            Some(path) => path,
            None => return Ok(None),
        },
    };
    ceramic_io::save_project(&path, &snapshot).map_err(text)?;
    let mut document = state.document();
    document.mark_saved(snapshot, path);
    Ok(Some(document.view()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub document: DocumentView,
    pub created_id: Option<String>,
}

#[tauri::command(async)]
pub fn apply_command(
    state: State<AppState>,
    expected_revision: u64,
    edit: Edit,
) -> Result<Applied> {
    let mut document = state.document();
    let created_id = document.apply(expected_revision, edit).map_err(text)?;
    Ok(Applied {
        document: document.view(),
        created_id,
    })
}

#[tauri::command]
pub fn undo(state: State<AppState>, expected_revision: u64) -> Result<DocumentView> {
    let mut document = state.document();
    document.undo(expected_revision).map_err(text)?;
    Ok(document.view())
}

#[tauri::command]
pub fn redo(state: State<AppState>, expected_revision: u64) -> Result<DocumentView> {
    let mut document = state.document();
    document.redo(expected_revision).map_err(text)?;
    Ok(document.view())
}

/// 문서를 바꾸지 않고 파라미터만으로 메시를 만든다. 편집 중 미리보기에도 쓴다.
/// 형식은 `transfer::encode_mesh` 참고. `areas`면 끝에 삼각형마다 `Area`를 1바이트씩 붙인다.
#[tauri::command(async)]
pub fn generate_mesh(
    generator: Generator,
    textures: Vec<Texture>,
    touch: Option<Touch>,
    areas: bool,
) -> Result<Response> {
    let bytes = if areas {
        let (mesh, areas) = build_glazed(&generator, &textures, touch.as_ref()).map_err(text)?;
        let mut bytes = encode_mesh(&mesh);
        bytes.extend(areas.into_iter().map(|area| area as u8));
        bytes
    } else {
        encode_mesh(&build_surface(&generator, &textures, touch.as_ref()).map_err(text)?)
    };
    Ok(Response::new(bytes))
}

/// 물레 기물의 단면과 잰 치수. 편집 중 미리보기에도 쓴다.
#[tauri::command(async)]
pub fn wheel_section(generator: Generator) -> Result<WheelSection> {
    ceramic_application::wheel_section(&generator).map_err(text)
}

/// 위에서 본 판 기물의 칸과 칸막이. 편집 중 미리보기에도 쓴다.
#[tauri::command(async)]
pub fn tray_view(generator: Generator) -> Result<TrayView> {
    ceramic_application::tray_view(&generator).map_err(text)
}

#[tauri::command(async)]
pub fn coil_view(generator: Generator) -> Result<Vec<CoilRowView>> {
    ceramic_application::coil_view(&generator).map_err(text)
}

/// 겉모양과 두께를 이어받은 자유형 기물.
#[tauri::command(async)]
pub fn into_freeform(generator: Generator) -> Result<Generator> {
    ceramic_application::into_freeform(&generator).map_err(text)
}

/// 잰 치수가 `value`가 되도록 고친 물레 기물.
#[tauri::command(async)]
pub fn fit_wheel(generator: Generator, measure: WheelMeasure, value: f64) -> Result<Generator> {
    ceramic_application::fit_wheel(&generator, measure, value).map_err(text)
}

/// 두께나 입술을 바꿔도 정해 둔 높이와 지름은 그대로 둔다.
#[tauri::command(async)]
pub fn keep_wheel_sizes(before: Generator, after: Generator) -> Result<Generator> {
    ceramic_application::keep_wheel_sizes(&before, &after).map_err(text)
}

#[tauri::command(async)]
pub fn inspect_object(state: State<AppState>, id: String) -> Result<Inspection> {
    let (object, clay) = {
        let document = state.document();
        let object = document.object(&id).map_err(text)?.clone();
        (object, document.project().clay.clone())
    };
    ceramic_application::inspect_object(&object, &clay).map_err(text)
}

/// 벽 두께와 자기교차 점검. 큰 메시는 1초 넘게 걸릴 수 있다.
#[tauri::command(async)]
pub fn check_shape(state: State<AppState>, id: String) -> Result<ShapeCheck> {
    let (object, clay) = {
        let document = state.document();
        let object = document.object(&id).map_err(text)?.clone();
        (object, document.project().clay.clone())
    };
    ceramic_application::check_object(&object, &clay).map_err(text)
}

#[tauri::command(async)]
pub fn touch_limits(generator: Generator) -> Result<ceramic_application::TouchLimits> {
    ceramic_application::touch_limits(&generator).map_err(text)
}

/// 손맛을 준 표면 위에 그릴 점들의 자리.
#[tauri::command(async)]
pub fn touched_points(
    generator: Generator,
    touch: Touch,
    points: Vec<[f64; 3]>,
) -> Result<Vec<[f64; 3]>> {
    ceramic_application::touched_points(&generator, &touch, &points).map_err(text)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelFormat {
    Stl,
    Obj,
}

/// 몰드 파트 하나의 메시. 형식은 `transfer::encode_mesh` 참고.
#[tauri::command(async)]
pub fn mold_mesh(
    generator: Generator,
    mold: Mold,
    clay: Clay,
    shape: MoldShape,
) -> Result<Response> {
    let mesh = ceramic_application::mold_mesh(&generator, &mold, &clay, shape).map_err(text)?;
    Ok(Response::new(encode_mesh(&mesh)))
}

/// 몰드의 치수와 단면, 맞물림 검사. 편집 중 미리보기에도 쓴다.
#[tauri::command(async)]
pub fn mold_report(
    generator: Generator,
    mold: Mold,
    clay: Clay,
    bed_mm: f64,
) -> Result<MoldReport> {
    ceramic_application::mold_report(&generator, &mold, &clay, bed_mm).map_err(text)
}

/// 석고 파트나 거푸집 조각마다 파일 하나씩 저장하고 경로를 돌려준다. 취소하면 빈 목록.
#[tauri::command(async)]
pub fn export_mold(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    output: MoldOutput,
    format: ModelFormat,
) -> Result<Vec<PathBuf>> {
    let (object, clay) = {
        let document = state.document();
        let object = document.object(&id).map_err(text)?.clone();
        (object, document.project().clay.clone())
    };
    let parts = ceramic_application::export_mold(&object, &clay, output).map_err(text)?;
    let Some(folder) = dialogs::pick_export_folder(&app) else {
        return Ok(Vec::new());
    };
    let (what, note) = match output {
        MoldOutput::Plaster => ("몰드", "mm plaster mold"),
        MoldOutput::Form { .. } => ("거푸집", "mm mold form"),
    };
    parts
        .iter()
        .map(|(part, mesh)| {
            let name = format!("{} {what} {part}", object.name);
            let part = part.replace(' ', "-");
            let stem = format!("{}-{what}-{part}-mm", file_name(&object.name));
            save_model(&folder, &stem, format, mesh, &name, note)
        })
        .collect()
}

fn save_model(
    folder: &Path,
    stem: &str,
    format: ModelFormat,
    mesh: &TriangleMesh,
    name: &str,
    note: &str,
) -> Result<PathBuf> {
    let path = match format {
        ModelFormat::Stl => {
            let path = free_path(folder, stem, "stl");
            ceramic_io::save_stl(&path, mesh, note).map(|()| path)
        }
        ModelFormat::Obj => {
            let path = free_path(folder, stem, "obj");
            ceramic_io::save_obj(&path, mesh, name, note).map(|()| path)
        }
    };
    path.map_err(text)
}

/// 객체마다 파일 하나씩 저장하고 경로를 돌려준다. 취소하면 빈 목록.
#[tauri::command(async)]
pub fn export_model(
    app: AppHandle,
    state: State<AppState>,
    ids: Vec<String>,
    basis: Basis,
    format: ModelFormat,
) -> Result<Vec<PathBuf>> {
    let (objects, clay) = {
        let document = state.document();
        let objects = ids
            .iter()
            .map(|id| document.object(id).cloned())
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(text)?;
        (objects, document.project().clay.clone())
    };
    // 하나라도 검증에 실패하면 아무 파일도 쓰지 않는다.
    let meshes = objects
        .iter()
        .map(|object| {
            export_mesh(object, basis, &clay).map_err(|e| format!("'{}': {e}", object.name))
        })
        .collect::<Result<Vec<_>>>()?;
    let Some(folder) = dialogs::pick_export_folder(&app) else {
        return Ok(Vec::new());
    };
    let (label, note) = match basis {
        Basis::Finished => ("완성", "mm finished"),
        Basis::Forming => ("성형", "mm forming"),
    };
    let mut written = Vec::with_capacity(objects.len());
    for (object, mesh) in objects.iter().zip(&meshes) {
        let stem = format!("{}-{label}-mm", file_name(&object.name));
        written.push(save_model(
            &folder,
            &stem,
            format,
            mesh,
            &object.name,
            note,
        )?);
    }
    Ok(written)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceSummary {
    name: String,
    count: u32,
    round: bool,
    width_mm: f64,
    height_mm: f64,
    thickness_mm: f64,
    note: Option<String>,
    /// 위에서 본 다각형. 둥근 조각이면 비어 있다.
    outline: Vec<[f64; 2]>,
}

impl From<Piece> for PieceSummary {
    fn from(piece: Piece) -> Self {
        let [width_mm, height_mm] = piece.outline.bounds().1;
        let (round, outline) = match piece.outline {
            Outline::Circle { .. } => (true, Vec::new()),
            Outline::Polygon(points) => (false, points),
        };
        Self {
            round,
            outline,
            name: piece.name,
            count: piece.count,
            width_mm,
            height_mm,
            thickness_mm: piece.thickness,
            note: piece.note,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TemplateFormat {
    Pdf,
    Svg,
}

fn object_and_clay(state: &AppState, id: &str) -> Result<(SceneObject, Clay)> {
    let document = state.document();
    let object = document.object(id).map_err(text)?.clone();
    Ok((object, document.project().clay.clone()))
}

fn template_info(app: &AppHandle, object: SceneObject, basis: Basis, clay: &Clay) -> TemplateInfo {
    TemplateInfo {
        author: settings::author(app),
        object: object.name,
        basis: match basis {
            Basis::Finished => "완성 크기 (수축 보정 없음)".into(),
            Basis::Forming => format!(
                "성형 크기 (수축률 {:.2}% 보정)",
                clay.total_shrinkage() * 100.0
            ),
        },
    }
}

fn unfold_by_id(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    basis: Basis,
    seam: SeamChoice,
) -> Result<(Vec<Piece>, TemplateInfo)> {
    let (object, clay) = object_and_clay(state, id)?;
    let pieces = unfold(&object.generator, basis, &clay, seam).map_err(text)?;
    Ok((pieces, template_info(app, object, basis, &clay)))
}

/// 재단할 조각 목록. 펼칠 수 없는 형상이면 이유를 오류로 돌려준다.
#[tauri::command(async)]
pub fn list_pieces(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    basis: Basis,
    seam: SeamChoice,
) -> Result<Vec<PieceSummary>> {
    let (pieces, _) = unfold_by_id(&app, &state, &id, basis, seam)?;
    Ok(pieces.into_iter().map(PieceSummary::from).collect())
}

/// 1:1 재단 템플릿을 저장하고 경로를 돌려준다. 취소하면 `None`.
#[tauri::command(async)]
pub fn export_template(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    basis: Basis,
    seam: SeamChoice,
    format: TemplateFormat,
    paper: Paper,
) -> Result<Option<PathBuf>> {
    let (pieces, info) = unfold_by_id(&app, &state, &id, basis, seam)?;
    let drawings = ceramic_io::piece_drawings(&pieces, &info);
    save_drawings(&app, &drawings, &info, "재단", basis, format, paper)
}

/// 물레 기물의 1:1 단면 도안과 형판을 저장하고 경로를 돌려준다. 취소하면 `None`.
///
/// 손잡이를 합치거나 조각한 기물이면 바탕이 된 물레 기물을 그린다.
#[tauri::command(async)]
pub fn export_section(
    app: AppHandle,
    state: State<AppState>,
    id: String,
    basis: Basis,
    format: TemplateFormat,
    paper: Paper,
) -> Result<Option<PathBuf>> {
    let (object, clay) = object_and_clay(&state, &id)?;
    let mut drawings = wheel_drawings(&object.generator, basis, &clay).map_err(text)?;
    let info = template_info(&app, object, basis, &clay);
    for drawing in &mut drawings {
        drawing.captions[0] = format!("{} - {}", info.object, drawing.captions[0]);
    }
    save_drawings(&app, &drawings, &info, "단면", basis, format, paper)
}

fn save_drawings(
    app: &AppHandle,
    drawings: &[Drawing],
    info: &TemplateInfo,
    kind: &str,
    basis: Basis,
    format: TemplateFormat,
    paper: Paper,
) -> Result<Option<PathBuf>> {
    let label = match basis {
        Basis::Finished => "완성",
        Basis::Forming => "성형",
    };
    let extension = match format {
        TemplateFormat::Pdf => "pdf",
        TemplateFormat::Svg => "svg",
    };
    let name = format!("{}-{kind}-{label}", file_name(&info.object));
    let Some(path) = dialogs::pick_template_path(app, &name, extension) else {
        return Ok(None);
    };
    match format {
        TemplateFormat::Pdf => ceramic_io::save_drawings_pdf(&path, drawings, info, paper),
        TemplateFormat::Svg => ceramic_io::save_drawings_svg(&path, drawings, info),
    }
    .map_err(text)?;
    Ok(Some(path))
}

#[derive(Serialize)]
pub struct MakingView {
    #[serde(flatten)]
    making: Making,
    pieces: Vec<PieceSummary>,
}

/// 작업 지시서에 적을 성형 치수와 유약을 입히는 넓이.
#[tauri::command(async)]
pub fn making(state: State<AppState>, id: String, seam: SeamChoice) -> Result<MakingView> {
    let (object, clay) = object_and_clay(&state, &id)?;
    let mut making = ceramic_application::making(&object, &clay, seam).map_err(text)?;
    let pieces = std::mem::take(&mut making.pieces);
    Ok(MakingView {
        making,
        pieces: pieces.into_iter().map(PieceSummary::from).collect(),
    })
}

/// 화면이 쓴 글에 단면을 더할 지시서 한 장.
#[derive(Deserialize)]
pub struct SheetRequest {
    id: String,
    sheet: Sheet,
}

fn with_sections(state: &AppState, requests: Vec<SheetRequest>) -> Result<Vec<Sheet>> {
    let draw = |SheetRequest { id, mut sheet }| {
        let (object, clay) = object_and_clay(state, &id)?;
        let section = small_section(&object, &clay, ceramic_io::SECTION_ROOM).map_err(text)?;
        if let Some(section) = section {
            let half = if section.halved {
                " · 왼쪽은 겉모습"
            } else {
                ""
            };
            let bare = if section.bare {
                " · 붙이는 것은 뺀 몸통"
            } else {
                ""
            };
            sheet.section_note = format!(
                "빚을 크기의 단면 (mm) · 축척 1:{}{half}{bare}",
                section.ratio
            );
            sheet.section = Some(section.drawing);
        }
        Ok(sheet)
    };
    requests.into_iter().map(draw).collect()
}

/// 저장할 지시서와 똑같은 미리보기. 장마다 SVG 하나.
#[tauri::command(async)]
pub fn worksheet_pages(state: State<AppState>, sheets: Vec<SheetRequest>) -> Result<Vec<String>> {
    ceramic_io::worksheet_pages(&with_sections(&state, sheets)?).map_err(text)
}

/// 작업 지시서를 PDF로 저장하고 경로를 돌려준다. 취소하면 `None`.
#[tauri::command(async)]
pub fn save_worksheet(
    app: AppHandle,
    state: State<AppState>,
    name: String,
    sheets: Vec<SheetRequest>,
) -> Result<Option<PathBuf>> {
    let sheets = with_sections(&state, sheets)?;
    let name = format!("{}-작업 지시서", file_name(&name));
    let Some(path) = dialogs::pick_worksheet_path(&app, &name) else {
        return Ok(None);
    };
    ceramic_io::save_worksheet(&path, &sheets).map_err(text)?;
    Ok(Some(path))
}

/// 파일 이름에 쓸 수 없는 문자를 바꾼다.
pub fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "이름 없음"
    } else {
        trimmed
    }
    .into()
}

/// 기존 파일을 덮어쓰지 않는 경로.
fn free_path(folder: &Path, stem: &str, extension: &str) -> PathBuf {
    let first = folder.join(format!("{stem}.{extension}"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| folder.join(format!("{stem} ({n}).{extension}")))
        .find(|path| !path.exists())
        .expect("빈 번호는 항상 있다")
}

/// 화면이 그린 PNG를 저장하고 경로를 돌려준다. 취소하면 `None`.
#[tauri::command(async)]
pub fn save_picture(
    app: AppHandle,
    state: State<AppState>,
    request: Request,
) -> Result<Option<PathBuf>> {
    let InvokeBody::Raw(png) = request.body() else {
        return Err("그림을 읽지 못했습니다".into());
    };
    let name = file_name(&state.document().project().name);
    let Some(path) = dialogs::pick_picture_path(&app, &name) else {
        return Ok(None);
    };
    ceramic_io::save_picture(&path, png).map_err(text)?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("../머그/컵: 1"), "_머그_컵_ 1");
        assert_eq!(file_name(" .. "), "이름 없음");
    }

    #[test]
    fn export_never_reuses_an_existing_path() {
        let dir = std::env::temp_dir().join(format!("ceramic-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let first = free_path(&dir, "컵", "stl");
        std::fs::write(&first, "").unwrap();
        assert_eq!(free_path(&dir, "컵", "stl"), dir.join("컵 (2).stl"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
