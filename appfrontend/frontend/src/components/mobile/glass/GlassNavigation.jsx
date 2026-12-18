import { NavLink } from 'react-router-dom';
import { motion } from 'motion/react';
import { Compass, Home, ScanLine, User } from 'lucide-react';
import AiSymbol from '../AiSymbol';
import { useMobileApp } from '../../../context/MobileAppContext';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../../theme/mobileMotion';

export function GlassBottomNavigation({ scrolled = false, basePath = '/m' }) {
  const { t, triggerHaptic } = useMobileApp();

  const items = [
    { to: `${basePath}`, label: t.tabs.home, icon: Home, end: true },
    { to: `${basePath}/identify`, label: t.tabs.identify, icon: ScanLine },
    { to: `${basePath}/ai`, label: t.tabs.ai, icon: AiSymbol, isAi: true },
    { to: `${basePath}/explore`, label: t.tabs.explore, icon: Compass },
    { to: `${basePath}/profile`, label: t.tabs.profile, icon: User },
  ];

  return (
    <div
      className="no-print pointer-events-none fixed inset-x-0 bottom-0 z-40 flex justify-center px-3.5"
      style={{ paddingBottom: 'max(0.75rem, env(safe-area-inset-bottom, 0px))' }}
    >
      <motion.nav
        aria-label="Dark liquid glass navigation"
        animate={{
          scale: scrolled ? 0.94 : 1,
          y: scrolled ? 4 : 0,
        }}
        transition={APPLE_SPRING}
        className="glass-capsule-nav pointer-events-auto w-full max-w-md rounded-full px-2 py-1.5"
      >
        <ul className="grid grid-cols-5 items-center gap-1">
          {items.map((item) => {
            const Icon = item.icon;
            return (
              <li key={item.to}>
                <NavLink
                  to={item.to}
                  end={item.end}
                  onClick={() => triggerHaptic(10)}
                  className={({ isActive }) =>
                    `relative flex min-h-[48px] flex-col items-center justify-center rounded-full px-1 py-1 text-[10px] font-semibold transition-colors ${
                      isActive ? 'text-[#0E1F15]' : 'text-[#DCE9C5] hover:text-white'
                    }`
                  }
                >
                  {({ isActive }) => (
                    <>
                      {isActive && (
                        <motion.span
                          layoutId="dark-liquid-nav-pill"
                          transition={BOUNCE_SPRING}
                          className="absolute inset-0 -z-10 rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] shadow-[0_4px_22px_rgba(181,244,59,0.55)]"
                        />
                      )}
                      <motion.span
                        animate={{
                          scale: isActive ? 1.15 : 1,
                          y: isActive ? -1 : 0,
                        }}
                        transition={BOUNCE_SPRING}
                      >
                        {item.isAi ? (
                          <AiSymbol withBadge={isActive} className={isActive ? 'h-[22px] w-[22px]' : 'h-[19px] w-[19px]'} />
                        ) : (
                          <Icon className="h-[19px] w-[19px]" aria-hidden="true" />
                        )}
                      </motion.span>
                      <motion.span
                        animate={{ opacity: isActive ? 1 : scrolled ? 0.72 : 0.9 }}
                        className="mt-0.5 leading-none"
                      >
                        {item.label}
                      </motion.span>
                    </>
                  )}
                </NavLink>
              </li>
            );
          })}
        </ul>
      </motion.nav>
    </div>
  );
}

export const MorphingNavigation = GlassBottomNavigation;
export default GlassBottomNavigation;
