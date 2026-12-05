//! QIMEI 获取与加密 (对应 Python 端 `utils/qimei.py`).
//!
//! Android 平台的 `comm` 参数需要携带 `QIMEI36` 指纹, 通过
//! `api.tencentmusic.com` 的 tRPC 代理申请. 请求负载使用 RSA (PKCS1v15)
//! 与 AES-128-CBC 加密.

use base64::Engine;
use rand::Rng;
use rsa::PublicKey;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{QmError, Result as QmResult};
use crate::utils::calc_md5;
use crate::Device;

const PUBLIC_KEY: &str = r#"-----BEGIN PUBLIC KEY-----
MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDEIxgwoutfwoJxcGQeedgP7FG9qaIuS0qzfR8gWkrkTZKM2iWHn2ajQpBRZjMSoSf6+KJGvar2ORhBfpDXyVtZCKpqLQ+FLkpncClKVIrBwv6PHyUvuCb0rIarmgDnzkfQAqVufEtR64iazGDKatvJ9y6B9NMbHddGSAUmRTCrHQIDAQAB
-----END PUBLIC KEY-----"#;
const SECRET: &str = "ZdJqM15EeO2zWc08";
const APP_KEY: &str = "0AND0HD6FE4HY80F";
const CHANNEL_ID: &str = "10003505";
const PACKAGE_ID: &str = "com.tencent.qqmusic";
const DEVICE_TOKEN_KEY: &[u8] = b"lvcwmSYVr2Axv1gn";
const DEVICE_TOKEN_IV: &[u8] = b"Zs0ntDqG2jyhKN0c";

type QimeiHttpRequest = (i64, Vec<(String, String)>, Value);

/// RSA PKCS1v15 加密.
pub fn rsa_encrypt(content: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use rsa::pkcs8::DecodePublicKey;
    // `der` crate 的 PEM 解析对换行较严格, 这里手动剥壳后按 DER 解析.
    let body = PUBLIC_KEY
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<String>();
    let der = base64::engine::general_purpose::STANDARD.decode(body)?;
    let key = PublicKey::from_public_key_der(&der)?;
    Ok(key.pkcs1v15_encrypt(content)?)
}

/// AES-128-CBC 加密 (PKCS7 填充).
pub fn aes_encrypt_with_iv(
    key: &[u8],
    iv: &[u8],
    content: &[u8],
) -> Result<Vec<u8>, cbc::cipher::InvalidLength> {
    use cbc::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
    let cipher = cbc::Encryptor::<aes::Aes128>::new_from_slices(key, iv)?;
    Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(content))
}

/// AES-128-CBC 加密 (key 与 IV 相同, PKCS7 填充).
pub fn aes_encrypt(key: &[u8], content: &[u8]) -> Result<Vec<u8>, cbc::cipher::InvalidLength> {
    aes_encrypt_with_iv(key, key, content)
}

/// 根据 Android ID 计算 QIMEI 设备安全字段 `oz`.
pub fn calc_device_oz(android_id: &str) -> QmResult<String> {
    let encrypted = aes_encrypt_with_iv(DEVICE_TOKEN_KEY, DEVICE_TOKEN_IV, android_id.as_bytes())
        .map_err(|error| {
        QmError::Other(format!("QIMEI device oz encryption failed: {error}"))
    })?;
    Ok(base64::engine::general_purpose::STANDARD.encode(encrypted))
}

/// 根据设备型号计算 QIMEI 设备安全字段 `oo`.
pub fn calc_device_oo(model: &str) -> QmResult<String> {
    let encrypted = aes_encrypt_with_iv(DEVICE_TOKEN_KEY, DEVICE_TOKEN_IV, model.as_bytes())
        .map_err(|error| QmError::Other(format!("QIMEI device oo encryption failed: {error}")))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(encrypted))
}

/// 根据 Android ID 生成稳定且属于私网的 IPv4 地址.
pub fn private_ip_for_device(android_id: &str) -> String {
    let digest = calc_md5(&[android_id.as_bytes()]);
    let bytes = (0..digest.len())
        .step_by(2)
        .filter_map(|index| u8::from_str_radix(&digest[index..index + 2], 16).ok())
        .collect::<Vec<_>>();
    if bytes.len() < 2 {
        return "192.168.0.2".into();
    }
    format!("192.168.{}.{}", bytes[0], bytes[1] % 253 + 2)
}

/// 将 Unix 秒转换为 UTC 的 (年, 月, 日, 时, 分, 秒).
fn utc_from_secs(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let h = sod / 3600;
    let mi = (sod % 3600) / 60;
    let s = sod % 60;
    (y, m, d, h as u32, mi as u32, s as u32)
}

