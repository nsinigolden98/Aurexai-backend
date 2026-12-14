import { adminApi } from '../api/admin.api';

export const usersService = {
  list: adminApi.users,
  update: (id: string, patch: Record<string, unknown>) => adminApi.updateUser(id, patch),
};
