import type { Lesson } from "./lessons";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

const GAP = 16;
const EDGE = 12;

/** 짚은 곳을 가리지 않으면서 창 안에 드는 말풍선의 왼쪽 위 자리. */
export function cardAt(spot: Box, side: Lesson["side"], card: { width: number; height: number }, room: { width: number; height: number }): [number, number] {
  const middle = spot.top + spot.height / 2 - card.height / 2;
  const [x, y] = {
    right: [spot.left + spot.width + GAP, middle],
    left: [spot.left - card.width - GAP, middle],
    above: [spot.left + GAP, spot.top - card.height - GAP],
    inside: [spot.left + GAP, spot.top + spot.height - card.height - GAP],
  }[side];
  const within = (value: number, size: number, whole: number) => Math.round(Math.max(EDGE, Math.min(value, whole - size - EDGE)));
  return [within(x, card.width, room.width), within(y, card.height, room.height)];
}

/** 스크롤되는 패널 안에서 실제로 보이는 부분. 거의 가려졌으면 null. */
export function visiblePart(spot: Box, panel: Box | null): Box | null {
  if (!spot.width || !spot.height) return null;
  if (!panel) return spot;
  const top = Math.max(spot.top, panel.top);
  const bottom = Math.min(spot.top + spot.height, panel.top + panel.height);
  return bottom - top < Math.min(24, spot.height * 0.6) ? null : { left: spot.left, top, width: spot.width, height: bottom - top }; // DOMRect는 펼쳐 담을 수 없다.
}
