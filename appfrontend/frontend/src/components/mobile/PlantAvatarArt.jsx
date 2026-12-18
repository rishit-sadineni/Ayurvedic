export default function PlantAvatarArt({ plantId = 'P001', className = 'h-16 w-16' }) {
  const num = parseInt(String(plantId).replace(/\D/g, ''), 10) || 1;
  const palettes = [
    ['#183D32', '#397A5B', '#E8F5EB'],
    ['#245640', '#52B788', '#EAF8F2'],
    ['#183D32', '#C2A36C', '#F7F5ED'],
    ['#2D6A4F', '#A8BBA3', '#E8F5EB'],
  ];
  const [dark, mid, bg] = palettes[num % palettes.length];

  return (
    <svg viewBox="0 0 80 80" className={className} aria-hidden="true" fill="none">
      <rect width="80" height="80" rx="20" fill={bg} />
      <path d="M40 66 V22" stroke={dark} strokeWidth="3" strokeLinecap="round" />
      <path d="M40 50 C25 48 18 37 19 25 C31 25 38 35 40 50Z" fill={dark} />
      <path d="M40 44 C55 42 62 31 61 19 C49 19 42 29 40 44Z" fill={mid} />
      <path d="M40 28 C33 22 33 14 40 10 C47 14 47 22 40 28Z" fill={mid} />
    </svg>
  );
}
