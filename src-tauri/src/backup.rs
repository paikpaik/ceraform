//! 설정과 보관함을 파일 하나로 옮긴다. 되돌릴 때는 지금 있는 것을 지우거나 덮어쓰지 않는다.

use crate::commands::{file_name, text, Result};
use crate::dialogs;
use crate::settings::{self, Settings};
use crate::shelf::{load, store, Named};
use ceramic_domain::{Clay, Firing, Glaze, Material};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use tauri::AppHandle;
use uuid::Uuid;

const FORMAT: &str = "ceraform-backup";
const VERSION: u32 = 1;

/// 내용을 읽기 전에 백업 파일이 맞는지부터 본다.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    format: String,
    version: u32,
    settings: Settings,
    clays: Vec<Clay>,
    glazes: Vec<Glaze>,
    materials: Vec<Material>,
    firings: Vec<Firing>,
}

/// 되돌린 결과
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Restored {
    added: usize,
    /// 이름이 같고 내용이 달라 이름을 바꿔 더한 것. `added`에 들어 있다.
    renamed: Vec<String>,
    /// 이미 똑같이 있던 것
    same: usize,
}

fn check<T: Named>(items: &[T]) -> Result<()> {
    items
        .iter()
        .try_for_each(|item| item.check().map_err(|e| format!("'{}': {e}", item.name())))
}

/// 같은 이름에 다른 내용이면 둘 다 남긴다. 같은 백업을 여러 번 되돌려도 늘어나지 않는다.
fn merge<T: Named>(mine: &mut Vec<T>, incoming: Vec<T>, tally: &mut Restored) {
    for mut item in incoming {
        let original = item.name().to_string();
        let mut count = 1;
        let fresh = loop {
            if mine.iter().any(|old| old.same(&item)) {
                break false;
            }
            if mine.iter().all(|old| old.name() != item.name()) {
                break true;
            }
            count += 1;
            let mark = format!(" ({count})");
            // 이름은 100자까지다.
            let kept: String = original.chars().take(100 - mark.len()).collect();
            item.set_name(kept + &mark);
        };
        if !fresh {
            tally.same += 1;
            continue;
        }
        if count > 1 {
            tally.renamed.push(item.name().to_string());
        }
        tally.added += 1;
        mine.push(item);
    }
}

/// 한 ID는 점토 하나만 가리켜야 한다. 먼저 있던 것이 ID를 지킨다.
fn separate_ids(clays: &mut [Clay]) {
    let mut seen = HashSet::new();
    for clay in clays {
        if let Some(id) = &clay.preset_id {
            if !seen.insert(id.clone()) {
                clay.preset_id = None;
            }
        }
        clay.preset_id
            .get_or_insert_with(|| Uuid::new_v4().to_string());
    }
}

/// `day`는 파일 이름에 적는 날짜. 취소하면 `None`.
#[tauri::command(async)]
pub fn save_backup(app: AppHandle, day: String) -> Result<Option<PathBuf>> {
    let backup = Backup {
        format: FORMAT.into(),
        version: VERSION,
        settings: settings::read(&app)?,
        clays: load(&app)?,
        glazes: load(&app)?,
        materials: load(&app)?,
        firings: load(&app)?,
    };
    let name = file_name(&format!("Ceraform 백업 {day}"));
    let Some(path) = dialogs::pick_backup_path(&app, &name) else {
        return Ok(None);
    };
    ceramic_io::save_json(&path, &backup).map_err(text)?;
    Ok(Some(path))
}

/// 취소하면 `None`. 하나라도 읽을 수 없으면 아무것도 바꾸지 않는다.
#[tauri::command(async)]
pub fn restore_backup(app: AppHandle) -> Result<Option<Restored>> {
    let Some(path) = dialogs::pick_backup(&app) else {
        return Ok(None);
    };
    let header: Header =
        ceramic_io::load_json(&path).map_err(|_| "Ceraform 백업 파일이 아닙니다")?;
    if header.format != FORMAT {
        return Err("Ceraform 백업 파일이 아닙니다".into());
    }
    if header.version > VERSION {
        return Err("더 새로운 Ceraform에서 만든 백업입니다. 앱을 새 버전으로 바꿔 주세요".into());
    }
    let backup: Backup = ceramic_io::load_json(&path).map_err(text)?;
    backup.settings.check()?;
    check(&backup.clays)?;
    check(&backup.glazes)?;
    check(&backup.materials)?;
    check(&backup.firings)?;

    let mut mine = settings::read(&app)?;
    let mut clays = load(&app)?;
    let mut glazes = load(&app)?;
    let mut materials = load(&app)?;
    let mut firings = load(&app)?;
    let mut tally = Restored::default();
    merge(&mut clays, backup.clays, &mut tally);
    merge(&mut glazes, backup.glazes, &mut tally);
    merge(&mut materials, backup.materials, &mut tally);
    merge(&mut firings, backup.firings, &mut tally);
    separate_ids(&mut clays);
    store(&app, &clays)?;
    store(&app, &glazes)?;
    store(&app, &materials)?;
    store(&app, &firings)?;

    // 정해 둔 것이 있으면 그대로 두고 빈 것만 채운다.
    if mine.author.is_empty() {
        mine.author = backup.settings.author;
    }
    mine.clay = mine.clay.or(backup.settings.clay);
    mine.firing = mine.firing.or(backup.settings.firing);
    settings::write(&app, &mine)?;
    settings::begin(&app);
    Ok(Some(tally))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clay(id: &str, name: &str, drying_rate: f64) -> Clay {
        Clay {
            preset_id: Some(id.into()),
            name: name.into(),
            drying_rate,
            ..Clay::example()
        }
    }

    #[test]
    fn restoring_keeps_both_and_never_piles_up() {
        let mut mine = vec![clay("a", "백자", 0.05), clay("b", "분청", 0.06)];
        let backup = vec![
            clay("a", "백자", 0.07),
            clay("c", "분청", 0.06),
            clay("d", "옹기", 0.08),
        ];
        let mut tally = Restored::default();
        merge(&mut mine, backup.clone(), &mut tally);
        separate_ids(&mut mine);
        assert_eq!((tally.added, tally.same), (2, 1));
        assert_eq!(tally.renamed, ["백자 (2)"]);
        assert_eq!(mine[0], clay("a", "백자", 0.05), "있던 것은 그대로다");
        let ids: HashSet<_> = mine.iter().map(|c| c.preset_id.clone()).collect();
        assert_eq!(ids.len(), 4);

        let before = mine.clone();
        let mut again = Restored::default();
        merge(&mut mine, backup, &mut again);
        assert_eq!(mine, before);
        assert_eq!((again.added, again.same), (0, 3));
    }

    #[test]
    fn a_long_name_still_fits_after_renaming() {
        let long = "가".repeat(100);
        let mut mine = vec![clay("a", &long, 0.05)];
        merge(
            &mut mine,
            vec![clay("b", &long, 0.07)],
            &mut Restored::default(),
        );
        check(&mine).unwrap();
        assert_eq!(mine.len(), 2);
    }
}
