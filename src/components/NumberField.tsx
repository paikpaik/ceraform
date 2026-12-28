import { useRef, useState, type PointerEvent } from "react";

interface NumberFieldProps {
  label: string;
  /** 좁은 칸에 넣는 짧은 표시. 있으면 라벨 대신 칸 안에 보인다. */
  short?: string;
  value: number;
  unit?: string;
  min?: number;
  /** 화살표 키와 라벨 끌기로 바뀌는 한 단계. */
  step?: number;
  /** 입력을 끝냈을 때(Enter 또는 포커스 이동) 한 번 호출한다. */
  onCommit(value: number): void;
  /** 입력하는 동안 호출한다. null이면 미리보기를 끝낸다. */
  onPreview?(value: number | null): void;
}

const format = (value: number) => String(Math.round(value * 100) / 100);
const PIXELS_PER_STEP = 4;

export function NumberField(props: NumberFieldProps) {
  const { label, short, value, unit = "mm", min = -Infinity, onCommit, onPreview } = props;
  const step = props.step ?? (Math.abs(value) < 20 ? 0.5 : 1);
  const [draft, setDraft] = useState<string | null>(null);
  const scrub = useRef<{ x: number; from: number; moved: boolean } | null>(null);

  const change = (text: string) => {
    setDraft(text);
    const next = Number(text);
    if (text.trim() !== "" && Number.isFinite(next)) onPreview?.(next);
  };
  const finish = () => {
    if (draft === null) return;
    const next = Number(draft);
    const valid = draft.trim() !== "" && Number.isFinite(next);
    setDraft(null);
    if (valid && draft !== format(value)) onCommit(next);
    else onPreview?.(null);
  };
  const cancel = () => {
    setDraft(null);
    onPreview?.(null);
  };
  /** 한 단계를 Shift는 10배, Alt는 10분의 1로 옮긴다. */
  const shift = (from: number, steps: number, event: { shiftKey: boolean; altKey: boolean }) =>
    format(Math.max(min, from + steps * step * (event.shiftKey ? 10 : event.altKey ? 0.1 : 1)));

  const startScrub = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    scrub.current = { x: event.clientX, from: value, moved: false };
  };
  const moveScrub = (event: PointerEvent) => {
    const at = scrub.current;
    if (!at) return;
    const steps = Math.trunc((event.clientX - at.x) / PIXELS_PER_STEP);
    if (!at.moved && steps === 0) return;
    at.moved = true;
    const next = shift(at.from, steps, event);
    if (next !== draft) change(next);
  };

  return (
    <label className={short ? "number short" : "row number"}>
      <span
        className="scrub"
        title="좌우로 끌어 바꾸기"
        onPointerDown={startScrub}
        onPointerMove={moveScrub}
        onPointerUp={() => {
          if (scrub.current?.moved) finish();
        }}
        onPointerCancel={() => {
          scrub.current = null;
          cancel();
        }}
        onClick={(event) => {
          // 끌고 난 뒤의 클릭이 입력칸을 열지 않게 한다.
          if (scrub.current?.moved) event.preventDefault();
          scrub.current = null;
        }}
      >
        {short ?? label}
      </span>
      <span className="value">
        <input
          type="text"
          inputMode="decimal"
          aria-label={label}
          value={draft ?? format(value)}
          onFocus={(event) => event.target.select()}
          onChange={(event) => change(event.target.value)}
          onBlur={finish}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
            if (event.key === "Escape") cancel();
            if (event.key === "ArrowUp" || event.key === "ArrowDown") {
              event.preventDefault();
              const now = Number(draft ?? value);
              if (Number.isFinite(now)) change(shift(now, event.key === "ArrowUp" ? 1 : -1, event));
            }
          }}
        />
        {unit && <small>{unit}</small>}
      </span>
    </label>
  );
}
