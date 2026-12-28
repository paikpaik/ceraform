import { useState } from "react";

interface TextFieldProps {
  label: string;
  value: string;
  onCommit(value: string): void;
}

export function TextField({ label, value, onCommit }: TextFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <label className="field">
      <span>{label}</span>
      <input
        type="text"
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
    </label>
  );
}
