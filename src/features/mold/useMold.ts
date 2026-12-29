import { useEffect, useRef, useState } from "react";
import { moldReport } from "../../bridge/commands";
import type { Clay, Generator, Mold, MoldReport } from "../../bridge/model";

interface Result {
  report: MoldReport | null;
  problem: string | null;
}

const NONE: Result = { report: null, problem: null };

/** 몰드의 치수와 단면. 만들 수 없는 값이면 마지막으로 만든 것과 이유를 함께 준다. */
export function useMold(id: string | null, generator: Generator | null, mold: Mold | null, clay: Clay | null, bedMm: number): Result {
  const [result, setResult] = useState<Result & { id: string | null }>({ ...NONE, id: null });
  const key = generator && mold && clay ? JSON.stringify([generator, mold, clay, bedMm]) : null;
  // 끌면서 고치는 동안 요청이 쌓이지 않도록, 앞의 계산이 끝난 뒤 마지막 값만 보낸다.
  const running = useRef<Promise<unknown>>(Promise.resolve());
  useEffect(() => {
    if (!key) return;
    let stale = false;
    const [generator, mold, clay, bedMm] = JSON.parse(key) as [Generator, Mold, Clay, number];
    running.current = running.current.then(async () => {
      if (stale) return;
      try {
        const report = await moldReport(generator, mold, clay, bedMm);
        if (!stale) setResult({ id, report, problem: null });
      } catch (reason) {
        if (!stale) setResult((old) => ({ id, report: old.id === id ? old.report : null, problem: String(reason) }));
      }
    });
    return () => {
      stale = true;
    };
  }, [id, key]);
  return key && result.id === id ? result : NONE;
}
