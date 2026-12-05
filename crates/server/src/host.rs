//! `Host` header check against DNS rebinding.
//!
//! When the server listens on a loopback address, a web page on another site can still reach
//! it by pointing its own domain at 127.0.0.1. The browser then sends that domain in the `Host`
//! header, so requests whose `Host` is not a loopback name or address with the server's port
//! are refused.

use std::net::SocketAddr;

use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::HOST;
use actix_web::middleware::Next;
use actix_web::{Error, ResponseError, web};

use crate::error::AppError;

/// The `Host` values accepted by the server; `None` disables the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPolicy {
    allowed: Option<Vec<String>>,
}

impl HostPolicy {
    /// The policy for a server bound to `addr`: loopback servers accept only `localhost`,
    /// `127.0.0.1` and `[::1]` with their port; other servers accept any host.
    pub fn for_bound_addr(addr: SocketAddr) -> Self {
        if !addr.ip().is_loopback() {
            return Self { allowed: None };
        }
        let port = addr.port();
        let mut allowed = vec![
            format!("localhost:{port}"),
            format!("127.0.0.1:{port}"),
            format!("[::1]:{port}"),
        ];
        if port == 80 {
            allowed.extend(["localhost", "127.0.0.1", "[::1]"].map(str::to_owned));
        }
        Self {
            allowed: Some(allowed),
        }
    }

    /// A policy that accepts every host.
    pub fn allow_all() -> Self {
        Self { allowed: None }
    }

    /// Whether a request with this `Host` header is accepted.
    pub fn allows(&self, host: Option<&str>) -> bool {
        match &self.allowed {
            None => true,
            Some(allowed) => host.is_some_and(|host| {
                allowed
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(host.trim()))
            }),
        }
    }
}

/// Middleware that answers 403 when [`HostPolicy`] refuses the request's `Host`.
pub async fn host_guard<B: MessageBody + 'static>(
    req: ServiceRequest,
    next: Next<B>,
) -> Result<ServiceResponse<EitherBody<B>>, Error> {
    let allowed = match req.app_data::<web::Data<HostPolicy>>() {
        Some(policy) => {
            let host = req
                .headers()
                .get(HOST)
                .and_then(|value| value.to_str().ok());
            policy.allows(host)
        }
        None => true,
    };
    if allowed {
        next.call(req)
            .await
            .map(ServiceResponse::map_into_left_body)
    } else {
        log::warn!("refused a request with Host {:?}", req.headers().get(HOST));
        let response = AppError::forbidden("host not allowed").error_response();
        Ok(req.into_response(response).map_into_right_body())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_servers_accept_only_loopback_hosts() {
        let policy = HostPolicy::for_bound_addr("127.0.0.1:8080".parse().unwrap());
        assert!(policy.allows(Some("localhost:8080")));
        assert!(policy.allows(Some("LOCALHOST:8080")));
        assert!(policy.allows(Some("127.0.0.1:8080")));
        assert!(policy.allows(Some("[::1]:8080")));
        assert!(!policy.allows(Some("localhost")));
        assert!(!policy.allows(Some("localhost:8081")));
        assert!(!policy.allows(Some("evil.example:8080")));
        assert!(!policy.allows(Some("127.0.0.1.evil.example:8080")));
        assert!(!policy.allows(None));
    }

    #[test]
    fn port_80_may_be_omitted() {
        let policy = HostPolicy::for_bound_addr("[::1]:80".parse().unwrap());
        assert!(policy.allows(Some("localhost")));
        assert!(policy.allows(Some("localhost:80")));
        assert!(!policy.allows(Some("example.org")));
    }

    #[test]
    fn other_addresses_are_not_checked() {
        let policy = HostPolicy::for_bound_addr("0.0.0.0:8080".parse().unwrap());
        assert_eq!(policy, HostPolicy::allow_all());
        assert!(policy.allows(Some("music.example.org")));
        assert!(policy.allows(None));
    }
}
