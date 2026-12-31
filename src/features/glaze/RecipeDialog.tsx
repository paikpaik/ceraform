import { useEffect, useMemo, useRef, useState } from "react";
import * as api from "../../bridge/commands";
import type { Glaze, Layer, Material, MixedGlaze, Recipe } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { Segmented } from "../../components/Segmented";
import { TextField } from "../../components/TextField";
import { readPhoto, type LoadedPhoto } from "../photo/image";
import { usePhotoDrop } from "../photo/usePhotoDrop";
import { oxideTotal, sameRecipe, totalOf } from "./chemistry";
import { BASIS, fire, rawThickness } from "./fired";
import { coneOf, firingText } from "./firing";
import { GLAZES, type Kiln } from "./glazes";
import { LayerFields } from "./LayerFields";
import { RecipeTable } from "./RecipeTable";
import { ResultView } from "./ResultView";
import { SamplePhoto } from "./SamplePhoto";
import { MAX_SAMPLES, SampleView } from "./SampleView";
import { carried, lenders } from "./similar";
import { TrialView } from "./TrialView";

const TABS = [
  { value: "result", label: "결과" },
  { value: "trial", label: "시험편" },
  { value: "sample", label: "시편 보정" },
] as const;
type Tab = (typeof TABS)[number]["value"];

interface RecipeDialogProps {
  glaze: MixedGlaze;
  layer: Layer;
  kiln: Kiln;
  /** 사용자가 저장한 유약. */
  mine: Glaze[];
  onSave(glaze: MixedGlaze): void;
  onDelete(name: string): void;
  onApply(glaze: MixedGlaze, layer: Layer): void;
  onCancel(): void;
}

/** 한 번에 빌리는 시편 수. 직접 구운 시편을 넣을 자리를 남긴다. */
const MAX_LOANS = 12;

const builtIn = (name: string) => GLAZES.some((one) => one.name === name);

