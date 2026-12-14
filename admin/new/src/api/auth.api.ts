import { adminPath, apiRequest } from './client';
export type LoginPayload = { email: string; password: string };
export const authApi = { me: () => apiRequest<{id:string;name:string;email:string;role:string}>(adminPath('auth/me/')), login: (payload: LoginPayload) => apiRequest<{mfaRequired?:boolean}>(adminPath('auth/login/'),{method:'POST',body:JSON.stringify(payload)}), logout: () => apiRequest<void>(adminPath('auth/logout/'),{method:'POST'}) };
