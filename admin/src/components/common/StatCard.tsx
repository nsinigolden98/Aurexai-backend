import type {LucideIcon} from 'lucide-react';
export function StatCard({label,value,change,icon:Icon,tone='blue'}:{label:string;value:string;change:string;icon:LucideIcon;tone?:string}){return <article className="stat-card"><div className="stat-top"><span>{label}</span><i className={`stat-icon ${tone}`}><Icon size={17}/></i></div><strong>{value}</strong><small>{change}</small></article>}
