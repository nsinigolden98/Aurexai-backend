const base = (import.meta.env.VITE_API_BASE as string | undefined)?.replace(/\/$/, '') ?? '';
const prefix = (import.meta.env.VITE_ADMIN_API_PREFIX as string | undefined) ?? '/api/v1/admin';
export const apiConfig = { baseUrl: base, adminPrefix: prefix, demoMode: !base };
export async function apiRequest<T>(path: string, init: RequestInit = {}): Promise<T> { if (!base) throw new Error('API is not configured. This admin portal is currently in demo mode.'); const response = await fetch(`${base}${path.startsWith('/') ? path : `/${path}`}`, { ...init, credentials:'include', headers:{'Content-Type':'application/json', ...(init.headers ?? {})} }); if (!response.ok) throw new Error(`Request failed (${response.status})`); return response.json() as Promise<T>; }
export const adminPath = (path: string) => `${prefix}/${path.replace(/^\//,'')}`;
