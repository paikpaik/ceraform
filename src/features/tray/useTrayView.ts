import { useEffect, useState } from "react";
import { trayView } from "../../bridge/commands";
import type { Tray, TrayView } from "../../bridge/model";

/** 위에서 본 칸과 칸막이. 만들 수 없는 모양이면 마지막으로 만든 것을 유지한다. */
export function useTrayView(tray: Tray): TrayView | null {
  const [view, setView] = useState<TrayView | null>(null);
  const key = JSON.stringify(tray);
  useEffect(() => {
    let stale = false;
    trayView(JSON.parse(key) as Tray).then(
      (next) => !stale && setView(next),
      () => {}, // 이유는 3D 보기가 알린다.
    );
    return () => {
      stale = true;
    };
  }, [key]);
  return view;
}
