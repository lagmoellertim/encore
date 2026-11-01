import React, { useState, useRef, useEffect } from 'react';
import { ChevronLeft, ChevronRight, ChevronDown, Check } from 'lucide-react';

/* =========================================================================
   1. GameToggle: Sleek glowing console switch
   ========================================================================= */
interface GameToggleProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  description?: string;
  disabled?: boolean;
  isFocused?: boolean;
}

export const GameToggle: React.FC<GameToggleProps> = ({
  checked,
  onChange,
  label,
  description,
  disabled = false,
  isFocused = false,
}) => {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => !disabled && onChange(!checked)}
      className={`group w-full flex items-center justify-between p-4 rounded-2xl border transition-all text-left ${
        disabled
          ? 'opacity-40 cursor-not-allowed border-white/5 bg-white/[0.02]'
          : isFocused
          ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)] scale-[1.01]'
          : checked
          ? 'bg-aura-accent/10 border-aura-accent/50 hover:border-aura-accent shadow-[0_0_20px_rgba(139,92,246,0.15)]'
          : 'bg-aura-card/60 border-aura-border hover:border-white/20 hover:bg-white/[0.04]'
      }`}
    >
      <div className="flex items-center space-x-3">
        <div>
          {label && (
            <div
              className={`text-sm font-bold transition-colors ${
                isFocused ? 'text-aura-accentCyan' : 'text-white group-hover:text-aura-accent'
              }`}
            >
              {label}
            </div>
          )}
          {description && <div className="text-xs text-slate-400 mt-0.5">{description}</div>}
        </div>
      </div>

      <div
        className={`w-12 h-6 rounded-full p-0.5 transition-colors duration-200 ease-in-out flex items-center flex-shrink-0 ml-4 ${
          checked ? 'bg-aura-accent shadow-[0_0_12px_#8B5CF6]' : 'bg-white/10'
        }`}
      >
        <div
          className={`w-5 h-5 rounded-full bg-white shadow-md transform transition-transform duration-200 ease-in-out ${
            checked ? 'translate-x-6' : 'translate-x-0'
          }`}
        />
      </div>
    </button>
  );
};

/* =========================================================================
   2. GameStepper: Console horizontal stepper (< Value >)
   ========================================================================= */
interface GameStepperProps<T extends string | number> {
  value: T;
  options?: T[];
  min?: number;
  max?: number;
  step?: number;
  onChange: (val: T) => void;
  formatValue?: (val: T) => string;
  label?: string;
  unit?: string;
  isFocused?: boolean;
}

