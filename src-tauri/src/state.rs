use crate::photo::Import;
use crate::sculpt::SculptSession;
use ceramic_application::Document;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// 창 하나가 프로젝트 하나를 편집한다.
#[derive(Default)]
pub struct AppState {
    document: Mutex<Document>,
    sculpt: Mutex<Option<SculptSession>>,
    import: Mutex<Import>,
}

impl AppState {
    /// 문서는 편집이 성공했을 때만 통째로 교체되므로 잠금이 오염되어도 내용은 유효하다.
    pub fn document(&self) -> MutexGuard<'_, Document> {
        self.document.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn import(&self) -> MutexGuard<'_, Import> {
        self.import.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 획을 처리하다 멈춘 세션은 믿을 수 없으므로 버리고 새로 시작한다.
    pub fn sculpt(&self) -> MutexGuard<'_, Option<SculptSession>> {
        self.sculpt.lock().unwrap_or_else(|poisoned| {
            self.sculpt.clear_poison();
            let mut slot = poisoned.into_inner();
            *slot = None;
            slot
        })
    }
}
