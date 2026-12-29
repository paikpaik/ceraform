import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import type { Cut, Point, Tray } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { ProfileEditor } from "../profile/ProfileEditor";
import { ACROSS, ALONG, distanceAt, layoutCuts, LAYOUTS, splitCell, withCuts, withoutCut } from "./tray";
import { useTrayView } from "./useTrayView";

interface TrayEditorProps {
  tray: Tray;
  /** 끄는 중이면 아직 확정하지 않은 모양. */
  shown: Tray;
  onPreview(tray: Tray | null): void;
  onCommit(tray: Tray): void;
}

type Choice = { type: "cell" | "cut"; index: number };

const LAYOUT_LABELS = { 1: "없음", 2: "2칸", 3: "3칸", 4: "4칸" } as const;
/** 가운데에 이만큼 가까우면 딱 맞춘다. */
const CENTER_MM = 1.5;
const MARGIN_MM = 12;

const pathOf = (points: Point[]) => `M${points.map((p) => p.join()).join("L")}Z`;
const boundsOf = (points: Point[]) => {
  const [xs, zs] = [points.map((p) => p[0]), points.map((p) => p[1])];
  return { x: Math.min(...xs), z: Math.min(...zs), width: Math.max(...xs) - Math.min(...xs), depth: Math.max(...zs) - Math.min(...zs) };
};

/** 넓이의 가운데. 한쪽이 둥근 칸에서도 글자가 벽에 붙지 않는다. */
const centerOf = (points: Point[]): Point => {
  let [x, z, area] = [0, 0, 0];
  points.forEach((a, i) => {
    const b = points[(i + 1) % points.length];
    const cross = a[0] * b[1] - b[0] * a[1];
    x += (a[0] + b[0]) * cross;
    z += (a[1] + b[1]) * cross;
    area += 3 * cross;
  });
  return [x / area, z / area];
};

/** 위에서 본 판 기물. 칸막이를 끌어 옮기고 칸을 더 나눈다. */
export function TrayEditor({ tray, shown, onPreview, onCommit }: TrayEditorProps) {
  const [drawing, setDrawing] = useState(false);
  const { plan } = tray;
  const tabs = plan.type === "drawn" && (
    <Segmented
      label="고칠 것"
      value={drawing ? "outline" : "cells"}
      options={[
        { value: "cells", label: "칸" },
        { value: "outline", label: "윤곽" },
      ]}
      onChange={(value) => setDrawing(value === "outline")}
    />
  );
  if (plan.type === "drawn" && drawing) {
    return (
      <ProfileEditor
        kind="outline"
        points={plan.outline}
        onPreview={(outline) => onPreview(outline && { ...tray, plan: { ...plan, outline } })}
        onCommit={(outline) => onCommit({ ...tray, plan: { ...plan, outline } })}
      >
        {tabs}
      </ProfileEditor>
    );
  }
  return (
    <CellEditor tray={tray} shown={shown} onPreview={onPreview} onCommit={onCommit}>
      {tabs}
    </CellEditor>
  );
}

