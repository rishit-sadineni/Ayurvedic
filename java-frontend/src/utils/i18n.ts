export type AppLanguage = 'English' | 'Hindi' | 'Telugu' | 'Sanskrit & English';

export interface AppStrings {
  // Brand & Header
  brandSubtitle: string;
  navOverview: string;
  navAnalytics: string;
  navCompare: string;
  navGraph: string;
  navMyPlants: string;
  navDashboard: string;
  navIdentify: string;
  navSymptoms: string;
  navAiAnalysis: string;
  navKnowledgeBase: string;
  navComparePlants: string;
  navKnowledgeGraph: string;
  navReports: string;
  navAiAssistant: string;
  navSettings: string;
  navSignOut: string;
  navSectionLabel: string;

  // Header Popovers & Search
  savedHerbarium: string;
  browseAll: string;
  noSavedPlants: string;
  searchPlaceholderShort: string;
  searchPlaceholder: string;
  recentSearches: string;
  medicinalPlants: string;
  allPlants: string;
  noMatchingPlants: string;
  symptomsWellness: string;
  analyzer: string;
  noMatchingSymptoms: string;
  reportsTools: string;
  allReports: string;
  noDirectMatches: string;
  askAiAbout: string;
  escHint: string;
  closeSearch: string;
  notifications: string;
  newCount: string;
  readAll: string;
  profilePreferences: string;
  myAnalysisHistory: string;
  aiResearchStudio: string;
  securityAccount: string;
  apiConnected: string;
  apiChecking: string;
  apiOffline: string;
  signedOutTitle: string;
  returnToWorkspace: string;

  // Hero & Dashboard
  greetingMorning: string;
  greetingAfternoon: string;
  greetingEvening: string;
  heroTitle: string;
  heroSubtitle: string;
  brandPhilosophy: string;
  quickIdentify: string;
  quickSymptoms: string;
  quickAiAnalysis: string;
  quickCompare: string;
  quickGraph: string;

  // Botanical Centerpiece
  stage3dBadge: string;
  stagePhotoBadge: string;
  savePlant: string;
  savedBadge: string;
  fullProfile: string;
  aiMatchConfidence: string;
  keyBioactives: string;
  pharmacologicalAction: string;
  botanicalIdentity: string;
  dravyagunaEnergetics: string;
  classicalReference: string;
  partsCitations: string;
  familyLabel: string;

  // Analytics, Details & Timeline Panels
  aiAnalyticsTag: string;
  intelligenceActivity: string;
  trend: string;
  modules: string;
  reportsLabel: string;
  savedPlantsLabel: string;
  archiveLabel: string;
  detailsLink: string;
  plantIntelligenceTag: string;
  sectionClassification: string;
  sectionUsesParts: string;
  sectionPropertiesPreps: string;
  sectionSafetyRefs: string;
  rasaLabel: string;
  viryaLabel: string;
  vipakaLabel: string;
  doshaAffinity: string;
  nativeRegion: string;
  sourcesTitle: string;
  viewFullProfile: string;
  compareBtn: string;
  recentActivityTag: string;
  analysisTimeline: string;
  viewAll: string;
  filterAll: string;
  filterIds: string;
  filterSymptoms: string;
  filterAi: string;
  noFilteredActivity: string;

  // Dashboard Dossier & Discovery & Launchers
  dossierSubtitle: string;
  dossierHeading: string;
  askAiAboutHerb: string;
  symptomMatch: string;
  rasaTaste: string;
  viryaVipaka: string;
  traditionalPreps: string;
  associatedWellnessFocus: string;
  verifiedKnowledgeArchive: string;
  traditionalAppsHeading: string;
  identifyLiveSpecimen: string;
  botanicalMonograph: string;
  partsUsedLabel: string;
  documentedTraditionalUses: string;
  fullMonographDosages: string;
  openProfile: string;
  activeProperties: string;
  safetyClassicalAuthorities: string;
  discoveryTag: string;
  discoveryTitle: string;
  discoverySubtitle: string;
  exploreFullArchive: string;
  viewDetails: string;
  sideBySideTag: string;
  compareBotanicalsTitle: string;
  compareBotanicalsDesc: string;
  compareNow: string;
  interactiveExplorerTag: string;
  knowledgeGraphTitle: string;
  knowledgeGraphDesc: string;
  launchKnowledgeGraph: string;

  // Floating AI Assistant
  askAyurvedaAi: string;
  aiAssistantSubtitle: string;
  fullStudio: string;
  aiWelcomeMessage: string;
  aiDisconnectedTitle: string;
  exploreKnowledgeBase: string;
  fullAiAnalysis: string;
  consultingAi: string;
  suggestedPrompts: string;
  chatPlaceholder: string;

  // Compare & Knowledge Graph Pages
  compareBadge: string;
  comparePageTitle: string;
  comparePageDesc: string;
  firstBotanical: string;
  secondBotanical: string;
  documentedOverlap: string;
  complementaryProfiles: string;
  askAiCompareBoth: string;
  specimenA: string;
  specimenB: string;
  profileBtn: string;
  rowScientificFamily: string;
  rowDravyaguna: string;
  rowPartsUsed: string;
  rowTraditionalUses: string;
  rowPrepMethods: string;
  rowSafetyPrecautions: string;
  rowReferences: string;
  graphBadge: string;
  graphPageTitle: string;
  graphPageDesc: string;
  focalPlantLabel: string;
  verifiedConnections: string;
  focusBtn: string;
  openMonograph: string;
  exploreSymptomAnalyzer: string;

  // Plant Identification Page
  visionBadge: string;
  identifyTitle: string;
  identifySubtitle: string;
  dragDropPhoto: string;
  supportedFormats: string;
  useSampleTulsi: string;
  removeImage: string;
  uploadImage: string;
  cameraCapture: string;
  analyzePlant: string;
  analyzingSpecimen: string;
  readyForIdTitle: string;
  readyForIdDesc: string;
  extractingMorphology: string;
  contactingEndpoint: string;
  confidenceMatch: string;
  categoryLabel: string;
  analyzeWithAi: string;
  viewFullDetails: string;
  savedToMyPlants: string;
  saveToMyPlants: string;
  generateReport: string;
  medicinalProperties: string;
  plantPartsUsed: string;
  traditionalAyurvedicUses: string;
  prepMethodsTitle: string;
  precautionsTitle: string;

  // Symptom Analysis Page
  symptomBadge: string;
  symptomTitle: string;
  symptomSubtitle: string;
  educationalDisclaimer: string;
  symptomSearchPlaceholder: string;
  selectSymptomsLabel: string;
  selectedCount: string;
  clearAll: string;
  selectPromptEmpty: string;
  durationLabel: string;
  severityLabel: string;
  observationsLabel: string;
  observationsPlaceholder: string;
  evaluatingContext: string;
  analyzeSymptomsBtn: string;
  symptomEmptyTitle: string;
  symptomEmptyDesc: string;
  symptomSummary: string;
  saveBtn: string;
  doshaInfoTitle: string;
  relevantConcepts: string;
  traditionalAppsTitle: string;
  relatedMedicinalPlants: string;
  supportingReferences: string;
  educationalPrecautions: string;

  // AI Analysis Page
  aiEngineBadge: string;
  aiAnalysisTitle: string;
  aiAnalysisSubtitle: string;
  aiInputPlaceholder: string;
  analyzingLabel: string;
  analyzeWithAiBtn: string;
  exampleQuestionsLabel: string;
  saveResults: string;
  exportAnalysis: string;
  generatePdf: string;
  askFollowUp: string;
  plantIntelligenceTitle: string;
  ayurvedicClassificationTitle: string;
  plantToSymptomTitle: string;
  knowledgeReferencesTitle: string;

  // Knowledge Base Page
  kbBadge: string;
  kbTitle: string;
  kbSubtitle: string;
  backToKb: string;
  kbEmptyTitle: string;
  kbEmptyDesc: string;
  viewFullProfileArrow: string;
  doshaEffectLabel: string;
  vipakaRegionLabel: string;
  medicinalPropsParts: string;
  associatedContexts: string;
  traditionalUsesLabel: string;
  classicalReferencesLabel: string;

  // Reports Page
  reportsBadge: string;
  reportsTitle: string;
  reportsSubtitle: string;
  reportsSearchPlaceholder: string;
  sortLabel: string;
  sortNewest: string;
  sortOldest: string;
  sortTitle: string;
  noReportsTitle: string;
  noReportsDesc: string;
  colReportId: string;
  colReportTitle: string;
  colAnalysisType: string;
  colPlantOrSymptom: string;
  colDateCreated: string;
  colStatus: string;
  colActions: string;

  // Settings Page
  settingsBadge: string;
  settingsTitle: string;
  settingsSubtitle: string;
  saveChanges: string;
  profileSection: string;
  editProfile: string;
  doneEditing: string;
  fullNameLabel: string;
  emailLabel: string;
  preferencesSection: string;
  themeLabel: string;
  interfaceLanguageLabel: string;
  notificationsPref: string;
  notificationsPrefDesc: string;
  compactTelemetry: string;
  compactTelemetryDesc: string;
  aiPrefsSection: string;
  aiLangStyleLabel: string;
  responseDetailLabel: string;
  includeRefsPref: string;
  showDisclaimersPref: string;
  securitySection: string;
  changePassword: string;
  updatePassword: string;
  activeSession: string;
  logoutBtn: string;
  additionalInfoSection: string;
}

