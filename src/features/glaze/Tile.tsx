import type { CSSProperties } from "react";
import type { Glaze, Layer } from "../../bridge/model";
import { lookOf, type Kiln } from "./glazes";

const toneStyle = ({ color, gloss }: { color: string; gloss: number }) => ({ "--tone": color, "--gloss": gloss }) as CSSProperties;

export const Swatch = ({ glaze, kiln, layer }: { glaze: Glaze; kiln: Kiln; layer?: Layer }) => (
  <span className="swatch" style={toneStyle(lookOf(glaze, kiln, layer))} />
);

interface TileProps {
  glaze: Glaze;
  kiln: Kiln;
  thicknessMm: number;
  label: string;
  /** 칸 아래에 보이는 짧은 글. */
  caption?: string;
  chosen?: boolean;
  onPick(): void;
}

/** 유약을 평평하게 입혀 구운 시험편. 누르면 그 배합과 두께를 고른다. */
export const Tile = ({ glaze, kiln, thicknessMm, label, caption, chosen = false, onPick }: TileProps) => (
  <button className="tile" aria-label={label} title={label} aria-pressed={chosen} onClick={onPick}>
    <span style={toneStyle(lookOf(glaze, kiln, { type: "measured", thicknessMm }))} />
    {caption && <small>{caption}</small>}
  </button>
);