export function RecipeDialog({ glaze: original, layer: first, kiln, mine, onSave, onDelete, onApply, onCancel }: RecipeDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const [name, setName] = useState(original.name);
  const [recipe, setRecipe] = useState(original.recipe);
  const [layer, setLayer] = useState(first);
  // 배합을 고치면 비슷한 만큼만 시편을 쓰고, 되돌리면 그대로 다시 쓴다.
  const [tested, setTested] = useState<MixedGlaze>(original);
  const [batchG, setBatchG] = useState(1000);
  const [tab, setTab] = useState<Tab>("result");
  const [materials, setMaterials] = useState<Material[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const fail = (reason: unknown) => setProblem(String(reason));
  useEffect(() => void api.listMaterials().then(setMaterials, fail), []);

  const [photo, setPhoto] = useState<LoadedPhoto | null>(null);
  const photoInput = useRef<HTMLInputElement>(null);
  const closePhoto = () => {
    if (photo) URL.revokeObjectURL(photo.url);
    setPhoto(null);
  };
  const openPhoto = async (file: File) => {
    try {
      const next = await readPhoto(file);
      closePhoto();
      setPhoto(next);
      setTab("sample");
      setProblem(null);
    } catch (reason) {
      fail((reason as Error).message);
    }
  };
  const dropping = usePhotoDrop((file) => void openPhoto(file));

  const kept = sameRecipe(recipe, tested.recipe);
  const glaze = useMemo<MixedGlaze>(() => ({ name, recipe, samples: kept ? tested.samples : carried(tested, recipe) }), [name, recipe, kept, tested]);
  const loans = useMemo(
    () => lenders(glaze, kiln.firing, [...mine, original]).slice(0, Math.min(MAX_LOANS, MAX_SAMPLES - glaze.samples.length)),
    [glaze, kiln.firing, mine, original],
  );
  const change = (next: Recipe) => {
    setRecipe(next);
    if (builtIn(name)) setName(`내 ${name}`);
  };
  const valid =
    totalOf(recipe.base) > 0 && [...recipe.base, ...recipe.additions].every(({ material }) => oxideTotal(material.oxides) <= 101);
  const { report } = fire(glaze, kiln.firing, kiln.clay);
  const saved = mine.some((one) => one.name === name);

  return (
    <>
      <dialog
        ref={dialog}
        className="recipe"
        aria-label="유약 배합"
        onCancel={(event) => {
          event.preventDefault();
          onCancel();
        }}
        // 앱의 단축키가 창 뒤에서 움직이지 않게 한다.
        onKeyDown={(event) => event.stopPropagation()}
      >
        <header>
          <TextField plain label="유약 이름" value={name} onCommit={setName} />
          <span>
            {firingText(kiln.firing)} · 콘 {coneOf(kiln.firing)}
          </span>
          <span className={report.basis === "guess" ? "badge" : "badge sure"}>{BASIS[report.basis]}</span>
          <span className="grow" />
          <Segmented<Tab> label="보기" value={tab} options={TABS} onChange={setTab} />
        </header>
        <div className="recipe-side">
          <RecipeTable
            recipe={recipe}
            batchG={batchG}
            mine={materials}
            onChange={change}
            onBatch={setBatchG}
            onSaveMaterial={(material) => void api.saveMaterial(material).then(setMaterials, fail)}
            onDeleteMaterial={(wanted) => void api.deleteMaterial(wanted).then(setMaterials, fail)}
          />
          <LayerFields layer={layer} glaze={glaze} kiln={kiln} dryG={batchG * (1 + totalOf(recipe.additions) / 100)} onCommit={setLayer} />
        </div>
        <div className="recipe-main">
          {!kept && tested.samples.length > 0 && (
            <p className="hint">
              {glaze.samples.length > 0 ? "배합이 달라져 시편을 비슷한 만큼만 씁니다." : "배합이 많이 달라져 시편을 쓰지 않습니다."} 배합을 되돌리면 그대로 다시 쓰입니다.
            </p>
          )}
          {loans.length > 0 && (
            <p className="hint loan">
              내 유약에 비슷한 배합의 시편이 {loans.length}개 있습니다.{" "}
              <button className="text" onClick={() => setTested({ ...glaze, samples: [...glaze.samples, ...loans] })}>
                빌려 쓰기
              </button>
            </p>
          )}
          {tab === "result" && <ResultView glaze={glaze} kiln={kiln} layer={layer} onLayer={setLayer} />}
          {tab === "trial" && (
            <TrialView
              glaze={glaze}
              kiln={kiln}
              layer={layer}
              mine={materials}
              others={[...mine, ...GLAZES]}
              onRecipe={change}
              onLayer={setLayer}
            />
          )}
          {tab === "sample" && (
            <SampleView
              glaze={glaze}
              kiln={kiln}
              thicknessMm={rawThickness(layer)}
              onSamples={(samples) => setTested({ name, recipe, samples })}
              onPhoto={() => photoInput.current?.click()}
              onPick={(thicknessMm) => setLayer({ type: "measured", thicknessMm })}
            />
          )}
        </div>
        <footer>
          {problem ? (
            <p role="alert">{problem}</p>
          ) : (
            <p className="hint">제게르식과 계량은 계산한 값이고, 색과 표면은 거기서 짐작한 모습입니다.</p>
          )}
          <span className="grow" />
          {saved && <button onClick={() => onDelete(name)}>내 유약 삭제</button>}
          <button
            disabled={!valid || builtIn(name)}
            title={builtIn(name) ? "이름을 바꾸면 저장할 수 있습니다" : undefined}
            onClick={() => onSave(glaze)}
          >
            {saved ? "내 유약 갱신" : "내 유약으로 저장"}
          </button>
          <span className="divider" />
          <button onClick={onCancel}>취소</button>
          <button className="primary" disabled={!valid} onClick={() => onApply(glaze, layer)}>
            기물에 입히기
          </button>
        </footer>
        {dropping && (
          <div className="drop-hint">
            <p>
              <Icon name="photo" size={32} />
              시편 사진을 놓으면 색을 읽습니다
            </p>
          </div>
        )}
        <input
          ref={photoInput}
          type="file"
          accept="image/*"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            event.target.value = ""; // 같은 파일을 다시 고를 수 있게 한다.
            if (file) void openPhoto(file);
          }}
        />
      </dialog>
      {photo && (
        <SamplePhoto
          key={photo.url}
          photo={photo}
          kiln={kiln}
          layer={layer}
          room={MAX_SAMPLES - glaze.samples.length}
          onCancel={closePhoto}
          onAdd={(samples) => {
            closePhoto();
            setTested({ name, recipe, samples: [...glaze.samples, ...samples] });
          }}
        />
      )}
    </>
  );
}
