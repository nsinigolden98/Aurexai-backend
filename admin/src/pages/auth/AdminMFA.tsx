import { useState } from 'react';
import { useAdminAuth } from '../../context/AdminAuthContext';

export function AdminMFA({ onBack }: { onBack: () => void }) {
  const { completeMfa, resendOtp } = useAdminAuth();
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const [info, setInfo] = useState('');
  const [loading, setLoading] = useState(false);

  async function verify(e: React.FormEvent) {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      const result = await completeMfa(code);
      if (!result.ok) setError(result.message);
    } finally {
      setLoading(false);
    }
  }

  async function resend() {
    setError('');
    setLoading(true);
    try {
      const result = await resendOtp();
      if (result.ok) {
        setInfo(result.message);
        setCode('');
      } else setError(result.message);
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="auth-card">
      <div className="auth-mark">A</div>
      <span className="kicker">MULTI-FACTOR AUTHENTICATION</span>
      <h1>Verify your identity</h1>
      <p>Enter the six-digit code sent to your administrator email. It expires in 15 minutes.</p>
      <form className="auth-form" onSubmit={verify}>
        <label>
          Verification code
          <input
            className="plain-input"
            value={code}
            onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
            maxLength={6}
            inputMode="numeric"
            placeholder="000000"
            required
            autoFocus
          />
        </label>
        {error && <div className="form-error">{error}</div>}
        {info && <div className="success-panel">{info}</div>}
        <button className="btn btn-primary auth-submit" disabled={loading}>
          {loading ? 'Verifying...' : 'Verify and continue'}
        </button>
      </form>
      <button type="button" className="back-link" onClick={() => void resend()} disabled={loading}>
        Resend code
      </button>
      <button className="back-link" onClick={onBack}>Back to login</button>
    </div>
  );
}