const ENGLISH_STRINGS: AppStrings = {
  brandSubtitle: 'Nature Meets Intelligence',
  navOverview: 'Overview',
  navAnalytics: 'Analytics',
  navCompare: 'Compare',
  navGraph: 'Graph',
  navMyPlants: 'My Plants',
  navDashboard: 'Dashboard',
  navIdentify: 'Plant Identification',
  navSymptoms: 'Symptom Analysis',
  navAiAnalysis: 'AI Analysis',
  navKnowledgeBase: 'Knowledge Base',
  navComparePlants: 'Compare Plants',
  navKnowledgeGraph: 'Knowledge Graph',
  navReports: 'Previous Reports',
  navAiAssistant: 'AI Assistant',
  navSettings: 'Settings',
  navSignOut: 'Sign Out',
  navSectionLabel: 'Navigation',

  savedHerbarium: 'Saved Herbarium',
  browseAll: 'Browse all',
  noSavedPlants: 'No saved plants yet. Bookmark plants from Discovery or Knowledge Base.',
  searchPlaceholderShort: 'Search plants, symptoms...',
  searchPlaceholder: 'Search plants, symptoms, or classical monographs...',
  recentSearches: 'Recent Searches',
  medicinalPlants: 'Medicinal Plants',
  allPlants: 'All Plants',
  noMatchingPlants: 'No matching plants found.',
  symptomsWellness: 'Symptoms & Wellness',
  analyzer: 'Analyzer',
  noMatchingSymptoms: 'No matching symptoms found.',
  reportsTools: 'Reports & Tools',
  allReports: 'All Reports',
  noDirectMatches: 'No direct local records matched',
  askAiAbout: 'Ask AUSHIQ about',
  escHint: 'Press ESC or click outside to close',
  closeSearch: 'Close Search',
  notifications: 'Notifications',
  newCount: 'new',
  readAll: 'Read all',
  profilePreferences: 'Profile & Preferences',
  myAnalysisHistory: 'My Analysis History',
  aiResearchStudio: 'AI Research Studio',
  securityAccount: 'Security & Account',
  apiConnected: 'Java API Connected',
  apiChecking: 'Checking API...',
  apiOffline: 'Archive Mode (Backend Offline)',
  signedOutTitle: 'Session Signed Out',
  returnToWorkspace: 'Return to AUSHIQ Workspace',

  greetingMorning: 'Good Morning',
  greetingAfternoon: 'Good Afternoon',
  greetingEvening: 'Good Evening',
  heroTitle: 'What would you like to discover today?',
  heroSubtitle:
    'Explore medicinal plants, discover traditional Ayurvedic knowledge, and uncover botanical insights powered by AI.',
  brandPhilosophy: 'Nature Meets Intelligence — Ancient Ayurvedic knowledge combined with modern artificial intelligence.',
  quickIdentify: 'Identify a Plant',
  quickSymptoms: 'Analyze Symptoms',
  quickAiAnalysis: 'AI Analysis',
  quickCompare: 'Compare Plants',
  quickGraph: 'Knowledge Graph',

  stage3dBadge: 'Interactive 3D Botanical Stage · Drag or Hover Hotspots',
  stagePhotoBadge: 'Botanical Specimen Stage · Hover Annotations',
  savePlant: 'Save Plant',
  savedBadge: 'Saved',
  fullProfile: 'Full Profile',
  aiMatchConfidence: 'AI Match Confidence',
  keyBioactives: 'Key Bioactives',
  pharmacologicalAction: 'Pharmacological Action',
  botanicalIdentity: 'Botanical Identity',
  dravyagunaEnergetics: 'Dravyaguna Energetics',
  classicalReference: 'Classical Reference',
  partsCitations: 'Parts & Citations',
  familyLabel: 'Family',

  aiAnalyticsTag: 'AI Analytics',
  intelligenceActivity: 'Intelligence Activity',
  trend: 'Trend',
  modules: 'Modules',
  reportsLabel: 'Reports',
  savedPlantsLabel: 'Saved Plants',
  archiveLabel: 'Archive',
  detailsLink: 'Details',
  plantIntelligenceTag: 'Plant Intelligence',
  sectionClassification: 'Botanical & Ayurvedic Classification',
  sectionUsesParts: 'Traditional Uses & Parts Used',
  sectionPropertiesPreps: 'Documented Properties & Preparations',
  sectionSafetyRefs: 'Safety, Precautions & References',
  rasaLabel: 'Rasa',
  viryaLabel: 'Virya',
  vipakaLabel: 'Vipaka',
  doshaAffinity: 'Dosha Affinity',
  nativeRegion: 'Native Region',
  sourcesTitle: 'Classical & Pharmacopoeia Sources',
  viewFullProfile: 'View Full Profile',
  compareBtn: 'Compare',
  recentActivityTag: 'Recent Activity',
  analysisTimeline: 'Analysis Timeline',
  viewAll: 'View All',
  filterAll: 'All',
  filterIds: 'IDs',
  filterSymptoms: 'Symptoms',
  filterAi: 'AI',
  noFilteredActivity: 'No activity recorded under this filter yet.',

  dossierSubtitle: 'Dravyaguna Pharmacognosy',
  dossierHeading: 'Ayurvedic Energetics & Preparation Dossier',
  askAiAboutHerb: 'Ask AI About Herb',
  symptomMatch: 'Symptom Match',
  rasaTaste: 'Rasa (Taste)',
  viryaVipaka: 'Virya & Vipaka',
  traditionalPreps: 'Traditional Preparations',
  associatedWellnessFocus: 'Associated Wellness Focus',
  verifiedKnowledgeArchive: 'Verified Knowledge Archive',
  traditionalAppsHeading: 'Traditional Applications & Classical Sources',
  identifyLiveSpecimen: 'Identify Live Specimen',
  botanicalMonograph: 'Botanical Monograph',
  partsUsedLabel: 'Parts Used:',
  documentedTraditionalUses: 'Documented Traditional Uses',
  fullMonographDosages: 'Full monograph & dosages',
  openProfile: 'Open Profile',
  activeProperties: 'Active Properties',
  safetyClassicalAuthorities: 'Safety & Classical Authorities',
  discoveryTag: 'Curated Botanical Discovery',
  discoveryTitle: 'Discover Medicinal Plants',
  discoverySubtitle: 'Curated monographs from the Ayurvedic botanical archive',
  exploreFullArchive: 'Explore Full Archive',
  viewDetails: 'View Details',
  sideBySideTag: 'Side-by-Side Comparison',
  compareBotanicalsTitle: 'Compare Ayurvedic Botanicals',
  compareBotanicalsDesc:
    'Contrast botanical family, Rasa–Virya–Vipaka energetics, parts used, traditional preparations, and documented safety precautions.',
  compareNow: 'Compare Plants Now',
  interactiveExplorerTag: 'Interactive React Flow Explorer',
  knowledgeGraphTitle: 'Botanical Knowledge Graph',
  knowledgeGraphDesc:
    'Trace verified connections linking medicinal plants to taxonomic families, anatomical parts, wellness symptoms, and Samhita citations.',
  launchKnowledgeGraph: 'Launch Knowledge Graph',

  askAyurvedaAi: 'Ask AUSHIQ',
  aiAssistantSubtitle: 'Liquid Botanical Intelligence Assistant',
  fullStudio: 'Full Studio',
  aiWelcomeMessage:
    'Namaste! I am AUSHIQ. Ask about medicinal plants, Rasa–Virya–Vipaka profiles, comparisons, or classical Samhita references.',
  aiDisconnectedTitle: 'AI Backend Disconnected',
  exploreKnowledgeBase: 'Explore Knowledge Base',
  fullAiAnalysis: 'Full AI Analysis',
  consultingAi: 'Consulting botanical intelligence...',
  suggestedPrompts: 'Suggested Prompts',
  chatPlaceholder: 'Ask about plants, doshas, or references...',

  compareBadge: 'Side-by-Side Monograph Intelligence',
  comparePageTitle: 'Compare Medicinal Plants',
  comparePageDesc:
    'Contrast botanical taxonomy, Dravyaguna energetics, traditional applications, and documented safety considerations from verified Ayurvedic records.',
  firstBotanical: 'First Botanical',
  secondBotanical: 'Second Botanical',
  documentedOverlap: 'Documented Overlap:',
  complementaryProfiles: 'Complementary distinct action profiles',
  askAiCompareBoth: 'Ask AI to Compare Both',
  specimenA: 'Specimen A',
  specimenB: 'Specimen B',
  profileBtn: 'Profile',
  rowScientificFamily: 'Scientific Name & Family',
  rowDravyaguna: 'Dravyaguna Profile (Rasa · Virya · Dosha)',
  rowPartsUsed: 'Parts Used',
  rowTraditionalUses: 'Traditional Uses',
  rowPrepMethods: 'Preparation Methods',
  rowSafetyPrecautions: 'Safety Precautions',
  rowReferences: 'Supporting References',
  graphBadge: 'Interactive Relationship Explorer',
  graphPageTitle: 'Botanical Knowledge Graph',
  graphPageDesc:
    'Explore verified relationships connecting medicinal plants, botanical families, parts used, associated wellness symptoms, preparations, and classical Ayurvedic references.',
  focalPlantLabel: 'Focal Plant:',
  verifiedConnections: 'Verified Knowledge Connections',
  focusBtn: 'Focus',
  openMonograph: 'Open Monograph',
  exploreSymptomAnalyzer: 'Explore Symptom in Analyzer',

  visionBadge: 'Botanical Vision Engine',
  identifyTitle: 'Discover the Identity of Any Plant',
  identifySubtitle:
    'Upload a clear leaf, flower, or whole-plant photo for Ayurvedic taxonomic & medicinal insight.',
  dragDropPhoto: 'Drag & drop a botanical photo',
  supportedFormats: 'Supported formats: JPG, PNG, WEBP · Clear daylight leaf capture recommended',
  useSampleTulsi: 'Use Sample Tulsi Photo',
  removeImage: 'Remove Image',
  uploadImage: 'Upload Image',
  cameraCapture: 'Camera Capture',
  analyzePlant: 'Analyze Plant',
  analyzingSpecimen: 'Analyzing Botanical Specimen...',
  readyForIdTitle: 'Ready for Botanical Identification',
  readyForIdDesc:
    'Upload or capture a plant image on the left and click Analyze Plant to inspect species identity, Ayurvedic classification, traditional uses, and safety precautions.',
  extractingMorphology: 'Extracting Leaf Morphology & Phytochemical Profile...',
  contactingEndpoint: 'Contacting AUSHIQ botanical classification endpoint.',
  confidenceMatch: 'Confidence',
  categoryLabel: 'Category',
  analyzeWithAi: 'Analyze with AI',
  viewFullDetails: 'View Full Details',
  savedToMyPlants: 'Saved to My Plants',
  saveToMyPlants: 'Save to My Plants',
  generateReport: 'Generate Report',
  medicinalProperties: 'Medicinal Properties',
  plantPartsUsed: 'Plant Parts Used',
  traditionalAyurvedicUses: 'Traditional Ayurvedic Uses',
  prepMethodsTitle: 'Preparation Methods',
  precautionsTitle: 'Precautions',

  symptomBadge: 'Ayurvedic Wellness Explorer',
  symptomTitle: 'Understand Your Symptoms Naturally',
  symptomSubtitle:
    'Explore traditional Ayurvedic dosha concepts and botanical relationships for educational learning.',
  educationalDisclaimer: 'Educational Ayurvedic insights only — not a medical diagnosis.',
  symptomSearchPlaceholder: 'Search symptoms (e.g., bloating, stress, cough)...',
  selectSymptomsLabel: 'Select Symptoms',
  selectedCount: 'Selected',
  clearAll: 'Clear all',
  selectPromptEmpty: 'Select one or more symptoms above to begin.',
  durationLabel: 'Duration',
  severityLabel: 'Severity',
  observationsLabel: 'Additional Observations',
  observationsPlaceholder: 'Time of day, diet pattern, seasonal context...',
  evaluatingContext: 'Evaluating Ayurvedic Context...',
  analyzeSymptomsBtn: 'Analyze Symptoms',
  symptomEmptyTitle: 'Ayurvedic Symptom Context Workspace',
  symptomEmptyDesc:
    'Select your symptoms, duration, and severity on the left, then click Analyze Symptoms to explore classical Dosha associations and supportive medicinal plants.',
  symptomSummary: 'Symptom Summary',
  saveBtn: 'Save',
  doshaInfoTitle: 'Traditionally Associated Dosha Information',
  relevantConcepts: 'Relevant Ayurvedic Concepts',
  traditionalAppsTitle: 'Traditional Applications',
  relatedMedicinalPlants: 'Related Medicinal Plants',
  supportingReferences: 'Supporting References',
  educationalPrecautions: 'Educational Precautions',

  aiEngineBadge: 'Dravyaguna Intelligence Engine',
  aiAnalysisTitle: 'Intelligence Powered by Ayurveda',
  aiAnalysisSubtitle:
    'Ask natural-language questions to explore plant comparisons, Ayurvedic pharmacology, and classical citations.',
  aiInputPlaceholder: 'Ask any Ayurvedic botanical or comparative question...',
  analyzingLabel: 'Analyzing...',
  analyzeWithAiBtn: 'Analyze with AI',
  exampleQuestionsLabel: 'Example Questions',
  saveResults: 'Save Results',
  exportAnalysis: 'Export Analysis',
  generatePdf: 'Generate PDF',
  askFollowUp: 'Ask Follow-up Question',
  plantIntelligenceTitle: 'Plant Intelligence',
  ayurvedicClassificationTitle: 'Ayurvedic Classification',
  plantToSymptomTitle: 'Plant-to-Symptom Relationships',
  knowledgeReferencesTitle: 'Knowledge References',

  kbBadge: 'Digital Botanical Encyclopedia',
  kbTitle: 'Explore the Wisdom of Ayurveda',
  kbSubtitle: 'Search classical medicinal plants, preparation rituals, and Dravyaguna monographs.',
  backToKb: 'Back to Knowledge Base',
  kbEmptyTitle: 'No matching botanical monographs found',
  kbEmptyDesc: 'Try clearing your search or switching the active filter category.',
  viewFullProfileArrow: 'View Details',
  doshaEffectLabel: 'Dosha Effect',
  vipakaRegionLabel: 'Vipaka & Region',
  medicinalPropsParts: 'Medicinal Properties & Parts Used',
  associatedContexts: 'Associated Wellness Contexts',
  traditionalUsesLabel: 'Traditional Uses',
  classicalReferencesLabel: 'Classical References',

  reportsBadge: 'Saved Monographs & Assessments',
  reportsTitle: 'Your Analysis History',
  reportsSubtitle:
    'Search, inspect, print to PDF, or share your previous Ayurvedic plant & symptom reports.',
  reportsSearchPlaceholder: 'Search by report ID, title, plant, or symptom...',
  sortLabel: 'Sort:',
  sortNewest: 'Newest',
  sortOldest: 'Oldest',
  sortTitle: 'Title',
  noReportsTitle: 'No reports match your filters',
  noReportsDesc: 'Generate a new report from Plant Identification, Symptom Analysis, or AI Analysis.',
  colReportId: 'Report ID',
  colReportTitle: 'Report Title',
  colAnalysisType: 'Analysis Type',
  colPlantOrSymptom: 'Plant or Symptom',
  colDateCreated: 'Date Created',
  colStatus: 'Status',
  colActions: 'Actions',

  settingsBadge: 'Workspace & Account Controls',
  settingsTitle: 'Personalize Your Experience',
  settingsSubtitle:
    'Manage your profile, AI response preferences, security settings, and backend connectivity.',
  saveChanges: 'Save Changes',
  profileSection: 'Profile',
  editProfile: 'Edit Profile',
  doneEditing: 'Done Editing',
  fullNameLabel: 'Full Name',
  emailLabel: 'Email Address',
  preferencesSection: 'Preferences',
  themeLabel: 'Theme',
  interfaceLanguageLabel: 'Interface Language',
  notificationsPref: 'Notifications',
  notificationsPrefDesc: 'Alert when identification or monograph jobs finish',
  compactTelemetry: 'Dashboard Compact Telemetry',
  compactTelemetryDesc: 'Highlight condensed plant metrics on overview cards',
  aiPrefsSection: 'AI Preferences',
  aiLangStyleLabel: 'Preferred AI Language Style',
  responseDetailLabel: 'Response Detail',
  includeRefsPref: 'Include Classical Samhita References',
  showDisclaimersPref: 'Always Display Educational Safety Disclaimers',
  securitySection: 'Security & Sessions',
  changePassword: 'Change Password',
  updatePassword: 'Update Password',
  activeSession: 'Active Session',
  logoutBtn: 'Logout',
  additionalInfoSection: 'Additional Information',
};

