//! 앱에 담아 둔 완성 예제. 파일은 보통 프로젝트와 같은 형식이다.

use crate::commands::{may_discard, text, Result};
use crate::state::AppState;
use ceramic_application::{Document, DocumentView};
use tauri::{AppHandle, State};

const EXAMPLES: [(&str, &str); 6] = [
    ("mug", include_str!("../examples/mug.ceramic")),
    ("teapot", include_str!("../examples/teapot.ceramic")),
    ("coil", include_str!("../examples/coil.ceramic")),
    ("plate", include_str!("../examples/plate.ceramic")),
    ("bowl", include_str!("../examples/bowl.ceramic")),
    ("cast", include_str!("../examples/cast.ceramic")),
];

fn example(id: &str) -> Result<Document> {
    let (_, json) = EXAMPLES
        .iter()
        .find(|(name, _)| *name == id)
        .ok_or("없는 예제입니다")?;
    let project = ceramic_io::parse_project(json.as_bytes()).map_err(text)?;
    Document::from_example(project).map_err(text)
}

/// 예제를 새 프로젝트로 연다. 취소하면 `None`.
#[tauri::command(async)]
pub fn open_example(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<Option<DocumentView>> {
    let opened = example(&id)?;
    if !may_discard(&app, &state) {
        return Ok(None);
    }
    let mut document = state.document();
    *document = opened;
    Ok(Some(document.view()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_application::{build_glazed, export_mesh, mold_report, Basis};

    #[test]
    fn every_example_opens_clean_and_can_be_made() {
        for (id, _) in EXAMPLES {
            let document = example(id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(
                !document.is_dirty() && document.path().is_none(),
                "{id}: 열자마자 저장을 묻지 않아야 한다"
            );
            let project = document.project();
            for object in &project.objects {
                let what = format!("{id}의 {}", object.name);
                build_glazed(&object.generator, &object.textures, object.touch.as_ref())
                    .unwrap_or_else(|e| panic!("{what}: {e}"));
                if let Some(mold) = &object.mold {
                    mold_report(&object.generator, mold, &project.clay, 220.0)
                        .unwrap_or_else(|e| panic!("{what}: {e}"));
                }
                export_mesh(object, Basis::Forming, &project.clay)
                    .unwrap_or_else(|e| panic!("{what}: {e}"));
            }
        }
    }

    #[test]
    fn an_example_opened_twice_is_two_projects() {
        let id = || example("mug").unwrap().project().project_id.clone();
        assert_ne!(
            id(),
            id(),
            "대화 기록이 프로젝트 ID를 따라가므로 섞이면 안 된다"
        );
    }
}
