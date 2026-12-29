import type { Measured } from "./measure";

interface MeasurePanelProps {
  measured: Measured | null;
  /** 완성 크기에 곱하면 성형 크기가 된다. 실제 크기를 재고 있으면 null. */
  forming: number | null;
}

/** 잰 값을 완성 크기와 성형 크기로 보여 준다. */
export function MeasurePanel({ measured, forming }: MeasurePanelProps) {
  if (!measured) {
    return (
      <div className="measure">
        <strong>재기</strong>
        <p className="hint">기물을 누르면 그 자리의 두께를 잽니다. 한 곳을 더 누르면 두 점 사이의 거리를 잽니다.</p>
      </div>
    );
  }
  const { points, distance } = measured;
  const rows: [string, number | null][] = distance
    ? [
        ["두 점 거리", distance.directMm],
        ["수평 거리", distance.levelMm],
        ["높이 차", distance.riseMm],
        ["첫 점 두께", points[0].wallMm],
        ["둘째 점 두께", points[1].wallMm],
      ]
    : [
        ["두께", points[0].wallMm],
        ["바닥에서 높이", points[0].heightMm],
      ];
  const mm = (value: number | null, scale: number) => (value === null ? "–" : (value * scale).toFixed(1));
  return (
    <div className="measure facts" role="status">
      <table>
        <thead>
          <tr>
            <th scope="col">mm</th>
            <th scope="col">{forming === null ? "실제" : "완성"}</th>
            {forming !== null && <th scope="col">성형</th>}
          </tr>
        </thead>
        <tbody>
          {rows.map(([name, value], i) => (
            <tr key={name} className={i === 0 ? "strong" : undefined}>
              <th scope="row">{name}</th>
              <td>{mm(value, 1)}</td>
              {forming !== null && <td>{mm(value, forming)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {!distance && <p className="hint">한 곳을 더 누르면 거리를 잽니다.</p>}
    </div>
  );
}
