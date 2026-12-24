use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use tauri::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxAddress {
    pub host: String,
    pub port: u16,
}

impl BoxAddress {
    pub fn parse(address: &str) -> Option<Self> {
        let url = Url::parse(address).ok()?;
        let host = url.host_str()?.to_string();
        if url.scheme() != "http" || !(host.ends_with(".local") || is_private_address(&host)) {
            return None;
        }
        Some(Self { host, port: url.port()? })
    }

    pub fn sockets_on_this_network(&self) -> std::io::Result<Vec<SocketAddr>> {
        let resolved = (self.host.as_str(), self.port).to_socket_addrs()?;
        Ok(resolved.filter(|socket| is_on_this_network(&socket.ip())).collect())
    }

    fn needs_a_name_lookup(&self) -> bool {
        self.host.parse::<IpAddr>().is_err()
    }
}

pub fn quickest_first(addresses: &[String]) -> Vec<BoxAddress> {
    let mut parsed: Vec<BoxAddress> = addresses.iter().filter_map(|address| BoxAddress::parse(address)).collect();
    parsed.sort_by_key(BoxAddress::needs_a_name_lookup);
    parsed
}

fn is_private_address(host: &str) -> bool {
    host.parse::<Ipv4Addr>().is_ok_and(|address| address.is_private())
}

fn is_on_this_network(address: &IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => address.is_private() || address.is_link_local(),
        IpAddr::V6(address) => matches!(address.segments()[0] & 0xffc0, 0xfe80) || matches!(address.segments()[0] & 0xfe00, 0xfc00),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_box_on_this_network_is_an_address() {
        for refused in [
            "https://kimmini.local:18088/",
            "http://example.com:18088/",
            "http://8.8.8.8:18088/",
            "http://127.0.0.1:18088/",
            "http://192.168.0.7/",
            "file:///etc/hosts",
        ] {
            assert_eq!(BoxAddress::parse(refused), None, "{refused}");
        }
        assert!(BoxAddress::parse("http://kimmini-2.local:18088/").is_some());
        assert!(BoxAddress::parse("http://10.0.0.7:18088/").is_some());
    }

    #[test]
    fn an_address_that_needs_no_name_lookup_is_asked_first() {
        let asked = quickest_first(&["http://kimmini.local:18088/".into(), "http://192.168.0.7:18088/".into()]);
        let hosts: Vec<&str> = asked.iter().map(|address| address.host.as_str()).collect();
        assert_eq!(hosts, ["192.168.0.7", "kimmini.local"]);
    }
}
