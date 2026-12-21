import React from 'react';
import { Outlet, useLocation } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import { LogIn } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { pageTransitionVariants } from '../../utils/motionVariants';
import { FloatingChatbot } from '../chat/FloatingChatbot';
import { GlassSidebar } from './GlassSidebar';
import { MorphingHeader } from './MorphingHeader';

export const AppLayout: React.FC = () => {
  const location = useLocation();
  const { isAuthenticated, logoutMessage, signInDemoSession, userProfile, colorMode } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  if (!isAuthenticated) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        <div className="w-full max-w-md rounded-[28px] glass-level-3 p-8 text-center animate-morph-pop">
          <img
            src={colorMode === 'dark' ? '/aushiq-logo-full-light.png' : '/aushiq-logo-full.png'}
            alt="AUSHIQ — Nature Meets Intelligence"
            className="mx-auto h-36 w-auto object-contain"
          />
          <h1 className="mt-4 font-heading text-2xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
            {strings.signedOutTitle}
          </h1>
          <p className="mt-2 text-sm leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
            {logoutMessage || 'You have securely signed out of AUSHIQ.'}
          </p>
          <button
            type="button"
            onClick={signInDemoSession}
            className="mt-6 inline-flex w-full items-center justify-center gap-2 rounded-full glass-level-4 px-6 py-3 text-sm font-medium text-white"
          >
            <LogIn className="h-4 w-4 text-[#C9A44C]" />
            {strings.returnToWorkspace}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="relative min-h-screen w-full flex flex-col">
      {/* Cached GPU-composited Atmospheric Botanical Depth Layer (zero scroll repaint) */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 z-0 transform-gpu overflow-hidden transition-opacity duration-300"
        style={{
          backgroundImage:
            colorMode === 'dark'
              ? 'radial-gradient(at 10% 8%, rgba(22, 131, 74, 0.18) 0px, transparent 52%), radial-gradient(at 88% 12%, rgba(201, 164, 76, 0.12) 0px, transparent 46%), radial-gradient(at 50% 90%, rgba(11, 59, 43, 0.9) 0px, transparent 60%)'
              : 'radial-gradient(at 8% 6%, rgba(233, 244, 236, 0.92) 0px, transparent 52%), radial-gradient(at 88% 10%, rgba(139, 203, 85, 0.14) 0px, transparent 46%), radial-gradient(at 78% 85%, rgba(248, 246, 237, 0.98) 0px, transparent 56%), radial-gradient(at 18% 82%, rgba(201, 164, 76, 0.10) 0px, transparent 48%)',
        }}
      >
        <div className="absolute -top-28 left-[12%] h-[420px] w-[420px] rounded-full bg-[#E8F5EB]/80 dark:bg-[#16834A]/12 blur-3xl" />
        <div className="absolute top-[32%] right-[8%] h-[360px] w-[360px] rounded-full bg-[#A8BBA3]/22 dark:bg-[#C9A44C]/8 blur-3xl" />
        <div className="absolute -bottom-28 left-[28%] h-[440px] w-[440px] rounded-full bg-[#F7F5ED]/85 dark:bg-[#123D2A]/40 blur-3xl" />
      </div>

      {/* Top Navigation Bar */}
      <MorphingHeader />

      {/* Main Three-Part Desktop Workspace (Sidebar + Active Page Content) */}
      <div className="relative z-10 mx-auto flex w-full max-w-[1680px] flex-1 px-3 sm:px-6 pb-24 md:pb-8 pt-2 gap-4 lg:gap-6 items-start">
        <GlassSidebar />
        <main className="min-w-0 flex-1">
          <AnimatePresence mode="wait">
            <motion.div
              key={location.pathname}
              variants={pageTransitionVariants}
              initial="initial"
              animate="animate"
              exit="exit"
            >
              <Outlet />
            </motion.div>
          </AnimatePresence>
        </main>
      </div>

      <FloatingChatbot />
    </div>
  );
};
