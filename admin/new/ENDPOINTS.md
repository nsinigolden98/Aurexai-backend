# Aurex AI Admin — backend integration checklist

The frontend currently runs in local demo mode. These are proposed route shapes for backend planning only; they are not confirmed live endpoints. The backend developer must reconcile each route, method, payload, response and permission with the authoritative OpenAPI document.

## Runtime configuration
- `VITE_API_BASE`: backend origin.
- `VITE_ADMIN_API_PREFIX`: admin API prefix (default `/api/v1/admin`).
- Use `credentials: 'include'` for cookie sessions.
- Keep access/session tokens and provider secrets out of browser localStorage.
- Add the backend's documented CSRF token flow to unsafe requests before enabling mutations.

## Proposed endpoint groups

| Capability | Proposed endpoint | Intent |
|---|---|---|
| Auth | `GET /auth/me/` | Current admin and permission resolution |
| Auth | `POST /auth/login/`, `POST /auth/logout/` | Admin session lifecycle |
| Auth | `POST /auth/mfa/verify/` | Second-factor verification |
| Dashboard | `GET /dashboard/` | Aggregate KPIs and recent activity |
| Users | `GET /users/`, `GET /users/{id}/` | Search, paginate and inspect accounts |
| Users | `PATCH /users/{id}/` | Update permitted account metadata |
| Users | `POST /users/{id}/suspend/`, `/restore/` | Controlled access-state transitions |
| Users | `POST /users/{id}/sessions/revoke/` | Revoke active sessions |
| Administrators | `GET /staff/`, `POST /staff/invitations/` | Staff directory and invitations |
| Roles | `GET /roles/`, `GET /permissions/` | RBAC catalogue |
| AI | `GET /ai/usage/`, `GET/PATCH /ai/config/` | Model usage and approved configuration |
| Signals | `GET /signals/`, `POST /signals/{id}/publish/`, `/withdraw/` | Signal moderation lifecycle |
| Strategies | `GET /strategies/`, `PATCH /strategies/{id}/` | Strategy catalogue and configuration |
| Markets | `GET /markets/instruments/`, `/markets/providers/` | Instruments and feed health |
| Risk | `GET /risk/policies/`, `PATCH /risk/policies/{id}/` | Risk policy administration |
| Subscriptions | `GET /billing/plans/`, `/billing/subscriptions/` | Plan and subscription data |
| Payments | `GET /billing/transactions/` | Payment ledger read access |
| Referrals | `GET /referrals/` | Attribution and reward state |
| Notifications | `GET /notifications/`, `POST /notifications/broadcast/` | Announcement lifecycle |
| Support | `GET /support/tickets/`, `PATCH /support/tickets/{id}/`, `POST /support/tickets/{id}/messages/` | Support queue and replies |
| Compliance | `GET /compliance/reviews/`, `POST /compliance/reviews/{id}/decision/` | Review workflow |
| Reports | `GET /reports/{report}/` | Authorized report data |
| Audit | `GET /audit-logs/` | Append-only audit events |
| System | `GET /system/health/` | Service health and diagnostics |
| Settings | `GET/PATCH /settings/` | Platform configuration |

## Production safeguards
1. Enforce RBAC and object-level authorization on every backend request; frontend permissions are not a security boundary.
2. Use the documented HTTP-only cookie session and CSRF contract.
3. Require MFA for privileged staff and support session revocation.
4. Audit all privileged actions with actor, target, timestamp, IP/device and outcome.
5. Require dual approval for high-impact or irreversible financial, trading, risk and staff actions.
6. Keep payment, broker, market-data and AI provider secrets server-side.
7. Paginate and rate-limit list, search and export endpoints.
8. Do not permit client-side edits to balances, ledgers, fills, P&L or execution outcomes.
9. Keep demo fixtures and production data strictly separated.
10. Obtain legal/compliance review for signal publication, performance claims, risk disclosures and any regulated trading activity.
