//! Looks for swapped A/B (D+/D-) wires on an RS-485 line.
//!
//! A valid reply to a request proves the wires are right. Without one, the
//! line often idles inverted at the adapter, which then receives empty bytes
//! (0x00 or 0xFF) after each request. That is only a hint: the sure test is to
//! swap the two wires and ask again.
//!
//! Sending the request upside down, at ten times the baud rate, was tried and
//! dropped: a swapped device on real hardware (Lovato DCRG8, FTDI adapter)
//! never reacted to it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{Instant, timeout, timeout_at};

use crate::modbus::{ModbusError, SerialLink};
use crate::serve::crc16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// A device answered.
    Ok,
    /// Mostly empty bytes came back.
    Suspect,
    /// Other bytes came back, but no valid reply.
    Garbled,
    /// Nothing to go by.
    Silent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolarityCheck {
    pub verdict: Verdict,
    /// The unit ID that answered.
    pub unit: Option<u8>,
    /// Some of the bytes heard instead of a reply, in hexadecimal.
    pub heard: String,
}

/// Whether `bytes` hold a reply to "read one holding register" (or its
/// exception) from a unit in `units`, wherever it starts.
fn reply_from(bytes: &[u8], units: std::ops::RangeInclusive<u8>) -> Option<u8> {
    (0..bytes.len()).find_map(|start| {
        let rest = &bytes[start..];
        let len = match rest {
            [_, 0x03, 0x02, ..] => 7,
            [_, 0x83, ..] => 5,
            _ => return None,
        };
        let (body, crc) = rest.get(..len)?.split_at(len - 2);
        (units.contains(&body[0]) && crc16(body).to_le_bytes() == *crc).then_some(body[0])
    })
}

/// Asks the units `from..=to` for one holding register, waiting `wait` for
/// each, until one answers. Unit 0 is skipped: nothing answers a broadcast.
pub async fn check(
    link: &mut dyn SerialLink,
    from: u8,
    to: u8,
    wait: Duration,
    cancel: &AtomicBool,
    progress: impl Fn(u8),
) -> Result<PolarityCheck, ModbusError> {
    let from = from.max(1);
    if from > to {
        return Err(ModbusError::Invalid(
            "the first unit ID is above the last".into(),
        ));
    }
    let mut buf = [0u8; 256];
    // What opening the port left behind is not an answer.
    let _ = timeout(Duration::from_millis(50), link.read(&mut buf)).await;

    let (mut asked, mut empty, mut other) = (0u32, 0u32, 0u32);
    let mut heard: Vec<u8> = Vec::new();
    for unit in from..=to {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(unit);
        let mut request = vec![unit, 0x03, 0, 0, 0, 1];
        request.extend(crc16(&request).to_le_bytes());
        link.write_all(&request).await?;
        link.flush().await?;
        asked += 1;

        let deadline = Instant::now() + wait;
        let mut got = Vec::new();
        while let Ok(read) = timeout_at(deadline, link.read(&mut buf)).await {
            let n = read?;
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
            // Some adapters echo what they send.
            let answer = got.strip_prefix(request.as_slice()).unwrap_or(&got);
            // A late reply to an earlier unit counts too.
            if let Some(unit) = reply_from(answer, from..=unit) {
                return Ok(PolarityCheck {
                    verdict: Verdict::Ok,
                    unit: Some(unit),
                    heard: String::new(),
                });
            }
        }
        let answer = got.strip_prefix(request.as_slice()).unwrap_or(&got);
        if answer.is_empty() {
            continue;
        }
        if answer.iter().all(|&b| b == 0x00 || b == 0xFF) {
            empty += 1;
        } else {
            other += 1;
        }
        let room = 8usize.saturating_sub(heard.len());
        heard.extend(answer.iter().take(room));
    }

    // A stray empty byte now and then is noise: ask for half of the requests.
    let verdict = if empty > 0 && empty * 2 >= asked {
        Verdict::Suspect
    } else if other > 0 {
        Verdict::Garbled
    } else {
        Verdict::Silent
    };
    Ok(PolarityCheck {
        verdict,
        unit: None,
        heard: heard
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a check of units 1..=4 against a line that gives `answer` back
    /// after each request.
    async fn against(answer: impl Fn(&[u8]) -> Vec<u8> + Send + 'static) -> PolarityCheck {
        let (mut link, mut device) = tokio::io::duplex(256);
        tokio::spawn(async move {
            let mut request = [0u8; 8];
            while device.read_exact(&mut request).await.is_ok() {
                if device.write_all(&answer(&request)).await.is_err() {
                    break;
                }
            }
        });
        let cancel = AtomicBool::new(false);
        check(&mut link, 1, 4, Duration::from_millis(30), &cancel, |_| {})
            .await
            .unwrap()
    }

    fn frame(body: &[u8]) -> Vec<u8> {
        let mut out = body.to_vec();
        out.extend(crc16(body).to_le_bytes());
        out
    }

    #[tokio::test]
    async fn a_reply_or_an_exception_shows_the_wires_are_right() {
        let found = against(|r| match r[0] {
            3 => frame(&[3, 0x03, 0x02, 0x00, 0x2A]),
            _ => Vec::new(),
        })
        .await;
        assert_eq!((found.verdict, found.unit), (Verdict::Ok, Some(3)));

        // With an echo and a glitch byte before the reply.
        let found = against(|r| [r, &[0x00], &frame(&[r[0], 0x83, 0x02])].concat()).await;
        assert_eq!((found.verdict, found.unit), (Verdict::Ok, Some(1)));
    }

    #[tokio::test]
    async fn empty_bytes_point_to_swapped_wires() {
        let found = against(|_| vec![0x00]).await;
        assert_eq!(found.verdict, Verdict::Suspect);
        assert_eq!(found.heard, "00 00 00 00");
    }

    #[tokio::test]
    async fn silence_an_echo_and_a_lone_empty_byte_prove_nothing() {
        assert_eq!(against(|_| Vec::new()).await.verdict, Verdict::Silent);
        assert_eq!(against(|r| r.to_vec()).await.verdict, Verdict::Silent);
        let lone = against(|r| if r[0] == 2 { vec![0x00] } else { Vec::new() }).await;
        assert_eq!(lone.verdict, Verdict::Silent);
    }

    #[tokio::test]
    async fn other_bytes_are_garbled() {
        assert_eq!(
            against(|_| vec![0x5A, 0x13]).await.verdict,
            Verdict::Garbled
        );
    }
}
