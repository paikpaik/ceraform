import type { Feet, FeetForm } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { changeKind, FEET_KINDS, kindOf, notchesFor } from "./feet";

interface FeetFieldsProps {
  feet: Feet;
  onCommit(feet: Feet): void;
  onPreview(feet: Feet | null): void;
}

export function FeetFields({ feet, onCommit, onPreview }: FeetFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Feet, min = 0.1, unit = "mm") => (
    <NumberField
      key={label}
      label={label}
      min={min}
      unit={unit}
      step={unit === "mm" ? undefined : unit === "°" ? 5 : 1}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null ? null : update(next))}
    />
  );
  const { form } = feet;
  const shape = (next: Partial<FeetForm>): Feet => ({ ...feet, form: { ...form, ...next } as FeetForm });
  const turn = field("둘레를 따라 돌리기", feet.turnDeg, (turnDeg) => ({ ...feet, turnDeg }), -360, "°");
  const place = (
    <>
      {field("안으로 들이기", feet.insetMm, (insetMm) => ({ ...feet, insetMm }), -100)}
      {!(form.type === "legs" && form.shape === "ball") &&
        field("바깥으로 벌리기", feet.leanDeg, (leanDeg) => ({ ...feet, leanDeg }), -60, "°")}
      {field("붙는 자리 퍼짐", feet.flareMm, (flareMm) => ({ ...feet, flareMm }), 0)}
    </>
  );
  return (
    <>
      <Segmented
        label="종류"
        value={kindOf(form)}
        options={FEET_KINDS}
        onChange={(kind) => onCommit(changeKind(feet, kind))}
      />
      {form.type === "legs" && field("개수", form.count, (count) => shape({ count: Math.round(count) }), 2, "개")}
      {field("높이", feet.heightMm, (heightMm) => ({ ...feet, heightMm }))}
      {form.type === "ring" ? (
        <>
          {field("폭", form.widthMm, (widthMm) => shape({ widthMm }))}
          {place}
          <label className="check">
            <input
              type="checkbox"
              checked={form.notches !== null}
              onChange={(event) => onCommit(shape({ notches: event.target.checked ? notchesFor(feet.heightMm) : null }))}
            />
            굽 따내기
          </label>
          {form.notches && (
            <>
              {(
                [
                  ["따낼 곳", "count", 1, "곳"],
                  ["따낸 폭", "widthMm", 0.1, "mm"],
                  ["따낸 높이", "heightMm", 0.1, "mm"],
                ] as const
              ).map(([label, key, min, unit]) =>
                field(
                  label,
                  form.notches![key],
                  (value) => shape({ notches: { ...form.notches!, [key]: key === "count" ? Math.round(value) : value } }),
                  min,
                  unit,
                ),
              )}
              {turn}
            </>
          )}
        </>
      ) : (
        <>
          {form.shape === "ball" ? (
            field("지름", form.widthMm, (widthMm) => shape({ widthMm }))
          ) : (
            <>
              {field(form.shape === "slab" ? "위쪽 폭" : "위쪽 굵기", form.widthMm, (widthMm) => shape({ widthMm }))}
              {field(form.shape === "slab" ? "아래쪽 폭" : "아래쪽 굵기", form.tipMm, (tipMm) => shape({ tipMm }))}
            </>
          )}
          {form.shape === "slab" && field("판 두께", form.thicknessMm, (thicknessMm) => shape({ thicknessMm }))}
          {place}
          {turn}
        </>
      )}
    </>
  );
}
