import { useEffect, useRef } from "react";
import type { Motif } from "../../bridge/model";

const PATHS: Record<Exclude<Motif["type"], "image">, string> = {
  dot: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17z",
  ring: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zm0 3.6a5.4 5.4 0 1 1 0 10.8 5.4 5.4 0 0 1 0-10.8z",
  square: "M5.5 4h13A1.5 1.5 0 0 1 20 5.5v13a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5v-13A1.5 1.5 0 0 1 5.5 4z",
  flower: [0, 72, 144, 216, 288]
    .map((deg) => {
      const [x, y] = [12 + 5.6 * Math.sin((deg * Math.PI) / 180), 12 - 5.6 * Math.cos((deg * Math.PI) / 180)];
      return `M${x - 3.7} ${y}a3.7 3.7 0 1 0 7.4 0 3.7 3.7 0 1 0-7.4 0z`;
    })
    .join(""),
  leaf: "M2.5 11.4C7 5 17 5 21.5 11.4zM2.5 12.6C7 19 17 19 21.5 12.6z",
};

function Picture({ pixels }: { pixels: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const side = Math.sqrt(pixels.length / 2);
  useEffect(() => {
    const context = canvas.current!.getContext("2d")!;
    const image = context.createImageData(side, side);
    for (let i = 0; i < side * side; i++) image.data.set([28, 39, 64, parseInt(pixels.slice(2 * i, 2 * i + 2), 16)], 4 * i);
    context.putImageData(image, 0, 0);
  }, [pixels, side]);
  return <canvas ref={canvas} width={side} height={side} className="motif" aria-hidden="true" />;
}

/** 도장의 모양. */
export function MotifIcon({ motif }: { motif: Motif }) {
  if (motif.type === "image") return <Picture pixels={motif.pixels} />;
  return (
    <svg className="motif" viewBox="0 0 24 24" aria-hidden="true">
      <path fill="currentColor" d={PATHS[motif.type]} />
    </svg>
  );
}
