import { useEffect, useState } from 'react'
import { Navigate, Route, Routes } from 'react-router-dom'
import { me, setUnauthorizedHandler, type User } from './api'
import LoginPage from './pages/Login'
import UsersPage from './pages/Users'

const ADMIN_SESSION_MS = 60 * 60 * 1000

export default function App() {
  const [user, setUser] = useState<User | null>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    setUnauthorizedHandler(() => setUser(null))
    me()
      .then(setUser)
      .catch(() => setUser(null))
      .finally(() => setLoading(false))
    return () => setUnauthorizedHandler(null)
  }, [])

  useEffect(() => {
    if (!user?.is_admin) return
    const timer = window.setTimeout(() => setUser(null), ADMIN_SESSION_MS)
    return () => window.clearTimeout(timer)
  }, [user])

  if (loading) return <div className="center">Loading...</div>

  return (
    <Routes>
      <Route
        path="/login"
        element={user ? <Navigate to="/" replace /> : <LoginPage onLogin={setUser} />}
      />
      <Route
        path="/"
        element={user ? <UsersPage user={user} onLogout={() => setUser(null)} /> : <Navigate to="/login" replace />}
      />
      <Route path="*" element={<Navigate to={user ? '/' : '/login'} replace />} />
    </Routes>
  )
}
