import type { NavItem } from '../types';
export const navigation: NavItem[] = [
 {key:'dashboard',label:'Overview',group:'Workspace',icon:'LayoutDashboard'},
 {key:'users',label:'User management',group:'Platform',icon:'Users'},
 {key:'admins',label:'Administrators',group:'Platform',icon:'ShieldCheck'},
 {key:'roles',label:'Roles',group:'Platform',icon:'KeyRound'},
 {key:'permissions',label:'Permissions',group:'Platform',icon:'LockKeyhole'},
 {key:'ai',label:'AI operations',group:'Trading intelligence',icon:'BrainCircuit'},
 {key:'signals',label:'Trading signals',group:'Trading intelligence',icon:'Activity'},
 {key:'strategies',label:'Strategies',group:'Trading intelligence',icon:'Workflow'},
 {key:'markets',label:'Markets & instruments',group:'Trading intelligence',icon:'CandlestickChart'},
 {key:'risk',label:'Risk controls',group:'Trading intelligence',icon:'ShieldAlert'},
 {key:'subscriptions',label:'Subscriptions',group:'Revenue',icon:'CreditCard'},
 {key:'payments',label:'Payments',group:'Revenue',icon:'Wallet'},
 {key:'referrals',label:'Referrals',group:'Revenue',icon:'Share2'},
 {key:'notifications',label:'Notifications',group:'Engagement',icon:'Bell'},
 {key:'support',label:'Support desk',group:'Engagement',icon:'LifeBuoy'},
 {key:'compliance',label:'Compliance',group:'Governance',icon:'ClipboardCheck'},
 {key:'reports',label:'Reports',group:'Governance',icon:'ChartNoAxesCombined'},
 {key:'audit',label:'Audit trail',group:'Governance',icon:'ScrollText'},
 {key:'system',label:'System health',group:'System',icon:'Server'},
 {key:'settings',label:'Settings & API',group:'System',icon:'Settings'}
];
