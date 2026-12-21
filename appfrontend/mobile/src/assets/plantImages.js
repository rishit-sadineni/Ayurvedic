export const HERO_IMAGES = {
  tulsi: require('../../assets/plants/hero/tulsi-pot.jpg'),
  neem: require('../../assets/plants/hero/neem-pot.jpg'),
  ashwagandha: require('../../assets/plants/hero/ashwagandha-pot.jpg'),
  turmeric: require('../../assets/plants/hero/turmeric-pot.jpg'),
  aloe: require('../../assets/plants/hero/aloe-pot.jpg'),
};

export const HERO_BY_PLANT_ID = {
  P001: HERO_IMAGES.tulsi,
  P031: HERO_IMAGES.neem,
  P007: HERO_IMAGES.ashwagandha,
  TURMERIC: HERO_IMAGES.turmeric,
  P002: HERO_IMAGES.aloe,
};

export const SPECIES_IMAGES = {
  P001: require('../../assets/plants/species/P001.jpg'),
  P002: require('../../assets/plants/species/P002.jpg'),
  P003: require('../../assets/plants/species/P003.jpg'),
  P004: require('../../assets/plants/species/P004.jpg'),
  P005: require('../../assets/plants/species/P005.jpg'),
  P006: require('../../assets/plants/species/P006.jpg'),
  P007: require('../../assets/plants/species/P007.jpg'),
  P008: require('../../assets/plants/species/P008.jpg'),
  P009: require('../../assets/plants/species/P009.jpg'),
  P010: require('../../assets/plants/species/P010.jpg'),
  P011: require('../../assets/plants/species/P011.jpg'),
  P012: require('../../assets/plants/species/P012.jpg'),
  P013: require('../../assets/plants/species/P013.jpg'),
  P014: require('../../assets/plants/species/P014.jpg'),
  P015: require('../../assets/plants/species/P015.jpg'),
  P016: require('../../assets/plants/species/P016.jpg'),
  P017: require('../../assets/plants/species/P017.jpg'),
  P018: require('../../assets/plants/species/P018.jpg'),
  P019: require('../../assets/plants/species/P019.jpg'),
  P020: require('../../assets/plants/species/P020.jpg'),
  P021: require('../../assets/plants/species/P021.jpg'),
  P022: require('../../assets/plants/species/P022.jpg'),
  P023: require('../../assets/plants/species/P023.jpg'),
  P024: require('../../assets/plants/species/P024.jpg'),
  P025: require('../../assets/plants/species/P025.jpg'),
  P026: require('../../assets/plants/species/P026.jpg'),
  P027: require('../../assets/plants/species/P027.jpg'),
  P028: require('../../assets/plants/species/P028.jpg'),
  P029: require('../../assets/plants/species/P029.jpg'),
  P030: require('../../assets/plants/species/P030.jpg'),
  P031: require('../../assets/plants/species/P031.jpg'),
  P032: require('../../assets/plants/species/P032.jpg'),
  P033: require('../../assets/plants/species/P033.jpg'),
  P034: require('../../assets/plants/species/P034.jpg'),
  P035: require('../../assets/plants/species/P035.jpg'),
  P036: require('../../assets/plants/species/P036.jpg'),
  P037: require('../../assets/plants/species/P037.jpg'),
  P038: require('../../assets/plants/species/P038.jpg'),
  P039: require('../../assets/plants/species/P039.jpg'),
  P040: require('../../assets/plants/species/P040.jpg'),
};

export function getPlantPhoto(plantId, preferHero = false) {
  if (preferHero && HERO_BY_PLANT_ID[plantId]) {
    return HERO_BY_PLANT_ID[plantId];
  }
  return SPECIES_IMAGES[plantId] || HERO_BY_PLANT_ID[plantId] || HERO_IMAGES.tulsi;
}

