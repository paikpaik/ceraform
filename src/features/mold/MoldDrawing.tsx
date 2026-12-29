import type { MoldSection, Point } from "../../bridge/model";

/** 회전축을 지나는 몰드 단면. 치수는 실제 몰드 크기다. */
export function MoldDrawing({ section }: { section: MoldSection }) {
  const { cavity, halfWidthMm: w, heightMm: height, floorMm: floor, trimMm: trim, hasBase, keys, keyMm } = section;
  // 치수 글자가 들어갈 자리까지 포함해 화면 비율과 상관없이 모두 보이게 한다.
  const unit = Math.max((2 * w) / 460, height / 250);
  const [side, above, below] = [120 * unit, 14 * unit, 26 * unit];
  const path = (points: Point[]) => `M${points.map(([x, y]) => `${x},${-y}`).join("L")}Z`;
  const whole = path([...cavity, ...[...cavity].reverse().map(([x, y]): Point => [-x, y])]);
  const block = path([[-w, 0], [w, 0], [w, height], [-w, height]]);
  const rim = cavity.find(([, y]) => Math.abs(y - trim) < 1e-6)?.[0] ?? w;
  const tall = (x: number, from: number, to: number, text: string, left = false) => (
    <>
      <path d={`M${x},${-from}V${-to}m${-3 * unit},0h${6 * unit}M${x - 3 * unit},${-from}h${6 * unit}`} />
      <text x={x + (left ? -6 : 6) * unit} y={-(from + to) / 2 + 4 * unit} textAnchor={left ? "end" : "start"}>
        {text}
      </text>
    </>
  );
  return (
    <section className="profile tall">
      <svg
        role="img"
        aria-label="몰드 단면"
        viewBox={`${-w - side} ${-height - above} ${2 * (w + side)} ${height + above + below}`}
      >
        <defs>
          <pattern id="plaster" width={6 * unit} height={6 * unit} patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <path className="hatch" d={`M0,0V${6 * unit}`} strokeWidth={unit} />
          </pattern>
        </defs>
        <path className="plaster" fillRule="evenodd" d={block + whole} />
        <path className="plaster-edge" fill="url(#plaster)" fillRule="evenodd" strokeWidth={unit} d={block + whole} />
        {hasBase && (
          <path className="parting" strokeWidth={unit * 1.5} d={[-1, 1].map((s) => `M${s * w},${-floor}H${s * contact(cavity, floor)}`).join("")} />
        )}
        {keys.map(([x, y]) => (
          <circle key={`${x},${y}`} className="key" cx={x} cy={-y} r={keyMm / 2} strokeWidth={unit} />
        ))}
        <path className="axis" strokeWidth={unit} d={`M0,${-height - 8 * unit}V${8 * unit}`} />
        <path className="trim" strokeWidth={unit * 1.5} strokeDasharray={`${5 * unit} ${4 * unit}`} d={`M${-rim},${-trim}H${rim}`} />
        <g className="dimensions" strokeWidth={unit * 0.7} fontSize={11 * unit}>
          {2 * rim > 110 * unit && (
            <text className="trim-label" x={0} y={-trim + 14 * unit} textAnchor="middle">
              입구 자르는 선
            </text>
          )}
          {tall(w + 12 * unit, floor, trim, `기물 ${(trim - floor).toFixed(1)}`)}
          {height - trim > 0 && tall(w + 12 * unit, trim, height, `스페어 ${(height - trim).toFixed(1)}`)}
          {tall(-w - 12 * unit, 0, height, `높이 ${height.toFixed(1)}`, true)}
          <path d={`M${-w},${10 * unit}H${w}m0,${-3 * unit}v${6 * unit}M${-w},${7 * unit}v${6 * unit}`} />
          <text x={0} y={22 * unit} textAnchor="middle">
            너비 {(2 * w).toFixed(1)}
          </text>
        </g>
      </svg>
      <div className="point-fields">
        <h3>몰드 단면 (실제 크기)</h3>
        <p className="hint">점토 수축률만큼 키운 기물에 석고를 둘렀습니다. 점선은 떼어 낸 뒤 입구를 자르는 높이, 동그라미는 앞뒤를 맞추는 정렬 키입니다.</p>
      </div>
    </section>
  );
}

/** 바닥 파트의 윗면에서 기물이 닿는 곳의 바깥 반지름. */
const contact = (cavity: Point[], floor: number) =>
  Math.max(0, ...cavity.filter(([, y]) => Math.abs(y - floor) < 1e-6).map(([x]) => x));
