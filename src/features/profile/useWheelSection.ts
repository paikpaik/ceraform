import { useEffect, useState } from "react";
import { wheelSection } from "../../bridge/commands";
import type { Wheel, WheelSection } from "../../bridge/model";

/** Rust가 만든 실제 단면. 만들 수 없는 모양이면 마지막으로 만든 단면을 유지한다. */
export function useWheelSection(wheel: Wheel): WheelSection | null {
  const [section, setSection] = useState<WheelSection | null>(null);
  const key = JSON.stringify(wheel);
  useEffect(() => {
    let stale = false;
    wheelSection(JSON.parse(key) as Wheel).then(
      (next) => !stale && setSection(next),
      () => {}, // 이유는 3D 보기가 알린다.
    );
    return () => {
      stale = true;
    };
  }, [key]);
  return section;
}
