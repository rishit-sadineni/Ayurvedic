import { Platform } from 'react-native';

export const DEFAULT_EXAMPLE_API_URL = 'http://192.168.137.1:8000/api';
export const ADB_REVERSE_API_URL = 'http://127.0.0.1:8000/api';

const HEALTH_TIMEOUT_MS = 12000;
const JSON_TIMEOUT_MS = 35000;
const UPLOAD_TIMEOUT_MS = 120000;

// Matches rust-backend/src/agents/a1.rs MAX_IMAGE_BYTES and ALLOWED_MIME_TYPES
export const MAX_IMAGE_BYTES = 10 * 1024 * 1024;
export const ALLOWED_IMAGE_MIME_TYPES = [
  'image/png',
  'image/jpeg',
  'image/jpg',
  'image/webp',
  'image/bmp',
];

const MIME_BY_EXT = {
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  png: 'image/png',
  webp: 'image/webp',
  bmp: 'image/bmp',
  heic: 'image/heic',
  heif: 'image/heif',
  avif: 'image/avif',
  gif: 'image/gif',
  tif: 'image/tiff',
  tiff: 'image/tiff',
};

let authToken = null;

export function setAuthToken(token) {
  authToken = typeof token === 'string' && token.trim() ? token.trim() : null;
}

export class ApiError extends Error {
  constructor(message, options = {}) {
    super(message);
    this.name = 'ApiError';
    this.status = options.status ?? 0;
    this.code = options.code || 'unknown_error';
    this.url = options.url || '';
    this.isTimeout = Boolean(options.isTimeout);
    this.isNetworkError = Boolean(options.isNetworkError);
    this.detail = options.detail ?? null;
  }
}

export function normalizeBaseUrl(apiBaseUrl) {
  return (apiBaseUrl || '').trim().replace(/\/+$/, '');
}

export function getServerRootUrl(apiBaseUrl) {
  const base = normalizeBaseUrl(apiBaseUrl);
  return base.replace(/\/api\/v1$/i, '').replace(/\/api$/i, '');
}

export function buildApiUrl(apiBaseUrl, path) {
  const cleanPath = path.startsWith('/') ? path : `/${path}`;
  if (/^\/api\/v1(\/|$)/i.test(cleanPath)) {
    return `${getServerRootUrl(apiBaseUrl)}${cleanPath}`;
  }
  const base = normalizeBaseUrl(apiBaseUrl);
  if (/\/api$/i.test(base)) {
    return `${base}${cleanPath.replace(/^\/api(?=\/|$)/i, '')}`;
  }
  if (/\/api\/v1$/i.test(base)) {
    return `${getServerRootUrl(base)}/api${cleanPath.replace(/^\/api(?=\/|$)/i, '')}`;
  }
  return `${base}/api${cleanPath.replace(/^\/api(?=\/|$)/i, '')}`;
}

