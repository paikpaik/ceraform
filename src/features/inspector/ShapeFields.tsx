import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import type { Generator, Handle, Opening } from "../../bridge/model";
import { CoilFields } from "../coil/CoilFields";
import { FreeformFields } from "../freeform/FreeformFields";
import { FeetFields } from "../feet/FeetFields";
import { tapered } from "../objects/presets";
import { TrayFields } from "../tray/TrayFields";
import { WheelFields } from "./WheelFields";

const SECTIONS: { value: Handle["section"]; label: string }[] = [
  { value: "oval", label: "타원" },
  { value: "strap", label: "띠" },
  { value: "groove", label: "골" },
  { value: "half", label: "반달" },
];

const SECTION_HINTS: Record<Handle["section"], string | null> = {
  oval: null,
  strap: null,
  groove: "바깥 면 가운데가 오목한, 당겨 뽑은 손잡이의 단면입니다.",
  half: "손가락이 닿는 안쪽은 평평하고 바깥은 둥근 단면입니다.",
};

interface ShapeFieldsProps {
  generator: Generator;
  onCommit(generator: Generator): void;
  onPreview(generator: Generator | null): void;
}

export function ShapeFields({ generator, onCommit, onPreview }: ShapeFieldsProps) {
  const field = (label: string, value: number, update: (value: number) => Generator, min = 0.1) => (
    <NumberField
      key={label}
      label={label}
      min={min}
      value={value}
      onCommit={(next) => onCommit(update(next))}
      onPreview={(next) => onPreview(next === null ? null : update(next))}
    />
  );
  const toggle = (label: string, checked: boolean, update: (checked: boolean) => Generator) => (
    <label className="check">
      <input type="checkbox" checked={checked} onChange={(event) => onCommit(update(event.target.checked))} />
      {label}
    </label>
  );
  const g = generator;
  switch (g.type) {
    case "boolean": // PartList에서 다룬다.
    case "sculpted": // SculptPanel에서 다룬다.
      return null;
    case "wheel":
      return <WheelFields wheel={g} onCommit={onCommit} onPreview={onPreview} />;
    case "tray":
      return <TrayFields tray={g} onCommit={onCommit} onPreview={onPreview} />;
    case "feet":
      return <FeetFields feet={g} onCommit={onCommit} onPreview={onPreview} />;
    case "extrusion":
      return field("두께", g.thicknessMm, (thicknessMm) => ({ ...g, thicknessMm }));
    case "sweep": {
      const { end } = g;
      const [first, last] = [g.path[0], g.path[g.path.length - 1]];
      // 옆으로 누운 손잡이는 위아래로 부를 수 없다.
      const [start, finish] =
        first[1] === last[1] ? ["시작", "끝"] : first[1] > last[1] ? ["위쪽", "아래쪽"] : ["아래쪽", "위쪽"];
      const at = end ? start : "단면";
      return (
        <>
          <Segmented
            label="단면"
            value={g.section}
            options={SECTIONS}
            onChange={(section) => onCommit({ ...g, section })}
          />
          {SECTION_HINTS[g.section] && <p className="hint">{SECTION_HINTS[g.section]}</p>}
          {field(`${at} 폭`, g.widthMm, (widthMm) => ({ ...g, widthMm }))}
          {field(`${at} 두께`, g.thicknessMm, (thicknessMm) => ({ ...g, thicknessMm }))}
          {toggle("양 끝 굵기 다르게", end !== null, (on) => ({
            ...g,
            end: on ? { widthMm: tapered(g.widthMm), thicknessMm: tapered(g.thicknessMm) } : null,
          }))}
          {end && field(`${finish} 폭`, end.widthMm, (widthMm) => ({ ...g, end: { ...end, widthMm } }))}
          {end && field(`${finish} 두께`, end.thicknessMm, (thicknessMm) => ({ ...g, end: { ...end, thicknessMm } }))}
          {field("붙는 자리 퍼짐", g.flareMm, (flareMm) => ({ ...g, flareMm }), 0)}
        </>
      );
    }
    case "bowl":
      return (
        <>
          {field("입구 지름", g.diameterMm, (diameterMm) => ({ ...g, diameterMm }))}
          {field("높이", g.heightMm, (heightMm) => ({ ...g, heightMm }))}
          {field("평평한 바닥 지름", g.footMm, (footMm) => ({ ...g, footMm }), 0)}
          {field("벽 두께", g.wallMm, (wallMm) => ({ ...g, wallMm }))}
        </>
      );
    case "spout":
      return (
        <>
          {field("뿌리 지름", g.baseMm, (baseMm) => ({ ...g, baseMm }))}
          {field("끝 지름", g.tipMm, (tipMm) => ({ ...g, tipMm }))}
          {field("벽 두께", g.wallMm, (wallMm) => ({ ...g, wallMm }))}
          {toggle("거름망", g.strainerMm !== null, (on) => ({ ...g, strainerMm: on ? 3 : null }))}
          {g.strainerMm !== null &&
            field("거름망 구멍 지름", g.strainerMm, (strainerMm) => ({ ...g, strainerMm }))}
          <p className="hint">기물에 붙이면 벽까지 물길이 뚫립니다.</p>
        </>
      );
    case "lid": {
      const { opening } = g;
      const open = (label: string, value: number, update: (value: number) => Opening) =>
        field(label, value, (next) => ({ ...g, opening: update(next) }));
      const narrow = opening.type === "round" ? opening.diameterMm : Math.min(opening.widthMm, opening.depthMm);
      return (
        <>
          {opening.type === "round" ? (
            open("입구 안지름", opening.diameterMm, (diameterMm) => ({ ...opening, diameterMm }))
          ) : (
            <>
              {open("입구 안 너비", opening.widthMm, (widthMm) => ({ ...opening, widthMm }))}
              {open("입구 안 깊이", opening.depthMm, (depthMm) => ({ ...opening, depthMm }))}
            </>
          )}
          {field("턱과 입구 사이 틈", g.clearanceMm, (clearanceMm) => ({ ...g, clearanceMm }), 0)}
          {field("턱 깊이", g.flangeMm, (flangeMm) => ({ ...g, flangeMm }))}
          {field("입구를 덮는 폭", g.overhangMm, (overhangMm) => ({ ...g, overhangMm }))}
          {field("두께", g.thicknessMm, (thicknessMm) => ({ ...g, thicknessMm }))}
          {toggle("꼭지", g.knobMm !== null, (on) => ({ ...g, knobMm: on ? Math.round(narrow * 3) / 10 : null }))}
          {g.knobMm !== null && field("꼭지 지름", g.knobMm, (knobMm) => ({ ...g, knobMm }))}
        </>
      );
    }
    case "coil":
      return <CoilFields coil={g} onCommit={onCommit} onPreview={onPreview} />;
    case "freeform":
      return <FreeformFields shape={g} onCommit={onCommit} onPreview={onPreview} />;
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
          {toggle("속 비우기", g.wallMm !== null, (on) => ({ ...g, wallMm: on ? defaultWall : null }))}
          {g.wallMm !== null && field("벽·바닥 두께", g.wallMm, (wallMm) => ({ ...g, wallMm }))}
        </>
      );
    }
  }
}
