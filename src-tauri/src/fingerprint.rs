//! Guesses which device answered during a scan (issue #218): asks it what
//! it is with Read Device Identification (FC43) and, when a map needs it,
//! Report Server ID (FC17), reads the identity registers of the maps
//! (`mapfind`), and ranks the maps that fit.

use serde::Serialize;

use crate::identify::{self, Answer};
use crate::mapfind::{self, MapMatch};
use crate::mbmap::{DeviceMap, Role};
use crate::modbus::{DeviceIdentity, ModbusError, Session};

/// What a scan found out about a device that answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Probable {
    /// Vendor, product code and revision from FC43, when the device gave them.
    pub identity: Option<String>,
    /// The maps that fit, best first.
    pub matches: Vec<MapMatch>,
}

/// Maps listed at most for one device.
const SHOWN: usize = 5;

/// FC43 objects: vendor name, product code, product name, model name.
const VENDOR: u8 = 0;
const PRODUCTS: [u8; 3] = [1, 4, 5];

/// Lower case letters and digits only: "Carlo Gavazzi" and "CARLO-GAVAZZI"
/// are the same.
fn normal(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Whether two vendor names are the same maker, one possibly longer
/// ("Schneider" and "Schneider Electric").
fn same_vendor(a: &str, b: &str) -> bool {
    let (a, b) = (normal(a), normal(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// How well a product text names one of the map's models: 4 when it is the
/// model, 2 when one contains the other (at least 4 characters), else 0.
fn product_score(map: &DeviceMap, product: &str) -> u32 {
    let p = normal(product);
    if p.is_empty() {
        return 0;
    }
    mapfind::model_names(map)
        .map(|m| {
            let m = normal(m);
            if m.is_empty() {
                0
            } else if m == p {
                4
            } else if (m.len() >= 4 && p.contains(&m)) || (p.len() >= 4 && m.contains(&p)) {
                2
            } else {
                0
            }
        })
        .max()
        .unwrap_or(0)
}

fn object(objects: &[(u8, String)], id: u8) -> Option<&str> {
    objects
        .iter()
        .find(|(o, _)| *o == id)
        .map(|(_, v)| v.trim_end_matches(['\0', ' ']).trim())
        .filter(|v| !v.is_empty())
}

/// Vendor, product code and revision, as one line.
fn identity_text(objects: &[(u8, String)]) -> Option<String> {
    let text = (0..=2)
        .filter_map(|id| object(objects, id))
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then_some(text)
}

/// How well a map fits the FC43 objects and FC17 data, with what matched;
/// `None` when the map's `identify` block names another model.
fn score_answers(
    map: &DeviceMap,
    objects: Option<&[(u8, String)]>,
    server_id: Option<&[u8]>,
) -> Option<(u32, Vec<String>)> {
    let mut score = 0;
    let mut matched = Vec::new();
    let mut model_found = false;
    if let Some(block) = &map.meta.identify {
        let answer = if block.function == 17 {
            server_id.map(|d| Answer::ServerId(d.to_vec()))
        } else {
            objects.map(|o| Answer::Objects(o.to_vec()))
        };
        if let Some(answer) = answer {
            for (role, value) in identify::roles(block, &answer) {
                if role != Role::Model {
                    continue;
                }
                if !mapfind::model_names(map).any(|n| n.trim().eq_ignore_ascii_case(value.trim())) {
                    return None;
                }
                score += 5;
                matched.push(format!("model {value} (FC{})", block.function));
                model_found = true;
            }
        }
    }
    if let Some(objects) = objects {
        if let Some(vendor) = object(objects, VENDOR)
            && same_vendor(&map.meta.vendor, vendor)
        {
            score += 1;
            matched.push(format!("vendor {vendor}"));
        }
        if !model_found
            && let Some((points, product)) = PRODUCTS
                .iter()
                .filter_map(|&id| object(objects, id))
                .map(|p| (product_score(map, p), p))
                .max_by_key(|(points, _)| *points)
            && points > 0
        {
            score += points;
            matched.push(format!("product {product}"));
        }
    }
    Some((score, matched))
}

fn pairs(identity: DeviceIdentity) -> Vec<(u8, String)> {
    identity
        .objects
        .into_iter()
        .map(|o| (o.id, o.value))
        .collect()
}

/// The FC43 objects at `level`, or the basic ones when the device refuses
/// that level.
async fn device_objects(session: &mut Session, level: u8) -> Option<Vec<(u8, String)>> {
    match session.read_device_id(level).await {
        Ok(identity) => Some(pairs(identity)),
        Err(ModbusError::Exception { .. }) if level > 1 => {
            session.read_device_id(1).await.ok().map(pairs)
        }
        Err(_) => None,
    }
}

/// Asks the device on the session's unit ID what it is and checks the maps
/// against it. `None` when nothing was learnt. Identity registers are read
/// only for the maps of the vendor the device names, or for every map when
/// it names none of theirs.
pub async fn fingerprint(session: &mut Session, maps: &[(String, DeviceMap)]) -> Option<Probable> {
    let blocks = || maps.iter().filter_map(|(_, m)| m.meta.identify.as_ref());
    let level = blocks()
        .filter(|b| b.function == 43)
        .map(identify::level)
        .max()
        .unwrap_or(1);
    let objects = device_objects(session, level).await;
    let server_id = if blocks().any(|b| b.function == 17) {
        session.read_server_id().await.ok()
    } else {
        None
    };

    let vendor = objects.as_deref().and_then(|o| object(o, VENDOR));
    let of_vendor: Vec<&DeviceMap> = maps
        .iter()
        .map(|(_, m)| m)
        .filter(|m| vendor.is_some_and(|v| same_vendor(&m.meta.vendor, v)))
        .collect();
    let readings = if of_vendor.is_empty() {
        mapfind::read_identity(session, &maps.iter().map(|(_, m)| m).collect::<Vec<_>>()).await
    } else {
        mapfind::read_identity(session, &of_vendor).await
    };

    let mut matches = Vec::new();
    for (path, map) in maps {
        let Some((mut score, mut matched)) =
            score_answers(map, objects.as_deref(), server_id.as_deref())
        else {
            continue;
        };
        let Some((points, more, warnings)) = mapfind::score_map(map, &readings) else {
            continue;
        };
        score += points;
        matched.extend(more);
        // The vendor alone does not single out a device.
        if score < 2 {
            continue;
        }
        matches.push(MapMatch {
            path: path.clone(),
            vendor: map.meta.vendor.clone(),
            model: map.meta.model.clone(),
            score,
            matched,
            warnings,
        });
    }
    mapfind::sort(&mut matches);
    matches.truncate(SHOWN);

    let identity = objects.as_deref().and_then(identity_text);
    (identity.is_some() || !matches.is_empty()).then_some(Probable { identity, matches })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> DeviceMap {
        crate::mbmap::parse(text.as_bytes()).map.unwrap()
    }

    fn objects(list: &[(u8, &str)]) -> Vec<(u8, String)> {
        list.iter().map(|(id, v)| (*id, (*v).to_string())).collect()
    }

    #[test]
    fn vendor_names_match_loosely() {
        assert!(same_vendor("Schneider Electric", "SCHNEIDER"));
        assert!(same_vendor("Carlo Gavazzi", "carlo-gavazzi"));
        assert!(!same_vendor("ABB", "Siemens"));
        assert!(!same_vendor("", "Siemens"));
    }

    #[test]
    fn fc43_product_code_names_the_model() {
        let m = map(r#"{"mbmap": 2, "vendor": "Siemens", "model": "PAC3200", "registers": []}"#);
        let o = objects(&[(0, "Siemens AG"), (1, "PAC3200 "), (2, "V2.4")]);
        let (score, matched) = score_answers(&m, Some(&o), None).unwrap();
        assert_eq!(score, 5);
        assert_eq!(matched, ["vendor Siemens AG", "product PAC3200"]);
        assert_eq!(
            identity_text(&o).as_deref(),
            Some("Siemens AG PAC3200 V2.4")
        );

        // A longer product text that contains the model counts less
        let o = objects(&[(4, "SENTRON PAC3200 meter")]);
        assert_eq!(score_answers(&m, Some(&o), None).unwrap().0, 2);

        // Another vendor and product: nothing
        let o = objects(&[(0, "ABB"), (1, "M4M")]);
        assert_eq!(score_answers(&m, Some(&o), None).unwrap().0, 0);
    }

    #[test]
    fn identify_block_matches_or_rules_out() {
        let m = map(
            r#"{"mbmap": 2, "vendor": "Lovato", "model": "DMG610", "registers": [],
                "enums": {"codes": {"65": "DMG610", "66": "DMG700"}},
                "identify": {"function": 17, "fields": [
                  {"name": "Type", "offset": 0, "type": "uint8", "role": "model", "enum": "codes"}]}}"#,
        );
        let (score, matched) = score_answers(&m, None, Some(&[0x41, 0xFF])).unwrap();
        assert_eq!(score, 5);
        assert_eq!(matched, ["model DMG610 (FC17)"]);
        assert!(score_answers(&m, None, Some(&[0x42, 0xFF])).is_none());
        // No answer: nothing known, nothing ruled out
        assert_eq!(score_answers(&m, None, None), Some((0, vec![])));
    }
}
