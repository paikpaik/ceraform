import { useState } from "react";
import type { Basis, DocumentView } from "../bridge/model";
import { TextField } from "../components/TextField";
import type { Action } from "./App";

interface ToolbarProps {
  document: DocumentView;
  hasSelection: boolean;
  onAction(action: Action): void;
  onRename(name: string): void;
  onExport(scope: "selected" | "all", basis: Basis): void;
}

export function Toolbar({ document, hasSelection, onAction, onRename, onExport }: ToolbarProps) {
  const [basis, setBasis] = useState<Basis>("finished");
  const empty = document.project.objects.length === 0;
  return (
    <header className="toolbar">
      <TextField label="프로젝트" value={document.project.name} onCommit={onRename} />
      <span className="saved" role="status">
        {document.dirty ? "● 저장 안 됨" : document.path ? "저장됨" : ""}
      </span>
      <button onClick={() => onAction("new")}>새로 만들기</button>
      <button onClick={() => onAction("open")}>열기</button>
      <button onClick={() => onAction("save")}>저장</button>
      <span className="gap" />
      <button disabled={!document.canUndo} onClick={() => onAction("undo")}>
        실행 취소
      </button>
      <button disabled={!document.canRedo} onClick={() => onAction("redo")}>
        다시 실행
      </button>
      <span className="gap" />
      <label className="field inline">
        <span>STL 크기</span>
        <select value={basis} onChange={(event) => setBasis(event.target.value as Basis)}>
          <option value="finished">완성 크기</option>
          <option value="forming">성형 크기 (수축 보정)</option>
        </select>
      </label>
      <button disabled={!hasSelection} onClick={() => onExport("selected", basis)}>
        선택 내보내기
      </button>
      <button disabled={empty} onClick={() => onExport("all", basis)}>
        전체 내보내기
      </button>
    </header>
  );
}
