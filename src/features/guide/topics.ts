import type { IconName } from "../../components/Icon";
import type { ExampleId } from "./examples";
import { isHandBuilt } from "../objects/presets";
import { TAKES_FEET, TAKES_LID, type Go } from "./places";

export interface Topic {
  title: string;
  icon: IconName;
  how: string;
  go?: Go;
  /** 단추에 적을 말. */
  label?: string;
  /** 맞는 기물이 없을 때 열어 볼 예제. */
  example?: ExampleId;
  /** 제목과 설명에 없는, 찾을 때 쓸 말. */
  words?: string;
}

export const GROUPS: { title: string; topics: Topic[] }[] = [
  {
    title: "형태 만들기",
    topics: [
      {
        title: "물레 기물",
        icon: "bowl",
        how: "단면의 점을 끌어 모양을 잡고, 높이와 지름을 잰 치수로 맞춥니다. 벽 두께와 깎은 굽, 입술도 따로 정합니다.",
        go: { to: "add", kind: "wheelBowl" },
        label: "그릇에서 시작",
        words: "컵 접시 화병 돌림",
      },
      {
        title: "사진에서 시작",
        icon: "photo",
        how: "기물 옆모습 사진이나 그림을 넣으면 윤곽을 따서 물레 기물로 만듭니다. 잰 치수 하나만 알려 주면 크기가 맞습니다.",
        go: { to: "photo" },
        label: "사진 고르기",
        words: "이미지 도면 스케치",
      },
      {
        title: "판 기물과 나눔 접시",
        icon: "tray",
        how: "각진 그릇, 타원 접시, 그려 만든 윤곽을 판으로 세웁니다. 칸막이로 칸을 나눌 수 있습니다.",
        go: { to: "add", kind: "tray" },
        label: "판 기물 더하기",
        words: "판상 성형 석판 사각 육각 칸 트레이",
      },
      {
        title: "코일링",
        icon: "coil",
        how: "코일을 쌓은 줄이 그대로 보입니다. 줄마다 굵기를 바꾸고, 안팎의 자국을 다듬을지 고릅니다.",
        go: { to: "add", kind: "coil" },
        label: "코일 더하기",
        words: "흙가래 타래 쌓기",
      },
      {
        title: "핀칭",
        icon: "pinch",
        how: "한 덩이를 눌러 만든 볼입니다. 손맛과 손자국을 더하면 핀치볼다워집니다.",
        go: { to: "add", kind: "bowl" },
        label: "핀치볼 더하기",
        words: "꼬집기 핀치",
      },
      {
        title: "둥글지 않은 형태",
        icon: "freeform",
        how: "고리와 점을 끌어 비대칭 기물을 만들고, 원하는 곳에 날을 세웁니다. 다른 기물의 ‘모양’에서 ‘점을 끌어 이어 만들기’를 눌러 넘어올 수도 있습니다.",
        go: { to: "add", kind: "freeform" },
        label: "자유형 더하기",
        words: "비대칭 자유 형태 조형",
      },
    ],
  },
  {
    title: "붙이고 다듬기",
    topics: [
      {
        title: "옮기기와 돌리기",
        icon: "move",
        how: "고른 기물을 끌면 작업대 위에서 움직이고, 화살표를 끌면 한 방향으로만 갑니다. V는 이동, R은 회전, C는 가운데로입니다. Shift를 누른 채 여러 개를 골라 함께 옮길 수 있고, 정확한 자리는 숫자로 넣습니다.",
        go: { to: "section", title: "배치" },
        label: "배치 보기",
        example: "mug",
        words: "이동 위치 자리 회전 각도 중앙 중심 정렬 끌기 드래그",
      },
      {
        title: "손잡이",
        icon: "sweep",
        how: "기물 벽에 맞춰 놓입니다. 단면과 양 끝 굵기를 고른 뒤 ‘붙이기’를 누르면 이음매가 둥글게 퍼집니다.",
        go: { to: "attach", kind: "sweep" },
        label: "손잡이 더하기",
        example: "mug",
      },
      {
        title: "물대",
        icon: "spout",
        how: "끝이 입구보다 높게 놓입니다. 붙이면 몸통 쪽이 뚫리고, 거름망 구멍을 낼 수 있습니다.",
        go: { to: "attach", kind: "spout" },
        label: "물대 더하기",
        example: "teapot",
        words: "주전자 주구 부리",
      },
      {
        title: "뚜껑",
        icon: "lid",
        how: "입구를 재서 틈과 턱까지 맞는 뚜껑을 만듭니다.",
        go: TAKES_LID,
        example: "teapot",
      },
      {
        title: "굽과 다리",
        icon: "feet",
        how: "바닥 둘레를 따라 굽을 두르거나 다리를 붙입니다. 굽을 따내고, 다리를 벌리고, 안으로 들일 수 있습니다.",
        go: TAKES_FEET,
        example: "coil",
      },
      {
        title: "구멍과 투각",
        icon: "top",
        how: "표면을 누르면 벽 한 겹에 구멍이 나고, 둘레로 되풀이할 수 있습니다.",
        go: { to: "section", title: "더하기" },
        example: "mug",
        words: "배수구 뚫기",
      },
      {
        title: "합치기와 빼기",
        icon: "joined",
        how: "⇧를 누른 채 겹쳐 있는 객체를 둘 이상 고르면 오른쪽에 나옵니다. 합친 뒤에도 파트를 따로 고치거나 분리할 수 있습니다.",
      },
      {
        title: "손으로 빚기",
        icon: "sculpted",
        how: "브러시로 흙을 밀고 당기고 문지릅니다. 빚은 뒤에는 치수로 모양을 바꿀 수 없으니 크기를 먼저 정하세요.",
        go: { to: "section", title: "더하기" },
        example: "bowl",
        words: "조각 브러시",
      },
    ],
  },
  {
    title: "표면과 손맛",
    topics: [
      {
        title: "도장, 빗질, 천 자국, 손자국",
        icon: "stamp",
        how: "네 겹까지 겹쳐 실제 형상으로 새깁니다. 내 그림을 도장으로 쓸 수 있습니다.",
        go: { to: "section", title: "표면 문양" },
        example: "plate",
        words: "문양 인화 텍스처 삼베 인장",
      },
      {
        title: "손맛",
        icon: "hand",
        how: "벽을 휘고 입구에 높낮이를 줘 반듯함을 덜어 냅니다. 벽 두께와 바깥 크기는 지켜집니다.",
        go: { to: "section", title: "손맛" },
        example: "coil",
        words: "흔들림 자연스럽게",
      },
    ],
  },
  {
    title: "유약과 소성",
    topics: [
      {
        title: "유약 입히기",
        icon: "bowl",
        how: "네 겹까지 덧입히고, 입힐 곳과 높이, 흘러내림을 정합니다. 비중과 담그는 시간으로 두께가 정해집니다.",
        go: { to: "section", title: "유약" },
        example: "mug",
        words: "시유 담금 덤벙",
      },
      {
        title: "배합 짜기",
        icon: "divided",
        how: "‘배합 보기와 고치기’에서 원료 비율을 바꾸면 제게르식과 계량표가 나옵니다. 첨가량과 두께를 달리한 시험편도 한눈에 봅니다.",
        go: { to: "section", title: "유약" },
        example: "bowl",
        words: "제게르 원료 삼각 선 배합 시험편",
      },
      {
        title: "내 시편으로 색 맞추기",
        icon: "photo",
        how: "배합 창의 ‘시편 보정’에 구운 시편의 두께와 색을 넣으면 추정이 그 색에 맞춰집니다. 사진에서 색을 읽을 수도 있습니다.",
        go: { to: "section", title: "유약" },
        example: "bowl",
        words: "보정 색",
      },
      {
        title: "가마와 소성",
        icon: "mold",
        how: "온도, 분위기, 유지 시간, 식히기를 고르면 유약이 다시 계산됩니다. 콘이 누운 기록을 적으면 가마의 버릇도 셈에 넣습니다.",
        go: { to: "section", title: "소성" },
        words: "콘 환원 산화 서랭",
      },
    ],
  },
  {
    title: "만들 준비",
    topics: [
      {
        title: "점토와 수축",
        icon: "box",
        how: "수축률을 넣어 두면 구운 크기만 정해도 빚을 크기와 흙 무게가 나옵니다.",
        go: { to: "section", title: "점토" },
        words: "수축률 밀도 흙",
      },
      {
        title: "치수와 흙 상태",
        icon: "measure",
        how: "성형 크기와 완성 크기, 용량, 젖은 흙 무게를 봅니다. 벽이 얇거나 젖은 흙이 처지기 쉬운 곳도 짚어 줍니다.",
        go: { to: "section", title: "제작 치수" },
        example: "teapot",
        words: "무게 용량 처짐 두께",
      },
      {
        title: "작업 지시서",
        icon: "export",
        how: "빚을 치수와 단면, 흙 무게, 손잡이와 코일의 길이, 유약 계량과 소성을 작업대에 둘 종이로 저장합니다. 개수를 넣으면 흙과 유약의 양을 셈합니다.",
        go: { to: "section", title: "제작 치수" },
        example: "mug",
        words: "PDF 인쇄 출력 레시피 계량 메모",
      },
      {
        title: "제작 가이드",
        icon: "guide",
        how: "흙 준비부터 재벌까지 한 단계씩 따라 만듭니다. 단계마다 그때의 3D 모습과 치수, 조심할 점이 나오고, 끝낸 단계는 표시해 둡니다. 판, 코일, 핀칭, 자유형 기물에서 ‘제작 치수’ 묶음의 ‘제작 가이드 보기’로 엽니다.",
        go: { to: "section", title: "제작 치수", fits: isHandBuilt },
        label: "제작 치수 보기",
        example: "coil",
        words: "따라 하기 순서 단계 과정 만드는 법 튜토리얼 수업",
      },
      {
        title: "1:1 도안",
        icon: "extrusion",
        how: "판을 자를 재단 템플릿이나, 물레질하며 대어 볼 형판을 PDF와 SVG로 저장합니다.",
        go: { to: "section", title: "도안" },
        example: "cast",
        words: "템플릿 형판 인쇄 전개도",
      },
      {
        title: "석고 몰드",
        icon: "mold",
        how: "분할 몰드와, 석고를 부을 거푸집을 만듭니다. 흙물과 석고의 양도 나옵니다.",
        go: { to: "section", title: "석고 몰드" },
        example: "cast",
        words: "캐스팅 슬립 이장 주입 거푸집",
      },
      {
        title: "3D 파일과 그림",
        icon: "export",
        how: "오른쪽 위 ‘내보내기’에서 완성 크기나 성형 크기의 STL, OBJ와 배경 없는 그림을 저장합니다.",
        words: "프린터 PNG 이미지",
      },
    ],
  },
  {
    title: "말로 만들기",
    topics: [
      {
        title: "Claude와 대화하기",
        icon: "chat",
        how: "“입구를 10mm 넓혀줘”처럼 말로 고칩니다. 직접 고치다가 대화로, 대화하다가 직접 고쳐도 이어집니다. 답 아래에 유의사항과 다음에 할 일이 단추로 나옵니다.",
        go: { to: "chat" },
        label: "대화 열기",
        words: "채팅 AI",
      },
    ],
  },
];

