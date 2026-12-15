"""Topic 4: Structured Ayurvedic Knowledge Base (SQLite + JSON) built from medicinal_plant_dataset + curated monographs.

Strict no-hallucination policy:
- All 391 botanical species are populated from `medicinal_plant_dataset/species_catalog.csv`.
- Core Ayurvedic species carry curated monograph fields (Ayurvedic/Telugu/Sanskrit names, parts used,
  preparation methods, contraindications, interactions, safety warnings, and reference sources).
- Species without a curated monograph keep `Unknown / Not verified in local Knowledge Base` for
  unverified pharmacological/dosage fields rather than inventing information.
"""

from __future__ import annotations

import csv
import json
import os
import sqlite3
from pathlib import Path
from typing import Any

PROJECT_ROOT = Path(__file__).resolve().parents[2]
KB_JSON_PATH = PROJECT_ROOT / "ayurvedic_kb" / "plants_kb.json"
SPECIES_CATALOG_PATH = PROJECT_ROOT / "medicinal_plant_dataset" / "species_catalog.csv"
DEFAULT_KB_DB_PATH = Path(os.environ.get("AYURVEDIC_KB_DB_PATH", str(PROJECT_ROOT / "data" / "ayurvedic_kb.sqlite")))

UNKNOWN_FIELD = "Unknown / Not verified in local Knowledge Base"

