import assert from "node:assert/strict";
import { test } from "node:test";
import type { DocumentView, Project, SceneObject } from "../src/bridge/model";
import { changesBetween, Ledger } from "../src/features/chat/ledger";
import { bookFrom, doingFrom, messageWith, newTalk, put, write, type Item, type Line } from "../src/features/chat/talk";

const box = (id: string, heightMm: number, x = 0) =>
  ({
    id,
    name: `상자 ${id}`,
    generator: { type: "box", widthMm: 50, depthMm: 50, heightMm },
    transform: { position: [x, 0, 0], rotationQuaternion: [0, 0, 0, 1] },
    coats: [],
    firing: null,
    mold: null,
    textures: [],
  }) as unknown as SceneObject;
const doc = (revision: number, objects: SceneObject[], projectId = "p") =>
  ({ revision, project: { projectId, name: "시험", clay: { name: "백자" }, firing: { name: "환원" }, objects } as unknown as Project }) as DocumentView;

test("Claude가 본 뒤로 사용자가 바꾼 객체만 막는다", async () => {
  const ledger = new Ledger();
  const first = doc(1, [box("a", 50), box("b", 50)]);
  assert.equal(ledger.begin(first, "대화", true), null);
  const byHand = doc(2, [box("a", 80), box("b", 50)]);
  assert.deepEqual(ledger.stale(byHand, { type: "deleteObject", id: "a" }).ids, ["a"]);
  assert.deepEqual(ledger.stale(byHand, { type: "deleteObject", id: "b" }).ids, []);
  // b를 고친 뒤에도 a가 바뀐 것은 여전히 모른다.
  const byClaude = doc(3, [box("a", 80), box("b", 60)]);
  ledger.wrote(byHand, byClaude);
  assert.deepEqual(ledger.stale(byClaude, { type: "joinObjects", ids: ["a", "b"], operation: "union" }).ids, ["a"]);
  assert.deepEqual(await changesBetween(ledger.before(byClaude)!, byClaude.project), ["상자 a 높이 50 → 80 mm"]);
});

test("한 답의 편집은 사용자의 편집이 끼지 않았을 때만 한 번에 되돌린다", () => {
  const ledger = new Ledger();
  const docs = [1, 2, 3, 4].map((n) => doc(n, [box("a", 40 + n)]));
  ledger.begin(docs[0], "대화", true);
  assert.equal(ledger.end().undoable, false);
  ledger.begin(docs[0], "대화", false);
  ledger.wrote(docs[0], docs[1]);
  ledger.wrote(docs[1], docs[2]);
  assert.deepEqual(ledger.end(), { steps: 2, revision: 3, undoable: true });
  ledger.begin(docs[0], "대화", false);
  ledger.wrote(docs[0], docs[1]);
  ledger.wrote(docs[2], docs[3]);
  assert.equal(ledger.end().undoable, false);
});

test("다른 대화나 다른 프로젝트에서는 아는 것이 없다", () => {
  const ledger = new Ledger();
  const one = doc(1, [box("a", 50)]);
  ledger.begin(one, "가", true);
  ledger.end();
  assert.ok(ledger.begin(one, "가", false));
  assert.equal(ledger.strayed(doc(1, [], "q")), true);
  ledger.end();
  assert.equal(ledger.begin(one, "나", false), null);
  ledger.end();
  // 대화창 밖의 Claude가 본 것은 이 대화가 아는 것이 아니다.
  ledger.learn(one);
  assert.equal(ledger.begin(one, "나", false), null);
  ledger.end();
  assert.equal(ledger.begin(doc(1, [], "q"), "나", false), null);
});

test("답을 문단으로 쌓고 하는 일을 알린다", () => {
  const start = (type: string, name?: string): Line => ({ type: "stream_event", event: { type: "content_block_start", content_block: { type, name } } });
  const text = (value: string): Line => ({ type: "stream_event", event: { type: "content_block_delta", delta: { type: "text_delta", text: value } } });
  let items: Item[] = [];
  for (const line of [start("text"), text("입구를 "), text("넓힙니다."), start("tool_use"), start("text"), text("끝났습니다.")]) items = write(items, line);
  assert.deepEqual(items.map((item) => item.type === "claude" && item.text), ["입구를 넓힙니다.", "끝났습니다."]);
  assert.equal(doingFrom(start("tool_use", "mcp__ceraform__look")), "화면 보기");
  assert.equal(doingFrom(text("가")), null);
});

test("대화를 고치면 앞으로 오고, 잃은 세션에는 지난 말을 붙인다", () => {
  const [a, b] = [newTalk(), newTalk()];
  const book = put({ project: "p", talks: [a, b] }, b.id, (talk) => ({ ...talk, session: "s" }));
  assert.deepEqual(book.talks.map((talk) => talk.id), [b.id, a.id]);
  assert.deepEqual(bookFrom("p", { talks: 3 }).talks, []);
  const message = messageWith({}, "더 넓게", [{ type: "you", text: "컵", photos: [], touched: [] }, { type: "claude", text: "만들었습니다" }]);
  assert.match(message, /사용자: 컵\n당신: 만들었습니다/);
  assert.ok(message.endsWith("더 넓게"));
});