const HINDI_STRINGS: AppStrings = {
  brandSubtitle: 'प्रकृति और बुद्धिमत्ता का संगम',
  navOverview: 'अवलोकन',
  navAnalytics: 'विश्लेषण',
  navCompare: 'तुलना',
  navGraph: 'ज्ञान ग्राफ',
  navMyPlants: 'मेरे पौधे',
  navDashboard: 'डैशबोर्ड',
  navIdentify: 'पौधे की पहचान',
  navSymptoms: 'लक्षण विश्लेषण',
  navAiAnalysis: 'AI विश्लेषण',
  navKnowledgeBase: 'आयुर्वेद ज्ञान कोष',
  navComparePlants: 'पौधों की तुलना',
  navKnowledgeGraph: 'वनस्पति ज्ञान ग्राफ',
  navReports: 'पिछली रिपोर्ट्स',
  navAiAssistant: 'AI सहायक',
  navSettings: 'सेटिंग्स',
  navSignOut: 'साइन आउट',
  navSectionLabel: 'नेविगेशन',

  savedHerbarium: 'सहेजा गया हर्बेरियम',
  browseAll: 'सभी देखें',
  noSavedPlants: 'अभी तक कोई पौधा सहेजा नहीं गया है।',
  searchPlaceholderShort: 'पौधे, लक्षण खोजें...',
  searchPlaceholder: 'पौधे, लक्षण या आयुर्वेदिक संदर्भ खोजें...',
  recentSearches: 'हाल की खोजें',
  medicinalPlants: 'औषधीय पौधे',
  allPlants: 'सभी पौधे',
  noMatchingPlants: 'कोई मिलते पौधे नहीं मिले।',
  symptomsWellness: 'लक्षण और स्वास्थ्य',
  analyzer: 'विश्लेषक',
  noMatchingSymptoms: 'कोई मिलते लक्षण नहीं मिले।',
  reportsTools: 'रिपोर्ट्स और उपकरण',
  allReports: 'सभी रिपोर्ट्स',
  noDirectMatches: 'कोई सीधा रिकॉर्ड नहीं मिला',
  askAiAbout: 'AUSHIQ से पूछें:',
  escHint: 'बंद करने के लिए ESC दबाएँ या बाहर क्लिक करें',
  closeSearch: 'खोज बंद करें',
  notifications: 'सूचनाएं',
  newCount: 'नई',
  readAll: 'सभी पढ़ें',
  profilePreferences: 'प्रोफ़ाइल और प्राथमिकताएं',
  myAnalysisHistory: 'मेरा विश्लेषण इतिहास',
  aiResearchStudio: 'AI शोध स्टूडियो',
  securityAccount: 'सुरक्षा और खाता',
  apiConnected: 'Java API जुड़ा है',
  apiChecking: 'API जाँच हो रही है...',
  apiOffline: 'आर्काइव मोड (बैकएंड ऑफ़लाइन)',
  signedOutTitle: 'सत्र साइन आउट हुआ',
  returnToWorkspace: 'AUSHIQ कार्यक्षेत्र पर लौटें',

  greetingMorning: 'सुप्रभात',
  greetingAfternoon: 'नमस्ते',
  greetingEvening: 'शुभ संध्या',
  heroTitle: 'आज आप क्या खोजना चाहेंगे?',
  heroSubtitle:
    'औषधीय पौधों का अन्वेषण करें, पारंपरिक आयुर्वेदिक ज्ञान जानें और AI-संचालित वनस्पति अंतर्दृष्टि प्राप्त करें।',
  brandPhilosophy: 'प्रकृति और बुद्धिमत्ता का संगम — प्राचीन आयुर्वेदिक ज्ञान और आधुनिक कृत्रिम बुद्धिमत्ता।',
  quickIdentify: 'पौधा पहचानें',
  quickSymptoms: 'लक्षण विश्लेषण',
  quickAiAnalysis: 'AI विश्लेषण',
  quickCompare: 'पौधों की तुलना',
  quickGraph: 'ज्ञान ग्राफ',

  stage3dBadge: 'इंटरैक्टिव 3D वनस्पति मंच · घुमाएं या होवर करें',
  stagePhotoBadge: 'वनस्पति नमूना मंच · विवरण देखने के लिए होवर करें',
  savePlant: 'पौधा सहेजें',
  savedBadge: 'सहेजा गया',
  fullProfile: 'पूर्ण प्रोफ़ाइल',
  aiMatchConfidence: 'AI मिलान विश्वास',
  keyBioactives: 'प्रमुख जैव-सक्रिय तत्व',
  pharmacologicalAction: 'औषधीय क्रिया',
  botanicalIdentity: 'वनस्पति पहचान',
  dravyagunaEnergetics: 'द्रव्यगुण ऊर्जा विज्ञान',
  classicalReference: 'शास्त्रीय संदर्भ',
  partsCitations: 'उपयोगी भाग और संदर्भ',
  familyLabel: 'कुल (परिवार)',

  aiAnalyticsTag: 'AI विश्लेषण',
  intelligenceActivity: 'विश्लेषण गतिविधि',
  trend: 'प्रवृत्ति',
  modules: 'मॉड्यूल',
  reportsLabel: 'रिपोर्ट्स',
  savedPlantsLabel: 'सहेजे गए पौधे',
  archiveLabel: 'संग्रह',
  detailsLink: 'विवरण',
  plantIntelligenceTag: 'पौधे की बुद्धिमत्ता',
  sectionClassification: 'वनस्पति एवं आयुर्वेदिक वर्गीकरण',
  sectionUsesParts: 'पारंपरिक उपयोग और उपयोगी भाग',
  sectionPropertiesPreps: 'औषधीय गुण और निर्माण विधियाँ',
  sectionSafetyRefs: 'सुरक्षा, सावधानियां और संदर्भ',
  rasaLabel: 'रस',
  viryaLabel: 'वीर्य',
  vipakaLabel: 'विपाक',
  doshaAffinity: 'दोष प्रभाव',
  nativeRegion: 'मूल क्षेत्र',
  sourcesTitle: 'शास्त्रीय एवं फार्माकोपिया स्रोत',
  viewFullProfile: 'पूर्ण प्रोफ़ाइल देखें',
  compareBtn: 'तुलना करें',
  recentActivityTag: 'हाल की गतिविधि',
  analysisTimeline: 'विश्लेषण समयरेखा',
  viewAll: 'सभी देखें',
  filterAll: 'सभी',
  filterIds: 'पहचान',
  filterSymptoms: 'लक्षण',
  filterAi: 'AI',
  noFilteredActivity: 'इस फ़िल्टर में अभी कोई गतिविधि नहीं है।',

  dossierSubtitle: 'द्रव्यगुण भेषज विज्ञान',
  dossierHeading: 'आयुर्वेदिक गुण एवं औषधि विवरण',
  askAiAboutHerb: 'AI से इस जड़ी-बूटी के बारे में पूछें',
  symptomMatch: 'लक्षण मिलान',
  rasaTaste: 'रस (स्वाद)',
  viryaVipaka: 'वीर्य और विपाक',
  traditionalPreps: 'पारंपरिक निर्माण विधियाँ',
  associatedWellnessFocus: 'संबंधित स्वास्थ्य लाभ',
  verifiedKnowledgeArchive: 'सत्यापित ज्ञान संग्रह',
  traditionalAppsHeading: 'पारंपरिक उपयोग और शास्त्रीय स्रोत',
  identifyLiveSpecimen: 'लाइव पौधा पहचानें',
  botanicalMonograph: 'वनस्पति मोनोग्राफ',
  partsUsedLabel: 'उपयोगी भाग:',
  documentedTraditionalUses: 'प्रलेखित पारंपरिक उपयोग',
  fullMonographDosages: 'पूर्ण विवरण और मात्रा',
  openProfile: 'प्रोफ़ाइल खोलें',
  activeProperties: 'सक्रिय गुण',
  safetyClassicalAuthorities: 'सावधानियां और शास्त्रीय ग्रंथ',
  discoveryTag: 'चयनित वनस्पति खोज',
  discoveryTitle: 'औषधीय पौधों की खोज करें',
  discoverySubtitle: 'आयुर्वेदिक वनस्पति संग्रह से चयनित मोनोग्राफ',
  exploreFullArchive: 'पूरा संग्रह देखें',
  viewDetails: 'विवरण देखें',
  sideBySideTag: 'तुलनात्मक अध्ययन',
  compareBotanicalsTitle: 'आयुर्वेदिक पौधों की तुलना करें',
  compareBotanicalsDesc:
    'वनस्पति कुल, रस-वीर्य-विपाक, उपयोगी भाग, पारंपरिक विधियों और सावधानियों की तुलना करें।',
  compareNow: 'अभी तुलना करें',
  interactiveExplorerTag: 'इंटरैक्टिव ज्ञान एक्सप्लोरर',
  knowledgeGraphTitle: 'वनस्पति ज्ञान ग्राफ',
  knowledgeGraphDesc:
    'पौधों, उनके कुल, अंगों, लक्षणों और संहिता संदर्भों के बीच सत्यापित संबंधों को देखें।',
  launchKnowledgeGraph: 'ज्ञान ग्राफ खोलें',

  askAyurvedaAi: 'AUSHIQ से पूछें',
  aiAssistantSubtitle: 'आयुर्वेदिक वनस्पति ज्ञान सहायक',
  fullStudio: 'पूर्ण स्टूडियो',
  aiWelcomeMessage:
    'नमस्ते! मैं AUSHIQ हूँ। औषधीय पौधों, रस-वीर्य-विपाक, तुलना या संहिता संदर्भों के बारे में पूछें।',
  aiDisconnectedTitle: 'AI बैकएंड डिस्कनेक्ट है',
  exploreKnowledgeBase: 'ज्ञान कोष देखें',
  fullAiAnalysis: 'पूर्ण AI विश्लेषण',
  consultingAi: 'वनस्पति ज्ञान की जाँच हो रही है...',
  suggestedPrompts: 'सुझाए गए प्रश्न',
  chatPlaceholder: 'पौधों, दोष या संदर्भों के बारे में पूछें...',

  compareBadge: 'तुलनात्मक मोनोग्राफ बुद्धिमत्ता',
  comparePageTitle: 'औषधीय पौधों की तुलना करें',
  comparePageDesc:
    'सत्यापित आयुर्वेदिक अभिलेखों से वनस्पति वर्गीकरण, द्रव्यगुण, पारंपरिक उपयोग और सुरक्षा की तुलना करें।',
  firstBotanical: 'पहला पौधा',
  secondBotanical: 'दूसरा पौधा',
  documentedOverlap: 'साझा औषधीय गुण:',
  complementaryProfiles: 'पूरक विशिष्ट क्रिया प्रोफ़ाइल',
  askAiCompareBoth: 'AI से दोनों की तुलना करवाएं',
  specimenA: 'नमूना A',
  specimenB: 'नमूना B',
  profileBtn: 'प्रोफ़ाइल',
  rowScientificFamily: 'वैज्ञानिक नाम और कुल',
  rowDravyaguna: 'द्रव्यगुण (रस · वीर्य · दोष)',
  rowPartsUsed: 'उपयोगी भाग',
  rowTraditionalUses: 'पारंपरिक उपयोग',
  rowPrepMethods: 'तैयारी की विधियाँ',
  rowSafetyPrecautions: 'सुरक्षा सावधानियां',
  rowReferences: 'संदर्भ ग्रंथ',
  graphBadge: 'इंटरैक्टिव संबंध एक्सप्लोरर',
  graphPageTitle: 'वनस्पति ज्ञान ग्राफ',
  graphPageDesc:
    'औषधीय पौधों, कुल, उपयोगी अंगों, लक्षणों, विधियों और शास्त्रीय संदर्भों के संबंध देखें।',
  focalPlantLabel: 'मुख्य पौधा:',
  verifiedConnections: 'सत्यापित ज्ञान संबंध',
  focusBtn: 'फ़ोकस',
  openMonograph: 'मोनोग्राफ खोलें',
  exploreSymptomAnalyzer: 'लक्षण विश्लेषक में देखें',

  visionBadge: 'वनस्पति दृष्टि इंजन',
  identifyTitle: 'किसी भी पौधे की पहचान खोजें',
  identifySubtitle: 'आयुर्वेदिक वर्गीकरण और औषधीय जानकारी के लिए पत्तियों या पौधे की स्पष्ट फोटो अपलोड करें।',
  dragDropPhoto: 'पौधे की फोटो यहाँ खींचें और छोड़ें',
  supportedFormats: 'समर्थित प्रारूप: JPG, PNG, WEBP · दिन के प्रकाश में स्पष्ट फोटो अनुशंसित',
  useSampleTulsi: 'तुलसी का नमूना फोटो उपयोग करें',
  removeImage: 'फोटो हटाएं',
  uploadImage: 'छवि अपलोड करें',
  cameraCapture: 'कैमरा से लें',
  analyzePlant: 'पौधे का विश्लेषण करें',
  analyzingSpecimen: 'वनस्पति नमूने का विश्लेषण हो रहा है...',
  readyForIdTitle: 'वनस्पति पहचान के लिए तैयार',
  readyForIdDesc:
    'बाईं ओर फोटो अपलोड करें और प्रजाति, आयुर्वेदिक वर्गीकरण व उपयोग जानने के लिए पौधे का विश्लेषण करें पर क्लिक करें।',
  extractingMorphology: 'पत्ती की आकृति और पादप-रसायन प्रोफ़ाइल निकाली जा रही है...',
  contactingEndpoint: 'AUSHIQ पहचान सेवा से संपर्क हो रहा है।',
  confidenceMatch: 'विश्वास स्तर',
  categoryLabel: 'श्रेणी',
  analyzeWithAi: 'AI से विश्लेषण करें',
  viewFullDetails: 'पूरा विवरण देखें',
  savedToMyPlants: 'मेरे पौधों में सहेजा गया',
  saveToMyPlants: 'मेरे पौधों में सहेजें',
  generateReport: 'रिपोर्ट बनाएं',
  medicinalProperties: 'औषधीय गुण',
  plantPartsUsed: 'उपयोगी भाग',
  traditionalAyurvedicUses: 'पारंपरिक आयुर्वेदिक उपयोग',
  prepMethodsTitle: 'तैयारी की विधियाँ',
  precautionsTitle: 'सावधानियां',

  symptomBadge: 'आयुर्वेदिक स्वास्थ्य अन्वेषक',
  symptomTitle: 'अपने लक्षणों को प्राकृतिक रूप से समझें',
  symptomSubtitle: 'शैक्षणिक ज्ञान के लिए पारंपरिक आयुर्वेदिक दोष सिद्धांत और जड़ी-बूटियों का संबंध जानें।',
  educationalDisclaimer: 'केवल शैक्षिक आयुर्वेदिक जानकारी — चिकित्सीय निदान नहीं।',
  symptomSearchPlaceholder: 'लक्षण खोजें (जैसे पेट फूलना, तनाव, खांसी)...',
  selectSymptomsLabel: 'लक्षण चुनें',
  selectedCount: 'चयनित',
  clearAll: 'सभी हटाएं',
  selectPromptEmpty: 'शुरू करने के लिए ऊपर से एक या अधिक लक्षण चुनें।',
  durationLabel: 'अवधि',
  severityLabel: 'तीव्रता',
  observationsLabel: 'अतिरिक्त टिप्पणियाँ',
  observationsPlaceholder: 'दिन का समय, आहार पैटर्न, मौसमी संदर्भ...',
  evaluatingContext: 'आयुर्वेदिक संदर्भ का मूल्यांकन हो रहा है...',
  analyzeSymptomsBtn: 'लक्षणों का विश्लेषण करें',
  symptomEmptyTitle: 'आयुर्वेदिक लक्षण संदर्भ कार्यक्षेत्र',
  symptomEmptyDesc: 'बाईं ओर लक्षण, अवधि और तीव्रता चुनें तथा लक्षण विश्लेषण पर क्लिक करें।',
  symptomSummary: 'लक्षण सारांश',
  saveBtn: 'सहेजें',
  doshaInfoTitle: 'पारंपरिक रूप से संबंधित दोष जानकारी',
  relevantConcepts: 'प्रासंगिक आयुर्वेदिक अवधारणाएं',
  traditionalAppsTitle: 'पारंपरिक अनुप्रयोग',
  relatedMedicinalPlants: 'संबंधित औषधीय पौधे',
  supportingReferences: 'सहायक संदर्भ',
  educationalPrecautions: 'शैक्षिक सावधानियां',

  aiEngineBadge: 'द्रव्यगुण बुद्धिमत्ता इंजन',
  aiAnalysisTitle: 'आयुर्वेद द्वारा संचालित बुद्धिमत्ता',
  aiAnalysisSubtitle: 'पौधों की तुलना, आयुर्वेदिक औषध विज्ञान और शास्त्रीय संदर्भों पर प्रश्न पूछें।',
  aiInputPlaceholder: 'कोई भी आयुर्वेदिक वनस्पति या तुलनात्मक प्रश्न पूछें...',
  analyzingLabel: 'विश्लेषण हो रहा है...',
  analyzeWithAiBtn: 'AI से विश्लेषण करें',
  exampleQuestionsLabel: 'उदाहरण प्रश्न',
  saveResults: 'परिणाम सहेजें',
  exportAnalysis: 'विश्लेषण निर्यात करें',
  generatePdf: 'PDF बनाएं',
  askFollowUp: 'अनुवर्ती प्रश्न पूछें',
  plantIntelligenceTitle: 'पौधा बुद्धिमत्ता',
  ayurvedicClassificationTitle: 'आयुर्वेदिक वर्गीकरण',
  plantToSymptomTitle: 'पौधा-से-लक्षण संबंध',
  knowledgeReferencesTitle: 'ज्ञान संदर्भ',

  kbBadge: 'डिजिटल वनस्पति विश्वकोश',
  kbTitle: 'आयुर्वेद के ज्ञान को जानें',
  kbSubtitle: 'शास्त्रीय औषधीय पौधे, निर्माण विधियाँ और द्रव्यगुण मोनोग्राफ खोजें।',
  backToKb: 'ज्ञान कोष पर वापस जाएं',
  kbEmptyTitle: 'कोई मेल खाता मोनोग्राफ नहीं मिला',
  kbEmptyDesc: 'खोज साफ़ करें या अन्य फ़िल्टर श्रेणी चुनें।',
  viewFullProfileArrow: 'विवरण देखें',
  doshaEffectLabel: 'दोष प्रभाव',
  vipakaRegionLabel: 'विपाक और क्षेत्र',
  medicinalPropsParts: 'औषधीय गुण और उपयोगी भाग',
  associatedContexts: 'संबंधित स्वास्थ्य स्थितियां',
  traditionalUsesLabel: 'पारंपरिक उपयोग',
  classicalReferencesLabel: 'शास्त्रीय संदर्भ',

  reportsBadge: 'सहेजे गए मोनोग्राफ और आकलन',
  reportsTitle: 'आपका विश्लेषण इतिहास',
  reportsSubtitle: 'अपनी पिछली आयुर्वेदिक पौधा व लक्षण रिपोर्ट्स खोजें, देखें, PDF में प्रिंट करें या साझा करें।',
  reportsSearchPlaceholder: 'रिपोर्ट आईडी, शीर्षक, पौधे या लक्षण से खोजें...',
  sortLabel: 'क्रम:',
  sortNewest: 'नवीनतम',
  sortOldest: 'सबसे पुराना',
  sortTitle: 'शीर्षक',
  noReportsTitle: 'फ़िल्टर से कोई रिपोर्ट मेल नहीं खाती',
  noReportsDesc: 'पौधा पहचान, लक्षण विश्लेषण या AI विश्लेषण से नई रिपोर्ट बनाएं।',
  colReportId: 'रिपोर्ट आईडी',
  colReportTitle: 'रिपोर्ट शीर्षक',
  colAnalysisType: 'विश्लेषण प्रकार',
  colPlantOrSymptom: 'पौधा या लक्षण',
  colDateCreated: 'तिथि',
  colStatus: 'स्थिति',
  colActions: 'क्रियाएँ',

  settingsBadge: 'कार्यक्षेत्र और खाता नियंत्रण',
  settingsTitle: 'अपना अनुभव व्यक्तिगत बनाएं',
  settingsSubtitle: 'अपनी प्रोफ़ाइल, AI प्राथमिकताएं, सुरक्षा और बैकएंड कनेक्टिविटी प्रबंधित करें।',
  saveChanges: 'परिवर्तन सहेजें',
  profileSection: 'प्रोफ़ाइल',
  editProfile: 'प्रोफ़ाइल संपादित करें',
  doneEditing: 'संपादन पूर्ण',
  fullNameLabel: 'पूरा नाम',
  emailLabel: 'ईमेल पता',
  preferencesSection: 'प्राथमिकताएं',
  themeLabel: 'थीम',
  interfaceLanguageLabel: 'इंटरफ़ेस भाषा',
  notificationsPref: 'सूचनाएं',
  notificationsPrefDesc: 'पहचान या विश्लेषण कार्य पूरा होने पर अलर्ट',
  compactTelemetry: 'डैशबोर्ड कॉम्पैक्ट मेट्रिक्स',
  compactTelemetryDesc: 'अवलोकन कार्ड पर संक्षिप्त आँकड़े हाइलाइट करें',
  aiPrefsSection: 'AI प्राथमिकताएं',
  aiLangStyleLabel: 'AI भाषा शैली',
  responseDetailLabel: 'उत्तर विस्तार',
  includeRefsPref: 'शास्त्रीय संहिता संदर्भ शामिल करें',
  showDisclaimersPref: 'शैक्षिक सुरक्षा चेतावनी हमेशा दिखाएं',
  securitySection: 'सुरक्षा और सत्र',
  changePassword: 'पासवर्ड बदलें',
  updatePassword: 'पासवर्ड अपडेट करें',
  activeSession: 'सक्रिय सत्र',
  logoutBtn: 'लॉग आउट',
  additionalInfoSection: 'अतिरिक्त जानकारी',
};