# Curated reference entries for core Indian Ayurvedic medicinal & toxic plants (strictly non-prescriptive).
CURATED_MONOGRAPHS: dict[str, dict[str, Any]] = {
    "Azadirachta indica": {
        "ayurvedic_name": "Nimba",
        "telugu_name": "Vepa (వేప)",
        "sanskrit_name": "Nimba / Arishta",
        "plant_parts_used": ["Leaves", "Bark", "Seed oil", "Twigs"],
        "associated_symptoms": ["itching", "rash", "redness", "skin irritation", "acne", "scaling", "fungal infection", "boils"],
        "traditional_uses": "Traditional blood purifier (Raktashodhaka), antimicrobial skin wash, oral hygiene, and superficial inflammatory skin support.",
        "preparation_methods": "Decoction (Kwatha) of fresh/dried leaves for external wash; diluted leaf paste (Lepa); cold-pressed seed oil diluted for topical skin use.",
        "administration_route": "Topical / external wash (Lepa / Kwatha); oral use only under practitioner supervision.",
        "contraindications": "Pregnancy, trying to conceive, infancy/young children (especially neem oil internally), severe liver or kidney impairment.",
        "side_effects": "Gastric irritation on oral intake; neem oil ingestion can cause vomiting, encephalopathy, or metabolic toxicity in children.",
        "drug_interactions": "May potentiate antidiabetic (hypoglycemic) drugs, immunosuppressants, and hepatotoxic medications.",
        "safety_warnings": "Never ingest neem seed oil; perform a small skin patch test before topical application to rule out contact allergy.",
        "dosage_information": "Reference text (API Vol. II): External decoction wash as needed; traditional internal leaf powder 1–3 g/day reported in texts — do not self-dose without practitioner review.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. II; IMPPAT 3.0 Monograph (Azadirachta indica).",
        "verification_status": "verified_reference_monograph",
    },
    "Curcuma longa": {
        "ayurvedic_name": "Haridra",
        "telugu_name": "Pasupu (పసుపు)",
        "sanskrit_name": "Haridra / Nisha",
        "plant_parts_used": ["Rhizome"],
        "associated_symptoms": ["redness", "inflammation", "itching", "swelling", "rash", "joint pain", "sore throat", "wound"],
        "traditional_uses": "Traditional anti-inflammatory (Shothahara), Varnya (skin complexion/healing support), respiratory and digestive soothing.",
        "preparation_methods": "Rhizome powder (Churna) in warm milk/water; topical paste (Lepa) mixed with water/rosewater for intact skin.",
        "administration_route": "Oral (dietary/Churna) and Topical (Lepa on intact skin).",
        "contraindications": "Bile duct obstruction, symptomatic gallstones, active bleeding disorders, upcoming surgery (stop 2 weeks prior).",
        "side_effects": "Mild dyspepsia, acid reflux, or nausea at high supplemental doses; temporary skin staining topically.",
        "drug_interactions": "Additive bleeding risk with anticoagulants/antiplatelets (warfarin, aspirin, clopidogrel); additive hypoglycemia with diabetes drugs.",
        "safety_warnings": "Avoid concentrated curcumin supplements during pregnancy or alongside blood thinners without physician approval.",
        "dosage_information": "Reference text (API Vol. I): Traditional Churna dose reported as 1–3 g/day; not an individualized treatment dose.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I; WHO Monographs on Selected Medicinal Plants Vol. 1.",
        "verification_status": "verified_reference_monograph",
    },
    "Ocimum tenuiflorum": {
        "ayurvedic_name": "Tulasi",
        "telugu_name": "Tulasi (తులసి)",
        "sanskrit_name": "Tulasi / Surasa",
        "plant_parts_used": ["Leaves", "Whole aerial part", "Seeds"],
        "associated_symptoms": ["cough", "fever", "cold", "sore throat", "nasal congestion", "shortness of breath", "mild itching", "headache"],
        "traditional_uses": "Traditional Shwasa-Kasa (respiratory) support, mild antipyretic infusion, adaptogenic stress support, and skin soothing.",
        "preparation_methods": "Warm herbal infusion/decoction (Kwatha/Phanta) of fresh leaves with ginger/black pepper; fresh leaf juice (Swarasa).",
        "administration_route": "Oral (decoction / tea) or topical leaf juice.",
        "contraindications": "Pregnancy (high doses may stimulate uterine tone), trying to conceive, bleeding disorders, pre-surgery.",
        "side_effects": "Mild nausea or mild blood-glucose lowering in sensitive individuals.",
        "drug_interactions": "May interact with anticoagulants/antiplatelets, antidiabetic agents, and sedative/thyroid drugs (lowers T4 in some reports).",
        "safety_warnings": "Do not rely on herbal infusions for high persistent fever, breathing difficulty, or suspected pneumonia/dengue — seek urgent medical care.",
        "dosage_information": "Reference text (API Vol. II): Leaf powder 2–3 g or fresh juice 5–10 ml reported traditionally; verify clinically.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. II; IMPPAT 3.0 Monograph (Ocimum tenuiflorum).",
        "verification_status": "verified_reference_monograph",
    },
    "Aloe vera": {
        "ayurvedic_name": "Kumari",
        "telugu_name": "Kalabanda (కలబంద)",
        "sanskrit_name": "Ghritakumari / Kumari",
        "plant_parts_used": ["Leaf gel (inner mucilage)", "Leaf latex (external/processed)"],
        "associated_symptoms": ["dryness", "burning", "redness", "sunburn", "irritation", "itching", "minor burn", "eczema"],
        "traditional_uses": "Topical cooling and moisturizing gel (Daha-prashamana) for dry, inflamed, sunburned, or irritated skin.",
        "preparation_methods": "Washed clear inner leaf gel (pulp) applied topically after removing yellow bitter latex (aloin).",
        "administration_route": "Topical on intact or mildly irritated skin; raw latex is NOT recommended for oral self-use.",
        "contraindications": "Oral aloe latex is contraindicated in pregnancy, lactation, children, inflammatory bowel disease, or intestinal obstruction.",
        "side_effects": "Occasional allergic contact dermatitis topically; abdominal cramping, diarrhea, and electrolyte loss if latex is ingested.",
        "drug_interactions": "Oral aloe may interact with digoxin, loop/thiazide diuretics, corticosteroids, and antidiabetic medicines.",
        "safety_warnings": "Use only clear inner gel topically after washing away yellow sap; never apply to deep open wounds or infected burns.",
        "dosage_information": "Topical thin layer 1–2 times daily as reported in reference texts; oral preparations require practitioner oversight.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I (Kumari); WHO Monographs Vol. 1.",
        "verification_status": "verified_reference_monograph",
    },
    "Centella asiatica": {
        "ayurvedic_name": "Mandukaparni",
        "telugu_name": "Saraswathi Aku (సరస్వతి ఆకు)",
        "sanskrit_name": "Mandukaparni",
        "plant_parts_used": ["Whole herb", "Leaves"],
        "associated_symptoms": ["scaling", "dryness", "wound", "skin irritation", "rash", "anxiety", "fatigue"],
        "traditional_uses": "Medhya (cognitive calm), wound healing (Vrana ropana), and chronic dry/scaly skin barrier support.",
        "preparation_methods": "Dried leaf powder (Churna), water extract/decoction, or topical paste/infused oil.",
        "administration_route": "Oral (controlled extract/powder) or Topical.",
        "contraindications": "Pregnancy, breastfeeding, pre-existing liver disease, upcoming surgery.",
        "side_effects": "Rare hepatotoxicity with prolonged high oral doses, mild headache, dizziness, or contact sensitivity.",
        "drug_interactions": "Additive sedation with CNS depressants/sedatives; potential hepatotoxicity with hepatotoxic drugs.",
        "safety_warnings": "Avoid prolonged high-dose oral intake (>6 weeks continuous) without liver enzyme monitoring and medical guidance.",
        "dosage_information": "Reference text (API Vol. IV): Powder 3–6 g/day traditionally reported; consult qualified practitioner.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. IV; WHO Monographs Vol. 1.",
        "verification_status": "verified_reference_monograph",
    },
    "Terminalia chebula": {
        "ayurvedic_name": "Haritaki",
        "telugu_name": "Karakkaya (కరక్కాయ)",
        "sanskrit_name": "Haritaki / Pathya",
        "plant_parts_used": ["Dried fruit pericarp"],
        "associated_symptoms": ["constipation", "bloating", "indigestion", "sore throat", "oral ulcer", "cough"],
        "traditional_uses": "Core Triphala component; mild Anulomana (bowel regulator), digestive support, and astringent gargle.",
        "preparation_methods": "Fruit pericarp powder (Churna) with warm water; decoction (Kwatha) for gargling or wound wash.",
        "administration_route": "Oral (Churna / Kwatha) or topical/gargle decoction.",
        "contraindications": "Pregnancy, severe dehydration, acute diarrhea, severe emaciation, recent blood loss.",
        "side_effects": "Loose stools, mild abdominal cramping if overused.",
        "drug_interactions": "May enhance hypoglycemic effect of antidiabetic drugs and alter oral drug absorption if diarrhea occurs.",
        "safety_warnings": "Avoid during pregnancy and acute watery diarrhea.",
        "dosage_information": "Reference text (API Vol. I): Traditional pericarp powder 3–6 g/day; practitioner guidance advised.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I.",
        "verification_status": "verified_reference_monograph",
    },
    "Phyllanthus emblica": {
        "ayurvedic_name": "Amalaki",
        "telugu_name": "Usirikaya (ఉసిరికాయ)",
        "sanskrit_name": "Amalaki / Dhatri",
        "plant_parts_used": ["Fruit pericarp", "Fresh fruit juice"],
        "associated_symptoms": ["acidity", "heartburn", "fatigue", "hair fall", "dryness", "constipation"],
        "traditional_uses": "Rasayana (rejuvenative), rich natural antioxidant/vitamin C source, cooling digestive and Triphala herb.",
        "preparation_methods": "Fresh fruit juice, dried pericarp powder (Churna), or Triphala/Chyawanprash formulation.",
        "administration_route": "Oral.",
        "contraindications": "Active diarrhea, caution in chronic kidney stone history (oxalate/vitamin C considerations) or hypoglycemia.",
        "side_effects": "Mild gastric acidity in empty stomach or loose stools at high amounts.",
        "drug_interactions": "May additive-lower blood glucose with antidiabetics or potentiate antiplatelet/anticoagulant medicines.",
        "safety_warnings": "Monitor blood sugar closely if combined with diabetes medication.",
        "dosage_information": "Reference text (API Vol. I): Dried fruit powder 3–6 g/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I.",
        "verification_status": "verified_reference_monograph",
    },
    "Withania somnifera": {
        "ayurvedic_name": "Ashwagandha",
        "telugu_name": "Pennerugadda (పెన్నేరుగడ్డ)",
        "sanskrit_name": "Ashwagandha",
        "plant_parts_used": ["Root"],
        "associated_symptoms": ["fatigue", "insomnia", "anxiety", "stress", "weakness", "joint pain"],
        "traditional_uses": "Balya & Rasayana (adaptogenic vitality, stress resilience, sleep and musculoskeletal recovery).",
        "preparation_methods": "Root powder (Churna) with warm milk or water; standardized decoction.",
        "administration_route": "Oral.",
        "contraindications": "Pregnancy, lactation, hyperthyroidism, hormone-sensitive conditions, autoimmune flare without doctor approval.",
        "side_effects": "Drowsiness, GI upset, rare reversible liver injury or thyrotoxicosis reported with extracts.",
        "drug_interactions": "Interacts with thyroid hormone replacement, sedatives/benzodiazepines, immunosuppressants, antihypertensives, and antidiabetics.",
        "safety_warnings": "Avoid during pregnancy and thyroid disorders unless monitored by a physician.",
        "dosage_information": "Reference text (API Vol. I): Root powder 3–6 g/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I; NIH NCCIH Herb Fact Sheet.",
        "verification_status": "verified_reference_monograph",
    },
    "Tinospora cordifolia": {
        "ayurvedic_name": "Guduchi",
        "telugu_name": "Tippa Teega (తిప్పతీగ)",
        "sanskrit_name": "Guduchi / Amrita",
        "plant_parts_used": ["Stem"],
        "associated_symptoms": ["fever", "joint pain", "fatigue", "itching", "rash", "loss of appetite"],
        "traditional_uses": "Jwaraghna (fever support), immunomodulatory Rasayana, and metabolic/skin inflammation support.",
        "preparation_methods": "Stem decoction (Kwatha), aqueous extract (Satva), or stem powder.",
        "administration_route": "Oral.",
        "contraindications": "Autoimmune conditions (SLE, RA flares), pregnancy/lactation, pre-existing liver disease.",
        "side_effects": "Rare idiosyncratic autoimmune-like hepatitis/liver injury reported with unverified products.",
        "drug_interactions": "Immunosuppressants (may counteract) and antidiabetic agents (hypoglycemia).",
        "safety_warnings": "Stop immediately if jaundice, dark urine, or right upper abdominal pain develops; seek urgent medical care for persistent high fever.",
        "dosage_information": "Reference text (API Vol. I): Stem powder 3–6 g or decoction 50–100 ml/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I.",
        "verification_status": "verified_reference_monograph",
    },
    "Moringa oleifera": {
        "ayurvedic_name": "Shigru",
        "telugu_name": "Munaga (మునగ)",
        "sanskrit_name": "Shigru",
        "plant_parts_used": ["Leaves", "Pods", "Seeds (culinary/topical)"],
        "associated_symptoms": ["fatigue", "weakness", "joint pain", "swelling", "mild inflammation"],
        "traditional_uses": "Nutritional leaf supplement, mild anti-inflammatory (Shothahara), and joint comfort support.",
        "preparation_methods": "Steamed culinary leaves/pods or dried leaf powder in food/warm water.",
        "administration_route": "Oral (culinary leaf/pod) or topical leaf poultice.",
        "contraindications": "Root and bark extracts are contraindicated in pregnancy (uterotonic alkaloids).",
        "side_effects": "Mild laxative effect or nausea if excessive leaf powder is taken on empty stomach.",
        "drug_interactions": "May affect levothyroxine, blood pressure medications, and antidiabetic drugs.",
        "safety_warnings": "Use only leaves/pods as food; avoid Moringa root/bark during pregnancy.",
        "dosage_information": "Culinary leaf use as food; reference powder ranges not standardized — avoid concentrated root/bark extracts.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. II (Shigru).",
        "verification_status": "verified_reference_monograph",
    },
    "Zingiber officinale": {
        "ayurvedic_name": "Shunthi / Ardraka",
        "telugu_name": "Allam / Sonti (అల్లం / సొంటి)",
        "sanskrit_name": "Shunthi (dried) / Ardraka (fresh)",
        "plant_parts_used": ["Rhizome"],
        "associated_symptoms": ["nausea", "vomiting", "indigestion", "bloating", "cough", "cold", "sore throat", "joint pain"],
        "traditional_uses": "Vishwabheshaja — traditional digestive stimulant (Deepana-Pachana), anti-nausea, cold/cough and joint warming herb.",
        "preparation_methods": "Fresh rhizome tea/infusion with honey or warm water; dried Shunthi powder.",
        "administration_route": "Oral.",
        "contraindications": "Active bleeding disorders, peptic ulcer flare/severe acid reflux, gallstones, high doses before surgery.",
        "side_effects": "Heartburn, mouth irritation, or mild stomach upset in sensitive individuals.",
        "drug_interactions": "Additive bleeding risk with anticoagulants/antiplatelets; additive glucose/BP lowering.",
        "safety_warnings": "Avoid large medicinal doses with blood thinners or severe bleeding symptoms.",
        "dosage_information": "Reference text (API Vol. I): Dried powder 1–2 g/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I & II.",
        "verification_status": "verified_reference_monograph",
    },
    "Cinnamomum camphora": {
        "ayurvedic_name": "Karpura",
        "telugu_name": "Karpooram (కర్పూరం)",
        "sanskrit_name": "Karpura",
        "plant_parts_used": ["Crystalline resin / essential distillate (external)"],
        "associated_symptoms": ["nasal congestion", "joint pain", "itching", "muscle ache", "insect bite"],
        "traditional_uses": "External counter-irritant/cooling analgesic balm and aromatic steam inhalation adjunct.",
        "preparation_methods": "Highly diluted (<1–3%) in carrier oil/balm for intact skin ONLY.",
        "administration_route": "External / Topical ONLY on intact skin (NEVER ingest household/synthetic camphor).",
        "contraindications": "Infants & young children (<2 years), broken/ulcerated skin, asthma flare, pregnancy, internal ingestion.",
        "side_effects": "Skin irritation or contact dermatitis; ingestion causes seizures, respiratory failure, and severe toxicity.",
        "drug_interactions": "Unknown systemic interactions externally; toxic internally.",
        "safety_warnings": "POISON RISK IF INGESTED: Keep strictly external and away from children, nostrils of infants, and open wounds.",
        "dosage_information": "External topical dilution only; internal ingestion is unsafe without clinical supervision.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) — Karpura; FDA OTC External Analgesic Monograph.",
        "verification_status": "verified_reference_monograph",
    },
    "Datura metel": {
        "ayurvedic_name": "Dhattura",
        "telugu_name": "Ummetta (ఉమ్మెత్త)",
        "sanskrit_name": "Dhattura",
        "plant_parts_used": ["TOXIC PLANT — tropane alkaloids in seeds, leaves, flowers"],
        "associated_symptoms": ["none recommended for self-use"],
        "traditional_uses": "Schedule E-1 poisonous herb in Ayurveda; only specialized purified (Shodhana) formulations used under strict physician care.",
        "preparation_methods": "NOT SAFE FOR HOME PREPARATION.",
        "administration_route": "Unsafe for self-administration.",
        "contraindications": "Strictly contraindicated for self-use, children, pregnancy, glaucoma, tachycardia, urinary retention.",
        "side_effects": "Anticholinergic poisoning: dilated pupils, dry flushed skin, hallucinations, tachycardia, seizures, coma, fatal toxicity.",
        "drug_interactions": "Severe synergy with anticholinergics, antihistamines, and psychiatric medications.",
        "safety_warnings": "HIGH TOXICITY WARNING: Contains atropine/scopolamine-like alkaloids. Do NOT ingest or apply home preparations.",
        "dosage_information": "NO SAFE HOME DOSAGE — Schedule E-1 toxic herb.",
        "source_details": "Drugs and Cosmetics Rules (India) Schedule E-1 Poisonous Substances; API Vol. IV.",
        "verification_status": "verified_reference_monograph",
    },
    "Calotropis gigantea": {
        "ayurvedic_name": "Arka",
        "telugu_name": "Jilledu (జిల్లేడు)",
        "sanskrit_name": "Arka",
        "plant_parts_used": ["Latex / Root (HIGH CAUTION — toxic cardiac glycosides)"],
        "associated_symptoms": ["joint pain", "swelling"],
        "traditional_uses": "Traditional external fomentation (warmed leaf) in specialist practice; milky latex is caustic and toxic.",
        "preparation_methods": "Do NOT ingest latex or raw extracts at home.",
        "administration_route": "Unsafe internally; raw latex irritates eyes and skin severely.",
        "contraindications": "Pregnancy, children, eye contact, open wounds, internal ingestion.",
        "side_effects": "Severe ocular injury/corneal edema from latex, blistering skin dermatitis, cardiac/GI poisoning if ingested.",
        "drug_interactions": "Additive cardiac toxicity with digoxin and beta-blockers if absorbed.",
        "safety_warnings": "HIGH TOXICITY / IRRITANT WARNING: Milky latex causes chemical burns and eye damage; never ingest.",
        "dosage_information": "NO SAFE HOME INTERNAL DOSAGE — Schedule E-1 irritant/toxic plant.",
        "source_details": "Drugs and Cosmetics Rules (India) Schedule E-1; API Vol. I (Arka).",
        "verification_status": "verified_reference_monograph",
    },
    "Ricinus communis": {
        "ayurvedic_name": "Eranda",
        "telugu_name": "Amudamu (ఆముదం)",
        "sanskrit_name": "Eranda",
        "plant_parts_used": ["Refined seed oil (Castor oil)", "Root"],
        "associated_symptoms": ["constipation", "joint pain", "swelling", "dryness"],
        "traditional_uses": "Warm external oil massage for joint stiffness; refined castor oil short-term laxative in texts (WHOLE SEEDS ARE DEADLY POISONOUS due to ricin).",
        "preparation_methods": "Use ONLY commercially refined, ricin-free castor oil externally or per medical advice; NEVER crush or eat raw seeds.",
        "administration_route": "Topical warm oil or strictly controlled oral refined oil.",
        "contraindications": "Pregnancy (induces uterine contractions), intestinal obstruction, appendicitis, abdominal pain of unknown cause, raw seeds.",
        "side_effects": "Abdominal cramps, diarrhea, electrolyte depletion; raw seeds cause fatal ricin poisoning.",
        "drug_interactions": "May alter absorption of oral drugs and potentiate diuretic potassium loss.",
        "safety_warnings": "RAW SEED TOXICITY WARNING: Castor seeds contain lethal ricin toxin. Never ingest raw seeds or unrefined homemade extracts.",
        "dosage_information": "Refined oil short-term only under practitioner direction; raw seeds strictly forbidden.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I & III (Eranda).",
        "verification_status": "verified_reference_monograph",
    },
    "Bacopa monnieri": {
        "ayurvedic_name": "Brahmi",
        "telugu_name": "Brahmi / Sambrani Aku (బ్రాహ్మి)",
        "sanskrit_name": "Brahmi",
        "plant_parts_used": ["Whole herb"],
        "associated_symptoms": ["anxiety", "stress", "insomnia", "memory", "fatigue"],
        "traditional_uses": "Medhya Rasayana supporting memory, mental calm, and stress resilience.",
        "preparation_methods": "Dried herb powder (Churna) or Medhya Ghrita / infusion.",
        "administration_route": "Oral.",
        "contraindications": "Pregnancy, bradycardia, peptic ulcer, biliary/urinary tract obstruction, thyroid excess.",
        "side_effects": "Mild stomach cramps, nausea, dry mouth, or drowsiness.",
        "drug_interactions": "Cholinergic/anticholinergic drugs, thyroid hormone, sedatives.",
        "safety_warnings": "Consult a clinician if taking thyroid or neurological medications.",
        "dosage_information": "Reference text (API Vol. II): Dried herb 1–3 g/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. II.",
        "verification_status": "verified_reference_monograph",
    },
    "Piper nigrum": {
        "ayurvedic_name": "Maricha",
        "telugu_name": "Miriyalu (మిరియాలు)",
        "sanskrit_name": "Maricha",
        "plant_parts_used": ["Dried fruit (Black peppercorn)"],
        "associated_symptoms": ["cough", "cold", "sore throat", "indigestion", "nasal congestion"],
        "traditional_uses": "Trikatu spice; bioenhancer, warming expectorant, and digestive stimulant.",
        "preparation_methods": "Crushed peppercorn boiled in Tulsi/ginger tea or with honey.",
        "administration_route": "Oral (culinary / warm decoction).",
        "contraindications": "Active gastritis, peptic ulcer, bleeding hemorrhoids, high Pitta irritation.",
        "side_effects": "Heartburn or gastric irritation in high quantities.",
        "drug_interactions": "Piperine inhibits CYP3A4 / P-gp and can raise blood levels of phenytoin, propranolol, theophylline, carbamazepine, cyclosporine.",
        "safety_warnings": "Concentrated black pepper/piperine supplements can alter prescription drug levels.",
        "dosage_information": "Culinary amounts; traditional powder 0.5–1 g/day reported in API Vol. III.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. III.",
        "verification_status": "verified_reference_monograph",
    },
    "Aegle marmelos": {
        "ayurvedic_name": "Bilva",
        "telugu_name": "Maredu (మారేడు)",
        "sanskrit_name": "Bilva",
        "plant_parts_used": ["Unripe/ripe fruit pulp", "Leaves", "Root"],
        "associated_symptoms": ["diarrhea", "bloating", "abdominal pain", "indigestion"],
        "traditional_uses": "Traditional Grahi (absorptive bowel stabilizer) for loose stools and digestive discomfort.",
        "preparation_methods": "Unripe dried fruit powder or ripe fruit sherbet.",
        "administration_route": "Oral.",
        "contraindications": "Chronic constipation (unripe fruit), pregnancy (leaf/bark extracts).",
        "side_effects": "Constipation if excessive unripe fruit is used.",
        "drug_interactions": "May additive-lower blood glucose with diabetes medications.",
        "safety_warnings": "Seek medical care for bloody diarrhea, severe dehydration, or fever.",
        "dosage_information": "Reference text (API Vol. I): Dried fruit pulp powder 3–6 g/day traditionally reported.",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. I.",
        "verification_status": "verified_reference_monograph",
    },
    "Punica granatum": {
        "ayurvedic_name": "Dadima",
        "telugu_name": "Danimma (దానిమ్మ)",
        "sanskrit_name": "Dadima",
        "plant_parts_used": ["Fruit arils/juice", "Dried fruit rind"],
        "associated_symptoms": ["diarrhea", "fatigue", "indigestion", "sore throat"],
        "traditional_uses": "Cooling nutritive fruit; astringent fruit rind decoction in digestive diarrhea support.",
        "preparation_methods": "Fresh juice for nutrition; small rind decoction externally/traditionally.",
        "administration_route": "Oral.",
        "contraindications": "Root/stem bark is toxic and unsafe for self-use; severe constipation.",
        "side_effects": "Mild GI upset with excessive rind extract.",
        "drug_interactions": "Pomegranate juice may inhibit CYP2C9/CYP3A4 (warfarin, statins, ACE inhibitors/antihypertensives).",
        "safety_warnings": "Never use pomegranate root bark at home; monitor INR if on warfarin.",
        "dosage_information": "Dietary fruit/juice; rind powder 3–6 g/day in API Vol. II (root bark excluded).",
        "source_details": "Ayurvedic Pharmacopoeia of India (API) Part I Vol. II & IV.",
        "verification_status": "verified_reference_monograph",
    },
    "Hibiscus rosa-sinensis": {
        "ayurvedic_name": "Japa",
        "telugu_name": "Mandara (మందార)",
        "sanskrit_name": "Japa / Rudrapushpa",
        "plant_parts_used": ["Flowers", "Leaves"],
        "associated_symptoms": ["hair fall", "scalp dryness", "itching", "mild inflammation"],
        "traditional_uses": "Keshya (scalp & hair conditioning paste/oil) and mild cooling floral infusion.",
        "preparation_methods": "Crushed flower/leaf paste for hair/scalp wash; infused coconut oil.",
        "administration_route": "Topical hair/scalp wash.",
        "contraindications": "Pregnancy (avoid internal floral extracts).",
        "side_effects": "Occasional scalp sensitivity.",
        "drug_interactions": "Internal extracts may affect blood pressure or estrogen-sensitive therapies.",
        "safety_warnings": "Best kept to external hair/scalp conditioning unless guided by a clinician.",
        "dosage_information": "Topical wash/oil as needed; internal dosage not standardized in API.",
        "source_details": "IMPPAT 3.0 & Classical Ayurvedic Nighantu references (Japa).",
        "verification_status": "verified_reference_monograph",
    },
    "Murraya koenigii": {
        "ayurvedic_name": "Kaidarya / Surabhinimba",
        "telugu_name": "Karivepaku (కరివేపాకు)",
        "sanskrit_name": "Kaidarya / Krishnanimba",
        "plant_parts_used": ["Leaves"],
        "associated_symptoms": ["indigestion", "nausea", "hair fall", "fatigue"],
        "traditional_uses": "Culinary digestive herb, carminative, and traditional hair-oil infusion.",
        "preparation_methods": "Culinary fresh leaves; leaf-infused hair oil.",
        "administration_route": "Oral (dietary) and Topical (hair oil).",
        "contraindications": "Allergy to Rutaceae citrus/curry leaves.",
        "side_effects": "Rare allergic sensitivity; generally safe in dietary amounts.",
        "drug_interactions": "High concentrated extracts may additive-lower blood sugar with antidiabetics.",
        "safety_warnings": "Do not treat diabetes solely with herbal leaves without glucose monitoring.",
        "dosage_information": "Normal culinary food use; no medicinal extract dose established.",
        "source_details": "IMPPAT 3.0 Monograph (Murraya koenigii); Indian culinary/traditional literature.",
        "verification_status": "verified_reference_monograph",
    },
}