function CellEditor({ tray, shown, onPreview, onCommit, children }: TrayEditorProps & { children: React.ReactNode }) {
  const view = useTrayView(shown);
  const svg = useRef<SVGSVGElement>(null);
  const [choice, setChoice] = useState<Choice | null>(null);
  const [drag, setDrag] = useState<{ index: number; from: number; atMm: number } | null>(null);
  if (!view) return <section className="profile" />;

  const cuts = tray.dividers?.cuts ?? [];
  const cut = choice?.type === "cut" ? (cuts[choice.index] ?? null) : null;
  const cell = choice?.type === "cell" ? (view.cells[choice.index] ?? null) : null;
  const thickness = shown.dividers?.thicknessMm ?? 0;
  const rim = boundsOf(view.rim);
  const frame = { x: rim.x - MARGIN_MM, y: rim.z - MARGIN_MM, width: rim.width + 2 * MARGIN_MM, height: rim.depth + 2 * MARGIN_MM };
  const unit = Math.max(frame.width / 520, frame.height / 190);
  const layout = LAYOUTS.find((n) => JSON.stringify(layoutCuts(tray, n)) === JSON.stringify(cuts));

  const locate = (event: PointerEvent): Point => {
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(svg.current!.getScreenCTM()!.inverse());
    return [at.x, at.y];
  };
  const moved = (index: number, next: Partial<Cut>) => withCuts(tray, cuts.map((c, i) => (i === index ? { ...c, ...next } : c)));
  const startDrag = (event: PointerEvent, index: number) => {
    event.preventDefault();
    svg.current!.setPointerCapture(event.pointerId);
    svg.current!.focus();
    setChoice({ type: "cut", index });
    setDrag({ index, from: distanceAt(cuts[index], locate(event)) - cuts[index].atMm, atMm: cuts[index].atMm });
  };
  const moveDrag = (event: PointerEvent) => {
    if (!drag) return;
    const to = Math.round(distanceAt(cuts[drag.index], locate(event)) - drag.from);
    const atMm = Math.abs(to) <= CENTER_MM ? 0 : to;
    if (atMm === drag.atMm) return;
    setDrag({ ...drag, atMm });
    onPreview(moved(drag.index, { atMm }));
  };
  const endDrag = (commit: boolean) => {
    if (!drag) return;
    setDrag(null);
    if (commit && drag.atMm !== cuts[drag.index].atMm) onCommit(moved(drag.index, { atMm: drag.atMm }));
    else onPreview(null);
  };
  const remove = (index: number) => {
    setChoice(null);
    onCommit(withCuts(tray, withoutCut(cuts, index)));
  };
  const split = (index: number, angleDeg: number) => {
    setChoice({ type: "cut", index: cuts.length });
    onCommit(splitCell(tray, index, view.cells[index]?.outline ?? view.rim, angleDeg));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if ((event.key === "Delete" || event.key === "Backspace") && choice) {
      event.stopPropagation(); // 객체 삭제로 이어지지 않게 한다.
      if (cut) remove(choice.index);
    }
    if (event.key === "Escape") endDrag(false);
  };
  const size = cell && boundsOf(cell.outline);

  return (
    <section className="profile">
      <svg
        ref={svg}
        className="tray-plan"
        tabIndex={0}
        aria-label="칸 편집기"
        viewBox={`${frame.x} ${frame.y} ${frame.width} ${frame.height}`}
        onPointerMove={moveDrag}
        onPointerUp={() => endDrag(true)}
        onPointerCancel={() => endDrag(false)}
        onPointerDown={(event) => event.target === svg.current && setChoice(null)}
        onKeyDown={onKeyDown}
      >
        <path className="rim" strokeWidth={unit} d={pathOf(view.rim)} />
        {view.cells.map(({ outline, capacityMl }, i) => {
          const [cx, cy] = centerOf(outline);
          return (
            <g key={i} className={cell && choice?.index === i ? "cell selected" : "cell"} onPointerDown={() => setChoice({ type: "cell", index: i })}>
              <path strokeWidth={unit} d={pathOf(outline)} />
              <text x={cx} y={cy} fontSize={unit * 13}>
                {Math.round(capacityMl)} ml
              </text>
            </g>
          );
        })}
        {view.cuts.map(([a, b], i) => (
          <line
            key={i}
            className={cut && choice?.index === i ? "divider selected" : "divider"}
            x1={a[0]}
            y1={a[1]}
            x2={b[0]}
            y2={b[1]}
            strokeWidth={Math.max(thickness, unit * 10)}
            onPointerDown={(event) => i < cuts.length && startDrag(event, i)}
          >
            <title>끌어서 옮기기</title>
          </line>
        ))}
      </svg>
      <div className="point-fields">
        {children}
        <Segmented
          label="칸 수"
          value={layout ?? 0}
          options={LAYOUTS.map((value) => ({ value: value as number, label: LAYOUT_LABELS[value] }))}
          onChange={(value) => {
            setChoice(null);
            onCommit(withCuts(tray, layoutCuts(tray, value as (typeof LAYOUTS)[number])));
          }}
        />
        {cut && choice ? (
          <>
            <h3>칸막이 {choice.index + 1}</h3>
            <NumberField
              key={`at${choice.index}`}
              label="가운데에서"
              value={drag?.atMm ?? cut.atMm}
              onCommit={(atMm) => onCommit(moved(choice.index, { atMm }))}
              onPreview={(atMm) => onPreview(atMm === null ? null : moved(choice.index, { atMm }))}
            />
            <NumberField
              key={`angle${choice.index}`}
              label="각도"
              unit="°"
              step={5}
              value={cut.angleDeg}
              onCommit={(angleDeg) => onCommit(moved(choice.index, { angleDeg }))}
              onPreview={(angleDeg) => onPreview(angleDeg === null ? null : moved(choice.index, { angleDeg }))}
            />
            <button className="wide" onClick={() => remove(choice.index)}>
              칸막이 빼기
            </button>
          </>
        ) : cell && size && choice ? (
          <>
            <h3>
              칸 {choice.index + 1}{" "}
              <small>
                안쪽 {Math.round(size.width)} × {Math.round(size.depth)} mm
              </small>
            </h3>
            <div className="split">
              <button onClick={() => split(choice.index, ALONG)}>좌우로 나누기</button>
              <button onClick={() => split(choice.index, ACROSS)}>앞뒤로 나누기</button>
            </div>
          </>
        ) : (
          <p className="hint">{cuts.length ? "칸막이를 끌어 옮기거나, 칸을 눌러 더 나눕니다." : "칸 수를 고르면 칸막이가 생깁니다."}</p>
        )}
      </div>
    </section>
  );
}
