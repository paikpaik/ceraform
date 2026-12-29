import assert from "node:assert/strict";
import { test } from "node:test";
import type { Handle } from "../src/bridge/model";
import { overlay } from "../src/features/chat/shapes";

const handle: Handle = {
  type: "sweep",
  path: [[0, 25], [28, 0], [0, -25]],
  widthMm: 16,
  thicknessMm: 8,
  end: null,
  section: "oval",
  flareMm: 0,
};

test("대화로 손잡이 끝의 폭만 줘도 두께는 시작과 같다", () => {
  const next = overlay(handle, { widthMm: 20, end: { widthMm: 10 }, section: "groove" }) as Handle;
  assert.deepEqual(next.end, { widthMm: 10, thicknessMm: 8 });
  assert.equal(next.section, "groove");
  assert.equal((overlay(next, { end: null }) as Handle).end, null);
  assert.throws(() => overlay(handle, { end: { depthMm: 3 } }));
});
