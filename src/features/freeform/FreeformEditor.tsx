import { useRef, useState, type PointerEvent } from "react";
import type { Freeform, Point, Vec3 } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { extentOf, gripIn, moved, ringHeight, ringLifted, ringResized, ringSize, skinOf, type Grip, type Rings } from "./freeform";

interface FreeformEditorProps {
  shape: Freeform;
  /** 끄는 중이면 아직 확정하지 않은 모양. */
  shown: Freeform;
  grip: Grip;
  /** 점 하나가 아니라 고리를 통째로 옮긴다. */
  whole: boolean;
  onGrip(grip: Grip): void;
  onWhole(whole: boolean): void;
  onPreview(shape: Freeform | null): void;
  onCommit(shape: Freeform): void;
}

interface PlaneProps extends Pick<FreeformEditorProps, "shape" | "shown" | "grip" | "whole" | "onGrip" | "onPreview" | "onCommit"> {
  /** top은 위에서, front는 앞에서 본 모습. */
  view: "top" | "front";
}

const MARGIN = 0.12;
const snap = (from: number, by: number) => (Math.abs(by) < 0.5 ? from : Math.round(from + by));

function Plane({ view, shape, shown, grip, whole, onGrip, onPreview, onCommit }: PlaneProps) {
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
  const draggedTo = (event: PointerEvent): Rings | null => {
    if (!drag || drag.grip.point === null) return null;
    const at = locate(event);
    const [right, down] = [at[0] - drag.from[0], at[1] - drag.from[1]];
    const [x, y, z] = shape.rings[drag.grip.ring][drag.grip.point];
    const to: Vec3 = top ? [snap(x, right), y, snap(z, down)] : [snap(x, right), snap(y, -down), z];
    const next = moved(shape.rings, drag.grip, to, whole);
    return JSON.stringify(next) === JSON.stringify(shape.rings) ? null : next;
  };
  const release = (rings: Rings | null) => {
    if (!drag) return;
    setDrag(null);
    if (rings) onCommit({ ...shape, rings });
    else onPreview(null);
  };

  const { around, upward } = skinOf(shown.rings);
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
        const rings = draggedTo(event);
        if (drag) onPreview(rings && { ...shape, rings });
      }}
      onPointerUp={(event) => release(draggedTo(event))}
      onPointerCancel={() => release(null)}
    >
      <path className="axis" strokeWidth={mark} d={`M${frame.x},0h${frame.width}M0,${frame.y}v${frame.height}`} />
      {!top && upward.map((points, i) => <path key={i} className="rib" strokeWidth={mark} d={line(points)} />)}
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
            className={["point", (whole || i === grip.point) && "selected", behind && "behind"].filter(Boolean).join(" ")}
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

/** 자유형 기물의 고리를 위와 앞에서 보며 고친다. */
export function FreeformEditor(props: FreeformEditorProps) {
  const { shape, whole, onWhole, onPreview, onCommit } = props;
  const { rings } = shape;
  const grip = gripIn(rings, props.grip);
  const { ring, point } = grip;
  const field = (label: string, value: number, update: (value: number) => Rings, min?: number) => (
    <NumberField
      key={`${label}${ring}/${point}`}
      label={label}
      min={min}
      value={value}
      onCommit={(next) => onCommit({ ...shape, rings: update(next) })}
      onPreview={(next) => onPreview(next === null || next < (min ?? -Infinity) ? null : { ...shape, rings: update(next) })}
    />
  );
  const axis = (label: string, k: 0 | 1 | 2) => {
    const at = rings[ring][point!];
    return field(label, at[k], (next) => moved(rings, grip, at.map((v, i) => (i === k ? next : v)) as Vec3, false));
  };
  const planes = { ...props, grip };
  return (
    <section className="profile tall freeform">
      <Plane view="top" {...planes} />
      <Plane view="front" {...planes} />
      <div className="point-fields">
        <Segmented
          label="끌 것"
          value={whole ? "ring" : "point"}
          options={[
            { value: "point", label: "점 하나" },
            { value: "ring", label: "고리째" },
          ]}
          onChange={(value) => onWhole(value === "ring")}
        />
        <h3>
          {ring === 0 ? "바닥 고리" : ring === rings.length - 1 ? "입구 고리" : `${ring + 1}번째 고리`}
          {!whole && point !== null && <small> · 점 {point + 1}</small>}
        </h3>
        {!whole && point !== null ? (
          <>
            {axis("X", 0)}
            {ring > 0 && axis("높이", 1)}
            {axis("Z", 2)}
          </>
        ) : (
          <>
            {field("너비", ringSize(rings, ring, 0), (next) => ringResized(rings, ring, 0, next), 1)}
            {field("깊이", ringSize(rings, ring, 2), (next) => ringResized(rings, ring, 2, next), 1)}
            {ring > 0 && field("높이", ringHeight(rings, ring), (next) => ringLifted(rings, ring, next))}
          </>
        )}
        <p className="hint">선을 누르면 그 고리를 고릅니다. 점은 입체 화면에서도 끌 수 있습니다.</p>
      </div>
    </section>
  );
}
