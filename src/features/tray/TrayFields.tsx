import type { Plan, Tray } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { reshape, settle } from "./tray";

interface TrayFieldsProps {
  tray: Tray;
  onCommit(tray: Tray): void;
  onPreview(tray: Tray | null): void;
}

const PLANS: { value: Plan["type"]; label: string }[] = [
  { value: "rectangle", label: "사각" },
  { value: "polygon", label: "다각" },
  { value: "ellipse", label: "타원" },
  { value: "drawn", label: "직접" },
];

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
  const size = (label: string, value: number, update: (value: number) => Plan, min?: number, unit?: string) =>
    field(label, value, (next) => ({ ...tray, plan: update(next) }), min, unit);
  const { plan, dividers } = tray;
  return (
    <>
      <Segmented
        label="바닥"
        value={plan.type}
        options={PLANS}
        onChange={(type) => onCommit({ ...tray, plan: reshape(plan, type) })}
      />
      {plan.type === "polygon" && (
        <>
          {size("면 수", plan.sides, (sides) => ({ ...plan, sides: Math.round(sides) }), 3, "면")}
          {size("마주 보는 변 사이", plan.diameterMm, (diameterMm) => ({ ...plan, diameterMm }))}
        </>
      )}
      {(plan.type === "rectangle" || plan.type === "ellipse") && (
        <>
          {size("너비", plan.widthMm, (widthMm) => ({ ...plan, widthMm }))}
          {size("깊이", plan.depthMm, (depthMm) => ({ ...plan, depthMm }))}
        </>
      )}
      {plan.type !== "ellipse" && size("모서리 둥글기", plan.cornerMm, (cornerMm) => ({ ...plan, cornerMm }), 0)}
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
