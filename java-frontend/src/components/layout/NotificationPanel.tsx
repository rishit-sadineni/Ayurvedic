import React, { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Bell, CheckCheck, X } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { GlassDropdown } from '../glass/LiquidGlass';

export const NotificationPanel: React.FC = () => {
  const navigate = useNavigate();
  const { notifications, markAllNotificationsRead, markNotificationRead, userProfile } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);
  const [open, setOpen] = useState(false);
  const panelRef = useRef<HTMLDivElement>(null);

  const unreadCount = notifications.filter((n) => n.unread).length;

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (panelRef.current && !panelRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, []);

  return (
    <div ref={panelRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((prev) => !prev)}
        aria-label="Notifications"
        aria-expanded={open}
        className={`relative flex h-9 w-9 items-center justify-center rounded-full transition active:scale-95 ${
          open
            ? 'glass-level-4 text-white'
            : 'glass-level-1 text-[#26332D] hover:bg-white/75'
        }`}
      >
        <Bell className="h-[17px] w-[17px]" strokeWidth={1.85} />
        {unreadCount > 0 && (
          <span className="absolute right-1.5 top-1.5 h-2 w-2 rounded-full bg-[#C2A36C] ring-2 ring-white/90" />
        )}
      </button>

      <GlassDropdown
        open={open}
        align="right"
        className="w-[330px] max-w-[calc(100vw-2rem)]"
      >
        <div className="flex items-center justify-between border-b border-[#183D32]/10 px-4 py-3">
          <div className="flex items-center gap-2">
            <span className="font-heading text-base font-semibold text-[#183D32]">
              {strings.notifications}
            </span>
            {unreadCount > 0 && (
              <span className="rounded-full bg-[#183D32] px-2 py-0.5 text-[10px] font-semibold text-[#C2A36C]">
                {unreadCount} {strings.newCount}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            {unreadCount > 0 && (
              <button
                type="button"
                onClick={markAllNotificationsRead}
                className="inline-flex items-center gap-1 text-[11px] font-medium text-[#397A5B] hover:underline"
              >
                <CheckCheck className="h-3.5 w-3.5" />
                {strings.readAll}
              </button>
            )}
            <button
              type="button"
              onClick={() => setOpen(false)}
              aria-label="Close notifications"
              className="flex h-6 w-6 items-center justify-center rounded-full bg-white/75 text-[#183D32] hover:bg-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="max-h-72 overflow-y-auto p-2.5 space-y-1.5">
          {notifications.length === 0 ? (
            <div className="rounded-2xl p-5 text-center text-xs text-[#62756B] dark:text-[#A8C2AE]">
              No notifications yet. Completed plant identifications, skin screenings, and reports will appear here.
            </div>
          ) : (
            notifications.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  markNotificationRead(item.id);
                  setOpen(false);
                  navigate(item.route);
                }}
                className={`w-full rounded-2xl p-3 text-left transition ${
                  item.unread
                    ? 'bg-white/78 dark:bg-[#123D2A]/85 hover:bg-white dark:hover:bg-[#16834A]/25'
                    : 'hover:bg-white/60 dark:hover:bg-[#123D2A]/60'
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="flex items-center gap-2 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]">
                    {item.unread && (
                      <span className="h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                    )}
                    {item.title}
                  </span>
                  <span className="text-[10px] text-[#62756B] dark:text-[#A8C2AE] shrink-0">{item.time}</span>
                </div>
                <p className="mt-1 text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
                  {item.description}
                </p>
              </button>
            ))
          )}
        </div>
      </GlassDropdown>
    </div>
  );
};
