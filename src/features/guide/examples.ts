import bowl from "./pictures/bowl.webp";
import cast from "./pictures/cast.webp";
import coil from "./pictures/coil.webp";
import mug from "./pictures/mug.webp";
import plate from "./pictures/plate.webp";
import teapot from "./pictures/teapot.webp";
import type { Go } from "./places";

/** 앱에 담긴 예제. `src-tauri/examples`의 파일 이름과 같다. */
export type ExampleId = "mug" | "teapot" | "coil" | "plate" | "bowl" | "cast";

export interface Example {
  id: ExampleId;
  name: string;
  /** 카드에 적을 짧은 소개. */
  shows: string;
  picture: string;
  /** 열어서 바로 해 볼 만한 것. */
  tries: { text: string; go?: Go }[];
}

export const EXAMPLES: Example[] = [
  {
    id: "mug",
    name: "머그",
    shows: "물레, 손잡이, 두 겹 유약",
    picture: mug,
    tries: [
      { text: "파트에서 ‘머그’를 고르고 아래 단면에서 점을 끌어 보세요.", go: { to: "section", title: "파트" } },
      { text: "위에 입힌 백유의 ‘아래 끝’을 바꿔 두 유약이 만나는 높이를 옮겨 보세요.", go: { to: "section", title: "유약" } },
      { text: "가마를 산화로 바꿔 유약색이 어떻게 달라지는지 견줘 보세요.", go: { to: "section", title: "소성" } },
    ],
  },
  {
    id: "teapot",
    name: "주전자",
    shows: "물대, 거름망, 맞는 뚜껑",
    picture: teapot,
    tries: [
      { text: "파트에서 ‘물대’를 고르고 아래 도면에서 휘는 길을 고쳐 보세요.", go: { to: "section", title: "파트" } },
      { text: "가득 채운 용량을 보면서 몸통 크기를 바꿔 보세요.", go: { to: "section", title: "제작 치수" } },
      { text: "몸통을 고친 뒤 ⇧를 누른 채 주전자와 뚜껑을 함께 골라 뚜껑을 다시 맞춰 보세요." },
    ],
  },
  {
    id: "coil",
    name: "코일 화병",
    shows: "코일링, 손맛",
    picture: coil,
    tries: [
      { text: "‘다시 흔들기’로 같은 세기의 다른 손맛을 골라 보세요.", go: { to: "section", title: "손맛" } },
      { text: "아래 도면에서 줄을 눌러 그 줄만 굵게 바꿔 보세요.", go: { to: "section", title: "모양" } },
      { text: "줄마다 밀어야 할 코일 길이를 확인해 보세요.", go: { to: "section", title: "제작 치수" } },
    ],
  },
  {
    id: "plate",
    name: "판 접시",
    shows: "판 성형, 천 자국, 다리",
    picture: plate,
    tries: [
      { text: "바닥의 천 자국을 빗질이나 도장으로 바꿔 보세요.", go: { to: "section", title: "표면 문양" } },
      { text: "파트에서 ‘다리’를 고르고 종류를 굽으로 바꿔 보세요.", go: { to: "section", title: "파트" } },
      { text: "파트에서 ‘판 접시’를 고르고 아래 도면에서 칸 수를 늘려 나눔 접시로 만들어 보세요.", go: { to: "section", title: "파트" } },
    ],
  },
  {
    id: "bowl",
    name: "자유형 볼",
    shows: "점으로 빚기, 손자국, 청자",
    picture: bowl,
    tries: [
      { text: "화면의 점을 끌어 입구를 밀고 당겨 보세요. 두께는 그대로 지켜집니다.", go: { to: "section", title: "모양" } },
      { text: "손자국의 깊이와 손끝 크기를 바꿔 보세요.", go: { to: "section", title: "표면 문양" } },
      { text: "‘배합 보기와 고치기’에서 산화철을 줄여 청백색으로 옮겨 보세요.", go: { to: "section", title: "유약" } },
    ],
  },
  {
    id: "cast",
    name: "석고로 뜨는 병",
    shows: "분할 석고 몰드, 거푸집",
    picture: cast,
    tries: [
      { text: "‘보기’를 바꿔 닫은 몰드, 펼친 몰드, 거푸집을 견줘 보세요.", go: { to: "section", title: "석고 몰드" } },
      { text: "병의 단면을 고치면 몰드도 따라 바뀝니다.", go: { to: "section", title: "모양" } },
      { text: "점토의 수축률을 바꿔 몰드 크기가 달라지는 것을 확인해 보세요.", go: { to: "section", title: "점토" } },
    ],
  },
];
