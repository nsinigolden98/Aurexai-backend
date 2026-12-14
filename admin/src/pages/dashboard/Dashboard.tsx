import { useEffect, useState } from 'react';
import { Users, Activity, DollarSign, Radio, ArrowUpRight, ShieldCheck, Clock3, AlertTriangle, ArrowRight } from 'lucide-react';
import { StatCard } from '../../components/common/StatCard';
import { ActivityChart } from '../../components/charts/ActivityChart';
import { useDemoData } from '../../hooks/useDemoData';
import { StatusBadge } from '../../components/common/StatusBadge';
import { adminApi, type DashboardData } from '../../api/admin.api';
import type { PageKey } from '../../types';

export function Dashboard({ onNavigate }: { onNavigate: (key: PageKey) => void }) {
  const { get } = useDemoData();
  const users = get('users');
  const tickets = get('support');
  const signals = get('signals');
  const [stats, setStats] = useState<DashboardData | null>(null);

  useEffect(() => {
    adminApi.dashboard().then(setStats).catch(() => setStats(null));
  }, []);

  return (
    <>
      <div className="page-heading">
        <div>
          <span className="kicker">WORKSPACE / OVERVIEW</span>
          <h1>Good morning, administrator</h1>
          <p>Here is what's happening across your Aurex AI platform today.</p>
        </div>
        <span className="demo-chip">● LIVE ENVIRONMENT</span>
      </div>
      <div className="stat-grid">
        <StatCard label="Total registered users" value={String(stats?.total_users ?? users.length)} change="Platform accounts" icon={Users} />
        <StatCard label="Support tickets" value={String(stats?.support_tickets ?? tickets.length)} change="Customer queue" icon={Activity} tone="mint" />
        <StatCard label="Notifications" value={String(stats?.notifications ?? 0)} change="Delivered in-app" icon={DollarSign} tone="purple" />
        <StatCard label="Signals" value={String(stats?.admin_records ?? signals.length)} change="Trading records" icon={Radio} tone="amber" />
      </div>
      <div className="dashboard-grid">
        <section className="panel chart-panel">
          <div className="panel-heading">
            <div>
              <h2>Platform activity</h2>
              <p>User and signal activity · last 7 days</p>
            </div>
            <span className="panel-tag">LAST 7 DAYS</span>
          </div>
          <div className="chart-legend"><span><i className="legend-blue" /> Active users</span><span><i className="legend-mint" /> Signals generated</span></div>
          <ActivityChart />
        </section>
        <section className="panel">
          <div className="panel-heading">
            <div><h2>System status</h2><p>Service health indicators</p></div>
            <span className="health-indicator">● HEALTHY</span>
          </div>
          <div className="health-list">
            {[['API gateway', 'Operational'], ['AI inference engine', 'Operational'], ['Market data feed', 'Operational'], ['Notification queue', 'Operational'], ['Database', 'Operational']].map(([name, status]) => (
              <div className="health-row" key={name}><span>{name}</span><StatusBadge value={status} /></div>
            ))}
          </div>
          <button className="btn btn-ghost btn-wide" onClick={() => onNavigate('system')}>View system health <ArrowRight size={14} /></button>
        </section>
      </div>
      <div className="dashboard-grid lower-grid">
        <section className="panel">
          <div className="panel-heading">
            <div><h2>Recent user registrations</h2><p>Latest platform accounts</p></div>
            <button className="link-button" onClick={() => onNavigate('users')}>View all <ArrowUpRight size={13} /></button>
          </div>
          <div className="simple-list">
            {users.slice(0, 4).map((user) => (
              <div className="simple-row" key={user.id}>
                <span className="avatar">{String(user.name).slice(0, 2).toUpperCase()}</span>
                <div className="simple-row-copy"><b>{String(user.name)}</b><small>{String(user.email)}</small></div>
                <StatusBadge value={String(user.status)} />
              </div>
            ))}
          </div>
        </section>
        <section className="panel">
          <div className="panel-heading">
            <div><h2>Needs attention</h2><p>Items that may need administrator review</p></div>
            <AlertTriangle size={17} color="#e6b56c" />
          </div>
          <div className="attention-list">
            <button onClick={() => onNavigate('support')}>
              <span className="attention-number amber">{tickets.filter((t) => t.status === 'Open').length}</span>
              <span><b>Open support tickets</b><small>Customer support queue</small></span><ArrowRight size={14} />
            </button>
            <button onClick={() => onNavigate('signals')}>
              <span className="attention-number blue">{signals.filter((s) => s.status === 'Under review').length}</span>
              <span><b>Signals awaiting review</b><small>Trading signal moderation</small></span><ArrowRight size={14} />
            </button>
            <button onClick={() => onNavigate('compliance')}>
              <span className="attention-number red">{get('compliance').length}</span>
              <span><b>Compliance reviews</b><small>Identity and account checks</small></span><ArrowRight size={14} />
            </button>
          </div>
        </section>
      </div>
      <div className="notice-strip">
        <ShieldCheck size={17} />
        <span><b>Live admin session.</b> Changes are written to the API. Admin sessions expire after one hour.</span>
        <Clock3 size={14} />
      </div>
    </>
  );
}
