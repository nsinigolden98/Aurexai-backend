import { apiRequest, adminPath } from './client';

export type DashboardData = {
  total_users: number;
  support_tickets: number;
  notifications: number;
  price_alerts: number;
  admin_records: number;
  generated_at: string;
};

export type AdminUserRecord = {
  id: string;
  name: string;
  surname?: string;
  email: string;
  referral_code?: string | null;
  is_staff: boolean;
  is_admin: boolean;
  is_email_verified: boolean;
};

export const adminApi = {
  dashboard: () => apiRequest<DashboardData>(adminPath('dashboard/')),
  health: () => apiRequest<Record<string, unknown>>(adminPath('system/health/')),
  users: async (): Promise<AdminUserRecord[]> => {
    const data = await apiRequest<{ users: AdminUserRecord[] }>(adminPath('users/'));
    return data.users;
  },
  updateUser: (id: string, body: Record<string, unknown>) =>
    apiRequest<AdminUserRecord>(adminPath(`users/${id}/`), {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  createAdmin: (body: Record<string, unknown>) =>
    apiRequest<Record<string, unknown>>(adminPath('admins/'), {
      method: 'POST',
      body: JSON.stringify(body),
    }),
};
