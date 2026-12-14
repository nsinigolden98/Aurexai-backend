import { useState } from 'react';
import { useAdminAuth } from '../../context/AdminAuthContext';

export function AdminRegister({ onBack }: { onBack: () => void }) {
  const { register } = useAdminAuth();
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [message, setMessage] = useState('');
  const [ok, setOk] = useState(false);
  const [loading, setLoading] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setLoading(true);
    try {
      const result = await register(name, email, password);
      setMessage(result.message);
      setOk(result.ok);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="auth-card">
      <div className="auth-mark">A</div>
      <span className="kicker">STAFF ONBOARDING</span>
      <h1>Invite an administrator</h1>
      <p>New administrators receive the Read Only role by default.</p>
      <form className="auth-form" onSubmit={submit}>
        <label>Full name<input className="plain-input" value={name} onChange={(e) => setName(e.target.value)} required /></label>
        <label>Work email<input className="plain-input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></label>
        <label>Password<input className="plain-input" type="password" minLength={8} value={password} onChange={(e) => setPassword(e.target.value)} required /></label>
        {message && <div className={ok ? 'success-panel' : 'form-error'}>{message}</div>}
        <button className="btn btn-primary auth-submit" disabled={loading}>
          {loading ? 'Creating...' : 'Invite administrator'}
        </button>
      </form>
      <button className="back-link" onClick={onBack}>Back to sign in</button>
    </div>
  );
}
