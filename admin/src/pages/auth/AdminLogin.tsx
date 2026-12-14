import { useState } from 'react';
import { LockKeyhole, Mail, Eye, EyeOff, ArrowRight } from 'lucide-react';
import { useAdminAuth } from '../../context/AdminAuthContext';

export function AdminLogin({ onRegister, onForgot }: { onRegister: () => void; onForgot: () => void }) {
  const { login } = useAdminAuth();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [show, setShow] = useState(false);
  const [error, setError] = useState('');
  const [info, setInfo] = useState('');
  const [loading, setLoading] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setError('');
    setInfo('');
    setLoading(true);
    try {
      const result = await login(email, password);
      if (result.ok) setInfo(result.message);
      else setError(result.message);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="auth-card">
      <div className="auth-mark">A</div>
      <span className="kicker">AUREX AI · ADMINISTRATION</span>
      <h1>Welcome back</h1>
      <p>Sign in to manage your platform operations.</p>
      <form className="auth-form" onSubmit={submit}>
        <label>
          Administrator email
          <div className="input-wrap">
            <Mail size={15} />
            <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required />
          </div>
        </label>
        <label>
          Password
          <div className="input-wrap">
            <LockKeyhole size={15} />
            <input
              type={show ? 'text' : 'password'}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
            <button type="button" className="show-password" onClick={() => setShow((v) => !v)}>
              {show ? <EyeOff size={15} /> : <Eye size={15} />}
            </button>
          </div>
        </label>
        <button type="button" className="forgot-link" onClick={onForgot}>Forgot password?</button>
        {error && <div className="form-error">{error}</div>}
        {info && <div className="success-panel">{info}</div>}
        <button className="btn btn-primary auth-submit" type="submit" disabled={loading}>
          {loading ? 'Signing in...' : 'Sign in securely'} <ArrowRight size={15} />
        </button>
      </form>
      <div className="auth-switch">
        Need a staff account? <button onClick={onRegister}>Register here</button>
      </div>
    </div>
  );
}
