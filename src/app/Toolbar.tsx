import { useEffect, useRef, useState } from "react";
import type { Basis, DocumentView } from "../bridge/model";
import { Icon, Logo } from "../components/Icon";
import { IconButton } from "../components/IconButton";
import { Segmented } from "../components/Segmented";
import { TextField } from "../components/TextField";
import type { Action } from "./App";

interface ToolbarProps {
  document: DocumentView;
  selectedCount: number;
  onAction(action: Action): void;
  onRename(name: string): void;
  onExport(scope: "selected" | "all", basis: Basis): void;
}

/** 창 제목 줄을 겸한다. 빈 곳을 끌면 창이 움직인다. */
export function Toolbar({ document, selectedCount, onAction, onRename, onExport }: ToolbarProps) {
  const state = document.dirty ? "저장 안 됨" : document.path ? "저장됨" : "";
  return (
    <header className="toolbar" data-tauri-drag-region>
      <span className="brand" title="Ceraform">
        <Logo />
      </span>
      <TextField plain label="프로젝트 이름" value={document.project.name} onCommit={onRename} />
      <span className={document.dirty ? "saved dirty" : "saved"} role="status">
        {state}
      </span>
      <span className="grow" data-tauri-drag-region />
      <IconButton icon="undo" label="실행 취소" keys="⌘Z" disabled={!document.canUndo} onClick={() => onAction("undo")} />
      <IconButton icon="redo" label="다시 실행" keys="⇧⌘Z" disabled={!document.canRedo} onClick={() => onAction("redo")} />
      <span className="divider" />
      <IconButton icon="add" label="새로 만들기" keys="⌘N" onClick={() => onAction("new")} />
      <IconButton icon="open" label="열기" keys="⌘O" onClick={() => onAction("open")} />
      <IconButton icon="save" label="저장" keys="⌘S" onClick={() => onAction("save")} />
      <ExportMenu selectedCount={selectedCount} total={document.project.objects.length} onExport={onExport} />
    </header>
  );
}

const BASES = [
  { value: "finished", label: "완성 크기" },
  { value: "forming", label: "성형 크기" },
] as const;

interface ExportMenuProps {
  selectedCount: number;
  total: number;
  onExport: ToolbarProps["onExport"];
}

function ExportMenu({ selectedCount, total, onExport }: ExportMenuProps) {
  const [open, setOpen] = useState(false);
  const [basis, setBasis] = useState<Basis>("finished");
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);
  const send = (scope: "selected" | "all") => {
    setOpen(false);
    onExport(scope, basis);
  };
  return (
    <div className="menu" ref={root}>
      <button className="primary" disabled={!total} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="export" size={16} />
        내보내기
      </button>
      {open && (
        <div className="popover">
          <h3>3D 파일 (STL)</h3>
          <Segmented<Basis> label="치수 기준" value={basis} options={BASES} onChange={setBasis} />
          <p className="hint">
            {basis === "finished" ? "구운 뒤의 크기 그대로입니다." : "점토의 수축률만큼 크게 저장합니다."}
          </p>
          <div className="actions">
            <button disabled={!selectedCount} onClick={() => send("selected")}>
              고른 객체{selectedCount > 0 && ` ${selectedCount}개`}
            </button>
            <button onClick={() => send("all")}>전체 {total}개</button>
          </div>
          <p className="hint">1:1 도안은 객체를 고른 뒤 오른쪽 ‘도안’에서 저장합니다.</p>
        </div>
      )}
    </div>
  );
}
