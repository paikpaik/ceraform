import { useEffect, useState } from "react";
import { checkShape } from "../../bridge/commands";
import type { ShapeCheck as Report } from "../../bridge/model";

/** 벽 두께와 표면 겹침 점검. 시간이 걸리므로 손을 멈춘 뒤에 한 번 계산한다. */
export function ShapeCheck({ id, revision, minWallMm }: { id: string; revision: number; minWallMm: number }) {
  const [report, setReport] = useState<Report | null>(null);

  useEffect(() => {
    let stale = false;
    setReport(null);
    const timer = setTimeout(() => {
      checkShape(id).then(
        (next) => !stale && setReport(next),
        () => {}, // 그 사이 바뀌거나 지워진 객체
      );
    }, 700);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [id, revision]);

  if (!report) return <p className="hint">형상을 점검하는 중…</p>;
  const { thinnestMm, thinnestHeightMm, selfIntersecting } = report;
  const thin = thinnestMm !== null && thinnestMm < minWallMm - 0.1;
  return (
    <dl className="measurements">
      {thinnestMm !== null && (
        <>
          <dt>가장 얇은 벽 (완성 크기)</dt>
          <dd role={thin ? "alert" : undefined}>
            {thinnestMm.toFixed(1)} mm · 바닥에서 {thinnestHeightMm!.toFixed(0)} mm 높이
          </dd>
        </>
      )}
      {selfIntersecting && (
        <dd role="alert">표면이 서로 뚫고 지나가는 곳이 있습니다. 다듬기로 펴거나 실행 취소해 주세요.</dd>
      )}
    </dl>
  );
}
