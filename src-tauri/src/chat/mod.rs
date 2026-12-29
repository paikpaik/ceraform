//! Claude와 대화하면서 열려 있는 프로젝트를 편집하기.
//!
//! Claude가 `ceraform --mcp`를 실행하면(`mcp`), 그 프로세스가 켜져 있는 앱에 소켓으로 요청을 넘긴다.
//! 요청은 화면이 처리한다. 버튼을 누를 때와 같은 길을 지나므로 실행 취소와 형상 검사가 그대로 적용된다.

pub mod desktop;
mod mcp;
pub mod talk;

pub use mcp::serve;

use crate::commands::{text, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::Permissions;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// 화면이 답할 때까지 기다리는 시간. 큰 기물을 여러 번 합쳐도 이보다 짧다.
const PATIENCE: Duration = Duration::from_secs(60);
const MAX_REQUEST_BYTES: u64 = 4 << 20;

fn socket_in(data: &Path) -> PathBuf {
    data.join("chat.sock")
}

/// 도구 결과. 대화하는 쪽에 그대로 전한다.
fn failure(message: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": message.into() }], "isError": true })
}

/// 화면에 넘긴 요청.
#[derive(Default)]
pub struct Chat {
    waiting: Mutex<Waiting>,
}

#[derive(Default)]
struct Waiting {
    listening: bool,
    last: u64,
    replies: HashMap<u64, Sender<Value>>,
}

impl Chat {
    fn waiting(&self) -> std::sync::MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Serialize)]
struct Call {
    id: u64,
    tool: String,
    arguments: Value,
}

/// 화면이 요청을 받을 준비를 마치면 부른다. 그 전에 온 연결은 거절되어 다시 시도한다.
#[tauri::command(async)]
pub fn chat_ready(app: AppHandle, chat: State<Chat>) -> Result<()> {
    let mut waiting = chat.waiting();
    if !waiting.listening {
        let listener = bind(&socket_in(&app.path().app_data_dir().map_err(text)?))?;
        waiting.listening = true;
        let app = app.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let app = app.clone();
                std::thread::spawn(move || {
                    if let Err(e) = answer(&app, stream) {
                        eprintln!("대화 요청 처리 실패: {e}");
                    }
                });
            }
        });
    }
    Ok(())
}

#[tauri::command]
pub fn chat_reply(chat: State<Chat>, id: u64, result: Value) {
    if let Some(reply) = chat.waiting().replies.remove(&id) {
        // 기다리다 포기했으면 받을 곳이 없다.
        let _ = reply.send(result);
    }
}

fn bind(path: &Path) -> Result<UnixListener> {
    if UnixStream::connect(path).is_ok() {
        return Err("다른 Ceraform 창이 이미 Claude와 연결되어 있습니다".into());
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(text)?;
    }
    // 지난번에 켰을 때 남은 소켓
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(text(e)),
        _ => {}
    }
    let listener = UnixListener::bind(path).map_err(text)?;
    std::fs::set_permissions(path, Permissions::from_mode(0o600)).map_err(text)?;
    Ok(listener)
}

/// 한 연결에 요청 한 줄, 답 한 줄.
fn answer(app: &AppHandle, stream: UnixStream) -> std::io::Result<()> {
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST_BYTES)).read_line(&mut line)?;
    if line.is_empty() {
        return Ok(()); // 앱이 켜져 있는지 보려고 연결만 했다.
    }
    let mut request: Value = serde_json::from_str(&line)?;
    let result = ask(
        app,
        request["tool"].as_str().unwrap_or_default().into(),
        request["arguments"].take(),
    );
    writeln!(&stream, "{result}")
}

fn ask(app: &AppHandle, tool: String, arguments: Value) -> Value {
    let chat = app.state::<Chat>();
    let (reply, answer) = channel();
    let id = {
        let mut waiting = chat.waiting();
        waiting.last += 1;
        let id = waiting.last;
        waiting.replies.insert(id, reply);
        id
    };
    let call = Call {
        id,
        tool,
        arguments,
    };
    let result = match app.emit("chat", call) {
        Ok(()) => answer.recv_timeout(PATIENCE).unwrap_or_else(|_| {
            failure("Ceraform이 제때 답하지 않았습니다. 열려 있는 대화상자가 있는지 확인하고, get_project로 반영되었는지 본 뒤 다시 시도하세요")
        }),
        Err(e) => failure(e.to_string()),
    };
    chat.waiting().replies.remove(&id);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_window_does_not_steal_the_socket() {
        let dir = std::env::temp_dir().join(format!("cf-{}", uuid::Uuid::new_v4().simple()));
        let path = socket_in(&dir);
        let first = bind(&path).unwrap();
        assert!(bind(&path).is_err());
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        drop(first);
        // 비정상 종료로 파일만 남은 경우
        assert!(path.exists());
        bind(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
