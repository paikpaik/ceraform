import { useEffect, useState } from "react";
import * as api from "../../bridge/commands";
import type { Coat, CoatArea, Firing, Glaze, PlainGlaze, SceneObject } from "../../bridge/model";
import { ColorField } from "../../components/ColorField";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { RangeField } from "../../components/RangeField";
import { Section } from "../../components/Section";
import { Segmented } from "../../components/Segmented";
import { TextField } from "../../components/TextField";
import { MAX_COATS } from "../viewport/glaze";
import { sameRecipe } from "./chemistry";
import { BASIS, fire, flowOf, isMixed, meltName, rawThickness, reachesFloor } from "./fired";
import { FiringFields } from "./FiringPanel";
import { firstCoat, GLAZES, overCoat, type Kiln } from "./glazes";
import { LayerFields } from "./LayerFields";
import { ColorBand } from "./OutlookView";
import { RecipeDialog } from "./RecipeDialog";
import { Swatch } from "./Tile";

const AREAS = [
  { value: "all", label: "전체" },
  { value: "outside", label: "겉" },
  { value: "inside", label: "안" },
] as const;

const LOOKS = [
  ["gloss", "광택"],
  ["opacity", "불투명도"],
  ["breaking", "모서리 비침"],
  ["speckle", "철 반점"],
  ["crackle", "빙렬"],
] as const;

const rangeOf = ({ fromMm, toMm }: Coat) => (toMm === null ? `${fromMm} mm부터` : `${fromMm}–${toMm} mm`);

const sameLook = (a: Glaze, b: Glaze) =>
  isMixed(a)
    ? isMixed(b) && sameRecipe(a.recipe, b.recipe) && JSON.stringify(a.samples) === JSON.stringify(b.samples)
    : !isMixed(b) && a.color === b.color && LOOKS.every(([key]) => a[key] === b[key]);

/** 배합에서 짐작한 결과와 살펴볼 점. */
function MixedSummary({ coat, kiln, onOpen }: { coat: Coat; kiln: Kiln; onOpen(): void }) {
  if (!isMixed(coat.glaze)) return null;
  const fired = fire(coat.glaze, kiln.firing, kiln.clay);
  const { melt, surface, notes, basis } = fired.report;
  return (
    <div className="tool">
      <p className="outcome">
        {surface} · {meltName(melt)}
        <span className={basis === "guess" ? "badge" : "badge sure"}>{BASIS[basis]}</span>
      </p>
      <ColorBand glaze={coat.glaze} kiln={kiln} layer={coat.layer} />
      {reachesFloor(coat, fired) && (
        <p role="alert">약 {flowOf(fired, rawThickness(coat.layer)).toFixed(0)} mm 흘러 판에 붙을 수 있습니다</p>
      )}
      {notes.map((note) => (
        <p key={note} className="hint">
          {note}
        </p>
      ))}
      <button className="wide" onClick={onOpen}>
        배합 보기와 고치기
      </button>
    </div>
  );
}

interface GlazePanelProps {
  object: SceneObject;
  /** 프로젝트의 소성과 흙. */
  kiln: Kiln;
  /** null이면 미리보기를 끝낸다. */
  onPreview(coats: Coat[] | null): void;
  onCommit(coats: Coat[]): void;
  /** null이면 프로젝트의 소성을 따른다. */
  onFiring(firing: Firing | null): void;
  onError(message: string): void;
}