/** 믿고 맡겨도 되는 것과, 어림이거나 아직 안 되는 것. */
export const REACH: { title: string; items: string[] }[] = [
  {
    title: "그대로 믿어도 됩니다",
    items: [
      "치수, 용량, 부피와 넣은 수축률로 셈한 성형 크기",
      "1:1 도안과 석고 몰드, 거푸집의 크기",
      "유약의 제게르식과 계량",
    ],
  },
  {
    title: "어림이라 시험이 필요합니다",
    items: [
      "유약의 색과 표면. 내 시편을 넣을수록 가까워집니다",
      "젖은 흙이 처지는 정도와 갈라지기 쉬운 곳",
      "가마 안에서 휘거나 주저앉는 것은 셈하지 않습니다",
    ],
  },
  {
    title: "아직 안 됩니다",
    items: [
      "붓으로 그린 그림과 전사지",
      "사람이나 동물처럼 세밀한 조각",
      "둥글지 않은 기물의 석고 몰드",
    ],
  },
];

/** 띄어 쓴 낱말이 모두 들어 있는 항목만 남긴다. */
export function findTopics(query: string) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return GROUPS.map(({ title, topics }) => ({
    title,
    topics: topics.filter((topic) => {
      const text = [title, topic.title, topic.how, topic.words].join(" ").toLowerCase();
      return words.every((word) => text.includes(word));
    }),
  })).filter(({ topics }) => topics.length > 0);
}
