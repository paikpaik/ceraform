import { useRef, useState, type PointerEvent } from "react";
import type { Freeform, Point, Vec3 } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { NumberField } from "../../components/NumberField";
import { RangeField } from "../../components/RangeField";
import { Segmented } from "../../components/Segmented";
import {
  edgeAt,
  edged,
  extentOf,
  gripIn,
  keptSize,
  MAX_RIBS,
  MAX_RINGS,
  MIN_RIBS,
  mirrored,
  moved,
  pairingOf,
  reshaped,
  ribChanged,
  ringAdded,
  ringHeight,
  ringLifted,
  ringRemoved,
  ringResized,
  ringSize,
  skinOf,
  type Frame,
  type Grip,
  type Mirror,
  type Span,
} from "./freeform";

interface FreeformEditorProps {
  shape: Freeform;
  /** 끄는 중이면 아직 확정하지 않은 모양. */
  shown: Freeform;
  grip: Grip;
  /** 한 번에 옮기는 묶음. */
  span: Span;
  mirror: Mirror | null;
  onGrip(grip: Grip): void;
  onSpan(span: Span): void;
  onMirror(mirror: Mirror | null): void;
  onPreview(shape: Freeform | null): void;
  onCommit(shape: Freeform): void;
}

interface PlaneProps extends Pick<FreeformEditorProps, "shape" | "shown" | "grip" | "span" | "mirror" | "onGrip" | "onPreview" | "onCommit"> {
  /** top은 위에서, front는 앞에서 본 모습. */
  view: "top" | "front";
}

const MARGIN = 0.12;
const snap = (from: number, by: number) => (Math.abs(by) < 0.5 ? from : Math.round(from + by));

function Plane({ view, shape, shown, grip, span, mirror, onGrip, onPreview, onCommit }: PlaneProps) {
  const svg = useRef<SVGSVGElement>(null);
  const [drag, setDrag] = useState<{ grip: Grip; from: Point } | null>(null);
  const top = view === "top";
  // 화면의 아래쪽이 +이므로 앞모습은 위아래를 뒤집어 그린다.
  const flat = (p: Vec3): Point => (top ? [p[0], p[2]] : [p[0], -p[1]]);
  const line = (points: Vec3[]) => `M${points.map((p) => flat(p).map((v) => v.toFixed(2)).join()).join("L")}`;

  // 끌고 있는 동안에는 보기 범위를 고정해 점이 손에서 벗어나지 않게 한다.
  const [x0, x1] = extentOf(shape, 0);
  const [low, high] = extentOf(shape, top ? 2 : 1);
  const [y0, y1] = top ? [low, high] : [-high, -low];
  const pad = Math.max(x1 - x0, y1 - y0, 20) * MARGIN;
  const frame = { x: x0 - pad, y: y0 - pad, width: x1 - x0 + 2 * pad, height: y1 - y0 + 2 * pad };
  const mark = Math.max(frame.width / 300, frame.height / 270);

  const locate = (event: PointerEvent): Point => {
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(svg.current!.getScreenCTM()!.inverse());
    return [at.x, at.y];
  };
  const draggedTo = (event: PointerEvent): Freeform | null => {
    if (!drag || drag.grip.point === null) return null;
    const at = locate(event);
    const [right, down] = [at[0] - drag.from[0], at[1] - drag.from[1]];
    const [x, y, z] = shape.rings[drag.grip.ring][drag.grip.point];
    const to: Vec3 = top ? [snap(x, right), y, snap(z, down)] : [snap(x, right), snap(y, -down), z];
    const next = reshaped(shape, { rings: moved(shape.rings, drag.grip, to, span) }, mirror, drag.grip.point);
    return JSON.stringify(next.rings) === JSON.stringify(shape.rings) ? null : next;
  };
  const release = (next: Freeform | null) => {
    if (!drag) return;
    setDrag(null);
    if (next) onCommit(next);
    else onPreview(null);
  };

  const { around, upward } = skinOf(shown);
  const near = top ? 1 : 2;
  // 앞에 있는 점이 위에 오도록 멀리 있는 것부터 그린다.
  const points = shown.rings[grip.ring].map((p, i) => ({ p, i })).sort((a, b) => a.p[near] - b.p[near]);
  return (
    <svg
      ref={svg}
      className="plane"
      aria-label={top ? "위에서 본 고리" : "앞에서 본 고리"}
      viewBox={`${frame.x} ${frame.y} ${frame.width} ${frame.height}`}
      onPointerMove={(event) => {
        const next = draggedTo(event);
        if (drag) onPreview(next);
      }}
      onPointerUp={(event) => release(draggedTo(event))}
      onPointerCancel={() => release(null)}
    >
      <path className="axis" strokeWidth={mark} d={`M${frame.x},0h${frame.width}M0,${frame.y}v${frame.height}`} />
      {!top && upward.map((points, i) => <path key={i} className={span === "rib" && i === grip.point ? "rib selected" : "rib"} strokeWidth={mark * (span === "rib" && i === grip.point ? 2 : 1)} d={line(points)} />)}
      {around.map((points, i) => (
        <g key={i} className={i === grip.ring ? "hoop selected" : "hoop"} onPointerDown={() => onGrip({ ring: i, point: null })}>
          <title>{`아래에서 ${i + 1}번째 고리`}</title>
          <path className="line" strokeWidth={mark * (i === grip.ring ? 2 : 1.2)} d={`${line(points)}Z`} />
          <path className="reach" strokeWidth={mark * 11} d={`${line(points)}Z`} />
        </g>
      ))}
      {points.map(({ p, i }) => {
        const [cx, cy] = flat(p);
        const behind = !top && p[2] < -0.5;
        return (
          <circle
            key={i}
            className={["point", (span === "ring" || i === grip.point) && "selected", behind && "behind"].filter(Boolean).join(" ")}
            cx={cx}
            cy={cy}
            r={mark * (behind ? 4 : 5.5)}
            strokeWidth={mark * 1.5}
            onPointerDown={(event) => {
              event.preventDefault();
              svg.current!.setPointerCapture(event.pointerId);
              onGrip({ ring: grip.ring, point: i });
              setDrag({ grip: { ring: grip.ring, point: i }, from: locate(event) });
            }}
          />
        );
      })}
      <text className="caption" x={frame.x + mark * 8} y={frame.y + mark * 17} fontSize={mark * 11}>
        {top ? "위에서" : "앞에서"}
      </text>
    </svg>
  );
}

