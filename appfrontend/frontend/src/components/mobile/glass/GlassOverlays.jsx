import { useEffect } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { X } from 'lucide-react';
import { SHEET_SPRING } from '../../../theme/mobileMotion';

export function GlassBottomSheet({ open, onClose, title, children, maxHeight = '86dvh' }) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const sheetNode = (
    <AnimatePresence>
      {open && (
        <div className="fixed inset-0 z-[70] flex items-end justify-center sm:items-center sm:p-4">
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
            aria-hidden="true"
            className="fixed inset-0 bg-black/60 backdrop-blur-md"
          />

          <motion.section
            role="dialog"
            aria-modal="true"
            aria-label={title || 'Details panel'}
            initial={{ y: '100%', opacity: 0.92 }}
            animate={{ y: 0, opacity: 1 }}
            exit={{ y: '100%', opacity: 0.92 }}
            transition={SHEET_SPRING}
            drag="y"
            dragConstraints={{ top: 0, bottom: 260 }}
            dragElastic={0.18}
            onDragEnd={(_e, info) => {
              if (info.offset.y > 110 || info.velocity.y > 500) onClose();
            }}
            style={{ maxHeight }}
            className="glass-level-3 relative z-10 flex w-full max-w-lg flex-col overflow-hidden rounded-t-[2.25rem] text-botanical-ivory sm:rounded-[2.25rem]"
          >
            <div className="flex flex-col items-center pt-3">
              <span className="h-1.5 w-12 rounded-full bg-white/25" aria-hidden="true" />
            </div>

            <div className="flex items-center justify-between gap-3 border-b border-white/10 px-5 py-3.5">
              <h2 className="font-editorial text-lg font-bold text-[#F5F2DF]">{title}</h2>
              <button
                type="button"
                onClick={onClose}
                aria-label="Close panel"
                className="glass-level-1 inline-flex h-11 w-11 items-center justify-center rounded-full text-[#F5F2DF] hover:bg-white/15"
              >
                <X className="h-5 w-5" aria-hidden="true" />
              </button>
            </div>

            <div
              className="flex-1 overflow-y-auto px-5 py-4"
              style={{ paddingBottom: 'max(1.5rem, env(safe-area-inset-bottom, 0px))' }}
            >
              {children}
            </div>
          </motion.section>
        </div>
      )}
    </AnimatePresence>
  );

  return typeof document !== 'undefined' ? createPortal(sheetNode, document.body) : sheetNode;
}

export function GlassModal({ open, onClose, title, children }) {
  return (
    <GlassBottomSheet open={open} onClose={onClose} title={title} maxHeight="88dvh">
      {children}
    </GlassBottomSheet>
  );
}

export function GlassToast({ toast }) {
  return (
    <AnimatePresence>
      {toast && (
        <motion.div
          role="status"
          aria-live="polite"
          initial={{ opacity: 0, y: -18, scale: 0.95 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -18, scale: 0.95 }}
          transition={SHEET_SPRING}
          className="fixed left-1/2 top-4 z-[60] -translate-x-1/2"
        >
          <div className="glass-level-3 rounded-full border border-botanical-emerald/40 px-4 py-2 text-xs font-semibold text-botanical-ivory shadow-emerald-glow">
            {toast.message}
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

export function GlassTooltip({ label, children }) {
  return (
    <span className="group relative inline-flex items-center">
      {children}
      <span
        role="tooltip"
        className="glass-level-3 pointer-events-none absolute bottom-full left-1/2 mb-2 hidden w-max max-w-[210px] -translate-x-1/2 rounded-xl px-2.5 py-1.5 text-[11px] font-medium text-[#F5F2DF] group-hover:block group-focus-within:block"
      >
        {label}
      </span>
    </span>
  );
}
