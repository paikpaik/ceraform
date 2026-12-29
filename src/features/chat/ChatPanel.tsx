import { useEffect, useState } from "react";
import { chatSetup, connectClaudeDesktop, type ChatSetup } from "../../bridge/commands";

/** 앱 안의 대화 대신 쓰던 Claude에서 이야기하는 방법. */
export function ChatPanel() {
  const [setup, setSetup] = useState<ChatSetup | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [justConnected, setJustConnected] = useState(false);
  useEffect(() => {
    chatSetup().then(setSetup, (reason) => setProblem(String(reason)));
  }, []);

  const connect = async () => {
    try {
      setSetup(await connectClaudeDesktop());
      setJustConnected(true);
      setProblem(null);
    } catch (reason) {
      setProblem(String(reason));
    }
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(setup!.command);
      setCopied(true);
    } catch {
      setProblem("복사하지 못했습니다. 명령을 직접 골라 복사해 주세요");
    }
  };

  return (
    <div className="chat-panel">
      <h3>다른 Claude에서 대화하기</h3>
      <p className="hint">쓰고 계신 Claude에 연결해 두면 거기에서 말해도 지금 열려 있는 기물이 바뀝니다.</p>
      {setup && (
        <>
          <h3>Claude Desktop</h3>
          {setup.desktopConnected === null ? (
            <p className="hint">이 컴퓨터에 Claude Desktop이 없습니다.</p>
          ) : setup.desktopConnected ? (
            <p className="hint">
              {justConnected ? "연결했습니다. Claude Desktop을 완전히 종료했다가 다시 켜 주세요." : "연결되어 있습니다."}
            </p>
          ) : (
            <button className="wide primary" onClick={() => void connect()}>
              Claude Desktop에 연결
            </button>
          )}
          <h3>Claude Code</h3>
          <p className="hint">터미널에서 한 번 실행합니다.</p>
          <code>{setup.command}</code>
          <button className="wide" onClick={() => void copy()}>
            {copied ? "복사했습니다" : "명령 복사"}
          </button>
        </>
      )}
      {problem && <p role="alert">{problem}</p>}
    </div>
  );
}
