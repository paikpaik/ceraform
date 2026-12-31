import { useState } from "react";
import type { ModelFormat } from "../bridge/commands";
import type { Basis, DocumentView } from "../bridge/model";
import { Icon, Logo } from "../components/Icon";
import { IconButton } from "../components/IconButton";
import { Popover } from "../components/Popover";
import { Segmented } from "../components/Segmented";
import { TextField } from "../components/TextField";
import type { Action } from "./App";

interface ToolbarProps {
  document: DocumentView;
  selectedCount: number;
  onAction(action: Action): void;
  chatOpen: boolean;
  guideOpen: boolean;
  onGuide(): void;
  onSettings(): void;
  /** 대화 패널을 여닫는다. */
  onChat(): void;
  onRename(name: string): void;
  onExport(scope: "selected" | "all", basis: Basis, format: ModelFormat): void;
  /** 배경이 null이면 투명하다. */
  onPicture(background: string | null): void;
  onWorksheet(): void;
}

/** 창 제목 줄을 겸한다. 빈 곳을 끌면 창이 움직인다. */
export function Toolbar({ document, selectedCount, chatOpen, guideOpen, onAction, onChat, onGuide, onSettings, onRename, onExport, onPicture, onWorksheet }: ToolbarProps) {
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
      <span className="divider" />
      <IconButton icon="guide" label="사용 가이드" keys="⌘/" pressed={guideOpen} onClick={onGuide} />
      <IconButton icon="chat" label="대화로 만들기" pressed={chatOpen} onClick={onChat} />
      <IconButton icon="settings" label="설정" keys="⌘," onClick={onSettings} />
      <ExportMenu selectedCount={selectedCount} total={document.project.objects.length} onExport={onExport} onPicture={onPicture} onWorksheet={onWorksheet} />
    </header>
  );
}

const BASES = [
  { value: "finished", label: "완성 크기" },
  { value: "forming", label: "성형 크기" },
] as const;

const FORMATS = [
  { value: "stl", label: "STL" },
  { value: "obj", label: "OBJ" },
] as const;

const BACKGROUNDS = [
  { value: "white", label: "흰색" },
  { value: "clear", label: "투명" },
] as const;

interface ExportMenuProps {
  selectedCount: number;
  total: number;
  onExport: ToolbarProps["onExport"];
  onPicture: ToolbarProps["onPicture"];
  onWorksheet: ToolbarProps["onWorksheet"];
}

function ExportMenu({ selectedCount, total, onExport, onPicture, onWorksheet }: ExportMenuProps) {
  const [open, setOpen] = useState(false);
  const [basis, setBasis] = useState<Basis>("finished");
  const [format, setFormat] = useState<ModelFormat>("stl");
  const [background, setBackground] = useState<"white" | "clear">("white");
  const send = (scope: "selected" | "all") => {
    setOpen(false);
    onExport(scope, basis, format);
  };
  return (
    <div className="menu">
      <button className="primary" disabled={!total} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="export" size={16} />
        내보내기
      </button>
      {open && (
        <Popover onClose={() => setOpen(false)}>
          <h3>작업 지시서 (PDF)</h3>
          <p className="hint">빚을 치수, 흙 무게, 유약 계량, 소성을 작업대에 둘 종이 한 장으로 만듭니다.</p>
          <div className="actions">
            <button
              onClick={() => {
                setOpen(false);
                onWorksheet();
              }}
            >
              작업 지시서 만들기
            </button>
          </div>
          <h3 className="next">3D 파일</h3>
          <Segmented<ModelFormat> label="형식" value={format} options={FORMATS} onChange={setFormat} />
          <Segmented<Basis> label="치수 기준" value={basis} options={BASES} onChange={setBasis} />
          <p className="hint">
            {format === "stl" ? "3D 프린터용입니다. " : "Rhino나 Blender로 옮길 때 씁니다. 단위는 mm입니다. "}
            {basis === "finished" ? "구운 뒤의 크기 그대로입니다." : "점토의 수축률만큼 크게 저장합니다."}
          </p>
          <div className="actions">
            <button disabled={!selectedCount} onClick={() => send("selected")}>
              고른 객체{selectedCount > 0 && ` ${selectedCount}개`}
            </button>
            <button onClick={() => send("all")}>전체 {total}개</button>
          </div>
          <h3 className="next">그림 (PNG)</h3>
          <Segmented<"white" | "clear"> label="배경" value={background} options={BACKGROUNDS} onChange={setBackground} />
          <div className="actions">
            <button
              onClick={() => {
                setOpen(false);
                onPicture(background === "white" ? "#ffffff" : null);
              }}
            >
              지금 보이는 대로 저장
            </button>
          </div>
          <p className="hint">1:1 도안은 객체를 고른 뒤 오른쪽 ‘도안’에서 저장합니다.</p>
        </Popover>
      )}
    </div>
  );
}
