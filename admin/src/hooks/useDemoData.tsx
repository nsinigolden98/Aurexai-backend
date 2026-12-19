import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import { apiRequest, adminPath } from '../api/client';
import { useAdminAuth } from '../context/AdminAuthContext';
import type { RecordItem } from '../types';

type DatasetConfig = { path: string; listKey?: string };

const DATASETS: Record<string, DatasetConfig> = {
  ai: { path: adminPath('ai/usage/') },
  users: { path: adminPath('users/'), listKey: 'users' },
  admins: { path: adminPath('admins/') },
  roles: { path: adminPath('roles/') },
  permissions: { path: adminPath('permissions/') },
  signals: { path: adminPath('signals/') },
  strategies: { path: adminPath('strategies/') },
  markets: { path: adminPath('markets/') },
  risk: { path: adminPath('risk-controls/') },
  subscriptions: { path: adminPath('subscriptions/') },
  payments: { path: adminPath('payments/') },
  referrals: { path: adminPath('referrals/') },
  notifications: { path: '/api/v1/notifications/', listKey: 'notifications' },
  support: { path: adminPath('support/'), listKey: 'tickets' },
  compliance: { path: adminPath('compliance/') },
  audit: { path: adminPath('audit/') },
};

function normalize(response: unknown, config: DatasetConfig): RecordItem[] {
  const raw = config.listKey
    ? (response as Record<string, unknown> | null)?.[config.listKey]
    : response;
  if (!Array.isArray(raw)) return [];
  return raw.map((row) => {
    const item = (row ?? {}) as Record<string, unknown>;
    return { ...item, id: String(item.id ?? '') } as RecordItem;
  });
}

type DataContextValue = {
  datasets: Record<string, RecordItem[]>;
  get: (key: string) => RecordItem[];
  add: (key: string, item: RecordItem) => Promise<void>;
  update: (key: string, id: string, patch: Partial<RecordItem>) => Promise<void>;
  remove: (key: string, id: string) => Promise<void>;
  toast: (message: string, tone?: 'success' | 'error' | 'info') => void;
  toasts: { id: number; message: string; tone: 'success' | 'error' | 'info' }[];
  dismiss: (id: number) => void;
};

const DataContext = createContext<DataContextValue | null>(null);

export function DemoDataProvider({ children }: { children: ReactNode }) {
  const { admin, mfaPending } = useAdminAuth();
  const [datasets, setDatasets] = useState<Record<string, RecordItem[]>>({});
  const [toasts, setToasts] = useState<DataContextValue['toasts']>([]);

  const toast = (message: string, tone: 'success' | 'error' | 'info' = 'success') => {
    const id = Date.now() + Math.random();
    setToasts((current) => [...current, { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((current) => current.filter((item) => item.id !== id));
    }, 3200);
  };

  useEffect(() => {
    if (!admin || mfaPending || admin.id === 'pending') return;
    let cancelled = false;
    Promise.all(
      Object.entries(DATASETS).map(async ([key, config]) => {
        try {
          const response = await apiRequest<unknown>(config.path);
          return [key, normalize(response, config)] as const;
        } catch {
          return [key, [] as RecordItem[]] as const;
        }
      }),
    ).then((entries) => {
      if (!cancelled) setDatasets(Object.fromEntries(entries));
    });
    return () => {
      cancelled = true;
    };
  }, [admin?.id, mfaPending]);

  const setRows = (key: string, rows: RecordItem[]) => {
    setDatasets((current) => ({ ...current, [key]: rows }));
  };

  const value = useMemo<DataContextValue>(
    () => ({
      datasets,
      toasts,
      get: (key) => datasets[key] ?? [],
      add: async (key, item) => {
        const config = DATASETS[key];
        if (!config || key === 'users' || key === 'notifications' || key === 'support') {
          toast('Creating this record is not available from this view.', 'info');
          return;
        }
        try {
          const created = await apiRequest<RecordItem>(config.path, {
            method: 'POST',
            body: JSON.stringify(item),
          });
          setRows(key, [created, ...(datasets[key] ?? [])]);
          toast('Record created.');
        } catch (err) {
          toast(err instanceof Error ? err.message : 'Create failed', 'error');
        }
      },
      update: async (key, id, patch) => {
        const config = DATASETS[key];
        if (!config) return;
        try {
          const endpoint = key === 'support'
            ? adminPath(`support/${id}/`)
            : key === 'notifications'
              ? `/api/v1/notifications/${id}/`
              : `${config.path.replace(/\/$/, '')}/${id}/`;
          const updated = await apiRequest<RecordItem>(endpoint, {
            method: 'PATCH',
            body: JSON.stringify(patch),
          });
          setRows(key, (datasets[key] ?? []).map((row) => (row.id === id ? updated : row)));
          toast('Record updated.');
        } catch (err) {
          toast(err instanceof Error ? err.message : 'Update failed', 'error');
        }
      },
      remove: async (key, id) => {
        const config = DATASETS[key];
        if (!config) return;
        try {
          await apiRequest<void>(`${config.path.replace(/\/$/, '')}/${id}/`, { method: 'DELETE' });
          setRows(key, (datasets[key] ?? []).filter((row) => row.id !== id));
          toast('Record deleted.', 'info');
        } catch (err) {
          toast(err instanceof Error ? err.message : 'Delete failed', 'error');
        }
      },
      toast,
      dismiss: (id) => setToasts((current) => current.filter((item) => item.id !== id)),
    }),
    [datasets, toasts],
  );

  return <DataContext.Provider value={value}>{children}</DataContext.Provider>;
}

export function useDemoData() {
  const ctx = useContext(DataContext);
  if (!ctx) throw new Error('useDemoData must be used inside DemoDataProvider');
  return ctx;
}
