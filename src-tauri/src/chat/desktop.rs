//! Claude에 Ceraform을 등록하는 방법 안내와, Claude Desktop 설정에 한 항목 더하기.

use crate::commands::{text, Result};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const NAME: &str = "ceraform";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// 터미널에서 Claude Code에 등록하는 명령
    command: String,
    /// Claude Desktop이 깔려 있지 않으면 `None`.
    desktop_connected: Option<bool>,
}

pub(super) fn executable() -> Result<String> {
    let path = std::env::current_exe().map_err(text)?;
    path.into_os_string()
        .into_string()
        .map_err(|_| "앱이 있는 폴더 이름을 읽지 못했습니다".into())
}

fn config_path() -> Option<PathBuf> {
    let folder = dirs::config_dir()?.join("Claude");
    folder
        .is_dir()
        .then(|| folder.join("claude_desktop_config.json"))
}

#[tauri::command(async)]
pub fn chat_setup() -> Result<Setup> {
    let exe = executable()?;
    let desktop_connected = config_path().map(|path| {
        read(&path).is_ok_and(|config| config["mcpServers"][NAME]["command"] == exe.as_str())
    });
    Ok(Setup {
        command: format!(
            "claude mcp add --scope user {NAME} -- '{}' --mcp",
            exe.replace('\'', r"'\''")
        ),
        desktop_connected,
    })
}

#[tauri::command(async)]
pub fn connect_claude_desktop() -> Result<Setup> {
    let path = config_path().ok_or("Claude Desktop을 찾지 못했습니다")?;
    register(&path, &executable()?)?;
    chat_setup()
}

fn read(path: &Path) -> Result<Value> {
    match std::fs::read_to_string(path) {
        Ok(content) if content.trim().is_empty() => Ok(json!({})),
        Ok(content) => serde_json::from_str(&content)
            .map_err(|_| "Claude Desktop 설정 파일을 읽을 수 없어 그대로 두었습니다".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(text(e)),
    }
}

/// 다른 설정은 건드리지 않고 이 앱의 항목만 넣는다. 원래 파일은 옆에 남긴다.
fn register(path: &Path, exe: &str) -> Result<()> {
    let mut config = read(path)?;
    let servers = config
        .as_object_mut()
        .map(|all| all.entry("mcpServers").or_insert_with(|| Map::new().into()))
        .and_then(Value::as_object_mut)
        .ok_or("Claude Desktop 설정 형식이 달라 그대로 두었습니다")?;
    servers.insert(NAME.into(), json!({ "command": exe, "args": ["--mcp"] }));

    // 링크로 걸어 둔 설정이면 원본을 고친다.
    let path = &path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let beside = |suffix: &str| path.with_extension(format!("json.{suffix}"));
    let draft = beside("ceraform-new");
    let mut file = std::fs::File::create(&draft).map_err(text)?;
    if path.exists() {
        std::fs::copy(path, beside("bak-ceraform")).map_err(text)?;
        let permissions = path.metadata().map_err(text)?.permissions();
        file.set_permissions(permissions).map_err(text)?;
    }
    let content = serde_json::to_string_pretty(&config).map_err(text)?;
    file.write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&draft, path))
        .map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_everything_else_in_the_config() {
        let dir = std::env::temp_dir().join(format!("cf-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("claude_desktop_config.json");

        register(&path, "/A/ceraform").unwrap();
        assert_eq!(read(&path).unwrap()["mcpServers"][NAME]["args"][0], "--mcp");

        let before = r#"{"z":1,"mcpServers":{"other":{"command":"x"}},"a":{"b":[2]}}"#;
        std::fs::write(&path, before).unwrap();
        register(&path, "/B/ceraform").unwrap();
        let after = read(&path).unwrap();
        assert_eq!(after["mcpServers"]["other"]["command"], "x");
        assert_eq!(after["mcpServers"][NAME]["command"], "/B/ceraform");
        let keys: Vec<_> = after.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["z", "mcpServers", "a"]);
        let backup = dir.join("claude_desktop_config.json.bak-ceraform");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), before);

        for broken in ["{ not json", "[1]", r#"{"mcpServers":3}"#] {
            std::fs::write(&path, broken).unwrap();
            assert!(register(&path, "/C/ceraform").is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
