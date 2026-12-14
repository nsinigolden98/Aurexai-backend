import { apiRequest, adminPath } from '../api/client';
import type { RecordItem } from '../types';

export const signalsService = {
  list: () => apiRequest<RecordItem[]>(adminPath('signals/')),
  publish: (id: string) =>
    apiRequest<RecordItem>(adminPath(`signals/${id}/publish/`), { method: 'POST' }),
};
