//! Finds the maps that fit the connected device, from the identity
//! registers they declare (`role` model and firmware, and `reference`
//! values). Each distinct identity register is read once, whatever the
//! number of maps that declare it.

use std::collections::HashMap;

use serde::Serialize;

use crate::codec::Value;
use crate::firmware;
use crate::mbmap::{DeviceMap, Register, Role};
use crate::modbus::{RawData, Session};
use crate::planner::Area;
use crate::poller::decode_point;

/// A map that fits, with what matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapMatch {
    pub path: String,
    pub vendor: String,
    pub model: String,
    /// Higher is a better fit.
    pub score: u32,
    /// What matched, in words, e.g. `model EM540`, `3 of 3 references`.
    pub matched: Vec<String>,
    /// What does not fit but does not rule the map out, e.g. a firmware
    /// outside the map's range.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapSearch {
    pub matches: Vec<MapMatch>,
    /// Maps with identity registers, and the reads it took to check them.
    pub candidates: usize,
    pub reads: usize,
}

/// The registers of a map that say which device it is for.
fn identity_registers(map: &DeviceMap) -> Vec<&Register> {
    map.registers
        .iter()
        .filter(|r| {
            r.access.readable()
                && (r.reference.is_some() || matches!(r.role, Some(Role::Model | Role::Firmware)))
        })
        .collect()
}

/// A decoded value as text, with its enum label when it has one.
pub(crate) fn text_of(reg: &Register, v: &Value) -> String {
    let n = match v {
        Value::Int(n) => Some(i128::from(*n)),
        Value::Uint(n) => Some(i128::from(*n)),
        _ => None,
    };
    if let Some(n) = n
        && let Some((_, label)) = reg.enum_labels.iter().find(|(e, _)| i128::from(*e) == n)
    {
        return label.clone();
    }
    match v {
        Value::Text(t) => t.trim_end_matches(['\0', ' ']).trim().to_string(),
        Value::Float(f) => f.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Uint(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
    }
}

type Key = (Area, u16, u16);

/// The identity registers read from the device: what each distinct one
/// answered, `None` where the read failed.
pub(crate) type Readings = HashMap<Key, Option<RawData>>;

/// Reads each distinct identity register of the maps once.
pub(crate) async fn read_identity(session: &mut Session, maps: &[&DeviceMap]) -> Readings {
    let mut cache = Readings::new();
    for map in maps {
        for r in identity_registers(map) {
            let key = (r.area, r.address, r.count());
            if let std::collections::hash_map::Entry::Vacant(slot) = cache.entry(key) {
                slot.insert(session.read(key.0, key.1, key.2).await.ok());
            }
        }
    }
    cache
}

/// How well a map fits the identity registers read: score, what matched
/// and the warnings; `None` when a register rules the map out (another
/// model, a reference that differs).
pub(crate) fn score_map(
    map: &DeviceMap,
    cache: &Readings,
) -> Option<(u32, Vec<String>, Vec<String>)> {
    let mut score = 0;
    let mut matched = Vec::new();
    let mut warnings = Vec::new();
    let mut refs = 0;
    let mut firmware_parts = Vec::new();
    for r in identity_registers(map) {
        let Some(Some(data)) = cache.get(&(r.area, r.address, r.count())) else {
            continue;
        };
        let order = r.byte_order.or(map.meta.byte_order).unwrap_or_default();
        let point = decode_point(r, order, data.clone(), &map.meta.sentinels);
        if point.error.is_some() {
            continue;
        }
        match point.reference {
            Some("match") => refs += 1,
            Some(_) => return None,
            None => {}
        }
        let Some(value) = &point.value else { continue };
        match r.role {
            Some(Role::Model) => {
                let found = text_of(r, value);
                if !model_names(map).any(|n| n.trim().eq_ignore_ascii_case(found.trim())) {
                    return None;
                }
                score += 5;
                matched.push(format!("model {found}"));
            }
            Some(Role::Firmware) => firmware_parts.push(text_of(r, value)),
            _ => {}
        }
    }
    if refs > 0 {
        score += 2 * refs;
        matched.push(if refs == 1 {
            "1 reference".into()
        } else {
            format!("{refs} references")
        });
    }
    if !firmware_parts.is_empty()
        && let Some(version) = firmware::find(&firmware_parts.join("."))
    {
        let range = map.meta.firmware_range();
        let shown = firmware::display(&version);
        if range.is_open() {
            // No range declared: nothing to check
        } else if range.contains(&version) {
            score += 1;
            matched.push(format!("firmware {shown}"));
        } else {
            warnings.push(format!("firmware {shown} is outside the map's range"));
        }
    }
    Some((score, matched, warnings))
}

/// The model names a map is written for.
pub(crate) fn model_names(map: &DeviceMap) -> impl Iterator<Item = &String> {
    let names = if map.meta.models.is_empty() {
        std::slice::from_ref(&map.meta.model)
    } else {
        map.meta.models.as_slice()
    };
    names.iter()
}

/// Best fit first, then by model.
pub(crate) fn sort(matches: &mut [MapMatch]) {
    matches.sort_by(|a, b| b.score.cmp(&a.score).then(a.model.cmp(&b.model)));
}

/// Checks the maps against the device. `maps` are (path, map).
pub async fn find_maps(session: &mut Session, maps: &[(String, DeviceMap)]) -> MapSearch {
    let candidates: Vec<&(String, DeviceMap)> = maps
        .iter()
        .filter(|(_, m)| !identity_registers(m).is_empty())
        .collect();
    let cache = read_identity(
        session,
        &candidates.iter().map(|(_, m)| m).collect::<Vec<_>>(),
    )
    .await;
    let mut matches: Vec<MapMatch> = candidates
        .iter()
        .filter_map(|(path, map)| {
            let (score, matched, warnings) = score_map(map, &cache)?;
            (score > 0).then(|| MapMatch {
                path: path.clone(),
                vendor: map.meta.vendor.clone(),
                model: map.meta.model.clone(),
                score,
                matched,
                warnings,
            })
        })
        .collect();
    sort(&mut matches);
    MapSearch {
        matches,
        candidates: candidates.len(),
        reads: cache.len(),
    }
}