/// Howard Hinnant 的 days -> (y, m, d) 算法.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d as u32)
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// 随机生成灯塔 ID.
pub fn random_beacon_id() -> String {
    let mut rng = rand::thread_rng();
    let (y, m, _, _, _, _) = utc_from_secs(now_secs());
    let time_month = format!("{y}-{m:02}-01");
    let rand1: u64 = rng.gen_range(100000..999999);
    let rand2: u64 = rng.gen_range(100000000..999999999);

    let mut beacon_id = String::new();
    for i in 1..=40 {
        match i {
            1 | 2 | 13 | 14 | 17 | 18 | 21 | 22 | 25 | 26 | 29 | 30 | 33 | 34 | 37 | 38 => {
                beacon_id.push_str(&format!("k{i}:{time_month}{rand1}.{rand2}"));
            }
            3 => beacon_id.push_str("k3:0000000000000000"),
            4 => beacon_id.push_str(&format!("k4:{}", rand_hex_from(1..16, 16))),
            _ => beacon_id.push_str(&format!("k{i}:{}", rng.gen_range(0..9999))),
        }
        beacon_id.push(';');
    }
    beacon_id
}

fn rand_hex(n: usize) -> String {
    rand_hex_from(0..16, n)
}

fn rand_hex_from(range: std::ops::Range<u8>, n: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..n)
        .map(|_| format!("{:x}", rng.gen_range(range.clone())))
        .collect()
}

/// 根据设备信息随机生成 QIMEI 请求负载.
///
/// 安全字段必须和使用它的 Android ID、型号及生产信息保持一致。若这些字段
/// 彼此矛盾，服务端会将请求视为不同设备，进而降低游客/登录会话的稳定性。
pub fn random_payload_by_device(
    device: &Device,
    version: &str,
    sdk_version: &str,
) -> QmResult<Value> {
    let mut rng = rand::thread_rng();
    let fixed_rand: i64 = rng.gen_range(0..14400);
    let (y, m, d, h, mi, s) = utc_from_secs(now_secs() - fixed_rand);
    let reserved = json!({
        "harmony": if device.vendor_os_name.to_ascii_lowercase().starts_with("harmonyos") { "1" } else { "0" },
        "clone": "0",
        "containe": "",
        "oz": calc_device_oz(&device.android_id)?,
        "oo": calc_device_oo(&device.model)?,
        "kelong": "0",
        "ip": private_ip_for_device(&device.android_id),
        "uptimes": format!("{y}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}"),
        "multiUser": "0",
        "bod": device.board,
        "brd": device.brand,
        "dv": device.device,
        "firstLevel": device.first_api_level.to_string(),
        "manufact": if device.manufacturer.is_empty() { device.brand.clone() } else { device.manufacturer.clone() },
        "name": device.product,
        "host": device.host,
        "kernel": device.proc_version,
        "pre": "0",
        "av": version,
        "ch": "",
    });
    Ok(json!({
        "androidId": device.android_id,
        "platformId": 1,
        "appKey": APP_KEY,
        "appVersion": version,
        "beaconIdSrc": random_beacon_id(),
        "brand": device.brand,
        "channelId": CHANNEL_ID,
        "cid": "",
        "imei": device.imei,
        "imsi": "",
        "mac": "",
        "model": device.model,
        "networkType": "wifi",
        "oaid": "",
        "osVersion": format!("Android {},level {}", device.version.release, device.version.sdk),
        "qimei": "",
        "qimei36": "",
        "sdkVersion": sdk_version,
        "targetSdkVersion": "30",
        "audit": "",
        "userId": "{}",
        "packageId": PACKAGE_ID,
        "deviceType": "Phone",
        "sdkName": "",
        "reserved": reserved.to_string(),
    }))
}

