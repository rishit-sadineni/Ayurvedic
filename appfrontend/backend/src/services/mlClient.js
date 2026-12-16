import axios from 'axios';

const getBaseUrl = () => process.env.ML_SERVICE_URL || 'http://127.0.0.1:8000';

export async function checkMlServiceHealth() {
  try {
    const res = await axios.get(`${getBaseUrl()}/health`, { timeout: 2500 });
    return { reachable: true, ...res.data };
  } catch (error) {
    return {
      reachable: false,
      status: 'unreachable',
      error: error.message,
      url: getBaseUrl(),
    };
  }
}

export async function callPlantClassifier(file) {
  const form = new FormData();
  const blob = new Blob([file.buffer], { type: file.mimetype || 'image/jpeg' });
  form.append('file', blob, file.originalname || 'leaf.jpg');

  const response = await fetch(`${getBaseUrl()}/predict/plant`, {
    method: 'POST',
    body: form,
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) {
    const errText = await response.text().catch(() => '');
    throw new Error(errText || `FastAPI /predict/plant failed with HTTP ${response.status}`);
  }
  return response.json();
}

export async function callSkinClassifier(file) {
  const form = new FormData();
  const blob = new Blob([file.buffer], { type: file.mimetype || 'image/jpeg' });
  form.append('file', blob, file.originalname || 'skin.jpg');

  const response = await fetch(`${getBaseUrl()}/predict/skin`, {
    method: 'POST',
    body: form,
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) {
    const errText = await response.text().catch(() => '');
    throw new Error(errText || `FastAPI /predict/skin failed with HTTP ${response.status}`);
  }
  return response.json();
}

export async function callSymptomClassifier(text, language = 'auto') {
  const res = await axios.post(
    `${getBaseUrl()}/predict/symptoms`,
    { text, language },
    { timeout: 6000 }
  );
  return res.data;
}
