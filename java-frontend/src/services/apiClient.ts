export const API_BASE_URL =
  import.meta.env.VITE_API_BASE_URL?.replace(/\/$/, '') || '/api';

export class ApiRequestError extends Error {
  endpoint: string;
  method: string;
  status?: number;
  isNetworkError: boolean;

  constructor(params: {
    message: string;
    endpoint: string;
    method: string;
    status?: number;
    isNetworkError?: boolean;
  }) {
    super(params.message);
    this.name = 'ApiRequestError';
    this.endpoint = params.endpoint;
    this.method = params.method;
    this.status = params.status;
    this.isNetworkError = Boolean(params.isNetworkError);
  }
}

export async function apiRequest<T>(
  path: string,
  options: RequestInit & { timeoutMs?: number } = {}
): Promise<T> {
  const { timeoutMs = 8000, ...fetchOptions } = options;
  const endpoint = `${API_BASE_URL}${path.startsWith('/') ? path : `/${path}`}`;
  const method = (fetchOptions.method || 'GET').toUpperCase();

  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), timeoutMs);

  try {
    const headers = new Headers(fetchOptions.headers);
    if (!(fetchOptions.body instanceof FormData) && !headers.has('Content-Type')) {
      headers.set('Content-Type', 'application/json');
    }

    const token = window.localStorage.getItem('ayurveda_auth_token');
    if (token && !headers.has('Authorization')) {
      headers.set('Authorization', `Bearer ${token}`);
    }

    const response = await fetch(endpoint, {
      ...fetchOptions,
      headers,
      signal: controller.signal,
    });

    const contentType = response.headers.get('content-type') || '';
    const isJson = contentType.includes('application/json');

    if (!response.ok) {
      let message = `Backend returned HTTP ${response.status} for ${method} ${endpoint}`;
      if (isJson) {
        try {
          const errPayload = (await response.json()) as { message?: string; error?: string };
          if (errPayload.message || errPayload.error) {
            message = errPayload.message || errPayload.error || message;
          }
        } catch {
          // Ignore invalid JSON error payload
        }
      }
      throw new ApiRequestError({
        message,
        endpoint,
        method,
        status: response.status,
      });
    }

    if (!isJson) {
      throw new ApiRequestError({
        message: `Expected JSON from ${method} ${endpoint}, but received ${contentType || 'non-JSON response'}. Verify Java backend proxy at ${API_BASE_URL}.`,
        endpoint,
        method,
        status: response.status,
      });
    }

    return (await response.json()) as T;
  } catch (err) {
    if (err instanceof ApiRequestError) {
      throw err;
    }
    const isAbort = err instanceof DOMException && err.name === 'AbortError';
    throw new ApiRequestError({
      message: isAbort
        ? `Request timed out calling ${method} ${endpoint}.`
        : `Backend endpoint ${method} ${endpoint} is currently unavailable (Java backend not reachable).`,
      endpoint,
      method,
      isNetworkError: true,
    });
  } finally {
    window.clearTimeout(timer);
  }
}
