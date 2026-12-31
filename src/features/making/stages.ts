import type { Freeform, Generator, Part, PieceSummary, Point, SceneObject, Size, Transform, Vec3 } from "../../bridge/model";
import { feetDrop } from "../feet/feet";
import type { Shown } from "../viewport/scene";

/** 흙의 상태마다 화면에 칠할 색. */
export const TINT = { wet: "#a3968a", dry: "#cfc5b8", bisque: "#e0bda6" };

const STILL: Transform["rotationQuaternion"] = [0, 0, 0, 1];
/** Y축으로 선 것을 X축으로 눕힌다. */
const LYING: Transform["rotationQuaternion"] = [0, 0, -Math.SQRT1_2, Math.SQRT1_2];

const bare = (object: SceneObject): Shown => ({ ...object, coats: [], textures: [], touch: null, mold: null });

/** 작업대 위에 놓은 흙. 치수는 이미 성형 크기다. */
export function clayOn(object: SceneObject, key: string, generator: Generator, position: Vec3 = [0, 0, 0], lying = false): Shown {
  return { ...bare(object), id: `making/${key}`, generator, transform: { position, rotationQuaternion: lying ? LYING : STILL }, tint: TINT.wet };
}

/** 만들고 있는 기물. 굽이나 다리를 붙였으면 그 높이만큼 올려 세운다. */
export function pieceOn(object: SceneObject, generator: Generator, scale: number, more: Partial<Shown> = {}): Shown {
  return {
    ...bare(object),
    id: "making/piece",
    generator,
    transform: { position: [0, feetDrop(generator) * scale, 0], rotationQuaternion: STILL },
    scale,
    tint: TINT.wet,
    ...more,
  };
}

/** 이 높이 위를 덜어 낸 모습. 쌓거나 세우는 중간을 보인다. */
export function upTo(generator: Generator, heightMm: number, size: Size): Generator {
  const still: Transform = { position: [0, 0, 0], rotationQuaternion: STILL };
  // 가운데가 어긋난 기물도 모두 덮을 만큼 넉넉하게 덜어 낸다.
  const across = 3 * Math.max(size.width, size.depth) + 50;
  return {
    type: "boolean",
    operation: "difference",
    trimInside: false,
    parts: [
      { name: "몸통", transform: still, generator },
      {
        name: "덜어 낼 곳",
        transform: { ...still, position: [0, heightMm, 0] },
        generator: { type: "box", widthMm: across, depthMm: across, heightMm: size.height * 2 + 50, wallMm: null },
      },
    ],
  };
}

export type Work = "feet" | "spout" | "handle" | "other" | "cut" | "sculpt";

/** 몸통 다음에 이어지는 일 하나와, 거기까지 한 모습. */
export interface Added {
  work: Work;
  names: string[];
  generator: Generator;
}

/** 바닥이 단단할 때 뒤집어 굽부터 붙이고, 튀어나온 것과 구멍은 뒤로 미룬다. */
const ORDER: Work[] = ["feet", "spout", "handle", "other", "cut"];

function workOf({ generator }: Part): Work {
  if (generator.type === "feet" || generator.type === "spout") return generator.type;
  return generator.type === "sweep" ? "handle" : "other";
}

export function additions(generator: Generator): Added[] {
  if (generator.type === "sculpted") return [...additions(generator.source), { work: "sculpt", names: [], generator }];
  if (generator.type !== "boolean") return [];
  const [body, ...parts] = generator.parts;
  const works = parts.map((part) => (generator.operation === "difference" ? "cut" : workOf(part)));
  let placed = [body];
  const steps = ORDER.flatMap((work): Added[] => {
    const now = parts.filter((_, i) => works[i] === work);
    if (!now.length) return [];
    placed = [...placed, ...now];
    return [{ work, names: [...new Set(now.map(({ name }) => name))], generator: { ...generator, parts: placed } }];
  });
  return [...additions(body.generator), ...steps];
}

/** 판에서 잘라 낼 조각들의 자리. 같은 두께끼리 한 판이다. */
export interface Slab {
  thicknessMm: number;
  widthMm: number;
  depthMm: number;
  /** 조각의 가운데. 판의 가운데가 [0, 0]이다. */
  spots: { piece: PieceSummary; at: Point }[];
}

/** 조각 사이와 판 가장자리에 남기는 틈. */
const GAP_MM = 12;

