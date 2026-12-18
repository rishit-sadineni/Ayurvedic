import { useState } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowRight, ChevronsRight, Sparkles } from 'lucide-react';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../theme/mobileMotion';

const SLIDES = [
  {
    titlePrefix: 'Nurture Your Plants with ',
    titleAccent: 'Ease',
    subtitle: 'Smart AI botanical tools to keep every medicinal and home plant healthy and thriving.',
    image: '/images/hero/tulsi-pot.jpg',
    badge: '40 Ayurvedic Species',
  },
  {
    titlePrefix: 'Intelligent Plant ',
    titleAccent: 'Scanner',
    subtitle: 'Capture medicinal leaves or skin areas with laser precision for classifications and Grad-CAM visual heatmaps.',
    image: '/images/hero/neem-pot.jpg',
    badge: 'Leaf & Skin Scanner',
  },
  {
    titlePrefix: 'Ancient Wisdom, ',
    titleAccent: 'Modern AI',
    subtitle: 'Explore source-backed medicinal classifications, skin condition scans, and bilingual EN/TE guidance.',
    image: '/images/hero/ashwagandha-pot.jpg',
    badge: '6 Collaborative Agents',
  },
];

export default function WelcomeOnboarding({ open, onDismiss }) {
  const [step, setStep] = useState(0);
  const current = SLIDES[step];

  const content = (
    <AnimatePresence>
      {open && (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-label="Welcome to AyurVeda AI"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0, scale: 0.98 }}
          transition={APPLE_SPRING}
          className="fixed inset-0 z-[80] overflow-y-auto"
        >
          <div className="dark-botanical-canvas flex min-h-full flex-col justify-between px-5 py-8">
          {/* Floating Ambient Bokeh Dots */}
          <div aria-hidden="true" className="pointer-events-none fixed inset-0 overflow-hidden">
            <span className="absolute left-8 top-20 h-3 w-3 rounded-full bg-[#B5F43B]/35 blur-[1px]" />
            <span className="absolute right-12 top-36 h-2.5 w-2.5 rounded-full bg-[#70C9F5]/35 blur-[1px]" />
            <span className="absolute bottom-40 left-12 h-3.5 w-3.5 rounded-full bg-[#F5C94E]/25 blur-[1px]" />
          </div>

          <div className="relative z-10 flex items-center justify-between">
            <span className="glass-level-1 inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-[#DCE9C5]">
              <Sparkles className="h-3.5 w-3.5 text-[#B5F43B]" aria-hidden="true" />
              {current.badge}
            </span>
            <button
              type="button"
              onClick={onDismiss}
              className="min-h-[40px] rounded-full px-3 text-xs font-semibold text-[#DCE9C5] hover:text-white"
            >
              Skip
            </button>
          </div>

          {/* Center Screen 1 Glowing Botanical Pedestal Visual */}
          <motion.div
            key={step}
            initial={{ opacity: 0, y: 14, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            transition={APPLE_SPRING}
            className="relative z-10 mx-auto my-4 flex flex-col items-center text-center"
          >
            <div className="relative flex items-center justify-center">
              <div
                aria-hidden="true"
                className="absolute h-64 w-64 rounded-full bg-[#B5F43B]/20 blur-3xl"
              />
              <div className="animate-botanical-float relative overflow-hidden rounded-[2.5rem] border border-[#B5F43B]/35 bg-[#183D28]/60 p-2 shadow-[0_24px_60px_rgba(4,12,7,0.75)]">
                <img
                  src={current.image}
                  alt={current.badge}
                  className="h-72 w-64 rounded-[2rem] object-cover sm:h-80 sm:w-72"
                />
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-[#0E1F15]/85 to-transparent"
                />
              </div>
            </div>

            <h1 className="mt-7 max-w-xs font-editorial text-3xl font-bold leading-tight text-[#F5F2DF]">
              {current.titlePrefix}
              <span className="text-[#B5F43B]">{current.titleAccent}</span>
            </h1>
            <p className="mt-3 max-w-xs text-sm leading-relaxed text-[#DCE9C5]">
              {current.subtitle}
            </p>

            {/* Onboarding Indicator Dots */}
            <div className="mt-5 flex items-center gap-2">
              {SLIDES.map((s, idx) => (
                <button
                  key={s.badge}
                  type="button"
                  onClick={() => setStep(idx)}
                  aria-label={`Slide ${idx + 1}`}
                  className={`h-2 rounded-full transition-all ${
                    idx === step ? 'w-6 bg-[#B5F43B]' : 'w-2 bg-white/30'
                  }`}
                />
              ))}
            </div>
          </motion.div>

          {/* Bottom Screen 1 Frosted Get Started Capsule */}
          <div className="relative z-10 mx-auto w-full max-w-sm pb-2">
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              transition={BOUNCE_SPRING}
              onClick={() => {
                if (step < SLIDES.length - 1) setStep((s) => s + 1);
                else onDismiss();
              }}
              className="glass-level-2 flex min-h-[60px] w-full items-center justify-between rounded-full border-[#B5F43B]/40 p-2 pr-5 text-[#F5F2DF] shadow-[0_14px_38px_rgba(4,12,7,0.65)]"
            >
              <span className="flex h-11 w-11 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#4CE05E] text-[#0E1F15] shadow-[0_0_20px_rgba(181,244,59,0.55)]">
                <ArrowRight className="h-5 w-5" aria-hidden="true" />
              </span>
              <span className="text-sm font-bold tracking-wide">
                {step < SLIDES.length - 1 ? 'Next Feature' : 'Get Started'}
              </span>
              <ChevronsRight className="h-5 w-5 text-[#DCE9C5]/80" aria-hidden="true" />
            </motion.button>
          </div>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );

  if (typeof document === 'undefined') return null;
  return createPortal(content, document.body);
}