export function GlazePanel({ object, kiln: shared, onPreview, onCommit, onFiring, onError }: GlazePanelProps) {
  const { coats } = object;
  const kiln = object.firing ? { ...shared, firing: object.firing } : shared;
  const [mixing, setMixing] = useState(false);
  const [chosen, setChosen] = useState(coats.length - 1);
  const [mine, setMine] = useState<Glaze[]>([]);
  useEffect(() => void api.listGlazes().then(setMine, (reason) => onError(String(reason))), [onError]);

  // 실행 취소로 겹이 줄어도 있는 겹을 가리킨다.
  const at = Math.min(Math.max(chosen, 0), coats.length - 1);
  const coat = coats[at] as Coat | undefined;
  const saved = coat && mine.find((glaze) => glaze.name === coat.glaze.name);

  const withCoat = (patch: Partial<Coat>) => coats.map((old, i) => (i === at ? { ...old, ...patch } : old));
  const change = (patch: Partial<Coat>) => onCommit(withCoat(patch));
  const tune = (patch: Partial<PlainGlaze>) => withCoat({ glaze: { ...(coat!.glaze as PlainGlaze), ...patch } });
  const pick = (glaze: Glaze) => (coat ? change({ glaze }) : onCommit([firstCoat(glaze, object)]));
  const store = (request: Promise<Glaze[]>) => request.then(setMine, (reason) => onError(String(reason)));
  const addOver = async () => {
    try {
      const { finished } = await api.inspectObject(object.id);
      const next = GLAZES.find((glaze) => !coats.some((old) => old.glaze.name === glaze.name) && isMixed(glaze) && glaze.recipe.additions.length > 0)!;
      onCommit([...coats, overCoat(next, finished.height)]);
      setChosen(coats.length);
    } catch (reason) {
      onError(String(reason));
    }
  };

  return (
    <Section title="유약" summary={coats.length ? coats.map(({ glaze }) => glaze.name).join(" + ") : "없음"}>
      {coats.length > 0 && (
        <ul className="coats">
          {coats.map((one, i) => (
            <li key={i}>
              <button className="item" aria-pressed={i === at} onClick={() => setChosen(i)}>
                <Swatch glaze={one.glaze} kiln={kiln} layer={one.layer} />
                <span>{one.glaze.name}</span>
                <small>{rangeOf(one)}</small>
              </button>
              <IconButton
                icon="close"
                label={`${one.glaze.name} 벗기기`}
                onClick={() => {
                  onCommit(coats.filter((_, k) => k !== i));
                  if (i < at) setChosen(at - 1);
                }}
              />
            </li>
          ))}
        </ul>
      )}
      {coats.length > 0 && coats.length < MAX_COATS && (
        <button className="wide" onClick={() => void addOver()}>
          <Icon name="add" size={16} />위에 덧입히기
        </button>
      )}
      <div className="glazes" role="group" aria-label="유약 고르기">
        {[...GLAZES, ...mine].map((glaze, i) => (
          <button
            key={i}
            title={glaze.name}
            aria-pressed={coat !== undefined && coat.glaze.name === glaze.name && sameLook(coat.glaze, glaze)}
            onClick={() => pick(glaze)}
          >
            <Swatch glaze={glaze} kiln={kiln} />
            <span>{glaze.name}</span>
          </button>
        ))}
      </div>
      {coat && (
        <>
          {isMixed(coat.glaze) && <MixedSummary coat={coat} kiln={kiln} onOpen={() => setMixing(true)} />}
          {isMixed(coat.glaze) && <LayerFields layer={coat.layer} glaze={coat.glaze} kiln={kiln} onCommit={(layer) => change({ layer })} />}
          <Segmented<CoatArea> label="입힐 곳" value={coat.area} options={AREAS} onChange={(area) => change({ area })} />
          {(coat.area !== "inside" || coat.levelInside) && (
            <NumberField label="아래 끝" min={0} value={coat.fromMm} onCommit={(fromMm) => change({ fromMm })} />
          )}
          {coat.area !== "outside" && (
            <label className="check">
              <input
                type="checkbox"
                checked={!coat.levelInside}
                onChange={(event) => change({ levelInside: !event.target.checked })}
              />
              안쪽은 바닥까지
            </label>
          )}
          <label className="check">
            <input
              type="checkbox"
              checked={coat.toMm === null}
              onChange={(event) => {
                if (event.target.checked) return change({ toMm: null });
                void api
                  .inspectObject(object.id)
                  .then(({ finished }) => change({ toMm: Math.max(coat.fromMm + 1, Math.round(finished.height / 2)) }))
                  .catch((reason) => onError(String(reason)));
              }}
            />
            입술까지
          </label>
          {coat.toMm !== null && (
            <NumberField label="위 끝" min={0} value={coat.toMm} onCommit={(toMm) => change({ toMm })} />
          )}
          <NumberField label={isMixed(coat.glaze) ? "흘러내림 더하기" : "흘러내림"} min={0} value={coat.dripMm} onCommit={(dripMm) => change({ dripMm })} />
          {coat.area !== "inside" && (
            <label className="check">
              <input
                type="checkbox"
                checked={coat.underside}
                onChange={(event) => change({ underside: event.target.checked })}
              />
              {object.generator.type === "lid" ? "뚜껑 밑면도" : "굽 안쪽도"}
            </label>
          )}
          {!isMixed(coat.glaze) && (<details className="fine">
            <summary>유약 다듬기</summary>
            <TextField label="유약 이름" value={coat.glaze.name} onCommit={(name) => onCommit(tune({ name }))} />
            <ColorField
              label="색"
              value={coat.glaze.color}
              onPreview={(color) => onPreview(color === null ? null : tune({ color }))}
              onCommit={(color) => onCommit(tune({ color }))}
            />
            {LOOKS.map(([key, label]) => (
              <RangeField
                key={key}
                label={label}
                value={(coat.glaze as PlainGlaze)[key]}
                onPreview={(value) => onPreview(value === null ? null : tune({ [key]: value }))}
                onCommit={(value) => onCommit(tune({ [key]: value }))}
              />
            ))}
            <div className="actions">
              <button
                disabled={saved ? sameLook(saved, coat.glaze) : GLAZES.some(({ name }) => name === coat.glaze.name)}
                title={
                  !saved && GLAZES.some(({ name }) => name === coat.glaze.name) ? "이름을 바꾸면 저장할 수 있습니다" : undefined
                }
                onClick={() => void store(api.saveGlaze(coat.glaze))}
              >
                {saved ? "내 유약 갱신" : "내 유약으로 저장"}
              </button>
              {saved && <button onClick={() => void store(api.deleteGlaze(saved.name))}>내 유약 삭제</button>}
            </div>
          </details>)}
          <p className="hint">{isMixed(coat.glaze) ? "색과 표면은 배합에서 짐작한 모습입니다. 구운 시편을 넣으면 더 정확해집니다." : "색은 직접 정한 모습이라 소성을 바꾸어도 그대로입니다."}</p>
          <label className="check">
            <input type="checkbox" checked={object.firing !== null} onChange={(event) => onFiring(event.target.checked ? shared.firing : null)} />
            이 기물만 따로 굽기
          </label>
          {object.firing && (
            <div className="tool">
              <FiringFields firing={object.firing} onChange={onFiring} onError={onError} />
            </div>
          )}
          {mixing && isMixed(coat.glaze) && (
            <RecipeDialog
              glaze={coat.glaze}
              layer={coat.layer}
              kiln={kiln}
              mine={mine}
              onSave={(glaze) => void store(api.saveGlaze(glaze))}
              onDelete={(name) => void store(api.deleteGlaze(name))}
              onCancel={() => setMixing(false)}
              onApply={(glaze, layer) => {
                setMixing(false);
                change({ glaze, layer });
              }}
            />
          )}
        </>
      )}
    </Section>
  );
}
