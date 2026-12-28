//! 저장하지 않은 작업을 복구 파일에 남긴다. 원본 파일은 건드리지 않는다.
//!
//! 실행할 때마다 `<ID>.ceramic`과 `<ID>.lock`을 쓴다. 잠금은 앱이 살아 있는 동안 쥐고 있고,
//! 앱이 갑자기 꺼지면 운영체제가 푼다. 그래서 잠기지 않은 복구 파일이 남은 작업이다.

use crate::commands::{may_discard, text, Result};
use crate::state::AppState;
use ceramic_application::{Document, DocumentView};
use ceramic_domain::Project;
use ceramic_io::{load_project, load_recovery, save_recovery, PROJECT_EXTENSION};
use serde::Serialize;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

/// 편집을 멈추지 않아도 이 간격으로 남긴다.
const EVERY: Duration = Duration::from_secs(3);

pub struct Autosave {
    folder: PathBuf,
    id: Uuid,
    _lock: File,
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    /// 복구 파일에 담긴 내용. 파일이 없으면 `None`.
    written: Option<Project>,
    /// 사용자가 버리기로 한 뒤에는 더 쓰지 않는다.
    closed: bool,
}

/// 갑자기 꺼져서 남은 작업.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    id: Uuid,
    name: String,
    objects: usize,
    original: Option<PathBuf>,
    /// 1970년부터의 밀리초
    saved_at: u64,
}

impl Autosave {
    fn start(folder: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        let id = Uuid::new_v4();
        let lock = File::create(folder.join(format!("{id}.lock")))?;
        lock.try_lock()?;
        Ok(Self {
            folder,
            id,
            _lock: lock,
            slot: Mutex::default(),
        })
    }

    fn file(&self, id: Uuid) -> PathBuf {
        self.folder.join(format!("{id}.{PROJECT_EXTENSION}"))
    }

