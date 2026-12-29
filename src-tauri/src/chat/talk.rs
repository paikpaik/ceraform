//! 앱 안의 대화. 사용자가 설치하고 로그인해 둔 Claude Code를 고치지 않고 그대로 실행한다.
//!
//! 로그인 정보는 Claude Code가 맡고 앱은 읽지도 보관하지도 않는다. 말 한 번에 프로세스 하나이고,
//! 대화는 세션 ID로 잇는다.

use super::desktop::executable;
use crate::commands::{text, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

const PROMPT: &str = include_str!("window.md");

/// 지금 답하고 있는 Claude Code
#[derive(Default)]
pub struct Talk {
    running: Arc<Mutex<Option<Child>>>,
}

impl Talk {
    pub fn stop(&self) {
        if let Some(child) = lock(&self.running).as_mut() {
            // 이미 끝났으면 멈출 것이 없다.
            let _ = child.kill();
        }
    }
}

fn lock(slot: &Mutex<Option<Child>>) -> std::sync::MutexGuard<'_, Option<Child>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 앱은 터미널과 달리 짧은 PATH로 켜지므로 사용자의 셸에 묻는다.
fn search_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        // 셸 설정이 무언가를 기다리며 멈춰 있어도 앱은 계속 쓸 수 있어야 한다.
        const PATIENCE: Duration = Duration::from_secs(5);
        const MARK: &str = "ceraform-path:";
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let asked = Command::new(shell)
                .args(["-l", "-i", "-c", &format!("echo \"{MARK}$PATH\"")])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            let _ = tell.send(asked);
        });
        let mut path = told
            .recv_timeout(PATIENCE)
            .ok()
            .and_then(|asked| asked.ok())
            .and_then(|out| {
                let out = String::from_utf8_lossy(&out.stdout).into_owned();
                out.lines()
                    .find_map(|line| line.split_once(MARK).map(|(_, path)| path.to_owned()))
            })
            .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default());
        if let Some(home) = dirs::home_dir() {
            path += &format!(":{}/.local/bin", home.display());
        }
        path + ":/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
    })
}

