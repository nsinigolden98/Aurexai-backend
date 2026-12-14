import { apiRequest, adminPath } from '../api/client';

export const aiService = {
  usage: () => apiRequest<Record<string, unknown>[]>(adminPath('ai/usage/')),
  configuration: () => apiRequest<Record<string, unknown>[]>(adminPath('ai/config/')),
};