def build_topic4_kb(force: bool = False) -> list[dict[str, Any]]:
    """Build or load the 391-species Topic 4 Ayurvedic Knowledge Base JSON."""
    if KB_JSON_PATH.is_file() and not force:
        try:
            data = json.loads(KB_JSON_PATH.read_text(encoding="utf-8"))
            if isinstance(data, list) and len(data) >= 391:
                return data
        except (OSError, json.JSONDecodeError):
            pass

    if not SPECIES_CATALOG_PATH.is_file():
        return []

    records: list[dict[str, Any]] = []
    with SPECIES_CATALOG_PATH.open("r", encoding="utf-8", newline="") as fh:
        for row in csv.DictReader(fh):
            sci = str(row.get("scientific_name") or "").strip()
            common = str(row.get("common_name") or "").strip()
            uses = str(row.get("medicinal_uses") or "").strip()
            mono = CURATED_MONOGRAPHS.get(sci)

            if mono:
                entry = {
                    "plant_id": row.get("plant_id", ""),
                    "common_name": common,
                    "scientific_name": sci,
                    "ayurvedic_name": mono["ayurvedic_name"],
                    "telugu_name": mono["telugu_name"],
                    "sanskrit_name": mono["sanskrit_name"],
                    "botanical_family": row.get("botanical_family", ""),
                    "plant_parts_used": mono["plant_parts_used"],
                    "associated_symptoms": mono["associated_symptoms"],
                    "traditional_uses": mono["traditional_uses"],
                    "preparation_methods": mono["preparation_methods"],
                    "administration_route": mono["administration_route"],
                    "contraindications": mono["contraindications"],
                    "side_effects": mono["side_effects"],
                    "drug_interactions": mono["drug_interactions"],
                    "safety_warnings": mono["safety_warnings"],
                    "dosage_information": mono["dosage_information"],
                    "source_details": mono["source_details"],
                    "verification_status": mono["verification_status"],
                    "leaf_morphology": {
                        "leaf_shape": row.get("leaf_shape", ""),
                        "leaf_margin": row.get("leaf_margin", ""),
                        "leaf_texture": row.get("leaf_texture", ""),
                    },
                }
            else:
                # Strict no-hallucination record for remaining species
                raw_syms = [
                    tok.strip().lower()
                    for tok in uses.replace("&", ",").replace(";", ",").split(",")
                    if tok.strip() and len(tok.strip()) >= 3
                ]
                entry = {
                    "plant_id": row.get("plant_id", ""),
                    "common_name": common,
                    "scientific_name": sci,
                    "ayurvedic_name": UNKNOWN_FIELD,
                    "telugu_name": UNKNOWN_FIELD,
                    "sanskrit_name": UNKNOWN_FIELD,
                    "botanical_family": row.get("botanical_family", "") or UNKNOWN_FIELD,
                    "plant_parts_used": ["Leaves (botanical specimen; medicinal parts not verified in local monograph)"],
                    "associated_symptoms": raw_syms[:8],
                    "traditional_uses": uses or UNKNOWN_FIELD,
                    "preparation_methods": UNKNOWN_FIELD,
                    "administration_route": UNKNOWN_FIELD,
                    "contraindications": UNKNOWN_FIELD,
                    "side_effects": UNKNOWN_FIELD,
                    "drug_interactions": UNKNOWN_FIELD,
                    "safety_warnings": "Unverified species monograph: do not ingest or prepare medicinally without verified pharmacopoeia consultation and positive botanical ID.",
                    "dosage_information": "Unknown / Not verified in local Knowledge Base — do not invent or guess dosage.",
                    "source_details": f"medicinal_plant_dataset/species_catalog.csv ({row.get('sources', 'botanical catalog')})",
                    "verification_status": "botanical_catalog_only_unverified_monograph",
                    "leaf_morphology": {
                        "leaf_shape": row.get("leaf_shape", ""),
                        "leaf_margin": row.get("leaf_margin", ""),
                        "leaf_texture": row.get("leaf_texture", ""),
                    },
                }
            records.append(entry)

    KB_JSON_PATH.parent.mkdir(parents=True, exist_ok=True)
    KB_JSON_PATH.write_text(json.dumps(records, indent=2, ensure_ascii=False), encoding="utf-8")
    _sync_sqlite_kb(records, DEFAULT_KB_DB_PATH)
    return records


