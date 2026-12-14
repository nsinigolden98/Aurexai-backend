import { apiRequest, authPath } from './client';
import type {
  AdminLoginResult,
  AdminSessionUser,
} from '../types';

export type LoginPayload = { email: string; password: string };
export type MessageResponse = { message: string };

export const authApi = {
  me: () => apiRequest<AdminSessionUser>(authPath('me/')),
  login: (payload: LoginPayload) =>
    apiRequest<AdminLoginResult>(authPath('admin/login/'), {
      method: 'POST',
      body: JSON.stringify(payload),
    }),
  confirmOtp: (email: string, code: string) =>
    apiRequest<{ message: string; user: AdminSessionUser }>(authPath('admin/confirm-otp/'), {
      method: 'POST',
      body: JSON.stringify({ email, code }),
    }),
  resendOtp: (email: string) =>
    apiRequest<MessageResponse>(authPath('admin/resend-otp/'), {
      method: 'POST',
      body: JSON.stringify({ email }),
    }),
  forgotPassword: (email: string) =>
    apiRequest<MessageResponse>(authPath('forgot-password/'), {
      method: 'POST',
      body: JSON.stringify({ email }),
    }),
  logout: () => apiRequest<MessageResponse>(authPath('logout/'), { method: 'POST' }),
};
