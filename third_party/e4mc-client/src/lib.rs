//! The e4mc relay client (a clean-room port of e4mc's QuiclimeSession for Horizon):
//! opens one QUIC connection to an e4mc.link relay (ALPN `quiclime`), asks it for a
//! domain, then relays every guest stream the relay sends into a local TCP port —
//! the Horizon LAN server's, so guests reach the world as if it were a normal server.
//!
//! Wire format (vgskye/e4mc-quiclime): the control stream carries JSON messages, each
//! prefixed with a varint length from the client and a single length byte from the
//! relay. Every guest connection arrives as a fresh bidirectional QUIC stream whose
//! bytes are the raw Minecraft protocol the guest sent to `domain:25565`.
//!
//! Runs on its own thread with its own small tokio runtime; the game talks to it
//! through [`Share`] and receives [`Event`]s on a callback it hands in.

#![forbid(unsafe_code)]

use quinn::crypto::rustls::QuicClientConfig;
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The default broker (e4mc's): answers with the relay to use, by location.
pub const DEFAULT_BROKER: &str = "https://broker.e4mc.link/getBestRelay";
/// The relay used when the broker is off (`HORIZON_E4MC_RELAY=host:port` overrides).
pub const DEFAULT_RELAY: (&str, u16) = ("test.e4mc.link", 25575);

/// What the session asks for.
#[derive(Clone, Debug)]
pub struct Config {
    /// The local TCP port to pour guests into (the LAN server's).
    pub lan_port: u16,
    /// The broker's `getBestRelay` URL. Empty picks the built-in default.
    pub broker_url: String,
    /// A fixed relay, skipping the broker (`host`, `port`).
    pub relay: Option<(String, u16)>,
}

impl Config {
    /// The mod's settings plus the environment: `HORIZON_E4MC_RELAY=host:port`
    /// pins a relay; `HORIZON_E4MC_BROKER` replaces the broker URL.
    pub fn new(lan_port: u16, use_broker: bool) -> Self {
        let relay = std::env::var("HORIZON_E4MC_RELAY").ok().and_then(|v| {
            let (host, port) = v.rsplit_once(':')?;
            Some((host.trim().trim_matches(|c| c == '[' || c == ']').to_owned(), port.parse().ok()?))
        });
        let broker_url = std::env::var("HORIZON_E4MC_BROKER").unwrap_or_else(|_| DEFAULT_BROKER.to_owned());
        Self {
            lan_port,
            broker_url: if use_broker { broker_url } else { String::new() },
            relay: if use_broker { relay } else { relay.or_else(|| Some((DEFAULT_RELAY.0.to_owned(), DEFAULT_RELAY.1))) },
        }
    }
}

/// What the session wants the game to know.
#[derive(Clone, Debug)]
pub enum Event {
    /// The relay assigned the domain; guests join at `<domain>:25565`.
    Shared { domain: String },
    /// A notice the relay asked the host to show (outages, abuse warnings).
    Notice { message: String },
    /// The session ended on its own (relay gone, idle timeout).
    Closed { reason: String },
    /// The session could not start (broker unreachable, TLS failure, ...).
    Failed { message: String },
}

/// A running share: its session ends when [`Share::stop`] is called, the world
/// closes, or the relay drops the connection.
pub struct Share {
    stop: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}

impl Share {
    /// Start the session on its own thread. `on_event` fires from that thread:
    /// the caller queues what it shows.
    pub fn start(config: Config, on_event: Arc<dyn Fn(Event) + Send + Sync>) -> Share {
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let (stop2, done2) = (stop.clone(), done.clone());
        let spawn_result = std::thread::Builder::new()
            .name("e4mc-share".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(r) => r,
                    Err(e) => {
                        on_event(Event::Failed { message: format!("tokio: {e}") });
                        done2.store(true, Ordering::Relaxed);
                        return;
                    }
                };
                runtime.block_on(session(config, on_event, stop2));
                runtime.shutdown_timeout(Duration::from_secs(2));
                done2.store(true, Ordering::Relaxed);
            });
        if let Err(error) = spawn_result {
            log::error!("[e4mc] could not start thread: {error}");
            done.store(true, Ordering::Relaxed);
        }
        Share { stop, done }
    }

    /// Ask the session to end (the relay connection is closed politely).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Whether the session is still running.
    pub fn running(&self) -> bool {
        !self.done.load(Ordering::Relaxed)
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Serverbound {
    ProbeCapabilities,
    RequestDomainAssignment,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Clientbound {
    #[allow(dead_code)]
    UnknownMessage,
    #[allow(dead_code)]
    HasCapabilities { caps: Vec<String> },
    DomainAssignmentComplete { domain: String },
    RequestMessageBroadcast { message: String },
    #[allow(dead_code)]
    TicketRegistered,
}

/// The varint Minecraft's buffers use for the client's control messages.
fn write_varint(out: &mut Vec<u8>, mut value: usize) {
    loop {
        if (value & 0x7f) == value {
            out.push(value as u8);
            return;
        }
        out.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
}

async fn write_msg(send: &mut quinn::SendStream, msg: &Serverbound) -> std::io::Result<()> {
    let json = serde_json::to_vec(msg).map_err(std::io::Error::other)?;
    let mut frame = Vec::with_capacity(json.len() + 3);
    write_varint(&mut frame, json.len());
    frame.extend_from_slice(&json);
    send.write_all(&frame)
        .await
        .map_err(|e| std::io::Error::other(format!("write: {e}")))
}

/// The relay frames its messages with one length byte (its JSONs stay small).
async fn read_msg(recv: &mut quinn::RecvStream) -> std::io::Result<Clientbound> {
    let mut len_byte = [0u8; 1];
    recv.read_exact(&mut len_byte)
        .await
        .map_err(|e| std::io::Error::other(format!("read: {e}")))?;
    let len = len_byte[0] as usize;
    let mut buf = vec![0u8; len];
    recv.read_exact(&mut buf)
        .await
        .map_err(|e| std::io::Error::other(format!("read: {e}")))?;
    serde_json::from_slice(&buf).map_err(|e| std::io::Error::other(format!("control: {e}")))
}

/// The broker's `{"id":..,"host":..,"port":..}`.
#[derive(Deserialize)]
struct BrokerResponse {
    host: String,
    port: u16,
}

async fn resolve_relay(config: &Config) -> Result<(String, u16), String> {
    if let Some((host, port)) = &config.relay {
        return Ok((host.clone(), *port));
    }
    let url = if config.broker_url.is_empty() {
        DEFAULT_BROKER.to_owned()
    } else {
        config.broker_url.clone()
    };
    tokio::task::spawn_blocking(move || {
        let response = ureq::get(&url)
            .set("Accept", "application/json")
            .timeout(Duration::from_secs(10))
            .call()
            .map_err(|e| format!("broker: {e}"))?;
        response
            .into_string()
            .map_err(|e| format!("broker body: {e}"))
            .and_then(|body| {
                serde_json::from_str::<BrokerResponse>(&body)
                    .map(|r| (r.host, r.port))
                    .map_err(|e| format!("broker json: {e}"))
            })
    })
    .await
    .map_err(|e| format!("broker task: {e}"))?
}

/// The QUIC client config: public CA trust, ALPN `quiclime`, a 5 s keep-alive.
fn client_config() -> Result<quinn::ClientConfig, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut crypto = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| format!("tls versions: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    crypto.alpn_protocols = vec![b"quiclime".to_vec()];
    let mut client = quinn::ClientConfig::new(Arc::new(
        QuicClientConfig::try_from(crypto).map_err(|e| format!("quic tls: {e}"))?,
    ));
    let mut transport = quinn::TransportConfig::default();
    transport.keep_alive_interval(Some(Duration::from_secs(5)));
    client.transport_config(Arc::new(transport));
    Ok(client)
}

async fn session(
    config: Config,
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
    stop: Arc<AtomicBool>,
) {
    let result = tokio::select! {
        result = run_session(&config, &on_event, &stop) => result,
        _ = stopped(&stop) => Ok("stopped".to_owned()),
    };
    match result {
        Ok(reason) => on_event(Event::Closed { reason }),
        Err(e) => on_event(Event::Failed { message: e }),
    }
}

/// The LAN listener the guests are poured into: gone once the world closed or
/// the share was turned off with no tick left to report it. The session ends
/// so the relay stops advertising a dead world (the game stops ticking the mod
/// the moment the world closes). One connect probe every 5 s, two straight
/// misses end the session; the probes pause with the app on iOS, so
/// backgrounding the game never ends a healthy session.
async fn lan_gone(lan_port: u16) -> Result<String, String> {
    let mut misses = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let probe = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::net::TcpStream::connect(("127.0.0.1", lan_port)),
        )
        .await;
        match probe {
            Ok(Ok(_)) => misses = 0,
            Ok(Err(_)) | Err(_) => {
                misses += 1;
                if misses == 2 {
                    return Ok("the LAN world closed".to_owned());
                }
            }
        }
    }
}

async fn stopped(stop: &AtomicBool) {
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

async fn run_session(
    config: &Config,
    on_event: &Arc<dyn Fn(Event) + Send + Sync>,
    stop: &Arc<AtomicBool>,
) -> Result<String, String> {
    let (host, port) = resolve_relay(config).await?;
    log::info!("[e4mc] relay {host}:{port}");
    let addr: SocketAddr = {
        use std::net::ToSocketAddrs;
        (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|e| format!("resolve {host}: {e}"))?
            .next()
            .ok_or_else(|| format!("resolve {host}: no address"))?
    };
    let bind = if addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let mut endpoint = quinn::Endpoint::client(bind.parse().unwrap())
        .map_err(|e| format!("udp: {e}"))?;
    endpoint.set_default_client_config(client_config()?);
    let connect = endpoint
        .connect(addr, &host)
        .map_err(|e| format!("connect: {e}"))?
        .await
        .map_err(|e| format!("relay: {e}"))?;
    log::info!("[e4mc] connected to {host}:{port}");

    // The control stream: probe, then ask for the domain.
    let (mut send, mut recv) = connect.open_bi().await.map_err(|e| format!("control: {e}"))?;
    write_msg(&mut send, &Serverbound::ProbeCapabilities)
        .await
        .map_err(|e| format!("probe: {e}"))?;
    // Match the upstream client: request the domain immediately, without
    // depending on a capabilities reply from older or nonstandard relays.
    write_msg(&mut send, &Serverbound::RequestDomainAssignment)
        .await
        .map_err(|e| format!("assign: {e}"))?;
    let domain = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            match read_msg(&mut recv).await {
                Ok(Clientbound::DomainAssignmentComplete { domain }) => break Ok(domain),
                Ok(Clientbound::RequestMessageBroadcast { message }) => on_event(Event::Notice { message }),
                Ok(other) => log::debug!("[e4mc] control: {other:?}"),
                Err(e) => break Err(format!("control: {e}")),
            }
        }
    }).await.map_err(|_| "relay did not assign a domain within 30 seconds".to_owned())??;
    log::info!("[e4mc] domain {domain}");
    on_event(Event::Shared {
        domain: domain.clone(),
    });

    // Guests arrive as new bidirectional streams; the control stream carries
    // notices. Either side's end (or the mod) ends the session.
    tokio::select! {
        r = guest_loop(&connect, config.lan_port) => r,
        r = control_loop(&mut recv, on_event) => r,
        r = lan_gone(config.lan_port) => r,
        _ = stopped(stop) => {
            connect.close(0u32.into(), b"stop");
            Ok("stopped".to_owned())
        }
    }
}

