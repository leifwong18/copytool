import React, { useState, useRef, useEffect, useLayoutEffect } from "react";
import { createPortal } from "react-dom";
import { ChevronDown, Check } from "lucide-react";

export interface GlassSelectOption {
  value: string;
  label: string;
}

interface AppleGlassSelectProps {
  value: string;
  options: GlassSelectOption[];
  onChange: (value: string) => void;
  disabled?: boolean;
  placeholder?: string;
  className?: string;
}

export const AppleGlassSelect: React.FC<AppleGlassSelectProps> = ({
  value,
  options,
  onChange,
  disabled = false,
  placeholder = "请选择",
  className = "",
}) => {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{
    left: number;
    top: number;
    width: number;
    openUp: boolean;
  } | null>(null);

  const selected = options.find((o) => o.value === value);

  const updatePosition = () => {
    const btn = triggerRef.current;
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    const estMenuHeight = Math.min(260, options.length * 36 + 16);
    const spaceBelow = window.innerHeight - rect.bottom - 12;
    const openUp = spaceBelow < estMenuHeight && rect.top > estMenuHeight;
    const width = Math.max(rect.width, 168);
    const left = Math.max(
      12,
      Math.min(rect.right - width, window.innerWidth - width - 12)
    );
    setPos({
      left,
      top: openUp ? rect.top - 6 : rect.bottom + 6,
      width,
      openUp,
    });
  };

  useLayoutEffect(() => {
    if (!open) return;
    updatePosition();
    const onReposition = () => updatePosition();
    window.addEventListener("resize", onReposition);
    window.addEventListener("scroll", onReposition, true);
    return () => {
      window.removeEventListener("resize", onReposition);
      window.removeEventListener("scroll", onReposition, true);
    };
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        triggerRef.current?.contains(target) ||
        menuRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        onClick={() => {
          if (!disabled) setOpen((v) => !v);
        }}
        title={selected?.label ?? placeholder}
        className={`h-9 px-3.5 rounded-full apple-glass-btn text-[12.5px] font-medium text-[#1D1D1F] inline-flex items-center justify-between gap-2 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed max-w-full ${className}`}
      >
        <span className="truncate">{selected?.label ?? placeholder}</span>
        <ChevronDown
          className={`w-3.5 h-3.5 text-[#86868B] shrink-0 transition-transform duration-150 ${
            open ? "rotate-180 text-[#007AFF]" : ""
          }`}
        />
      </button>

      {open &&
        pos &&
        createPortal(
          <div
            ref={menuRef}
            onClick={(e) => e.stopPropagation()}
            style={{
              position: "fixed",
              left: `${pos.left}px`,
              top: `${pos.top}px`,
              width: `${pos.width}px`,
              transform: pos.openUp ? "translateY(-100%)" : undefined,
              zIndex: 9999,
            }}
            className="rounded-[18px] bg-white/88 backdrop-blur-2xl border border-white/90 ring-1 ring-black/[0.06] shadow-[0_18px_42px_-8px_rgba(15,23,42,0.18),inset_0_1px_0_rgba(255,255,255,0.98)] p-1.5 max-h-[260px] overflow-y-auto"
          >
            {options.map((opt) => {
              const isSelected = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className={`w-full px-3 py-2 rounded-[12px] text-[12.5px] flex items-center justify-between gap-2 text-left cursor-pointer transition-colors ${
                    isSelected
                      ? "bg-[#007AFF]/12 text-[#007AFF] font-semibold"
                      : "text-[#1D1D1F] hover:bg-black/[0.045] font-medium"
                  }`}
                >
                  <span className="truncate">{opt.label}</span>
                  {isSelected && (
                    <Check className="w-3.5 h-3.5 text-[#007AFF] shrink-0" />
                  )}
                </button>
              );
            })}
          </div>,
          document.body
        )}
    </>
  );
};
