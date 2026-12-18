import React from 'react';
import { useSearchParams } from 'react-router-dom';
import { Network } from 'lucide-react';
import { useApp } from '../context/AppContext';
import { KnowledgeGraph } from '../components/dashboard/KnowledgeGraph';
import { getLocalizedStrings } from '../utils/i18n';

export const KnowledgeGraphPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const { userProfile } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);
  const initialPlant = searchParams.get('plant') || 'tulsi';

  return (
    <div className="space-y-6 animate-fade-slide">
      <div>
        <span className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-3 py-1 text-[11px] font-semibold text-[#F7F5ED]">
          <Network className="h-3.5 w-3.5 text-[#C2A36C]" />
          {strings.graphBadge}
        </span>
        <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-medium tracking-tight text-[#183D32]">
          {strings.graphPageTitle}
        </h1>
        <p className="mt-1.5 max-w-2xl text-sm text-[#77877C]">
          {strings.graphPageDesc}
        </p>
      </div>

      <KnowledgeGraph initialPlantId={initialPlant} />
    </div>
  );
};
