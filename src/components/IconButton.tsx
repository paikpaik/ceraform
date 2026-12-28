import { Icon, type IconName } from "./Icon";

interface IconButtonProps {
  icon: IconName;
  label: string;
  /** 도움말에 함께 보일 단축키. */
  keys?: string;
  pressed?: boolean;
  disabled?: boolean;
  /** 누르면 창이 열리는 단추일 때. */
  expanded?: boolean;
  onClick(): void;
}

export function IconButton({ icon, label, keys, pressed, disabled, expanded, onClick }: IconButtonProps) {
  return (
    <button
      type="button"
      className="icon-button"
      aria-label={label}
      aria-pressed={pressed}
      aria-expanded={expanded}
      title={keys ? `${label} (${keys})` : label}
      disabled={disabled}
      onClick={onClick}
    >
      <Icon name={icon} />
    </button>
  );
}