export function validateBackendUrl(rawUrl) {
  const trimmed = (rawUrl || '').trim();
  if (!trimmed) {
    return {
      ok: false,
      normalized: '',
      error: 'Backend URL is required (e.g., http://127.0.0.1:8000/api or http://<LAN-IP>:8000/api).',
    };
  }
  if (!/^https?:\/\//i.test(trimmed)) {
    return {
      ok: false,
      normalized: '',
      error: 'URL must start with http:// or https://',
    };
  }
  if (/\s/.test(trimmed)) {
    return {
      ok: false,
      normalized: '',
      error: 'URL cannot contain spaces.',
    };
  }

  let parsedHost = '';
  let parsedPort = '';
  try {
    const match = trimmed.match(/^(https?):\/\/([^/?#]+)(.*)$/i);
    if (!match) {
      throw new Error('Malformed URL');
    }
    const authority = match[2];
    const portMatch = authority.match(/^(\[[^\]]+\]|[^:]+)(?::(\d+))?$/);
    if (!portMatch) {
      return { ok: false, normalized: '', error: 'Invalid host or port in URL.' };
    }
    parsedHost = portMatch[1];
    parsedPort = portMatch[2] || '';
    if (!parsedHost) {
      return { ok: false, normalized: '', error: 'Host address is missing.' };
    }
    if (parsedPort) {
      const p = Number(parsedPort);
      if (!Number.isInteger(p) || p < 1 || p > 65535) {
        return { ok: false, normalized: '', error: `Port must be between 1 and 65535 (got ${parsedPort}).` };
      }
    }
  } catch {
    return { ok: false, normalized: '', error: 'Invalid URL format.' };
  }

  let normalized = trimmed.replace(/\/+$/, '');
  if (!/\/api(\/v1)?$/i.test(normalized)) {
    normalized = `${normalized}/api`;
  }
  return { ok: true, normalized, error: null };
}

function extractBackendError(data, status, rawText) {
  if (data && typeof data === 'object') {
    if (typeof data.error === 'string' && data.error.trim()) {
      return { message: data.error.trim(), code: data.code || `http_${status}` };
    }
    if (data.detail && typeof data.detail === 'object') {
      const msg = data.detail.message || data.detail.error;
      if (typeof msg === 'string' && msg.trim()) {
        return {
          message: msg.trim(),
          code: typeof data.detail.error === 'string' ? data.detail.error : `http_${status}`,
        };
      }
    }
    if (typeof data.detail === 'string' && data.detail.trim()) {
      return { message: data.detail.trim(), code: `http_${status}` };
    }
    if (typeof data.message === 'string' && data.message.trim()) {
      return { message: data.message.trim(), code: `http_${status}` };
    }
  }
  if (rawText && rawText.trim() && !rawText.trim().startsWith('<')) {
    return { message: rawText.trim().slice(0, 240), code: `http_${status}` };
  }
  return { message: `Server returned HTTP ${status}`, code: `http_${status}` };
}

function buildAuthHeaders(extraHeaders = {}) {
  const headers = {
    Accept: 'application/json',
    ...extraHeaders,
  };
  if (authToken) {
    headers.Authorization = `Bearer ${authToken}`;
  }
  return headers;
}

function inferImageMeta(uri, fileMeta = {}, fallbackName = 'capture.jpg') {
  const cleanUri = uri || '';
  const pathWithoutQuery = cleanUri.split('?')[0];
  const uriName = pathWithoutQuery.split('/').pop() || '';
  const rawName = (fileMeta.fileName || uriName || fallbackName).trim();
  const ext = rawName.split('.').pop()?.toLowerCase() || '';

  let mimeType = (fileMeta.mimeType || '').toLowerCase().trim();
  if (!mimeType || mimeType === 'image') {
    mimeType = MIME_BY_EXT[ext] || 'image/jpeg';
  }
  if (mimeType === 'image/jpg') {
    mimeType = 'image/jpeg';
  }

  let name = rawName;
  if (!name.includes('.')) {
    const inferredExt = mimeType.split('/')[1] || 'jpg';
    name = `${fallbackName.replace(/\.[^.]+$/, '')}.${inferredExt === 'jpeg' ? 'jpg' : inferredExt}`;
  }

  return { uri: cleanUri, name, type: mimeType };
}

export function validateImageAsset(asset, fallbackName = 'capture.jpg') {
  const uri = typeof asset === 'string' ? asset : asset?.uri;
  if (!uri) {
    return { ok: false, error: 'No image selected. Please capture or choose a photo first.' };
  }
  const fileMeta = typeof asset === 'object' && asset ? asset : {};
  if (typeof fileMeta.fileSize === 'number' && fileMeta.fileSize > MAX_IMAGE_BYTES) {
    const mb = (fileMeta.fileSize / (1024 * 1024)).toFixed(1);
    return {
      ok: false,
      error: `Image is ${mb} MB, which exceeds the backend 10 MB limit. Please select a smaller image.`,
    };
  }
  const inferred = inferImageMeta(uri, fileMeta, fallbackName);
  const supported = ALLOWED_IMAGE_MIME_TYPES.includes(inferred.type);
  if (!supported) {
    return {
      ok: false,
      error: `Unsupported image format (${inferred.type}). Rust backend accepts JPEG, PNG, WebP, or BMP images.`,
    };
  }
  return { ok: true, filePart: inferred, error: null };
}

function uploadMultipartXhr(url, formData, { timeoutMs = UPLOAD_TIMEOUT_MS, onProgress } = {}) {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('POST', url);
    xhr.timeout = timeoutMs;
    const headers = buildAuthHeaders();
    Object.entries(headers).forEach(([k, v]) => {
      if (v) xhr.setRequestHeader(k, v);
    });

    if (xhr.upload && typeof onProgress === 'function') {
      xhr.upload.onprogress = (evt) => {
        if (evt.lengthComputable && evt.total > 0) {
          const percent = Math.min(100, Math.round((evt.loaded / evt.total) * 100));
          onProgress({ loaded: evt.loaded, total: evt.total, percent });
        }
      };
    }

    xhr.onload = () => {
      const text = xhr.responseText || '';
      if (!text.trim() && xhr.status >= 200 && xhr.status < 300) {
        reject(
          new ApiError(`Backend returned an empty response (${url}).`, {
            status: xhr.status,
            code: 'empty_response',
            url,
          })
        );
        return;
      }

      let data = null;
      try {
        data = text ? JSON.parse(text) : null;
      } catch {
        reject(
          new ApiError(
            xhr.status >= 200 && xhr.status < 300
              ? `Backend returned invalid JSON (${url}). Verify Backend URL points to the Rust server.`
              : `Server returned HTTP ${xhr.status} (${url}).`,
            {
              status: xhr.status,
              code: 'invalid_json',
              url,
            }
          )
        );
        return;
      }

      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(data);
      } else {
        const parsedErr = extractBackendError(data, xhr.status, text);
        reject(
          new ApiError(parsedErr.message, {
            status: xhr.status,
            code: parsedErr.code,
            url,
            detail: data?.detail ?? null,
          })
        );
      }
    };

    xhr.onerror = () => {
      reject(
        new ApiError(
          `Cannot reach backend (${url}). Check USB ADB reverse (adb reverse tcp:8000 tcp:8000) or Wi-Fi LAN URL in Profile → Settings.`,
          { status: 0, code: 'network_error', url, isNetworkError: true }
        )
      );
    };

    xhr.ontimeout = () => {
      reject(
        new ApiError(
          `Request timed out after ${Math.round(timeoutMs / 1000)}s (${url}). Backend inference may be busy or unreachable.`,
          { status: 0, code: 'timeout', url, isTimeout: true }
        )
      );
    };

    xhr.send(formData);
  });
}

