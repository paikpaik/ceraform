import { useEffect, useState } from "react";
import { chatSetup, connectClaudeDesktop, type ChatSetup } from "../../bridge/commands";

const EXAMPLES = ["이 컵 입구를 10mm 넓혀줘", "손잡이 달린 머그 세 가지 비율로 만들어줘", "화분처럼 바닥에 배수구 뚫어줘", "이 컵을 뜰 석고 몰드 만들어줘"];

/** Claude에 Ceraform을 연결하는 방법. */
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
      <h3>Claude와 대화하며 만들기</h3>
      <p className="hint">연결하면 Claude에게 말해서 지금 열려 있는 기물을 만들고 고칠 수 있습니다.</p>
      <ul className="examples">
        {EXAMPLES.map((text) => (
          <li key={text}>{text}</li>
        ))}
      </ul>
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
      <p className="hint privacy">대화하는 동안 기물의 치수와 화면 모습이 Claude로 전달됩니다. 연결하지 않으면 아무것도 나가지 않습니다.</p>
    </div>
  );
}
