import { useRef, useState } from "react";
import { fitWheel, keepWheelSizes } from "../../bridge/commands";
import type { Wheel, WheelMeasure } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { useWheelSection } from "../profile/useWheelSection";

interface WheelFieldsProps {
  wheel: Wheel;
  onCommit(wheel: Wheel): void;
  onPreview(wheel: Wheel | null): void;
}

export function WheelFields({ wheel, onCommit, onPreview }: WheelFieldsProps) {
  const section = useWheelSection(wheel);
  const [problem, setProblem] = useState<string | null>(null);
  // 늦게 도착한 미리보기가 확정한 값을 덮지 않게 한다.
  const turn = useRef(0);

  const measured = (label: string, measure: WheelMeasure, value: number) => {
    const fit = async (next: number, use: (wheel: Wheel) => void) => {
      const mine = ++turn.current;
      try {
        const fitted = await fitWheel(wheel, measure, next);
        if (mine !== turn.current) return;
        setProblem(null);
        use(fitted);
      } catch (reason) {
        if (mine !== turn.current) return;
        setProblem(String(reason));
        onPreview(null);
      }
    };
    return (
      <NumberField
        key={measure}
        label={label}
        min={1}
        value={value}
        onCommit={(next) => void fit(next, onCommit)}
        onPreview={(next) => {
          if (next !== null) return void fit(next, onPreview);
          turn.current++;
          setProblem(null);
          onPreview(null);
        }}
      />
    );
  };
  const field = (
    label: string,
    value: number,
    update: (value: number) => Wheel,
    { min = 0.1, max = Infinity, unit = "mm", step = 0.1 } = {},
  ) => {
    const keep = async (next: number, use: (wheel: Wheel) => void) => {
      const mine = ++turn.current;
      const kept = await keepWheelSizes(wheel, update(Math.min(max, Math.max(min, next))));
      if (mine === turn.current) use(kept);
    };
    return (
      <NumberField
        key={label}
        label={label}
        min={min}
        unit={unit}
        step={step}
        value={value}
        onCommit={(next) => void keep(next, onCommit)}
        onPreview={(next) => {
          if (next !== null) return void keep(next, onPreview);
          turn.current++;
          onPreview(null);
        }}
      />
    );
  };

  const { foot, lip } = wheel;
  return (
    <>
      {section && (
        <>
          {measured("높이", "height", section.heightMm)}
          {measured("입구 지름", "rim", section.rimMm)}
          {section.belly && measured("몸통 지름", "belly", section.belly.diameterMm)}
          {measured(foot ? "굽 지름" : "바닥 지름", "base", section.baseMm)}
          {problem && <p role="alert">{problem}</p>}
        </>
      )}
      <label className="check">
        <input
          type="checkbox"
          checked={foot !== null}
          onChange={(event) =>
            onCommit({
              ...wheel,
              foot: event.target.checked
                ? { diameterMm: Math.round((section?.baseMm ?? 60) * 0.9), widthMm: 5, heightMm: 5 }
                : null,
            })
          }
        />
        굽 깎기
      </label>
      {foot && (
        <>
          {field("굽 높이", foot.heightMm, (heightMm) => ({ ...wheel, foot: { ...foot, heightMm } }))}
          {field("굽 폭", foot.widthMm, (widthMm) => ({ ...wheel, foot: { ...foot, widthMm } }))}
        </>
      )}
      {wheel.inner ? (
        <p className="hint">안쪽 선을 직접 고친 상태입니다. 벽과 바닥 두께는 단면 편집기의 안쪽 선에서 정합니다.</p>
      ) : (
        <>
          {field("벽 두께", wheel.wallMm, (wallMm) => ({ ...wheel, wallMm }))}
          {field("바닥 두께", wheel.floorMm, (floorMm) => ({ ...wheel, floorMm }))}
        </>
      )}
      {field("안쪽 바닥 둥글기", wheel.cornerMm, (cornerMm) => ({ ...wheel, cornerMm }), { min: 0 })}
      {field(
        "입술 둥글기",
        lip.roundness * 100,
        (percent) => ({ ...wheel, lip: { ...lip, roundness: percent / 100 } }),
        { min: 0, max: 100, unit: "%", step: 5 },
      )}
      {!wheel.inner &&
        field("입술 기울기 (+ 안쪽이 높음)", lip.tiltDeg, (tiltDeg) => ({ ...wheel, lip: { ...lip, tiltDeg } }), {
          min: -45,
          max: 45,
          unit: "°",
          step: 5,
        })}
    </>
  );
}
