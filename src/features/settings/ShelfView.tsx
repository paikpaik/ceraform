import { useCallback, useEffect, useState, type ReactNode } from "react";
import * as api from "../../bridge/commands";
import type { Clay, Firing, Glaze, Material } from "../../bridge/model";
import { Icon } from "../../components/Icon";
import { IconButton } from "../../components/IconButton";
import { Segmented } from "../../components/Segmented";
import { TextField } from "../../components/TextField";
import { formula } from "../glaze/chemistry";
import { isMixed } from "../glaze/fired";
import { firingText } from "../glaze/firing";
import type { Kiln } from "../glaze/glazes";
import { Swatch } from "../glaze/Tile";

type Kind = "glaze" | "clay" | "firing" | "material";
const KINDS = [
  { value: "glaze", label: "유약" },
  { value: "clay", label: "점토" },
  { value: "firing", label: "가마" },
  { value: "material", label: "원료" },
] as const;

/** 저장하는 곳. 아직 없을 때 알려 준다. */
const EMPTY: Record<Kind, string> = {
  glaze: "저장한 유약이 없습니다. 유약 배합 창에서 이름을 붙여 저장하면 여기에 모입니다.",
  clay: "저장한 점토가 없습니다. 오른쪽 ‘점토’에서 값을 넣고 ‘새 프리셋 저장’을 누르면 여기에 모입니다.",
  firing: "저장한 가마가 없습니다. 오른쪽 ‘소성’에서 ‘내 가마로 저장’을 누르면 여기에 모입니다.",
  material: "고쳐서 저장한 원료가 없습니다. 유약 배합 창에서 원료의 분석값을 바꿔 저장하면 여기에 모입니다.",
};

interface Row {
  key: string;
  name: string;
  detail: string;
  mark: ReactNode;
  rename(to: string): Promise<unknown>;
  remove(): Promise<unknown>;
}

const glazeRow = (glaze: Glaze, kiln: Kiln): Row => ({
  key: glaze.name,
  name: glaze.name,
  detail: isMixed(glaze) ? `배합 · 시편 ${glaze.samples.length}개` : "색을 직접 정한 유약",
  mark: <Swatch glaze={glaze} kiln={kiln} />,
  rename: (to) => api.renameItem("glaze", glaze.name, to),
  remove: () => api.deleteGlaze(glaze.name),
});

const clayRow = (clay: Clay): Row => ({
  key: clay.presetId!,
  name: clay.name,
  detail: `수축 ${((1 - (1 - clay.dryingRate) * (1 - clay.firingRate)) * 100).toFixed(1)}% · ${clay.source === "measured" ? "직접 잰 값" : "예시 값"}`,
  mark: <span className="swatch" style={{ "--tone": clay.firedColor, "--gloss": 0 } as React.CSSProperties} />,
  rename: (name) => api.saveClay({ ...clay, name }),
  remove: () => api.deleteClay(clay.presetId!),
});

const firingRow = (firing: Firing): Row => ({
  key: firing.name,
  name: firing.name,
  detail: [firingText(firing), `유지 ${firing.holdMinutes}분`, firing.cones?.length && `콘 기록 ${firing.cones.length}번`].filter(Boolean).join(" · "),
  mark: <Icon name="mold" />,
  rename: (to) => api.renameItem("firing", firing.name, to),
  remove: () => api.deleteFiring(firing.name),
});

const materialRow = (material: Material): Row => ({
  key: material.name,
  name: material.name,
  detail: Object.entries(material.oxides)
    .sort(([, a], [, b]) => b! - a!)
    .slice(0, 3)
    .map(([oxide, percent]) => `${formula(oxide)} ${percent}%`)
    .join(" · "),
  mark: <Icon name="box" />,
  rename: (to) => api.renameItem("material", material.name, to),
  remove: () => api.deleteMaterial(material.name),
});

interface ShelfViewProps {
  kiln: Kiln;
  onChange(): void;
  onError(message: string | null): void;
}

/** 저장한 유약, 점토, 가마, 원료를 모아 보고 이름을 바꾸거나 지운다. */
export function ShelfView({ kiln, onChange, onError }: ShelfViewProps) {
  const [kind, setKind] = useState<Kind>("glaze");
  const [rows, setRows] = useState<Record<Kind, Row[]> | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const read = useCallback(async () => {
    try {
      const [glazes, clays, firings, materials] = await Promise.all([api.listGlazes(), api.listClays(), api.listFirings(), api.listMaterials()]);
      setRows({
        glaze: glazes.map((glaze) => glazeRow(glaze, kiln)),
        clay: clays.map(clayRow),
        firing: firings.map(firingRow),
        material: materials.map(materialRow),
      });
    } catch (reason) {
      onError(String(reason));
    }
  }, [kiln.clay, kiln.firing, onError]);
  useEffect(() => void read(), [read]);

  const change = async (request: Promise<unknown>) => {
    onError(null);
    setDeleting(null);
    try {
      await request;
      onChange();
    } catch (reason) {
      onError(String(reason));
    }
    await read();
  };

  if (!rows) return null;
  return (
    <>
      <Segmented<Kind>
        label="종류"
        value={kind}
        options={KINDS.map(({ value, label }) => ({ value, label: rows[value].length ? `${label} ${rows[value].length}` : label }))}
        onChange={(next) => {
          setKind(next);
          setDeleting(null);
        }}
      />
      {rows[kind].length === 0 ? (
        <p className="hint">{EMPTY[kind]}</p>
      ) : (
        <>
          <ul className="shelf">
            {rows[kind].map((row) => (
              <li key={row.key}>
                {row.mark}
                <div>
                  <TextField plain label={`${row.name} 이름`} value={row.name} onCommit={(to) => void change(row.rename(to))} />
                  <small>{row.detail}</small>
                </div>
                {deleting === row.key ? (
                  <span className="ends">
                    <button onClick={() => setDeleting(null)}>취소</button>
                    <button className="danger" onClick={() => void change(row.remove())}>
                      완전히 지우기
                    </button>
                  </span>
                ) : (
                  <IconButton icon="trash" label={`${row.name} 지우기`} onClick={() => setDeleting(row.key)} />
                )}
              </li>
            ))}
          </ul>
          <p className="hint">이름을 눌러 바꿀 수 있습니다. 이미 작품에 쓴 것은 여기서 지우거나 바꿔도 그대로 남습니다.</p>
        </>
      )}
    </>
  );
}
