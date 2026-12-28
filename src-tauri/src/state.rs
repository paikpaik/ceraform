use ceramic_application::Document;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// 창 하나가 프로젝트 하나를 편집한다.
#[derive(Default)]
pub struct AppState {
    document: Mutex<Document>,
}

impl AppState {
    /// 문서는 편집이 성공했을 때만 통째로 교체되므로 잠금이 오염되어도 내용은 유효하다.
    pub fn document(&self) -> MutexGuard<'_, Document> {
        self.document.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
