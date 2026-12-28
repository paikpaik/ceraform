import { useState } from "react";
import type { Ingredient, Material, Recipe } from "../../bridge/model";
import { IconButton } from "../../components/IconButton";
import { NumberField } from "../../components/NumberField";
import { TextField } from "../../components/TextField";
import { formula, OXIDES, oxideTotal, totalOf } from "./chemistry";
import { findMaterial, MATERIALS } from "./materials";

/** 원료 고르기. 직접 고친 원료가 같은 이름의 기본 원료를 대신한다. */
export function MaterialSelect({ label, value = "", mine, onPick }: {
  label: string;
  value?: string;
  mine: Material[];
  onPick(material: Material): void;
}) {
  return (
    <select aria-label={label} value={value} onChange={(event) => onPick(findMaterial(event.target.value, mine)!)}>
      <option value="" disabled>
        {label}
      </option>
      {mine.length > 0 && (
        <optgroup label="내 원료">
          {mine.map(({ name }) => (
            <option key={name}>{name}</option>
          ))}
        </optgroup>
      )}
      {MATERIALS.map(({ group, items }) => (
        <optgroup key={group} label={group}>
          {items
            .filter(({ name }) => !mine.some((one) => one.name === name))
            .map(({ name }) => (
              <option key={name}>{name}</option>
            ))}
        </optgroup>
      ))}
    </select>
  );
}

function AnalysisFields({ material, onChange, onSave, onDelete }: {
  material: Material;
  onChange(material: Material): void;
  onSave(): void;
  /** 저장한 원료일 때만 있다. */
  onDelete?(): void;
}) {
  const set = (key: string, value: number) => {
    const oxides = { ...material.oxides, [key]: Math.min(100, value) };
    if (value <= 0) delete oxides[key];
    onChange({ ...material, oxides, note: "직접 넣은 분석값" });
  };
  const total = oxideTotal(material.oxides);
  return (
    <div className="tool analysis">
      <TextField label="원료 이름" value={material.name} onCommit={(name) => onChange({ ...material, name })} />
      <div className="oxides">
        {OXIDES.map((key) => (
          <NumberField key={key} label={key} short={formula(key)} unit="" min={0} value={material.oxides[key] ?? 0} onCommit={(value) => set(key, value)} />
        ))}
      </div>
      <p className={total > 101 ? "hint wrong" : "hint"}>
        {total > 101 ? `합이 ${total.toFixed(1)}%입니다. 100%를 넘을 수 없습니다.` : `굽는 동안 ${Math.max(0, 100 - total).toFixed(1)}%가 날아갑니다. ${material.note}.`}
      </p>
      <div className="actions">
        <button disabled={total > 101} onClick={onSave}>
          내 원료로 저장
        </button>
        {onDelete && <button onClick={onDelete}>내 원료 삭제</button>}
      </div>
    </div>
  );
}

interface RecipeTableProps {
  recipe: Recipe;
  batchG: number;
  mine: Material[];
  onChange(recipe: Recipe): void;
  onBatch(grams: number): void;
  onSaveMaterial(material: Material): void;
  onDeleteMaterial(name: string): void;
}

const grams = (value: number) => (value >= 100 ? value.toFixed(0) : value >= 10 ? value.toFixed(1) : value.toFixed(2));

export function RecipeTable({ recipe, batchG, mine, onChange, onBatch, onSaveMaterial, onDeleteMaterial }: RecipeTableProps) {
  const [open, setOpen] = useState<string | null>(null);
  const total = totalOf(recipe.base);

  const rows = (part: keyof Recipe, whole: number) => {
    const list = recipe[part];
    const put = (next: Ingredient[]) => onChange({ ...recipe, [part]: next });
    const edit = (at: number, patch: Partial<Ingredient>) => put(list.map((old, i) => (i === at ? { ...old, ...patch } : old)));
    return (
      <>
        <ul className="ingredients">
          {list.map(({ material, amount }, i) => (
            <li key={i}>
              <NumberField
                label={material.name}
                unit="%"
                min={0}
                step={part === "additions" ? 0.1 : 1}
                value={amount}
                onCommit={(value) => edit(i, { amount: Math.max(0, value) })}
              />
              <span className="grams">{grams((amount / (whole || 1)) * batchG)} g</span>
              <IconButton
                icon="chevron"
                label={`${material.name} 분석값`}
                pressed={open === `${part}${i}`}
                onClick={() => setOpen(open === `${part}${i}` ? null : `${part}${i}`)}
              />
              <IconButton
                icon="close"
                label={`${material.name} 빼기`}
                disabled={part === "base" && list.length === 1}
                onClick={() => {
                  setOpen(null);
                  put(list.filter((_, k) => k !== i));
                }}
              />
              {open === `${part}${i}` && (
                <AnalysisFields
                  material={material}
                  onChange={(next) => edit(i, { material: next })}
                  onSave={() => onSaveMaterial(material)}
                  onDelete={mine.some(({ name }) => name === material.name) ? () => onDeleteMaterial(material.name) : undefined}
                />
              )}
            </li>
          ))}
        </ul>
        <MaterialSelect
          label={part === "base" ? "원료 더하기" : "발색제나 유백제 더하기"}
          mine={mine}
          onPick={(material) => put([...list, { material, amount: part === "base" ? 5 : 1 }])}
        />
      </>
    );
  };

  return (
    <>
      <h3>
        기본 배합
        <small>
          합 {total.toFixed(1)}%
          {Math.abs(total - 100) > 0.05 && (
            <button
              className="text"
              onClick={() =>
                onChange({ ...recipe, base: recipe.base.map((row) => ({ ...row, amount: Math.round((row.amount / total) * 1e4) / 100 })) })
              }
            >
              100으로 맞추기
            </button>
          )}
        </small>
      </h3>
      {rows("base", total)}
      <h3>
        첨가<small>기본 배합 100에 더하는 양</small>
      </h3>
      {rows("additions", 100)}
      <h3>계량</h3>
      <NumberField label="기본 배합의 마른 무게" unit="g" min={1} step={100} value={batchG} onCommit={(value) => onBatch(Math.max(1, value))} />
    </>
  );
}
