import type { Generator } from "../../bridge/model";

type Joined = Extract<Generator, { type: "boolean" }>;

interface PartListProps {
  generator: Joined;
  /** 고치고 있는 파트. 전체를 보고 있으면 null. */
  active: number | null;
  onSelect(index: number | null): void;
  onChange(generator: Joined): void;
  /** 고른 파트를 뺀다. */
  onRemove(): void;
  /** 더 바깥의 합친 형상으로 돌아간다. 가장 바깥이면 없다. */
  onLeave?(): void;
  /** 가장 바깥에서만 분리할 수 있다. */
  onSeparate?(): void;
}

/** 합친 객체 안에 보존된 원본 파트. */
export function PartList(props: PartListProps) {
  const { generator, active, onSelect, onChange, onRemove, onLeave, onSeparate } = props;
  const union = generator.operation === "union";
  return (
    <div className="parts">
      {onLeave && <button onClick={onLeave}>← 바깥 파트로</button>}
      <label className="field">
        <span>합친 방법</span>
        <select
          value={generator.operation}
          onChange={(event) =>
            onChange({ ...generator, operation: event.target.value as Joined["operation"] })
          }
        >
          <option value="union">합치기</option>
          <option value="difference">빼기 (첫 파트에서 나머지를 깎음)</option>
        </select>
      </label>
      {union && (
        <label className="check">
          <input
            type="checkbox"
            checked={generator.trimInside}
            onChange={(event) => onChange({ ...generator, trimInside: event.target.checked })}
          />
          기물 안쪽으로 나온 부분 잘라내기
        </label>
      )}
      <h2>안에 든 파트</h2>
      <ul>
        {generator.parts.map((part, i) => (
          <li key={i}>
            <button aria-pressed={i === active} onClick={() => onSelect(i === active ? null : i)}>
              {part.name}
              {i === 0 && " (기준)"}
              {part.generator.type === "boolean" && " ›"}
            </button>
          </li>
        ))}
      </ul>
      <div className="grid-2">
        {onSeparate && active === null && <button onClick={onSeparate}>파트로 분리</button>}
        {active !== null && active > 0 && <button onClick={onRemove}>이 파트 빼기</button>}
        {active !== null && <button onClick={() => onSelect(null)}>전체 보기</button>}
      </div>
    </div>
  );
}
