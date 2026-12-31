import { useEffect, useState } from "react";
import { checkShape } from "../../bridge/commands";
import type { ShapeCheck as Report } from "../../bridge/model";

/** 두꺼운 곳이 얇은 벽의 이 배를 넘으면 따로 말라 금이 가기 쉽다고 알린다. */
const UNEVEN = 3;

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
  const { thinnestMm, thinnestHeightMm, selfIntersecting, stand } = report;
  const droop = stand?.droop && stand.droop.load > 1 ? stand.droop : null;
  const lumpy = stand !== null && stand.thickestMm > UNEVEN * stand.thinnestMm;
  const thin = thinnestMm !== null && thinnestMm < minWallMm - 0.1;
  return (
    <dl className="check-result">
      {uneven && thinnestMm !== null && (
        <>
          <dt>가장 얇은 벽 (완성 크기)</dt>
          <dd role={thin ? "alert" : undefined}>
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
      {droop && (
        <dd role="alert">
          바닥에서 {droop.heightMm.toFixed(0)} mm 높이의 {droop.inward ? "어깨가 안으로" : "벽이 바깥으로"} {droop.reachMm.toFixed(0)} mm
          눕듯이 뻗어, 젖은 흙이면 처지기 쉽습니다. 꾸덕해질 때까지 받치거나 벽을 더 세워 주세요. 흙의 무르기에 따라 다른 어림입니다.
        </dd>
      )}
      {lumpy && (
        <dd role="alert">
          바닥에서 {stand.thickestHeightMm.toFixed(0)} mm 높이의 흙이 {stand.thickestMm.toFixed(1)} mm로, 얇은 벽의{" "}
          {(stand.thickestMm / stand.thinnestMm).toFixed(1)}배입니다. 따로 말라 금이 가기 쉬우니 두께를 맞추거나 천천히 말려 주세요.
        </dd>
      )}
      {selfIntersecting && (
        <dd role="alert">표면이 서로 뚫고 지나가는 곳이 있습니다. 다듬기로 펴거나 실행 취소해 주세요.</dd>
      )}
    </dl>
  );
}
