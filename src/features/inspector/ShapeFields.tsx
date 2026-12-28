import { NumberField } from "../../components/NumberField";
import type { Generator } from "../../bridge/model";

interface ShapeFieldsProps {
  generator: Generator;
  onCommit(generator: Generator): void;
  onPreview(generator: Generator | null): void;
}

export function ShapeFields({ generator, onCommit, onPreview }: ShapeFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Generator) => (
    <NumberField
      key={label}
      label={label}
      min={0.1}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null ? null : update(next))}
    />
  );
  const g = generator;
  switch (g.type) {
    case "boolean": // PartList에서 다룬다.
    case "sculpted": // SculptPanel에서 다룬다.
      return null;
    case "extrusion":
      return field("두께", g.thicknessMm, (thicknessMm) => ({ ...g, thicknessMm }));
    case "sweep":
      return (
        <>
          {field("단면 폭", g.widthMm, (widthMm) => ({ ...g, widthMm }))}
          {field("단면 두께", g.thicknessMm, (thicknessMm) => ({ ...g, thicknessMm }))}
        </>
      );
    case "coil":
      return (
        <>
          {field("코일 지름", g.coilMm, (coilMm) => ({ ...g, coilMm }))}
          {field("바닥 두께", g.baseMm, (baseMm) => ({ ...g, baseMm }))}
          <label className="check">
            <input
              type="checkbox"
              checked={g.smoothed}
              onChange={(event) => onCommit({ ...g, smoothed: event.target.checked })}
            />
            코일 자국 다듬기
          </label>
        </>
      );
    case "box":
    case "cylinder": {
      // 속을 비울 때 안쪽이 남도록 두께를 고른다.
      const smallest =
        g.type === "box" ? Math.min(g.widthMm, g.depthMm, g.heightMm) : Math.min(g.diameterMm, g.heightMm);
      const defaultWall = Math.min(5, Math.round(smallest * 2) / 10);
      return (
        <>
          {g.type === "box" ? (
            <>
              {field("너비", g.widthMm, (widthMm) => ({ ...g, widthMm }))}
              {field("깊이", g.depthMm, (depthMm) => ({ ...g, depthMm }))}
            </>
          ) : (
            field("지름", g.diameterMm, (diameterMm) => ({ ...g, diameterMm }))
          )}
          {field("높이", g.heightMm, (heightMm) => ({ ...g, heightMm }))}
          <label className="check">
            <input
              type="checkbox"
              checked={g.wallMm !== null}
              onChange={(event) => onCommit({ ...g, wallMm: event.target.checked ? defaultWall : null })}
            />
            속 비우기
          </label>
          {g.wallMm !== null && field("벽·바닥 두께", g.wallMm, (wallMm) => ({ ...g, wallMm }))}
        </>
      );
    }
  }
}
