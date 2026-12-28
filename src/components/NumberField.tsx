import { useState } from "react";

interface NumberFieldProps {
  label: string;
  value: number;
  unit?: string;
  min?: number;
  step?: number;
  /** 입력을 끝냈을 때(Enter 또는 포커스 이동) 한 번 호출한다. */
  onCommit(value: number): void;
  /** 입력하는 동안 호출한다. null이면 미리보기를 끝낸다. */
  onPreview?(value: number | null): void;
}

const format = (value: number) => String(Math.round(value * 100) / 100);

export function NumberField(props: NumberFieldProps) {
  const { label, value, unit = "mm", min, step = 0.1, onCommit, onPreview } = props;
  const [draft, setDraft] = useState<string | null>(null);

  const finish = () => {
    if (draft === null) return;
    const next = Number(draft);
    const valid = draft.trim() !== "" && Number.isFinite(next);
    setDraft(null);
    if (valid && draft !== format(value)) onCommit(next);
    else onPreview?.(null);
  };

  return (
    <label className="field">
      <span>
        {label} {unit && <small>{unit}</small>}
      </span>
      <input
        type="number"
        min={min}
        step={step}
        value={draft ?? format(value)}
        onChange={(event) => {
          setDraft(event.target.value);
          const next = event.target.valueAsNumber;
          if (Number.isFinite(next)) onPreview?.(next);
        }}
        onBlur={finish}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") {
            setDraft(null);
            onPreview?.(null);
          }
        }}
      />
    </label>
  );
}