async fn control_loop(
    recv: &mut quinn::RecvStream,
    on_event: &Arc<dyn Fn(Event) + Send + Sync>,
) -> Result<String, String> {
    loop {
        match read_msg(recv).await {
            Ok(Clientbound::RequestMessageBroadcast { message }) => {
                on_event(Event::Notice { message });
            }
            Ok(_) => {}
            Err(e) => return Ok(format!("relay closed ({e})")),
        }
    }
}

async fn guest_loop(connect: &quinn::Connection, lan_port: u16) -> Result<String, String> {
    loop {
        match connect.accept_bi().await {
            Ok((send, recv)) => {
                tokio::spawn(guest(send, recv, lan_port));
            }
            Err(e) => return Ok(format!("relay closed ({e})")),
        }
    }
}

/// One guest: pour their QUIC stream into the LAN server's TCP port and back.
/// quinn's own `read` (`Ok(None)` = end of stream) and `write_all` are used, not
/// tokio's extension traits, which quinn's inherent methods shadow.
async fn guest(send: quinn::SendStream, mut recv: quinn::RecvStream, lan_port: u16) {
    let Ok(tcp) = tokio::net::TcpStream::connect(("127.0.0.1", lan_port)).await else {
        log::warn!("[e4mc] guest dropped: the LAN server on {lan_port} is gone");
        return;
    };
    let (mut read_half, mut write_half) = tokio::io::split(tcp);
    // QUIC -> the LAN server. Ends by shutting the TCP write side down, so the
    // server sees the guest hang up.
    let to_lan = tokio::spawn(async move {
        let mut buf = vec![0u8; 8192];
        loop {
            match recv.read(&mut buf).await {
                Ok(None) | Err(_) => break,
                Ok(Some(n)) => {
                    if write_half.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            }
        }
        let _ = write_half.shutdown().await;
    });
    // The LAN server -> the guest. Ends by finishing the QUIC send side, so the
    // relay sees the half-close and closes the guest's TCP connection.
    let to_guest = async move {
        let mut send = send;
        let mut buf = vec![0u8; 8192];
        loop {
            match read_half.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if send.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            }
        }
        let _ = send.finish();
    };
    let _ = tokio::join!(to_lan, to_guest);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_messages_match_e4mc_protocol() {
        assert_eq!(serde_json::to_string(&Serverbound::ProbeCapabilities).unwrap(),
                   r#"{"kind":"probe_capabilities"}"#);
        assert_eq!(serde_json::to_string(&Serverbound::RequestDomainAssignment).unwrap(),
                   r#"{"kind":"request_domain_assignment"}"#);
        assert!(matches!(serde_json::from_str::<Clientbound>(
            r#"{"kind":"domain_assignment_complete","domain":"example.e4mc.link"}"#
        ).unwrap(), Clientbound::DomainAssignmentComplete { domain } if domain == "example.e4mc.link"));
    }

    #[test]
    fn minecraft_varint_length_encoding() {
        let mut frame = Vec::new();
        write_varint(&mut frame, 300);
        assert_eq!(frame, [0xac, 0x02]);
    }
}
