const pad = (value: number) => String(value).padStart(2, "0");

/** 이 컴퓨터의 오늘 날짜. 예: 2026-12-31 */
export const today = () => {
  const now = new Date();
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
};
