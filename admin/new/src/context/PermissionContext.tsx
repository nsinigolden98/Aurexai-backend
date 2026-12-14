import { createContext,useContext,useMemo,type ReactNode } from 'react';
import { useAdminAuth } from './AdminAuthContext';
type PermissionValue={can:(area:string,action?:string)=>boolean;permissions:string[]};
const PermissionContext=createContext<PermissionValue|null>(null);
export function PermissionProvider({children}:{children:ReactNode}){const {admin}=useAdminAuth();const permissions=useMemo(()=>admin?.role==='Super Admin'?['*']:admin?.role==='Read Only'?['dashboard:read','users:read','reports:read','audit:read','system:read']:admin?.role==='Support Admin'?['dashboard:read','users:read','support:*','notifications:read']:['dashboard:read','users:*','signals:*','strategies:*','markets:read','risk:read','reports:read'],[admin]);const value=useMemo(()=>({permissions,can:(area:string,action='read')=>permissions.includes('*')||permissions.includes(`${area}:*`)||permissions.includes(`${area}:${action}`)}),[permissions]);return <PermissionContext.Provider value={value}>{children}</PermissionContext.Provider>}
export function usePermissions(){const ctx=useContext(PermissionContext);if(!ctx)throw new Error('usePermissions must be used inside PermissionProvider');return ctx}
