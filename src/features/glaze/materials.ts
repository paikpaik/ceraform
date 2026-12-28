import type { Material, Oxides } from "../../bridge/model";

/** XRF 분석값은 합이 100이 아니므로 강열감량까지 더한 합으로 나눈다. */
const xrf = (total: number, oxides: Oxides): Oxides =>
  Object.fromEntries(Object.entries(oxides).map(([key, value]) => [key, Math.round((value / total) * 1e4) / 100]));

const KOREAN = "보존과학회지 35(6), 2019 분석";
const HADONG = "Hidaka 외, Cerâmica 58, 2012 분석";
const LIBRARY = "Digitalfire 자료";
const FORMULA = "화학식으로 계산";
const PATENT = "특허 KR101021620B1의 분석";

const material = (name: string, note: string, oxides: Oxides): Material => ({ name, note, oxides });

/** 분석값은 출처를 함께 적는다. 산지와 묶음에 따라 달라지므로 사용자가 고칠 수 있다. */
export const MATERIALS: { group: string; items: Material[] }[] = [
  {
    group: "장석",
    items: [
      material("부여장석", KOREAN, xrf(98.68, { SiO2: 76.8, Al2O3: 12.56, Fe2O3: 0.19, MgO: 0.04, CaO: 0.45, Na2O: 4.27, K2O: 3.89, TiO2: 0.03, MnO: 0.02, P2O5: 0.02 })),
      material("칼리장석", FORMULA, { K2O: 16.92, Al2O3: 18.32, SiO2: 64.76 }),
      material("소다장석", FORMULA, { Na2O: 11.82, Al2O3: 19.44, SiO2: 68.74 }),
      material("하석", LIBRARY, { CaO: 0.7, K2O: 4.6, Na2O: 9.8, Al2O3: 23.3, SiO2: 60.7, MgO: 0.1, Fe2O3: 0.1 }),
      material("콘월스톤", LIBRARY, { CaO: 1.81, K2O: 4.31, Na2O: 3.3, TiO2: 0.15, Al2O3: 16.33, SiO2: 73.76, Fe2O3: 0.2, MgO: 0.14 }),
      material("페탈라이트", FORMULA, { Li2O: 4.87, Al2O3: 16.65, SiO2: 78.48 }),
    ],
  },
  {
    group: "규석과 석회",
    items: [
      material("규석", KOREAN, xrf(94.45, { SiO2: 94.1, Al2O3: 0.09, Fe2O3: 0.04, CaO: 0.08, Na2O: 0.02, K2O: 0.04, TiO2: 0.03, P2O5: 0.01 })),
      material("석회석", KOREAN, xrf(106.15, { SiO2: 1.73, Al2O3: 0.41, Fe2O3: 0.34, MgO: 0.55, CaO: 60.27, Na2O: 0.04, K2O: 0.12, TiO2: 0.03, MnO: 0.05, P2O5: 0.02 })),
      material("규회석", FORMULA, { CaO: 48.28, SiO2: 51.72 }),
      material("백운석", FORMULA, { CaO: 30.41, MgO: 21.86 }),
      material("활석", FORMULA, { MgO: 31.87, SiO2: 63.38 }),
      material("골회", LIBRARY, { CaO: 55.82, P2O5: 42.39 }),
    ],
  },
  {
    group: "점토",
    items: [
      material("카올린", KOREAN, xrf(103.6, { SiO2: 54.81, Al2O3: 33.16, Fe2O3: 1.03, MgO: 0.29, CaO: 2.26, Na2O: 1.16, K2O: 1.13, TiO2: 0.15, MnO: 0.02, P2O5: 0.02 })),
      material("하동카올린", HADONG, { SiO2: 45.7, Al2O3: 37.1, CaO: 1.64, MgO: 0.42, K2O: 0.49, Na2O: 0.72 }),
      material("와목점토", KOREAN, xrf(102.28, { SiO2: 49.29, Al2O3: 36.39, Fe2O3: 1.13, MgO: 0.28, CaO: 0.18, Na2O: 0.08, K2O: 0.55, TiO2: 0.87, MnO: 0.01, P2O5: 0.03 })),
      material("물토", KOREAN, xrf(101.7, { SiO2: 73.31, Al2O3: 17.67, Fe2O3: 1.34, MgO: 0.1, CaO: 0.15, Na2O: 0.27, K2O: 4.71, TiO2: 0.03, MnO: 0.03, P2O5: 0.02 })),
      material("도석", PATENT, { SiO2: 61.6, Al2O3: 25.1, CaO: 0.15, K2O: 6.63 }),
      material("볼클레이", LIBRARY, { CaO: 0.3, K2O: 0.9, MgO: 0.3, Na2O: 0.4, TiO2: 1, Al2O3: 25, SiO2: 59, Fe2O3: 1 }),
      material("벤토나이트", LIBRARY, { CaO: 1, Na2O: 3, MgO: 2, K2O: 1, Al2O3: 20, SiO2: 59, Fe2O3: 3.5 }),
    ],
  },
  {
    group: "재",
    items: [
      material("참나무재", KOREAN, xrf(103.17, { SiO2: 8.61, Al2O3: 2.8, Fe2O3: 1.35, MgO: 2.38, CaO: 48.66, Na2O: 0.17, K2O: 1.64, TiO2: 0.23, MnO: 0.7, P2O5: 1.35 })),
      material("소나무재", LIBRARY, { CaO: 41.1, K2O: 10.96, MgO: 8.21, Na2O: 0.77, P2O5: 4.67, SiO2: 2, Fe2O3: 0.07, MnO: 2.54 }),
      material("볏짚재", LIBRARY, { CaO: 2.74, K2O: 3.29, MgO: 1.49, Na2O: 0.56, Al2O3: 10.78, P2O5: 1.29, SiO2: 77.26, Fe2O3: 0.53, MnO: 0.7 }),
    ],
  },
  {
    group: "그 밖의 융제",
    items: [
      material("탄산바륨", FORMULA, { BaO: 77.66 }),
      material("산화아연", FORMULA, { ZnO: 100 }),
      material("탄산스트론튬", FORMULA, { SrO: 70.2 }),
      material("탄산리튬", FORMULA, { Li2O: 40.44 }),
      material("탄산마그네슘", FORMULA, { MgO: 47.8 }),
      material("콜레마나이트", FORMULA, { CaO: 27.3, B2O3: 50.8 }),
      material("프릿 3134", LIBRARY, { CaO: 19.51, B2O3: 22.79, SiO2: 45.56, Na2O: 10.14, Al2O3: 2 }),
      material("프릿 3124", LIBRARY, { CaO: 14.28, Na2O: 6.4, Al2O3: 10.01, SiO2: 54.94, K2O: 0.68, B2O3: 13.74 }),
    ],
  },
  {
    group: "발색",
    items: [
      material("산화철", LIBRARY, { Fe2O3: 95 }),
      material("황토", LIBRARY, { CaO: 0.23, MgO: 0.06, Al2O3: 19.92, SiO2: 57.78, Fe2O3: 22.01 }),
      material("산화코발트", FORMULA, { CoO: 93.36 }),
      material("탄산코발트", FORMULA, { CoO: 63 }),
      material("산화동", FORMULA, { CuO: 100 }),
      material("탄산동", FORMULA, { CuO: 64.38 }),
      material("이산화망간", FORMULA, { MnO: 81.6 }),
      material("산화크롬", FORMULA, { Cr2O3: 100 }),
      material("산화니켈", FORMULA, { NiO: 100 }),
    ],
  },
  {
    group: "유백",
    items: [
      material("산화주석", FORMULA, { SnO2: 100 }),
      material("규산지르코늄", FORMULA, { ZrO2: 67.21, SiO2: 32.79 }),
      material("산화티탄", FORMULA, { TiO2: 100 }),
    ],
  },
];

export const findMaterial = (name: string, mine: Material[] = []) =>
  mine.find((one) => one.name === name) ?? MATERIALS.flatMap(({ items }) => items).find((one) => one.name === name);