/// 构建 QIMEI 请求头和请求体.
pub fn build_qimei_request(
    device: &Device,
    version: &str,
    sdk_version: &str,
) -> QmResult<QimeiHttpRequest> {
    let payload = random_payload_by_device(device, version, sdk_version)?;
    let crypt_key = rand_hex(16);
    let nonce = rand_hex(16);
    let ts = now_secs();

    let b64 = base64::engine::general_purpose::STANDARD;
    let key = b64.encode(
        rsa_encrypt(crypt_key.as_bytes())
            .map_err(|e| QmError::Other(format!("QIMEI RSA encrypt failed: {e}")))?,
    );
    let params = b64.encode(
        aes_encrypt(crypt_key.as_bytes(), payload.to_string().as_bytes())
            .map_err(|e| QmError::Other(format!("QIMEI AES encrypt failed: {e}")))?,
    );
    let extra = format!("{{\"appKey\":\"{APP_KEY}\"}}");
    let req_sign = calc_md5(&[
        key.as_bytes(),
        params.as_bytes(),
        format!("{}", ts * 1000).as_bytes(),
        nonce.as_bytes(),
        SECRET.as_bytes(),
        extra.as_bytes(),
    ]);

    let header_sign = calc_md5(&[
        b"qimei_qq_androidpzAuCmaFAaFaHrdakPjLIEqKrGnSOOvH",
        format!("{ts}").as_bytes(),
    ]);

    let headers = vec![
        ("Host".to_string(), "api.tencentmusic.com".to_string()),
        ("method".to_string(), "GetQimei".to_string()),
        (
            "service".to_string(),
            "trpc.tme_datasvr.qimeiproxy.QimeiProxy".to_string(),
        ),
        ("appid".to_string(), "qimei_qq_android".to_string()),
        ("sign".to_string(), header_sign),
        ("user-agent".to_string(), "QQMusic".to_string()),
        ("timestamp".to_string(), ts.to_string()),
    ];

    let request_json = json!({
        "app": 0,
        "os": 1,
        "qimeiParams": {
            "key": key,
            "params": params,
            "time": ts.to_string(),
            "nonce": nonce,
            "sign": req_sign,
            "extra": extra,
        },
    });
    Ok((ts, headers, request_json))
}

/// 解析 QIMEI 响应.
pub fn parse_qimei_response(body: &str) -> Option<(String, String)> {
    let outer: Value = serde_json::from_str(body).ok()?;
    let data_str = outer.get("data")?.as_str()?;
    let inner: Value = serde_json::from_str(data_str).ok()?;
    let data = inner.get("data")?;
    let q16 = data.get("q16")?.as_str()?;
    let q36 = data.get("q36")?.as_str()?;
    Some((q16.to_string(), q36.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsa_encryption_preserves_the_qimei_block_size_and_payload_limit() {
        let first = rsa_encrypt(b"0123456789abcdef").expect("16-byte AES key");
        let second = rsa_encrypt(b"0123456789abcdef").expect("16-byte AES key");
        assert_eq!(first.len(), 128);
        assert_eq!(second.len(), 128);
        assert_ne!(first, second, "PKCS1v15 padding must be randomized");
        assert_eq!(
            rsa_encrypt(&[b'x'; 117]).expect("maximum payload").len(),
            128
        );
        assert!(rsa_encrypt(&[b'x'; 118]).is_err());
    }

    #[test]
    fn build_qimei_request_propagates_crypto_as_result() {
        let device = Device::random();
        let (ts, headers, body) = build_qimei_request(&device, "20.9.0.8", "1.2.13.6")
            .expect("crypto should succeed for a random 16-byte AES key");
        assert!(ts > 0);
        assert!(headers.iter().any(|(k, _)| k == "sign"));
        assert!(body.get("qimeiParams").is_some());
        assert!(body["qimeiParams"]["key"].as_str().unwrap().len() > 8);
        assert!(body["qimeiParams"]["params"].as_str().unwrap().len() > 8);
    }

    #[test]
    fn device_fields_are_consistent_and_stable() {
        let device = Device::with_profile(crate::DeviceProfile::Xiaomi, Some(7));
        let first = random_payload_by_device(&device, "20.9.0.8", "1.2.13.6").unwrap();
        let second = random_payload_by_device(&device, "20.9.0.8", "1.2.13.6").unwrap();
        let first_reserved: Value =
            serde_json::from_str(first["reserved"].as_str().unwrap()).unwrap();
        let second_reserved: Value =
            serde_json::from_str(second["reserved"].as_str().unwrap()).unwrap();

        assert_eq!(first_reserved["ip"], second_reserved["ip"]);
        assert_eq!(
            first_reserved["oz"],
            calc_device_oz(&device.android_id).unwrap()
        );
        assert_eq!(first_reserved["oo"], calc_device_oo(&device.model).unwrap());
        assert_eq!(first_reserved["bod"], device.board);
        assert_eq!(first_reserved["brd"], device.brand);
        assert_eq!(first_reserved["name"], device.product);
        assert_eq!(first_reserved["manufact"], device.manufacturer);
        assert_eq!(first_reserved["av"], "20.9.0.8");
        assert_eq!(first["targetSdkVersion"], "30");
        assert_eq!(first["appVersion"], "20.9.0.8");
    }

    #[test]
    fn parse_qimei_response_reads_q16_q36() {
        let body = r#"{"data":"{\"data\":{\"q16\":\"abc\",\"q36\":\"def\"}}"}"#;
        assert_eq!(
            parse_qimei_response(body),
            Some(("abc".into(), "def".into()))
        );
    }
}
