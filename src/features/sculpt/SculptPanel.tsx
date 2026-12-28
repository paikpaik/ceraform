import { useState } from "react";
import type { Brush, SculptTool } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";

export const DEFAULT_BRUSH: Brush = {
  tool: "push",
  radiusMm: 12,
  depthMm: 1,
  minWallMm: 2.5,
  repeat: 1,
  invert: false,
};

const TOOLS: Record<SculptTool, { label: string; hint: string; reverse?: string; depth?: string }> = {
  pinch: {
    label: "꼬집기",
    hint: "벽을 안팎에서 집어 얇게 합니다.",
    reverse: "두껍게",
    depth: "한 획에 얇아지는 두께",
  },
  push: {
    label: "누르기",
    hint: "벽 두께를 지키며 밀어 넣습니다.",
    reverse: "반대쪽에서 밀어내기",
    depth: "한 획에 들어가는 깊이",
  },
  pull: { label: "늘리기", hint: "잡은 부분을 끌어 늘립니다. 주둥이나 전을 뽑을 때 씁니다." },
  build: {
    label: "붙이기",
    hint: "누른 면에 점토를 얇게 덧붙입니다.",
    reverse: "깎아 내기",
    depth: "한 획에 쌓이는 두께",
  },
  paddle: { label: "두드리기", hint: "두드려서 평평한 면을 만듭니다.", depth: "세기 (0~1)" },
  smooth: { label: "다듬기", hint: "울퉁불퉁한 곳을 고르게 문지릅니다.", depth: "세기 (0~1)" },
};

const DETAILS = [
  { mm: 3, label: "거칠게 (3mm)" },
  { mm: 2, label: "보통 (2mm)" },
  { mm: 1.2, label: "곱게 (1.2mm)" },
];

function DetailSelect({ value, onChange }: { value: number; onChange(value: number): void }) {
  return (
    <label className="field">
      <span>표면 간격</span>
      <select value={value} onChange={(event) => onChange(Number(event.target.value))}>
        {DETAILS.map(({ mm, label }) => (
          <option key={mm} value={mm}>
            {label}
          </option>
        ))}
      </select>
    </label>
  );
}

/** 아직 조각하지 않은 객체에서 조각을 시작한다. */
export function SculptStart({ onStart }: { onStart(detailMm: number): void }) {
  const [detail, setDetail] = useState(2);
  return (
    <div className="sculpt">
      <h2>손으로 빚기</h2>
      <DetailSelect value={detail} onChange={setDetail} />
      <button onClick={() => onStart(detail)}>조각 시작</button>
      <p className="hint">
        조각한 뒤에는 치수 입력으로 모양을 바꿀 수 없습니다. 원래 형상은 보관되어 언제든 되돌릴 수 있습니다.
      </p>
    </div>
  );
}

interface SculptPanelProps {
  active: boolean;
  brush: Brush;
  onToggle(active: boolean): void;
  onBrush(brush: Brush): void;
  onRefine(detailMm: number): void;
  /** 조각 전의 형상으로 되돌린다. */
  onReset(): void;
}

export function SculptPanel(props: SculptPanelProps) {
  const { active, brush, onToggle, onBrush, onRefine, onReset } = props;
  const [detail, setDetail] = useState(2);
  const tool = TOOLS[brush.tool];
  const gentle = brush.tool === "paddle" || brush.tool === "smooth";
  const set = (next: Partial<Brush>) => onBrush({ ...brush, ...next });
  return (
    <div className="sculpt">
      <h2>손으로 빚기</h2>
      <button className="wide" aria-pressed={active} onClick={() => onToggle(!active)}>
        {active ? "조각 도구 끄기" : "조각 도구 켜기"}
      </button>
      {active && (
        <>
          <div className="grid-3">
            {(Object.keys(TOOLS) as SculptTool[]).map((key) => (
              <button key={key} aria-pressed={key === brush.tool} onClick={() => set({ tool: key, invert: false })}>
                {TOOLS[key].label}
              </button>
            ))}
          </div>
          <p className="hint">{tool.hint}</p>
          {tool.reverse && (
            <label className="check">
              <input
                type="checkbox"
                checked={brush.invert}
                onChange={(event) => set({ invert: event.target.checked })}
              />
              {tool.reverse} (Alt)
            </label>
          )}
          <NumberField
            label="브러시 반지름"
            min={0.5}
            step={1}
            value={brush.radiusMm}
            onCommit={(value) => set({ radiusMm: Math.min(500, Math.max(0.5, value)) })}
          />
          {tool.depth && (
            <NumberField
              label={tool.depth}
              unit={gentle ? "" : "mm"}
              min={0.01}
              value={gentle ? Math.min(1, brush.depthMm) : brush.depthMm}
              onCommit={(value) => set({ depthMm: Math.min(gentle ? 1 : 50, Math.max(0.01, value)) })}
            />
          )}
          {brush.tool !== "push" && brush.tool !== "pull" && (
            <NumberField
              label="남길 최소 벽 두께"
              min={0}
              value={brush.minWallMm}
              onCommit={(value) => set({ minWallMm: Math.min(100, Math.max(0, value)) })}
            />
          )}
          <NumberField
            label="둘레로 되풀이"
            unit="번"
            min={1}
            step={1}
            value={brush.repeat}
            onCommit={(value) => set({ repeat: Math.min(36, Math.max(1, Math.round(value))) })}
          />
          <p className="hint">
            기물 위에서 끌면 조각하고, 빈 곳을 끌면 화면이 돌아갑니다. Shift를 누르면 다듬기, [ ] 키로 크기를
            바꿉니다.
          </p>
        </>
      )}
      <DetailSelect value={detail} onChange={setDetail} />
      <div className="grid-2">
        <button onClick={() => onRefine(detail)}>더 잘게 나누기</button>
        <button onClick={onReset}>조각 전으로</button>
      </div>
    </div>
  );
}
