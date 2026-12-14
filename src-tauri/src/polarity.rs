//! Looks for swapped A/B (D+/D-) wires on an RS-485 line.
//!
//! A valid reply to a request proves the wires are right. Without one, two
//! things tell about swapped wires:
//!
//! - [`check`] listens: the line then often idles inverted at the adapter,
//!   which receives empty bytes (0x00 or 0xFF) after each request. A hint.
//! - [`check_inverted`] sends the request upside down, so that a swapped
//!   device reads it the right way round. A reaction is the proof.
//!
//! A UART cannot invert its start and stop bits, so the inverted request goes
//! out at ten times the baud rate (8N1): each of our characters draws one bit
//! of the device's, 0x00 (mostly low) for its 1 and 0xFF (mostly high) for
//! its 0. The device samples the middle of each bit and never sees the edges
//! our start and stop bits leave.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{Instant, timeout, timeout_at};

use crate::modbus::{ModbusError, Parity, SerialLink};
use crate::serve::crc16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// A device answered.
    Ok,
    /// A device reacted to an inverted request.
    Swapped,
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
    /// The unit ID that answered, or reacted.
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

/// The line settings of the device, to draw its bits with.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub baudrate: u32,
    pub parity: Parity,
    pub data_bits: u8,
    pub stop_bits: u8,
}

/// Times faster than the device the port runs for [`check_inverted`].
pub const OVERSAMPLE: u32 = 10;

/// The characters that put `frame` on the line upside down. The idle before
/// it is the gap between frames; little follows it, as the device's answer
/// must find our transmitter off.
fn inverted(frame: &[u8], line: Line) -> Vec<u8> {
    let mut bits = vec![true; 40];
    for &byte in frame {
        bits.push(false);
        let data = (0..line.data_bits).map(|i| byte >> i & 1 != 0);
        bits.extend(data.clone());
        let odd = data.filter(|&one| one).count() % 2 == 1;
        match line.parity {
            Parity::N => {}
            Parity::E => bits.push(odd),
            Parity::O => bits.push(!odd),
        }
        bits.extend((0..line.stop_bits).map(|_| true));
    }
    bits.extend([true; 2]);
    bits.iter()
        .map(|&one| if one { 0x00 } else { 0xFF })
        .collect()
}

/// Sends `frame` upside down and counts the bytes heard within `wait` of
/// having sent it.
async fn heard_after(
    link: &mut dyn SerialLink,
    frame: &[u8],
    line: Line,
    wait: Duration,
) -> Result<usize, ModbusError> {
    let mut buf = [0u8; 256];
    // Late bytes of the previous request.
    while let Ok(Ok(1..)) = timeout(Duration::from_millis(5), link.read(&mut buf)).await {}
    let chars = inverted(frame, line);
    let sending =
        Duration::from_secs_f64(chars.len() as f64 * 10.0 / f64::from(line.baudrate * OVERSAMPLE));
    let deadline = Instant::now() + sending + wait;
    link.write_all(&chars).await?;
    link.flush().await?;
    let mut heard = 0;
    while let Ok(read) = timeout_at(deadline, link.read(&mut buf)).await {
        match read? {
            0 => break,
            n => heard += n,
        }
    }
    Ok(heard)
}

/// Asks the units `from..=to` with inverted requests, on a port open at
/// [`OVERSAMPLE`] times the baud rate (8N1), and returns the first that
/// reacts. The answer of a swapped device arrives inverted and unreadable, so
/// only its bytes are counted, against those of the same request with a wrong
/// CRC, which no device answers: an echo or the noise of the line turning
/// round shows in both.
pub async fn check_inverted(
    link: &mut dyn SerialLink,
    line: Line,
    from: u8,
    to: u8,
    wait: Duration,
    cancel: &AtomicBool,
    progress: impl Fn(u8),
) -> Result<Option<u8>, ModbusError> {
    for unit in from.max(1)..=to {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(unit);
        let mut request = vec![unit, 0x03, 0, 0, 0, 1];
        request.extend(crc16(&request).to_le_bytes());
        let mut wrong = request.clone();
        wrong[7] ^= 0xFF;

        let mut reacted = true;
        // Twice in a row, so that one burst of noise is not taken for it.
        for _ in 0..2 {
            let heard = heard_after(link, &request, line, wait).await?;
            // The shortest reply, an exception, makes at least this many.
            reacted = heard >= 4 && heard >= heard_after(link, &wrong, line, wait).await? + 4;
            if !reacted {
                break;
            }
        }
        if reacted {
            return Ok(Some(unit));
        }
    }
    Ok(None)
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

    const LINE: Line = Line {
        baudrate: 9600,
        parity: Parity::E,
        data_bits: 8,
        stop_bits: 1,
    };

    /// What a swapped device reads in the characters of an inverted request.
    fn read_by_the_device(chars: &[u8]) -> Vec<u8> {
        let mut bits = chars.iter().map(|&c| c == 0x00);
        let mut frame = Vec::new();
        // Each byte starts at the first 0 after the idle line.
        while bits.any(|one| !one) {
            let data: Vec<bool> = bits.by_ref().take(8).collect();
            let byte = (0..8).fold(0u8, |b, i| b | u8::from(data[i]) << i);
            let parity = bits.next().unwrap();
            assert_eq!(parity, byte.count_ones() % 2 == 1, "even parity");
            assert!(bits.next().unwrap(), "stop bit");
            frame.push(byte);
        }
        frame
    }

    /// Runs an inverted check of units 1..=4 against a line that gives
    /// `answer` bytes back for each frame the swapped device would read.
    async fn inverted_against(answer: impl Fn(&[u8]) -> usize + Send + 'static) -> Option<u8> {
        let (mut link, mut device) = tokio::io::duplex(1024);
        tokio::spawn(async move {
            // Eight bytes of 11 bits, between 40 and 2 idle ones.
            let mut chars = [0u8; 130];
            while device.read_exact(&mut chars).await.is_ok() {
                let heard = vec![0x5A; answer(&read_by_the_device(&chars))];
                if device.write_all(&heard).await.is_err() {
                    break;
                }
            }
        });
        let cancel = AtomicBool::new(false);
        let wait = Duration::from_millis(20);
        check_inverted(&mut link, LINE, 1, 4, wait, &cancel, |_| {})
            .await
            .unwrap()
    }

    fn crc_is_right(frame: &[u8]) -> bool {
        let (body, crc) = frame.split_at(frame.len() - 2);
        crc16(body).to_le_bytes() == *crc
    }

    #[tokio::test]
    async fn a_reaction_to_an_inverted_request_names_the_swapped_device() {
        let unit = inverted_against(|f| if f[0] == 3 && crc_is_right(f) { 7 } else { 0 }).await;
        assert_eq!(unit, Some(3));
    }

    #[tokio::test]
    async fn noise_and_echo_are_not_a_reaction() {
        assert_eq!(inverted_against(|_| 0).await, None);
        assert_eq!(inverted_against(|_| 1).await, None);
        // As many bytes whether the request is sound or not.
        assert_eq!(inverted_against(|_| 130).await, None);
    }

    #[tokio::test]
    async fn other_bytes_are_garbled() {
        assert_eq!(
            against(|_| vec![0x5A, 0x13]).await.verdict,
            Verdict::Garbled
        );
    }
}
