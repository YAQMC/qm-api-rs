use super::*;
use crate::{
    ApiTransport, Client, Credential, Device, HttpBody, Platform, RetryClass, TransportRequest,
    TransportResponse,
};
use flate2::write::ZlibEncoder;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Fixture {
    stat_requests: Mutex<Vec<RecordedStatRequest>>,
    response: Mutex<Option<Vec<u8>>>,
}

struct RecordedStatRequest {
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    retry: RetryClass,
    max_response_bytes: Option<usize>,
}

#[async_trait::async_trait]
impl ApiTransport for Fixture {
    async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
        if request.url.ends_with("/musicu.fcg") {
            return Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: Vec::new(),
                body: serde_json::to_vec(&json!({
                    "code": 0,
                    "req_0": {
                        "code": 0,
                        "data": {"session": {"uid": "session-uid", "sid": "session-sid"}}
                    }
                }))
                .unwrap(),
            });
        }
        let HttpBody::Bytes(body) = request.body else {
            panic!("expected gzip byte body");
        };
        self.stat_requests
            .lock()
            .unwrap()
            .push(RecordedStatRequest {
                url: request.url.clone(),
                headers: request.headers.clone(),
                body,
                retry: request.retry,
                max_response_bytes: request.max_response_bytes,
            });
        let body = self
            .response
            .lock()
            .unwrap()
            .take()
            .expect("unexpected extra stat request");
        Ok(TransportResponse {
            status: 200,
            final_url: request.url,
            headers: Vec::new(),
            body,
        })
    }
}

fn credential() -> Credential {
    Credential {
        musicid: 10001,
        str_musicid: "10001".into(),
        musickey: "synthetic-key".into(),
        login_type: 2,
        ..Default::default()
    }
}

fn encoded_response(value: Value) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(serde_json::to_string(&value).unwrap().as_bytes())
        .unwrap();
    let compressed = encoder.finish().unwrap();
    let mut body = vec![0_u8; 5];
    body.extend_from_slice(&compressed);
    body
}

fn client() -> (Client, Arc<Fixture>) {
    let fixture = Arc::new(Fixture {
        response: Mutex::new(Some(encoded_response(json!({"code": 0, "msg": "ok"})))),
        ..Default::default()
    });
    let client =
        Client::new_with_transport(Some(credential()), Some(Platform::Android), fixture.clone());
    let mut device = Device::random();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    device.qimei = Some("fresh-q16".into());
    device.qimei36 = Some("fresh-q36".into());
    device.qimei_save_time = Some(now);
    device.model = "Pixel Fixture".into();
    device.version.release = "15".into();
    client.context().set_device(device);
    (client, fixture)
}

fn request() -> PlayDurationReportRequest {
    let mut request = PlayDurationReportRequest::new(97_773, 60, 269_000);
    request.vkey = "vkey-fixture".into();
    request.singer_id = 4558;
    request.co_singer = "周杰伦".into();
    request
}

fn attr(xml: &str, name: &str) -> String {
    let needle = format!(" {name}=\"");
    let start = xml
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {name}"))
        + needle.len();
    let end = xml[start..].find('"').unwrap() + start;
    xml[start..end].to_string()
}

#[tokio::test]
async fn report_posts_gzip_xml_to_android_stat_gateway() {
    let (client, fixture) = client();
    let response = client
        .play_report
        .report_play_duration(&request(), &credential(), CancellationToken::new())
        .await
        .unwrap();
    assert!(response.is_success());

    let requests = fixture.stat_requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let recorded = &requests[0];
    assert_eq!(recorded.url, PLAY_REPORT_URL);
    assert_eq!(recorded.retry, RetryClass::Write);
    assert_eq!(
        recorded.max_response_bytes,
        Some(MAX_PLAY_REPORT_RESPONSE_BYTES)
    );
    let header = |name: &str| {
        recorded
            .headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(header("Content-Encoding"), Some("gzip"));
    assert_eq!(header("Host"), Some("stat6.y.qq.com"));
    assert_eq!(header("Accept"), Some("*/*"));
    assert!(header("User-Agent").unwrap().starts_with("QQMusic "));
    let cookie = header("Cookie").expect("Cookie");
    assert!(cookie.contains("uin=10001"), "{cookie}");
    assert!(cookie.contains("qqmusic_uin=10001"), "{cookie}");
    assert!(cookie.contains("qm_keyst=synthetic-key"), "{cookie}");
    assert!(cookie.contains("qqmusic_key=synthetic-key"), "{cookie}");

    let mut decoder = flate2::read::GzDecoder::new(recorded.body.as_slice());
    let mut xml = String::new();
    decoder.read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<root>"));
    assert!(xml.contains("<qq>10001</qq>"));
    assert!(xml.contains("<uid>session-uid</uid>"));
    assert!(xml.contains("<sid>session-sid</sid>"));
    assert!(xml.contains("<cid>228</cid>"));
    assert!(xml.contains("<item cmd=\"1\""));

    assert_eq!(attr(&xml, "songid"), "97773");
    assert_eq!(attr(&xml, "songtype"), "0");
    assert_eq!(attr(&xml, "time"), "60");
    assert_eq!(attr(&xml, "play_duration_mi"), "60000");
    assert_eq!(attr(&xml, "audiotime"), "269000");
    assert_eq!(attr(&xml, "vkey"), "vkey-fixture");
    assert_eq!(attr(&xml, "co_singer"), "周杰伦");
    assert_eq!(attr(&xml, "singerid"), "4558");
    assert_eq!(attr(&xml, "model"), "Pixel Fixture");

    let optime = attr(&xml, "optime");
    let expected_timekey =
        crate::utils::calc_md5(&[optime.as_bytes(), b"60", b"10001", b"gk2$Lh-&l4#!4iow"])
            .to_ascii_uppercase();
    assert_eq!(attr(&xml, "timekey"), expected_timekey);

    let scene: Value = serde_json::from_slice(
        &base64::engine::general_purpose::STANDARD
            .decode(attr(&xml, "string27"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(scene["screen_on"], 1);
    assert_eq!(scene["app_in"], 1);
    assert_eq!(scene["app_time"], 60);
    assert_eq!(scene["playpage_time"], 24);
    assert!(scene.get("tag_id").is_none());
    assert!(scene.get("start_playtype").is_none());
}

#[tokio::test]
async fn report_requires_credential_and_valid_fields_before_network() {
    let (client, fixture) = client();
    let error = client
        .play_report
        .report_play_duration(&request(), &Credential::default(), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::CredentialInvalid(_)));

    let mut invalid = request();
    invalid.song_id = 0;
    let error = client
        .play_report
        .report_play_duration(&invalid, &credential(), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::ValueError(_)));

    let mut zero = request();
    zero.played_seconds = 0;
    let error = client
        .play_report
        .report_play_duration(&zero, &credential(), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::ValueError(_)));

    assert!(fixture.stat_requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn report_returns_nonzero_business_code_without_mapping() {
    let (client, fixture) = client();
    *fixture.response.lock().unwrap() =
        Some(encoded_response(json!({"code": 17, "errmsg": "busy"})));
    let response = client
        .play_report
        .report_play_duration(&request(), &credential(), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(response.code, 17);
    assert_eq!(response.msg, "busy");
    assert!(!response.is_success());
}

#[tokio::test]
async fn report_rejects_unexpected_response_encoding() {
    let (client, fixture) = client();
    *fixture.response.lock().unwrap() = Some(b"plain text".to_vec());
    let error = client
        .play_report
        .report_play_duration(&request(), &credential(), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::Protocol { .. }));
}
