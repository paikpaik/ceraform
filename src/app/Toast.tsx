import { IconButton } from "../components/IconButton";

export function Toast({ tone, text, onClose }: { tone: "alert" | "status"; text: string; onClose?(): void }) {
  return (
    <div className={`toast ${tone}`} role={tone}>
      <span>{text}</span>
      {onClose && <IconButton icon="close" label="알림 닫기" onClick={onClose} />}
    </div>
  );
}
