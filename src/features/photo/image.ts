/** 이보다 큰 사진은 줄인다. 윤곽을 찾고 뒤에 깔기에 충분한 크기다. */
const MAX_SIDE = 1000;

export interface LoadedPhoto {
  name: string;
  pixels: ImageData;
  /** 화면에 보이는 사진. 투명한 곳은 흰색이다. */
  url: string;
  jpeg: Blob;
}

/** 사진 파일을 읽는다. 휴대전화 사진의 방향은 웹뷰가 바로잡는다. */
export async function readPhoto(file: File): Promise<LoadedPhoto> {
  const source = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = source;
    await image.decode();
    const scale = Math.min(1, MAX_SIDE / Math.max(image.naturalWidth, image.naturalHeight));
    const width = Math.round(image.naturalWidth * scale);
    const height = Math.round(image.naturalHeight * scale);
    const canvas = new OffscreenCanvas(width, height);
    const context = canvas.getContext("2d", { willReadFrequently: true })!;
    context.imageSmoothingQuality = "high";
    context.drawImage(image, 0, 0, width, height);
    const pixels = context.getImageData(0, 0, width, height);
    context.globalCompositeOperation = "destination-over";
    context.fillStyle = "#fff";
    context.fillRect(0, 0, width, height);
    const jpeg = await canvas.convertToBlob({ type: "image/jpeg", quality: 0.85 });
    return { name: file.name.replace(/\.[^.]+$/, ""), pixels, url: URL.createObjectURL(jpeg), jpeg };
  } catch {
    throw new Error("사진을 읽지 못했습니다. JPEG, PNG, HEIC 같은 이미지 파일을 넣어 주세요");
  } finally {
    URL.revokeObjectURL(source);
  }
}
