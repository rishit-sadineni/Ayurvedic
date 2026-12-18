import { Link, useNavigate } from 'react-router-dom';
import { motion } from 'motion/react';
import { Bell, ChevronLeft, Monitor, Search } from 'lucide-react';
import AiSymbol from '../AiSymbol';
import { useMobileApp } from '../../../context/MobileAppContext';
import { APPLE_SPRING } from '../../../theme/mobileMotion';

export default function GlassHeader({
  isHome = false,
  title = '',
  scrolled = false,
  onOpenNotifications,
  onOpenSearch,
  basePath = '/m',
}) {
  const navigate = useNavigate();
  const { t, prefs, notifications } = useMobileApp();

  const headerMap = {
    Scan: t.headers.identify,
    'AyurVeda AI': t.headers.ai,
    Explore: t.headers.explore,
    'Plant Profile': t.headers.plant,
    Profile: t.headers.profile,
  };
  const localizedTitle = headerMap[title] || title;

  return (
    <header
      className="no-print sticky top-0 z-30 transition-all duration-300"
      style={{ paddingTop: 'max(0.5rem, env(safe-area-inset-top, 0px))' }}
    >
      <div className="mx-auto max-w-2xl px-3.5">
        <motion.div
          animate={{
            paddingTop: scrolled ? '0.45rem' : '0.65rem',
            paddingBottom: scrolled ? '0.45rem' : '0.65rem',
          }}
          transition={APPLE_SPRING}
          className={`flex items-center justify-between gap-2 rounded-full px-3.5 transition-all ${
            scrolled ? 'glass-level-2' : 'bg-transparent'
          }`}
        >
          {isHome ? (
            <div className="flex items-center gap-2.5">
              <span className="flex h-10 w-10 items-center justify-center rounded-full shadow-[0_0_16px_rgba(203,181,119,0.28)]">
                <AiSymbol withBadge className="h-10 w-10" />
              </span>
              <div>
                <span className="font-editorial text-base font-bold text-[#F5F2DF]">
                  {t.brand}
                </span>
                {!scrolled && (
                  <span className="block text-[10px] font-semibold uppercase tracking-wider text-[#DCE9C5]">
                    {t.subtitle}
                  </span>
                )}
              </div>
            </div>
          ) : (
            <div className="flex min-w-0 items-center gap-2.5">
              <button
                type="button"
                onClick={() => navigate(-1)}
                aria-label="Go back"
                className="glass-level-1 inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-[#F5F2DF] hover:bg-white/15"
              >
                <ChevronLeft className="h-5 w-5" aria-hidden="true" />
              </button>
              <h1 className="truncate font-editorial text-lg font-bold text-[#F5F2DF]">
                {localizedTitle}
              </h1>
            </div>
          )}

          <div className="flex items-center gap-1.5">
            {onOpenSearch && (
              <button
                type="button"
                onClick={onOpenSearch}
                aria-label="Quick search"
                className="glass-level-1 inline-flex h-10 w-10 items-center justify-center rounded-full text-[#F5F2DF] hover:bg-white/15"
              >
                <Search className="h-4 w-4" aria-hidden="true" />
              </button>
            )}

            <button
              type="button"
              onClick={onOpenNotifications}
              aria-label={`Notifications (${notifications.length})`}
              className="glass-level-1 relative inline-flex h-10 w-10 items-center justify-center rounded-full text-[#F5F2DF] hover:bg-white/15"
            >
              <Bell className="h-4 w-4" aria-hidden="true" />
              {notifications.length > 0 && (
                <span
                  aria-hidden="true"
                  className="absolute right-2.5 top-2.5 h-2 w-2 rounded-full bg-[#B5F43B] shadow-[0_0_8px_#B5F43B]"
                />
              )}
            </button>

            <Link
              to="/dashboard?view=desktop"
              aria-label="Open Desktop Dashboard"
              title="Desktop Dashboard"
              className="glass-level-1 hidden h-10 items-center gap-1.5 rounded-full px-3 text-xs font-semibold text-botanical-ivory hover:bg-white/15 sm:inline-flex"
            >
              <Monitor className="h-3.5 w-3.5" aria-hidden="true" />
              Desktop
            </Link>

            <Link
              to={`${basePath}/profile`}
              aria-label="Open Profile"
              className="inline-flex h-10 w-10 items-center justify-center rounded-full border border-[#B5F43B]/60 bg-[#183D28]/90 text-xs font-bold text-[#B5F43B] shadow-sm"
            >
              {(prefs.userName || 'E').slice(0, 2).toUpperCase()}
            </Link>
          </div>
        </motion.div>
      </div>
    </header>
  );
}
