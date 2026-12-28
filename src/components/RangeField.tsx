import { useLive } from "./useLive";

interface RangeFieldProps {
  label: string;
  /** 0에서 1 사이. */
  value: number;
  onPreview(value: number | null): void;
  onCommit(value: number): void;
}

export function RangeField({ label, value, onPreview, onCommit }: RangeFieldProps) {
  const { shown, change, finish } = useLive(value, onPreview, onCommit);
  return (
    <label className="row">
      <span>{label}</span>
      <input
        type="range"
        min={0}
        max={1}
        step={0.01}
        value={shown}
        aria-valuetext={`${Math.round(shown * 100)}%`}
        onChange={(event) => change(Number(event.target.value))}
        onPointerUp={finish}
        onBlur={finish}
      />
    </label>
  );
}