const TELUGU_STRINGS: AppStrings = {
  brandSubtitle: 'ప్రకృతి మేధస్సుల సంగమం',
  navOverview: 'సారాంశం',
  navAnalytics: 'విశ్లేషణ',
  navCompare: 'పోలిక',
  navGraph: 'నాలెడ్జ్ గ్రాఫ్',
  navMyPlants: 'నా మొక్కలు',
  navDashboard: 'డాష్‌బోర్డ్',
  navIdentify: 'మొక్క గుర్తింపు',
  navSymptoms: 'లక్షణాల విశ్లేషణ',
  navAiAnalysis: 'AI విశ్లేషణ',
  navKnowledgeBase: 'ఆయుర్వేద విజ్ఞాన కోశం',
  navComparePlants: 'మొక్కల పోలిక',
  navKnowledgeGraph: 'వృక్షశాస్త్ర గ్రాఫ్',
  navReports: 'పాత నివేదికలు',
  navAiAssistant: 'AI సహాయకుడు',
  navSettings: 'సెట్టింగులు',
  navSignOut: 'లాగ్ అవుట్',
  navSectionLabel: 'నావిగేషన్',

  savedHerbarium: 'సేవ్ చేసిన మొక్కలు',
  browseAll: 'అన్నీ చూడండి',
  noSavedPlants: 'ఇంకా మొక్కలేవీ సేవ్ చేయలేదు.',
  searchPlaceholderShort: 'మొక్కలు, లక్షణాలు వెతకండి...',
  searchPlaceholder: 'మొక్కలు, లక్షణాలు లేదా ఆయుర్వేద గ్రంథాలు వెతకండి...',
  recentSearches: 'ఇటీవలి శోధనలు',
  medicinalPlants: 'ఔషధ మొక్కలు',
  allPlants: 'అన్ని మొక్కలు',
  noMatchingPlants: 'సరిపోయే మొక్కలు కనుగొనబడలేదు.',
  symptomsWellness: 'లక్షణాలు & ఆరోగ్యం',
  analyzer: 'విశ్లేషకం',
  noMatchingSymptoms: 'సరిపోయే లక్షణాలు లేవు.',
  reportsTools: 'నివేదికలు & సాధనాలు',
  allReports: 'అన్ని నివేదికలు',
  noDirectMatches: 'నేరుగా సరిపోయే ఫలితాలు లేవు:',
  askAiAbout: 'AUSHIQ ని అడగండి:',
  escHint: 'మూసివేయడానికి ESC నొక్కండి లేదా బయట క్లిక్ చేయండి',
  closeSearch: 'శోధన మూసివేయండి',
  notifications: 'ప్రకటనలు',
  newCount: 'కొత్తవి',
  readAll: 'అన్నీ చదవండి',
  profilePreferences: 'ప్రొఫైల్ & ప్రాధాన్యతలు',
  myAnalysisHistory: 'నా విశ్లేషణ చరిత్ర',
  aiResearchStudio: 'AI పరిశోధన స్టూడియో',
  securityAccount: 'భద్రత & ఖాతా',
  apiConnected: 'Java API కనెక్ట్ అయింది',
  apiChecking: 'API తనిఖీ చేస్తోంది...',
  apiOffline: 'ఆర్కైవ్ మోడ్ (బ్యాకెండ్ ఆఫ్‌లైన్)',
  signedOutTitle: 'సెషన్ ముగిసింది',
  returnToWorkspace: 'AUSHIQ వర్క్‌స్పేస్‌కు తిరిగి వెళ్ళండి',

  greetingMorning: 'శుభోదయం',
  greetingAfternoon: 'నమస్కారం',
  greetingEvening: 'శుభ సాయంత్రం',
  heroTitle: 'ఈరోజు మీరు ఏమి తెలుసుకోవాలనుకుంటున్నారు?',
  heroSubtitle:
    'ఔషధ మొక్కలను అన్వేషించండి, సంప్రదాయ ఆయుర్వేద విజ్ఞానాన్ని తెలుసుకోండి మరియు AI ఆధారిత వృక్షశాస్త్ర సమాచారాన్ని పొందండి.',
  brandPhilosophy: 'ప్రకృతి మేధస్సుల సంగమం — ప్రాచీన ఆయుర్వేద జ్ఞానం మరియు ఆధునిక కృత్రిమ మేధస్సు.',
  quickIdentify: 'మొక్కను గుర్తించండి',
  quickSymptoms: 'లక్షణాలను విశ్లేషించండి',
  quickAiAnalysis: 'AI విశ్లేషణ',
  quickCompare: 'మొక్కల పోలిక',
  quickGraph: 'నాలెడ్జ్ గ్రాఫ్',

  stage3dBadge: 'ఇంటరాక్టివ్ 3D వృక్ష వేదిక · తిప్పండి లేదా హోవర్ చేయండి',
  stagePhotoBadge: 'వృక్ష నమూనా వేదిక · వివరాలకు హోవర్ చేయండి',
  savePlant: 'మొక్కను సేవ్ చేయి',
  savedBadge: 'సేవ్ అయింది',
  fullProfile: 'పూర్తి వివరాలు',
  aiMatchConfidence: 'AI ఖచ్చితత్వం',
  keyBioactives: 'ప్రధాన ఔషధ గుణాలు',
  pharmacologicalAction: 'ఔషధ క్రియ',
  botanicalIdentity: 'వృక్ష గుర్తింపు',
  dravyagunaEnergetics: 'ద్రవ్యగుణ శక్తి లక్షణాలు',
  classicalReference: 'సంప్రదాయ గ్రంథ ఆధారం',
  partsCitations: 'ఉపయోగించే భాగాలు & ఆధారాలు',
  familyLabel: 'కుటుంబం',

  aiAnalyticsTag: 'AI గణాంకాలు',
  intelligenceActivity: 'విశ్లేషణ కార్యకలాపాలు',
  trend: 'ధోరణి',
  modules: 'విభాగాలు',
  reportsLabel: 'నివేదికలు',
  savedPlantsLabel: 'సేవ్ మొక్కలు',
  archiveLabel: 'కోశం',
  detailsLink: 'వివరాలు',
  plantIntelligenceTag: 'మొక్క సమాచారం',
  sectionClassification: 'వృక్ష & ఆయుర్వేద వర్గీకరణ',
  sectionUsesParts: 'సంప్రదాయ ఉపయోగాలు & భాగాలు',
  sectionPropertiesPreps: 'ఔషధ గుణాలు & తయారీ విధానాలు',
  sectionSafetyRefs: 'భద్రత, జాగ్రత్తలు & ఆధారాలు',
  rasaLabel: 'రసం',
  viryaLabel: 'వీర్యం',
  vipakaLabel: 'విపాకం',
  doshaAffinity: 'దోష ప్రభావం',
  nativeRegion: 'స్థానిక ప్రాంతం',
  sourcesTitle: 'సంప్రదాయ & ఫార్మకోపియా మూలాలు',
  viewFullProfile: 'పూర్తి ప్రొఫైల్ చూడండి',
  compareBtn: 'పోల్చండి',
  recentActivityTag: 'ఇటీవలి కార్యకలాపాలు',
  analysisTimeline: 'విశ్లేషణ కాలక్రమం',
  viewAll: 'అన్నీ చూడండి',
  filterAll: 'అన్నీ',
  filterIds: 'గుర్తింపులు',
  filterSymptoms: 'లక్షణాలు',
  filterAi: 'AI',
  noFilteredActivity: 'ఈ ఫిల్టర్‌లో ఇంకా కార్యకలాపాలు లేవు.',

  dossierSubtitle: 'ద్రవ్యగుణ విజ్ఞానం',
  dossierHeading: 'ఆయుర్వేద శక్తి & తయారీ వివరాలు',
  askAiAboutHerb: 'ఈ మొక్క గురించి AI ని అడగండి',
  symptomMatch: 'లక్షణాల సరిపోలిక',
  rasaTaste: 'రసం (రుచి)',
  viryaVipaka: 'వీర్యం & విపాకం',
  traditionalPreps: 'సంప్రదాయ తయారీ విధానాలు',
  associatedWellnessFocus: 'సంబంధిత ఆరోగ్య ప్రయోజనాలు',
  verifiedKnowledgeArchive: 'ధృవీకరించబడిన జ్ఞాన కోశం',
  traditionalAppsHeading: 'సంప్రదాయ ఉపయోగాలు & గ్రంథ ఆధారాలు',
  identifyLiveSpecimen: 'లైవ్ మొక్కను గుర్తించండి',
  botanicalMonograph: 'వృక్ష మోనోగ్రాఫ్',
  partsUsedLabel: 'ఉపయోగించే భాగాలు:',
  documentedTraditionalUses: 'నమోదు చేయబడిన సంప్రదాయ ఉపయోగాలు',
  fullMonographDosages: 'పూర్తి వివరాలు & మోతాదులు',
  openProfile: 'ప్రొఫైల్ తెరవండి',
  activeProperties: 'ప్రధాన ఔషధ గుణాలు',
  safetyClassicalAuthorities: 'జాగ్రత్తలు & సంప్రదాయ గ్రంథాలు',
  discoveryTag: 'ఎంపిక చేసిన మొక్కల అన్వేషణ',
  discoveryTitle: 'ఔషధ మొక్కలను అన్వేషించండి',
  discoverySubtitle: 'ఆయుర్వేద వృక్షశాస్త్ర ఆర్కైవ్ నుండి ఎంపిక చేసిన మొక్కలు',
  exploreFullArchive: 'పూర్తి ఆర్కైవ్ చూడండి',
  viewDetails: 'వివరాలు చూడండి',
  sideBySideTag: 'పక్కపక్కనే పోలిక',
  compareBotanicalsTitle: 'ఆయుర్వేద మొక్కలను పోల్చండి',
  compareBotanicalsDesc:
    'మొక్క కుటుంబం, రస-వీర్య-విపాక గుణాలు, ఉపయోగించే భాగాలు, తయారీ విధానాలు మరియు జాగ్రత్తలను పోల్చి చూడండి.',
  compareNow: 'ఇప్పుడే పోల్చండి',
  interactiveExplorerTag: 'ఇంటరాక్టివ్ గ్రాఫ్ ఎక్స్‌ప్లోరర్',
  knowledgeGraphTitle: 'వృక్షశాస్త్ర నాలెడ్జ్ గ్రాఫ్',
  knowledgeGraphDesc:
    'ఔషధ మొక్కలు, కుటుంబాలు, భాగాలు, లక్షణాలు మరియు ఆయుర్వేద సంహిత ఆధారాల మధ్య సంబంధాలను అన్వేషించండి.',
  launchKnowledgeGraph: 'నాలెడ్జ్ గ్రాఫ్ తెరవండి',

  askAyurvedaAi: 'AUSHIQ ని అడగండి',
  aiAssistantSubtitle: 'ఆయుర్వేద వృక్షశాస్త్ర AI సహాయకుడు',
  fullStudio: 'పూర్తి స్టూడియో',
  aiWelcomeMessage:
    'నమస్కారం! నేను AUSHIQ ని. ఔషధ మొక్కలు, రస-వీర్య-విపాక వివరాలు, పోలికలు లేదా సంహిత ఆధారాల గురించి అడగండి.',
  aiDisconnectedTitle: 'AI బ్యాకెండ్ కనెక్ట్ కాలేదు',
  exploreKnowledgeBase: 'విజ్ఞాన కోశం చూడండి',
  fullAiAnalysis: 'పూర్తి AI విశ్లేషణ',
  consultingAi: 'వృక్షశాస్త్ర సమాచారాన్ని పరిశీలిస్తోంది...',
  suggestedPrompts: 'సూచించిన ప్రశ్నలు',
  chatPlaceholder: 'మొక్కలు, దోషాలు లేదా ఆధారాల గురించి అడగండి...',

  compareBadge: 'పక్కపక్కనే మొక్కల విశ్లేషణ',
  comparePageTitle: 'ఔషధ మొక్కలను పోల్చండి',
  comparePageDesc:
    'ధృవీకరించబడిన ఆయుర్వేద గ్రంథాల ఆధారంగా వృక్ష వర్గీకరణ, ద్రవ్యగుణం, ఉపయోగాలు మరియు జాగ్రత్తలను పోల్చండి.',
  firstBotanical: 'మొదటి మొక్క',
  secondBotanical: 'రెండవ మొక్క',
  documentedOverlap: 'ఉమ్మడి ఔషధ గుణాలు:',
  complementaryProfiles: 'పరస్పర పూరక ప్రత్యేక గుణాలు',
  askAiCompareBoth: 'రెండింటినీ AI తో పోల్చండి',
  specimenA: 'నమూనా A',
  specimenB: 'నమూనా B',
  profileBtn: 'ప్రొఫైల్',
  rowScientificFamily: 'శాస్త్రీయ నామం & కుటుంబం',
  rowDravyaguna: 'ద్రవ్యగుణ లక్షణాలు (రసం · వీర్యం · దోషం)',
  rowPartsUsed: 'ఉపయోగించే భాగాలు',
  rowTraditionalUses: 'సంప్రదాయ ఉపయోగాలు',
  rowPrepMethods: 'తయారీ విధానాలు',
  rowSafetyPrecautions: 'భద్రత & జాగ్రత్తలు',
  rowReferences: 'ఆధార గ్రంథాలు',
  graphBadge: 'ఇంటరాక్టివ్ సంబంధాల ఎక్స్‌ప్లోరర్',
  graphPageTitle: 'వృక్షశాస్త్ర నాలెడ్జ్ గ్రాఫ్',
  graphPageDesc:
    'ఔషధ మొక్కలు, కుటుంబాలు, భాగాలు, లక్షణాలు, తయారీ విధానాలు మరియు సంప్రదాయ ఆధారాల మధ్య సంబంధాలను చూడండి.',
  focalPlantLabel: 'ప్రధాన మొక్క:',
  verifiedConnections: 'ధృవీకరించబడిన సంబంధాలు',
  focusBtn: 'ఫోకస్',
  openMonograph: 'మోనోగ్రాఫ్ తెరవండి',
  exploreSymptomAnalyzer: 'లక్షణ విశ్లేషకంలో చూడండి',

  visionBadge: 'వృక్ష దృష్టి ఇంజిన్',
  identifyTitle: 'ఏ మొక్క గుర్తింపునైనా తెలుసుకోండి',
  identifySubtitle: 'ఆయుర్వేద వర్గీకరణ మరియు ఔషధ సమాచారం కోసం ఆకులు లేదా మొక్క స్పష్టమైన ఫోటోను అప్‌లోడ్ చేయండి.',
  dragDropPhoto: 'మొక్క ఫోటోను ఇక్కడ డ్రాగ్ చేసి వదలండి',
  supportedFormats: 'మద్దతు ఉన్న ఫార్మాట్లు: JPG, PNG, WEBP · వెలుతురులో స్పష్టమైన ఫోటో సూచించబడింది',
  useSampleTulsi: 'నమూనా తులసి ఫోటో ఉపయోగించండి',
  removeImage: 'ఫోటో తొలగించండి',
  uploadImage: 'ఫోటో అప్‌లోడ్',
  cameraCapture: 'కెమెరా ద్వారా తీయండి',
  analyzePlant: 'మొక్కను విశ్లేషించండి',
  analyzingSpecimen: 'వృక్ష నమూనాను విశ్లేషిస్తోంది...',
  readyForIdTitle: 'మొక్క గుర్తింపుకు సిద్ధంగా ఉంది',
  readyForIdDesc:
    'ఎడమవైపు మొక్క ఫోటోను అప్‌లోడ్ చేసి, జాతి వివరాలు మరియు ఆయుర్వేద ఉపయోగాల కోసం మొక్కను విశ్లేషించండి క్లిక్ చేయండి.',
  extractingMorphology: 'ఆకుల ఆకృతి & రసాయన లక్షణాలను పరిశీలిస్తోంది...',
  contactingEndpoint: 'AUSHIQ గుర్తింపు సేవను సంప్రదిస్తోంది.',
  confidenceMatch: 'నమ్మకం',
  categoryLabel: 'వర్గం',
  analyzeWithAi: 'AI తో విశ్లేషించండి',
  viewFullDetails: 'పూర్తి వివరాలు చూడండి',
  savedToMyPlants: 'నా మొక్కలలో సేవ్ అయింది',
  saveToMyPlants: 'నా మొక్కలలో సేవ్ చేయి',
  generateReport: 'నివేదిక రూపొందించండి',
  medicinalProperties: 'ఔషధ గుణాలు',
  plantPartsUsed: 'ఉపయోగించే భాగాలు',
  traditionalAyurvedicUses: 'సంప్రదాయ ఆయుర్వేద ఉపయోగాలు',
  prepMethodsTitle: 'తయారీ విధానాలు',
  precautionsTitle: 'జాగ్రత్తలు',

  symptomBadge: 'ఆయుర్వేద ఆరోగ్య అన్వేషకం',
  symptomTitle: 'మీ లక్షణాలను సహజంగా అర్థం చేసుకోండి',
  symptomSubtitle: 'విద్యాపరమైన అవగాహన కోసం సంప్రదాయ ఆయుర్వేద దోష సిద్ధాంతాలు మరియు ఔషధ మొక్కల సంబంధాలను చూడండి.',
  educationalDisclaimer: 'విద్యాపరమైన ఆయుర్వేద సమాచారం మాత్రమే — వైద్య నిర్ధారణ కాదు.',
  symptomSearchPlaceholder: 'లక్షణాలను వెతకండి (ఉదా: కడుపు ఉబ్బరం, ఒత్తిడి, దగ్గు)...',
  selectSymptomsLabel: 'లక్షణాలను ఎంచుకోండి',
  selectedCount: 'ఎంచుకున్నవి',
  clearAll: 'అన్నీ క్లియర్ చేయి',
  selectPromptEmpty: 'ప్రారంభించడానికి పైన ఒకటి లేదా అంతకంటే ఎక్కువ లక్షణాలను ఎంచుకోండి.',
  durationLabel: 'వ్యవధి',
  severityLabel: 'తీవ్రత',
  observationsLabel: 'అదనపు గమనికలు',
  observationsPlaceholder: 'రోజు సమయం, ఆహారపు అలవాట్లు, కాలానుగుణ వివరాలు...',
  evaluatingContext: 'ఆయుర్వేద సందర్భాన్ని పరిశీలిస్తోంది...',
  analyzeSymptomsBtn: 'లక్షణాలను విశ్లేషించండి',
  symptomEmptyTitle: 'ఆయుర్వేద లక్షణాల విశ్లేషణ వేదిక',
  symptomEmptyDesc: 'ఎడమవైపు లక్షణాలు, వ్యవధి మరియు తీవ్రతను ఎంచుకొని లక్షణాలను విశ్లేషించండి క్లిక్ చేయండి.',
  symptomSummary: 'లక్షణాల సారాంశం',
  saveBtn: 'సేవ్ చేయి',
  doshaInfoTitle: 'సంప్రదాయ దోష సమాచారం',
  relevantConcepts: 'సంబంధిత ఆయుర్వేద భావనలు',
  traditionalAppsTitle: 'సంప్రదాయ ఉపయోగాలు',
  relatedMedicinalPlants: 'సంబంధిత ఔషధ మొక్కలు',
  supportingReferences: 'ఆధార గ్రంథాలు',
  educationalPrecautions: 'విద్యాపరమైన జాగ్రత్తలు',

  aiEngineBadge: 'ద్రవ్యగుణ AI ఇంజిన్',
  aiAnalysisTitle: 'ఆయుర్వేద శక్తితో నడిచే AI విజ్ఞానం',
  aiAnalysisSubtitle: 'మొక్కల పోలికలు, ఆయుర్వేద ఔషధశాస్త్రం మరియు గ్రంథ ఆధారాల గురించి ప్రశ్నలు అడగండి.',
  aiInputPlaceholder: 'ఆయుర్వేద వృక్షశాస్త్రం లేదా పోలికల గురించి ప్రశ్న అడగండి...',
  analyzingLabel: 'విశ్లేషిస్తోంది...',
  analyzeWithAiBtn: 'AI తో విశ్లేషించండి',
  exampleQuestionsLabel: 'ఉదాహరణ ప్రశ్నలు',
  saveResults: 'ఫలితాలను సేవ్ చేయి',
  exportAnalysis: 'విశ్లేషణ ఎగుమతి',
  generatePdf: 'PDF డౌన్‌లోడ్',
  askFollowUp: 'తదుపరి ప్రశ్న అడగండి',
  plantIntelligenceTitle: 'వృక్ష విజ్ఞానం',
  ayurvedicClassificationTitle: 'ఆయుర్వేద వర్గీకరణ',
  plantToSymptomTitle: 'మొక్క-లక్షణ సంబంధాలు',
  knowledgeReferencesTitle: 'జ్ఞాన ఆధారాలు',

  kbBadge: 'డిజిటల్ వృక్షశాస్త్ర విజ్ఞాన కోశం',
  kbTitle: 'ఆయుర్వేద విజ్ఞానాన్ని అన్వేషించండి',
  kbSubtitle: 'సంప్రదాయ ఔషధ మొక్కలు, తయారీ విధానాలు మరియు ద్రవ్యగుణ మోనోగ్రాఫ్‌లను శోధించండి.',
  backToKb: 'విజ్ఞాన కోశానికి తిరిగి వెళ్ళండి',
  kbEmptyTitle: 'సరిపోయే మోనోగ్రాఫ్‌లు కనుగొనబడలేదు',
  kbEmptyDesc: 'మీ శోధనను క్లియర్ చేయండి లేదా వేరే ఫిల్టర్ ఎంచుకోండి.',
  viewFullProfileArrow: 'వివరాలు చూడండి',
  doshaEffectLabel: 'దోష ప్రభావం',
  vipakaRegionLabel: 'విపాకం & ప్రాంతం',
  medicinalPropsParts: 'ఔషధ గుణాలు & ఉపయోగించే భాగాలు',
  associatedContexts: 'సంబంధిత ఆరోగ్య పరిస్థితులు',
  traditionalUsesLabel: 'సంప్రదాయ ఉపయోగాలు',
  classicalReferencesLabel: 'సంప్రదాయ గ్రంథ ఆధారాలు',

  reportsBadge: 'సేవ్ చేసిన మోనోగ్రాఫ్‌లు & నివేదికలు',
  reportsTitle: 'మీ విశ్లేషణ చరిత్ర',
  reportsSubtitle: 'మీ మునుపటి ఆయుర్వేద మొక్కల మరియు లక్షణాల నివేదికలను వెతకండి, చూడండి, PDF గా సేవ్ చేయండి.',
  reportsSearchPlaceholder: 'నివేదిక ID, శీర్షిక, మొక్క లేదా లక్షణంతో వెతకండి...',
  sortLabel: 'క్రమం:',
  sortNewest: 'కొత్తవి',
  sortOldest: 'పాతవి',
  sortTitle: 'శీర్షిక',
  noReportsTitle: 'ఫిల్టర్లకు సరిపోయే నివేదికలు లేవు',
  noReportsDesc: 'మొక్క గుర్తింపు, లక్షణాలు లేదా AI విశ్లేషణ నుండి కొత్త నివేదికను రూపొందించండి.',
  colReportId: 'నివేదిక ID',
  colReportTitle: 'నివేదిక శీర్షిక',
  colAnalysisType: 'విశ్లేషణ రకం',
  colPlantOrSymptom: 'మొక్క లేదా లక్షణం',
  colDateCreated: 'తేదీ',
  colStatus: 'స్థితి',
  colActions: 'చర్యలు',

  settingsBadge: 'వర్క్‌స్పేస్ & ఖాతా సెట్టింగులు',
  settingsTitle: 'మీ అనుభవాన్ని వ్యక్తిగతీకరించండి',
  settingsSubtitle: 'మీ ప్రొఫైల్, AI ప్రాధాన్యతలు, భద్రతా సెట్టింగులు మరియు API కనెక్షన్‌ను నిర్వహించండి.',
  saveChanges: 'మార్పులను సేవ్ చేయండి',
  profileSection: 'ప్రొఫైల్',
  editProfile: 'ప్రొఫైల్ సవరించండి',
  doneEditing: 'సవరణ పూర్తయింది',
  fullNameLabel: 'పూర్తి పేరు',
  emailLabel: 'ఇమెయిల్ చిరునామా',
  preferencesSection: 'ప్రాధాన్యతలు',
  themeLabel: 'థీమ్',
  interfaceLanguageLabel: 'ఇంటర్‌ఫేస్ భాష',
  notificationsPref: 'ప్రకటనలు',
  notificationsPrefDesc: 'గుర్తింపు లేదా విశ్లేషణ పూర్తయినప్పుడు తెలియజేయి',
  compactTelemetry: 'డాష్‌బోర్డ్ సంక్షిప్త వివరాలు',
  compactTelemetryDesc: 'కార్డులపై సంక్షిప్త సమాచారాన్ని హైలైట్ చేయండి',
  aiPrefsSection: 'AI ప్రాధాన్యతలు',
  aiLangStyleLabel: 'AI భాషా శైలి',
  responseDetailLabel: 'సమాధాన వివరణ',
  includeRefsPref: 'సంప్రదాయ సంహిత ఆధారాలను చేర్చండి',
  showDisclaimersPref: 'విద్యాపరమైన భద్రతా సూచనలను ఎల్లప్పుడూ చూపండి',
  securitySection: 'భద్రత & సెషన్‌లు',
  changePassword: 'పాస్‌వర్డ్ మార్చండి',
  updatePassword: 'పాస్‌వర్డ్ అప్‌డేట్ చేయి',
  activeSession: 'ప్రస్తుత సెషన్',
  logoutBtn: 'లాగ్ అవుట్',
  additionalInfoSection: 'అదనపు సమాచారం',
};

