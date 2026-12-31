import assert from "node:assert/strict";
import { test } from "node:test";
import type { Clay } from "../src/bridge/model";
import { choicesFor, restoredText, sameClay } from "../src/features/settings/settings";

const clay = (name: string, presetId: string | null, dryingRate = 0.05): Clay => ({
  presetId, name, dryingRate, firingRate: 0.07, densityGPerCm3: 1.8, firedColor: "#c79a78", expansion: 6.64, source: "example",
});
const saved = [clay("백자", "a"), clay("분청", "b")];
const groups = [{ title: "저장한 점토", items: saved }];

test("새 작품의 흙은 저장한 것과 지금 작품의 것에서 고른다", () => {
  const { list, at } = choicesFor(clay("백자", "a", 0.09), groups, clay("시험 흙", null), sameClay);
  assert.deepEqual(list.map(({ item }) => item.name), ["백자", "분청", "시험 흙"]);
  assert.equal(at, 0, "프리셋은 값이 달라져도 같은 것이다");
  assert.equal(choicesFor(null, groups, saved[1], sameClay).list.length, 2, "지금 작품의 흙이 이미 있으면 되풀이하지 않는다");
});

test("프리셋을 지워도 정해 둔 흙은 목록에 남는다", () => {
  const { list, at } = choicesFor(clay("지운 흙", "z"), groups, saved[0], sameClay);
  assert.deepEqual(list[at], { title: "정해 둔 값", item: clay("지운 흙", "z") });
});

test("되돌린 결과를 있는 그대로 알린다", () => {
  assert.equal(restoredText({ added: 0, renamed: [], same: 3 }), "백업에 든 것이 이미 모두 있습니다");
  assert.equal(restoredText({ added: 0, renamed: [], same: 0 }), "백업에 저장한 항목이 없습니다");
  assert.match(restoredText({ added: 2, renamed: ["재유 (2)"], same: 1 }), /2개를 더했습니다.*재유 \(2\).*1개는 그대로/);
});