def _sync_sqlite_kb(records: list[dict[str, Any]], db_path: Path) -> None:
    db_path.parent.mkdir(parents=True, exist_ok=True)
    with sqlite3.connect(str(db_path)) as conn:
        conn.execute(
            """
            CREATE TABLE IF NOT EXISTS ayurvedic_kb_plants (
                plant_id TEXT PRIMARY KEY,
                common_name TEXT,
                scientific_name TEXT,
                ayurvedic_name TEXT,
                telugu_name TEXT,
                sanskrit_name TEXT,
                botanical_family TEXT,
                associated_symptoms_json TEXT,
                traditional_uses TEXT,
                verification_status TEXT,
                record_json TEXT
            )
            """
        )
        conn.execute("DELETE FROM ayurvedic_kb_plants")
        for rec in records:
            conn.execute(
                """
                INSERT INTO ayurvedic_kb_plants (
                    plant_id, common_name, scientific_name, ayurvedic_name,
                    telugu_name, sanskrit_name, botanical_family,
                    associated_symptoms_json, traditional_uses,
                    verification_status, record_json
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    rec["plant_id"],
                    rec["common_name"],
                    rec["scientific_name"],
                    rec["ayurvedic_name"],
                    rec["telugu_name"],
                    rec["sanskrit_name"],
                    rec["botanical_family"],
                    json.dumps(rec["associated_symptoms"], ensure_ascii=False),
                    rec["traditional_uses"],
                    rec["verification_status"],
                    json.dumps(rec, ensure_ascii=False),
                ),
            )
        conn.commit()


def query_topic4_kb(
    *,
    plant_names: list[str] | None = None,
    symptom_keywords: list[str] | None = None,
    skin_conditions: list[str] | None = None,
    limit: int = 5,
) -> list[dict[str, Any]]:
    """Query the 391-species Topic 4 Ayurvedic Knowledge Base by plant names, symptoms, or skin conditions."""
    records = build_topic4_kb()
    p_terms = [p.strip().lower() for p in (plant_names or []) if p and p.strip()]
    s_terms = [s.strip().lower() for s in (symptom_keywords or []) if s and s.strip()]
    c_terms = [c.strip().lower() for c in (skin_conditions or []) if c and c.strip()]

    if not (p_terms or s_terms or c_terms):
        return []

    # Expand dermatology condition keywords cleanly for symptom matching
    cond_to_syms = {
        "acne": ["acne", "skin irritation", "inflammation", "redness"],
        "eczema": ["eczema", "itching", "dryness", "redness", "rash"],
        "contact dermatitis": ["itching", "rash", "redness", "skin irritation"],
        "psoriasis": ["scaling", "redness", "inflammation", "dryness"],
        "urticaria": ["itching", "rash", "swelling"],
        "fungal": ["fungal infection", "itching", "scaling"],
        "vitiligo": [],  # Vitiligo has no unverified herbal cure claim in KB!
        "herpes": [],
        "impetigo": [],
    }
    for cond in c_terms:
        for key, mapped in cond_to_syms.items():
            if key in cond:
                for m in mapped:
                    if m not in s_terms:
                        s_terms.append(m)

    scored: list[tuple[int, list[str], dict[str, Any]]] = []
    for rec in records:
        score = 0
        matched_by: list[str] = []
        id_hay = " ".join(
            [
                rec["plant_id"],
                rec["scientific_name"],
                rec["common_name"],
                rec["ayurvedic_name"],
                rec["telugu_name"],
                rec["sanskrit_name"],
            ]
        ).lower()
        for p in p_terms:
            if p in id_hay:
                score += 10
                matched_by.append(f"plant:{p}")

        sym_hay = " ".join(rec.get("associated_symptoms") or []).lower() + " " + rec["traditional_uses"].lower()
        for s in s_terms:
            if s in sym_hay:
                score += 3
                matched_by.append(f"symptom:{s}")

        if score > 0:
            if rec["verification_status"] == "verified_reference_monograph":
                score += 2
            scored.append((score, matched_by, rec))

    scored.sort(key=lambda item: item[0], reverse=True)
    out: list[dict[str, Any]] = []
    for score, matched_by, rec in scored[:limit]:
        item = dict(rec)
        item["match_score"] = score
        item["matched_by"] = matched_by
        out.append(item)
    return out
