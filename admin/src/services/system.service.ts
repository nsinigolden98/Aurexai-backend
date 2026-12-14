import { adminApi } from '../api/admin.api';

export const systemService = {
  health: adminApi.health,
};