const SANSKRIT_STRINGS: AppStrings = {
  ...ENGLISH_STRINGS,
  brandSubtitle: 'Nature Meets Intelligence',
  greetingMorning: 'Suprabhatam · Good Morning',
  greetingAfternoon: 'Namaste · Good Afternoon',
  greetingEvening: 'Shubha Sandhya · Good Evening',
  heroSubtitle:
    'Explore Dravyaguna medicinal plants, Rasa–Virya–Vipaka profiles, and AI-assisted Ayurvedic intelligence.',
  searchPlaceholder: 'Search Dravyaguna plants, Dosha symptoms, or Samhita citations...',
  discoverySubtitle: 'Curated Dravyaguna monographs from the Ayurvedic archive',
  navIdentify: 'Pratyaksha Pariksha (ID)',
  navSymptoms: 'Lakshana Pariksha',
  navKnowledgeBase: 'Dravyaguna Kosha',
  aiWelcomeMessage:
    'Namaste! Ask about Dravyaguna monographs (Rasa, Guna, Virya, Vipaka, Prabhava), Dosha balance, or Charaka & Sushruta Samhita citations.',
};

const TRANSLATIONS: Record<AppLanguage, AppStrings> = {
  English: ENGLISH_STRINGS,
  Hindi: HINDI_STRINGS,
  Telugu: TELUGU_STRINGS,
  'Sanskrit & English': SANSKRIT_STRINGS,
};

