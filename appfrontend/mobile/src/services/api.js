import { Platform } from 'react-native';

const REQUEST_TIMEOUT_MS = 35000;

const MIME_BY_EXT = {
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  png: 'image/png',
  webp: 'image/webp',
  heic: 'image/heic',
  heif: 'image/heif',
  avif: 'image/avif',
  bmp: 'image/bmp',
  gif: 'image/gif',
  tif: 'image/tiff',
  tiff: 'image/tiff',
};

function normalizeBaseUrl(apiBaseUrl) {
  return (apiBaseUrl || '').trim().replace(/\/+$/, '');
}

function buildImageFilePart(uri, fallbackName = 'capture.jpg') {
  const cleanUri = uri || '';
  const pathWithoutQuery = cleanUri.split('?')[0];
  const rawName = pathWithoutQuery.split('/').pop() || fallbackName;
  const ext = rawName.split('.').pop()?.toLowerCase() || '';
  const type = MIME_BY_EXT[ext] || 'image/jpeg';
  const name = rawName.includes('.') ? rawName : fallbackName;
  return { uri: cleanUri, name, type };
}

function uploadMultipartXhr(url, formData, timeoutMs = REQUEST_TIMEOUT_MS) {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('POST', url);
    xhr.timeout = timeoutMs;
    xhr.setRequestHeader('Accept', 'application/json');

    xhr.onload = () => {
      const text = xhr.responseText || '';
      let data = {};
      try {
        data = text ? JSON.parse(text) : {};
      } catch {
        data = { error: text || `HTTP ${xhr.status}` };
      }
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(data);
      } else {
        reject(new Error(data.error || data.detail || `Server returned HTTP ${xhr.status}`));
      }
    };

    xhr.onerror = () => {
      reject(new Error(`Network request failed (${url}). Verify Backend URL in Profile → Settings.`));
    };

    xhr.ontimeout = () => {
      reject(new Error(`Upload timed out (${url}). Check backend connectivity.`));
    };

    xhr.send(formData);
  });
}

async function appendImageField(formData, fieldName, uri, fallbackName) {
  if (Platform.OS === 'web') {
    const res = await fetch(uri);
    const blob = await res.blob();
    formData.append(fieldName, blob, fallbackName);
  } else {
    formData.append(fieldName, buildImageFilePart(uri, fallbackName));
  }
}

async function requestJson(url, options = {}) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
  try {
    const response = await fetch(url, {
      ...options,
      signal: controller.signal,
    });
    const text = await response.text();
    let data = {};
    try {
      data = text ? JSON.parse(text) : {};
    } catch {
      data = { error: text || `HTTP ${response.status}` };
    }
    if (!response.ok) {
      throw new Error(data.error || data.detail || `Server returned HTTP ${response.status}`);
    }
    return data;
  } catch (err) {
    if (err.name === 'AbortError') {
      throw new Error(`Request timed out (${url}). Check backend connectivity.`);
    }
    if (err.message === 'Network request failed') {
      throw new Error(`Network request failed (${url}). Verify Backend URL in Profile → Settings.`);
    }
    throw err;
  } finally {
    clearTimeout(timer);
  }
}

export async function checkBackendHealth(apiBaseUrl) {
  const base = normalizeBaseUrl(apiBaseUrl);
  return requestJson(`${base}/health`, { method: 'GET' });
}

export async function fetchPlants(apiBaseUrl, query = '') {
  const base = normalizeBaseUrl(apiBaseUrl);
  const qs = query ? `?q=${encodeURIComponent(query)}` : '';
  return requestJson(`${base}/plants${qs}`, { method: 'GET' });
}

export async function fetchPlantDetail(apiBaseUrl, plantId) {
  const base = normalizeBaseUrl(apiBaseUrl);
  return requestJson(`${base}/plants/${encodeURIComponent(plantId)}`, { method: 'GET' });
}

export async function analyzePlantPhoto(apiBaseUrl, imageUri, language = 'en') {
  const base = normalizeBaseUrl(apiBaseUrl);
  const formData = new FormData();
  await appendImageField(formData, 'leafImage', imageUri, 'leaf_capture.jpg');
  if (language) formData.append('language', language);
  // XMLHttpRequest bypasses Expo SDK 58 winter fetch FormData limitations on native URIs.
  return uploadMultipartXhr(`${base}/analyze/plant`, formData);
}

export async function analyzeSkinPhoto(apiBaseUrl, imageUri, language = 'en') {
  const base = normalizeBaseUrl(apiBaseUrl);
  const formData = new FormData();
  await appendImageField(formData, 'skinImage', imageUri, 'skin_capture.jpg');
  if (language) formData.append('language', language);
  return uploadMultipartXhr(`${base}/analyze/skin`, formData);
}

export async function analyzeChatQuery(
  apiBaseUrl,
  { symptomText = '', language = 'auto', imageUri = null, imageMode = 'plant' }
) {
  const base = normalizeBaseUrl(apiBaseUrl);

  if (imageUri) {
    const formData = new FormData();
    const field = imageMode === 'skin' ? 'skinImage' : 'leafImage';
    await appendImageField(formData, field, imageUri, `${imageMode}_chat.jpg`);
    if (symptomText.trim()) {
      formData.append('symptomText', symptomText.trim());
    }
    formData.append('language', language);
    return uploadMultipartXhr(`${base}/analyze/multimodal`, formData);
  }

  return requestJson(`${base}/analyze/symptoms`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      symptomText: symptomText.trim(),
      language,
    }),
  });
}
