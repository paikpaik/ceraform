import type { Layer, MixedGlaze } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { baume, fire, rawThickness, waterFor } from "./fired";
import type { Kiln } from "./glazes";
import { DEFAULT_LAYER } from "./glazes";

const WAYS = [
  { value: "dip", label: "농도와 시간" },
  { value: "measured", label: "잰 두께" },
] as const;

const limit = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

interface LayerFieldsProps {
  layer: Layer;
  glaze: MixedGlaze;
  kiln: Kiln;
  /** 계량한 마른 유약의 무게. 있으면 넣을 물을 알려 준다. */
  dryG?: number;
  onCommit(layer: Layer): void;
}

/** 유약 농도와 담그는 시간에서 두께를 구하거나, 잰 두께를 넣는다. */
export function LayerFields({ layer, glaze, kiln, dryG, onCommit }: LayerFieldsProps) {
  const raw = rawThickness(layer);
  const after = raw * fire(glaze, kiln.firing, kiln.clay).shrink;
  return (
    <>
      <Segmented
        label="시유"
        value={layer.type}
        options={WAYS}
        onChange={(type) => onCommit(type === "dip" ? DEFAULT_LAYER : { type, thicknessMm: Math.round(raw * 100) / 100 })}
      />
      {layer.type === "dip" ? (
        <>
          <NumberField
            label="비중"
            unit=""
            step={0.01}
            value={layer.specificGravity}
            onCommit={(value) => onCommit({ ...layer, specificGravity: limit(value, 1.05, 1.8) })}
          />
          <NumberField label="담그는 시간" unit="초" min={0.5} value={layer.seconds} onCommit={(value) => onCommit({ ...layer, seconds: limit(value, 0.5, 600) })} />
          <NumberField
            label="횟수"
            unit="번"
            step={1}
            min={1}
            value={layer.times}
            onCommit={(value) => onCommit({ ...layer, times: limit(Math.round(value), 1, 10) })}
          />
        </>
      ) : (
        <NumberField label="굽기 전 두께" step={0.1} min={0.05} value={layer.thicknessMm} onCommit={(value) => onCommit({ ...layer, thicknessMm: limit(value, 0.05, 20) })} />
      )}
      <p className="hint">
        {layer.type === "dip" && `보메 ${baume(layer.specificGravity).toFixed(0)}°. `}
        {layer.type === "dip" && dryG !== undefined && `물은 약 ${Math.round(waterFor(dryG, layer.specificGravity))} g. `}
        굽기 전 {raw.toFixed(2)} mm, 구운 뒤 약 {after.toFixed(2)} mm.
      </p>
    </>
  );
}
