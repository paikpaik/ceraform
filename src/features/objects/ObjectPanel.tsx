import type { SceneObject } from "../../bridge/model";
import { Icon, type IconName } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { iconOf, SHAPE_LABELS, WHEEL_ICONS, WHEEL_TEMPLATES, type ShapeKind, type WheelKind } from "./presets";

interface ObjectPanelProps {
  objects: SceneObject[];
  selectedIds: string[];
  /** additive면 기존 선택에 더하거나 뺀다. */
  onSelect(id: string, additive: boolean): void;
  onAdd(kind: ShapeKind | WheelKind): void;
  onPhoto(): void;
  onDuplicate(id: string): void;
  onDelete(id: string): void;
}

const SHAPE_ICONS = {
  ...Object.fromEntries(Object.keys(SHAPE_LABELS).map((kind) => [kind, kind])),
  bowl: "pinch",
} as Record<ShapeKind, IconName>;

export function ObjectPanel({ objects, selectedIds, onSelect, onAdd, onPhoto, onDuplicate, onDelete }: ObjectPanelProps) {
  return (
    <nav className="panel objects">
      <h2>물레</h2>
      <div className="shapes">
        {(Object.keys(WHEEL_TEMPLATES) as WheelKind[]).map((kind) => (
          <button key={kind} title={WHEEL_TEMPLATES[kind].name} onClick={() => onAdd(kind)}>
            <Icon name={WHEEL_ICONS[kind]} size={24} />
            <span>{WHEEL_TEMPLATES[kind].name}</span>
          </button>
        ))}
        <button title="옆모습 사진에서 단면 만들기" onClick={onPhoto}>
          <Icon name="photo" size={24} />
          <span>사진에서</span>
        </button>
      </div>
      <h2>핸드빌딩</h2>
      <div className="shapes">
        {(Object.keys(SHAPE_LABELS) as ShapeKind[]).map((kind) => (
          <button key={kind} data-tour={kind} title={SHAPE_LABELS[kind]} onClick={() => onAdd(kind)}>
            <Icon name={SHAPE_ICONS[kind]} size={24} />
            <span>{SHAPE_LABELS[kind]}</span>
          </button>
        ))}
      </div>
      <h2>
        객체 <small>{objects.length || ""}</small>
      </h2>
      {objects.length === 0 && <p className="hint">아직 만든 것이 없습니다.</p>}
      <ul>
        {objects.map((object) => (
          <li key={object.id}>
            <button
              className="item"
              data-tour-object={object.id}
              title={object.name}
              aria-pressed={selectedIds.includes(object.id)}
              onClick={(event) => onSelect(object.id, event.shiftKey || event.metaKey || event.ctrlKey)}
            >
              <Icon name={iconOf(object.generator)} />
              <span>{object.name}</span>
            </button>
            <span className="item-actions">
              <IconButton icon="copy" label={`${object.name} 복제`} onClick={() => onDuplicate(object.id)} />
              <IconButton icon="trash" label={`${object.name} 삭제`} onClick={() => onDelete(object.id)} />
            </span>
          </li>
        ))}
      </ul>
      {objects.length > 1 && <p className="hint">⇧를 누른 채 여러 개를 고르면 함께 옮기거나 합치고 뺄 수 있습니다.</p>}
    </nav>
  );
}
