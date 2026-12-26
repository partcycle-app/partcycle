//! Where a request comes from, for rate limits.

use std::{
    convert::Infallible,
    net::{IpAddr, Ipv6Addr, SocketAddr},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, HeaderName, request::Parts},
};

use crate::AppState;

/// The network address of a client. `None` if it is unknown or local, e.g.
/// that of a proxy when `CLIENT_IP_HEADER` is not set: a limit on it would
/// hit all users together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClientAddr(pub(crate) Option<IpAddr>);

impl ClientAddr {
    fn new(ip: Option<IpAddr>) -> Self {
        Self(ip.and_then(|ip| match ip.to_canonical() {
            IpAddr::V4(v4) if v4.is_private() || v4.is_loopback() || v4.is_link_local() => None,
            IpAddr::V6(v6)
                if v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local() =>
            {
                None
            }
            // One customer usually has a whole /64 and can pick any address in it.
            IpAddr::V6(v6) => Some(Ipv6Addr::from_bits(v6.to_bits() & (!0 << 64)).into()),
            v4 @ IpAddr::V4(_) => Some(v4),
        }))
    }
}

/// The address in header `name`. Of a list the last one, which the proxy
/// next to us added; those before it can be made up by the client.
fn forwarded(headers: &HeaderMap, name: &HeaderName) -> Option<IpAddr> {
    let value = headers.get_all(name).iter().next_back()?.to_str().ok()?;
    value.rsplit(',').next()?.trim().parse().ok()
}

impl FromRequestParts<AppState> for ClientAddr {
    type Rejection = Infallible;

    fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> impl Future<Output = Result<Self, Infallible>> {
        let ip = match &state.client_ip_header {
            Some(name) => forwarded(&parts.headers, name),
            None => parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| info.0.ip()),
        };
        std::future::ready(Ok(Self::new(ip)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_addresses() {
        let addr = |ip: &str| ClientAddr::new(ip.parse().ok()).0.map(|ip| ip.to_string());
        let public = |ip: &str| Some(ip.to_owned());
        assert_eq!(addr("203.0.113.7"), public("203.0.113.7"));
        assert_eq!(addr("::ffff:203.0.113.7"), public("203.0.113.7"));
        assert_eq!(addr("2001:db8:1:2:3:4:5:6"), public("2001:db8:1:2::"));
        for local in [
            "127.0.0.1",
            "::1",
            "10.1.2.3",
            "172.17.0.1",
            "fdaa::3",
            "nonsense",
        ] {
            assert_eq!(addr(local), None, "{local}");
        }
    }

    #[test]
    fn takes_the_last_forwarded_address() {
        let name = HeaderName::from_static("x-forwarded-for");
        let mut headers = HeaderMap::new();
        assert_eq!(forwarded(&headers, &name), None);
        headers.append(&name, "198.51.100.1".parse().unwrap());
        headers.append(&name, "198.51.100.2, 203.0.113.7".parse().unwrap());
        assert_eq!(forwarded(&headers, &name), "203.0.113.7".parse().ok());
    }
}
