import { useState } from "react";

interface TextFieldProps {
  label: string;
  value: string;
  /** 제목처럼 테두리 없이 보인다. */
  plain?: boolean;
  /** 비워 둘 수 있다. */
  optional?: boolean;
  placeholder?: string;
  maxLength?: number;
  onCommit(value: string): void;
}

export function TextField({ label, value, plain, optional, placeholder, maxLength = 100, onCommit }: TextFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const input = (
    <input
      type="text"
      className={plain ? "plain" : undefined}
      aria-label={label}
      title={plain ? `${label} 바꾸기` : undefined}
      maxLength={maxLength}
      placeholder={placeholder}
      value={draft ?? value}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => {
        const next = draft?.trim();
        setDraft(null);
        if (next !== undefined && (next || optional) && next !== value) onCommit(next);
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
