import { Icon } from "../../components/Icon";
import { NumberField } from "../../components/NumberField";

export interface Drill {
  diameterMm: number;
  /** 객체의 Y축 둘레로 되풀이할 횟수. */
  repeat: number;
}

export const DEFAULT_DRILL: Drill = { diameterMm: 6, repeat: 1 };

interface PiercePanelProps {
  active: boolean;
  drill: Drill;
  onToggle(active: boolean): void;
  onDrill(drill: Drill): void;
}

/** 표면을 눌러 구멍을 뚫는 도구. */
export function PiercePanel({ active, drill, onToggle, onDrill }: PiercePanelProps) {
  return (
    <>
      <button className="wide" aria-pressed={active} onClick={() => onToggle(!active)}>
        <Icon name="top" size={16} />
        {active ? "구멍 뚫기 끝내기" : "구멍 뚫기"}
      </button>
      {active && (
        <div className="tool">
            <NumberField
              label="구멍 지름"
              min={0.5}
              step={0.5}
              value={drill.diameterMm}
              onCommit={(value) => onDrill({ ...drill, diameterMm: Math.min(1000, Math.max(0.5, value)) })}
            />
            <NumberField
              label="둘레로 되풀이"
              unit="개"
              min={1}
              step={1}
              value={drill.repeat}
              onCommit={(value) => onDrill({ ...drill, repeat: Math.min(36, Math.max(1, Math.round(value))) })}
            />
          <p className="hint">
            표면을 누르면 벽 한 겹에 구멍이 납니다. 구멍은 파트로 남아 나중에 크기를 바꾸거나 뺄 수 있습니다.
          </p>
        </div>
      )}
    </>
  );
}
