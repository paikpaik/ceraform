import { useEffect, useState } from "react";
import { moldReport } from "../../bridge/commands";
import type { Clay, Generator, Mold, MoldReport } from "../../bridge/model";

interface Result {
  report: MoldReport | null;
  problem: string | null;
}

const NONE: Result = { report: null, problem: null };

/** 몰드의 치수와 단면. 만들 수 없는 값이면 마지막으로 만든 것과 이유를 함께 준다. */
export function useMold(id: string | null, generator: Generator | null, mold: Mold | null, clay: Clay | null): Result {
  const [result, setResult] = useState<Result & { id: string | null }>({ ...NONE, id: null });
  const key = generator && mold && clay ? JSON.stringify([generator, mold, clay]) : null;
  useEffect(() => {
    if (!key) return;
    let stale = false;
    const [generator, mold, clay] = JSON.parse(key) as [Generator, Mold, Clay];
    moldReport(generator, mold, clay).then(
      (report) => !stale && setResult({ id, report, problem: null }),
      (reason) => !stale && setResult((old) => ({ id, report: old.id === id ? old.report : null, problem: String(reason) })),
    );
    return () => {
      stale = true;
    };
  }, [id, key]);
  return key && result.id === id ? result : NONE;
}
