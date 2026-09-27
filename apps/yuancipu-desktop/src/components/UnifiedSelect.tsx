import {
  Children,
  isValidElement,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { ChevronDownRegular } from "@fluentui/react-icons";

type OptionElementProps = {
  value?: string | number;
  disabled?: boolean;
  children?: ReactNode;
};

type UnifiedSelectOption = {
  value: string;
  label: string;
  disabled: boolean;
};

type UnifiedSelectChangeEvent = {
  target: { value: string };
  currentTarget: { value: string };
};

type Props = {
  value: string | number;
  children: ReactNode;
  disabled?: boolean;
  className?: string;
  "aria-label"?: string;
  onChange?: (event: UnifiedSelectChangeEvent) => void;
};

type MenuPosition = {
  left: number;
  top?: number;
  bottom?: number;
  width: number;
  maxHeight: number;
};

export function UnifiedSelect({ value, children, disabled = false, className = "", "aria-label": ariaLabel, onChange }: Props) {
  const rootRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const optionPrefix = useId().replace(/:/g, "");
  const options = useMemo(() => Children.toArray(children).flatMap((child): UnifiedSelectOption[] => {
    if (!isValidElement<OptionElementProps>(child) || child.type !== "option") return [];
    const label = nodeText(child.props.children);
    return [{ value: child.props.value === undefined ? label : String(child.props.value), label, disabled: Boolean(child.props.disabled) }];
  }), [children]);
  const selectedIndex = Math.max(0, options.findIndex((option) => option.value === String(value)));
  const selected = options.find((option) => option.value === String(value)) ?? options[0];
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(selectedIndex);
  const [position, setPosition] = useState<MenuPosition>({ left: 0, top: 0, width: 180, maxHeight: 320 });

  function updatePosition() {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const estimatedHeight = Math.min(320, Math.max(48, options.length * 40 + 8));
    const roomBelow = window.innerHeight - rect.bottom - 8;
    const roomAbove = rect.top - 8;
    const openUpward = roomBelow < Math.min(220, estimatedHeight) && roomAbove > roomBelow;
    const maxHeight = Math.max(96, Math.min(320, openUpward ? roomAbove : roomBelow));
    setPosition(openUpward
      ? { left: rect.left, bottom: window.innerHeight - rect.top + 5, width: rect.width, maxHeight }
      : { left: rect.left, top: rect.bottom + 5, width: rect.width, maxHeight });
  }

  useLayoutEffect(() => {
    if (!open) return;
    updatePosition();
    setActiveIndex(selectedIndex);
  }, [open, options.length, selectedIndex]);

  useEffect(() => {
    if (!open) return;
    const reposition = () => updatePosition();
    const closeOutside = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!rootRef.current?.contains(target) && !menuRef.current?.contains(target)) setOpen(false);
    };
    window.addEventListener("resize", reposition);
    window.addEventListener("scroll", reposition, true);
    document.addEventListener("pointerdown", closeOutside, true);
    return () => {
      window.removeEventListener("resize", reposition);
      window.removeEventListener("scroll", reposition, true);
      document.removeEventListener("pointerdown", closeOutside, true);
    };
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    menuRef.current?.querySelector<HTMLElement>(`[data-option-index="${activeIndex}"]`)?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, open]);

  function commit(option: UnifiedSelectOption) {
    if (option.disabled) return;
    onChange?.({ target: { value: option.value }, currentTarget: { value: option.value } });
    setOpen(false);
    window.requestAnimationFrame(() => triggerRef.current?.focus());
  }

  function move(step: number) {
    if (!options.length) return;
    let next = activeIndex;
    for (let count = 0; count < options.length; count++) {
      next = (next + step + options.length) % options.length;
      if (!options[next].disabled) break;
    }
    setActiveIndex(next);
  }

  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) { setOpen(true); return; }
      move(event.key === "ArrowDown" ? 1 : -1);
      return;
    }
    if ((event.key === "Enter" || event.key === " ") && !open) {
      event.preventDefault();
      setOpen(true);
      return;
    }
    if ((event.key === "Enter" || event.key === " ") && open) {
      event.preventDefault();
      if (options[activeIndex]) commit(options[activeIndex]);
      return;
    }
    if (event.key === "Home" && open) { event.preventDefault(); setActiveIndex(options.findIndex((option) => !option.disabled)); }
    if (event.key === "End" && open) { event.preventDefault(); setActiveIndex(findLastEnabled(options)); }
    if (event.key === "Escape" && open) { event.preventDefault(); setOpen(false); }
    if (event.key === "Tab") setOpen(false);
  }

  const menuStyle = {
    left: position.left,
    top: position.top,
    bottom: position.bottom,
    width: Math.max(180, position.width),
    maxHeight: position.maxHeight,
  } as CSSProperties;

  return <div ref={rootRef} className={`unified-select-root${className ? ` ${className}` : ""}`}>
    <button
      ref={triggerRef}
      type="button"
      className="unified-select-trigger"
      role="combobox"
      aria-label={ariaLabel}
      aria-expanded={open}
      aria-haspopup="listbox"
      aria-controls={`${optionPrefix}-listbox`}
      aria-activedescendant={open ? `${optionPrefix}-option-${activeIndex}` : undefined}
      disabled={disabled}
      onClick={() => setOpen((current) => !current)}
      onKeyDown={onKeyDown}
    >
      <span>{selected?.label ?? "请选择"}</span><ChevronDownRegular />
    </button>
    {open && createPortal(<div ref={menuRef} id={`${optionPrefix}-listbox`} className="unified-select-menu" role="listbox" aria-label={ariaLabel} style={menuStyle}>
      {options.map((option, index) => <button
        id={`${optionPrefix}-option-${index}`}
        key={`${option.value}-${index}`}
        type="button"
        role="option"
        data-option-index={index}
        aria-selected={option.value === String(value)}
        disabled={option.disabled}
        className={`${option.value === String(value) ? "selected" : ""}${index === activeIndex ? " active" : ""}`}
        onMouseEnter={() => setActiveIndex(index)}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => commit(option)}
      >{option.label}</button>)}
    </div>, document.body)}
  </div>;
}

function nodeText(node: ReactNode): string {
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(nodeText).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) return nodeText(node.props.children);
  return "";
}

function findLastEnabled(options: UnifiedSelectOption[]) {
  for (let index = options.length - 1; index >= 0; index--) if (!options[index].disabled) return index;
  return 0;
}