async function appendImageField(formData, fieldName, uri, fileMeta, fallbackName) {
  const filePart = inferImageMeta(uri, fileMeta, fallbackName);
  if (Platform.OS === 'web') {
    const res = await fetch(filePart.uri);
    const blob = await res.blob();
    formData.append(fieldName, blob, filePart.name);
  } else {
    formData.append(fieldName, filePart);
  }
}

async function requestJson(url, options = {}, timeoutMs = JSON_TIMEOUT_MS) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(url, {
      ...options,
      headers: buildAuthHeaders(options.headers),
      signal: controller.signal,
    });
    const text = await response.text();

    if (!text.trim()) {
      if (!response.ok) {
        throw new ApiError(`Server returned HTTP ${response.status} (${url}).`, {
          status: response.status,
          code: `http_${response.status}`,
          url,
        });
      }
      throw new ApiError(`Backend returned an empty response (${url}).`, {
        status: response.status,
        code: 'empty_response',
        url,
      });
    }

    let data = null;
    try {
      data = JSON.parse(text);
    } catch {
      const parsedErr = extractBackendError(null, response.status, text);
      throw new ApiError(
        response.ok
          ? `Backend returned invalid JSON (${url}). Verify Backend URL.`
          : parsedErr.message,
        { status: response.status, code: 'invalid_json', url }
      );
    }

    if (!response.ok) {
      const parsedErr = extractBackendError(data, response.status, text);
      throw new ApiError(parsedErr.message, {
        status: response.status,
        code: parsedErr.code,
        url,
        detail: data?.detail ?? null,
      });
    }
    return data;
  } catch (err) {
    if (err instanceof ApiError) throw err;
    if (err?.name === 'AbortError') {
      throw new ApiError(
        `Request timed out after ${Math.round(timeoutMs / 1000)}s (${url}). Check backend connectivity.`,
        { status: 0, code: 'timeout', url, isTimeout: true }
      );
    }
    throw new ApiError(
      `Cannot reach backend (${url}). Check USB ADB reverse or Wi-Fi LAN URL in Profile → Settings.`,
      { status: 0, code: 'network_error', url, isNetworkError: true }
    );
  } finally {
    clearTimeout(timer);
  }
}