export const BUNDLED_PLANT_LOOKUP = [
  { id: 'P001', names: ['tulsi', 'holy basil', 'ocimum tenuiflorum', 'ocimum sanctum', 'tulasi'] },
  { id: 'P002', names: ['aloe vera', 'aloe', 'aloe barbadensis', 'ghritakumari', 'kalabanda'] },
  { id: 'P003', names: ['amla', 'indian gooseberry', 'phyllanthus emblica', 'amalaki', 'usiri'] },
  { id: 'P004', names: ['giloy', 'amruta balli', 'guduchi', 'tinospora cordifolia', 'tippateega'] },
  { id: 'P005', names: ['peepal', 'arali', 'sacred fig', 'ficus religiosa', 'ashwattha', 'ravi'] },
  { id: 'P006', names: ['ashoka', 'saraca asoca'] },
  { id: 'P007', names: ['ashwagandha', 'indian ginseng', 'withania somnifera'] },
  { id: 'P008', names: ['avocado', 'persea americana'] },
  { id: 'P009', names: ['bamboo', 'bambusa vulgaris'] },
  { id: 'P010', names: ['basale', 'malabar spinach', 'basella alba'] },
  { id: 'P011', names: ['betel', 'betel leaf', 'paan', 'piper betle', 'tamalapaku'] },
  { id: 'P012', names: ['betel nut', 'areca', 'areca catechu'] },
  { id: 'P013', names: ['brahmi', 'gotu kola', 'centella asiatica', 'mandukaparni', 'saraswati'] },
  { id: 'P014', names: ['castor', 'ricinus communis', 'eranda', 'amudam'] },
  { id: 'P015', names: ['curry leaf', 'kadi patta', 'murraya koenigii', 'karivepaku'] },
  { id: 'P016', names: ['doddapatre', 'indian borage', 'plectranthus amboinicus', 'ajwain leaf', 'vamu'] },
  { id: 'P017', names: ['ekka', 'crown flower', 'calotropis gigantea', 'arka', 'jilledu'] },
  { id: 'P018', names: ['ganike', 'black nightshade', 'solanum nigrum', 'kakamachi'] },
  { id: 'P019', names: ['guava', 'psidium guajava', 'jama'] },
  { id: 'P020', names: ['geranium', 'rose geranium', 'pelargonium graveolens'] },
  { id: 'P021', names: ['henna', 'mehndi', 'lawsonia inermis', 'madayantika', 'gorintaku'] },
  { id: 'P022', names: ['hibiscus', 'shoe flower', 'hibiscus rosa-sinensis', 'hibiscus rosa sinensis', 'japa', 'mandara'] },
  { id: 'P023', names: ['honge', 'karanja', 'indian beech', 'pongamia pinnata', 'kanuga'] },
  { id: 'P024', names: ['insulin plant', 'chamaecostus cuspidatus', 'costus igneus'] },
  { id: 'P025', names: ['jasmine', 'jasminum officinale', 'jasminum sambac', 'malle'] },
  { id: 'P026', names: ['lemon', 'citrus limon', 'nimbu', 'nimma'] },
  { id: 'P027', names: ['lemongrass', 'cymbopogon citratus'] },
  { id: 'P028', names: ['mango', 'mangifera indica', 'amra', 'mamidi'] },
  { id: 'P029', names: ['mint', 'pudina', 'mentha spicata', 'mentha piperita', 'mentha'] },
  { id: 'P030', names: ['nagadali', 'garden rue', 'ruta graveolens'] },
  { id: 'P031', names: ['neem', 'azadirachta indica', 'nimba', 'vepa'] },
  { id: 'P032', names: ['periwinkle', 'nithyapushpa', 'catharanthus roseus'] },
  { id: 'P033', names: ['noni', 'indian mulberry', 'morinda citrifolia'] },
  { id: 'P034', names: ['papaya', 'carica papaya', 'boppayi'] },
  { id: 'P035', names: ['black pepper', 'pepper', 'piper nigrum', 'maricha', 'miriyalu'] },
  { id: 'P036', names: ['pomegranate', 'punica granatum', 'dadima', 'danimma'] },
  { id: 'P037', names: ['raktachandini', 'red sanders', 'red sandalwood', 'pterocarpus santalinus', 'rakta chandana'] },
  { id: 'P038', names: ['rose', 'rosa indica', 'rosa', 'gulabi'] },
  { id: 'P039', names: ['sapota', 'chikoo', 'manilkara zapota'] },
  { id: 'P040', names: ['wood sorrel', 'oxalis corniculata', 'changeri'] },
  { id: 'TURMERIC', names: ['turmeric', 'curcuma longa', 'haridra', 'haldi', 'pasupu'] },
];

