//! `ceraform --mcp`: 표준 입출력으로 MCP를 말하고, 도구 호출은 켜져 있는 앱에 넘긴다.
//!
//! 한 줄에 JSON-RPC 메시지 하나씩이다. 표준 출력에는 메시지만 쓴다.

use super::{failure, socket_in, MAX_REQUEST_BYTES, PATIENCE};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const TOOLS: &str = include_str!("tools.json");
const GUIDE: &str = include_str!("guide.md");

/// 표준 입력이 닫힐 때까지 요청에 답한다.
pub fn serve(identifier: &str) {
    let Some(data) = dirs::data_dir() else {
        eprintln!("앱 데이터 폴더를 찾지 못했습니다");
        std::process::exit(1);
    };
    let socket = socket_in(&data.join(identifier));
    let call = |tool: &str, arguments: &Value| {
        forward(&socket, tool, arguments).unwrap_or_else(|e| failure(e.to_string()))
    };
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str(&line) {
            Ok(message) => respond(&message, call),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            if writeln!(out, "{response}")
                .and_then(|()| out.flush())
                .is_err()
            {
                break;
            }
        }
    }
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// 알림이면 답하지 않는다.
fn respond(message: &Value, call: impl Fn(&str, &Value) -> Value) -> Option<Value> {
    let Some(method) = message["method"].as_str() else {
        return Some(error(&message["id"], -32600, "Invalid Request"));
    };
    let id = message.get("id")?;
    let params = &message["params"];
    let tools = || serde_json::from_str::<Value>(TOOLS).expect("도구 목록은 테스트로 확인한다");
    let result = match method {
        "initialize" => {
            let wanted = params["protocolVersion"].as_str().unwrap_or_default();
            let version = VERSIONS.iter().find(|&&v| v == wanted);
            json!({
                "protocolVersion": version.unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "ceraform", "title": "Ceraform", "version": env!("CARGO_PKG_VERSION") },
                "instructions": GUIDE,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let known = tools()
                .as_array()
                .is_some_and(|all| all.iter().any(|tool| tool["name"] == name));
            if !known {
                return Some(error(id, -32602, &format!("Unknown tool: {name}")));
            }
            match params.get("arguments") {
                Some(arguments) => call(name, arguments),
                None => call(name, &json!({})),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn forward(socket: &Path, tool: &str, arguments: &Value) -> std::io::Result<Value> {
    let mut request = json!({ "tool": tool, "arguments": arguments }).to_string();
    request.push('\n');
    if request.len() as u64 > MAX_REQUEST_BYTES {
        return Ok(failure("요청이 너무 큽니다"));
    }
    let Some(mut stream) = connect(socket) else {
        return Ok(failure(
            "Ceraform이 꺼져 있습니다. 앱을 켠 뒤 다시 시도하세요",
        ));
    };
    stream.set_read_timeout(Some(PATIENCE + Duration::from_secs(5)))?;
    stream.write_all(request.as_bytes())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    Ok(
        serde_json::from_str(&line)
            .unwrap_or_else(|_| failure("Ceraform이 답하기 전에 닫혔습니다")),
    )
}

/// 앱이 꺼져 있으면 켜고 준비될 때까지 기다린다.
fn connect(socket: &Path) -> Option<UnixStream> {
    if let Ok(stream) = UnixStream::connect(socket) {
        return Some(stream);
    }
    let opened = Command::new("/usr/bin/open").arg(bundle()?).status();
    if !opened.is_ok_and(|status| status.success()) {
        return None;
    }
    (0..75).find_map(|_| {
        std::thread::sleep(Duration::from_millis(200));
        UnixStream::connect(socket).ok()
    })
}

/// 이 실행 파일이 들어 있는 `.app`. 개발 중에 직접 실행했으면 없다.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.ancestors().nth(3)?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(message: Value) -> Option<Value> {
        respond(
            &message,
            |tool, arguments| json!({ "tool": tool, "arguments": arguments }),
        )
    }

    #[test]
    fn agrees_on_a_version_the_client_knows() {
        let version = |wanted: &str| {
            let request =
                json!({ "id": 1, "method": "initialize", "params": { "protocolVersion": wanted } });
            ask(request).unwrap()["result"]["protocolVersion"].clone()
        };
        assert_eq!(version("2025-06-18"), "2025-06-18");
        assert_eq!(version("2099-01-01"), VERSIONS[0]);
    }

    #[test]
    fn calls_known_tools_only() {
        let call = |params: Value| {
            ask(json!({ "id": "a", "method": "tools/call", "params": params })).unwrap()
        };
        let known = call(json!({ "name": "undo" }));
        assert_eq!(known["result"], json!({ "tool": "undo", "arguments": {} }));
        assert_eq!(known["id"], "a");
        assert_eq!(call(json!({ "name": "nope" }))["error"]["code"], -32602);
    }

    #[test]
    fn stays_silent_on_notifications_and_rejects_the_rest() {
        assert_eq!(ask(json!({ "method": "notifications/initialized" })), None);
        // 새 방식의 클라이언트는 이 오류를 보고 initialize로 넘어온다.
        let discover = ask(json!({ "id": 1, "method": "server/discover" })).unwrap();
        assert_eq!(discover["error"]["code"], -32601);
        assert_eq!(ask(json!({ "id": 1 })).unwrap()["error"]["code"], -32600);
    }

    #[test]
    fn every_tool_is_described() {
        let tools: Value = serde_json::from_str(TOOLS).unwrap();
        for tool in tools.as_array().unwrap() {
            assert!(tool["name"].is_string() && tool["title"].is_string());
            assert!(tool["description"].is_string());
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(tool["annotations"]["readOnlyHint"].is_boolean());
        }
    }
}
