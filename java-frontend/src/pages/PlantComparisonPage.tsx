import React, { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { GitCompareArrows } from 'lucide-react';
import { useApp } from '../context/AppContext';
import { PlantComparison } from '../components/dashboard/PlantComparison';
import { getLocalizedStrings } from '../utils/i18n';

const PRESET_PAIRS = [
  { label: 'Tulsi vs. Neem', left: 'tulsi', right: 'neem' },
  { label: 'Ashwagandha vs. Brahmi', left: 'ashwagandha', right: 'brahmi' },
  { label: 'Turmeric vs. Ginger', left: 'turmeric', right: 'ginger' },
  { label: 'Amla vs. Giloy', left: 'amla', right: 'giloy' },
];

export const PlantComparisonPage: React.FC = () => {
  const [searchParams, setSearchParams] = useSearchParams();
  const { userProfile } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);
  const [leftId, setLeftId] = useState(searchParams.get('left') || 'tulsi');
  const [rightId, setRightId] = useState(searchParams.get('right') || 'neem');

  useEffect(() => {
    const l = searchParams.get('left');
    const r = searchParams.get('right');
    if (l) setLeftId(l);
    if (r) setRightId(r);
  }, [searchParams]);

  const updatePair = (nextLeft: string, nextRight: string) => {
    setLeftId(nextLeft);
    setRightId(nextRight);
    setSearchParams({ left: nextLeft, right: nextRight });
  };

  return (
    <div className="space-y-6 animate-fade-slide">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-3 py-1 text-[11px] font-semibold text-[#F7F5ED]">
            <GitCompareArrows className="h-3.5 w-3.5 text-[#C2A36C]" />
            {strings.compareBadge}
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-medium tracking-tight text-[#183D32]">
            {strings.comparePageTitle}
          </h1>
          <p className="mt-1.5 text-sm text-[#77877C]">
            {strings.comparePageDesc}
          </p>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {PRESET_PAIRS.map((pair) => (
            <button
              key={pair.label}
              type="button"
              onClick={() => updatePair(pair.left, pair.right)}
              className="rounded-full border border-[#183D32]/12 bg-white px-3 py-1.5 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
            >
              {pair.label}
            </button>
          ))}
        </div>
      </div>

      <PlantComparison
        leftId={leftId}
        rightId={rightId}
        onChangeLeft={(id) => updatePair(id, rightId)}
        onChangeRight={(id) => updatePair(leftId, id)}
        onSwap={() => updatePair(rightId, leftId)}
      />
    </div>
  );
};
