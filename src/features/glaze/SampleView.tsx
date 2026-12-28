import type { MixedGlaze, Sample } from "../../bridge/model";
import { ColorField } from "../../components/ColorField";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { firingText } from "./firing";
import { sampleApplies } from "./fired";
import { lookOf, type Kiln } from "./glazes";
import { Strip } from "./ResultView";

interface SampleViewProps {
  glaze: MixedGlaze;
  kiln: Kiln;
  thicknessMm: number;
  onSamples(samples: Sample[]): void;
  onPick(thicknessMm: number): void;
}

const ignore = () => {};

/** 구운 시편의 두께와 색을 넣어 짐작한 색을 바로잡는다. */
export function SampleView({ glaze, kiln, thicknessMm, onSamples, onPick }: SampleViewProps) {
  const { samples } = glaze;
  const edit = (at: number, patch: Partial<Sample>) => onSamples(samples.map((old, i) => (i === at ? { ...old, ...patch } : old)));
  const add = () => {
    const mm = Math.round(thicknessMm * 100) / 100;
    onSamples([
      ...samples,
      {
        thicknessMm: mm,
        color: lookOf(glaze, kiln, { type: "measured", thicknessMm: mm }).color,
        clayColor: kiln.clay.firedColor,
        firing: kiln.firing,
      },
    ]);
  };
  return (
    <>
      <Strip glaze={{ ...glaze, samples: [] }} kiln={kiln} title="계산으로 추정" thicknessMm={thicknessMm} onPick={onPick} />
      {samples.length > 0 && <Strip glaze={glaze} kiln={kiln} title="시편으로 보정" thicknessMm={thicknessMm} onPick={onPick} />}
      <p className="hint">
        구운 시편의 유약 두께(굽기 전에 잰 값)와 색을 넣으면 나머지 두께의 색도 거기에 맞춥니다. 두께가 다른 시편이 둘 이상이면 더 정확합니다.
      </p>
      <ul className="samples">
        {samples.map((sample, i) => (
          <li key={i} className="tool">
            <header>
              <strong>시편 {i + 1}</strong>
              <small>
                {firingText(sample.firing)}
                {!sampleApplies(sample, kiln.firing) && " · 지금 소성과 달라 쓰지 않음"}
              </small>
              <IconButton icon="close" label={`시편 ${i + 1} 빼기`} onClick={() => onSamples(samples.filter((_, k) => k !== i))} />
            </header>
            <NumberField
              label="유약 두께"
              step={0.1}
              min={0.05}
              value={sample.thicknessMm}
              onCommit={(value) => edit(i, { thicknessMm: Math.min(20, Math.max(0.05, value)) })}
            />
            <ColorField label="구운 색" value={sample.color} onPreview={ignore} onCommit={(color) => edit(i, { color })} />
            <ColorField label="흙 색" value={sample.clayColor} onPreview={ignore} onCommit={(clayColor) => edit(i, { clayColor })} />
          </li>
        ))}
      </ul>
      <button className="wide" onClick={add}>
        {firingText(kiln.firing)} 시편 넣기
      </button>
    </>
  );
}
