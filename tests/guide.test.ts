import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import type { Project } from "../src/bridge/model";
import { EXAMPLES, type ExampleId } from "../src/features/guide/examples";
import { targetFor } from "../src/features/guide/places";
import { findTopics, GROUPS } from "../src/features/guide/topics";

const objectsOf = (id: ExampleId) => (JSON.parse(readFileSync(`src-tauri/examples/${id}.ceramic`, "utf8")) as Project).objects;
const topics = GROUPS.flatMap((group) => group.topics);

test("예제마다 파일이 있고, 해 볼 것이 가리키는 곳이 그 예제에 있다", () => {
  for (const { id, tries } of EXAMPLES) {
    assert.ok(existsSync(`src-tauri/examples/${id}.ceramic`), id);
    const objects = objectsOf(id);
    for (const { text, go } of tries) if (go) assert.notEqual(targetFor(go, objects, objects[0]), undefined, `${id}: ${text}`);
  }
});

test("작업대가 비어 있어도 모든 항목이 갈 곳을 안다", () => {
  for (const { title, go, example } of topics) {
    if (!go || targetFor(go, [], null) !== undefined) continue;
    assert.ok(example, title);
    const objects = objectsOf(example);
    assert.ok(targetFor(go, objects, objects[0]), `${title}: ${example} 예제에서 쓸 수 없다`);
  }
});

test("고른 기물이 맞으면 바꾸지 않고, 아니면 맞는 기물을 찾는다", () => {
  const [mug] = objectsOf("mug");
  const [bowl] = objectsOf("bowl");
  assert.equal(targetFor({ to: "section", title: "유약" }, [mug, bowl], bowl), bowl);
  assert.equal(targetFor({ to: "section", title: "석고 몰드" }, [bowl, mug], bowl), mug);
  assert.equal(targetFor({ to: "section", title: "석고 몰드" }, [bowl], bowl), undefined);
  assert.equal(targetFor({ to: "section", title: "점토" }, [], null), null);
});

test("가이드는 다른 말로도 찾고, 띄어 쓴 말은 모두 맞아야 한다", () => {
  const found = (query: string) => findTopics(query).flatMap((group) => group.topics.map((topic) => topic.title));
  assert.deepEqual(found("캐스팅"), ["석고 몰드"]);
  assert.ok(found("주전자").includes("물대"));
  assert.deepEqual(found("캐스팅 코일"), []);
  assert.equal(found(" ").length, topics.length);
});
