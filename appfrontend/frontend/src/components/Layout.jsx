import { useState } from 'react';
import { NavLink, Link } from 'react-router-dom';
import { Menu, X } from 'lucide-react';
import { LeafBadgeIcon } from './BotanicalIllustration';
import { useAnalysis } from '../context/AnalysisContext';

const PRIMARY_NAV = [
  { to: '/', label: 'Home' },
  { to: '/dashboard', label: 'AI Dashboard' },
  { to: '/plant-identification', label: 'Plant ID' },
  { to: '/symptom-analysis', label: 'Symptoms' },
  { to: '/skin-analysis', label: 'Skin' },
  { to: '/multimodal', label: 'Multimodal' },
  { to: '/knowledge-base', label: 'Knowledge Base' },
  { to: '/explainable-ai', label: 'Explainable AI' },
  { to: '/agents', label: 'AI Agents' },
  { to: '/about', label: 'About' },
];

export default function Layout({ children }) {
  const [mobileOpen, setMobileOpen] = useState(false);
  const { systemHealth } = useAnalysis();

  const apiOnline = systemHealth?.status === 'ok';
  const mlOnline = systemHealth?.mlService?.reachable;
  const mlModels = systemHealth?.mlService?.models;
  const allMlTrained =
    mlOnline &&
    mlModels &&
    mlModels.plant_classification?.is_mock === false &&
    mlModels.skin_condition_classification?.is_mock === false &&
    mlModels.symptom_text_classification?.is_mock === false;

  return (
    <div className="flex min-h-dvh flex-col bg-cream-100 text-forest-950">
      <a href="#main-content" className="skip-link">
        Skip to main content
      </a>

      <header className="sticky top-0 z-40 border-b border-forest-200/80 bg-white/95 backdrop-blur">
        <div className="mx-auto flex max-w-7xl items-center justify-between gap-4 px-4 py-3 sm:px-6">
          <Link
            to="/"
            className="flex items-center gap-2.5 rounded-xl py-1 pr-2 text-forest-900"
          >
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-forest-800 text-forest-100">
              <LeafBadgeIcon className="h-6 w-6" />
            </span>
            <div>
              <span className="font-display text-xl font-bold tracking-tight text-forest-950">
                AURVEDHA
              </span>
              <span className="block text-[11px] font-medium uppercase tracking-wider text-forest-700">
                Multi-Agent Ayurveda AI
              </span>
            </div>
          </Link>

          <nav aria-label="Primary" className="hidden xl:block">
            <ul className="flex items-center gap-1">
              {PRIMARY_NAV.map((item) => (
                <li key={item.to}>
                  <NavLink
                    to={item.to}
                    end={item.to === '/'}
                    className={({ isActive }) =>
                      `inline-flex min-h-[40px] items-center rounded-lg px-2.5 py-1.5 text-sm font-medium transition ${
                        isActive
                          ? 'bg-forest-800 text-white underline decoration-forest-200 underline-offset-4'
                          : 'text-forest-900 hover:bg-forest-50'
                      }`
                    }
                  >
                    {item.label}
                  </NavLink>
                </li>
              ))}
            </ul>
          </nav>

          <div className="flex items-center gap-2">
            <Link
              to="/m"
              className="hidden min-h-[38px] items-center rounded-full border border-forest-200 bg-mint-soft px-3 text-xs font-semibold text-forest-900 hover:bg-forest-100 sm:inline-flex"
            >
              Mobile Edition
            </Link>
            <div className="hidden items-center gap-2 rounded-full border border-forest-200 bg-cream-50 px-3 py-1 text-xs font-medium text-forest-900 sm:flex">
              <span
                className={`h-2 w-2 rounded-full ${apiOnline ? 'bg-emerald-600' : 'bg-amber-500'}`}
                aria-hidden="true"
              />
              <span>API: {apiOnline ? 'Online' : 'Offline'}</span>
              <span className="text-forest-300" aria-hidden="true">|</span>
              <span>ML: {mlOnline ? (allMlTrained ? 'Trained' : 'FastAPI Mock') : 'Offline'}</span>
            </div>

            <button
              type="button"
              onClick={() => setMobileOpen((prev) => !prev)}
              aria-expanded={mobileOpen}
              aria-controls="mobile-nav-panel"
              aria-label={mobileOpen ? 'Close navigation menu' : 'Open navigation menu'}
              className="inline-flex min-h-[48px] min-w-[48px] items-center justify-center rounded-xl border border-forest-200 bg-white text-forest-900 xl:hidden"
            >
              {mobileOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
            </button>
          </div>
        </div>

        {mobileOpen && (
          <nav
            id="mobile-nav-panel"
            aria-label="Mobile navigation"
            className="border-t border-forest-100 bg-white px-4 py-3 xl:hidden"
          >
            <ul className="grid gap-1 sm:grid-cols-2">
              {PRIMARY_NAV.map((item) => (
                <li key={item.to}>
                  <NavLink
                    to={item.to}
                    end={item.to === '/'}
                    onClick={() => setMobileOpen(false)}
                    className={({ isActive }) =>
                      `flex min-h-[48px] items-center rounded-xl px-4 text-sm font-medium ${
                        isActive
                          ? 'bg-forest-800 text-white'
                          : 'text-forest-900 hover:bg-forest-50'
                      }`
                    }
                  >
                    {item.label}
                  </NavLink>
                </li>
              ))}
            </ul>
          </nav>
        )}
      </header>

      <main id="main-content" tabIndex={-1} className="mx-auto w-full max-w-7xl flex-1 px-4 py-8 sm:px-6">
        {children}
      </main>

      <footer className="border-t border-forest-200 bg-white">
        <div className="mx-auto flex max-w-7xl flex-col gap-4 px-4 py-6 text-sm text-forest-800 sm:flex-row sm:items-center sm:justify-between sm:px-6">
          <div>
            <p className="font-semibold text-forest-950">
              AURVEDHA — Multi-Agent AI Ayurvedic Plant Identification &amp; Recommendation Platform
            </p>
            <p className="text-xs text-forest-700">
              Phase 1 Academic &amp; Research Foundation • Educational reference only; not for medical diagnosis or treatment.
            </p>
          </div>
          <div className="flex flex-wrap gap-4 text-xs font-medium">
            <Link to="/about" className="hover:underline">Project Scope</Link>
            <Link to="/knowledge-base" className="hover:underline">Knowledge Base</Link>
            <Link to="/agents" className="hover:underline">6-Agent Architecture</Link>
          </div>
        </div>
      </footer>
    </div>
  );
}
