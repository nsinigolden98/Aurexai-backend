import { apiRequest, adminPath } from '../api/client';
import type { RecordItem } from '../types';

export const supportService = {
  tickets: async () => {
    const data = await apiRequest<{ tickets: RecordItem[] }>(adminPath('support/'));
    return data.tickets;
  },
  update: (id: string, body: Record<string, unknown>) =>
    apiRequest<RecordItem>(adminPath(`support/${id}/`), {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
};
