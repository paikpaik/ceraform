import { useEffect, useState } from "react";
import { inspectObject } from "../../bridge/commands";
import type { Inspection, Size } from "../../bridge/model";

const mm = (value: number) => value.toFixed(1);
const size = ({ width, depth, height }: Size) => `${mm(width)} × ${mm(depth)} × ${mm(height)}`;

export function Measurements({ id, revision }: { id: string; revision: number }) {
  const [report, setReport] = useState<Inspection | null>(null);

  useEffect(() => {
    let stale = false;
    inspectObject(id).then(
      (next) => !stale && setReport(next),
      // 그 사이 삭제된 객체 등. 틀린 값을 남기지 않는다.
      () => !stale && setReport(null),
    );
    return () => {
      stale = true;
    };
  }, [id, revision]);

  if (!report) return null;
  return (
    <dl className="measurements">
      <dt>완성 크기 (너비×깊이×높이)</dt>
      <dd>{size(report.finished)} mm</dd>
      <dt>성형 크기 (너비×깊이×높이)</dt>
      <dd className="strong">{size(report.forming)} mm</dd>
      <dt>필요한 점토 (젖은 상태)</dt>
      <dd>
        {report.formingVolumeCm3.toFixed(1)} cm³ · 약 {Math.round(report.clayMassG)} g
      </dd>
      {report.capacityMl !== null && (
        <>
          <dt>완성 용량 (가득)</dt>
          <dd>{Math.round(report.capacityMl)} ml</dd>
        </>
      )}
    </dl>
  );
}
