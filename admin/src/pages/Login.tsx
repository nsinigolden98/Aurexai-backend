import { useState, type FormEvent } from 'react'
import {
  adminLogin,
  confirmAdminOtp,
  resendAdminOtp,
  type User,
} from '../api'

export default function LoginPage({ onLogin }: { onLogin: (user: User) => void }) {
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [code, setCode] = useState('')
  const [step, setStep] = useState<'credentials' | 'otp'>('credentials')
  const [info, setInfo] = useState('')
  const [error, setError] = useState('')
  const [loading, setLoading] = useState(false)

  async function handleCredentials(e: FormEvent) {
    e.preventDefault()
    setError('')
    setLoading(true)
    try {
      const res = await adminLogin(email, password)
      if (res.user) {
        // Staff-only accounts keep the normal login flow.
        onLogin(res.user)
        return
      }
      setInfo(res.message)
      setStep('otp')
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Login failed')
    } finally {
      setLoading(false)
    }
  }

  async function handleOtp(e: FormEvent) {
    e.preventDefault()
    setError('')
    setLoading(true)
    try {
      const res = await confirmAdminOtp(email, code)
      onLogin(res.user)
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Verification failed')
    } finally {
      setLoading(false)
    }
  }

  async function handleResend() {
    setError('')
    setLoading(true)
    try {
      const res = await resendAdminOtp(email)
      setInfo(res.message)
      setCode('')
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Could not resend code')
    } finally {
      setLoading(false)
    }
  }

  return (
    <div className="center page">
      <form
        className="card login-card"
        onSubmit={step === 'credentials' ? handleCredentials : handleOtp}
      >
        <h1>Aurexai Admin</h1>
        {step === 'credentials' ? (
          <>
            <p className="muted">Sign in with an admin or staff account.</p>
            <label>
              Email
              <input
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
              />
            </label>
            <label>
              Password
              <input
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
              />
            </label>
          </>
        ) : (
          <>
            <p className="muted">Enter the 6-digit code sent to {email}. It expires in 15 minutes.</p>
            {info && <div className="muted">{info}</div>}
            <label>
              Verification code
              <input
                type="text"
                inputMode="numeric"
                pattern="[0-9]{6}"
                maxLength={6}
                value={code}
                onChange={(e) => setCode(e.target.value.replace(/\D/g, ''))}
                required
                autoFocus
              />
            </label>
          </>
        )}
        {error && <div className="error">{error}</div>}
        <button type="submit" disabled={loading}>
          {loading
            ? step === 'credentials'
              ? 'Signing in...'
              : 'Verifying...'
            : step === 'credentials'
              ? 'Sign in'
              : 'Verify and sign in'}
        </button>
        {step === 'otp' && (
          <button type="button" className="secondary" onClick={() => void handleResend()} disabled={loading}>
            Resend code
          </button>
        )}
      </form>
    </div>
  )
}
