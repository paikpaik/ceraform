import { useEffect, useState } from "react";
import { inspectObject } from "../../bridge/commands";
import type { Inspection, Size } from "../../bridge/model";

/** 이보다 조금 기울어 넘어지면 알린다. 살짝 부딪히거나 고르지 않은 바닥에서도 위태로운 정도다. */
const UNSTEADY_DEG = 12;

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
      {report.tipsAtDeg !== null && report.tipsAtDeg < UNSTEADY_DEG && (
        <p role="alert">
          {report.tipsAtDeg < 1
            ? "무게중심이 다리 밖에 있어 서지 못합니다."
            : `${Math.floor(report.tipsAtDeg)}°만 기울어도 넘어집니다.`}{" "}
          다리를 바깥으로 옮기거나 벌리고, 두 개면 개수를 늘려 주세요.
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
