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
