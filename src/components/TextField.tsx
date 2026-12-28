import { useState } from "react";

interface TextFieldProps {
  label: string;
  value: string;
  /** 제목처럼 테두리 없이 보인다. */
  plain?: boolean;
  onCommit(value: string): void;
}

export function TextField({ label, value, plain, onCommit }: TextFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const input = (
    <input
      type="text"
      className={plain ? "plain" : undefined}
      aria-label={label}
      title={plain ? `${label} 바꾸기` : undefined}
      maxLength={100}
      value={draft ?? value}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => {
        const next = draft?.trim();
        setDraft(null);
        if (next && next !== value) onCommit(next);
      }}
      onKeyDown={(event) => {
        // 한글 조합 중의 Enter는 글자 확정이므로 무시한다.
        if (event.key === "Enter" && !event.nativeEvent.isComposing) event.currentTarget.blur();
        if (event.key === "Escape") setDraft(null);
      }}
    />
  );
  if (plain) return input;
  return (
    <label className="row">
      <span>{label}</span>
      {input}
    </label>
  );
}
