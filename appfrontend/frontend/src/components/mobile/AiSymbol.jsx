export default function AiSymbol({ className = 'h-6 w-6', withBadge = false }) {
  return (
    <img
      src={withBadge ? '/aushiq-symbol-badge.png' : '/aushiq-symbol.png'}
      alt="AUSHIQ"
      className={`inline-block shrink-0 object-contain ${withBadge ? 'rounded-full' : ''} ${className}`}
    />
  );
}
