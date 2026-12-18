import { motion } from 'motion/react';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../../theme/mobileMotion';

const GLASS_LEVEL_CLASSES = {
  1: 'glass-level-1',
  2: 'glass-level-2',
  3: 'glass-level-3',
  4: 'glass-level-4',
};

export function LiquidGlass({
  children,
  level = 2,
  className = '',
  interactive = false,
  onClick,
  ...props
}) {
  const levelCls = GLASS_LEVEL_CLASSES[level] || GLASS_LEVEL_CLASSES[2];
  if (interactive) {
    return (
      <motion.div
        whileTap={{ scale: 0.975 }}
        transition={BOUNCE_SPRING}
        onClick={onClick}
        className={`rounded-[1.75rem] ${levelCls} ${className}`}
        {...props}
      >
        {children}
      </motion.div>
    );
  }
  return (
    <div onClick={onClick} className={`rounded-[1.75rem] ${levelCls} ${className}`} {...props}>
      {children}
    </div>
  );
}

export function GlassCard({
  children,
  level = 2,
  variant, // optional legacy alias ('dark' -> 4, 'mint' -> 2)
  className = '',
  interactive = false,
  onClick,
  ...props
}) {
  const resolvedLevel = variant === 'dark' ? 4 : level;
  return (
    <LiquidGlass
      level={resolvedLevel}
      interactive={interactive}
      onClick={onClick}
      className={className}
      {...props}
    >
      {children}
    </LiquidGlass>
  );
}

export function GlassButton({
  children,
  variant = 'pill-white', // 'pill-white' | 'emerald' | 'glass' | 'gold' | 'ghost'
  className = '',
  type = 'button',
  ...props
}) {
  const styles =
    variant === 'pill-white' || variant === 'primary'
      ? 'bg-[#F5F2DF] text-[#183D28] border border-white/80 shadow-glass-1 hover:bg-white'
      : variant === 'emerald'
        ? 'bg-gradient-to-br from-[#B5F43B] to-[#5AE24E] text-[#0E1F15] shadow-[0_6px_24px_rgba(181,244,59,0.42)] hover:brightness-105'
        : variant === 'gold'
          ? 'bg-[#F5C94E] text-[#183D28] hover:brightness-105'
          : variant === 'water'
            ? 'bg-[#70C9F5] text-[#0E1F15] hover:brightness-105'
            : variant === 'ghost'
              ? 'bg-transparent text-[#F5F2DF] hover:bg-white/10'
              : 'glass-level-1 text-[#F5F2DF] hover:bg-white/15';

  return (
    <motion.button
      type={type}
      whileTap={{ scale: 0.95 }}
      transition={BOUNCE_SPRING}
      className={`inline-flex min-h-[46px] min-w-[46px] items-center justify-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold transition ${styles} ${className}`}
      {...props}
    >
      {children}
    </motion.button>
  );
}

export function GlassTab({ items, activeId, onChange, layoutId = 'dark-glass-tab-pill' }) {
  return (
    <div
      role="tablist"
      className="glass-level-1 relative inline-flex w-full rounded-full p-1"
    >
      {items.map((item) => {
        const active = item.id === activeId;
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(item.id)}
            className={`relative z-10 flex min-h-[44px] flex-1 items-center justify-center gap-1.5 rounded-full px-3 text-xs font-semibold transition-colors sm:text-sm ${
              active ? 'text-[#0E1F15]' : 'text-[#DCE9C5] hover:text-white'
            }`}
          >
            {active && (
              <motion.span
                layoutId={layoutId}
                transition={APPLE_SPRING}
                className="absolute inset-0 -z-10 rounded-full bg-gradient-to-r from-[#B5F43B] to-[#56DE4B] shadow-[0_4px_18px_rgba(181,244,59,0.45)]"
              />
            )}
            {item.icon}
            <span>{item.label}</span>
          </button>
        );
      })}
    </div>
  );
}
