export default function AiSymbol({ className = 'h-6 w-6', withBadge = false }) {
  const emblem = (
    <svg
      viewBox={withBadge ? '0 0 64 64' : '16 14 35 38'}
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={withBadge ? 'h-full w-full' : className}
      aria-hidden="true"
    >
      {withBadge && (
        <>
          <circle cx="32" cy="32" r="30" fill="#2A4A35" />
          <circle cx="32" cy="32" r="28.5" stroke="#4D7157" strokeWidth="1.5" />
        </>
      )}

      {/* Gold Twin Botanical Leaf Cup */}
      <path
        d="M32 50 C43.5 49.5 47 38 41.5 28.5 C34.5 31 32 38 32 50 Z"
        stroke="#CBB577"
        strokeWidth={withBadge ? '3.2' : '2.8'}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M32 50 C20.5 49.5 17 38 22.5 28.5 C29.5 31 32 38 32 50 Z"
        stroke="#CBB577"
        strokeWidth={withBadge ? '3.2' : '2.8'}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <line
        x1="32"
        y1="33"
        x2="32"
        y2="50"
        stroke="#CBB577"
        strokeWidth={withBadge ? '3.2' : '2.8'}
        strokeLinecap="round"
      />

      {/* Crisp White 4-Point AI Sparkle */}
      <path
        d="M32 16 L34.2 22.8 L41 25 L34.2 27.2 L32 34 L29.8 27.2 L23 25 L29.8 22.8 Z"
        fill="#FFFFFF"
      />

      {/* Gold Top-Right Botanical Accent Dot */}
      <circle cx="46.5" cy="18.5" r="2.6" fill="#CBB577" />
    </svg>
  );

  if (withBadge) {
    return <span className={`inline-flex items-center justify-center ${className}`}>{emblem}</span>;
  }
  return emblem;
}
