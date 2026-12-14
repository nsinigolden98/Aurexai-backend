export type AdminRole = 'Super Admin' | 'Operations Admin' | 'Support Admin' | 'Analyst' | 'Read Only';
export type AdminUser = { id: string; name: string; email: string; role: AdminRole; status: 'Active' | 'Invited' | 'Suspended'; lastLogin: string };
export type AdminSessionUser = {
  id: string;
  name: string;
  surname: string;
  email: string;
  referral_code: string | null;
  is_staff: boolean;
  is_admin: boolean;
  is_email_verified: boolean;
};
export type AdminLoginResult = {
  message: string;
  email: string;
  otp_required: boolean;
  user: AdminSessionUser | null;
};
export type RecordItem = { id: string; [key: string]: string | number | boolean };
export type ToastMessage = { id: number; message: string; tone: 'success' | 'error' | 'info' };
export type PageKey = 'dashboard'|'users'|'user-details'|'user-security'|'user-activity'|'admins'|'roles'|'permissions'|'ai'|'signals'|'strategies'|'markets'|'risk'|'subscriptions'|'payments'|'referrals'|'notifications'|'support'|'compliance'|'reports'|'audit'|'system'|'settings';
export type NavItem = { key: PageKey; label: string; group: string; icon: string };
