use crate::dialogs;
use crate::state::AppState;
use crate::transfer::encode_mesh;
use ceramic_application::{
    build_glazed, build_surface, export_mesh, unfold, wheel_drawings, Basis, CoilRowView, Document,
    DocumentView, Edit, Inspection, MoldOutput, MoldReport, MoldShape, SeamChoice, ShapeCheck,
    TrayView, WheelMeasure, WheelSection,
};
use ceramic_domain::{
    Clay, Firing, Generator, Glaze, Invalid, Material, Mold, SceneObject, Texture, Touch,
};
use ceramic_geometry::{Drawing, Outline, Piece, TriangleMesh};
use ceramic_io::{Paper, TemplateInfo};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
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
    let mut document = state.document();
    *document = Document::new();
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

fn template_info(object: SceneObject, basis: Basis, clay: &Clay) -> TemplateInfo {
    TemplateInfo {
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
    state: &AppState,
    id: &str,
    basis: Basis,
    seam: SeamChoice,
) -> Result<(Vec<Piece>, TemplateInfo)> {
    let (object, clay) = object_and_clay(state, id)?;
    let pieces = unfold(&object.generator, basis, &clay, seam).map_err(text)?;
    Ok((pieces, template_info(object, basis, &clay)))
}

/// 재단할 조각 목록. 펼칠 수 없는 형상이면 이유를 오류로 돌려준다.
#[tauri::command(async)]
pub fn list_pieces(
    state: State<AppState>,
    id: String,
    basis: Basis,
    seam: SeamChoice,
) -> Result<Vec<PieceSummary>> {
    let (pieces, _) = unfold_by_id(&state, &id, basis, seam)?;
    Ok(pieces
        .into_iter()
        .map(|piece| {
            let [width_mm, height_mm] = piece.outline.bounds().1;
            PieceSummary {
                round: matches!(piece.outline, Outline::Circle { .. }),
                name: piece.name,
                count: piece.count,
                width_mm,
                height_mm,
                thickness_mm: piece.thickness,
                note: piece.note,
            }
        })
        .collect())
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
    let (pieces, info) = unfold_by_id(&state, &id, basis, seam)?;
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
    let info = template_info(object, basis, &clay);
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

/// 파일 이름에 쓸 수 없는 문자를 바꾼다.
fn file_name(name: &str) -> String {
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

fn presets_path(app: &AppHandle, file: &str) -> Result<PathBuf> {
    Ok(app.path().app_data_dir().map_err(text)?.join(file))
}

const CLAYS: &str = "clay-presets.json";

#[tauri::command(async)]
pub fn list_clays(app: AppHandle) -> Result<Vec<Clay>> {
    ceramic_io::load_presets(&presets_path(&app, CLAYS)?).map_err(text)
}

/// 프리셋을 추가하거나 같은 ID를 갱신하고, ID가 채워진 값을 돌려준다.
#[tauri::command(async)]
pub fn save_clay(app: AppHandle, mut clay: Clay) -> Result<Clay> {
    clay.validate().map_err(text)?;
    let path = presets_path(&app, CLAYS)?;
    let mut clays: Vec<Clay> = ceramic_io::load_presets(&path).map_err(text)?;
    let id = clay
        .preset_id
        .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
        .clone();
    match clays.iter_mut().find(|c| c.preset_id.as_ref() == Some(&id)) {
        Some(existing) => *existing = clay.clone(),
        None => clays.push(clay.clone()),
    }
    ceramic_io::save_presets(&path, &clays).map_err(text)?;
    Ok(clay)
}

#[tauri::command(async)]
pub fn delete_clay(app: AppHandle, preset_id: String) -> Result<()> {
    let path = presets_path(&app, CLAYS)?;
    let mut clays: Vec<Clay> = ceramic_io::load_presets(&path).map_err(text)?;
    clays.retain(|c| c.preset_id.as_ref() != Some(&preset_id));
    ceramic_io::save_presets(&path, &clays).map_err(text)
}

/// 이름으로 구분하는 프리셋.
trait Named: Serialize + DeserializeOwned {
    const FILE: &str;
    fn name(&self) -> &str;
    fn check(&self) -> std::result::Result<(), Invalid>;
}

macro_rules! named {
    ($kind:ty, $file:literal) => {
        impl Named for $kind {
            const FILE: &str = $file;
            fn name(&self) -> &str {
                &self.name
            }
            fn check(&self) -> std::result::Result<(), Invalid> {
                self.validate()
            }
        }
    };
}
named!(Glaze, "glaze-presets.json");
named!(Material, "material-presets.json");
named!(Firing, "firing-presets.json");

fn list_named<T: Named>(app: &AppHandle) -> Result<Vec<T>> {
    ceramic_io::load_presets(&presets_path(app, T::FILE)?).map_err(text)
}

/// 이름이 같은 것이 있으면 바꾸고, 없으면 더한다. 바뀐 목록을 돌려준다.
fn save_named<T: Named>(app: &AppHandle, item: T) -> Result<Vec<T>> {
    item.check().map_err(text)?;
    let mut all = list_named::<T>(app)?;
    match all.iter_mut().find(|old| old.name() == item.name()) {
        Some(old) => *old = item,
        None => all.push(item),
    }
    ceramic_io::save_presets(&presets_path(app, T::FILE)?, &all).map_err(text)?;
    Ok(all)
}

fn delete_named<T: Named>(app: &AppHandle, name: &str) -> Result<Vec<T>> {
    let mut all = list_named::<T>(app)?;
    all.retain(|item| item.name() != name);
    ceramic_io::save_presets(&presets_path(app, T::FILE)?, &all).map_err(text)?;
    Ok(all)
}

#[tauri::command(async)]
pub fn list_glazes(app: AppHandle) -> Result<Vec<Glaze>> {
    list_named(&app)
}

#[tauri::command(async)]
pub fn save_glaze(app: AppHandle, glaze: Glaze) -> Result<Vec<Glaze>> {
    save_named(&app, glaze)
}

#[tauri::command(async)]
pub fn delete_glaze(app: AppHandle, name: String) -> Result<Vec<Glaze>> {
    delete_named(&app, &name)
}

#[tauri::command(async)]
pub fn list_materials(app: AppHandle) -> Result<Vec<Material>> {
    list_named(&app)
}

#[tauri::command(async)]
pub fn save_material(app: AppHandle, material: Material) -> Result<Vec<Material>> {
    save_named(&app, material)
}

#[tauri::command(async)]
pub fn delete_material(app: AppHandle, name: String) -> Result<Vec<Material>> {
    delete_named(&app, &name)
}

#[tauri::command(async)]
pub fn list_firings(app: AppHandle) -> Result<Vec<Firing>> {
    list_named(&app)
}

#[tauri::command(async)]
pub fn save_firing(app: AppHandle, firing: Firing) -> Result<Vec<Firing>> {
    save_named(&app, firing)
}

#[tauri::command(async)]
pub fn delete_firing(app: AppHandle, name: String) -> Result<Vec<Firing>> {
    delete_named(&app, &name)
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
