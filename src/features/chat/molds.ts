import type { Mold, MoldReport } from "../../bridge/model";
import { BED_RANGE, DEFAULT_MOLD, type MoldView } from "../mold/mold";
import { numberArg, textArg, type Args } from "./shapes";

const NUMBERS = ["plasterMm", "keyMm", "spareMm", "spareDeg", "draftDeg"] as const;
const VIEWS: MoldView[] = ["closed", "open", "form"];

/** 준 값만 바꾼 몰드. 아직 없으면 기본값에서 시작한다. */
export function moldFrom(args: Args, old: Mold | null): Mold {
  const next = { ...(old ?? DEFAULT_MOLD) };
  const outside = textArg(args, "outside");
  if (outside !== undefined) {
    if (outside !== "block" && outside !== "round") throw new Error("outside는 block이나 round입니다");
    next.outside = outside;
  }
  for (const key of NUMBERS) next[key] = numberArg(args, key) ?? next[key];
  if (args.basePart !== undefined) {
    if (typeof args.basePart !== "boolean") throw new Error("basePart는 true나 false입니다");
    next.basePart = args.basePart;
  }
  return next;
}

export function bedFrom(args: Args): number | undefined {
  const bedMm = numberArg(args, "printerBedMm");
  if (bedMm !== undefined && !(bedMm >= BED_RANGE[0] && bedMm <= BED_RANGE[1])) {
    throw new Error(`printerBedMm은 ${BED_RANGE.join("~")} mm 사이여야 합니다`);
  }
  return bedMm;
}

export function viewFrom(args: Args): MoldView | undefined {
  const view = textArg(args, "mold") as MoldView | undefined;
  if (view !== undefined && !VIEWS.includes(view)) throw new Error(`mold는 ${VIEWS.join(", ")} 가운데 하나입니다`);
  return view;
}

/** 대화에 돌려줄 몰드의 실제 치수. */
export const moldSummary = (mold: Mold, report: MoldReport, bedMm: number) => ({
  settings: mold,
  parts: report.parts,
  slipToFillMl: report.slipMl,
  plasterLiters: report.plasterCm3 / 1000,
  ...(report.wallMm !== null && { castWallMm: report.wallMm }),
  ...(!report.sound && { problem: "파트가 서로 맞물리지 않습니다. 석고 두께나 정렬 키 크기를 바꿔야 저장할 수 있습니다" }),
  printedForms: {
    printerBedMm: bedMm,
    pieces: report.forms.map(({ name, size, prints }) => ({ name, size, prints: prints.length })),
    ...(!report.formSound && { problem: report.formProblem ?? "이 치수로는 거푸집을 만들 수 없습니다" }),
  },
});
