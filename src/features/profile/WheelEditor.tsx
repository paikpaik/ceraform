import { useState } from "react";
import { IconButton } from "../../components/IconButton";
import type { Point, Wheel, WheelSection } from "../../bridge/model";
import { usePhotoUrl } from "../photo/usePhotoUrl";
import { ProfileEditor } from "./ProfileEditor";
import { useWheelSection } from "./useWheelSection";

interface WheelEditorProps {
  wheel: Wheel;
  /** 미리보기까지 반영한 기물. */
  shown: Wheel;
  onPreview(wheel: Wheel | null): void;
  onCommit(wheel: Wheel): void;
}

/** 물레 기물의 바깥 선과 안쪽 선을 실제 단면 위에서 고친다. */
export function WheelEditor({ wheel, shown, onPreview, onCommit }: WheelEditorProps) {
  const [line, setLine] = useState<"outer" | "inner">("outer");
  const [photoOn, setPhotoOn] = useState(true);
  const url = usePhotoUrl(wheel.photo?.image);
  const section = useWheelSection(shown);
  const kind = line === "inner" && wheel.inner ? "inner" : "outer";
  const points = (kind === "inner" && wheel.inner) || wheel.outer;
  const withPoints = (next: Point[]): Wheel => ({ ...wheel, [kind]: next });
  // 바깥 선은 바닥에서 시작하고, 어느 점도 회전축을 넘지 않는다.
  const constrain = ([x, y]: Point, index: number): Point => [
    Math.max(1, x),
    kind === "outer" && index === 0 ? 0 : Math.max(1, y),
  ];
  return (
    <ProfileEditor
      key={kind}
      kind={kind}
      points={points}
      section={section?.profile}
      photo={photoOn && url && wheel.photo ? { url, matrix: wheel.photo.matrix } : null}
      overlay={section ? (unit) => <Dimensions section={section} footed={shown.foot !== null} unit={unit} /> : undefined}
      extent={wheel.outer}
      constrain={constrain}
      onPreview={(next) => onPreview(next && withPoints(next))}
      onCommit={(next) => onCommit(withPoints(next))}
    >
      <div className="segmented">
        <button aria-pressed={kind === "outer"} onClick={() => setLine("outer")}>
          바깥 선
        </button>
        <button
          aria-pressed={kind === "inner"}
          disabled={!wheel.inner && !section}
          onClick={() => {
            setLine("inner");
            // 지금 모양 그대로 이어받아 고치기 시작한다.
            if (!wheel.inner && section) onCommit({ ...wheel, inner: section.inner });
          }}
        >
          안쪽 선
        </button>
      </div>
      {kind === "inner" && (
        <button className="wide" onClick={() => onCommit({ ...wheel, inner: null })}>
          고른 두께로 되돌리기
        </button>
      )}
      {wheel.photo && (
        <div className="photo-row">
          <label className="check">
            <input type="checkbox" checked={photoOn} onChange={(event) => setPhotoOn(event.target.checked)} />
            사진 보기
          </label>
          <IconButton icon="trash" label="사진 빼기" onClick={() => onCommit({ ...wheel, photo: null })} />
        </div>
      )}
    </ProfileEditor>
  );
}

/** 회전축을 기준으로 잰 치수. 위가 -y인 좌표에 그린다. */
function Dimensions({ section, footed, unit }: { section: WheelSection; footed: boolean; unit: number }) {
  const { heightMm, rimMm, baseMm, belly } = section;
  const widest = Math.max(rimMm, baseMm, belly?.diameterMm ?? 0) / 2;
  const across = (name: string, diameter: number, y: number, below = false) => (
    <g key={name}>
      <path d={`M${-diameter / 2},${y}h${diameter}m0,${-3 * unit}v${6 * unit}m${-diameter},0v${-6 * unit}`} />
      <text x={4 * unit} y={y + (below ? 13 : -4) * unit}>
        {name} {diameter.toFixed(1)}
      </text>
    </g>
  );
  const x = widest + 12 * unit;
  return (
    <g className="dimensions" strokeWidth={unit * 0.7} fontSize={11 * unit}>
      {across("입구", rimMm, -heightMm - 8 * unit)}
      {belly && across("몸통", belly.diameterMm, -belly.heightMm)}
      {across(footed ? "굽" : "바닥", baseMm, 10 * unit, true)}
      <path d={`M${x},0v${-heightMm}m${-3 * unit},0h${6 * unit}m0,${heightMm}h${-6 * unit}`} />
      <text x={x + 6 * unit} y={-heightMm / 2}>
        높이 {heightMm.toFixed(1)}
      </text>
    </g>
  );
}
