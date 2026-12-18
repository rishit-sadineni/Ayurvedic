import { useId } from 'react';
import { Search, X } from 'lucide-react';

export default function GlassSearch({
  value,
  onChange,
  placeholder = 'Search...',
  label = 'Search',
  className = '',
  onSubmit,
}) {
  const id = useId();

  const inner = (
    <div className="glass-level-1 relative flex min-h-[48px] items-center rounded-full px-4 transition focus-within:border-botanical-emerald/60">
      <label htmlFor={id} className="visually-hidden">
        {label}
      </label>
      <Search className="h-4 w-4 shrink-0 text-[#B5F43B]" aria-hidden="true" />
      <input
        id={id}
        type="search"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && onSubmit) {
            e.preventDefault();
            onSubmit();
          }
        }}
        placeholder={placeholder}
        className="glass-search-input min-w-0 flex-1 bg-transparent px-3 py-2 text-sm text-[#F5F2DF] placeholder:text-[#B6C9AC] focus:outline-none"
      />
      {value ? (
        <button
          type="button"
          onClick={() => onChange('')}
          aria-label="Clear search"
          className="inline-flex h-9 w-9 items-center justify-center rounded-full text-[#DCE9C5] hover:bg-white/10"
        >
          <X className="h-4 w-4" aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );

  if (onSubmit) {
    return (
      <search className={className}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            onSubmit();
          }}
        >
          {inner}
        </form>
      </search>
    );
  }

  return <search className={className}>{inner}</search>;
}