function extractGeminiIdentifiedPlant(answer) {
  if (typeof answer !== 'string' || !answer.trim()) return null;
  const clean = (s) => s.replace(/[*_`]+/g, '').trim();

  const sciMatch = answer.match(/Scientific\s+Name\s*\*?\*?\s*:\s*\*?\*?\s*\*?([^\n*]+?)\*?(?:\s*\(|$|\n)/i);
  const commonMatch = answer.match(/Common\s+Name\s*\*?\*?\s*:\s*\*?\*?\s*\*?([^\n*]+?)\*?(?:\n|$)/i);
  const famMatch = answer.match(/Family\s*\*?\*?\s*:\s*\*?\*?\s*\*?([^\n*]+?)\*?(?:\n|$)/i);
  const headerMatch = answer.match(/Identified\s+Plant\s*:\s*\*+([A-Z][a-z]+(?:\s+[a-z][a-z.-]+)?)\*+/i);

  const scientific_name = sciMatch ? clean(sciMatch[1]) : headerMatch ? clean(headerMatch[1]) : '';
  const common_name = commonMatch ? clean(commonMatch[1]) : '';
  const family = famMatch ? clean(famMatch[1]) : '';

  if (!scientific_name && !common_name) return null;
  return {
    common_name: common_name || scientific_name,
    scientific_name,
    family,
  };
}

export function parseAnalysisResponse(data) {
  if (!data || typeof data !== 'object') {
    return {
      hasResult: false,
      isMock: false,
      isUnsupportedImage: false,
      isUncertain: false,
      oodWarning: null,
      plantPredictions: [],
      skinPredictions: [],
      skinRaw: null,
      plantRaw: null,
      symptomAnalysis: null,
      imageAnalyses: [],
      answer: '',
      sources: [],
      safetyNotices: [],
      disclaimer: '',
      agentTrace: [],
      routingMode: '',
      requestId: '',
      conversationId: '',
    };
  }

  const imageAnalyses = Array.isArray(data.imageAnalyses) ? data.imageAnalyses : [];
  const firstImg = imageAnalyses[0] || null;

  const plantSection = data.plantIdentification || {};
  const plantRaw = plantSection.raw && typeof plantSection.raw === 'object' ? plantSection.raw : null;
  const rawCatalogCandidates = Array.isArray(plantSection.topPredictions)
    ? plantSection.topPredictions
    : [];
  const rawDetectedPlants = Array.isArray(plantRaw?.detected_plants)
    ? plantRaw.detected_plants
    : [];
  const adapterSource = typeof plantRaw?.adapter_source === 'string' ? plantRaw.adapter_source : '';
  const llmProvider = typeof data.llm_provider === 'string' ? data.llm_provider : '';
  const answerText =
    typeof data.answer === 'string' && data.answer.trim()
      ? data.answer.trim()
      : typeof data.detailAnalysis?.summary === 'string'
        ? data.detailAnalysis.summary.trim()
        : '';

  const isOpenWorldGemini =
    adapterSource.includes('gemini_vision') ||
    rawDetectedPlants.some((dp) => dp?.dataset_status === 'outside_391_species_catalog_open_world');

  // If Rust backend promoted an open-world Gemini Vision identification (e.g. Strelitzia / Heliconia),
  // prefer detected_plants / predicted_common_name instead of stale low-confidence 391-species catalog guesses.
  let plantPredictions = rawCatalogCandidates;
  let catalogFallbackCandidates = [];
  let isGeminiAnswerOverride = false;
  if (isOpenWorldGemini && rawDetectedPlants.length > 0) {
    plantPredictions = rawDetectedPlants.map((dp) => ({
      plant_id: null,
      common_name: dp.predicted_common_name || dp.predicted_botanical_name || 'Unconfirmed Plant',
      scientific_name: dp.predicted_botanical_name || '',
      family: dp.botanical_family || '',
      confidence: typeof dp.confidence_score === 'number' ? dp.confidence_score : 0,
      region_label: dp.region_label || '',
      dataset_status: dp.dataset_status || '',
      is_uncertain: Boolean(dp.is_uncertain),
      uncertainty_note: dp.uncertainty_note || '',
      medicinal_uses: dp.medicinal_uses || '',
      is_open_world: true,
    }));
    catalogFallbackCandidates = rawCatalogCandidates;
  } else if (isOpenWorldGemini && plantRaw?.predicted_common_name) {
    plantPredictions = [
      {
        plant_id: null,
        common_name: plantRaw.predicted_common_name,
        scientific_name: plantRaw.predicted_botanical_name || '',
        family: '',
        confidence: typeof plantRaw.confidence_score === 'number' ? plantRaw.confidence_score : 0,
        is_uncertain: Boolean(plantRaw.is_uncertain),
        uncertainty_note: plantRaw.uncertainty_note || '',
        is_open_world: true,
      },
    ];
    catalogFallbackCandidates = rawCatalogCandidates;
  } else if (
    llmProvider.toLowerCase().includes('gemini') &&
    rawCatalogCandidates.length > 0 &&
    (typeof rawCatalogCandidates[0]?.confidence === 'number' ? rawCatalogCandidates[0].confidence : 0) < 0.7
  ) {
    // When local BioCLIP confidence is < 70% and Gemini Vision returned a different species in `answer`
    // (e.g. Cyperus alternifolius / Umbrella Papyrus instead of Raffia Palm 62%), promote Gemini's genuine answer.
    const geminiParsed = extractGeminiIdentifiedPlant(answerText);
    const localSci = (rawCatalogCandidates[0]?.scientific_name || '').toLowerCase();
    const gemSci = (geminiParsed?.scientific_name || '').toLowerCase();
    if (geminiParsed && gemSci && !localSci.includes(gemSci) && !gemSci.includes(localSci)) {
      plantPredictions = [
        {
          plant_id: null,
          common_name: geminiParsed.common_name,
          scientific_name: geminiParsed.scientific_name,
          family: geminiParsed.family,
          confidence: null,
          is_uncertain: false,
          uncertainty_note: 'Identified by Google Gemini Vision because local 391-species score was below 70%.',
          is_open_world: true,
        },
      ];
      catalogFallbackCandidates = rawCatalogCandidates;
      isGeminiAnswerOverride = true;
    }
  }

  const effectiveOpenWorldGemini = isOpenWorldGemini || isGeminiAnswerOverride;
  const topPlantConf =
    typeof plantPredictions[0]?.confidence === 'number'
      ? plantPredictions[0].confidence
      : typeof plantRaw?.confidence_score === 'number'
        ? plantRaw.confidence_score
        : 0;
  const isLowConfidencePlant =
    !effectiveOpenWorldGemini && plantPredictions.length > 0 && topPlantConf < 0.7;

  const skinSection = data.symptomIdentification?.skinAnalysis || {};
  const skinRaw = skinSection.raw && typeof skinSection.raw === 'object' ? skinSection.raw : null;
  const skinPredictions = Array.isArray(skinSection.predictions) ? skinSection.predictions : [];

  const symptomAnalysis = data.symptomIdentification?.symptomAnalysis || null;
  const isUnsupportedImage = Boolean(
    data.isUnsupportedImage ||
      plantSection.isUnsupportedImage ||
      imageAnalyses.some((img) => img?.is_unsupported)
  );
  const isUncertain = Boolean(
    data.isUncertain ||
      plantSection.isUncertain ||
      (plantRaw?.is_uncertain === true) ||
      isLowConfidencePlant ||
      imageAnalyses.some((img) => img?.is_uncertain)
  );

  const oodWarning =
    (typeof data.oodWarning === 'string' && data.oodWarning.trim() ? data.oodWarning.trim() : null) ||
    (typeof plantRaw?.uncertainty_note === 'string' && plantRaw.uncertainty_note.trim()
      ? plantRaw.uncertainty_note.trim()
      : null) ||
    (typeof skinRaw?.uncertainty_note === 'string' && skinRaw.uncertainty_note.trim()
      ? skinRaw.uncertainty_note.trim()
      : null) ||
    ((isUnsupportedImage || isUncertain) && firstImg?.summary ? firstImg.summary : null);

  const sources = Array.isArray(data.sources)
    ? data.sources
    : Array.isArray(data.explainableAi?.sources)
      ? data.explainableAi.sources
      : [];

  const safetyNotices = Array.isArray(data.explainableAi?.limitations)
    ? data.explainableAi.limitations.filter((s) => typeof s === 'string' && s.trim())
    : data.disclaimer
      ? [data.disclaimer]
      : [];

  const answer = answerText;

  const agentTrace = Array.isArray(data.agentTrace) ? data.agentTrace : [];
  const isMock = data.isMock === true;
  const hasResult = Boolean(
    answer ||
      plantPredictions.length > 0 ||
      skinPredictions.length > 0 ||
      imageAnalyses.length > 0 ||
      isUnsupportedImage ||
      isUncertain
  );

  return {
    hasResult,
    isMock,
    isUnsupportedImage,
    isUncertain,
    isOpenWorldGemini: effectiveOpenWorldGemini,
    isLowConfidencePlant,
    adapterSource,
    catalogFallbackCandidates,
    oodWarning,
    plantPredictions,
    skinPredictions,
    skinRaw,
    plantRaw,
    symptomAnalysis,
    imageAnalyses,
    answer,
    sources,
    safetyNotices,
    disclaimer: data.disclaimer || safetyNotices[0] || '',
    agentTrace,
    routingMode: data.routing_mode || '',
    requestId: data.request_id || '',
    conversationId: data.conversation_id || '',
    llmProvider,
  };
}

export const SKIN_QA_MAX_QUESTIONS = 6;

export function buildSkinAyurvedicRemedyPrompt({ initialHint = '', language = 'en' }) {
  const langLabel = language === 'te' ? 'Telugu' : language === 'hi' ? 'Hindi' : 'English';
  return [
    `Analyze this skin photo visually (like a botanical/dermatological visual lookup) and respond in ${langLabel}.`,
    initialHint ? `Local DenseNet201 model context: ${initialHint}` : '',
    'Step 1: State the single most likely visible skin condition or pattern clearly (e.g., Eczema / Atopic Dermatitis, Contact Dermatitis, Acne, Fungal Infection / Tinea, Psoriasis, Urticaria / Hives, Insect Bite, Folliculitis, Hyperpigmentation, Lichen Simplex Chronicus, Minor Scratch / Abrasion, Burn, etc.).',
    'Step 2: Recommend 2 to 4 traditional Ayurvedic medicinal PLANTS (prefer leaf-based remedies: leaf paste, cooled leaf wash/decoction, fresh leaf juice, fresh gel, or herbal tea to drink). Prioritize well-known Indian medicinal plants such as Neem (Azadirachta indica), Aloe Vera (Aloe barbadensis), Tulsi (Ocimum tenuiflorum), Brahmi/Gotu Kola (Centella asiatica), Turmeric (Curcuma longa), Amla (Phyllanthus emblica), Giloy (Tinospora cordifolia), Henna (Lawsonia inermis), Hibiscus (Hibiscus rosa-sinensis), Guava leaf (Psidium guajava), Betel leaf (Piper betle), Mint (Mentha spicata), Honge/Karanja (Pongamia pinnata), Pomegranate (Punica granatum), Red Sandalwood (Pterocarpus santalinus), Doddapatre (Plectranthus amboinicus), Ashwagandha (Withania somnifera).',
    'CRITICAL SAFETY: If the photo shows broken skin, bleeding, or a fresh cut/scratch/abrasion/burn (set "is_open_wound": true), do NOT advise applying raw/unsterile leaf pastes or juices inside the open wound. In that case, put clean wound hygiene & tetanus check in "general_care", and only recommend gentle internal wellness leaves (e.g., Turmeric milk/Giloy/Amla) or intact-skin soothing plants after healing.',
    'Frame the condition clearly as educational screening (not a confirmed clinical diagnosis). Include realistic "when_to_see_doctor" guidance.',
    'Respond strictly in JSON (no markdown outside JSON):',
    '{"condition_name":"...","confidence_pct":75,"is_open_wound":false,"visual_summary":"...","recommended_plants":[{"common_name":"Neem","scientific_name":"Azadirachta indica","part_used":"Fresh leaves","method":"Leaf Paste / Decoction Wash","how_to_use":"Simple exact step-by-step preparation (apply or drink).","safety_note":"Patch test first; external use only."}],"general_care":["..."],"when_to_see_doctor":["..."]}',
  ]
    .filter(Boolean)
    .join('\n\n');
}

export function parseSkinAyurvedicRemedy(rawAnswer) {
  const text = typeof rawAnswer === 'string' ? rawAnswer.trim() : '';
  if (!text) return null;

  let jsonCandidate = '';
  const fenced = text.match(/```(?:json)?\s*([\s\S]*?)```/i);
  if (fenced && fenced[1]) {
    jsonCandidate = fenced[1].trim();
  } else {
    const start = text.indexOf('{');
    const end = text.lastIndexOf('}');
    if (start !== -1 && end > start) {
      jsonCandidate = text.slice(start, end + 1);
    }
  }

  if (jsonCandidate) {
    try {
      const obj = JSON.parse(jsonCandidate);
      if (obj && (obj.condition_name || Array.isArray(obj.recommended_plants))) {
        const plants = Array.isArray(obj.recommended_plants)
          ? obj.recommended_plants
              .filter((p) => p && (p.common_name || p.scientific_name))
              .slice(0, 4)
              .map((p) => ({
                commonName: String(p.common_name || p.scientific_name || '').trim(),
                scientificName: String(p.scientific_name || '').trim(),
                partUsed: String(p.part_used || 'Leaves').trim(),
                method: String(p.method || 'Traditional Prep').trim(),
                howToUse: String(p.how_to_use || '').trim(),
                safetyNote: String(p.safety_note || 'Perform a small patch test first.').trim(),
              }))
          : [];
        return {
          ok: true,
          conditionName: String(obj.condition_name || 'Possible Skin Pattern').trim(),
          confidencePct:
            typeof obj.confidence_pct === 'number'
              ? Math.max(0, Math.min(100, Math.round(obj.confidence_pct)))
              : null,
          isOpenWound: Boolean(obj.is_open_wound),
          visualSummary: String(obj.visual_summary || '').trim(),
          recommendedPlants: plants,
          generalCare: Array.isArray(obj.general_care) ? obj.general_care.filter(Boolean) : [],
          whenToSeeDoctor: Array.isArray(obj.when_to_see_doctor)
            ? obj.when_to_see_doctor.filter(Boolean)
            : [],
        };
      }
    } catch {
      // fall through
    }
  }

  return null;
}

export function buildSkinQaPrompt({ history = [], initialHint = '', language = 'en', isFinal = false }) {
  const langLabel = language === 'te' ? 'Telugu' : language === 'hi' ? 'Hindi' : 'English';
  const transcript = history.length
    ? history.map((h, i) => `Q${i + 1}: ${h.question}\nUser answer: ${h.answer}`).join('\n')
    : 'No questions answered yet.';

  if (isFinal) {
    return [
      `You are conducting an educational Akinator-style guided skin check in ${langLabel}.`,
      initialHint ? `Initial visual model context: ${initialHint}` : '',
      `Q&A so far:\n${transcript}`,
      'You have gathered enough answers. Do NOT ask another question. Provide a clear, safe, educational assessment (NOT a confirmed medical diagnosis) matching the actual cause (including minor injury / scratch / abrasion / scrape / cut / burn / insect bite / friction / contact reaction / rash / acne / fungal, etc.).',
      'IMPORTANT SAFETY: If skin is broken/scratched (especially by metal or outdoors), prioritize gentle cleaning with clean water/mild soap, keeping it protected, checking tetanus vaccination status, and watching for infection signs (pus, warmth, spreading redness, fever). Do NOT advise applying raw/unsterile herb pastes directly inside an open wound.',
      'Respond strictly in JSON (no extra text):',
      '{"status":"done","likely_condition":"...","confidence_note":"...","summary":"...","ayurvedic_remedies":["..."],"self_care":["..."],"when_to_see_doctor":["..."]}',
    ]
      .filter(Boolean)
      .join('\n\n');
  }

  return [
    `You are conducting an educational Akinator-style guided skin check in ${langLabel}.`,
    'Consider ALL common skin causes — NOT just eczema/dermatitis/rashes. Always consider minor physical trauma (scratch, scrape, abrasion, cut, friction, bruise, burn), insect bites, allergies/contact reactions, acne, fungal patches, and inflammatory rashes.',
    history.length === 0
      ? 'TURN 1 RULE: Your FIRST question MUST separate physical injury vs spontaneous skin condition (for example: "Did this happen from a scratch, scrape, bump, or burn, or did it appear on its own?" with options like ["Scratch / Injury", "Insect bite", "Appeared on its own", "Not sure"]).'
      : 'Ask ONE short, decisive clarifying question that narrows the most likely cause based on previous answers (never force the user into rash-only choices if injury/bite/burn is plausible).',
    initialHint ? `Initial visual model context: ${initialHint}` : '',
    `Q&A so far (${history.length}/${SKIN_QA_MAX_QUESTIONS}):\n${transcript}`,
    'If you are NOT yet reasonably confident, reply strictly in JSON:',
    '{"status":"ask","question":"One short question?","options":["Option 1","Option 2","Option 3","Not sure"]}',
    'If you ARE confident enough to narrow down the likely cause (e.g., user confirmed a metal-chair scratch/abrasion, insect bite, etc.), reply strictly in JSON:',
    '{"status":"done","likely_condition":"...","confidence_note":"...","summary":"...","ayurvedic_remedies":["..."],"self_care":["..."],"when_to_see_doctor":["..."]}',
    'IMPORTANT SAFETY: For broken skin/scratches (especially metal/dirty objects), emphasize clean washing, watching for infection, and tetanus status — never advise putting raw herbs inside open wounds.',
  ]
    .filter(Boolean)
    .join('\n\n');
}

export function parseSkinQaTurn(rawAnswer, questionCount = 0) {
  const text = typeof rawAnswer === 'string' ? rawAnswer.trim() : '';
  if (!text) {
    return { status: 'error', error: 'Empty response received from backend.' };
  }

  // Try extracting fenced JSON or bare JSON object
  let jsonCandidate = '';
  const fenced = text.match(/```(?:json)?\s*([\s\S]*?)```/i);
  if (fenced && fenced[1]) {
    jsonCandidate = fenced[1].trim();
  } else {
    const start = text.indexOf('{');
    const end = text.lastIndexOf('}');
    if (start !== -1 && end > start) {
      jsonCandidate = text.slice(start, end + 1);
    }
  }

  if (jsonCandidate) {
    try {
      const obj = JSON.parse(jsonCandidate);
      if (obj && obj.status === 'ask' && typeof obj.question === 'string' && obj.question.trim()) {
        const opts = Array.isArray(obj.options)
          ? obj.options.filter((o) => typeof o === 'string' && o.trim()).slice(0, 4)
          : ['Yes', 'No', 'Not sure'];
        return {
          status: 'ask',
          question: obj.question.trim(),
          options: opts.length ? opts : ['Yes', 'No', 'Not sure'],
        };
      }
      if (obj && (obj.status === 'done' || obj.likely_condition)) {
        return {
          status: 'done',
          likelyCondition: obj.likely_condition || 'Possible Skin Pattern',
          confidenceNote: obj.confidence_note || '',
          summary: obj.summary || '',
          ayurvedicRemedies: Array.isArray(obj.ayurvedic_remedies) ? obj.ayurvedic_remedies.filter(Boolean) : [],
          selfCare: Array.isArray(obj.self_care) ? obj.self_care.filter(Boolean) : [],
          whenToSeeDoctor: Array.isArray(obj.when_to_see_doctor) ? obj.when_to_see_doctor.filter(Boolean) : [],
        };
      }
    } catch {
      // fall through to prose parsing below
    }
  }

  // Clean prose fallback (when Rust backend wraps Gemini output in markdown prose)
  const lines = text
    .split('\n')
    .map((l) => l.replace(/^[*#>\-\d.)\s]+/, '').replace(/[*_`]+/g, '').trim())
    .filter(Boolean);
  const questionLine = [...lines].reverse().find((l) => l.endsWith('?') && l.length < 220);
  if (questionLine && questionCount < SKIN_QA_MAX_QUESTIONS) {
    return {
      status: 'ask',
      question: questionLine,
      options: ['Yes', 'No', 'Not sure'],
    };
  }

  return {
    status: 'done',
    likelyCondition: 'Guided Skin Assessment',
    confidenceNote: 'Educational guidance based on your photo and answers.',
    summary: text,
    ayurvedicRemedies: [],
    selfCare: [],
    whenToSeeDoctor: [
      'Consult a qualified dermatologist if the rash spreads rapidly, becomes painful, bleeds, blisters, or comes with fever.',
    ],
  };
}

