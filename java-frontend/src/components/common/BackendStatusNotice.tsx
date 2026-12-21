import React from 'react';
import { AlertCircle, BrainCircuit, RefreshCw } from 'lucide-react';

interface BackendStatusNoticeProps {
  endpoint: string;
  errorMessage: string;
  onRetry?: () => void;
  onLoadSample?: () => void;
  sampleLabel?: string;
}

export const BackendStatusNotice: React.FC<BackendStatusNoticeProps> = ({
  endpoint,
  errorMessage,
  onRetry,
  onLoadSample,
  sampleLabel = 'Preview Sample Reference Output',
}) => {
  return (
    <div className="rounded-[22px] border border-[#183D32]/12 bg-white/95 p-5 shadow-sm animate-fade-slide">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
        <div className="flex items-start gap-3.5">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-[#F7F5ED] text-[#183D32]">
            <AlertCircle className="h-5 w-5" />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h4 className="font-heading text-sm font-semibold text-[#26332D]">
                Backend Endpoint Not Connected
              </h4>
              <code className="rounded-full bg-[#F7F5ED] px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]">
                {endpoint}
              </code>
            </div>
            <p className="mt-1 text-xs leading-relaxed text-[#77877C]">
              {errorMessage} Live AI results are not fabricated when the AUSHIQ backend is offline.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 shrink-0">
          {onRetry && (
            <button
              type="button"
              onClick={onRetry}
              className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/15 bg-white px-3.5 py-2 text-xs font-medium text-[#183D32] transition hover:bg-[#F7F5ED]"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Retry API
            </button>
          )}
          {onLoadSample && (
            <button
              type="button"
              onClick={onLoadSample}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white transition hover:bg-[#397A5B]"
            >
              <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
              {sampleLabel}
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
