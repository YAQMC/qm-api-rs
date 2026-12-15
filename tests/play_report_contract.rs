use async_trait::async_trait;
use flate2::{read::GzDecoder, write::ZlibEncoder, Compression};
use qqmusic_api::models::play_report::PlayDurationReportRequest;
use qqmusic_api::modules::play_report::{MAX_PLAY_REPORT_RESPONSE_BYTES, PLAY_REPORT_URL};
use qqmusic_api::{
    ApiTransport, CancellationToken, Client, Credential, Device, HttpBody, HttpMethod, Platform,
    QmError, Result, RetryClass, TransportRequest, TransportResponse,
};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

struct Recorded {
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    retry: RetryClass,
    max_response_bytes: Option<usize>,
}

#[derive(Default)]
struct Fixture {
    stat_requests: Mutex<Vec<Recorded>>,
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

#[async_trait]
impl ApiTransport for Fixture {
    async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
        if request.url.ends_with("/musicu.fcg") {
            return Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: vec![],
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
        assert_eq!(request.method, HttpMethod::Post);
        let HttpBody::Bytes(body) = request.body else {
            panic!("expected gzip byte body");
        };
        self.stat_requests.lock().unwrap().push(Recorded {
            url: request.url.clone(),
            headers: request.headers.clone(),
            body,
            retry: request.retry,
            max_response_bytes: request.max_response_bytes,
        });
        Ok(TransportResponse {
            status: 200,
            final_url: request.url,
            headers: vec![],
            body: encoded_response(json!({"code": 0, "msg": "ok"})),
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

fn client() -> (Client, Arc<Fixture>) {
    let fixture = Arc::new(Fixture::default());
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
    client.context().set_device(device);
    (client, fixture)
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
async fn public_api_reports_gzip_xml_and_decodes_receipt() {
    let (client, fixture) = client();
    let mut request = PlayDurationReportRequest::new(97_773, 60, 269_000);
    request.vkey = "vkey-fixture".into();
    request.singer_id = 4558;
    request.co_singer = "周杰伦".into();
    let response = client
        .play_report
        .report_play_duration(&request, &credential(), CancellationToken::new())
        .await
        .unwrap();
    assert!(response.is_success());
    assert_eq!(response.code, 0);

    let requests = fixture.stat_requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let recorded = &requests[0];
    assert_eq!(recorded.url, PLAY_REPORT_URL);
    assert_eq!(recorded.retry, RetryClass::Write);
    assert_eq!(
        recorded.max_response_bytes,
        Some(MAX_PLAY_REPORT_RESPONSE_BYTES)
    );
    assert!(recorded
        .headers
        .iter()
        .any(|(key, value)| key.eq_ignore_ascii_case("Content-Encoding") && value == "gzip"));

    let mut decoder = GzDecoder::new(recorded.body.as_slice());
    let mut xml = String::new();
    decoder.read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<root>"));
    assert!(xml.contains("<cid>228</cid>"));
    assert_eq!(attr(&xml, "songid"), "97773");
    assert_eq!(attr(&xml, "time"), "60");
    assert_eq!(attr(&xml, "play_duration_mi"), "60000");
    assert_eq!(attr(&xml, "audiotime"), "269000");
    assert_eq!(attr(&xml, "vkey"), "vkey-fixture");
    assert_eq!(attr(&xml, "co_singer"), "周杰伦");
}

#[tokio::test]
async fn public_api_requires_login_before_network() {
    let (client, fixture) = client();
    let request = PlayDurationReportRequest::new(97_773, 60, 269_000);
    let error = client
        .play_report
        .report_play_duration(&request, &Credential::default(), CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::CredentialInvalid(_)));
    assert!(fixture.stat_requests.lock().unwrap().is_empty());
}
