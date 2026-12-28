import { useEffect, useState } from "react";
import { photoImage } from "../../bridge/commands";

/** 프로젝트에 담긴 사진의 주소. 읽는 동안에는 null. */
export function usePhotoUrl(id: string | undefined): string | null {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!id) return;
    let made: string | null = null;
    let stale = false;
    photoImage(id).then(
      (blob) => {
        if (stale) return;
        made = URL.createObjectURL(blob);
        setUrl(made);
      },
      () => {}, // 사진이 없어도 단면은 고칠 수 있다.
    );
    return () => {
      stale = true;
      setUrl(null);
      if (made) URL.revokeObjectURL(made);
    };
  }, [id]);
  return url;
}
