import React, { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import {
  Activity,
  Bell,
  BrainCircuit,
  Camera,
  CheckCircle2,
  CircleHelp,
  Cpu,
  Database,
  Info,
  KeyRound,
  LogOut,
  RefreshCw,
  Save,
  Server,
  Settings,
  Shield,
  UserRound,
} from 'lucide-react';
import { useApp } from '../context/AppContext';
import type { UserProfile } from '../types/ayurveda';
import { getLocalizedStrings } from '../utils/i18n';

export const SettingsPage: React.FC = () => {
  const {
    userProfile,
    updateUserProfile,
    handleLogout,
    backendStatus,
    healthInfo,
    refreshBackendHealth,
  } = useApp();

  const [draft, setDraft] = useState<UserProfile>(userProfile);
  const strings = getLocalizedStrings(draft.preferences.language);

  useEffect(() => {
    setDraft((prev) => ({
      ...prev,
      preferences: {
        ...prev.preferences,
        language: userProfile.preferences.language,
        theme: userProfile.preferences.theme,
      },
    }));
  }, [userProfile.preferences.language, userProfile.preferences.theme]);
  const [isEditingProfile, setIsEditingProfile] = useState(false);
  const [saveBanner, setSaveBanner] = useState<string | null>(null);
  const [passwordForm, setPasswordForm] = useState({
    current: '',
    next: '',
    confirm: '',
  });
  const [passwordNote, setPasswordNote] = useState<string | null>(null);
  const [activeInfoModal, setActiveInfoModal] = useState<
    'about' | 'privacy' | 'terms' | 'help' | null
  >(null);

  const avatarInputRef = useRef<HTMLInputElement>(null);

  const handleSaveChanges = async () => {
    const res = await updateUserProfile(draft);
    setIsEditingProfile(false);
    setSaveBanner(
      res.syncedToBackend
        ? 'Profile and preferences saved to AUSHIQ Rust backend.'
        : 'Saved locally in browser. Backend sync endpoint PUT /api/user/profile is currently offline.'
    );
    window.setTimeout(() => setSaveBanner(null), 4000);
  };

  const handleAvatarChange = (file: File | undefined) => {
    if (!file || !file.type.startsWith('image/')) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setDraft((prev) => ({ ...prev, avatarUrl: reader.result as string }));
      }
    };
    reader.readAsDataURL(file);
  };

  const initials = draft.fullName
    .split(' ')
    .map((p) => p[0])
    .join('')
    .slice(0, 2)
    .toUpperCase();

  return (
    <div className="space-y-6 animate-fade-slide">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 px-3 py-1 text-[11px] font-semibold text-[#123D2A] dark:text-[#8BCB55]">
            <Settings className="h-3.5 w-3.5" />
            {strings.settingsBadge}
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            {strings.settingsTitle}
          </h1>
          <p className="mt-1.5 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            {strings.settingsSubtitle}
          </p>
        </div>

        <button
          type="button"
          onClick={() => void handleSaveChanges()}
          className="inline-flex items-center gap-2 rounded-full bg-[#183D32] px-6 py-3 text-xs font-medium text-white shadow-sm transition hover:bg-[#397A5B]"
        >
          <Save className="h-4 w-4 text-[#C2A36C]" />
          {strings.saveChanges}
        </button>
      </div>

      {saveBanner && (
        <div className="flex items-center gap-2 rounded-2xl bg-[#E8EFE5] px-4 py-3 text-xs font-medium text-[#183D32] animate-fade-slide">
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span>{saveBanner}</span>
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* PROFILE CARD */}
        <section className="ayur-card bg-white p-6 space-y-5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <UserRound className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                {strings.profileSection}
              </h2>
            </div>
            <button
              type="button"
              onClick={() => setIsEditingProfile((prev) => !prev)}
              className="rounded-full bg-[#F7F5ED] px-3.5 py-1.5 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
            >
              {isEditingProfile ? strings.doneEditing : strings.editProfile}
            </button>
          </div>

          <div className="flex items-center gap-4">
            <div className="relative">
              {draft.avatarUrl ? (
                <img
                  src={draft.avatarUrl}
                  alt={draft.fullName}
                  className="h-16 w-16 rounded-full object-cover border-2 border-[#E8EFE5]"
                />
              ) : (
                <div className="flex h-16 w-16 items-center justify-center rounded-full bg-gradient-to-br from-[#183D32] to-[#397A5B] text-lg font-semibold text-white">
                  {initials}
                </div>
              )}
              <button
                type="button"
                onClick={() => avatarInputRef.current?.click()}
                aria-label="Update profile picture"
                className="absolute -bottom-1 -right-1 flex h-7 w-7 items-center justify-center rounded-full bg-white text-[#183D32] shadow-md border border-[#183D32]/10 hover:bg-[#E8EFE5]"
              >
                <Camera className="h-3.5 w-3.5" />
              </button>
              <input
                ref={avatarInputRef}
                type="file"
                accept="image/*"
                className="hidden"
                onChange={(e) => handleAvatarChange(e.target.files?.[0])}
              />
            </div>

            <div>
              <div className="text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">{draft.fullName}</div>
              <div className="text-xs text-[#62756B] dark:text-[#A8C2AE]">{draft.role}</div>
            </div>
          </div>

          <div className="space-y-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.fullNameLabel}
              </label>
              <input
                type="text"
                disabled={!isEditingProfile}
                value={draft.fullName}
                onChange={(e) => setDraft({ ...draft, fullName: e.target.value })}
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-4 py-2.5 text-sm text-[#26332D] disabled:opacity-75 focus:outline-none focus:ring-2 focus:ring-[#397A5B]/25"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.emailLabel}
              </label>
              <input
                type="email"
                disabled={!isEditingProfile}
                value={draft.email}
                onChange={(e) => setDraft({ ...draft, email: e.target.value })}
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-4 py-2.5 text-sm text-[#26332D] disabled:opacity-75 focus:outline-none focus:ring-2 focus:ring-[#397A5B]/25"
              />
            </div>
          </div>
        </section>

        {/* PREFERENCES CARD */}
        <section className="ayur-card bg-white p-6 space-y-5">
          <div className="flex items-center gap-2">
            <Bell className="h-4 w-4 text-[#397A5B]" />
            <h2 className="font-heading text-lg font-semibold text-[#26332D]">
              {strings.preferencesSection}
            </h2>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.themeLabel}
              </label>
              <select
                value={draft.preferences.theme}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    preferences: {
                      ...draft.preferences,
                      theme: e.target.value as UserProfile['preferences']['theme'],
                    },
                  })
                }
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#26332D]"
              >
                <option>Soft Mint (Default)</option>
                <option>Pure Botanical White</option>
                <option>Warm Ayurvedic Beige</option>
                <option>AUSHIQ Dark (Botanical)</option>
              </select>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.interfaceLanguageLabel}
              </label>
              <select
                value={draft.preferences.language}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    preferences: {
                      ...draft.preferences,
                      language: e.target.value as UserProfile['preferences']['language'],
                    },
                  })
                }
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#26332D]"
              >
                <option>English</option>
                <option>Hindi</option>
                <option>Telugu</option>
                <option>Sanskrit &amp; English</option>
              </select>
            </div>
          </div>

          <div className="space-y-2.5">
            <label className="flex items-center justify-between rounded-2xl bg-[#F7F5ED] px-4 py-3 cursor-pointer">
              <div>
                <div className="text-xs font-semibold text-[#26332D]">{strings.notificationsPref}</div>
                <div className="text-[11px] text-[#77877C]">
                  {strings.notificationsPrefDesc}
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.preferences.notifications}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    preferences: {
                      ...draft.preferences,
                      notifications: e.target.checked,
                    },
                  })
                }
                className="h-4 w-4 accent-[#183D32]"
              />
            </label>

            <label className="flex items-center justify-between rounded-2xl bg-[#F7F5ED] px-4 py-3 cursor-pointer">
              <div>
                <div className="text-xs font-semibold text-[#26332D]">
                  {strings.compactTelemetry}
                </div>
                <div className="text-[11px] text-[#77877C]">
                  {strings.compactTelemetryDesc}
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.preferences.compactDashboard}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    preferences: {
                      ...draft.preferences,
                      compactDashboard: e.target.checked,
                    },
                  })
                }
                className="h-4 w-4 accent-[#183D32]"
              />
            </label>
          </div>
        </section>

        {/* AI PREFERENCES CARD */}
        <section className="ayur-card bg-white p-6 space-y-5">
          <div className="flex items-center gap-2">
            <BrainCircuit className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
            <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              {strings.aiPrefsSection}
            </h2>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.aiLangStyleLabel}
              </label>
              <select
                value={draft.aiPreferences.preferredLanguage}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    aiPreferences: {
                      ...draft.aiPreferences,
                      preferredLanguage: e.target
                        .value as UserProfile['aiPreferences']['preferredLanguage'],
                    },
                  })
                }
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#26332D]"
              >
                <option>English</option>
                <option>Sanskrit Terminology</option>
                <option>Simple Everyday</option>
              </select>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-[#77877C]">
                {strings.responseDetailLabel}
              </label>
              <select
                value={draft.aiPreferences.responseDetail}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    aiPreferences: {
                      ...draft.aiPreferences,
                      responseDetail: e.target
                        .value as UserProfile['aiPreferences']['responseDetail'],
                    },
                  })
                }
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#26332D]"
              >
                <option>Concise</option>
                <option>Balanced</option>
                <option>Comprehensive</option>
              </select>
            </div>
          </div>

          <div className="space-y-2.5">
            <label className="flex items-center justify-between rounded-2xl bg-[#F7F5ED] px-4 py-3 cursor-pointer">
              <span className="text-xs font-medium text-[#26332D]">
                {strings.includeRefsPref}
              </span>
              <input
                type="checkbox"
                checked={draft.aiPreferences.includeReferences}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    aiPreferences: {
                      ...draft.aiPreferences,
                      includeReferences: e.target.checked,
                    },
                  })
                }
                className="h-4 w-4 accent-[#183D32]"
              />
            </label>

            <label className="flex items-center justify-between rounded-2xl bg-[#F7F5ED] px-4 py-3 cursor-pointer">
              <span className="text-xs font-medium text-[#26332D]">
                {strings.showDisclaimersPref}
              </span>
              <input
                type="checkbox"
                checked={draft.aiPreferences.educationalDisclaimers}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    aiPreferences: {
                      ...draft.aiPreferences,
                      educationalDisclaimers: e.target.checked,
                    },
                  })
                }
                className="h-4 w-4 accent-[#183D32]"
              />
            </label>
          </div>
        </section>

        {/* SECURITY CARD */}
        <section id="security" className="ayur-card bg-white p-6 space-y-5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Shield className="h-4 w-4 text-[#397A5B]" />
              <h2 className="font-heading text-lg font-semibold text-[#26332D]">
                {strings.securitySection}
              </h2>
            </div>

            <button
              type="button"
              onClick={() => void refreshBackendHealth()}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#F8F6ED] dark:bg-[#08291D] px-3 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]"
            >
              <Server className="h-3 w-3 text-[#16834A] dark:text-[#8BCB55]" />
              <Activity className="h-3 w-3 text-[#C9A44C]" />
              <span>API: {backendStatus}</span>
            </button>
          </div>

          <div className="space-y-2.5">
            <div className="text-xs font-semibold text-[#26332D] flex items-center gap-1.5">
              <KeyRound className="h-3.5 w-3.5 text-[#397A5B]" />
              {strings.changePassword}
            </div>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
              <input
                type="password"
                placeholder="Current"
                value={passwordForm.current}
                onChange={(e) =>
                  setPasswordForm({ ...passwordForm, current: e.target.value })
                }
                className="rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3 py-2 text-xs"
              />
              <input
                type="password"
                placeholder="New password"
                value={passwordForm.next}
                onChange={(e) =>
                  setPasswordForm({ ...passwordForm, next: e.target.value })
                }
                className="rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3 py-2 text-xs"
              />
              <input
                type="password"
                placeholder="Confirm"
                value={passwordForm.confirm}
                onChange={(e) =>
                  setPasswordForm({ ...passwordForm, confirm: e.target.value })
                }
                className="rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3 py-2 text-xs"
              />
            </div>
            <button
              type="button"
              onClick={() => {
                if (!passwordForm.current || !passwordForm.next) {
                  setPasswordNote('Enter your current and new password first.');
                  return;
                }
                if (passwordForm.next !== passwordForm.confirm) {
                  setPasswordNote('New password and confirmation do not match.');
                  return;
                }
                setPasswordNote(
                  'Password rotation is not enabled in this single-user local AUSHIQ workspace.'
                );
              }}
              className="rounded-full bg-[#F7F5ED] px-4 py-1.5 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
            >
              {strings.updatePassword}
            </button>
            {passwordNote && (
              <p className="text-[11px] text-[#77877C]">{passwordNote}</p>
            )}
          </div>

          <div className="rounded-2xl bg-[#F7F5ED] p-3.5 flex items-center justify-between">
            <div>
              <div className="text-xs font-semibold text-[#26332D]">{strings.activeSession}</div>
              <div className="text-[11px] text-[#77877C]">
                Web Browser · AUSHIQ Client
              </div>
            </div>
            <button
              type="button"
              onClick={() => void handleLogout()}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#F7F5ED] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#183D32] hover:text-white transition"
            >
              <LogOut className="h-3.5 w-3.5" />
              {strings.logoutBtn}
            </button>
          </div>
        </section>
      </div>

      {/* SYSTEM & MODELS (Hidden off main workspace, preserved for inspection & demos) */}
      <section id="system-models" className="ayur-card bg-white p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Cpu className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
            <div>
              <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                System &amp; Models
              </h2>
              <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                Backend connectivity, vision models, retrieval index, and dataset status.
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => void refreshBackendHealth()}
            className="inline-flex items-center gap-1.5 rounded-[10px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/25 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-1.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50"
          >
            <RefreshCw className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
            Refresh Status
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          <div className="rounded-[10px] glass-level-1 p-3.5 space-y-1">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">
              <Server className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
              Backend API
            </div>
            <div className="text-sm font-semibold capitalize text-[#0B3B2B] dark:text-[#F8F6ED]">
              {backendStatus}
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
              Proxy: /api → 127.0.0.1:8000
            </div>
          </div>

          <div className="rounded-[10px] glass-level-1 p-3.5 space-y-1">
            <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">
              Plant Vision Model
            </div>
            <div className="text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              BioCLIP 2.5
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
              {healthInfo?.datasets_ready?.plant_species ?? 391} species · 1,357 zero-shot index
            </div>
          </div>

          <div className="rounded-[10px] glass-level-1 p-3.5 space-y-1">
            <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">
              Skin Vision Model
            </div>
            <div className="text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              DenseNet201 (ONNX)
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
              {healthInfo?.datasets_ready?.skin_conditions ?? 12} skin classes · A4/A6 pipeline
            </div>
          </div>

          <div className="rounded-[10px] glass-level-1 p-3.5 space-y-1">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">
              <Database className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
              Language &amp; RAG
            </div>
            <div className="text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              {healthInfo?.models_ready?.gemini_configured ? 'Gemini + Hybrid RAG' : 'Local Datasets + RAG'}
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
              A1–A6 orchestrator · SQLite KB
            </div>
          </div>
        </div>
      </section>

      {/* ADDITIONAL INFORMATION */}
      <section className="ayur-card bg-white p-6">
        <div className="flex items-center gap-2 mb-4">
          <Info className="h-4 w-4 text-[#397A5B]" />
          <h2 className="font-heading text-lg font-semibold text-[#26332D]">
            {strings.additionalInfoSection}
          </h2>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
          {[
            { key: 'about' as const, label: 'About AUSHIQ' },
            { key: 'privacy' as const, label: 'Privacy Policy' },
            { key: 'terms' as const, label: 'Terms & Conditions' },
            { key: 'help' as const, label: 'Help & Support' },
          ].map((item) => (
            <button
              key={item.key}
              type="button"
              onClick={() =>
                setActiveInfoModal(activeInfoModal === item.key ? null : item.key)
              }
              className={`rounded-2xl p-4 text-left text-xs font-semibold transition ${
                activeInfoModal === item.key
                  ? 'bg-[#E9F4EC] dark:bg-[#16834A]/35 text-[#0B3B2B] dark:text-white'
                  : 'bg-[#F7F5ED] dark:bg-[#08291D]/80 text-[#123D2A] dark:text-[#F8F6ED] hover:bg-[#E9F4EC]/70 dark:hover:bg-[#16834A]/25'
              }`}
            >
              <CircleHelp className="mb-2 h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              {item.label}
            </button>
          ))}
        </div>

        <AnimatePresence mode="wait">
          {activeInfoModal && (
            <motion.div
              key={activeInfoModal}
              initial={{ opacity: 0, y: -6, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -4, scale: 0.98 }}
              transition={{ type: 'spring', stiffness: 420, damping: 20 }}
              className="mt-4 rounded-2xl bg-[#F7F5ED] p-4 text-xs leading-relaxed text-[#26332D]"
            >
              {activeInfoModal === 'about' && (
                <div className="flex flex-col sm:flex-row items-center gap-4">
                  <img
                    src="/aushiq-logo-full.png"
                    alt="AUSHIQ"
                    className="h-24 w-auto shrink-0 object-contain"
                  />
                  <div>
                    <p className="font-semibold text-[#0B3B2B]">AUSHIQ — Ayurvedic Herbarium</p>
                    <p className="mt-1">
                      Botanical plant lookup, skin pattern notes, and classical Ayurvedic reference
                      monographs (Charaka Samhita, Bhavaprakasha Nighantu) backed by verified
                      literature.
                    </p>
                  </div>
                </div>
              )}
              {activeInfoModal === 'privacy' &&
                'Uploaded plant photos and wellness queries are sent strictly to your configured backend API. Preferences and saved plants are stored locally in your browser when offline.'}
              {activeInfoModal === 'terms' &&
                'All plant monographs, symptom insights, and AI analyses are provided strictly for educational and research purposes and do not constitute medical diagnosis or clinical advice.'}
              {activeInfoModal === 'help' &&
                'Configure VITE_API_BASE_URL (default /api proxied to http://127.0.0.1:8000) to connect your AUSHIQ Rust Axum + ONNX + Gemini backend services.'}
            </motion.div>
          )}
        </AnimatePresence>
      </section>
    </div>
  );
};
