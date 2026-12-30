import type { Freeform } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { resized, rimFor, setSize, thickened, type Axis } from "./freeform";

interface FreeformFieldsProps {
  shape: Freeform;
  onCommit(shape: Freeform): void;
  onPreview(shape: Freeform | null): void;
}

const SIZES: [string, Axis][] = [["너비", 0], ["깊이", 2], ["높이", 1]];

export function FreeformFields({ shape, onCommit, onPreview }: FreeformFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Freeform, min = 0.1) => (
    <NumberField
      key={label}
      label={label}
      min={min}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null || next < min ? null : update(next))}
    />
  );
  const { wallMm, rimMm, floorMm, cornerMm } = shape;
  return (
    <>
      {SIZES.map(([label, axis]) =>
        field(label, setSize(shape, axis), (next) => resized(shape, axis, Math.max(1, next)), 1),
      )}
      {field(rimMm === null ? "벽 두께" : "아래쪽 두께", wallMm, (next) => thickened(shape, { wallMm: next }))}
      {rimMm !== null && field("입구 두께", rimMm, (next) => thickened(shape, { rimMm: next }))}
      <label className="check">
        <input
          type="checkbox"
          checked={rimMm !== null}
          onChange={(event) => onCommit(thickened(shape, { rimMm: event.target.checked ? rimFor(wallMm) : null }))}
        />
        입구로 갈수록 두께 바꾸기
      </label>
      {field("바닥 두께", floorMm, (next) => ({ ...shape, floorMm: next }))}
      {field("안쪽 바닥 둥글기", cornerMm, (next) => ({ ...shape, cornerMm: next }), 0)}
    </>
  );
}
