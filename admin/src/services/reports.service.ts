import { apiRequest, adminPath } from '../api/client';

export const reportsService = {
  get: (report: string) => apiRequest<Record<string, unknown>>(adminPath(`reports/${encodeURIComponent(report)}/`)),
};