    /// 쓰다 멈췄다면 무엇이 남았는지 모르므로 다음 차례에 다시 쓰게 한다.
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|poisoned| {
            self.slot.clear_poison();
            let mut slot = PoisonError::into_inner(poisoned);
            slot.written = None;
            slot
        })
    }

    /// 저장하지 않은 변경이 있으면 남기고, 없으면 복구 파일을 치운다.
    fn update(&self, state: &AppState) -> Result<()> {
        let mut slot = self.slot();
        if slot.closed {
            return Ok(());
        }
        let snapshot = {
            let document = state.document();
            if !document.is_dirty() {
                None
            } else if slot.written.as_ref() == Some(document.project()) {
                return Ok(());
            } else {
                Some((document.project().clone(), document.path().cloned()))
            }
        };
        match snapshot {
            Some((project, original)) => {
                save_recovery(&self.file(self.id), &project, original.as_deref()).map_err(text)?;
                slot.written = Some(project);
            }
            None if slot.written.is_some() => {
                remove(&self.file(self.id)).map_err(text)?;
                slot.written = None;
            }
            None => {}
        }
        Ok(())
    }

    /// 사용자가 저장하지 않고 끝내기로 했다.
    pub fn discard(&self) {
        let mut slot = self.slot();
        slot.closed = true;
        let _ = remove(&self.file(self.id));
    }

    /// 다른 창이 쓰고 있지 않은 복구 파일인지.
    fn abandoned(&self, id: Uuid) -> bool {
        id != self.id
            && match File::open(self.folder.join(format!("{id}.lock"))) {
                Ok(lock) => lock.try_lock().is_ok(),
                Err(e) => e.kind() == io::ErrorKind::NotFound,
            }
    }

    /// 최근 것부터. 작업 없이 남은 잠금 파일은 이때 치운다.
    fn leftovers(&self) -> io::Result<Vec<Leftover>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            let id = path.file_stem().and_then(|stem| stem.to_str());
            let Some(id) = id.and_then(|stem| Uuid::parse_str(stem).ok()) else {
                continue;
            };
            if !self.abandoned(id) {
                continue;
            }
            if path.extension().is_some_and(|kind| kind == "lock") {
                if !self.file(id).exists() {
                    remove(&path)?;
                }
                continue;
            }
            // 읽지 못하는 파일은 보여 주지 않되 지우지도 않는다.
            match load_recovery(&path) {
                Ok((project, original)) => found.push(Leftover {
                    id,
                    name: project.name,
                    objects: project.objects.len(),
                    original,
                    saved_at: modified(&path)?
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |since| since.as_millis() as u64),
                }),
                Err(e) => eprintln!("복구 파일을 읽지 못함 {}: {e}", path.display()),
            }
        }
        found.sort_by_key(|one| std::cmp::Reverse(one.saved_at));
        Ok(found)
    }

    /// 남은 작업을 이 창의 작업으로 넘겨받는다.
    fn adopt(&self, id: Uuid, state: &AppState) -> Result<DocumentView> {
        if !self.abandoned(id) {
            return Err("다른 창에서 쓰고 있는 작업입니다".into());
        }
        let path = self.file(id);
        let (project, original) = load_recovery(&path).map_err(text)?;
        let recovered = Document::recover(
            project.clone(),
            original.and_then(|original| untouched(original, &path)),
        )
        .map_err(text)?;
        let mut slot = self.slot();
        fs::rename(&path, self.file(self.id)).map_err(text)?;
        slot.written = Some(project);
        let mut document = state.document();
        *document = recovered;
        Ok(document.view())
    }

    fn forget(&self, id: Uuid) -> Result<()> {
        if !self.abandoned(id) {
            return Err("다른 창에서 쓰고 있는 작업입니다".into());
        }
        remove(&self.file(id)).map_err(text)
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn modified(path: &Path) -> io::Result<SystemTime> {
    fs::metadata(path)?.modified()
}

/// 자동 저장한 뒤로 바뀌지 않은 원본. 바뀌었으면 덮어쓰지 않도록 새로 저장할 곳을 고르게 한다.
fn untouched(original: PathBuf, recovery: &Path) -> Option<(Project, PathBuf)> {
    if modified(&original).ok()? > modified(recovery).ok()? {
        return None;
    }
    Some((load_project(&original).ok()?, original))
}

/// 켜지 못한 까닭은 화면이 남은 작업을 물을 때 알린다.
pub struct Keeper(std::result::Result<Autosave, String>);

impl Keeper {
    fn get(&self) -> Result<&Autosave> {
        self.0
            .as_ref()
            .map_err(|e| format!("자동 저장을 켜지 못했습니다: {e}"))
    }

    pub fn discard(&self) {
        if let Ok(autosave) = &self.0 {
            autosave.discard();
        }
    }
}

pub fn install(app: &AppHandle) {
    let started = app
        .path()
        .app_data_dir()
        .map_err(text)
        .and_then(|data| Autosave::start(data.join("recovery")).map_err(text));
    app.manage(Keeper(started));
    let app = app.clone();
    std::thread::spawn(move || {
        let mut failing = false;
        loop {
            let start = Instant::now();
            let result = update_now(&app);
            // 같은 까닭으로 거듭 알리지 않는다.
            if let (Err(e), false) = (&result, failing) {
                let _ = app.emit("autosave-failed", e);
            }
            failing = result.is_err();
            // 큰 조각 메시를 쓰느라 오래 걸리면 그만큼 드물게 쓴다.
            std::thread::sleep(EVERY.max(start.elapsed() * 10));
        }
    });
}

/// 앱을 끝내기 직전에도 부른다.
pub fn update_now(app: &AppHandle) -> Result<()> {
    match &app.state::<Keeper>().0 {
        Ok(autosave) => autosave.update(&app.state::<AppState>()),
        Err(_) => Ok(()),
    }
}

#[tauri::command(async)]
pub fn list_leftovers(keeper: State<Keeper>) -> Result<Vec<Leftover>> {
    keeper.get()?.leftovers().map_err(text)
}

/// 취소하면 `None`.
#[tauri::command(async)]
pub fn recover_leftover(
    app: AppHandle,
    state: State<AppState>,
    keeper: State<Keeper>,
    id: Uuid,
) -> Result<Option<DocumentView>> {
    if !may_discard(&app, &state) {
        return Ok(None);
    }
    keeper.get()?.adopt(id, &state).map(Some)
}

#[tauri::command(async)]
pub fn delete_leftover(keeper: State<Keeper>, id: Uuid) -> Result<()> {
    keeper.get()?.forget(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceramic_application::Edit;

    fn rename(state: &AppState, name: &str) {
        let mut document = state.document();
        let revision = document.view().revision;
        document
            .apply(revision, Edit::RenameProject { name: name.into() })
            .unwrap();
    }

    /// 앱이 갑자기 꺼진 것처럼 잠금만 풀고 남은 파일은 둔다.
    fn crash(autosave: Autosave) -> Uuid {
        autosave.id
    }

    #[test]
    fn unsaved_work_survives_a_crash_and_returns_to_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("컵.ceramic");
        let state = AppState::default();
        let saved = state.document().project().clone();
        ceramic_io::save_project(&original, &saved).unwrap();
        state.document().mark_saved(saved, original.clone());
        rename(&state, "고친 컵");

        let folder = dir.path().join("recovery");
        let first = Autosave::start(folder.clone()).unwrap();
        first.update(&state).unwrap();
        let second = Autosave::start(folder.clone()).unwrap();
        // 살아 있는 창의 작업은 남은 작업이 아니다.
        assert!(second.leftovers().unwrap().is_empty());
        assert!(second.forget(first.id).is_err());

        let id = crash(first);
        let found = second.leftovers().unwrap();
        assert_eq!((found[0].id, found[0].name.as_str()), (id, "고친 컵"));
        let fresh = AppState::default();
        let view = second.adopt(id, &fresh).unwrap();
        assert_eq!(view.path, Some(original.clone()));
        assert!(view.dirty);
        assert_eq!(view.project, *state.document().project());

        // 넘겨받은 창이 다시 꺼져도 남아 있다.
        crash(second);
        let third = Autosave::start(folder).unwrap();
        assert_eq!(third.leftovers().unwrap().len(), 1);
        assert_eq!(load_project(&original).unwrap().name, "새 프로젝트");
    }

    #[test]
    fn saving_or_discarding_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::default();
        let autosave = Autosave::start(dir.path().into()).unwrap();
        autosave.update(&state).unwrap();
        assert!(!autosave.file(autosave.id).exists());

        rename(&state, "그릇");
        autosave.update(&state).unwrap();
        assert!(autosave.file(autosave.id).exists());
        let project = state.document().project().clone();
        state.document().mark_saved(project, "그릇.ceramic".into());
        autosave.update(&state).unwrap();
        assert!(!autosave.file(autosave.id).exists());

        rename(&state, "접시");
        autosave.update(&state).unwrap();
        autosave.discard();
        autosave.update(&state).unwrap();
        assert!(!autosave.file(autosave.id).exists());

        let lock = dir.path().join(format!("{}.lock", crash(autosave)));
        let next = Autosave::start(dir.path().into()).unwrap();
        assert!(next.leftovers().unwrap().is_empty());
        assert!(!lock.exists());
    }

    #[test]
    fn a_newer_original_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("컵.ceramic");
        let state = AppState::default();
        rename(&state, "고친 컵");
        let project = state.document().project().clone();
        let recovery = dir.path().join(format!("{}.ceramic", Uuid::new_v4()));
        save_recovery(&recovery, &project, Some(&original)).unwrap();
        ceramic_io::save_project(&original, &project).unwrap();
        let later = SystemTime::now() + Duration::from_secs(60);
        let file = File::options().write(true).open(&original).unwrap();
        file.set_modified(later).unwrap();

        let autosave = Autosave::start(dir.path().into()).unwrap();
        let found = autosave.leftovers().unwrap();
        assert_eq!(found[0].original, Some(original));
        let view = autosave.adopt(found[0].id, &state).unwrap();
        assert_eq!((view.path, view.dirty), (None, true));
    }
}
