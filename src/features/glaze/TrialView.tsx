import { useState } from "react";
import type { Glaze, Layer, Material, MixedGlaze, Recipe } from "../../bridge/model";
import { NumberField } from "../../components/NumberField";
import { Segmented } from "../../components/Segmented";
import { blend, sameRecipe } from "./chemistry";
import { isMixed, rawThickness } from "./fired";
import type { Kiln } from "./glazes";
import { findMaterial } from "./materials";
import { MaterialSelect } from "./RecipeTable";
import { THICKNESSES } from "./ResultView";
import { signed } from "./similar";
import { Tile } from "./Tile";

const MODES = [
  { value: "grid", label: "첨가량 × 두께" },
  { value: "line", label: "선 배합" },
  { value: "triangle", label: "삼각 배합" },
] as const;
type Mode = (typeof MODES)[number]["value"];

const ROWS = 6;
const LINE = Array.from({ length: 11 }, (_, i) => i / 10);
/** 5단계 삼각 배합의 21칸. 위에서 아래로 [A, B, C]의 비율(%). */
const TRIANGLE = Array.from({ length: 6 }, (_, row) =>
  Array.from({ length: row + 1 }, (_, i) => [100 - row * 20, (row - i) * 20, i * 20] as const),
);

const withAddition = (recipe: Recipe, material: Material, amount: number): Recipe => {
  const rest = recipe.additions.filter((row) => row.material.name !== material.name);
  return { ...recipe, additions: amount > 0 ? [...rest, { material, amount }] : rest };
};

function GlazeSelect({ label, value, options, onPick }: {
  label: string;
  value: number;
  options: MixedGlaze[];
  onPick(index: number): void;
}) {
  return (
    <label className="row">
      <span>{label}</span>
      <select value={value} onChange={(event) => onPick(Number(event.target.value))}>
        {options.map(({ name }, i) => (
          <option key={i} value={i}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

interface TrialViewProps {
  glaze: MixedGlaze;
  kiln: Kiln;
  layer: Layer;
  mine: Material[];
  /** 함께 섞을 수 있는 유약. */
  others: Glaze[];
  onRecipe(recipe: Recipe): void;
  onLayer(layer: Layer): void;
}

/** 시험편 표. 칸을 골라도 표는 처음 배합을 기준으로 남아 있어 다른 칸과 견줄 수 있다. */
export function TrialView({ glaze, kiln, layer, mine, others, onRecipe, onLayer }: TrialViewProps) {
  const [start, setStart] = useState(glaze);
  const [mode, setMode] = useState<Mode>("grid");
  const first = start.recipe.additions[0];
  const [material, setMaterial] = useState<Material>(first?.material ?? findMaterial("산화철", mine)!);
  const [most, setMost] = useState(first ? Math.max(2, Math.ceil(first.amount * 2)) : 5);
  const mixes = others.filter(isMixed);
  const [b, setB] = useState(Math.max(0, mixes.findIndex(({ name }) => name !== start.name)));
  const [c, setC] = useState(Math.min(b + 1, mixes.length - 1));

  const raw = rawThickness(layer);
  // 구운 시편과 비슷한 칸은 시편에 맞춰 보인다.
  const samples = signed(start);
  const tile = (recipe: Recipe, label: string, caption: string, thicknessMm = raw) => (
    <Tile
      key={label}
      glaze={{ name: "", recipe, samples }}
      kiln={kiln}
      thicknessMm={thicknessMm}
      label={label}
      caption={caption}
      chosen={sameRecipe(recipe, glaze.recipe) && Math.abs(thicknessMm - raw) < 0.1}
      onPick={() => {
        onRecipe(recipe);
        if (thicknessMm !== raw) onLayer({ type: "measured", thicknessMm });
      }}
    />
  );

  return (
    <div className="trials">
      <Segmented<Mode> label="시험편" value={mode} options={MODES} onChange={setMode} />
      {mode === "grid" && (
        <>
          <div className="trial-fields">
            <label className="row">
              <span>바꿀 원료</span>
              <MaterialSelect label="바꿀 원료" value={material.name} mine={mine} onPick={setMaterial} />
            </label>
            <NumberField label="가장 많이" unit="%" min={0.1} value={most} onCommit={(value) => setMost(Math.max(0.1, value))} />
          </div>
          {Array.from({ length: ROWS }, (_, i) => {
            const amount = Math.round(((most * i) / (ROWS - 1)) * 100) / 100;
            const recipe = withAddition(start.recipe, material, amount);
            return (
              <div className="strip" key={i}>
                <span>
                  {material.name} {amount}%
                </span>
                {THICKNESSES.map((mm) => tile(recipe, `${material.name} ${amount}%, 두께 ${mm} mm`, i === ROWS - 1 ? `${mm} mm` : "", mm))}
              </div>
            );
          })}
        </>
      )}
      {mode === "line" && mixes[b] && (
        <>
          <div className="trial-fields">
            <GlazeSelect label="함께 섞을 유약" value={b} options={mixes} onPick={setB} />
          </div>
          <div className="line-blend">
            {LINE.map((share) => {
              const recipe = blend([{ recipe: start.recipe, share: 1 - share }, { recipe: mixes[b].recipe, share }]);
              const [mineShare, other] = [Math.round((1 - share) * 100), Math.round(share * 100)];
              return tile(share ? recipe : start.recipe, `${start.name} ${mineShare}, ${mixes[b].name} ${other}`, `${mineShare}:${other}`);
            })}
          </div>
        </>
      )}
      {mode === "triangle" && mixes[b] && mixes[c] && (
        <>
          <div className="trial-fields">
            <GlazeSelect label="왼쪽 아래" value={b} options={mixes} onPick={setB} />
            <GlazeSelect label="오른쪽 아래" value={c} options={mixes} onPick={setC} />
          </div>
          <div className="triangle">
            <small>{start.name}</small>
            {TRIANGLE.map((row, i) => (
              <div key={i}>
                {row.map((shares) =>
                  tile(
                    shares[0] === 100
                      ? start.recipe
                      : blend([start, mixes[b], mixes[c]].map(({ recipe }, k) => ({ recipe, share: shares[k] })).filter(({ share }) => share)),
                    `${start.name} ${shares[0]}, ${mixes[b].name} ${shares[1]}, ${mixes[c].name} ${shares[2]}`,
                    shares.map((share) => share / 10).join("·"),
                  ),
                )}
              </div>
            ))}
          </div>
        </>
      )}
      <p className="hint">
        칸을 누르면 그 배합과 두께를 씁니다.
        {!sameRecipe(start.recipe, glaze.recipe) && (
          <>
            {" "}
            <button className="text" onClick={() => setStart(glaze)}>
              고른 배합에서 다시 늘어놓기
            </button>
          </>
        )}
      </p>
    </div>
  );
}