export async function checkBackendHealth(apiBaseUrl) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const url = buildApiUrl(checked.normalized, '/health');
  const data = await requestJson(url, { method: 'GET' }, HEALTH_TIMEOUT_MS);
  if (!data || data.status !== 'ok') {
    throw new ApiError('Server responded, but did not report healthy status.', {
      code: 'unhealthy_response',
      url,
      detail: data,
    });
  }
  return data;
}

export async function fetchPlants(apiBaseUrl, query = '', limit = 100) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const params = [];
  if (query && query.trim()) {
    params.push(`search=${encodeURIComponent(query.trim())}`);
  }
  if (limit) {
    params.push(`limit=${encodeURIComponent(String(limit))}`);
  }
  const qs = params.length ? `?${params.join('&')}` : '';
  return requestJson(buildApiUrl(checked.normalized, `/plants${qs}`), { method: 'GET' });
}

export async function fetchPlantDetail(apiBaseUrl, plantId) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  return requestJson(
    buildApiUrl(checked.normalized, `/plants/${encodeURIComponent(plantId)}`),
    { method: 'GET' }
  );
}

export async function analyzePlantPhoto(apiBaseUrl, imageUri, options = {}) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const lang = typeof options === 'string' ? options : options.language || 'en';
  const opts = typeof options === 'object' && options ? options : {};
  const formData = new FormData();
  await appendImageField(formData, 'leafImage', imageUri, opts.fileMeta, 'leaf_capture.jpg');
  if (lang) formData.append('language', lang);
  if (opts.conversationId) formData.append('conversation_id', opts.conversationId);
  if (opts.clientRequestId) formData.append('client_request_id', opts.clientRequestId);
  // XMLHttpRequest bypasses Expo SDK 58 fetch FormData limitations on native URIs and exposes upload progress.
  return uploadMultipartXhr(buildApiUrl(checked.normalized, '/analyze/plant'), formData, {
    onProgress: opts.onProgress,
  });
}

