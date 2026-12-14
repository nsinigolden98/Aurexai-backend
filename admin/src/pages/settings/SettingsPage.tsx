import { useState } from 'react';
import { useAdminAuth } from '../../context/AdminAuthContext';
import { useDemoData } from '../../hooks/useDemoData';
import { ShieldCheck, Server, RotateCcw } from 'lucide-react';

export function SettingsPage() {
  const { admin } = useAdminAuth();
  const { toast } = useDemoData();
  const [maintenance, setMaintenance] = useState(false);
  const [broadcast, setBroadcast] = useState(true);

  return (
    <>
      <div className="page-heading">
        <div>
          <span className="kicker">SYSTEM / CONFIGURATION</span>
          <h1>Settings & API connection</h1>
          <p>Review the connected backend and local console controls.</p>
        </div>
        <span className="demo-chip">● SAME-ORIGIN BACKEND</span>
      </div>
      <div className="settings-columns">
        <section className="panel">
          <div className="panel-heading">
            <div>
              <h2>API connection</h2>
              <p>This console is served by the backend, so no API host is configured in the browser.</p>
            </div>
            <Server size={17} />
          </div>
          <div className="endpoint-preview">
            <small>ADMIN API PREFIX</small>
            <code>/api/v1/admin/</code>
          </div>
          <div className="endpoint-preview">
            <small>AUTH API PREFIX</small>
            <code>/api/v1/auth/</code>
          </div>
          <div className="note-box">
            <ShieldCheck size={15} />
            Cookie sessions and CSRF protection are handled automatically on every request.
          </div>
        </section>
        <section className="panel">
          <h2>Local controls</h2>
          <p className="muted">These toggles are visual previews only and are not sent to the backend.</p>
          <div className="setting-row">
            <div>
              <b>Maintenance mode</b>
              <span>Preview a maintenance state.</span>
            </div>
            <button
              className={`toggle ${maintenance ? 'on' : ''}`}
              onClick={() => {
                setMaintenance((v) => !v);
                toast('Maintenance preview changed.', 'info');
              }}
            >
              <i />
            </button>
          </div>
          <div className="setting-row">
            <div>
              <b>Broadcast notifications</b>
              <span>Preview the announcement composer state.</span>
            </div>
            <button className={`toggle ${broadcast ? 'on' : ''}`} onClick={() => setBroadcast((v) => !v)}>
              <i />
            </button>
          </div>
          <div className="setting-row">
            <div>
              <b>Signed in administrator</b>
              <span>{admin?.email}</span>
            </div>
            <b>{admin?.role}</b>
          </div>
          <div className="note-box">
            <RotateCcw size={15} />
            Admin sessions expire after one hour. Sign in again when the session ends.
          </div>
        </section>
      </div>
    </>
  );
}
