# Aurex AI Admin Console

This is a standalone React + TypeScript + Vite administrator portal. The source tree follows the exact modular structure supplied for the project: API clients, common components, layout components, auth and permission contexts, layouts, independently exported pages, services, types, utilities and constants.

## Demo access
- Email: `admin@aurexai.win`
- Password: `AurexDemo2026!`
- Demo MFA code: `246810`

Demo registration creates a local Read Only administrator. Existing demo staff accounts are available in Administrators. The primary demo administrator is seeded as Super Admin.

## Run locally
Requires Node.js 20.19+ or 22.12+.

```bash
npm install
npm run dev
```

Type-check and production build:

```bash
npm run typecheck
npm run build
```

## Implemented modules
Dashboard; login, demo registration, simulated password recovery and MFA; user directory, profile, security and activity; administrator directory, roles and permission catalogue; AI operations; trading signals; strategies; markets and instruments; risk controls; subscriptions; payments; referrals; notifications; support; compliance; reports and CSV export; audit trail; system health; settings and API endpoint preview.

Data tables provide search, status filtering, pagination, row detail, edit, delete and CSV export. Module forms add and edit local demo records. Demo state is shared across pages and persisted in browser localStorage. User status and administrator state changes are reflected throughout the portal.

## Demo limitations and security
This is a frontend simulation. It does not authenticate with the Aurex backend, send email/SMS/push, verify identity, contact market-data vendors, run AI inference, connect to brokers, execute trades, process payments, or modify real accounts. All displayed business data is illustrative. The demo password and MFA code are public and must never be used in production. Browser localStorage is not secure authentication.

Before production, implement server-side role and object authorization, MFA, secure HTTP-only cookie sessions, CSRF protection, audit logging, rate limiting, dual approval for sensitive actions, and server-side validation. Do not enable financial or trading mutations until the backend API contract and compliance requirements are reviewed.

## Backend integration
See `ENDPOINTS.md`. API wrappers are isolated under `src/api/`; the application currently runs in demo mode and does not invoke those wrappers. Confirm exact routes and payloads against the backend's current OpenAPI specification before wiring them in.
