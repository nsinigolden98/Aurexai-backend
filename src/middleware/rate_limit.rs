use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{app::AppState, error::ErrorResponse, middleware::full_path};

#[derive(Clone)]
pub struct RateLimiter {
    state: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
    limit: u32,
    window: Duration,
}

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            state: Arc::new(Mutex::new(HashMap::new())),
            limit,
            window,
        }
    }

    fn check(&self, key: &str) -> bool {
        let mut map = self.state.lock().expect("rate limiter mutex poisoned");
        let now = Instant::now();
        let entry = map.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 1);
            return true;
        }
        if entry.1 >= self.limit {
            return false;
        }
        entry.1 += 1;
        true
    }
}

pub fn client_ip(req: &Request, trusted_proxies: &[String]) -> String {
    let peer_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip().to_string());

    if let Some(peer) = &peer_ip
        && trusted_proxies
            .iter()
            .any(|proxy| proxy == "*" || proxy == peer)
        && let Some(forwarded) = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
        && let Some(first) = forwarded.split(',').next()
    {
        let ip = first.trim();
        if !ip.is_empty() {
            return ip.to_string();
        }
    }

    peer_ip.unwrap_or_else(|| "unknown".to_string())
}

pub async fn limit_sensitive_auth(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    static LIMITER: std::sync::OnceLock<RateLimiter> = std::sync::OnceLock::new();
    let limiter = LIMITER.get_or_init(|| RateLimiter::new(10, Duration::from_secs(60)));

    let path = full_path(&req);
    let sensitive = matches!(
        path.as_str(),
        "/api/v1/auth/signup/"
            | "/api/v1/auth/login/"
            | "/api/v1/auth/confirm-otp/"
            | "/api/v1/auth/resend-otp/"
            | "/api/v1/auth/forgot-password/"
            | "/api/v1/auth/reset-password/"
            | "/api/v1/auth/google/"
            | "/api/v1/auth/admin/login/"
            | "/api/v1/auth/admin/confirm-otp/"
            | "/api/v1/auth/admin/resend-otp/"
            | "/api/v1/support/"
            | "/api/v1/analysis/trading-journal/"
            | "/api/v1/analysis/price-alert/"
    );

    if !sensitive {
        return next.run(req).await;
    }

    let ip = client_ip(&req, &state.config.trusted_proxies);
    let key = format!("{ip}:{path}");
    if !limiter.check(&key) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            axum::Json(ErrorResponse {
                message: "Too many requests. Please try again later.".to_string(),
            }),
        )
            .into_response();
    }

    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request as HttpRequest;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    fn req_with_peer(ip: Ipv4Addr, forwarded: Option<&str>) -> Request {
        let mut req = HttpRequest::builder()
            .uri("/api/v1/auth/login/")
            .body(axum::body::Body::empty())
            .unwrap();
        if let Some(forwarded) = forwarded {
            req.headers_mut()
                .insert("x-forwarded-for", forwarded.parse().unwrap());
        }
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(IpAddr::V4(ip), 1234)));
        req
    }

    #[test]
    fn spoofed_forwarded_header_is_ignored_from_untrusted_peer() {
        let req = req_with_peer(Ipv4Addr::new(203, 0, 113, 10), Some("10.0.0.99"));
        assert_eq!(client_ip(&req, &[]), "203.0.113.10");
    }

    #[test]
    fn forwarded_header_is_used_from_trusted_proxy() {
        let req = req_with_peer(Ipv4Addr::new(10, 0, 0, 1), Some("10.0.0.99, 10.0.0.1"));
        assert_eq!(client_ip(&req, &["10.0.0.1".to_string()]), "10.0.0.99");
    }
}
