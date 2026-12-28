import { useState } from "react";
import { useLive } from "./useLive";

interface ColorFieldProps {
  label: string;
  /** #rrggbb */
  value: string;
  onPreview(value: string | null): void;
  onCommit(value: string): void;
}

/** 색판에서 고르거나 색 번호를 적는다. */
export function ColorField({ label, value, onPreview, onCommit }: ColorFieldProps) {
  const { shown, change, finish } = useLive(value, onPreview, onCommit);
  const [text, setText] = useState<string | null>(null);
  return (
    <div className="row">
      <span>{label}</span>
      <span className="color">
        <input
          type="color"
          aria-label={`${label} 고르기`}
          value={shown}
          onChange={(event) => change(event.target.value)}
          onBlur={finish}
        />
        <input
          type="text"
          aria-label={`${label} 번호`}
          maxLength={7}
          spellCheck={false}
          value={text ?? shown}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setText(event.target.value)}
          onBlur={() => {
            const digits = /^#?([0-9a-f]{6})$/i.exec(text?.trim() ?? "")?.[1];
            setText(null);
            if (digits && `#${digits.toLowerCase()}` !== value) onCommit(`#${digits.toLowerCase()}`);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
            if (event.key === "Escape") setText(null);
          }}
        />
      </span>
    </div>
  );
}