export function slabsFor(pieces: PieceSummary[]): Slab[] {
  const thicknesses = [...new Set(pieces.map(({ thicknessMm }) => Math.round(thicknessMm * 10) / 10))];
  return thicknesses.map((thicknessMm) => {
    const mine = pieces
      .filter((piece) => Math.abs(piece.thicknessMm - thicknessMm) < 0.06)
      .flatMap((piece) => Array.from({ length: piece.count }, () => piece))
      .sort((a, b) => b.heightMm - a.heightMm);
    const area = mine.reduce((sum, { widthMm, heightMm }) => sum + (widthMm + GAP_MM) * (heightMm + GAP_MM), 0);
    const reach = Math.max(...mine.map(({ widthMm }) => widthMm), Math.sqrt(area) * 1.15);
    let [x, z, deep, wide] = [0, 0, 0, 0];
    const spots = mine.map((piece) => {
      if (x > 0 && x + piece.widthMm > reach) [x, z, deep] = [0, z + deep + GAP_MM, 0];
      const at: Point = [x + piece.widthMm / 2, z + piece.heightMm / 2];
      x += piece.widthMm + GAP_MM;
      wide = Math.max(wide, x - GAP_MM);
      deep = Math.max(deep, piece.heightMm);
      return { piece, at };
    });
    const depth = z + deep;
    return {
      thicknessMm,
      widthMm: wide + 2 * GAP_MM,
      depthMm: depth + 2 * GAP_MM,
      spots: spots.map(({ piece, at }) => ({ piece, at: [at[0] - wide / 2, at[1] - depth / 2] as Point })),
    };
  });
}

/** 판이 여럿이면 옆으로 늘어놓는다. */
function besides(slabs: Slab[]): number[] {
  const total = slabs.reduce((sum, { widthMm }) => sum + widthMm, 0) + GAP_MM * 2 * (slabs.length - 1);
  let x = -total / 2;
  return slabs.map(({ widthMm }) => {
    const middle = x + widthMm / 2;
    x += widthMm + GAP_MM * 2;
    return middle;
  });
}

export const rolledSlabs = (object: SceneObject, slabs: Slab[]): Shown[] =>
  besides(slabs).map((x, i) => {
    const { widthMm, depthMm, thicknessMm } = slabs[i];
    return clayOn(object, `slab/${i}`, { type: "box", widthMm, depthMm, heightMm: thicknessMm, wallMm: null }, [x, 0, 0]);
  });

export const cutPieces = (object: SceneObject, slabs: Slab[]): Shown[] =>
  besides(slabs).flatMap((x, i) =>
    slabs[i].spots.map(({ piece, at }, n) => {
      const { round, widthMm, heightMm, thicknessMm, outline } = piece;
      const left = Math.min(...outline.map((p) => p[0]));
      const top = Math.min(...outline.map((p) => p[1]));
      const generator: Generator = round
        ? { type: "cylinder", diameterMm: widthMm, heightMm: thicknessMm, wallMm: null }
        : { type: "extrusion", outline: outline.map(([a, b]) => [a - left - widthMm / 2, b - top - heightMm / 2]), thicknessMm };
      return clayOn(object, `cut/${i}/${n}`, generator, [x + at[0], 0, at[1]]);
    }),
  );

/** 밀어 놓은 코일 몇 줄. */
export function rolledCoils(object: SceneObject, lengthsMm: number[], diametersMm: number[]): Shown[] {
  const few = lengthsMm.slice(0, 6);
  let z = 0;
  const lines = few.map((lengthMm, i) => {
    const diameterMm = diametersMm[i];
    const at = z + diameterMm / 2;
    z += diameterMm * 2;
    return { lengthMm, diameterMm, at };
  });
  return lines.map(({ lengthMm, diameterMm, at }, i) =>
    clayOn(object, `coil/${i}`, { type: "cylinder", diameterMm, heightMm: lengthMm, wallMm: null }, [-lengthMm / 2, diameterMm / 2, at - z / 2], true),
  );
}

type Bowl = Extract<Generator, { type: "bowl" }>;

/** 같은 흙으로 벽이 이만큼 두꺼울 때의 볼. 얇게 펼수록 넓어진다. */
export function thickBowl(bowl: Bowl, times: number): Bowl {
  const shrink = 1 / Math.sqrt(times);
  const [diameterMm, heightMm] = [bowl.diameterMm * shrink, bowl.heightMm * shrink];
  return { ...bowl, diameterMm, heightMm, footMm: bowl.footMm * shrink, wallMm: Math.min(bowl.wallMm * times, diameterMm * 0.3, heightMm * 0.45) };
}

/** 이 높이에서 겉의 너비와 깊이. */
export function spreadAt({ rings }: Freeform, heightMm: number): Point {
  const levels = rings.map((ring) => {
    const span = (axis: 0 | 2) => Math.max(...ring.map((p) => p[axis])) - Math.min(...ring.map((p) => p[axis]));
    return { y: ring.reduce((sum, p) => sum + p[1], 0) / ring.length, size: [span(0), span(2)] as Point };
  });
  const above = levels.findIndex(({ y }) => y >= heightMm);
  if (above < 0) return levels[levels.length - 1].size;
  if (above === 0) return levels[0].size;
  const [low, high] = [levels[above - 1], levels[above]];
  const t = (heightMm - low.y) / (high.y - low.y);
  return [0, 1].map((k) => low.size[k] + t * (high.size[k] - low.size[k])) as Point;
}
