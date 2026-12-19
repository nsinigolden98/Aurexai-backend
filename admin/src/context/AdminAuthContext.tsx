import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { adminApi } from '../api/admin.api';
import { apiRequest, adminPath, setUnauthorizedHandler } from '../api/client';
import { authApi } from '../api/auth.api';
import type { AdminRole, AdminSessionUser, AdminUser } from '../types';

type AuthResult = { ok: boolean; message: string };

type AuthContextValue = {
  admin: AdminUser | null;
  mfaPending: boolean;
  admins: AdminUser[];
  login: (email: string, password: string) => Promise<AuthResult>;
  register: (name: string, email: string, password: string) => Promise<AuthResult>;
  logout: () => Promise<void>;
  completeMfa: (code: string) => Promise<AuthResult>;
  resendOtp: () => Promise<AuthResult>;
  addAdmin: (admin: AdminUser) => Promise<void>;
  updateAdmin: (id: string, patch: Partial<AdminUser>) => Promise<void>;
  toSessionUser: (admin: AdminUser) => AdminSessionUser;
};

const AuthContext = createContext<AuthContextValue | null>(null);

function roleFor(user: AdminSessionUser): AdminRole {
  if (user.is_admin) return 'Super Admin';
  if (user.is_staff) return 'Operations Admin';
  return 'Read Only';
}

function fromSession(user: AdminSessionUser): AdminUser {
  return {
    id: user.id,
    name: `${user.name} ${user.surname}`.trim(),
    email: user.email,
    role: roleFor(user),
    status: 'Active',
    lastLogin: 'Just now',
  };
}

export function AdminAuthProvider({ children }: { children: ReactNode }) {
  const [admin, setAdmin] = useState<AdminUser | null>(null);
  const [sessionUser, setSessionUser] = useState<AdminSessionUser | null>(null);
  const [mfaPending, setMfaPending] = useState(false);
  const [pendingEmail, setPendingEmail] = useState('');
  const [admins, setAdmins] = useState<AdminUser[]>([]);
  const pendingRef = useRef(false);

  useEffect(() => {
    pendingRef.current = mfaPending;
  }, [mfaPending]);

  useEffect(() => {
    setUnauthorizedHandler(() => {
      if (pendingRef.current) return;
      setAdmin(null);
      setSessionUser(null);
      setMfaPending(false);
      setPendingEmail('');
    });
    authApi
      .me()
      .then((user) => {
        setSessionUser(user);
        setAdmin(fromSession(user));
      })
      .catch(() => {
        setAdmin(null);
        setSessionUser(null);
      });
    return () => setUnauthorizedHandler(null);
  }, []);

  useEffect(() => {
    if (!admin || mfaPending) return;
    apiRequest<Record<string, unknown>[]>(adminPath('admins/'))
      .then((rows) =>
        setAdmins(
          rows.map((row) => ({
            id: String(row.id ?? ''),
            name: String(row.name ?? ''),
            email: String(row.email ?? ''),
            role: (row.role as AdminRole) ?? 'Read Only',
            status: (row.status as AdminUser['status']) ?? 'Active',
            lastLogin: String(row.lastLogin ?? 'Never'),
          })),
        ),
      )
      .catch(() => setAdmins([]));
  }, [admin, mfaPending]);

  const applySession = (user: AdminSessionUser) => {
    setSessionUser(user);
    setAdmin(fromSession(user));
    setMfaPending(false);
    setPendingEmail('');
  };

  const value = useMemo<AuthContextValue>(
    () => ({
      admin,
      mfaPending,
      admins,
      login: async (email, password) => {
        try {
          const res = await authApi.login({ email, password });
          if (res.otp_required) {
            setPendingEmail(res.email);
            setAdmin({
              id: 'pending',
              name: email,
              email,
              role: 'Read Only',
              status: 'Active',
              lastLogin: 'Pending verification',
            });
            setMfaPending(true);
            return { ok: true, message: res.message };
          }
          if (res.user) applySession(res.user);
          return { ok: true, message: res.message };
        } catch (err) {
          return { ok: false, message: err instanceof Error ? err.message : 'Login failed' };
        }
      },
      register: async (name, email, password) => {
        if (name.trim().length < 2 || !email.includes('@') || password.length < 8) {
          return { ok: false, message: 'Enter a name, valid email and password of at least 8 characters.' };
        }
        try {
          await adminApi.createAdmin({ name, email, role: 'Read Only', status: 'Active' });
          return { ok: true, message: 'Administrator invited. Sign in to continue.' };
        } catch (err) {
          return { ok: false, message: err instanceof Error ? err.message : 'Registration failed' };
        }
      },
      logout: async () => {
        try {
          await authApi.logout();
        } catch {
          // ignore logout errors; clear local state regardless
        }
        setAdmin(null);
        setSessionUser(null);
        setMfaPending(false);
        setPendingEmail('');
      },
      completeMfa: async (code) => {
        try {
          const res = await authApi.confirmOtp(pendingEmail, code);
          applySession(res.user);
          return { ok: true, message: res.message };
        } catch (err) {
          return { ok: false, message: err instanceof Error ? err.message : 'Verification failed' };
        }
      },
      resendOtp: async () => {
        try {
          const res = await authApi.resendOtp(pendingEmail);
          return { ok: true, message: res.message };
        } catch (err) {
          return { ok: false, message: err instanceof Error ? err.message : 'Resend failed' };
        }
      },
      addAdmin: async (item) => {
        try {
          const created = await apiRequest<Record<string, unknown>>(adminPath('admins/'), {
            method: 'POST',
            body: JSON.stringify(item),
          });
          setAdmins((current) => [...current, { ...item, id: String(created.id ?? item.id) }]);
        } catch {
          // ignore; toast handled by page
        }
      },
      updateAdmin: async (id, patch) => {
        try {
          const updated = await apiRequest<Record<string, unknown>>(adminPath(`admins/${id}/`), {
            method: 'PATCH',
            body: JSON.stringify(patch),
          });
          setAdmins((current) =>
            current.map((item) =>
              item.id === id ? { ...item, ...updated, id } as AdminUser : item,
            ),
          );
        } catch {
          // ignore; toast handled by page
        }
      },
      toSessionUser: (item) =>
        sessionUser ?? {
          id: item.id,
          name: item.name,
          surname: '',
          email: item.email,
          referral_code: null,
          is_staff: item.role !== 'Read Only',
          is_admin: item.role === 'Super Admin',
          is_email_verified: true,
        },
    }),
    [admin, mfaPending, admins, pendingEmail, sessionUser],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAdminAuth() {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAdminAuth must be used inside AdminAuthProvider');
  return ctx;
}
