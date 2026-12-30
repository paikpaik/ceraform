import type { Plan } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";

interface PlanFieldsProps {
  plan: Plan;
  onCommit(plan: Plan): void;
  onPreview(plan: Plan | null): void;
}

export const PLANS: { value: Plan["type"]; label: string }[] = [
  { value: "rectangle", label: "사각" },
  { value: "polygon", label: "다각" },
  { value: "ellipse", label: "타원" },
  { value: "drawn", label: "직접" },
];

/** 바닥 둘레의 크기와 모서리. */
export function PlanFields({ plan, onCommit, onPreview }: PlanFieldsProps) {
  const size = (label: string, value: number, update: (value: number) => Plan, min = 0.1, unit = "mm") => (
    <NumberField
      key={label}
      label={label}
      min={min}
      unit={unit}
      step={unit === "mm" ? undefined : 1}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null ? null : update(next))}
    />
  );
  return (
    <>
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
    </>
  );
}
