//! 저장해 두고 여러 작품에 쓰는 점토, 유약, 원료, 가마. 앱 데이터 폴더에 종류마다 파일 하나씩 둔다.

use crate::commands::{text, Result};
use crate::settings;
use ceramic_domain::{Clay, Firing, Glaze, Invalid, Material};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub trait Named: Serialize + DeserializeOwned + Clone + PartialEq {
    const FILE: &str;
    fn name(&self) -> &str;
    fn set_name(&mut self, name: String);
    fn check(&self) -> std::result::Result<(), Invalid>;
    /// 이름까지 내용이 같은지
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

macro_rules! named {
    ($kind:ty, $file:literal $(, $extra:item)?) => {
        impl Named for $kind {
            const FILE: &str = $file;
            fn name(&self) -> &str {
                &self.name
            }
            fn set_name(&mut self, name: String) {
                self.name = name;
            }
            fn check(&self) -> std::result::Result<(), Invalid> {
                self.validate()
            }
            $($extra)?
        }
    };
}
named!(Glaze, "glaze-presets.json");
named!(Material, "material-presets.json");
named!(Firing, "firing-presets.json");
named!(
    Clay,
    "clay-presets.json",
    fn same(&self, other: &Self) -> bool {
        let plain = |clay: &Clay| Clay {
            preset_id: None,
            ..clay.clone()
        };
        plain(self) == plain(other)
    }
);

pub fn data_path(app: &AppHandle, file: &str) -> Result<PathBuf> {
    Ok(app.path().app_data_dir().map_err(text)?.join(file))
}

pub fn load<T: Named>(app: &AppHandle) -> Result<Vec<T>> {
    ceramic_io::load_presets(&data_path(app, T::FILE)?).map_err(text)
}

pub fn store<T: Named>(app: &AppHandle, all: &[T]) -> Result<()> {
    ceramic_io::save_json(&data_path(app, T::FILE)?, all).map_err(text)
}

/// 이름이 같은 것이 있으면 바꾸고, 없으면 더한다. 바뀐 목록을 돌려준다.
fn save_named<T: Named>(app: &AppHandle, item: T) -> Result<Vec<T>> {
    item.check().map_err(text)?;
    let mut all = load::<T>(app)?;
    match all.iter_mut().find(|old| old.name() == item.name()) {
        Some(old) => *old = item,
        None => all.push(item),
    }
    store(app, &all)?;
    Ok(all)
}

fn delete_named<T: Named>(app: &AppHandle, name: &str) -> Result<Vec<T>> {
    let mut all = load::<T>(app)?;
    all.retain(|item| item.name() != name);
    store(app, &all)?;
    Ok(all)
}

fn renamed<T: Named>(mut all: Vec<T>, name: &str, to: String) -> Result<Vec<T>> {
    if all.iter().any(|item| item.name() == to) {
        return Err(format!("이미 있는 이름입니다: {to}"));
    }
    let item = all
        .iter_mut()
        .find(|item| item.name() == name)
        .ok_or("없는 항목입니다")?;
    item.set_name(to);
    item.check().map_err(text)?;
    Ok(all)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shelf {
    Glaze,
    Material,
    Firing,
}

/// 이미 있는 이름으로는 바꾸지 않는다. 점토는 ID로 구분하므로 `save_clay`로 바꾼다.
#[tauri::command(async)]
pub fn rename_item(app: AppHandle, shelf: Shelf, name: String, to: String) -> Result<()> {
    match shelf {
        Shelf::Glaze => store(&app, &renamed(load::<Glaze>(&app)?, &name, to)?),
        Shelf::Material => store(&app, &renamed(load::<Material>(&app)?, &name, to)?),
        Shelf::Firing => {
            store(&app, &renamed(load::<Firing>(&app)?, &name, to.clone())?)?;
            settings::firing_renamed(&app, &name, to)
        }
    }
}

#[tauri::command(async)]
pub fn list_clays(app: AppHandle) -> Result<Vec<Clay>> {
    load(&app)
}

/// 프리셋을 추가하거나 같은 ID를 갱신하고, ID가 채워진 값을 돌려준다.
#[tauri::command(async)]
pub fn save_clay(app: AppHandle, mut clay: Clay) -> Result<Clay> {
    clay.validate().map_err(text)?;
    let mut clays: Vec<Clay> = load(&app)?;
    let id = clay
        .preset_id
        .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
        .clone();
    match clays.iter_mut().find(|c| c.preset_id.as_ref() == Some(&id)) {
        Some(existing) => *existing = clay.clone(),
        None => clays.push(clay.clone()),
    }
    store(&app, &clays)?;
    Ok(clay)
}

#[tauri::command(async)]
pub fn delete_clay(app: AppHandle, preset_id: String) -> Result<()> {
    let mut clays: Vec<Clay> = load(&app)?;
    clays.retain(|c| c.preset_id.as_ref() != Some(&preset_id));
    store(&app, &clays)
}

#[tauri::command(async)]
pub fn list_glazes(app: AppHandle) -> Result<Vec<Glaze>> {
    load(&app)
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
    load(&app)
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
    load(&app)
}

#[tauri::command(async)]
pub fn save_firing(app: AppHandle, firing: Firing) -> Result<Vec<Firing>> {
    save_named(&app, firing)
}

#[tauri::command(async)]
pub fn delete_firing(app: AppHandle, name: String) -> Result<Vec<Firing>> {
    delete_named(&app, &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firing(name: &str) -> Firing {
        Firing {
            name: name.into(),
            ..Firing::example()
        }
    }

    #[test]
    fn renaming_never_replaces_another_item() {
        let all = vec![firing("전기 가마"), firing("가스 가마")];
        assert!(renamed(all.clone(), "전기 가마", "가스 가마".into()).is_err());
        assert!(renamed(all.clone(), "전기 가마", " ".into()).is_err());
        let next = renamed(all, "전기 가마", "큰 가마".into()).unwrap();
        assert_eq!(next, [firing("큰 가마"), firing("가스 가마")]);
    }
}
