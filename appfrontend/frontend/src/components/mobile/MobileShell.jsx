import { useEffect, useState } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { motion } from 'motion/react';
import { Sparkles, Trash2 } from 'lucide-react';
import {
  GlassBottomNavigation,
  GlassBottomSheet,
  GlassHeader,
  GlassSearch,
  GlassToast,
} from './glass';
import { useMobileApp } from '../../context/MobileAppContext';
import { BOUNCE_SPRING } from '../../theme/mobileMotion';

export default function MobileShell({
  children,
  isHome = false,
  title = '',
  basePath = '/m',
}) {
  const navigate = useNavigate();
  const location = useLocation();
  const { toast, notifications, dismissNotification, t } = useMobileApp();
  const [scrolled, setScrolled] = useState(false);
  const [notifOpen, setNotifOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [quickQuery, setQuickQuery] = useState('');

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 24);
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  const handleQuickSearch = () => {
    const q = quickQuery.trim();
    setSearchOpen(false);
    navigate(`${basePath}/explore${q ? `?q=${encodeURIComponent(q)}` : ''}`);
  };

  const isOnAiScreen = location.pathname.endsWith('/ai');

  return (
    <div className="dark-botanical-canvas min-h-dvh w-full text-botanical-ivory">
      <a href="#mobile-main" className="skip-link">
        Skip to content
      </a>

      <GlassToast toast={toast} />

      <div className="relative z-10">
        <GlassHeader
          isHome={isHome}
          title={title}
          scrolled={scrolled}
          basePath={basePath}
          onOpenNotifications={() => setNotifOpen(true)}
          onOpenSearch={() => setSearchOpen(true)}
        />

        <main
          id="mobile-main"
          tabIndex={-1}
          className="mx-auto w-full max-w-2xl px-4 pt-3"
          style={{ paddingBottom: 'calc(8.75rem + env(safe-area-inset-bottom, 0px))' }}
        >
          {children}
        </main>
      </div>

      {/* Floating AI Assistant Quick Morph Launcher (outside /ai screen) */}
      {!isOnAiScreen && (
        <motion.button
          type="button"
          whileTap={{ scale: 0.9 }}
          transition={BOUNCE_SPRING}
          onClick={() => navigate(`${basePath}/ai`)}
          aria-label="Open Floating AI Assistant"
          className="glass-level-3 no-print fixed bottom-[5.25rem] right-3.5 z-30 inline-flex h-11 w-11 items-center justify-center rounded-full border-[#B5F43B]/50 text-[#B5F43B] shadow-[0_0_20px_rgba(181,244,59,0.3)] sm:right-6"
          style={{ marginBottom: 'env(safe-area-inset-bottom, 0px)' }}
        >
          <Sparkles className="h-5 w-5" aria-hidden="true" />
        </motion.button>
      )}

      <GlassBottomNavigation scrolled={scrolled} basePath={basePath} />

      {/* Swipe-or-Tap to Dismiss Notifications Sheet */}
      <GlassBottomSheet
        open={notifOpen}
        onClose={() => setNotifOpen(false)}
        title={t.profile.notifications}
      >
        {notifications.length === 0 ? (
          <p className="py-6 text-center text-sm text-botanical-muted">All notifications cleared.</p>
        ) : (
          <ul className="space-y-3">
            {notifications.map((n) => (
              <motion.li
                key={n.id}
                drag="x"
                dragConstraints={{ left: -120, right: 120 }}
                onDragEnd={(_e, info) => {
                  if (Math.abs(info.offset.x) > 85) dismissNotification(n.id);
                }}
                className="glass-level-2 flex items-start justify-between gap-3 rounded-2xl p-3.5"
              >
                <div>
                  <span className="text-[10px] font-bold uppercase tracking-wider text-[#B5F43B]">
                    {n.time}
                  </span>
                  <p className="text-sm font-semibold text-[#F5F2DF]">{n.title}</p>
                  <p className="mt-0.5 text-xs text-[#DCE9C5]">{n.detail}</p>
                </div>
                <button
                  type="button"
                  onClick={() => dismissNotification(n.id)}
                  aria-label={`Dismiss ${n.title}`}
                  className="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-botanical-sage hover:bg-white/10"
                >
                  <Trash2 className="h-4 w-4" aria-hidden="true" />
                </button>
              </motion.li>
            ))}
          </ul>
        )}
      </GlassBottomSheet>

      {/* Quick Global Search Sheet */}
      <GlassBottomSheet
        open={searchOpen}
        onClose={() => setSearchOpen(false)}
        title="Search Botanical Knowledge"
      >
        <div className="space-y-4">
          <GlassSearch
            value={quickQuery}
            onChange={setQuickQuery}
            placeholder={t.home.searchPlaceholder}
            onSubmit={handleQuickSearch}
          />
          <button
            type="button"
            onClick={handleQuickSearch}
            className="min-h-[48px] w-full rounded-full bg-gradient-to-r from-[#B5F43B] to-[#56DE4B] text-sm font-bold text-[#0E1F15] shadow-[0_4px_18px_rgba(181,244,59,0.4)]"
          >
            Search Medicinal Plants →
          </button>
        </div>
      </GlassBottomSheet>
    </div>
  );
}
