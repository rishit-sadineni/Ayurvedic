import React, { useCallback } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { LIQUID_SPRING, popoverSpringVariants } from '../../utils/motionVariants';

export type GlassLevel = 1 | 2 | 3 | 4;

interface LiquidGlassProps {
  level?: GlassLevel;
  refraction?: boolean;
  className?: string;
  children: React.ReactNode;
}

export const LiquidGlass: React.FC<LiquidGlassProps> = ({
  level = 2,
  refraction = false,
  className = '',
  children,
}) => {
  const handlePointerMove = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (!refraction) return;
      const rect = e.currentTarget.getBoundingClientRect();
      const x = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 100;
      const y = ((e.clientY - rect.top) / Math.max(rect.height, 1)) * 100;
      e.currentTarget.style.setProperty('--mx', `${x.toFixed(1)}%`);
      e.currentTarget.style.setProperty('--my', `${y.toFixed(1)}%`);
    },
    [refraction]
  );

  return (
    <div
      onMouseMove={refraction ? handlePointerMove : undefined}
      className={`glass-level-${level} ${refraction ? 'liquid-refraction' : ''} ${className}`}
    >
      {children}
    </div>
  );
};

interface GlassCardProps {
  level?: GlassLevel;
  hoverLift?: boolean;
  refraction?: boolean;
  className?: string;
  children: React.ReactNode;
}

export const GlassCard: React.FC<GlassCardProps> = ({
  level = 2,
  hoverLift = false,
  refraction = false,
  className = '',
  children,
}) => {
  const handlePointerMove = useCallback(
    (e: React.MouseEvent<HTMLElement>) => {
      if (!refraction) return;
      const rect = e.currentTarget.getBoundingClientRect();
      const x = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 100;
      const y = ((e.clientY - rect.top) / Math.max(rect.height, 1)) * 100;
      e.currentTarget.style.setProperty('--mx', `${x.toFixed(1)}%`);
      e.currentTarget.style.setProperty('--my', `${y.toFixed(1)}%`);
    },
    [refraction]
  );

  return (
    <motion.section
      onMouseMove={refraction ? handlePointerMove : undefined}
      whileHover={hoverLift ? { y: -1 } : undefined}
      transition={{ duration: 0.2 }}
      className={`rounded-[12px] glass-level-${level} ${
        refraction ? 'liquid-refraction' : ''
      } ${className}`}
    >
      {children}
    </motion.section>
  );
};

interface GlassButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'forest' | 'glass' | 'ivory' | 'gold';
  children: React.ReactNode;
}

export const GlassButton: React.FC<GlassButtonProps> = ({
  variant = 'glass',
  className = '',
  children,
  ...rest
}) => {
  const variantClasses =
    variant === 'forest'
      ? 'glass-level-4 text-white hover:brightness-110'
      : variant === 'gold'
        ? 'bg-[#C2A36C] text-[#183D32] border border-white/50 shadow-sm hover:bg-[#ceb27f]'
        : variant === 'ivory'
          ? 'bg-[#F7F5ED]/85 text-[#183D32] border border-[#183D32]/12 hover:bg-[#E8F5EB]'
          : 'glass-level-1 text-[#183D32] hover:bg-white/75';

  return (
    <button
      {...rest}
      className={`group relative inline-flex items-center justify-center gap-2 overflow-hidden rounded-full px-4 py-2 text-xs font-medium transition active:scale-[0.97] hover:scale-[1.02] disabled:opacity-50 ${variantClasses} ${className}`}
    >
      {children}
    </button>
  );
};

interface GlassDropdownProps {
  open: boolean;
  align?: 'left' | 'right';
  className?: string;
  children: React.ReactNode;
}

export const GlassDropdown: React.FC<GlassDropdownProps> = ({
  open,
  align = 'right',
  className = '',
  children,
}) => {
  return (
    <AnimatePresence>
      {open && (
        <motion.div
          variants={popoverSpringVariants}
          initial="hidden"
          animate="visible"
          exit="exit"
          style={{ transformOrigin: align === 'right' ? 'top right' : 'top left' }}
          className={`absolute top-[calc(100%+8px)] ${
            align === 'right' ? 'right-0' : 'left-0'
          } z-[70] overflow-hidden rounded-[12px] glass-level-3 bg-white dark:bg-[#123D2A] ${className}`}
        >
          {children}
        </motion.div>
      )}
    </AnimatePresence>
  );
};

interface GlassTooltipProps {
  label: string;
  position?: 'right' | 'top';
}

export const GlassTooltip: React.FC<GlassTooltipProps> = ({
  label,
  position = 'right',
}) => {
  return (
    <span
      className={`pointer-events-none absolute z-50 whitespace-nowrap rounded-full glass-level-4 px-3 py-1.5 text-[11px] font-medium text-white opacity-0 shadow-lg transition-all duration-200 ${
        position === 'right'
          ? 'left-14 -translate-x-1 group-hover:opacity-100 group-hover:translate-x-0.5'
          : 'bottom-full mb-2 left-1/2 -translate-x-1/2 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0'
      }`}
    >
      {label}
    </span>
  );
};

interface GlassModalProps {
  open: boolean;
  onClose: () => void;
  title?: string;
  children: React.ReactNode;
  maxWidthClass?: string;
}

export const GlassModal: React.FC<GlassModalProps> = ({
  open,
  onClose,
  title,
  children,
  maxWidthClass = 'max-w-2xl',
}) => {
  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          onClick={onClose}
          className="fixed inset-0 z-[70] flex items-start justify-center bg-[#183D32]/28 backdrop-blur-sm p-4 pt-16 sm:pt-24"
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.95, y: -12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: -8 }}
            transition={LIQUID_SPRING}
            onClick={(e) => e.stopPropagation()}
            role="dialog"
            aria-modal="true"
            aria-label={title}
            className={`w-full ${maxWidthClass} overflow-hidden rounded-[12px] glass-level-3`}
          >
            {children}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
