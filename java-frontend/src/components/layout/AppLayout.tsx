import React from 'react';
import { Outlet, useLocation } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import { LogIn } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { pageTransitionVariants } from '../../utils/motionVariants';
import { GlassSidebar } from './GlassSidebar';
import { MorphingHeader } from './MorphingHeader';

export const AppLayout: React.FC = () => {
  const location = useLocation();
  const { isAuthenticated, logoutMessage, signInDemoSession, userProfile, colorMode } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  if (!isAuthenticated) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        <div className="w-full max-w-md rounded-[12px] glass-level-3 p-8 text-center animate-morph-pop">
          <img
            src={colorMode === 'dark' ? '/aushiq-logo-full-light.png' : '/aushiq-logo-full.png'}
            alt="AUSHIQ"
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
      {/* Calm Herbarium Background Surface */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 z-0 transition-colors duration-300"
        style={{
          backgroundColor: colorMode === 'dark' ? '#08291D' : '#F4F5EF',
        }}
      />

      {/* Top Navigation Bar */}
      <MorphingHeader />

      {/* Main Three-Part Desktop Workspace (Sidebar + Active Page Content) */}
      <div className="relative z-10 mx-auto flex w-full max-w-[1680px] flex-1 px-3 sm:px-6 pb-24 md:pb-8 pt-2 gap-4 lg:gap-6 items-start">
        <GlassSidebar />
        <main className="relative z-0 min-w-0 flex-1">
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
    </div>
  );
};
