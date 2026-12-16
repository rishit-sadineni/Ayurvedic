import axios from 'axios';

const baseURL = import.meta.env.VITE_API_BASE_URL || '/api';

export const apiClient = axios.create({
  baseURL,
  timeout: 15000,
});

export async function fetchHealth() {
  const { data } = await apiClient.get('/health');
  return data;
}

export async function fetchPlants(params = {}) {
  const { data } = await apiClient.get('/plants', { params });
  return data;
}

export async function fetchPlantDetail(id) {
  const { data } = await apiClient.get(`/plants/${encodeURIComponent(id)}`);
  return data;
}

export async function fetchConditions() {
  const { data } = await apiClient.get('/conditions');
  return data;
}

export async function fetchSources() {
  const { data } = await apiClient.get('/sources');
  return data;
}

export async function fetchAgents() {
  const { data } = await apiClient.get('/agents');
  return data;
}

export async function fetchHistory() {
  const { data } = await apiClient.get('/history');
  return data;
}

export async function analyzePlant(file) {
  const formData = new FormData();
  formData.append('leafImage', file);
  const { data } = await apiClient.post('/analyze/plant', formData, {
    headers: { 'Content-Type': 'multipart/form-data' },
  });
  return data;
}

export async function analyzeSymptoms({ symptomText, language = 'auto' }) {
  const { data } = await apiClient.post('/analyze/symptoms', { symptomText, language });
  return data;
}

export async function analyzeSkin(file) {
  const formData = new FormData();
  formData.append('skinImage', file);
  const { data } = await apiClient.post('/analyze/skin', formData, {
    headers: { 'Content-Type': 'multipart/form-data' },
  });
  return data;
}

export async function analyzeMultimodal({ leafImage, skinImage, symptomText, language = 'auto' }) {
  const formData = new FormData();
  if (leafImage) formData.append('leafImage', leafImage);
  if (skinImage) formData.append('skinImage', skinImage);
  if (symptomText?.trim()) formData.append('symptomText', symptomText.trim());
  formData.append('language', language);
  const { data } = await apiClient.post('/analyze/multimodal', formData, {
    headers: { 'Content-Type': 'multipart/form-data' },
  });
  return data;
}

export async function getRecommendations(payload) {
  const { data } = await apiClient.post('/recommendations', payload);
  return data;
}
