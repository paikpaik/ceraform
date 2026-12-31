import type { Firing, Layer, MixedGlaze } from "../../bridge/model";
import { FLUXES, formula, type Amounts, type Oxide } from "./chemistry";
import { fire, flowOf, meltName, rawThickness } from "./fired";
import { atmosphereName, firingText, otherAtmosphere } from "./firing";
import type { Kiln } from "./glazes";
import { OutlookView } from "./OutlookView";
import { Tile } from "./Tile";

export const THICKNESSES = [0.2, 0.4, 0.6, 0.8, 1, 1.4];

/** 두께를 단계로 늘어놓은 시험편 한 줄. */
export function Strip({ glaze, kiln, title, thicknessMm, onPick }: {
  glaze: MixedGlaze;
  kiln: Kiln;
  title: string;
  thicknessMm: number;
  onPick(thicknessMm: number): void;
}) {
  const nearest = THICKNESSES.reduce((a, b) => (Math.abs(b - thicknessMm) < Math.abs(a - thicknessMm) ? b : a));
  return (
    <div className="strip">
      <span>{title}</span>
      {THICKNESSES.map((mm) => (
        <Tile
          key={mm}
          glaze={glaze}
          kiln={kiln}
          thicknessMm={mm}
          label={`${title}, 두께 ${mm} mm`}
          caption={`${mm} mm`}
          chosen={mm === nearest}
          onPick={() => onPick(mm)}
        />
      ))}
    </div>
  );
}

const shown = (value: number) => value.toFixed(value < 0.1 ? 3 : 2);

function Column({ title, keys, unity }: { title: string; keys: Oxide[]; unity: Amounts }) {
  const used = keys.filter((key) => unity[key] >= 0.0005);
  return (
    <div>
      <h4>{title}</h4>
      <dl>
        {used.map((key) => (
          <div key={key}>
            <dt>{formula(key)}</dt>
            <dd>{shown(unity[key])}</dd>
          </div>
        ))}
        {!used.length && <div>–</div>}
      </dl>
    </div>
  );
}

const MAP = { width: 200, height: 132, silica: 8, alumina: 1 };

/** 규산과 알루미나로 무광과 유광의 자리를 보는 Stull 그림. */
function StullMap({ unity }: { unity: Amounts }) {
  const x = (silica: number) => 24 + (Math.min(silica, MAP.silica) / MAP.silica) * (MAP.width - 30);
  const y = (alumina: number) => MAP.height - 20 - (Math.min(alumina, MAP.alumina) / MAP.alumina) * (MAP.height - 28);
  const line = (ratio: number) => {
    const alumina = Math.min(MAP.alumina, MAP.silica / ratio);
    return `L${x(alumina * ratio)},${y(alumina)}`;
  };
  return (
    <svg className="stull" viewBox={`0 0 ${MAP.width} ${MAP.height}`} role="img" aria-label="규산과 알루미나 그림">
      <path className="matte" d={`M${x(0)},${y(0)}${line(5)}H${x(0)}Z`} />
      <path className="glossy" d={`M${x(0)},${y(0)}${line(7)}${7 * MAP.alumina < MAP.silica ? `H${x(MAP.silica)}` : ""}V${y(0)}Z`} />
      <path className="axes" d={`M${x(0)},${y(MAP.alumina)}V${y(0)}H${x(MAP.silica)}`} />
      <text x={x(1.1)} y={y(0.86)}>무광</text>
      <text x={x(5.6)} y={y(0.12)}>유광</text>
      <text className="unit" x={x(MAP.silica)} y={MAP.height - 6} textAnchor="end">SiO₂ 0–8</text>
      <text className="unit" transform="rotate(-90)" x={-8} y={18} textAnchor="end">Al₂O₃ 0–1</text>
      <circle cx={x(unity.SiO2)} cy={y(unity.Al2O3)} r="4" />
    </svg>
  );
}

export function ResultView({ glaze, kiln, layer, onLayer }: {
  glaze: MixedGlaze;
  kiln: Kiln;
  layer: Layer;
  onLayer(layer: Layer): void;
}) {
  const fired = fire(glaze, kiln.firing, kiln.clay);
  const { analysis, melt, surface, notes, viscosity, expansion } = fired.report;
  const { unity, ratio, loss } = analysis;
  const raw = rawThickness(layer);
  const other: Firing = otherAtmosphere(kiln.firing);
  const pick = (thicknessMm: number) => onLayer({ type: "measured", thicknessMm });
  const facts = [
    ["녹는 정도", meltName(melt)],
    ["표면", surface],
    ["SiO₂ : Al₂O₃", Number.isFinite(ratio) ? ratio.toFixed(1) : "알루미나 없음"],
    ["흘러내림", `${flowOf(fired, raw).toFixed(1)} mm`],
    ["열팽창 유약 / 흙", `${expansion.toFixed(2)} / ${kiln.clay.expansion.toFixed(2)}`],
    ["점성 log η", viscosity.toFixed(1)],
    ["굽는 동안 줄어드는 무게", `${(loss * 100).toFixed(1)}%`],
  ];
  return (
    <>
      <Strip glaze={glaze} kiln={kiln} title={firingText(kiln.firing)} thicknessMm={raw} onPick={pick} />
      <Strip
        glaze={glaze}
        kiln={{ ...kiln, firing: other }}
        title={`${atmosphereName(other.atmosphere)}이라면`}
        thicknessMm={raw}
        onPick={pick}
      />
      <OutlookView glaze={glaze} kiln={kiln} layer={layer} />
      {notes.length > 0 && (
        <ul className="notes">
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
      <div className="chemistry">
        <section>
          <h3>제게르식</h3>
          {unity ? (
            <div className="seger">
              <Column title="염기" keys={FLUXES} unity={unity} />
              <Column title="중성" keys={["Al2O3", "B2O3", "Fe2O3", "Cr2O3"]} unity={unity} />
              <Column title="산성" keys={["SiO2", "TiO2", "ZrO2", "SnO2", "P2O5"]} unity={unity} />
              <Column title="발색" keys={["MnO", "CoO", "CuO", "NiO"]} unity={unity} />
            </div>
          ) : (
            <p className="hint">융제가 없어 식을 세울 수 없습니다.</p>
          )}
          {unity && <StullMap unity={unity} />}
        </section>
        <section>
          <h3>구운 모습</h3>
          <dl className="figures">
            {facts.map(([name, value]) => (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
    </>
  );
}