export function resolveBundledPlantId(commonName = '', scientificName = '') {
  const candidates = [scientificName, commonName]
    .map((s) => String(s || '').toLowerCase().trim())
    .filter(Boolean);
  if (!candidates.length) return null;

  for (const cand of candidates) {
    for (const entry of BUNDLED_PLANT_LOOKUP) {
      if (entry.names.some((n) => cand === n)) return entry.id;
    }
  }
  for (const cand of candidates) {
    for (const entry of BUNDLED_PLANT_LOOKUP) {
      if (entry.names.some((n) => n.length >= 4 && (cand.includes(n) || n.includes(cand)))) {
        return entry.id;
      }
    }
  }
  return null;
}

export function getExactBundledPlantPhoto(commonName = '', scientificName = '', preferHero = false) {
  const id = resolveBundledPlantId(commonName, scientificName);
  if (!id) return null;
  if (preferHero && HERO_BY_PLANT_ID[id]) return { id, source: HERO_BY_PLANT_ID[id] };
  const source = SPECIES_IMAGES[id] || HERO_BY_PLANT_ID[id] || null;
  return source ? { id, source } : null;
}

export const FEATURED_HERO_PLANTS = [
  {
    id: 'P001',
    name: 'Tulsi',
    scientific: 'Ocimum tenuiflorum',
    family: 'Lamiaceae',
    badge: 'Sacred Adaptogen',
    image: HERO_IMAGES.tulsi,
    thumb: SPECIES_IMAGES.P001,
    note: 'DIMPSAR verified species (P001) • Ovate, serrate, pubescent green leaves.',
  },
  {
    id: 'P031',
    name: 'Neem',
    scientific: 'Azadirachta indica',
    family: 'Meliaceae',
    badge: 'Botanical Classic',
    image: HERO_IMAGES.neem,
    thumb: SPECIES_IMAGES.P031,
    note: 'DIMPSAR verified species (P031) • Glossy compound serrated leaflets.',
  },
  {
    id: 'P007',
    name: 'Ashwagandha',
    scientific: 'Withania somnifera',
    family: 'Solanaceae',
    badge: 'Rasayana Herb',
    image: HERO_IMAGES.ashwagandha,
    thumb: SPECIES_IMAGES.P007,
    note: 'DIMPSAR verified species (P007) • Velvety ovate leaves with entire margin.',
  },
  {
    id: 'TURMERIC',
    name: 'Turmeric',
    scientific: 'Curcuma longa',
    family: 'Zingiberaceae',
    badge: 'Golden Rhizome',
    image: HERO_IMAGES.turmeric,
    thumb: HERO_IMAGES.turmeric,
    note: 'Classical Ayurvedic botanical reference • Broad oblong leaves & rhizome.',
  },
  {
    id: 'P002',
    name: 'Aloe Vera',
    scientific: 'Aloe barbadensis',
    family: 'Asphodelaceae',
    badge: 'Succulent Gel',
    image: HERO_IMAGES.aloe,
    thumb: SPECIES_IMAGES.P002,
    note: 'DIMPSAR verified species (P002) • Lanceolate succulent denticulate leaves.',
  },
];
