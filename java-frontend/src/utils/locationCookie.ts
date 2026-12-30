/**
 * Legal opt-in cookie helper for user location (GDPR / ePrivacy / India DPDP compliant).
 *
 * Rules enforced:
 * - Never reads browser geolocation or stores location in a cookie before explicit consent.
 * - Stores only a minimal city/area string in a first-party cookie (`SameSite=Lax`).
 * - Allows one-click withdrawal, immediately deleting the stored location cookie.
 */

export const CONSENT_COOKIE_NAME = 'aushiq_loc_consent';
export const LOCATION_COOKIE_NAME = 'aushiq_user_location';
const CONSENT_MAX_AGE_SECS = 60 * 60 * 24 * 180; // 180 days
const LOCATION_MAX_AGE_SECS = 60 * 60 * 24 * 30; // 30 days

export type LocationConsentState = 'granted' | 'denied' | 'unset';

function readCookie(name: string): string | null {
  if (typeof document === 'undefined') return null;
  const prefix = `${encodeURIComponent(name)}=`;
  const parts = document.cookie.split(';');
  for (const part of parts) {
    const trimmed = part.trim();
    if (trimmed.startsWith(prefix)) {
      try {
        return decodeURIComponent(trimmed.slice(prefix.length));
      } catch {
        return trimmed.slice(prefix.length);
      }
    }
  }
  return null;
}

function writeCookie(name: string, value: string, maxAgeSecs: number): void {
  if (typeof document === 'undefined') return;
  const secureFlag =
    typeof window !== 'undefined' && window.location.protocol === 'https:'
      ? '; Secure'
      : '';
  document.cookie = `${encodeURIComponent(name)}=${encodeURIComponent(value)}; Path=/; Max-Age=${maxAgeSecs}; SameSite=Lax${secureFlag}`;
}

function deleteCookie(name: string): void {
  if (typeof document === 'undefined') return;
  document.cookie = `${encodeURIComponent(name)}=; Path=/; Max-Age=0; SameSite=Lax`;
}

export function getLocationConsent(): LocationConsentState {
  const val = readCookie(CONSENT_COOKIE_NAME);
  if (val === 'granted' || val === 'denied') return val;
  return 'unset';
}

export function setLocationConsent(choice: 'granted' | 'denied'): void {
  writeCookie(CONSENT_COOKIE_NAME, choice, CONSENT_MAX_AGE_SECS);
  if (choice === 'denied') {
    deleteCookie(LOCATION_COOKIE_NAME);
  }
}

export function getLocationCookie(): string {
  if (getLocationConsent() !== 'granted') return '';
  return readCookie(LOCATION_COOKIE_NAME) || '';
}

export function setLocationCookie(location: string): void {
  if (getLocationConsent() !== 'granted') return;
  const trimmed = location.trim();
  if (!trimmed) {
    deleteCookie(LOCATION_COOKIE_NAME);
    return;
  }
  writeCookie(LOCATION_COOKIE_NAME, trimmed, LOCATION_MAX_AGE_SECS);
}

export function withdrawLocationConsent(): void {
  deleteCookie(LOCATION_COOKIE_NAME);
  writeCookie(CONSENT_COOKIE_NAME, 'denied', CONSENT_MAX_AGE_SECS);
}

/**
 * Only invoke after explicit user consent. Uses browser geolocation + OpenStreetMap Nominatim
 * reverse geocoding to obtain a human-readable city/area name.
 */
export async function detectCityFromBrowserGeolocation(): Promise<string | null> {
  if (typeof navigator === 'undefined' || !navigator.geolocation) return null;

  const coords = await new Promise<GeolocationCoordinates | null>((resolve) => {
    navigator.geolocation.getCurrentPosition(
      (pos) => resolve(pos.coords),
      () => resolve(null),
      { enableHighAccuracy: false, timeout: 7000, maximumAge: 600000 }
    );
  });

  if (!coords) return null;
  try {
    const resp = await fetch(
      `https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat=${coords.latitude}&lon=${coords.longitude}`
    );
    if (!resp.ok) return null;
    const data = (await resp.json()) as {
      address?: {
        city?: string;
        town?: string;
        village?: string;
        county?: string;
        state_district?: string;
      };
    };
    const addr = data.address;
    return (
      addr?.city ||
      addr?.town ||
      addr?.village ||
      addr?.state_district ||
      addr?.county ||
      null
    );
  } catch {
    return null;
  }
}
