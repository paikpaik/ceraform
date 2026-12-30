import { useEffect, useState } from "react";
import { coilView } from "../../bridge/commands";
import type { Coil, CoilRowView } from "../../bridge/model";

/** 옆에서 본 코일 줄. 만들 수 없는 모양이면 마지막으로 만든 것을 유지한다. */
export function useCoilRows(coil: Coil): CoilRowView[] {
  const [rows, setRows] = useState<CoilRowView[]>([]);
  const key = JSON.stringify(coil);
  useEffect(() => {
    let stale = false;
    coilView(JSON.parse(key) as Coil).then(
      (next) => !stale && setRows(next),
      () => {}, // 이유는 3D 보기가 알린다.
    );
    return () => {
      stale = true;
    };
  }, [key]);
  return rows;
}
