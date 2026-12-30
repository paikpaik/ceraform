import type { Tray } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { PLANS, PlanFields } from "./PlanFields";
import { reshape, settle } from "./tray";

interface TrayFieldsProps {
  tray: Tray;
  onCommit(tray: Tray): void;
  onPreview(tray: Tray | null): void;
}

export function TrayFields({ tray, onCommit, onPreview }: TrayFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Tray, min = 0.1, unit = "mm") => (
    <NumberField
      key={label}
      label={label}
      min={min}
      unit={unit}
      step={unit === "mm" ? undefined : 1}
      value={value}
      onCommit={(next) => onCommit(settle(tray, update(next)))}
      onPreview={(next) => onPreview(next === null ? null : settle(tray, update(next)))}
    />
  );
  const { plan, dividers } = tray;
  return (
    <>
      <Segmented
        label="바닥"
        value={plan.type}
        options={PLANS}
        onChange={(type) => onCommit({ ...tray, plan: reshape(plan, type) })}
      />
      <PlanFields
        plan={plan}
        onCommit={(next) => onCommit({ ...tray, plan: next })}
        onPreview={(next) => onPreview(next && { ...tray, plan: next })}
      />
      {field("높이", tray.heightMm, (heightMm) => ({ ...tray, heightMm }))}
      {field("벽 기울기", tray.leanDeg, (leanDeg) => ({ ...tray, leanDeg }), -60, "°")}
      {field("벽 두께", tray.wallMm, (wallMm) => ({ ...tray, wallMm }))}
      {field("바닥 두께", tray.floorMm, (floorMm) => ({ ...tray, floorMm }))}
      {field("입구 둥글기", tray.lipMm, (lipMm) => ({ ...tray, lipMm }), 0)}
      {field("안쪽 구석 둥글기", tray.filletMm, (filletMm) => ({ ...tray, filletMm }), 0)}
      {field("밑 모서리 둥글기", tray.edgeMm, (edgeMm) => ({ ...tray, edgeMm }), 0)}
      {dividers && (
        <>
          <h3 className="divide">칸막이</h3>
          {field("바닥 밑에서 높이", dividers.heightMm, (heightMm) => ({ ...tray, dividers: { ...dividers, heightMm } }))}
          {field("두께", dividers.thicknessMm, (thicknessMm) => ({ ...tray, dividers: { ...dividers, thicknessMm } }))}
          {field("칸 구석 둥글기", dividers.cornerMm, (cornerMm) => ({ ...tray, dividers: { ...dividers, cornerMm } }), 0)}
        </>
      )}
    </>
  );
}
