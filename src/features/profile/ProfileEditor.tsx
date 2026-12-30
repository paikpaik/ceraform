import { useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { NumberField } from "../../components/NumberField";
import type { Photo, Point } from "../../bridge/model";
import { smoothPath, smoothSpans, spanAt } from "./curve";

interface ProfileEditorProps {
  /**
   * outline과 base: 위에서 본 닫힌 윤곽(아래가 +Z), path와 spout: 옆에서 본 열린 경로(위가 +Y),
   * wall: 회전축에서 잰 [반지름, 높이] 벽 중심선, outer와 inner: 물레 기물의 바깥 선과 안쪽 선
   */
  kind: "outline" | "base" | "path" | "spout" | "wall" | "outer" | "inner";
  points: Point[];
  /** 배경에 그릴 기물의 단면. 회전축의 양쪽에 그린다. */
  section?: Point[];
  /** 단면 뒤에 깔 사진. */
  photo?: { url: string; matrix: Photo["matrix"] } | null;
  /** 단면 위에 겹쳐 그릴 치수. unit은 화면의 약 1픽셀이다. */
  overlay?(unit: number): ReactNode;
  /** 보기 범위에 함께 넣을 점. */
  extent?: Point[];
  /** 옮긴 점을 갈 수 있는 자리로 고친다. */
  constrain?(point: Point, index: number): Point;
  children?: ReactNode;
  onPreview(points: Point[] | null): void;
  onCommit(points: Point[]): void;
}

const TEXT = {
  outline: { title: "판 윤곽 (위에서 본 모습)", label: "판 윤곽 편집기", axes: ["X", "Z"] },
  base: { title: "바닥 둘레 (첫 줄의 가운데)", label: "바닥 둘레 편집기", axes: ["X", "Z"] },
  spout: { title: "물대 경로 (왼쪽 끝이 뿌리)", label: "물대 경로 편집기", axes: ["X", "Y"] },
  path: { title: "손잡이 경로 (옆에서 본 모습)", label: "손잡이 경로 편집기", axes: ["X", "Y"] },
  outer: { title: "바깥 선 (굽 깎기 전)", label: "바깥 선 편집기", axes: ["반지름", "높이"] },
  inner: { title: "안쪽 선", label: "안쪽 선 편집기", axes: ["반지름", "높이"] },
  wall: { title: "벽 중심선 (옆에서 본 단면)", label: "벽 중심선 편집기", axes: ["반지름", "높이"] },
} as const;

const SNAP = 1;
const snap = (value: number) => Math.round(value / SNAP) * SNAP;

/** side는 양옆에만 더 두는 여백의 비율. */
function frameOf(points: Point[], margin: number, side: number) {
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const size = Math.max(x1 - x0, y1 - y0, 20);
  const [padX, padY] = [size * (margin + side), size * margin];
  return { x: x0 - padX, y: y0 - padY, width: x1 - x0 + 2 * padX, height: y1 - y0 + 2 * padY };
}

export function ProfileEditor(props: ProfileEditorProps) {
  const { kind, points, section, photo, overlay, extent = [], children, onPreview, onCommit } = props;
  const constrain = props.constrain ?? ((point: Point) => point);
  const svg = useRef<SVGSVGElement>(null);
  const [drag, setDrag] = useState<{ index: number; points: Point[] } | null>(null);
  const [selected, setSelected] = useState<number | null>(null);

  const closed = kind === "outline" || kind === "base";
  // 화면의 아래쪽이 +이므로 옆모습은 위아래를 뒤집어 그린다.
  const flip = closed ? 1 : -1;
  const toView = ([x, y]: Point): Point => [x, y * flip];
  const shown = (drag?.points ?? points).map(toView);
  // 끌고 있는 동안에는 보기 범위를 고정해 점이 손에서 벗어나지 않게 한다.
  // 벽은 축(x=0)에서 떨어진 거리가 중요하므로 축의 양쪽을 함께 보여 준다.
  const turned = kind === "outer" || kind === "inner" || kind === "wall";
  const around = [...points, ...extent];
  const reference: Point[] = turned ? [...around, ...around.map(([x, y]): Point => [-x, y])] : points;
  const frame = frameOf(reference.map(toView), turned ? 0.14 : 0.2, turned ? 0.1 : 0);
  const unit = Math.max(frame.width / 520, frame.height / (turned ? 290 : 180));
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
    const next = drag.points.map((p, i) => (i === drag.index ? constrain(locate(event), i) : p));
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
    onCommit(points.filter((_, i) => i !== active).map(constrain));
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
    : smoothSpans(points).map((span) => spanAt(span, 0.5));
  const setAxis = (axis: 0 | 1) => (value: number) =>
    onCommit(points.map((p, i) => (i !== active ? p : constrain(axis ? [p[0], value] : [value, p[1]], i))));

  return (
    <section className={turned ? "profile tall" : "profile"}>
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
        {photo && (
          <image
            className="backdrop"
            href={photo.url}
            transform={`scale(1 -1) matrix(${photo.matrix.join(" ")})`}
          />
        )}
        <path
          className="axis"
          strokeWidth={unit}
          d={`M${frame.x},0h${frame.width}M0,${frame.y}v${frame.height}`}
        />
        {section &&
          [1, -1].map((side) => (
            <path
              key={side}
              className={side > 0 ? "section-shape" : "section-shape mirror"}
              strokeWidth={unit}
              d={`M${section.map(([x, y]) => `${x * side},${-y}`).join("L")}Z`}
            />
          ))}
        <path
          className={closed ? "shape closed" : "shape"}
          strokeWidth={unit * 2}
          d={closed ? `M${shown.map((p) => p.join()).join("L")}Z` : smoothPath(shown)}
        />
        {overlay?.(unit)}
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
        {children}
        <h3>{TEXT[kind].title}</h3>
        {active === null ? (
          <p className="hint">점을 끌어 옮깁니다. 작은 원을 끌면 점이 하나 늘어납니다.</p>
        ) : (
          <>
            <div>
              <NumberField key={`x${active}`} label={TEXT[kind].axes[0]} value={points[active][0]} onCommit={setAxis(0)} />
              <NumberField
                key={`y${active}`}
                label={TEXT[kind].axes[1]}
                value={points[active][1]}
                onCommit={setAxis(1)}
              />
            </div>
            <button className="wide" disabled={points.length <= minimum} onClick={remove}>
              점 삭제
            </button>
          </>
        )}
      </div>
    </section>
  );
}