export async function analyzeSkinPhoto(apiBaseUrl, imageUri, options = {}) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const lang = typeof options === 'string' ? options : options.language || 'en';
  const opts = typeof options === 'object' && options ? options : {};
  const formData = new FormData();
  await appendImageField(formData, 'skinImage', imageUri, opts.fileMeta, 'skin_capture.jpg');
  if (lang) formData.append('language', lang);
  if (opts.conversationId) formData.append('conversation_id', opts.conversationId);
  if (opts.clientRequestId) formData.append('client_request_id', opts.clientRequestId);
  return uploadMultipartXhr(buildApiUrl(checked.normalized, '/analyze/skin'), formData, {
    onProgress: opts.onProgress,
  });
}

export async function analyzeChatQuery(
  apiBaseUrl,
  {
    symptomText = '',
    language = 'auto',
    imageUri = null,
    imageMode = 'auto',
    fileMeta = null,
    conversationId = null,
    onProgress = null,
  }
) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }

  if (imageUri) {
    const formData = new FormData();
    const field =
      imageMode === 'skin' ? 'skinImage' : imageMode === 'plant' ? 'leafImage' : 'image';
    const fallbackName =
      imageMode === 'skin' ? 'skin_chat.jpg' : imageMode === 'plant' ? 'leaf_chat.jpg' : 'photo_chat.jpg';
    await appendImageField(formData, field, imageUri, fileMeta, fallbackName);
    if (symptomText.trim()) {
      formData.append('symptomText', symptomText.trim());
    }
    if (language) formData.append('language', language);
    if (conversationId) formData.append('conversation_id', conversationId);
    return uploadMultipartXhr(buildApiUrl(checked.normalized, '/analyze/multimodal'), formData, {
      onProgress,
    });
  }

  const body = {
    symptomText: symptomText.trim(),
    language,
  };
  if (conversationId) body.conversation_id = conversationId;

  return requestJson(
    buildApiUrl(checked.normalized, '/analyze/symptoms'),
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    },
    UPLOAD_TIMEOUT_MS
  );
}

export async function fetchChatHistory(apiBaseUrl, conversationId) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const url = buildApiUrl(
    checked.normalized,
    `/api/v1/chat/history?conversation_id=${encodeURIComponent(conversationId || '')}`
  );
  return requestJson(url, { method: 'GET' });
}

export async function resetChatSession(apiBaseUrl, conversationId) {
  const checked = validateBackendUrl(apiBaseUrl);
  if (!checked.ok) {
    throw new ApiError(checked.error, { code: 'invalid_url', url: apiBaseUrl });
  }
  const url = buildApiUrl(
    checked.normalized,
    `/api/v1/chat/reset?conversation_id=${encodeURIComponent(conversationId || '')}`
  );
  return requestJson(url, { method: 'POST' });
}
