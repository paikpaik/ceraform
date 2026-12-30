import { useState } from "react";
import type { Coil, CoilRowView } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { ProfileEditor } from "../profile/ProfileEditor";
import { withPath, withPlan, withRow } from "./coil";
import { useCoilRows } from "./useCoilRows";

interface CoilEditorProps {
  coil: Coil;
  /** 끄는 중이면 아직 확정하지 않은 모양. */
  shown: Coil;
  onPreview(coil: Coil | null): void;
  onCommit(coil: Coil): void;
}

/** 첫 줄 안쪽에 놓인 바닥판. */
function Floor({ first: { center, diameterMm }, thickness }: { first: CoilRowView; thickness: number }) {
  const bottom = center[1] - diameterMm / 2;
  return <rect className="floor" x={-center[0]} y={-bottom - thickness} width={2 * center[0]} height={thickness} />;
}

/** 쌓은 코일의 옆모습. 벽 중심선을 고치고, 줄을 골라 굵기를 따로 정한다. */
export function CoilEditor({ coil, shown, onPreview, onCommit }: CoilEditorProps) {
  const rows = useCoilRows(shown);
  // 입력칸은 미리 보는 굵기가 아니라 확정된 굵기에서 바뀐 것을 안다.
  const settled = useCoilRows(coil);
  const [chosen, setChosen] = useState<number | null>(null);
  const [drawing, setDrawing] = useState(false);
  const { plan } = coil;
  const tabs = plan?.type === "drawn" && (
    <Segmented
      label="고칠 것"
      value={drawing ? "base" : "wall"}
      options={[
        { value: "wall", label: "벽" },
        { value: "base", label: "바닥" },
      ]}
      onChange={(value) => setDrawing(value === "base")}
    />
  );
  if (plan?.type === "drawn" && drawing) {
    return (
      <ProfileEditor
        key="base"
        kind="base"
        points={plan.outline}
        onPreview={(outline) => onPreview(outline && withPlan(coil, { ...plan, outline }))}
        onCommit={(outline) => onCommit(withPlan(coil, { ...plan, outline }))}
      >
        {tabs}
      </ProfileEditor>
    );
  }
  const row = chosen !== null && chosen <= settled.length ? chosen : null;
  const own = coil.rows.some((r) => r.row === row);
  return (
    <ProfileEditor
      key="wall"
      kind="wall"
      points={coil.path}
      extent={rows.flatMap(({ center: [x, y], diameterMm: d }) => [[x + d / 2, y + d / 2], [x + d / 2, y - d / 2]])}
      overlay={(unit) => (
        <g className="coils" strokeWidth={unit}>
          {rows.length > 0 && <Floor first={rows[0]} thickness={shown.baseMm} />}
          {rows.map(({ center: [x, y], diameterMm }, i) => (
            <g
              key={i}
              className={i + 1 === row ? "coil selected" : "coil"}
              onPointerDown={() => setChosen(i + 1 === row ? null : i + 1)}
            >
              <title>{`${i + 1}번째 줄 ${diameterMm.toFixed(1)} mm`}</title>
              <circle cx={x} cy={-y} r={diameterMm / 2} />
              <circle cx={-x} cy={-y} r={diameterMm / 2} />
            </g>
          ))}
        </g>
      )}
      onPreview={(path) => onPreview(path && withPath(coil, path))}
      onCommit={(path) => onCommit(withPath(coil, path))}
    >
      {tabs}
      {row === null ? (
        <p className="hint">줄을 누르면 그 줄의 굵기만 바꿀 수 있습니다.</p>
      ) : (
        <div className="coil-row">
          <h3>
            {row}번째 줄 <small>아래에서부터</small>
          </h3>
          <NumberField
            key={row}
            label="굵기"
            min={0.1}
            value={coil.rows.find((r) => r.row === row)?.coilMm ?? Math.round(settled[row - 1].diameterMm * 10) / 10}
            onCommit={(coilMm) => onCommit(withRow(coil, row, coilMm))}
            onPreview={(coilMm) => onPreview(coilMm === null ? null : withRow(coil, row, coilMm))}
          />
          <button className="wide" disabled={!own} onClick={() => onCommit(withRow(coil, row, null))}>
            다른 줄과 고르게
          </button>
        </div>
      )}
    </ProfileEditor>
  );
}
