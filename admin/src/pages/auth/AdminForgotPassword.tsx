import { useState } from 'react';
import { Mail, ArrowLeft } from 'lucide-react';
import { authApi } from '../../api/auth.api';

export function AdminForgotPassword({ onBack }: { onBack: () => void }) {
  const [email, setEmail] = useState('');
  const [sent, setSent] = useState(false);
  const [error, setError] = useState('');
  const [infoMessage, setInfoMessage] = useState('');
  const [loading, setLoading] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      const res = await authApi.forgotPassword(email);
      setSent(true);
      setInfoMessage(res.message);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Request failed');
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="auth-card">
      <div className="auth-mark">A</div>
      <span className="kicker">ACCOUNT RECOVERY</span>
      <h1>Reset your password</h1>
      <p>Enter your administrator email and we will send a reset link.</p>
      {sent ? (
        <div className="success-panel">✓ {infoMessage}</div>
      ) : (
        <form className="auth-form" onSubmit={submit}>
          <label>
            Email address
            <div className="input-wrap">
              <Mail size={15} />
              <input
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
                placeholder="admin@example.com"
              />
            </div>
          </label>
          {error && <div className="form-error">{error}</div>}
          <button className="btn btn-primary auth-submit" disabled={loading}>
            {loading ? 'Sending...' : 'Request reset link'}
          </button>
        </form>
      )}
      <button className="back-link" onClick={onBack}>
        <ArrowLeft size={14} /> Back to sign in
      </button>
    </div>
  );
}
