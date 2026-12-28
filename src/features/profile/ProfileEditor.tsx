import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { NumberField } from "../../components/NumberField";
import type { Point } from "../../bridge/model";
import { smoothSpans, spanMiddle } from "./curve";

interface ProfileEditorProps {
  /**
   * outline: 위에서 본 닫힌 윤곽(아래가 +Z), path와 spout: 옆에서 본 열린 경로(위가 +Y),
   * wall: 회전축에서 잰 [반지름, 높이] 벽 중심선
   */
  kind: "outline" | "path" | "spout" | "wall";
  points: Point[];
  onPreview(points: Point[] | null): void;
  onCommit(points: Point[]): void;
}

const TEXT = {
  outline: { title: "판 윤곽 (위에서 본 모습)", label: "판 윤곽 편집기", axes: ["X", "Z"] },
  spout: { title: "물대 경로 (왼쪽 끝이 뿌리)", label: "물대 경로 편집기", axes: ["X", "Y"] },
  path: { title: "손잡이 경로 (옆에서 본 모습)", label: "손잡이 경로 편집기", axes: ["X", "Y"] },
  wall: { title: "벽 중심선 (옆에서 본 단면)", label: "벽 중심선 편집기", axes: ["반지름", "높이"] },
} as const;

const SNAP = 1;
const snap = (value: number) => Math.round(value / SNAP) * SNAP;

const smoothPath = (points: Point[]) =>
  smoothSpans(points)
    .map(({ from, c1, c2, to }, i) => `${i ? "" : `M${from.join()}`}C${c1.join()} ${c2.join()} ${to.join()}`)
    .join("");

function frameOf(points: Point[]) {
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const pad = Math.max(x1 - x0, y1 - y0, 20) * 0.2;
  return { x: x0 - pad, y: y0 - pad, width: x1 - x0 + 2 * pad, height: y1 - y0 + 2 * pad };
}

export function ProfileEditor({ kind, points, onPreview, onCommit }: ProfileEditorProps) {
  const svg = useRef<SVGSVGElement>(null);
  const [drag, setDrag] = useState<{ index: number; points: Point[] } | null>(null);
  const [selected, setSelected] = useState<number | null>(null);

  const closed = kind === "outline";
  // 화면의 아래쪽이 +이므로 옆모습은 위아래를 뒤집어 그린다.
  const flip = closed ? 1 : -1;
  const toView = ([x, y]: Point): Point => [x, y * flip];
  const shown = (drag?.points ?? points).map(toView);
  // 끌고 있는 동안에는 보기 범위를 고정해 점이 손에서 벗어나지 않게 한다.
  // 벽은 회전축(x=0)에서 떨어진 거리가 중요하므로 축도 함께 보여 준다.
  const reference = kind === "wall" ? [...points, [0, points[0][1]] as Point] : points;
  const frame = frameOf(reference.map(toView));
  const unit = Math.max(frame.width / 520, frame.height / 180);
  const minimum = closed ? 3 : 2;
  const active = selected !== null && selected < points.length ? selected : null;

  const locate = (event: PointerEvent): Point => {
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(
      svg.current!.getScreenCTM()!.inverse(),
    );
    return [snap(at.x), snap(at.y) * flip];
  };
  const startDrag = (event: PointerEvent, index: number, current: Point[]) => {
    event.preventDefault();
    svg.current!.setPointerCapture(event.pointerId);
    svg.current!.focus();
    setSelected(index);
    setDrag({ index, points: current });
  };
  const moveDrag = (event: PointerEvent) => {
    if (!drag) return;
    const next = drag.points.map((p, i) => (i === drag.index ? locate(event) : p));
    setDrag({ ...drag, points: next });
    onPreview(next);
  };
  const endDrag = (commit: boolean) => {
    if (!drag) return;
    setDrag(null);
    const changed = JSON.stringify(drag.points) !== JSON.stringify(points);
    if (commit && changed) onCommit(drag.points);
    else onPreview(null);
  };
  const remove = () => {
    if (active === null || points.length <= minimum) return;
    setSelected(null);
    onCommit(points.filter((_, i) => i !== active));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Delete" || event.key === "Backspace") {
      event.stopPropagation(); // 객체 삭제로 이어지지 않게 한다.
      remove();
    }
    if (event.key === "Escape") endDrag(false);
  };

  // 점을 추가해도 모양이 거의 그대로이도록 선 위에 놓는다.
  const middles: Point[] = closed
    ? points.map((a, i) => {
        const b = points[(i + 1) % points.length];
        return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      })
    : smoothSpans(points).map(spanMiddle);
  const setAxis = (axis: 0 | 1) => (value: number) =>
    onCommit(points.map((p, i) => (i !== active ? p : axis ? [p[0], value] : [value, p[1]])));

  return (
    <section className="profile">
      <svg
        ref={svg}
        tabIndex={0}
        aria-label={TEXT[kind].label}
        viewBox={`${frame.x} ${frame.y} ${frame.width} ${frame.height}`}
        onPointerMove={moveDrag}
        onPointerUp={() => endDrag(true)}
        onPointerCancel={() => endDrag(false)}
        onKeyDown={onKeyDown}
      >
        <path
          className="axis"
          strokeWidth={unit}
          d={`M${frame.x},0h${frame.width}M0,${frame.y}v${frame.height}`}
        />
        <path
          className={closed ? "shape closed" : "shape"}
          strokeWidth={unit * 2}
          d={closed ? `M${shown.map((p) => p.join()).join("L")}Z` : smoothPath(shown)}
        />
        {!drag &&
          middles.map((at, i) => {
            const middle: Point = [snap(at[0]), snap(at[1])];
            const [cx, cy] = toView(at);
            return (
              <circle
                key={`add-${i}`}
                className="add"
                cx={cx}
                cy={cy}
                r={unit * 4}
                strokeWidth={unit}
                onPointerDown={(event) =>
                  startDrag(event, i + 1, [...points.slice(0, i + 1), middle, ...points.slice(i + 1)])
                }
              >
                <title>점 추가</title>
              </circle>
            );
          })}
        {shown.map(([cx, cy], i) => (
          <circle
            key={i}
            className={i === (drag?.index ?? active) ? "point selected" : "point"}
            cx={cx}
            cy={cy}
            r={unit * 6}
            strokeWidth={unit * 1.5}
            onPointerDown={(event) => startDrag(event, i, points)}
          />
        ))}
      </svg>
      <div className="point-fields">
        <h2>{TEXT[kind].title}</h2>
        {active === null ? (
          <p className="hint">점을 끌어 옮기고, 작은 원을 눌러 점을 추가하세요.</p>
        ) : (
          <>
            <div className="grid-2">
              <NumberField key={`x${active}`} label={TEXT[kind].axes[0]} value={points[active][0]} onCommit={setAxis(0)} />
              <NumberField
                key={`y${active}`}
                label={TEXT[kind].axes[1]}
                value={points[active][1]}
                onCommit={setAxis(1)}
              />
            </div>
            <button disabled={points.length <= minimum} onClick={remove}>
              점 삭제
            </button>
          </>
        )}
      </div>
    </section>
  );
}
