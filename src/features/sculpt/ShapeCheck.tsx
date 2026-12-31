import { useEffect, useState } from "react";
import { checkShape } from "../../bridge/commands";
import type { Generator, ShapeCheck as Report } from "../../bridge/model";
import { isThin, shapeCautions } from "../inspector/cautions";
import { hasUnevenWall, isVessel } from "../objects/presets";

/** 벽을 점검할 만한 형상인지. */
export const checksShape = (generator: Generator) => hasUnevenWall(generator) || isVessel(generator);

type Props = {
  id: string;
  revision: number;
  minWallMm: number;
  /** 벽 두께가 정한 값과 다를 수 있는 형상이라 가장 얇은 곳도 보인다. */
  uneven: boolean;
  /** 손맛을 준 기물 */
  bent: boolean;
};

/** 두 두께가 같아 보이면 하나만 적는다. */
const span = (from: number, to: number) => (from.toFixed(1) === to.toFixed(1) ? to.toFixed(1) : `${from.toFixed(1)}–${to.toFixed(1)}`);

/** 벽 두께와 처짐, 표면 겹침 점검. 시간이 걸리므로 손을 멈춘 뒤에 한 번 계산한다. */
export function ShapeCheck({ id, revision, minWallMm, uneven, bent }: Props) {
  const [report, setReport] = useState<Report | null>(null);

  useEffect(() => {
    let stale = false;
    setReport(null);
    const timer = setTimeout(() => {
      checkShape(id).then(
        (next) => !stale && setReport(next),
        () => {}, // 그 사이 바뀌거나 지워진 객체
      );
    }, 700);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [id, revision]);

  if (!report) return <p className="hint">형상을 점검하는 중…</p>;
  const { thinnestMm, thinnestHeightMm, stand } = report;
  return (
    <dl className="check-result">
      {uneven && thinnestMm !== null && (
        <>
          <dt>가장 얇은 벽 (완성 크기)</dt>
          <dd role={isThin(report, minWallMm) ? "alert" : undefined}>
            {thinnestMm.toFixed(1)} mm · 바닥에서 {thinnestHeightMm!.toFixed(0)} mm 높이
          </dd>
        </>
      )}
      {stand && (
        <>
          <dt>흙 두께 (성형 크기{bent && ", 휘기 전"})</dt>
          <dd>{span(stand.thinnestMm, stand.thickestMm)} mm</dd>
        </>
      )}
      {shapeCautions(report).map(({ label, text }) => (
        <dd role="alert" key={label}>
          {text}
        </dd>
      ))}
    </dl>
  );
}
