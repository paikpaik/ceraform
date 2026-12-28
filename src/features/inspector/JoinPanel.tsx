import { useState } from "react";
import type { BooleanOperation, SceneObject } from "../../bridge/model";
import { isLid, isVessel } from "../objects/presets";

interface JoinPanelProps {
  objects: SceneObject[];
  /** 첫 ID가 기준 파트다. */
  onJoin(ids: string[], operation: BooleanOperation): void;
  onFitLid(vessel: string, lid: string): void;
}

/** 여러 파트를 골랐을 때의 합치기와 빼기. */
export function JoinPanel({ objects, onJoin, onFitLid }: JoinPanelProps) {
  const [chosen, setChosen] = useState<string | null>(null);
  // 손잡이나 뚜껑은 기물에 붙이는 쪽이므로 속이 빈 기물을 먼저 기준으로 삼는다.
  const base =
    objects.find((object) => object.id === chosen) ??
    objects.find((object) => isVessel(object.generator)) ??
    objects.find((object) => object.generator.type !== "sweep") ??
    objects[0];
  const others = objects.filter((object) => object !== base);
  const join = (operation: BooleanOperation) =>
    onJoin([base.id, ...others.map((object) => object.id)], operation);

  const lid = objects.length === 2 && objects.find((object) => isLid(object.generator));
  const vessel = lid && objects.find((object) => object !== lid && isVessel(object.generator));

  return (
    <section>
      <h2>파트 {objects.length}개 선택</h2>
      {lid && vessel && (
        <div className="sculpt">
          <button className="wide" onClick={() => onFitLid(vessel.id, lid.id)}>
            뚜껑 크기를 입구에 다시 맞추기
          </button>
        </div>
      )}
      <label className="field">
        <span>기준 파트</span>
        <select value={base.id} onChange={(event) => setChosen(event.target.value)}>
          {objects.map((object) => (
            <option key={object.id} value={object.id}>
              {object.name}
            </option>
          ))}
        </select>
      </label>
      <div className="grid-2">
        <button onClick={() => join("union")}>합치기</button>
        <button onClick={() => join("difference")}>빼기</button>
      </div>
      <p className="hint">
        합치기: {base.name}에 나머지 파트를 붙입니다.
        <br />
        빼기: {base.name}에서 나머지 파트 모양만큼 깎아 냅니다.
      </p>
      <p className="hint">원본 파트는 안에 보존되어 나중에 고치거나 분리할 수 있습니다.</p>
    </section>
  );
}
