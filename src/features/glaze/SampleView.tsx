import type { MixedGlaze, Sample } from "../../bridge/model";
import { ColorField } from "../../components/ColorField";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { firingText } from "./firing";
import { lookOf, type Kiln } from "./glazes";
import { Strip } from "./ResultView";
import { isOwn, likeness, sampleApplies } from "./similar";

interface SampleViewProps {
  glaze: MixedGlaze;
  kiln: Kiln;
  thicknessMm: number;
  onSamples(samples: Sample[]): void;
  onPhoto(): void;
  onPick(thicknessMm: number): void;
}

/** 문서가 받는 시편 수. */
export const MAX_SAMPLES = 30;

const ignore = () => {};

/** 구운 시편의 두께와 색을 넣어 짐작한 색을 바로잡는다. */
export function SampleView({ glaze, kiln, thicknessMm, onSamples, onPhoto, onPick }: SampleViewProps) {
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
  const fit = samples.filter((sample) => sampleApplies(sample, kiln.firing));
  const used = fit.find((sample) => isOwn(sample, glaze.recipe)) ?? fit[0];
  const otherClay = used && used.clayColor !== kiln.clay.firedColor;
  return (
    <>
      <Strip glaze={{ ...glaze, samples: [] }} kiln={kiln} title="계산으로 추정" thicknessMm={thicknessMm} onPick={onPick} />
      {used && <Strip glaze={glaze} kiln={kiln} title={isOwn(used, glaze.recipe) ? "시편으로 보정" : "비슷한 시편으로"} thicknessMm={thicknessMm} onPick={onPick} />}
      {otherClay && (
        <Strip
          glaze={glaze}
          kiln={{ ...kiln, clay: { ...kiln.clay, firedColor: used.clayColor } }}
          title="시편의 흙에서"
          thicknessMm={thicknessMm}
          onPick={onPick}
        />
      )}
      {otherClay && <p className="hint">기물의 흙 색이 시편과 달라, 보정한 유약도 기물에서는 시편과 다르게 보입니다.</p>}
      <p className="hint">
        구운 시편의 유약 두께(굽기 전에 잰 값)와 색을 넣으면 나머지 두께의 색도 거기에 맞춥니다. 두께가 다른 시편이 둘 이상이면 더 정확합니다.
        흰 종이 위에 놓고 찍은 사진을 이 창에 끌어다 놓으면 색을 읽어 줍니다. 배합을 조금 고쳐도 시편은 비슷한 만큼 계속 쓰입니다.
      </p>
      <ul className="samples">
        {samples.map((sample, i) => (
          <li key={i} className="tool">
            <header>
              <strong>시편 {i + 1}</strong>
              <small>
                {!isOwn(sample, glaze.recipe) && `${sample.of!.name}에서 · 비슷함 ${Math.round(likeness(sample, glaze.recipe) * 100)}% · `}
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
      <div className="sample-actions">
        <button className="primary" disabled={samples.length >= MAX_SAMPLES} onClick={onPhoto}>
          <Icon name="photo" />
          사진에서 색 읽기
        </button>
        <button disabled={samples.length >= MAX_SAMPLES} onClick={add}>
          직접 넣기
        </button>
      </div>
    </>
  );
}