const SPANS: { value: Span; label: string }[] = [
  { value: "point", label: "점" },
  { value: "ring", label: "고리" },
  { value: "rib", label: "세로줄" },
];
const MIRRORS: { value: string; label: string }[] = [
  { value: "none", label: "없음" },
  { value: "0", label: "좌우" },
  { value: "2", label: "앞뒤" },
];

/** 자유형 기물의 고리를 위와 앞에서 보며 고친다. */
export function FreeformEditor(props: FreeformEditorProps) {
  const { shape, span, mirror, onGrip, onSpan, onMirror, onPreview, onCommit } = props;
  const { rings } = shape;
  const grip = gripIn(rings, props.grip);
  const { ring, point } = grip;
  const [last, ribs] = [rings.length - 1, rings[0].length];
  const lead = point ?? 0;
  const change = (next: Partial<Frame>) => reshaped(shape, next, mirror, lead);
  const field = (label: string, value: number, update: (value: number) => Partial<Frame>, min?: number) => (
    <NumberField
      key={`${label}${ring}/${point}/${span}`}
      label={label}
      min={min}
      value={value}
      onCommit={(next) => onCommit(change(update(next)))}
      onPreview={(next) => onPreview(next === null || next < (min ?? -Infinity) ? null : change(update(next)))}
    />
  );
  const axis = (label: string, k: 0 | 1 | 2) => {
    const at = rings[ring][point!];
    return field(label, at[k], (next) => ({ rings: moved(rings, grip, at.map((v, i) => (i === k ? next : v)) as Vec3, span) }));
  };
  const edge = (label: string, way: "level" | "upright") => {
    const update = (value: number) => change(edged(shape, grip, span, way, value));
    return (
      <RangeField
        key={`${label}${ring}/${point}/${span}`}
        label={label}
        value={edgeAt(shape, grip, span, way)}
        onCommit={(value) => onCommit(update(value))}
        onPreview={(value) => onPreview(value === null ? null : update(value))}
      />
    );
  };

  const addRing = () => {
    const below = Math.min(ring, last - 1);
    onCommit(keptSize(shape, ringAdded(shape, below)));
    onGrip({ ring: below + 1, point });
  };
  const removeRing = () => {
    const next = ringRemoved(shape, ring);
    // 입구를 빼면 그 아래 고리가 새 입구가 되므로 높이가 줄어드는 것이 맞다.
    onCommit(ring === last ? { ...shape, ...next } : keptSize(shape, next));
    onGrip({ ring: Math.min(ring, last - 1), point });
  };
  const changeRib = (adding: boolean) => {
    onCommit(keptSize(shape, ribChanged(shape, lead, adding, mirror)));
    onGrip({ ring, point: null });
  };
  const setMirror = (value: string) => {
    const next = value === "none" ? null : (Number(value) as Mirror);
    if (next !== null) onCommit(keptSize(shape, mirrored(shape, next, pairingOf(shape, next), lead)));
    onMirror(next);
  };

  const name = ring === 0 ? "바닥 고리" : ring === last ? "입구 고리" : `${ring + 1}번째 고리`;
  const step = mirror === null ? 1 : 2;
  const picked = span === "ring" || point !== null;
  const planes = { ...props, grip };
  return (
    <section className="profile tall freeform">
      <Plane view="top" {...planes} />
      <Plane view="front" {...planes} />
      <div className="point-fields">
        <div>
          <Segmented label="끌 것" value={span} options={SPANS} onChange={onSpan} />
          <h3>
            {span === "rib" ? (point === null ? "세로줄" : `세로줄 ${point + 1}`) : name}
            {span === "point" && point !== null && <small> · 점 {point + 1}</small>}
          </h3>
          {!picked && (
            <p className="hint">{span === "rib" ? "점을 누르면 그 점이 든 세로줄을 고릅니다." : "선을 누르면 고리를, 점을 누르면 점을 고릅니다."}</p>
          )}
          {span === "point" && point !== null && (
            <>
              {axis("X", 0)}
              {ring > 0 && axis("높이", 1)}
              {axis("Z", 2)}
            </>
          )}
          {span === "ring" && (
            <>
              {field("너비", ringSize(shape, ring, 0), (next) => ({ rings: ringResized(shape, ring, 0, next) }), 1)}
              {field("깊이", ringSize(shape, ring, 2), (next) => ({ rings: ringResized(shape, ring, 2, next) }), 1)}
              {ring > 0 && field("높이", ringHeight(rings, ring), (next) => ({ rings: ringLifted(rings, ring, next) }))}
            </>
          )}
          {picked && span !== "rib" && ring > 0 && ring < last && edge("가로 날", "level")}
          {picked && span !== "ring" && edge("세로 날", "upright")}
        </div>
        <div>
          <Segmented
            label="대칭"
            value={mirror === null ? "none" : String(mirror)}
            options={MIRRORS}
            onChange={setMirror}
          />
          <div className="count">
            <h3>고리 {last + 1}개</h3>
            <div className="split">
              <button disabled={last + 1 >= MAX_RINGS} title={ring === last ? "입구 아래에 고리를 더합니다" : "고른 고리 위에 더합니다"} onClick={addRing}>
                <Icon name="add" size={14} />
                더하기
              </button>
              <button disabled={last < 2 || ring === 0} title={ring === 0 ? "바닥 고리는 뺄 수 없습니다" : "고른 고리를 뺍니다"} onClick={removeRing}>
                <Icon name="trash" size={14} />
                빼기
              </button>
            </div>
          </div>
          <div className="count">
            <h3>세로줄 {ribs}개</h3>
            <div className="split">
              <button disabled={point === null || ribs + step > MAX_RIBS} title="고른 점 옆에 세로줄을 더합니다" onClick={() => changeRib(true)}>
                <Icon name="add" size={14} />
                더하기
              </button>
              <button disabled={point === null || ribs - step < MIN_RIBS} title="고른 점이 든 세로줄을 뺍니다" onClick={() => changeRib(false)}>
                <Icon name="trash" size={14} />
                빼기
              </button>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
