import { useEffect, useState } from "react";
import { inspectObject } from "../../bridge/commands";
import type { Inspection, Size } from "../../bridge/model";
import { inspectionCautions } from "./cautions";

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
  const varied = coils !== null && rangeOf(coils.diametersMm).includes("–");
  return (
    <div className="facts">
      {inspectionCautions(report).map(({ label, text }) => (
        <p role="alert" key={label}>
          {text}
        </p>
      ))}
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
        {report.tipsAtDeg !== null && (
          <div>
            <dt>넘어지는 기울기</dt>
            <dd>{Math.floor(report.tipsAtDeg)}°</dd>
          </div>
        )}
        {coils && (
          <div>
            <dt>코일</dt>
            <dd>
              지름 {rangeOf(coils.diametersMm)} mm, {coils.lengthsMm.length}줄,{" "}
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
              <li key={i}>
                {Math.round(length)} mm{varied && <small> · 굵기 {mm(coils.diametersMm[i])}</small>}
              </li>
            ))}
          </ol>
        </details>
      )}
    </div>
  );
}

/** 굵기가 다르면 가장 가는 줄과 굵은 줄. */
function rangeOf(sizes: number[]) {
  const [low, high] = [mm(Math.min(...sizes)), mm(Math.max(...sizes))];
  return low === high ? low : `${low}–${high}`;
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
