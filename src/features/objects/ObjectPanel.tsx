import type { SceneObject } from "../../bridge/model";
import { SHAPE_LABELS, WHEEL_TEMPLATES, type ShapeKind, type WheelKind } from "./presets";

interface ObjectPanelProps {
  objects: SceneObject[];
  selectedIds: string[];
  /** additive면 기존 선택에 더하거나 뺀다. */
  onSelect(id: string, additive: boolean): void;
  onAdd(kind: ShapeKind | WheelKind): void;
  onDuplicate(id: string): void;
  onDelete(id: string): void;
}

export function ObjectPanel(props: ObjectPanelProps) {
  const { objects, selectedIds, onSelect, onAdd, onDuplicate, onDelete } = props;
  const selectedId = selectedIds.length === 1 ? selectedIds[0] : null;
  return (
    <nav className="panel objects">
      <h2>물레</h2>
      <div className="grid-2">
        {(Object.keys(WHEEL_TEMPLATES) as WheelKind[]).map((kind) => (
          <button key={kind} onClick={() => onAdd(kind)}>
            + {WHEEL_TEMPLATES[kind].name}
          </button>
        ))}
      </div>
      <h2>핸드빌딩</h2>
      <div className="grid-2">
        {(Object.keys(SHAPE_LABELS) as ShapeKind[]).map((kind) => (
          <button key={kind} onClick={() => onAdd(kind)}>
            + {SHAPE_LABELS[kind]}
          </button>
        ))}
      </div>
      <h2>객체</h2>
      {objects.length === 0 && <p className="hint">위 버튼으로 첫 파트를 추가하세요.</p>}
      <ul>
        {objects.map((object) => (
          <li key={object.id}>
            <button aria-pressed={selectedIds.includes(object.id)}
              onClick={(event) => onSelect(object.id, event.shiftKey || event.metaKey || event.ctrlKey)}
            >
              {object.name}
            </button>
          </li>
        ))}
      </ul>
      {objects.length > 1 && <p className="hint">Shift를 누른 채 여러 파트를 고르면 합칠 수 있습니다.</p>}
      <div className="grid-2">
        <button disabled={!selectedId} onClick={() => selectedId && onDuplicate(selectedId)}>
          복제
        </button>
        <button disabled={!selectedId} onClick={() => selectedId && onDelete(selectedId)}>
          삭제
        </button>
      </div>
    </nav>
  );
}
