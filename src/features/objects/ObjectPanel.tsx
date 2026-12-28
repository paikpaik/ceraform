import type { SceneObject } from "../../bridge/model";
import { SHAPE_LABELS, type ShapeKind } from "./presets";

interface ObjectPanelProps {
  objects: SceneObject[];
  selectedId: string | null;
  onSelect(id: string | null): void;
  onAdd(kind: ShapeKind): void;
  onDuplicate(id: string): void;
  onDelete(id: string): void;
}

export function ObjectPanel(props: ObjectPanelProps) {
  const { objects, selectedId, onSelect, onAdd, onDuplicate, onDelete } = props;
  return (
    <nav className="panel objects">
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
            <button aria-pressed={object.id === selectedId} onClick={() => onSelect(object.id)}>
              {object.name}
            </button>
          </li>
        ))}
      </ul>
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
