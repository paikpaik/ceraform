import { useEffect, useRef, useState } from "react";
import type { Leftover } from "../bridge/commands";

interface LeftoversProps {
  items: Leftover[];
  onRecover(id: string): void;
  onDelete(id: string): void;
  /** 지우지 않고 닫는다. 다음에 켤 때 다시 묻는다. */
  onLater(): void;
}

const when = new Intl.DateTimeFormat("ko", { month: "long", day: "numeric", hour: "numeric", minute: "2-digit" });
const fileName = (path: string) => path.split(/[\\/]/).at(-1);

/** 앱이 갑자기 꺼졌을 때 남은 작업을 되살릴지 묻는다. */
export function Leftovers({ items, onRecover, onDelete, onLater }: LeftoversProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog
      ref={dialog}
      className="leftovers"
      aria-labelledby="leftovers-title"
      onCancel={(event) => {
        event.preventDefault();
        onLater();
      }}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <h2 id="leftovers-title">저장하지 못한 작업이 있습니다</h2>
      <p className="hint">지난번에 앱이 갑자기 꺼졌습니다. 꺼지기 직전에 자동으로 남긴 상태에서 이어 할 수 있습니다.</p>
      <ul>
        {items.map(({ id, name, objects, original, savedAt }) => (
          <li key={id}>
            <div>
              <strong>{name}</strong>
              <small>
                {when.format(savedAt)} · 기물 {objects}개 · {original ? fileName(original) : "저장한 적 없음"}
              </small>
            </div>
            {deleting === id ? (
              <>
                <button onClick={() => setDeleting(null)}>취소</button>
                <button className="danger" onClick={() => onDelete(id)}>
                  완전히 지우기
                </button>
              </>
            ) : (
              <>
                <button onClick={() => setDeleting(id)}>지우기</button>
                <button className="primary" onClick={() => onRecover(id)}>
                  이어 하기
                </button>
              </>
            )}
          </li>
        ))}
      </ul>
      <div className="leftovers-end">
        <button onClick={onLater}>나중에</button>
      </div>
    </dialog>
  );
}