export function getLocalizedStrings(language: AppLanguage): AppStrings {
  return TRANSLATIONS[language] ?? ENGLISH_STRINGS;
}

export function getGreetingForHour(language: AppLanguage, date = new Date()): string {
  const strings = getLocalizedStrings(language);
  const hour = date.getHours();
  if (hour < 12) return strings.greetingMorning;
  if (hour < 17) return strings.greetingAfternoon;
  return strings.greetingEvening;
}

const PLANT_NAME_MAP: Record<string, Record<AppLanguage, string>> = {
  tulsi: {
    English: 'Tulsi (Holy Basil)',
    Hindi: 'तुलसी (Holy Basil)',
    Telugu: 'తులసి (Holy Basil)',
    'Sanskrit & English': 'Tulasi · Ocimum tenuiflorum',
  },
  neem: {
    English: 'Neem',
    Hindi: 'नीम (Neem)',
    Telugu: 'వేప (Neem)',
    'Sanskrit & English': 'Nimba · Arishta',
  },
  ashwagandha: {
    English: 'Ashwagandha',
    Hindi: 'अश्वगंधा (Ashwagandha)',
    Telugu: 'అశ్వగంధ (Ashwagandha)',
    'Sanskrit & English': 'Ashwagandha · Vajigandha',
  },
  turmeric: {
    English: 'Turmeric',
    Hindi: 'हल्दी (Turmeric)',
    Telugu: 'పసుపు (Turmeric)',
    'Sanskrit & English': 'Haridra · Kanchani',
  },
  'aloe-vera': {
    English: 'Aloe Vera',
    Hindi: 'एलोवेरा / घृतकुमारी',
    Telugu: 'కలబంద (Aloe Vera)',
    'Sanskrit & English': 'Kumari · Ghritakumari',
  },
  amla: {
    English: 'Amla (Indian Gooseberry)',
    Hindi: 'आंवला (Amla)',
    Telugu: 'ఉసిరి (Amla)',
    'Sanskrit & English': 'Amalaki · Dhatri',
  },
  brahmi: {
    English: 'Brahmi',
    Hindi: 'ब्राह्मी (Brahmi)',
    Telugu: 'బ్రాహ్మి (Brahmi)',
    'Sanskrit & English': 'Brahmi · Saraswati',
  },
  ginger: {
    English: 'Ginger',
    Hindi: 'अदरक / शुंठी (Ginger)',
    Telugu: 'అల్లం / శొంఠి (Ginger)',
    'Sanskrit & English': 'Ardraka · Shunthi',
  },
  giloy: {
    English: 'Giloy (Guduchi)',
    Hindi: 'गिलोय / गुडूची',
    Telugu: 'తిప్పతీగ / గుడూచి',
    'Sanskrit & English': 'Guduchi · Amrita',
  },
  shatavari: {
    English: 'Shatavari',
    Hindi: 'शतावरी (Shatavari)',
    Telugu: 'శతావరి (Shatavari)',
    'Sanskrit & English': 'Shatavari · Narayani',
  },
};

