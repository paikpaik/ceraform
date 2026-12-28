import { useEffect, useState } from "react";
import { inspectObject } from "../../bridge/commands";
import type { Inspection, Size } from "../../bridge/model";

const mm = (value: number) => value.toFixed(1);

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
  const { finished, forming, coils } = report;
  return (
    <div className="facts">
      {report.trappedVoids > 0 && (
        <p role="alert">
          막힌 빈 공간이 {report.trappedVoids}곳 있습니다. 소성할 때 터질 수 있으니 공기구멍을 뚫어 주세요.
        </p>
      )}
      {report.spillsAtMm !== null && (
        <p role="alert">
          입구보다 낮은 높이 {Math.round(report.spillsAtMm)} mm에서 넘칩니다. 물대 끝이나 벽의 구멍 높이를 확인해
          주세요.
        </p>
      )}
      <table>
        <thead>
          <tr>
            <th scope="col">mm</th>
            <th scope="col">너비</th>
            <th scope="col">깊이</th>
            <th scope="col">높이</th>
          </tr>
        </thead>
        <tbody>
          <SizeRow name="성형" size={forming} strong />
          <SizeRow name="완성" size={finished} />
        </tbody>
      </table>
      <dl>
        {report.capacityMl !== null && (
          <div>
            <dt>가득 채운 용량</dt>
            <dd>{Math.round(report.capacityMl)} ml</dd>
          </div>
        )}
        <div>
          <dt>젖은 점토</dt>
          <dd title={`${report.clayVolumeCm3.toFixed(1)} cm³`}>{Math.round(report.clayMassG)} g</dd>
        </div>
        {coils && (
          <div>
            <dt>코일</dt>
            <dd>
              지름 {mm(coils.diameterMm)} mm, {coils.lengthsMm.length}줄,{" "}
              {(coils.lengthsMm.reduce((a, b) => a + b, 0) / 1000).toFixed(2)} m
            </dd>
          </div>
        )}
      </dl>
      {coils && (
        <details>
          <summary>줄별 코일 길이 (성형 크기, 아래부터)</summary>
          <ol>
            {coils.lengthsMm.map((length, i) => (
              <li key={i}>{Math.round(length)} mm</li>
            ))}
          </ol>
        </details>
      )}
    </div>
  );
}

function SizeRow({ name, size, strong }: { name: string; size: Size; strong?: boolean }) {
  return (
    <tr className={strong ? "strong" : undefined}>
      <th scope="row">{name}</th>
      <td>{mm(size.width)}</td>
      <td>{mm(size.depth)}</td>
      <td>{mm(size.height)}</td>
    </tr>
  );
}
