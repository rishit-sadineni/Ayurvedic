export function BotanicalHeroArt({ className = '' }) {
  return (
    <svg
      viewBox="0 0 360 320"
      className={className}
      aria-hidden="true"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
    >
      <circle cx="180" cy="160" r="136" fill="#D8F3DC" fillOpacity="0.65" />
      <circle cx="180" cy="160" r="102" stroke="#52B788" strokeWidth="1.5" strokeDasharray="6 6" />
      {/* Central Ayurvedic Stem & Leaves */}
      <path
        d="M180 268C180 205 180 120 180 58"
        stroke="#1B4332"
        strokeWidth="4"
        strokeLinecap="round"
      />
      <path
        d="M180 198C130 194 98 164 98 126C136 126 172 156 180 198Z"
        fill="#2D6A4F"
      />
      <path
        d="M180 198C145 170 122 148 106 132"
        stroke="#B7E4C7"
        strokeWidth="2"
        strokeLinecap="round"
      />
      <path
        d="M180 172C232 168 264 138 264 100C226 100 188 130 180 172Z"
        fill="#40916C"
      />
      <path
        d="M180 172C216 144 238 122 254 106"
        stroke="#D8F3DC"
        strokeWidth="2"
        strokeLinecap="round"
      />
      <path
        d="M180 118C146 112 126 88 128 58C158 60 178 84 180 118Z"
        fill="#52B788"
      />
      <path
        d="M180 96C208 92 228 74 228 48C202 50 184 68 180 96Z"
        fill="#1B4332"
      />
      {/* Subtle AI Node Dots */}
      <circle cx="98" cy="126" r="5" fill="#1B4332" />
      <circle cx="264" cy="100" r="5" fill="#1B4332" />
      <circle cx="180" cy="52" r="6" fill="#2D6A4F" stroke="#FAF8F2" strokeWidth="2" />
      <circle cx="88" cy="224" r="14" fill="#FAF8F2" stroke="#52B788" strokeWidth="2" />
      <circle cx="278" cy="212" r="18" fill="#FAF8F2" stroke="#2D6A4F" strokeWidth="2" />
    </svg>
  );
}

export function LeafBadgeIcon({ className = 'w-6 h-6' }) {
  return (
    <svg
      viewBox="0 0 24 24"
      className={className}
      aria-hidden="true"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
    >
      <path
        d="M20 4C12 4 6 8.5 6 16.5C6 18.2 6.5 19.7 7.3 20.8C8.4 21.5 9.8 22 11.5 22C19.5 22 21 15 20 4Z"
        fill="currentColor"
        fillOpacity="0.16"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinejoin="round"
      />
      <path
        d="M6 21C9.5 16 13.5 12 18.5 7.5"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
    </svg>
  );
}