export function localizePlantTitle(plantId: string, fallback: string, language: AppLanguage): string {
  return PLANT_NAME_MAP[plantId]?.[language] ?? fallback;
}

const REPORT_TYPE_MAP: Record<string, Record<AppLanguage, string>> = {
  'Plant Identification': {
    English: 'Plant Identification',
    Hindi: 'पौधा पहचान',
    Telugu: 'మొక్క గుర్తింపు',
    'Sanskrit & English': 'Plant Identification',
  },
  'Symptom Analysis': {
    English: 'Symptom Analysis',
    Hindi: 'लक्षण विश्लेषण',
    Telugu: 'లక్షణాల విశ్లేషణ',
    'Sanskrit & English': 'Symptom Analysis',
  },
  'AI Analysis': {
    English: 'AI Analysis',
    Hindi: 'AI विश्लेषण',
    Telugu: 'AI విశ్లేషణ',
    'Sanskrit & English': 'AI Analysis',
  },
  All: {
    English: 'All',
    Hindi: 'सभी',
    Telugu: 'అన్నీ',
    'Sanskrit & English': 'All',
  },
};

export function localizeReportType(type: string, language: AppLanguage): string {
  return REPORT_TYPE_MAP[type]?.[language] ?? type;
}

const STATUS_MAP: Record<string, Record<AppLanguage, string>> = {
  Completed: { English: 'Completed', Hindi: 'पूर्ण', Telugu: 'పూర్తయింది', 'Sanskrit & English': 'Completed' },
  Saved: { English: 'Saved', Hindi: 'सहेजा गया', Telugu: 'సేవ్ అయింది', 'Sanskrit & English': 'Saved' },
  Archived: { English: 'Archived', Hindi: 'संग्रहीत', Telugu: 'ఆర్కైవ్ అయింది', 'Sanskrit & English': 'Archived' },
};

