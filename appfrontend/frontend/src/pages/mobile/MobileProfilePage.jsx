import { useEffect, useState } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import {
  ArrowUpRight,
  Bookmark,
  FileText,
  Globe,
  HelpCircle,
  Lock,
  Monitor,
  Printer,
  Share2,
  ShieldCheck,
  UserCheck,
} from 'lucide-react';
import { fetchHistory, fetchPlants } from '../../services/api';
import { useMobileApp } from '../../context/MobileAppContext';
import { GlassBottomSheet, GlassButton, GlassCard, GlassTab } from '../../components/mobile/glass';

export default function MobileProfilePage({ basePath = '/m' }) {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const initialTab = searchParams.get('tab') === 'reports' ? 'reports' : 'plants';

  const { t, prefs, updatePrefs, reports, showToast } = useMobileApp();
  const [tab, setTab] = useState(initialTab);
  const [plants, setPlants] = useState([]);
  const [serverHistory, setServerHistory] = useState([]);
  const [editOpen, setEditOpen] = useState(false);
  const [previewReport, setPreviewReport] = useState(null);
  const [infoModal, setInfoModal] = useState('');
  const [growthSplit, setGrowthSplit] = useState(50);

  const [nameDraft, setNameDraft] = useState(prefs.userName);
  const [emailDraft, setEmailDraft] = useState(prefs.userEmail);

  useEffect(() => {
    fetchPlants().then((res) => setPlants(res.plants || [])).catch(() => {});
    fetchHistory().then((res) => setServerHistory(res.records || [])).catch(() => {});
  }, []);

  const myPlantsList = plants.filter(
    (p) => prefs.savedPlants.includes(p.plantId) || prefs.favorites.includes(p.plantId)
  );

  const allReports = [
    ...reports,
    ...serverHistory.map((h, i) => ({
      id: h._id || `db-${i}`,
      analysisType: h.analysisType,
      isMock: Boolean(h.isMock),
      timestamp: h.createdAt || new Date().toISOString(),
      summary: h.inputSummary?.symptomTextPreview || `${h.analysisType} report`,
      payload: h,
    })),
  ];

  const handleShare = async (report) => {
    const shareText = `AyurVeda AI Report (${report.analysisType}): ${report.summary}`;
    if (navigator.share) {
      try {
        await navigator.share({ title: 'AyurVeda AI Report', text: shareText });
        return;
      } catch {
        // cancelled
      }
    }
    try {
      await navigator.clipboard.writeText(shareText);
      showToast('Report summary copied');
    } catch {
      showToast('Share unavailable');
    }
  };

  return (
    <div className="space-y-5">
      {/* User Profile Card */}
      <GlassCard level={2} className="p-5">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-3.5">
            <span className="flex h-14 w-14 items-center justify-center rounded-full border border-[#B5F43B]/60 bg-[#183D28] font-editorial text-lg font-bold text-[#B5F43B] shadow-sm">
              {(prefs.userName || 'E').slice(0, 2).toUpperCase()}
            </span>
            <div>
              <h1 className="font-editorial text-xl font-bold text-[#F5F2DF]">{prefs.userName}</h1>
              <p className="text-xs text-botanical-muted">{prefs.userEmail}</p>
            </div>
          </div>

          <GlassButton variant="pill-white" onClick={() => setEditOpen(true)} className="px-4 py-2 text-xs">
            <UserCheck className="h-4 w-4" aria-hidden="true" />
            Edit
          </GlassButton>
        </div>
        <p className="mt-3 text-[11px] text-botanical-muted">{t.profile.localAuthNote}</p>
      </GlassCard>

      <GlassTab
        activeId={tab}
        onChange={setTab}
        layoutId="dark-profile-tab-pill"
        items={[
          { id: 'plants', label: `${t.profile.tabPlants} (${myPlantsList.length})`, icon: <Bookmark className="h-3.5 w-3.5" /> },
          { id: 'reports', label: `${t.profile.tabReports} (${allReports.length})`, icon: <FileText className="h-3.5 w-3.5" /> },
          { id: 'settings', label: t.profile.tabSettings, icon: <Globe className="h-3.5 w-3.5" /> },
        ]}
      />

      {tab === 'plants' && (
        <div className="space-y-3">
          <h2 className="font-editorial text-lg font-bold text-[#F5F2DF]">
            {t.profile.savedPlants}
          </h2>
          {myPlantsList.length === 0 ? (
            <GlassCard level={2} className="p-4 text-xs text-botanical-muted">
              No saved plants yet. Tap the heart or Save icon on any plant in Explore.
            </GlassCard>
          ) : (
            <div className="space-y-2.5">
              {myPlantsList.map((p) => (
                <GlassCard
                  key={p.plantId}
                  level={2}
                  interactive
                  onClick={() => navigate(`${basePath}/plant/${encodeURIComponent(p.plantId)}`)}
                  className="flex cursor-pointer items-center gap-3 p-3.5"
                >
                  <img
                    src={`/images/species/${p.plantId}.jpg`}
                    alt={p.commonName}
                    className="h-12 w-12 shrink-0 rounded-2xl object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-editorial text-sm font-bold text-[#F5F2DF]">
                      {p.commonName}
                    </p>
                    <p className="truncate text-xs italic text-[#DCE9C5]">
                      {p.scientificName} • {p.botanicalFamily}
                    </p>
                  </div>
                  <span className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[#B5F43B]/20 text-[#B5F43B]">
                    <ArrowUpRight className="h-4 w-4" aria-hidden="true" />
                  </span>
                </GlassCard>
              ))}
            </div>
          )}

          {/* Care Milestones & Interactive Before/After Growth Slider */}
          <GlassCard level={2} className="space-y-3 p-4">
            <div className="flex items-center justify-between">
              <h3 className="font-editorial text-base font-bold text-[#F5F2DF]">
                Care Milestones
              </h3>
              <span className="rounded-full bg-[#F5C94E]/20 px-2.5 py-0.5 text-[11px] font-bold text-[#F5C94E]">
                {prefs.careStreak || 1}-Day Streak
              </span>
            </div>
            <div className="grid grid-cols-3 gap-2 text-center text-[11px]">
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#B5F43B]">Botanist</p>
                <p className="text-[#DCE9C5]">{myPlantsList.length} Saved</p>
              </div>
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#70C9F5]">Guardian</p>
                <p className="text-[#DCE9C5]">{allReports.length} Scans</p>
              </div>
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#F5C94E]">Nurturer</p>
                <p className="text-[#DCE9C5]">
                  {(prefs.careSchedule || []).filter((c) => c.doneToday).length} Done
                </p>
              </div>
            </div>
          </GlassCard>

          <GlassCard level={2} className="space-y-3 p-4">
            <div className="flex items-center justify-between">
              <h3 className="font-editorial text-base font-bold text-[#F5F2DF]">
                Growth Comparison Slider
              </h3>
              <span className="text-[11px] text-[#DCE9C5]">Tulsi Stage ({growthSplit}%)</span>
            </div>
            <div className="relative h-44 overflow-hidden rounded-2xl border border-white/15">
              <img
                src="/images/hero/tulsi-pot.jpg"
                alt="Mature Tulsi"
                className="h-full w-full object-cover"
              />
              <div
                className="absolute inset-y-0 left-0 overflow-hidden"
                style={{ width: `${growthSplit}%` }}
              >
                <img
                  src="/images/species/P001.jpg"
                  alt="Seedling Leaf Stage"
                  className="h-44 w-full max-w-none object-cover"
                />
              </div>
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 w-0.5 bg-[#B5F43B] shadow-[0_0_12px_#B5F43B]"
                style={{ left: `${growthSplit}%` }}
              />
            </div>
            <input
              type="range"
              min={10}
              max={90}
              value={growthSplit}
              aria-label="Compare seedling vs mature Tulsi growth"
              onChange={(e) => setGrowthSplit(Number(e.target.value))}
              className="w-full accent-[#B5F43B]"
            />
          </GlassCard>
        </div>
      )}

      {tab === 'reports' && (
        <div className="space-y-3">
          <h2 className="font-editorial text-lg font-bold text-[#F5F2DF]">
            {t.profile.recentReports}
          </h2>
          {allReports.length === 0 ? (
            <GlassCard level={2} className="p-4 text-xs text-botanical-muted">
              No analysis reports yet. Run a plant, symptom, or AI scan to generate your report timeline.
            </GlassCard>
          ) : (
            <div className="space-y-3">
              {allReports.map((rep) => (
                <GlassCard key={rep.id} level={2} className="space-y-3 p-4">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <span className="text-[10px] font-bold uppercase tracking-wider text-[#B5F43B]">
                        {rep.analysisType} • {new Date(rep.timestamp).toLocaleString()}
                      </span>
                      <p className="mt-1 font-semibold text-[#F5F2DF]">{rep.summary}</p>
                    </div>
                    <span
                      className={`shrink-0 rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
                        rep.isMock
                          ? 'border border-[#F5C94E]/45 bg-[#F5C94E]/15 text-[#F5C94E]'
                          : 'bg-[#B5F43B]/20 text-[#B5F43B]'
                      }`}
                    >
                      {rep.isMock ? 'Mock ML' : 'Trained ML'}
                    </span>
                  </div>

                  <div className="flex flex-wrap gap-2">
                    <GlassButton variant="glass" onClick={() => setPreviewReport(rep)} className="px-3.5 py-1.5 text-xs">
                      Preview
                    </GlassButton>
                    <GlassButton variant="glass" onClick={() => window.print()} className="px-3.5 py-1.5 text-xs">
                      <Printer className="h-3.5 w-3.5" aria-hidden="true" />
                      {t.profile.exportPdf}
                    </GlassButton>
                    <GlassButton variant="glass" onClick={() => handleShare(rep)} className="px-3.5 py-1.5 text-xs">
                      <Share2 className="h-3.5 w-3.5" aria-hidden="true" />
                      {t.profile.share}
                    </GlassButton>
                  </div>
                </GlassCard>
              ))}
            </div>
          )}

          {/* Care Milestones & Interactive Before/After Growth Slider */}
          <GlassCard level={2} className="space-y-3 p-4">
            <div className="flex items-center justify-between">
              <h3 className="font-editorial text-base font-bold text-[#F5F2DF]">
                Care Milestones
              </h3>
              <span className="rounded-full bg-[#F5C94E]/20 px-2.5 py-0.5 text-[11px] font-bold text-[#F5C94E]">
                {prefs.careStreak || 1}-Day Streak
              </span>
            </div>
            <div className="grid grid-cols-3 gap-2 text-center text-[11px]">
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#B5F43B]">Botanist</p>
                <p className="text-[#DCE9C5]">{myPlantsList.length} Saved</p>
              </div>
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#70C9F5]">Guardian</p>
                <p className="text-[#DCE9C5]">{allReports.length} Scans</p>
              </div>
              <div className="glass-level-1 rounded-2xl p-2.5">
                <p className="font-bold text-[#F5C94E]">Nurturer</p>
                <p className="text-[#DCE9C5]">
                  {(prefs.careSchedule || []).filter((c) => c.doneToday).length} Done
                </p>
              </div>
            </div>
          </GlassCard>

          <GlassCard level={2} className="space-y-3 p-4">
            <div className="flex items-center justify-between">
              <h3 className="font-editorial text-base font-bold text-[#F5F2DF]">
                Growth Comparison Slider
              </h3>
              <span className="text-[11px] text-[#DCE9C5]">Tulsi Stage ({growthSplit}%)</span>
            </div>
            <div className="relative h-44 overflow-hidden rounded-2xl border border-white/15">
              <img
                src="/images/hero/tulsi-pot.jpg"
                alt="Mature Tulsi"
                className="h-full w-full object-cover"
              />
              <div
                className="absolute inset-y-0 left-0 overflow-hidden"
                style={{ width: `${growthSplit}%` }}
              >
                <img
                  src="/images/species/P001.jpg"
                  alt="Seedling Leaf Stage"
                  className="h-44 w-full max-w-none object-cover"
                />
              </div>
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-0 w-0.5 bg-[#B5F43B] shadow-[0_0_12px_#B5F43B]"
                style={{ left: `${growthSplit}%` }}
              />
            </div>
            <input
              type="range"
              min={10}
              max={90}
              value={growthSplit}
              aria-label="Compare seedling vs mature Tulsi growth"
              onChange={(e) => setGrowthSplit(Number(e.target.value))}
              className="w-full accent-[#B5F43B]"
            />
          </GlassCard>
        </div>
      )}

      {tab === 'settings' && (
        <div className="space-y-3.5">
          {/* Multilingual Switcher */}
          <GlassCard level={2} className="space-y-3 p-4">
            <h2 className="text-sm font-bold text-[#F5F2DF]">{t.profile.languageTitle}</h2>
            <div className="grid grid-cols-3 gap-2">
              {[
                { id: 'en', label: 'English' },
                { id: 'te', label: 'తెలుగు' },
                { id: 'hi', label: 'हिन्दी' },
              ].map((lng) => {
                const active = prefs.language === lng.id;
                return (
                  <button
                    key={lng.id}
                    type="button"
                    onClick={() => updatePrefs({ language: lng.id })}
                    className={`min-h-[44px] rounded-full text-xs font-bold transition ${
                      active
                        ? 'bg-gradient-to-r from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-[0_4px_14px_rgba(181,244,59,0.4)]'
                        : 'glass-level-1 text-[#F5F2DF]'
                    }`}
                  >
                    {lng.label}
                  </button>
                );
              })}
            </div>
          </GlassCard>

          <GlassCard level={2} className="space-y-3 p-4 text-sm">
            <label className="flex min-h-[44px] cursor-pointer items-center justify-between">
              <span className="font-semibold text-[#F5F2DF]">{t.profile.notifications}</span>
              <input
                type="checkbox"
                checked={prefs.notificationsEnabled}
                onChange={(e) => updatePrefs({ notificationsEnabled: e.target.checked })}
                className="h-5 w-5 accent-[#B5F43B]"
              />
            </label>

            <label className="flex min-h-[44px] cursor-pointer items-center justify-between">
              <span className="font-semibold text-[#F5F2DF]">{t.profile.appearance}</span>
              <input
                type="checkbox"
                checked={prefs.glassBlurStrong}
                onChange={(e) => updatePrefs({ glassBlurStrong: e.target.checked })}
                className="h-5 w-5 accent-[#B5F43B]"
              />
            </label>
          </GlassCard>

          <GlassButton
            variant="glass"
            onClick={() => {
              updatePrefs({ hasSeenWelcome: false });
              navigate(`${basePath}`);
            }}
            className="w-full"
          >
            Replay Welcome Onboarding
          </GlassButton>

          <div className="grid grid-cols-3 gap-2">
            <GlassButton variant="glass" onClick={() => setInfoModal('privacy')} className="px-2 text-xs">
              <ShieldCheck className="h-4 w-4" aria-hidden="true" />
              Privacy
            </GlassButton>
            <GlassButton variant="glass" onClick={() => setInfoModal('security')} className="px-2 text-xs">
              <Lock className="h-4 w-4" aria-hidden="true" />
              Security
            </GlassButton>
            <GlassButton variant="glass" onClick={() => setInfoModal('help')} className="px-2 text-xs">
              <HelpCircle className="h-4 w-4" aria-hidden="true" />
              Help
            </GlassButton>
          </div>

          <Link
            to="/dashboard?view=desktop"
            className="glass-level-1 flex min-h-[48px] items-center justify-center gap-2 rounded-full text-sm font-semibold text-botanical-ivory hover:bg-white/15"
          >
            <Monitor className="h-4 w-4" aria-hidden="true" />
            {t.profile.desktopSwitch}
          </Link>
        </div>
      )}

      {/* Edit Local Profile Sheet */}
      <GlassBottomSheet
        open={editOpen}
        onClose={() => setEditOpen(false)}
        title={t.profile.editProfile}
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            updatePrefs({ userName: nameDraft.trim() || 'Explorer', userEmail: emailDraft.trim() });
            setEditOpen(false);
            showToast('Profile updated');
          }}
          className="space-y-4"
        >
          <div>
            <label htmlFor="prof-name" className="block text-xs font-semibold text-botanical-sage">
              Display Name
            </label>
            <input
              id="prof-name"
              value={nameDraft}
              onChange={(e) => setNameDraft(e.target.value)}
              className="glass-level-1 mt-1 min-h-[44px] w-full rounded-2xl px-3.5 text-sm text-[#F5F2DF]"
            />
          </div>
          <div>
            <label htmlFor="prof-email" className="block text-xs font-semibold text-botanical-sage">
              Email
            </label>
            <input
              id="prof-email"
              type="email"
              value={emailDraft}
              onChange={(e) => setEmailDraft(e.target.value)}
              className="glass-level-1 mt-1 min-h-[44px] w-full rounded-2xl px-3.5 text-sm text-[#F5F2DF]"
            />
          </div>
          <GlassButton type="submit" variant="pill-white" className="w-full">
            Save Local Profile
          </GlassButton>
        </form>
      </GlassBottomSheet>

      {/* Report Preview Sheet */}
      <GlassBottomSheet
        open={Boolean(previewReport)}
        onClose={() => setPreviewReport(null)}
        title="Analysis Report Preview"
      >
        {previewReport && (
          <pre className="max-h-80 overflow-auto rounded-2xl bg-black/45 p-3 text-[11px] text-botanical-lime">
            {JSON.stringify(previewReport.payload, null, 2)}
          </pre>
        )}
      </GlassBottomSheet>

      {/* Privacy / Security / Help Sheet */}
      <GlassBottomSheet
        open={Boolean(infoModal)}
        onClose={() => setInfoModal('')}
        title={
          infoModal === 'privacy'
            ? t.profile.privacy
            : infoModal === 'security'
              ? 'Security & Local Storage'
              : t.profile.help
        }
      >
        {infoModal === 'privacy' ? (
          <p className="text-xs leading-relaxed text-botanical-ivory/90">
            AyurVeda AI is an educational botanical &amp; symptom research platform. It does not
            provide medical diagnoses, prescriptions, or personalized dosages. Profile preferences
            and saved plants are stored locally on your device.
          </p>
        ) : infoModal === 'security' ? (
          <p className="text-xs leading-relaxed text-botanical-ivory/90">
            Uploaded leaf and skin photographs are processed transiently in memory by the Express +
            FastAPI pipeline and are not shared externally.
          </p>
        ) : (
          <p className="text-xs leading-relaxed text-botanical-ivory/90">
            Use Identify to scan leaves, screen skin photos, or select symptom chips. Use AI to ask
            questions in English, Telugu, or Hindi, and Explore to compare 40 botanical species.
          </p>
        )}
      </GlassBottomSheet>
    </div>
  );
}
