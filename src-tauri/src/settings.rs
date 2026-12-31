//! 작품이 아니라 작업자에게 딸린 설정.

use crate::commands::{text, Result};
use crate::shelf::{data_path, load};
use crate::state::AppState;
use ceramic_application::Document;
use ceramic_domain::{Clay, Firing};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const FILE: &str = "settings.json";
/// 도안 한쪽에 한 줄로 들어가는 길이
const MAX_AUTHOR_CHARS: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub author: String,
    /// 새 작품의 흙과 가마. 없으면 예시 값에서 시작한다.
    pub clay: Option<Clay>,
    pub firing: Option<Firing>,
}

impl Settings {
    pub fn check(&self) -> Result<()> {
        if self.author.chars().count() > MAX_AUTHOR_CHARS {
            return Err(format!(
                "작가 이름은 {MAX_AUTHOR_CHARS}자까지 쓸 수 있습니다"
            ));
        }
        self.clay
            .as_ref()
            .map_or(Ok(()), Clay::validate)
            .map_err(text)?;
        self.firing
            .as_ref()
            .map_or(Ok(()), Firing::validate)
            .map_err(text)
    }

    /// 고른 뒤에 저장한 점토나 가마를 고쳤으면 고친 값을 쓴다.
    fn refresh(&mut self, clays: &[Clay], firings: &[Firing]) {
        if let Some(clay) = &mut self.clay {
            let saved = clays
                .iter()
                .find(|c| c.preset_id.is_some() && c.preset_id == clay.preset_id);
            if let Some(saved) = saved {
                *clay = saved.clone();
            }
        }
        if let Some(firing) = &mut self.firing {
            if let Some(saved) = firings.iter().find(|f| f.name == firing.name) {
                *firing = saved.clone();
            }
        }
    }
}

pub fn read(app: &AppHandle) -> Result<Settings> {
    let path = data_path(app, FILE)?;
    if !path.exists() {
        return Ok(Settings::default());
    }
    let mut settings: Settings = ceramic_io::load_json(&path).map_err(text)?;
    settings.check()?;
    // 보관함을 읽지 못하면 고를 때의 값을 그대로 쓴다.
    settings.refresh(
        &load(app).unwrap_or_default(),
        &load(app).unwrap_or_default(),
    );
    Ok(settings)
}

pub fn write(app: &AppHandle, settings: &Settings) -> Result<()> {
    settings.check()?;
    ceramic_io::save_json(&data_path(app, FILE)?, settings).map_err(text)
}

/// 설정을 읽지 못해도 작업은 할 수 있어야 하므로 예시 값으로 시작한다.
fn usable(app: &AppHandle) -> Settings {
    read(app).unwrap_or_else(|e| {
        eprintln!("설정을 읽지 못했습니다: {e}");
        Settings::default()
    })
}

/// 새 작품의 흙과 가마
pub fn starting(app: &AppHandle) -> (Clay, Firing) {
    let Settings { clay, firing, .. } = usable(app);
    (
        clay.unwrap_or_else(Clay::example),
        firing.unwrap_or_else(Firing::example),
    )
}

pub fn author(app: &AppHandle) -> String {
    usable(app).author
}

/// 아직 손대지 않은 새 프로젝트에 정해 둔 흙과 가마를 넣는다.
pub fn begin(app: &AppHandle) {
    let (clay, firing) = starting(app);
    let state = app.state::<AppState>();
    let mut document = state.document();
    if document.is_blank() {
        *document = Document::start(clay, firing);
    }
}

pub fn firing_renamed(app: &AppHandle, name: &str, to: String) -> Result<()> {
    let mut settings = read(app)?;
    match &mut settings.firing {
        Some(firing) if firing.name == name => firing.name = to,
        _ => return Ok(()),
    }
    write(app, &settings)
}

#[tauri::command(async)]
pub fn get_settings(app: AppHandle) -> Result<Settings> {
    read(&app)
}

/// 새 작품의 값이 바뀌었고 지금 작품이 비어 있으면 바로 새 값으로 시작한다.
#[tauri::command(async)]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<()> {
    write(&app, &settings)?;
    begin(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_follows_its_preset_and_outlives_it() {
        let saved = Clay {
            preset_id: Some("a".into()),
            ..Clay::example()
        };
        let fixed = Clay {
            drying_rate: 0.06,
            ..saved.clone()
        };
        let mut settings = Settings {
            clay: Some(saved.clone()),
            ..Settings::default()
        };
        settings.refresh(std::slice::from_ref(&fixed), &[]);
        assert_eq!(settings.clay, Some(fixed.clone()));
        settings.refresh(&[], &[]);
        assert_eq!(settings.clay, Some(fixed), "프리셋을 지워도 값은 남는다");

        // 프리셋에서 고르지 않은 값은 ID가 없는 프리셋과 섞이지 않는다.
        settings.clay = Some(Clay::example());
        let nameless = Clay {
            preset_id: None,
            ..saved
        };
        settings.refresh(
            &[Clay {
                firing_rate: 0.1,
                ..nameless
            }],
            &[],
        );
        assert_eq!(settings.clay, Some(Clay::example()));
    }

    #[test]
    fn older_or_partial_files_open_with_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"author":"가"}"#).unwrap();
        assert_eq!(settings.author, "가");
        assert_eq!(settings.clay, None);
    }
}
