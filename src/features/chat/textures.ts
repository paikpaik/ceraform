import type { Generator, Motif, Pattern, Texture } from "../../bridge/model";
import { MOTIF_NAMES, PATTERN_NAMES, spotsOf, startTexture, whereOf, type Where } from "../texture/texture";
import { isRecord, numberArg, textArg, type Args } from "./shapes";

const pictureOf = ({ pattern }: Texture) => (pattern.type === "stamp" && pattern.motif.type === "image" ? pattern.motif : null);

/** 대화에 보일 문양. 그림 도장의 칸은 길어서 빼고 보낸다. */
export function textureReport(texture: Texture) {
  const { type, ...values } = texture.pattern;
  const { depthMm, lay, lowMm, highMm } = texture;
  return {
    type,
    where: whereOf(texture),
    ...values,
    ...("motif" in values && { motif: values.motif.type }),
    depthMm,
    ...(lay === "around" && { lowMm }),
    highMm,
  };
}

/** 준 값만 바꾸고 나머지는 기물에 맞춘 기본값을 쓴다. */
export function texturesFrom(list: unknown[], generator: Generator, old: Texture[]): Texture[] {
  const spots = spotsOf(generator);
  if (!spots.length && list.length) throw new Error("이 객체에는 문양을 넣을 수 없습니다. 손잡이, 물대, 네모난 뚜껑이 아닌 기물 몸통에 넣어 주세요");
  const pictures = old.flatMap((one) => pictureOf(one) ?? []);
  return list.map((item) => {
    if (!isRecord(item)) throw new Error("문양은 {type, where, ...} 형식으로 주세요");
    const args = item as Args;
    const type = textArg(args, "type") as Pattern["type"] | undefined;
    if (!type || !(type in PATTERN_NAMES)) throw new Error(`type은 ${Object.keys(PATTERN_NAMES).join(", ")} 가운데 하나입니다`);
    const where = textArg(args, "where") as Where | undefined;
    if (where !== undefined && !spots.some(({ value }) => value === where)) {
      throw new Error(`이 객체에서 where는 ${spots.map(({ value, label }) => `${value}(${label})`).join(", ")} 가운데 하나입니다`);
    }
    const base = startTexture(type, generator, where);
    const pattern: Record<string, unknown> = { ...base.pattern };
    const texture = { ...base } as Texture & Record<string, unknown>;
    for (const key of Object.keys(args)) {
      if (key === "type" || key === "where" || args[key] === undefined) continue;
      if (key === "motif") {
        if (type !== "stamp") throw new Error("motif는 도장에만 씁니다");
        pattern.motif = motifFrom(textArg(args, key), pictures);
      } else if (key === "depthMm" || key === "lowMm" || key === "highMm") {
        texture[key] = numberArg(args, key)!;
      } else if (key in pattern && typeof pattern[key] === typeof args[key]) {
        pattern[key] = args[key];
      } else {
        const names = [...Object.keys(pattern).filter((name) => name !== "type"), "depthMm", "lowMm", "highMm"];
        throw new Error(`${key}의 값이 올바르지 않습니다. ${type}에 쓸 수 있는 값: ${names.join(", ")}`);
      }
    }
    return { ...texture, pattern: pattern as unknown as Pattern };
  });
}

function motifFrom(name: string | undefined, pictures: Motif[]): Motif {
  if (name === "image") {
    const picture = pictures.shift();
    if (!picture) throw new Error("그림 도장은 사용자가 화면의 표면 문양에서 직접 넣습니다. 이미 넣어 둔 그림만 그대로 둘 수 있습니다");
    return picture;
  }
  if (name === undefined || !(name in MOTIF_NAMES)) throw new Error(`motif는 ${Object.keys(MOTIF_NAMES).join(", ")} 가운데 하나입니다`);
  return { type: name } as Motif;
}