fn find() -> Option<PathBuf> {
    std::env::split_paths(search_path())
        .map(|folder| folder.join("claude"))
        .find(|path| {
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

fn claude(folder: &Path) -> Result<Command> {
    let path = find().ok_or("Claude Code를 찾지 못했습니다")?;
    let mut command = Command::new(path);
    command.current_dir(folder).env("PATH", search_path());
    // 다른 Claude Code 안에서 앱을 켰을 때 그 세션의 설정을 물려받지 않게 한다.
    command
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT");
    Ok(command)
}

fn folder(app: &AppHandle) -> Result<PathBuf> {
    let folder = app.path().app_data_dir().map_err(text)?.join("talk");
    std::fs::create_dir_all(&folder).map_err(text)?;
    Ok(folder)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    installed: bool,
    logged_in: bool,
}

#[tauri::command(async)]
pub fn chat_account(app: AppHandle) -> Result<Account> {
    if find().is_none() {
        return Ok(Account {
            installed: false,
            logged_in: false,
        });
    }
    let out = claude(&folder(&app)?)?
        .args(["auth", "status"])
        .stdin(Stdio::null())
        .output()
        .map_err(text)?;
    let status: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    Ok(Account {
        installed: true,
        logged_in: status["loggedIn"].as_bool().unwrap_or(false),
    })
}

/// 로그인은 Claude Code가 직접 묻도록 터미널에서 연다.
#[tauri::command(async)]
pub fn chat_login(app: AppHandle) -> Result<()> {
    let path = find().ok_or("Claude Code를 찾지 못했습니다")?;
    let script = folder(&app)?.join("로그인.command");
    let quoted = path.display().to_string().replace('\'', r"'\''");
    std::fs::write(&script, format!("#!/bin/sh\nexec '{quoted}' auth login\n")).map_err(text)?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).map_err(text)?;
    let opened = Command::new("/usr/bin/open")
        .arg(&script)
        .status()
        .map_err(text)?;
    opened
        .success()
        .then_some(())
        .ok_or_else(|| "터미널을 열지 못했습니다".into())
}

fn arguments(exe: &str, session: Option<&str>) -> Vec<String> {
    let servers = json!({ "mcpServers": { "ceraform": { "command": exe, "args": ["--mcp"] } } });
    let servers = servers.to_string();
    // 기물을 만드는 데 필요한 도구만 준다. 파일이나 명령은 다루지 않는다.
    let mut all: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--tools",
        "",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        &servers,
        "--allowedTools",
        "mcp__ceraform",
        "--append-system-prompt",
        PROMPT,
    ]
    .map(String::from)
    .into();
    if let Some(session) = session {
        all.extend(["--resume".into(), session.into()]);
    }
    all
}

/// 말을 보낸다. 답은 `lines`로 한 줄씩 오고, 끝나면 `{"type":"closed"}`가 온다.
#[tauri::command(async)]
pub fn chat_send(
    app: AppHandle,
    talk: State<Talk>,
    message: String,
    photos: Vec<String>,
    session: Option<String>,
    lines: Channel<Value>,
) -> Result<()> {
    if let Some(session) = &session {
        Uuid::parse_str(session).map_err(text)?;
    }
    let mut content: Vec<Value> = photos
        .into_iter()
        .map(|data| {
            let source = json!({ "type": "base64", "media_type": "image/jpeg", "data": data });
            json!({ "type": "image", "source": source })
        })
        .collect();
    content.push(json!({ "type": "text", "text": message }));
    let said = json!({ "type": "user", "message": { "role": "user", "content": content } });

    let mut slot = lock(&talk.running);
    if slot.is_some() {
        return Err("앞의 말에 아직 답하고 있습니다".into());
    }
    let mut child = claude(&folder(&app)?)?
        .args(arguments(&executable()?, session.as_deref()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(text)?;
    let mut stdin = child.stdin.take().expect("입력을 열었다");
    let stdout = child.stdout.take().expect("출력을 열었다");
    let mut stderr = child.stderr.take().expect("오류 출력을 열었다");
    *slot = Some(child);
    drop(slot);

    // 사진이 크면 다 읽힐 때까지 막히므로 따로 쓴다. 먼저 끝난 프로세스라면 쓸 곳이 없다.
    std::thread::spawn(move || {
        let _ = writeln!(stdin, "{said}");
    });
    let complaints = std::thread::spawn(move || {
        let mut all = Vec::new();
        let _ = stderr.read_to_end(&mut all);
        String::from_utf8_lossy(&all).trim().to_owned()
    });
    let running = talk.running.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(|line| line.ok()) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                // 화면을 새로 읽었으면 받을 곳이 없다.
                let _ = lines.send(value);
            }
        }
        let complaint = complaints.join().unwrap_or_default();
        let ok = lock(&running)
            .take()
            .and_then(|mut child| child.wait().ok())
            .is_some_and(|status| status.success());
        let _ = lines.send(json!({ "type": "closed", "ok": ok, "complaint": complaint }));
    });
    Ok(())
}

#[tauri::command]
pub fn chat_stop(talk: State<Talk>) {
    talk.stop();
}

fn record(app: &AppHandle, project: &str) -> Result<PathBuf> {
    let id = Uuid::parse_str(project).map_err(text)?;
    Ok(folder(app)?.join(format!("{id}.json")))
}

/// 이 프로젝트에서 나눈 대화. 프로젝트 파일에는 넣지 않으므로 파일을 건네도 대화는 따라가지 않는다.
#[tauri::command(async)]
pub fn load_talks(app: AppHandle, project: String) -> Result<Value> {
    match std::fs::read(record(&app, &project)?) {
        Ok(content) => Ok(serde_json::from_slice(&content).unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Null),
        Err(e) => Err(text(e)),
    }
}

#[tauri::command(async)]
pub fn save_talks(app: AppHandle, project: String, talks: Value) -> Result<()> {
    let path = record(&app, &project)?;
    let draft = path.with_extension("json.new");
    std::fs::write(&draft, talks.to_string())
        .and_then(|()| std::fs::rename(&draft, &path))
        .map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_gets_only_our_tools_and_the_same_conversation() {
        let all = arguments("/A B/ceraform", Some("s"));
        let after = |flag: &str| {
            let at = all.iter().position(|one| one == flag).unwrap();
            all[at + 1].as_str()
        };
        assert_eq!(after("--tools"), "");
        assert_eq!(after("--allowedTools"), "mcp__ceraform");
        assert_eq!(after("--resume"), "s");
        let servers: Value = serde_json::from_str(after("--mcp-config")).unwrap();
        assert_eq!(
            servers["mcpServers"]["ceraform"]["command"],
            "/A B/ceraform"
        );
        assert!(!arguments("x", None).iter().any(|one| one == "--resume"));
    }
}