export function localizeStatus(status: string, language: AppLanguage): string {
  return STATUS_MAP[status]?.[language] ?? status;
}

const CATEGORY_MAP: Record<string, Record<AppLanguage, string>> = {
  All: { English: 'All', Hindi: 'सभी', Telugu: 'అన్నీ', 'Sanskrit & English': 'All' },
  Digestive: { English: 'Digestive', Hindi: 'पाचन', Telugu: 'జీర్ణక్రియ', 'Sanskrit & English': 'Agni · Digestive' },
  Respiratory: { English: 'Respiratory', Hindi: 'श्वसन', Telugu: 'శ్వాసకోశ', 'Sanskrit & English': 'Pranavaha · Respiratory' },
  Skin: { English: 'Skin', Hindi: 'त्वचा', Telugu: 'చర్మం', 'Sanskrit & English': 'Twak · Skin' },
  'General Wellness': { English: 'General Wellness', Hindi: 'सामान्य स्वास्थ्य', Telugu: 'సాధారణ ఆరోగ్యం', 'Sanskrit & English': 'Swasthya · Wellness' },
  Musculoskeletal: { English: 'Musculoskeletal', Hindi: 'मांसपेशी और जोड़', Telugu: 'కండరాలు & కీళ్ళు', 'Sanskrit & English': 'Asthi-Mamsa' },
  Neurological: { English: 'Neurological', Hindi: 'तंत्रिका और मन', Telugu: 'నాడీ & మానసిక', 'Sanskrit & English': 'Manovaha · Mind' },
};

export function localizeCategory(cat: string, language: AppLanguage): string {
  return CATEGORY_MAP[cat]?.[language] ?? cat;
}

const KB_FILTER_MAP: Record<string, Record<AppLanguage, string>> = {
  'Medicinal Plants': { English: 'Medicinal Plants', Hindi: 'औषधीय पौधे', Telugu: 'ఔషధ మొక్కలు', 'Sanskrit & English': 'Dravya · Plants' },
  'Medicinal Properties': { English: 'Medicinal Properties', Hindi: 'औषधीय गुण', Telugu: 'ఔషధ గుణాలు', 'Sanskrit & English': 'Guna · Properties' },
  Symptoms: { English: 'Symptoms', Hindi: 'लक्षण', Telugu: 'లక్షణాలు', 'Sanskrit & English': 'Lakshana · Symptoms' },
  'Traditional Uses': { English: 'Traditional Uses', Hindi: 'पारंपरिक उपयोग', Telugu: 'సంప్రదాయ ఉపయోగాలు', 'Sanskrit & English': 'Karma · Uses' },
  'Preparation Methods': { English: 'Preparation Methods', Hindi: 'निर्माण विधियाँ', Telugu: 'తయారీ విధానాలు', 'Sanskrit & English': 'Kalpana · Preps' },
  Precautions: { English: 'Precautions', Hindi: 'सावधानियां', Telugu: 'జాగ్రత్తలు', 'Sanskrit & English': 'Savadhani · Precautions' },
  References: { English: 'References', Hindi: 'संदर्भ', Telugu: 'ఆధారాలు', 'Sanskrit & English': 'Samhita · References' },
};

export function localizeKbFilter(filter: string, language: AppLanguage): string {
  return KB_FILTER_MAP[filter]?.[language] ?? filter;
}
