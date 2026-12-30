import type { Coil, Plan } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { PLANS, PlanFields } from "../tray/PlanFields";
import { tipFor, withKind, withPlan } from "./coil";

interface CoilFieldsProps {
  coil: Coil;
  onCommit(coil: Coil): void;
  onPreview(coil: Coil | null): void;
}

const BASES: { value: Plan["type"] | "circle"; label: string }[] = [{ value: "circle", label: "원" }, ...PLANS];

const SMOOTHINGS: { value: Coil["smoothed"]; label: string }[] = [
  { value: "none", label: "안 함" },
  { value: "inside", label: "안" },
  { value: "outside", label: "겉" },
  { value: "both", label: "안팎" },
];

export function CoilFields({ coil, onCommit, onPreview }: CoilFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Coil) => (
    <NumberField
      key={label}
      label={label}
      min={0.1}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null ? null : update(next))}
    />
  );
  const { plan, coilMm, tipMm, baseMm, smoothed } = coil;
  return (
    <>
      <Segmented
        label="바닥"
        value={plan?.type ?? "circle"}
        options={BASES}
        onChange={(kind) => onCommit(withKind(coil, kind))}
      />
      {plan && (
        <>
          <PlanFields
            plan={plan}
            onCommit={(next) => onCommit(withPlan(coil, next))}
            onPreview={(next) => onPreview(next && withPlan(coil, next))}
          />
          <p className="hint">바닥 크기는 첫 줄 코일의 가운데에서 잽니다.</p>
        </>
      )}
      {field(tipMm === null ? "코일 굵기" : "첫 줄 굵기", coilMm, (next) => ({ ...coil, coilMm: next }))}
      {tipMm !== null && field("맨 윗줄 굵기", tipMm, (next) => ({ ...coil, tipMm: next }))}
      <label className="check">
        <input
          type="checkbox"
          checked={tipMm !== null}
          onChange={(event) => onCommit({ ...coil, tipMm: event.target.checked ? tipFor(coilMm) : null })}
        />
        위로 갈수록 굵기 바꾸기
      </label>
      {field("바닥 두께", baseMm, (next) => ({ ...coil, baseMm: next }))}
      <Segmented
        label="자국 다듬기"
        value={smoothed}
        options={SMOOTHINGS}
        onChange={(next) => onCommit({ ...coil, smoothed: next })}
      />
    </>
  );
}
