//! Reads several devices at once (the Devices tool). Devices on the same
//! link (one serial port, one host and port) share a connection and are read
//! in turn; different links are read in parallel. Read only.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::modbus::{ConnectionConfig, Session, Transport};
use crate::poller::{self, PointResult, PollRequest};

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceSpec {
    /// The caller's name for the device, reported back.
    pub id: u32,
    pub config: ConnectionConfig,
    pub request: PollRequest,
}

/// One read of one device, or why it could not be read.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceReport {
    pub id: u32,
    pub duration_ms: f64,
    pub results: Vec<PointResult>,
    /// The link could not be opened; `results` is then empty.
    pub error: Option<String>,
}

/// Pause before another attempt to open a link that would not open.
const RETRY: Duration = Duration::from_secs(3);
/// Never poll a link without a pause.
const MIN_PAUSE: Duration = Duration::from_millis(100);

fn serial_port(t: &Transport) -> Option<&str> {
    match t {
        Transport::Rtu { port, .. } | Transport::Ascii { port, .. } => Some(port),
        _ => None,
    }
}

/// Whether two devices are reached through the same link. A serial port is
/// one link whatever its settings: it can only be opened once.
fn same_port(a: &ConnectionConfig, b: &ConnectionConfig) -> bool {
    match (serial_port(&a.transport), serial_port(&b.transport)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => same_settings(a, b),
        _ => false,
    }
}

fn same_settings(a: &ConnectionConfig, b: &ConnectionConfig) -> bool {
    a.transport == b.transport && a.local_address == b.local_address && a.tls == b.tls
}

/// The devices of each link, in the order given.
pub fn by_link(devices: Vec<DeviceSpec>) -> Vec<Vec<DeviceSpec>> {
    let mut links: Vec<Vec<DeviceSpec>> = Vec::new();
    for d in devices {
        match links
            .iter_mut()
            .find(|l| same_port(&l[0].config, &d.config))
        {
            Some(link) => link.push(d),
            None => links.push(vec![d]),
        }
    }
    links
}

fn failed(id: u32, error: String) -> DeviceReport {
    DeviceReport {
        id,
        duration_ms: 0.0,
        results: Vec::new(),
        error: Some(error),
    }
}

/// Polls the devices of one link until the task is aborted.
pub async fn run_link(devices: Vec<DeviceSpec>, report: impl Fn(DeviceReport)) {
    let Some(first) = devices.first().map(|d| d.config.clone()) else {
        return;
    };
    // A serial port cannot run at two settings at once.
    let (devices, odd): (Vec<_>, Vec<_>) = devices
        .into_iter()
        .partition(|d| same_settings(&d.config, &first));
    for d in &odd {
        report(failed(
            d.id,
            "the serial port is used with other settings by another device".into(),
        ));
    }
    let interval = Duration::from_millis(
        devices
            .iter()
            .map(|d| d.request.interval_ms)
            .min()
            .unwrap_or(0),
    );
    let network = serial_port(&first.transport).is_none();
    let mut session: Option<Session> = None;
    loop {
        let started = Instant::now();
        if session.is_none() {
            match Session::connect(&first, None).await {
                Ok(s) => session = Some(s),
                Err(e) => {
                    for d in &devices {
                        report(failed(d.id, e.to_string()));
                    }
                    tokio::time::sleep(RETRY).await;
                    continue;
                }
            }
        }
        let Some(s) = session.as_mut() else { continue };
        let mut answered = false;
        let mut lost = false;
        for d in &devices {
            s.set_unit(d.config.unit_id, d.config.timeout_ms);
            let at = Instant::now();
            let (results, _) = poller::poll_once(s, &d.request).await;
            report(DeviceReport {
                id: d.id,
                duration_ms: at.elapsed().as_secs_f64() * 1000.0,
                results,
                error: None,
            });
            answered |= s.last_failure().is_none();
            tokio::time::sleep(Duration::from_millis(d.request.delay_ms)).await;
            if s.link_lost() {
                lost = true;
                break;
            }
        }
        // A network link can die without an error: when nothing on it
        // answered, open it again.
        if (lost || (network && !answered))
            && let Some(s) = session.take()
        {
            s.disconnect().await;
        }
        tokio::time::sleep(interval.saturating_sub(started.elapsed()).max(MIN_PAUSE)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modbus::Parity;

    fn spec(id: u32, transport: Transport, unit: u8) -> DeviceSpec {
        DeviceSpec {
            id,
            config: ConnectionConfig {
                transport,
                unit_id: unit,
                timeout_ms: 1000,
                local_address: None,
                tls: None,
            },
            request: serde_json::from_value(serde_json::json!({
                "registers": [], "byte_order": "ABCD", "byte_order_override": null,
                "interval_ms": 0, "delay_ms": 0,
                "limits": { "max_registers": 125, "max_bits": 2000, "max_gap": 0 }
            }))
            .unwrap(),
        }
    }

    fn tcp(host: &str) -> Transport {
        Transport::Tcp {
            host: host.into(),
            port: 502,
        }
    }

    fn rtu(baudrate: u32) -> Transport {
        Transport::Rtu {
            port: "COM3".into(),
            baudrate,
            parity: Parity::N,
            data_bits: 8,
            stop_bits: 1,
        }
    }

    #[test]
    fn devices_on_one_link_share_it() {
        let links = by_link(vec![
            spec(1, tcp("a"), 1),
            spec(2, tcp("b"), 1),
            spec(3, tcp("a"), 2),
            spec(4, rtu(9600), 1),
            spec(5, rtu(19200), 2),
        ]);
        let ids: Vec<Vec<u32>> = links
            .iter()
            .map(|l| l.iter().map(|d| d.id).collect())
            .collect();
        assert_eq!(ids, [vec![1, 3], vec![2], vec![4, 5]]);
    }
}
