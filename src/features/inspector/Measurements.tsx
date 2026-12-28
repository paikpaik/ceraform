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
      {report.trappedVoids > 0 && (
        <dd role="alert">
          막힌 빈 공간이 {report.trappedVoids}곳 있습니다. 소성할 때 터질 수 있으니 공기구멍을 뚫어 주세요.
        </dd>
      )}
      <dt>완성 크기 (너비×깊이×높이)</dt>
      <dd>{size(report.finished)} mm</dd>
      <dt>성형 크기 (너비×깊이×높이)</dt>
      <dd className="strong">{size(report.forming)} mm</dd>
      <dt>필요한 점토 (젖은 상태)</dt>
      <dd>
        {report.clayVolumeCm3.toFixed(1)} cm³ · 약 {Math.round(report.clayMassG)} g
      </dd>
      {report.capacityMl !== null && (
        <>
          <dt>완성 용량 (가득)</dt>
          <dd>{Math.round(report.capacityMl)} ml</dd>
          {report.spillsAtMm !== null && (
            <dd role="alert">
              입구보다 낮은 높이 {Math.round(report.spillsAtMm)} mm에서 넘칩니다. 물대 끝이나 벽의 구멍 높이를
              확인해 주세요.
            </dd>
          )}
        </>
      )}
      {report.coils && (
        <>
          <dt>코일 (성형 크기)</dt>
          <dd>
            지름 {mm(report.coils.diameterMm)} mm · {report.coils.lengthsMm.length}줄 · 모두{" "}
            {(report.coils.lengthsMm.reduce((a, b) => a + b, 0) / 1000).toFixed(2)} m
            <details>
              <summary>줄별 길이 (아래부터)</summary>
              <ol>
                {report.coils.lengthsMm.map((length, i) => (
                  <li key={i}>{Math.round(length)} mm</li>
                ))}
              </ol>
            </details>
          </dd>
        </>
      )}
    </dl>
  );
}