export function GameStepper<T extends string | number>({
  value,
  options,
  min,
  max,
  step = 1,
  onChange,
  formatValue,
  label,
  unit,
  isFocused = false,
}: GameStepperProps<T>) {
  const handlePrev = () => {
    if (options && options.length > 0) {
      const idx = options.indexOf(value);
      if (idx > 0) {
        onChange(options[idx - 1]);
      }
    } else if (typeof value === 'number' && min !== undefined) {
      const next = Math.max(min, value - step);
      onChange(Math.round(next * 100) / 100 as T);
    }
  };

  const handleNext = () => {
    if (options && options.length > 0) {
      const idx = options.indexOf(value);
      if (idx !== -1 && idx < options.length - 1) {
        onChange(options[idx + 1]);
      }
    } else if (typeof value === 'number' && max !== undefined) {
      const next = Math.min(max, value + step);
      onChange(Math.round(next * 100) / 100 as T);
    }
  };

  const canPrev = options
    ? options.indexOf(value) > 0
    : typeof value === 'number' && min !== undefined
    ? value > min
    : true;

  const canNext = options
    ? options.indexOf(value) < options.length - 1
    : typeof value === 'number' && max !== undefined
    ? value < max
    : true;

  const display = formatValue ? formatValue(value) : `${value}${unit ? ` ${unit}` : ''}`;

  return (
    <div
      className={`flex items-center justify-between p-3.5 rounded-2xl border transition-all ${
        isFocused
          ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)] scale-[1.01]'
          : 'bg-aura-card/60 border-aura-border hover:border-white/20'
      }`}
    >
      <div className="flex items-center space-x-2 mr-4">
        {label && (
          <span
            className={`text-sm font-bold ${
              isFocused ? 'text-aura-accentCyan' : 'text-white'
            }`}
          >
            {label}
          </span>
        )}
      </div>

      <div className="flex items-center space-x-2 ml-auto">
        <button
          type="button"
          onClick={handlePrev}
          disabled={!canPrev}
          className="w-8 h-8 rounded-xl bg-white/5 hover:bg-aura-accent/30 disabled:opacity-20 disabled:hover:bg-white/5 border border-white/10 flex items-center justify-center text-white transition-all active:scale-95"
          aria-label="Previous value"
        >
          <ChevronLeft className="w-4 h-4" />
        </button>

        <div className="min-w-[110px] px-3 py-1.5 rounded-xl bg-black/40 border border-white/10 text-center font-mono font-bold text-sm text-aura-accentCyan shadow-inner select-none">
          {display}
        </div>

        <button
          type="button"
          onClick={handleNext}
          disabled={!canNext}
          className="w-8 h-8 rounded-xl bg-white/5 hover:bg-aura-accent/30 disabled:opacity-20 disabled:hover:bg-white/5 border border-white/10 flex items-center justify-center text-white transition-all active:scale-95"
          aria-label="Next value"
        >
          <ChevronRight className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}

/* =========================================================================
   3. GameSelect: Console custom popover select (zero native OS dropdowns)
   ========================================================================= */
export interface GameSelectOption<T extends string | number> {
  value: T;
  label: string;
  icon?: React.ReactNode;
  color?: string;
  badge?: string;
}

interface GameSelectProps<T extends string | number> {
  value: T;
  options: GameSelectOption<T>[];
  onChange: (val: T) => void;
  placeholder?: string;
  label?: string;
  disabled?: boolean;
  isFocused?: boolean;
  isOpenControlled?: boolean;
}

export function GameSelect<T extends string | number>({
  value,
  options,
  onChange,
  placeholder = 'Select option...',
  label,
  disabled = false,
  isFocused = false,
}: GameSelectProps<T>) {
  const [isOpen, setIsOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  const selectedOption = options.find((o) => o.value === value);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setIsOpen(false);
      }
    };
    if (isOpen) {
      document.addEventListener('mousedown', handleClickOutside);
    }
    return () => {
      document.removeEventListener('mousedown', handleClickOutside);
    };
  }, [isOpen]);

  return (
    <div className="relative w-full" ref={containerRef}>
      {label && <label className="block text-xs font-bold uppercase tracking-wider text-slate-400 mb-1.5">{label}</label>}

      <button
        type="button"
        disabled={disabled}
        onClick={() => !disabled && setIsOpen((prev) => !prev)}
        className={`w-full flex items-center justify-between px-4 py-3 rounded-2xl border text-sm font-bold transition-all text-left ${
          disabled
            ? 'opacity-40 cursor-not-allowed bg-white/[0.02] border-white/5'
            : isFocused
            ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)] scale-[1.01] text-white'
            : isOpen
            ? 'bg-aura-card border-aura-accent shadow-[0_0_15px_rgba(139,92,246,0.3)] ring-1 ring-aura-accent'
            : 'bg-aura-card/70 border-aura-border hover:border-white/25 hover:bg-aura-card text-white'
        }`}
      >
        <div className="flex items-center space-x-3 truncate">
          {selectedOption?.color && (
            <span
              className="w-3.5 h-3.5 rounded-full flex-shrink-0 shadow-sm"
              style={{ backgroundColor: selectedOption.color }}
            />
          )}
          {selectedOption?.icon && <span className="flex-shrink-0 text-aura-accent">{selectedOption.icon}</span>}
          <span className="truncate">{selectedOption ? selectedOption.label : placeholder}</span>
        </div>

        <ChevronDown
          className={`w-4 h-4 text-slate-400 transition-transform duration-200 ml-2 flex-shrink-0 ${
            isOpen ? 'rotate-180 text-aura-accent' : ''
          }`}
        />
      </button>

      {/* Popover Menu */}
      {isOpen && (
        <div className="absolute z-50 left-0 right-0 mt-2 bg-[#121624] border border-aura-border/90 rounded-2xl shadow-2xl p-1.5 max-h-60 overflow-y-auto backdrop-blur-xl animate-in fade-in zoom-in-95 duration-150">
          {options.length === 0 ? (
            <div className="p-3 text-center text-xs text-slate-500 italic">No options available</div>
          ) : (
            options.map((option) => {
              const isSelected = option.value === value;
              return (
                <button
                  key={String(option.value)}
                  type="button"
                  onClick={() => {
                    onChange(option.value);
                    setIsOpen(false);
                  }}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-xs font-bold transition-all text-left ${
                    isSelected
                      ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/30'
                      : 'text-slate-300 hover:text-white hover:bg-white/10'
                  }`}
                >
                  <div className="flex items-center space-x-3 truncate">
                    {option.color && (
                      <span
                        className="w-3 h-3 rounded-full flex-shrink-0 shadow-sm"
                        style={{ backgroundColor: option.color }}
                      />
                    )}
                    {option.icon && <span className="flex-shrink-0">{option.icon}</span>}
                    <span className="truncate">{option.label}</span>
                  </div>

                  <div className="flex items-center space-x-2 flex-shrink-0 ml-2">
                    {option.badge && (
                      <span className="text-[10px] px-2 py-0.5 rounded-full bg-white/10 font-mono text-slate-300">
                        {option.badge}
                      </span>
                    )}
                    {isSelected && <Check className="w-3.5 h-3.5 text-white" />}
                  </div>
                </button>
              );
            })
          )}
        </div>
      )}
    </div>
  );
}

/* =========================================================================
   4. GameSlider: Custom neon drag & click slider
   ========================================================================= */
interface GameSliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (val: number) => void;
  formatValue?: (val: number) => string;
  label?: string;
  unit?: string;
  isFocused?: boolean;
}

export const GameSlider: React.FC<GameSliderProps> = ({
  value,
  min,
  max,
  step = 1,
  onChange,
  formatValue,
  label,
  unit,
  isFocused = false,
}) => {
  const percentage = Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100));

  const handleTrackClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const clickX = e.clientX - rect.left;
    const ratio = Math.max(0, Math.min(1, clickX / rect.width));
    const rawVal = min + ratio * (max - min);
    const stepped = Math.round(rawVal / step) * step;
    onChange(Math.min(max, Math.max(min, stepped)));
  };

  const display = formatValue ? formatValue(value) : `${value}${unit ? ` ${unit}` : ''}`;

  return (
    <div
      className={`p-4 rounded-2xl border transition-all space-y-3 ${
        isFocused
          ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)] scale-[1.01]'
          : 'bg-aura-card/60 border-aura-border hover:border-white/20'
      }`}
    >
      <div className="flex items-center justify-between">
        <div className="flex items-center space-x-2">
          {label && (
            <span
              className={`text-sm font-bold ${
                isFocused ? 'text-aura-accentCyan' : 'text-white'
              }`}
            >
              {label}
            </span>
          )}
        </div>
        <span className="font-mono text-sm font-extrabold text-aura-accentCyan px-2.5 py-1 rounded-lg bg-black/40 border border-white/10">
          {display}
        </span>
      </div>

      <div
        onClick={handleTrackClick}
        className="relative w-full h-3 rounded-full bg-white/10 cursor-pointer overflow-hidden flex items-center group"
      >
        <div
          className="absolute left-0 top-0 bottom-0 bg-gradient-to-r from-aura-accent to-aura-accentCyan rounded-full transition-all group-hover:brightness-110"
          style={{ width: `${percentage}%` }}
        />
        <div
          className="absolute w-4 h-4 rounded-full bg-white shadow-[0_0_8px_#06B6D4] -translate-x-1/2 pointer-events-none transition-all group-hover:scale-125"
          style={{ left: `${percentage}%` }}
        />
      </div>
    </div>
  );
};

/* =========================================================================
   5. GamePillGroup: Segmented selector pills
   ========================================================================= */
interface GamePillGroupProps<T extends string | number> {
  value: T;
  options: { value: T; label: string; icon?: React.ReactNode; badge?: string }[];
  onChange: (val: T) => void;
  className?: string;
  isFocused?: boolean;
}

export function GamePillGroup<T extends string | number>({
  value,
  options,
  onChange,
  className = '',
  isFocused = false,
}: GamePillGroupProps<T>) {
  return (
    <div
      className={`flex flex-wrap gap-2 p-1.5 rounded-2xl border transition-all ${
        isFocused
          ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)]'
          : 'bg-black/40 border-aura-border'
      } ${className}`}
    >
      {options.map((opt) => {
        const isSelected = opt.value === value;
        return (
          <button
            key={String(opt.value)}
            type="button"
            onClick={() => onChange(opt.value)}
            className={`flex items-center space-x-2 px-4 py-2.5 rounded-xl text-xs font-bold transition-all ${
              isSelected
                ? 'bg-aura-accent text-white shadow-lg shadow-aura-accent/30 scale-102 ring-1 ring-white/30'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            {opt.icon && <span className="w-4 h-4 flex items-center justify-center">{opt.icon}</span>}
            <span>{opt.label}</span>
            {opt.badge && (
              <span className={`text-[10px] px-1.5 py-0.2 rounded-full font-mono ${
                isSelected ? 'bg-white/20 text-white' : 'bg-white/10 text-slate-400'
              }`}>
                {opt.badge}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
