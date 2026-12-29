import type { SymptomCategory } from '../types/ayurveda';
import type { DoshaEffectMap } from '../components/common/BotanicalDiagrams';

export interface SymptomProfile {
  id: string;
  label: string;
  category: SymptomCategory;
  sanskritTerm: string;
  imageUrl: string;
  summary: string;
  doshaTendency: string;
  doshaEffects: DoshaEffectMap;
  agniContext: string;
  ayurvedicConcepts: string[];
  relatedPlantIds: string[];
  traditionalApplications: string[];
  lifestyleGuidance: string[];
  precautions: string[];
  references: string[];
}

export const SYMPTOM_PROFILES: SymptomProfile[] = [
  {
    id: 'bloating',
    label: 'Bloating & Gas',
    category: 'Digestive',
    sanskritTerm: 'Adhmana / Anaha',
    imageUrl: '/images/ginger.jpg',
    summary:
      'Abdominal fullness or trapped gas linked in Ayurveda to irregular digestive fire (Vishamagni) and upward-moving Vata in the gut.',
    doshaTendency: 'Primarily Vata aggravation in Pakvashaya (lower digestive tract).',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'neutral' },
    agniContext: 'Vishamagni (irregular appetite & digestion)',
    ayurvedicConcepts: [
      'Apana Vata downward flow regulation',
      'Agni (digestive fire) stabilization with warm carminatives',
      'Reduction of Ama (unmetabolized residue)',
    ],
    relatedPlantIds: ['ginger', 'turmeric', 'tulsi'],
    traditionalApplications: [
      'Warm herbal infusion (Phanta) sipped before or between meals',
      'Freshly cooked light meals spiced with ginger and cumin',
      'Avoiding iced beverages immediately after eating',
    ],
    lifestyleGuidance: [
      'Keep consistent meal timings each day',
      'Gentle post-meal walk (Shatapavali — 100 slow steps)',
    ],
    precautions: [
      'Educational reference only — not a medical diagnosis.',
      'Seek clinical evaluation for persistent pain, fever, or sudden weight loss.',
    ],
    references: ['Charaka Samhita — Chikitsa Sthana 15', 'Ashtanga Hridaya — Nidana Sthana'],
  },
  {
    id: 'sluggish-digestion',
    label: 'Sluggish Digestion',
    category: 'Digestive',
    sanskritTerm: 'Mandagni / Agnimandya',
    imageUrl: '/images/amla.jpg',
    summary:
      'Heavy, slow post-meal digestion associated with weakened metabolic fire (Mandagni) and Kapha accumulation.',
    doshaTendency: 'Kapha predominance with dampened Agni.',
    doshaEffects: { vata: 'neutral', pitta: 'pacifies', kapha: 'increases' },
    agniContext: 'Mandagni (low, slow digestive capacity)',
    ayurvedicConcepts: [
      'Deepana (kindling digestive fire) and Pachana (digesting Ama)',
      'Warm, light, mildly pungent spices to awaken appetite',
    ],
    relatedPlantIds: ['ginger', 'tulsi', 'amla'],
    traditionalApplications: [
      'Warm ginger infusion with a pinch of rock salt before lunch',
      'Allowing full digestion before the next meal',
    ],
    lifestyleGuidance: [
      'Make midday the primary meal when Agni peaks',
      'Limit late-night heavy or cold dairy foods',
    ],
    precautions: [
      'Not a substitute for medical assessment of chronic gastrointestinal issues.',
    ],
    references: ['Charaka Samhita — Sutra Sthana 27', 'Bhavaprakasha Nighantu'],
  },
  {
    id: 'acidity',
    label: 'Acidic Indigestion',
    category: 'Digestive',
    sanskritTerm: 'Amlapitta',
    imageUrl: '/images/aloe-vera.jpg',
    summary:
      'Burning discomfort or sour belching classically attributed to aggravated Pitta and overly sharp digestive fire (Tikshnagni).',
    doshaTendency: 'Elevated Pitta with excess heat and sourness.',
    doshaEffects: { vata: 'neutral', pitta: 'increases', kapha: 'neutral' },
    agniContext: 'Tikshnagni (sharp, excessive heat)',
    ayurvedicConcepts: [
      'Sheeta Virya (cooling) soothing botanicals',
      'Pitta-shamaka diet favoring sweet, bitter, and astringent tastes',
    ],
    relatedPlantIds: ['amla', 'aloe-vera', 'shatavari'],
    traditionalApplications: [
      'Cooling Amla or Aloe preparations referenced in classical texts',
      'Avoiding overly spicy, fried, or fermented foods during flare-ups',
    ],
    lifestyleGuidance: [
      'Avoid skipping meals when hungry',
      'Prioritize calm eating environments and adequate hydration',
    ],
    precautions: [
      'Consult a physician for frequent heartburn, trouble swallowing, or chest pain.',
    ],
    references: ['Madhava Nidana — Amlapitta Nidana', 'Ayurvedic Pharmacopoeia of India'],
  },
  {
    id: 'nausea',
    label: 'Mild Nausea',
    category: 'Digestive',
    sanskritTerm: 'Hrillasa',
    imageUrl: '/images/tulsi-leaf-macro.jpg',
    summary:
      'Queasy discomfort or upset stomach traditionally viewed as upward-moving Kapha-Pitta irritation disturbing the stomach.',
    doshaTendency: 'Mild Kapha-Pitta disturbance with reversed Vata movement.',
    doshaEffects: { vata: 'increases', pitta: 'increases', kapha: 'neutral' },
    agniContext: 'Unsettled Jatharagni',
    ayurvedicConcepts: [
      'Gentle aromatic carminatives to restore downward flow',
      'Small sips of warm clear fluids',
    ],
    relatedPlantIds: ['ginger', 'tulsi'],
    traditionalApplications: [
      'Sipping mild warm ginger water slowly',
      'Resting upright in a well-ventilated space',
    ],
    lifestyleGuidance: [
      'Stick to simple bland foods until appetite returns naturally',
    ],
    precautions: [
      'Seek prompt care for persistent vomiting, dehydration, or pregnancy-related severity.',
    ],
    references: ['Ashtanga Hridaya — Chikitsa Sthana', 'Charaka Samhita — Chikitsa Sthana 20'],
  },
  {
    id: 'congestion',
    label: 'Seasonal Congestion',
    category: 'Respiratory',
    sanskritTerm: 'Pratishyaya',
    imageUrl: '/images/tulsi-hero.jpg',
    summary:
      'Nasal or chest stuffiness linked to Kapha accumulation in Pranavaha Srotas during cool, damp seasonal transitions.',
    doshaTendency: 'Kapha accumulation with mild Vata obstruction.',
    doshaEffects: { vata: 'neutral', pitta: 'neutral', kapha: 'increases' },
    agniContext: 'Dampened respiratory clearance',
    ayurvedicConcepts: [
      'Pranavaha Srotas (respiratory channel) clearing',
      'Ushna Virya warming herbs and steam',
    ],
    relatedPlantIds: ['tulsi', 'ginger', 'turmeric'],
    traditionalApplications: [
      'Warm Tulsi, ginger, and black pepper decoction (Kwatha)',
      'Warm saline gargles and gentle herbal steam inhalation',
    ],
    lifestyleGuidance: [
      'Favor warm soups and avoid chilled drinks or cold air drafts',
    ],
    precautions: [
      'Consult a doctor for high fever, shortness of breath, or symptoms lasting over a week.',
    ],
    references: ['Sushruta Samhita — Uttara Tantra 24', 'Charaka Samhita — Chikitsa Sthana 26'],
  },
  {
    id: 'mild-cough',
    label: 'Dry or Productive Cough',
    category: 'Respiratory',
    sanskritTerm: 'Kasa',
    imageUrl: '/images/ginger.jpg',
    summary:
      'Throat or chest irritation resulting in coughing — dry forms lean toward Vata, productive forms lean toward Kapha.',
    doshaTendency: 'Vata (dry) or Kapha (productive) in Pranavaha Srotas.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'increases' },
    agniContext: 'Sensitive throat mucosa & Kapha balance',
    ayurvedicConcepts: [
      'Kasa types: Vataja (dry), Pittaja (burning), Kaphaja (mucus)',
      'Demulcent and expectorant botanical support',
    ],
    relatedPlantIds: ['tulsi', 'ginger', 'turmeric'],
    traditionalApplications: [
      'Warm Tulsi leaf infusion with honey (once cooled to warm, never boiling)',
      'Warm turmeric-milk preparation traditionally used before bed',
    ],
    lifestyleGuidance: [
      'Stay well hydrated with warm fluids and rest the voice',
    ],
    precautions: [
      'Seek immediate medical care for coughing blood, wheezing, or chest pain.',
    ],
    references: ['Charaka Samhita — Chikitsa Sthana 18', 'Bhavaprakasha Nighantu'],
  },
  {
    id: 'throat-discomfort',
    label: 'Throat Discomfort',
    category: 'Respiratory',
    sanskritTerm: 'Kantha Shula / Gala Graha',
    imageUrl: '/images/turmeric.jpg',
    summary:
      'Scratchiness or mild soreness of the throat often aggravated by dry air, shouting, or seasonal irritation.',
    doshaTendency: 'Pitta-Kapha irritation of the throat channel.',
    doshaEffects: { vata: 'neutral', pitta: 'increases', kapha: 'increases' },
    agniContext: 'Local mucosal soothing',
    ayurvedicConcepts: [
      'Kavala / Gandusha (warm herbal gargling)',
      'Gentle antimicrobial and demulcent herbs',
    ],
    relatedPlantIds: ['turmeric', 'tulsi', 'ginger'],
    traditionalApplications: [
      'Warm salt and turmeric water gargles',
      'Sipping soothing Tulsi or licorice-style warm infusions',
    ],
    lifestyleGuidance: [
      'Avoid icy water and dusty/dry environments',
    ],
    precautions: [
      'Consult a healthcare professional for difficulty swallowing or persistent fever.',
    ],
    references: ['Ashtanga Hridaya — Sutra Sthana 22', 'Ayurvedic Pharmacopoeia of India'],
  },
  {
    id: 'skin-blemishes',
    label: 'Skin Blemishes & Redness',
    category: 'Skin',
    sanskritTerm: 'Mukhadushika / Vyanga',
    imageUrl: '/images/neem.jpg',
    summary:
      'Localized redness or blemishes classically associated with Pitta heat affecting Rakta Dhatu (blood tissue).',
    doshaTendency: 'Pitta-Kapha excess in Rakta & Tvak (skin tissue).',
    doshaEffects: { vata: 'neutral', pitta: 'increases', kapha: 'neutral' },
    agniContext: 'Rakta-Shodhaka (gentle cooling clarity)',
    ayurvedicConcepts: [
      'Rakta-Shodhaka (blood-purifying bitter botanicals)',
      'Topical Lepa (cooling herbal paste) traditions',
    ],
    relatedPlantIds: ['neem', 'turmeric', 'aloe-vera'],
    traditionalApplications: [
      'Diluted Neem or Aloe soothing gel applied externally after patch testing',
      'Cooling Pitta-pacifying bitter greens in daily diet',
    ],
    lifestyleGuidance: [
      'Gentle cleansing without harsh scrubbing or excessive heat',
    ],
    precautions: [
      'Always patch test topical preparations; consult a dermatologist for spreading or painful lesions.',
    ],
    references: ['Sushruta Samhita — Nidana Sthana', 'Bhavaprakasha Nighantu'],
  },
  {
    id: 'dry-skin',
    label: 'Dryness & Sensitivity',
    category: 'Skin',
    sanskritTerm: 'Tvak Rukshata',
    imageUrl: '/images/aloe-vera.jpg',
    summary:
      'Roughness, flaking, or tightness reflecting elevated Vata dryness and reduced natural skin lubrication.',
    doshaTendency: 'Elevated Vata with occasional Pitta sensitivity.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'neutral' },
    agniContext: 'Snigdha (moistening & nourishing support)',
    ayurvedicConcepts: [
      'Abhyanga (gentle warm oil nourishment)',
      'Cooling demulcent Aloe & soothing lipid care',
    ],
    relatedPlantIds: ['aloe-vera', 'shatavari', 'amla'],
    traditionalApplications: [
      'Fresh Aloe vera gel for gentle hydrating support',
      'Warm nourishing meals including healthy fats and hydration',
    ],
    lifestyleGuidance: [
      'Use lukewarm rather than hot water for bathing',
    ],
    precautions: [
      'See a dermatologist if cracking, bleeding, or severe itching occurs.',
    ],
    references: ['Charaka Samhita — Sutra Sthana 5', 'Ashtanga Hridaya'],
  },
  {
    id: 'scalp-irritation',
    label: 'Scalp Irritation',
    category: 'Skin',
    sanskritTerm: 'Darunaka / Kandu',
    imageUrl: '/images/neem.jpg',
    summary:
      'Flaky or itchy scalp traditionally associated with Pitta-Kapha heat or Vata dryness affecting hair follicles.',
    doshaTendency: 'Pitta-Kapha imbalance with localized dryness.',
    doshaEffects: { vata: 'increases', pitta: 'increases', kapha: 'neutral' },
    agniContext: 'Localized cooling & antimicrobial care',
    ayurvedicConcepts: [
      'Shiro Abhyanga (gentle scalp care)',
      'Bitter cooling leaf washes (Neem decoction)',
    ],
    relatedPlantIds: ['neem', 'amla', 'aloe-vera'],
    traditionalApplications: [
      'Cooled diluted Neem leaf rinse traditionally used for scalp clarity',
      'Amla-infused hair nourishment references',
    ],
    lifestyleGuidance: [
      'Avoid overly hot showers and harsh fragranced shampoos',
    ],
    precautions: [
      'Consult a clinician if scalp shows oozing, hair loss patches, or infection signs.',
    ],
    references: ['Sushruta Samhita — Chikitsa Sthana', 'Ayurvedic Pharmacopoeia of India'],
  },
  {
    id: 'low-immunity',
    label: 'Low Seasonal Resilience',
    category: 'General Wellness',
    sanskritTerm: 'Vyadhikshamatva',
    imageUrl: '/images/giloy.jpg',
    summary:
      'Frequent seasonal fatigue or vulnerability linked in Ayurveda to depleted Ojas and strained daily routines.',
    doshaTendency: 'Variable; tied to overall Agni & Ojas vitality.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'increases' },
    agniContext: 'Ojas & Rasayana nourishment',
    ayurvedicConcepts: [
      'Rasayana (rejuvenative daily resilience)',
      'Seasonal routine adjustments (Ritucharya)',
    ],
    relatedPlantIds: ['giloy', 'amla', 'tulsi', 'ashwagandha'],
    traditionalApplications: [
      'Classical Rasayana references including Amla, Giloy, and Tulsi',
      'Freshly prepared seasonal warm meals and steady sleep',
    ],
    lifestyleGuidance: [
      'Prioritize 7–8 hours of restorative sleep and moderate daily movement',
    ],
    precautions: [
      'Recurring infections require evaluation by a qualified physician.',
    ],
    references: ['Charaka Samhita — Chikitsa Sthana 1 (Rasayana)', 'Ashtanga Hridaya'],
  },
  {
    id: 'fatigue',
    label: 'Low Energy & Fatigue',
    category: 'General Wellness',
    sanskritTerm: 'Klama / Shrama',
    imageUrl: '/images/ashwagandha.jpg',
    summary:
      'Persistent tiredness or low stamina viewed through weakened digestive nourishment (Dhatu Kshaya) or Vata depletion.',
    doshaTendency: 'Vata depletion with sluggish tissue nourishment.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'neutral' },
    agniContext: 'Balya (strength-building) & restorative rest',
    ayurvedicConcepts: [
      'Balya Rasayana herbs supporting endurance',
      'Balancing activity with adequate recovery',
    ],
    relatedPlantIds: ['ashwagandha', 'shatavari', 'amla'],
    traditionalApplications: [
      'Classical Ashwagandha and Shatavari rejuvenative contexts',
      'Warm spiced milk or nourishing porridges',
    ],
    lifestyleGuidance: [
      'Establish a consistent bedtime before 10:30 PM',
    ],
    precautions: [
      'Persistent unexplained fatigue should be checked medically (e.g., iron, thyroid, sleep).',
    ],
    references: ['Charaka Samhita — Sutra Sthana', 'Bhavaprakasha Nighantu'],
  },
  {
    id: 'excess-heat',
    label: 'Excess Body Heat',
    category: 'General Wellness',
    sanskritTerm: 'Daha / Ushna Vriddhi',
    imageUrl: '/images/shatavari.jpg',
    summary:
      'Feeling overheated, irritable, or flushed — a hallmark expression of elevated Pitta dosha.',
    doshaTendency: 'High Pitta heat throughout Rasa and Rakta.',
    doshaEffects: { vata: 'neutral', pitta: 'increases', kapha: 'neutral' },
    agniContext: 'Sheeta (cooling & calming)',
    ayurvedicConcepts: [
      'Pitta-shamaka hydration and bitter/sweet tastes',
      'Avoidance of midday sun and excessive spicy food',
    ],
    relatedPlantIds: ['amla', 'aloe-vera', 'neem', 'shatavari'],
    traditionalApplications: [
      'Cooling Amla or Aloe preparations mentioned in summer Ritucharya',
      'Fresh sweet fruits, cucumber, and coconut water',
    ],
    lifestyleGuidance: [
      'Schedule vigorous exercise during cooler morning hours',
    ],
    precautions: [
      'Fever or heat exhaustion requires prompt medical attention.',
    ],
    references: ['Ashtanga Hridaya — Sutra Sthana 3 (Ritucharya)', 'Charaka Samhita'],
  },
  {
    id: 'joint-stiffness',
    label: 'Joint Stiffness',
    category: 'Musculoskeletal',
    sanskritTerm: 'Sandhi Stambha',
    imageUrl: '/images/turmeric.jpg',
    summary:
      'Morning or weather-related stiffness classically linked to dry Vata or Ama settling into the joints.',
    doshaTendency: 'Vata-Kapha imbalance in Asthi & Sandhi.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'increases' },
    agniContext: 'Ama clearance & warm mobility',
    ayurvedicConcepts: [
      'Warm oil application (Abhyanga) for joint lubrication',
      'Anti-inflammatory classical botanicals (Turmeric, Ginger)',
    ],
    relatedPlantIds: ['turmeric', 'ginger', 'ashwagandha'],
    traditionalApplications: [
      'Warm turmeric and ginger culinary inclusion',
      'Gentle daily mobility and warm compresses',
    ],
    lifestyleGuidance: [
      'Keep joints warm during damp or cold mornings',
    ],
    precautions: [
      'Seek medical review for hot, swollen, or severely painful joints.',
    ],
    references: ['Charaka Samhita — Chikitsa Sthana 28', 'Sushruta Samhita'],
  },
  {
    id: 'muscle-soreness',
    label: 'Muscle Fatigue',
    category: 'Musculoskeletal',
    sanskritTerm: 'Mamsa Shrama',
    imageUrl: '/images/ashwagandha.jpg',
    summary:
      'Post-exertion soreness or heaviness linked to physical strain and temporary Vata aggravation in muscle tissue (Mamsa Dhatu).',
    doshaTendency: 'Vata elevation after physical exertion.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'neutral' },
    agniContext: 'Recovery, warmth & protein-rich nourishment',
    ayurvedicConcepts: [
      'Post-activity rest and warm herbal oil massage',
      'Balya supportive herbs for muscle recovery',
    ],
    relatedPlantIds: ['ashwagandha', 'turmeric', 'ginger'],
    traditionalApplications: [
      'Warm golden milk (turmeric) reference after exertion',
      'Warm bath and gentle stretching',
    ],
    lifestyleGuidance: [
      'Hydrate with warm electrolytes and avoid overtraining',
    ],
    precautions: [
      'Consult a clinician for acute injuries, tearing pain, or persistent swelling.',
    ],
    references: ['Charaka Samhita — Sutra Sthana', 'Ashtanga Hridaya'],
  },
  {
    id: 'stress',
    label: 'Mental Stress & Tension',
    category: 'Neurological',
    sanskritTerm: 'Manasika Chinta / Chittodvega',
    imageUrl: '/images/brahmi.jpg',
    summary:
      'Restless thoughts or nervous tension linked to heightened Vata in Manovaha Srotas (mental channels).',
    doshaTendency: 'Elevated Vata with occasional Pitta overdrive.',
    doshaEffects: { vata: 'increases', pitta: 'balances', kapha: 'neutral' },
    agniContext: 'Sattvic calm & Medhya support',
    ayurvedicConcepts: [
      'Medhya Rasayana herbs for nervous composure',
      'Pranayama (slow exhaling breathwork) & Dinacharya',
    ],
    relatedPlantIds: ['ashwagandha', 'brahmi', 'tulsi'],
    traditionalApplications: [
      'Warm Tulsi or Brahmi evening infusion',
      'Slow Nadi Shodhana breathing before rest',
    ],
    lifestyleGuidance: [
      'Take brief screen-free breaks and keep steady sleep/wake hours',
    ],
    precautions: [
      'Speak with a qualified mental health professional for ongoing anxiety or distress.',
    ],
    references: ['Charaka Samhita — Sharira Sthana', 'Bhavaprakasha Nighantu'],
  },
  {
    id: 'restless-sleep',
    label: 'Restless Sleep',
    category: 'Neurological',
    sanskritTerm: 'Anidra / Nidranasha',
    imageUrl: '/images/shatavari.jpg',
    summary:
      'Light or interrupted sleep traditionally associated with Vata restlessness or late-evening mental stimulation.',
    doshaTendency: 'Vata elevation in the evening hours.',
    doshaEffects: { vata: 'increases', pitta: 'neutral', kapha: 'pacifies' },
    agniContext: 'Evening winding-down routine (Ratricharya)',
    ayurvedicConcepts: [
      'Grounding evening rituals and warm nourishment',
      'Adaptogenic herbs referenced for restful sleep quality',
    ],
    relatedPlantIds: ['ashwagandha', 'brahmi', 'shatavari'],
    traditionalApplications: [
      'Warm Ashwagandha-spiced milk reference in traditional evening routines',
      'Gentle foot massage with warm oil before bed',
    ],
    lifestyleGuidance: [
      'Dim lights and finish meals at least 2–3 hours before sleeping',
    ],
    precautions: [
      'Persistent insomnia or breathing pauses during sleep require medical evaluation.',
    ],
    references: ['Charaka Samhita — Sutra Sthana 21', 'Ashtanga Hridaya — Sutra Sthana 7'],
  },
  {
    id: 'brain-fog',
    label: 'Brain Fog & Low Focus',
    category: 'Neurological',
    sanskritTerm: 'Tandra / Smriti Mandata',
    imageUrl: '/images/brahmi.jpg',
    summary:
      'Sluggish clarity or difficulty concentrating linked to Tamas/Kapha heaviness or mental fatigue.',
    doshaTendency: 'Kapha sluggishness or depleted Vata clarity.',
    doshaEffects: { vata: 'balances', pitta: 'neutral', kapha: 'increases' },
    agniContext: 'Medhya (clarity-enhancing) support',
    ayurvedicConcepts: [
      'Medhya Rasayana herbs for calm attention',
      'Morning light exposure and rhythmic hydration',
    ],
    relatedPlantIds: ['brahmi', 'tulsi', 'ashwagandha'],
    traditionalApplications: [
      'Classical Brahmi cognitive reference monographs',
      'Morning warm Tulsi tea to gently refresh focus',
    ],
    lifestyleGuidance: [
      'Avoid heavy midday meals that worsen afternoon drowsiness',
    ],
    precautions: [
      'Seek clinical assessment for sudden confusion or persistent memory changes.',
    ],
    references: ['Charaka Samhita — Chikitsa Sthana 1.3', 'Bhavaprakasha Nighantu'],
  },
];
