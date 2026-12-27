import React from "react";

interface AppleGlassSliderProps {
  label: string;
  min: number;
  max: number;
  step?: number;
  value: number;
  onChange: (value: number) => void;
  unit?: string;
}

export const AppleGlassSlider: React.FC<AppleGlassSliderProps> = ({
  label,
  min,
  max,
  step = 1,
  value,
  onChange,
  unit = "",
}) => {
  const span = Math.max(1e-6, max - min);
  const pct = Math.max(0, Math.min(100, ((value - min) / span) * 100));
  const isBipolar = min < 0 && max > 0;
  const zeroPct = isBipolar ? ((0 - min) / span) * 100 : 0;

  const fillLeft = isBipolar ? Math.min(zeroPct, pct) : 0;
  const fillWidth = isBipolar ? Math.abs(pct - zeroPct) : pct;

  return (
    <div className="space-y-2 select-none">
      <div className="flex items-center justify-between text-[12px]">
        <span className="font-semibold text-[#515154]">{label}</span>
        <span className="font-semibold tabular-nums text-[#1D1D1F] px-2 py-0.5 rounded-full bg-black/[0.045] text-[11px]">
          {value > 0 && isBipolar ? `+${value}` : value}
          {unit}
        </span>
      </div>

      <div className="relative h-6 flex items-center">
        {/* Track */}
        <div className="relative w-full h-[6px] rounded-full bg-black/[0.1] overflow-hidden shadow-[inset_0_1px_2px_rgba(15,23,42,0.08)]">
          {/* Active Apple Blue Fill */}
          <div
            className="absolute top-0 bottom-0 rounded-full bg-[#007AFF]"
            style={{
              left: `${fillLeft}%`,
              width: `${fillWidth}%`,
            }}
          />
          {/* Subtle zero tick for bipolar sliders */}
          {isBipolar && (
            <div
              className="absolute top-0 bottom-0 w-[1.5px] bg-black/[0.22]"
              style={{ left: `${zeroPct}%` }}
            />
          )}
        </div>

        {/* Crisp Apple Liquid Glass Pill Thumb */}
        <div
          aria-hidden
          className="pointer-events-none absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-[26px] h-[18px] rounded-full bg-white border border-black/[0.12] shadow-[0_2px_6px_rgba(15,23,42,0.2),0_1px_2px_rgba(15,23,42,0.12),inset_0_1px_0_rgba(255,255,255,1)] transition-transform duration-100"
          style={{
            left: `calc(${pct}% + ${13 - (pct / 100) * 26}px)`,
          }}
        />

        {/* Native accessible range input overlay */}
        <input
          type="range"
          aria-label={label}
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          className="absolute inset-0 w-full h-full opacity-0 cursor-pointer m-0"
        />
      </div>
    </div>
  );
};
