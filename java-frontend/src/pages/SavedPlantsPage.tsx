import React from 'react';
import { useNavigate } from 'react-router-dom';
import { Bookmark, BookOpen, BrainCircuit, Sprout, Trash2 } from 'lucide-react';
import { useApp } from '../context/AppContext';

export const SavedPlantsPage: React.FC = () => {
  const navigate = useNavigate();
  const { savedPlants, toggleSavePlant } = useApp();

  return (
    <div className="space-y-6 animate-fade-slide">
      <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 px-3 py-1 text-[11px] font-semibold text-[#123D2A] dark:text-[#8BCB55]">
            <Bookmark className="h-3.5 w-3.5" />
            Personal Herbarium ({savedPlants.length})
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            My Saved Plants
          </h1>
          <p className="mt-1.5 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            Bookmarked Ayurvedic medicinal species from Explore Plants or live camera scans.
          </p>
        </div>

        <button
          type="button"
          onClick={() => navigate('/knowledge-base')}
          className="inline-flex items-center gap-2 rounded-full glass-level-1 px-4 py-2 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
        >
          <Sprout className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
          Explore Plants
        </button>
      </div>

      {savedPlants.length === 0 ? (
        <div className="ayur-card p-10 text-center space-y-4">
          <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-[#E9F4EC] dark:bg-[#16834A]/25 text-[#123D2A] dark:text-[#8BCB55]">
            <Bookmark className="h-7 w-7" />
          </div>
          <h2 className="font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
            No Saved Plants Yet
          </h2>
          <p className="mx-auto max-w-md text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
            Save medicinal plants after scanning a leaf photo or browsing the Explore Plants
            knowledge base to access them quickly here.
          </p>
          <button
            type="button"
            onClick={() => navigate('/knowledge-base')}
            className="inline-flex items-center gap-2 rounded-full bg-[#16834A] px-5 py-2.5 text-xs font-semibold text-white hover:bg-[#123D2A]"
          >
            <Sprout className="h-4 w-4" />
            Browse Medicinal Plants
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-5">
          {savedPlants.map((plant) => (
            <div key={plant.id} className="ayur-card p-5 flex flex-col justify-between gap-4">
              <div className="flex items-start gap-4">
                <img
                  src={plant.imageUrl}
                  alt={plant.commonName}
                  className="h-20 w-20 rounded-2xl object-cover shrink-0 border border-[#C9A44C]/30"
                />
                <div className="min-w-0">
                  <div className="text-[11px] font-semibold text-[#16834A] dark:text-[#8BCB55]">
                    {plant.family}
                  </div>
                  <h2 className="mt-0.5 font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED] leading-snug">
                    {plant.commonName}
                  </h2>
                  <p className="text-xs italic text-[#62756B] dark:text-[#A8C2AE]">
                    {plant.scientificName}
                  </p>
                  <p className="mt-1 text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                    Sanskrit: {plant.sanskritName || 'Not available'}
                  </p>
                </div>
              </div>

              <p className="text-xs leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]/90 line-clamp-3">
                {plant.summary}
              </p>

              <div className="flex items-center gap-2 pt-2 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/20">
                <button
                  type="button"
                  onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
                  className="flex-1 inline-flex items-center justify-center gap-1.5 rounded-xl glass-level-1 px-3 py-2 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
                >
                  <BookOpen className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                  Details
                </button>
                <button
                  type="button"
                  onClick={() =>
                    navigate(
                      `/assistant?prompt=${encodeURIComponent(`Tell me about ${plant.commonName} uses and precautions.`)}`
                    )
                  }
                  className="flex-1 inline-flex items-center justify-center gap-1.5 rounded-xl bg-[#123D2A] px-3 py-2 text-xs font-semibold text-white hover:bg-[#0B3B2B]"
                >
                  <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
                  Ask AI
                </button>
                <button
                  type="button"
                  onClick={() => toggleSavePlant(plant.id)}
                  aria-label={`Remove ${plant.commonName} from saved`}
                  className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl glass-level-1 text-red-700 dark:text-red-300"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
