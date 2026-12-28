import { Icon, type IconName } from "./Icon";

interface IconButtonProps {
  icon: IconName;
  label: string;
  /** 도움말에 함께 보일 단축키. */
  keys?: string;
  pressed?: boolean;
  disabled?: boolean;
  onClick(): void;
}

export function IconButton({ icon, label, keys, pressed, disabled, onClick }: IconButtonProps) {
  return (
    <button
      type="button"
      className="icon-button"
      aria-label={label}
      aria-pressed={pressed}
      title={keys ? `${label} (${keys})` : label}
      disabled={disabled}
      onClick={onClick}
    >
      <Icon name={icon} />
    </button>
  );
}
