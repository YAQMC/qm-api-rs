//! Android 听歌流水上报 (`imusic_tj`)。
//!
//! Android 客户端会在切歌/播放结束时把每首歌的播放时长以 gzip 压缩的 XML
//! 提交到 `stat6.y.qq.com/android/fcgi-bin/imusic_tj`。服务端据此聚合出音响力
//! 今日有效听歌时长、好友榜和听歌档案等统计。本模块只实现这一条写入路径，不读取
//! 任何逐条听歌历史。
//!
//! 调用方应只在真实的播放事件 (切歌/结束) 后调用，并自行控制开关与去重。上报
//! 使用 [`RetryClass::Write`], 传输层不会在结果不明的网络失败后自动重放。

use base64::Engine as _;
use flate2::{read::ZlibDecoder, write::GzEncoder, Compression};
use serde_json::Value;
use std::io::{Read as _, Write as _};
use std::time::{SystemTime, UNIX_EPOCH};

use super::ApiModule;
use crate::context::{merge_cookie_headers, AndroidSession};
use crate::error::{QmError, Result};
use crate::models::play_report::{
    PlayDurationReportRequest, PlayDurationReportResponse, PlayDurationScene,
};
use crate::models::Credential;
use crate::transport::{CancellationToken, HttpBody, HttpMethod, RedirectMode, RetryClass};
use crate::versioning::{Platform, VersionPolicy};
use crate::Device;

/// 移动端听歌流水网关.
pub const PLAY_REPORT_URL: &str = "https://stat6.y.qq.com/android/fcgi-bin/imusic_tj";
/// 响应体上限 (解压前与解压后一致), 防止异常响应占用内存.
pub const MAX_PLAY_REPORT_RESPONSE_BYTES: usize = 64 * 1024;
/// `timekey` 校验盐值, 与 Android 客户端一致.
const TIMEKEY_SALT: &str = "gk2$Lh-&l4#!4iow";
const MAX_VKEY_BYTES: usize = 4096;
const MAX_SINGER_BYTES: usize = 512;
const MAX_FROM_BYTES: usize = 64;
const MAX_REPORTED_SECONDS: u64 = 86_400;

/// 听歌流水上报 API.
#[derive(Clone, Debug)]
pub struct PlayReportApi {
    pub(crate) base: ApiModule,
}

impl PlayReportApi {
    pub(crate) fn new(context: std::sync::Arc<crate::context::ApiContext>) -> Self {
        Self {
            base: ApiModule::new(context),
        }
    }

    /// 上报一首歌的播放流水.
    ///
    /// 需要登录凭证。仅当业务需要时才调用; 失败时调用方可忽略, 不影响本地播放。
    pub async fn report_play_duration(
        &self,
        request: &PlayDurationReportRequest,
        credential: &Credential,
        cancellation: CancellationToken,
    ) -> Result<PlayDurationReportResponse> {
        validate_request(request)?;
        if credential.musicid <= 0 || credential.musickey.is_empty() {
            return Err(QmError::CredentialInvalid(
                "听歌流水上报需要登录凭证".into(),
            ));
        }
        if cancellation.is_cancelled() {
            return Err(QmError::cancelled());
        }
        self.base.context.limiter.acquire().await;

        let session = self
            .base
            .context
            .session_for(Platform::Android, credential)
            .await?;
        if cancellation.is_cancelled() {
            return Err(QmError::cancelled());
        }
        let qimei = self.base.context.get_cached_qimei().await?;
        if cancellation.is_cancelled() {
            return Err(QmError::cancelled());
        }
        let device = self.base.context.device();
        let optime = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let xml = build_play_report_xml(
            request,
            credential,
            &device,
            &session,
            qimei.as_ref(),
            &self.base.context.version_policy,
            optime,
        );
        let body = gzip(xml.as_bytes())?;

        let mut transport_request = crate::TransportRequest::new(HttpMethod::Post, PLAY_REPORT_URL);
        let (headers, cookies) = self.base.context.prepare_http_kwargs(
            Some(credential),
            vec![
                (
                    "User-Agent".into(),
                    self.base
                        .context
                        .version_policy
                        .get_user_agent(Platform::Android, &device),
                ),
                ("Content-Encoding".into(), "gzip".into()),
                ("Host".into(), "stat6.y.qq.com".into()),
                ("Accept".into(), "*/*".into()),
            ],
            Vec::new(),
        );
        transport_request.headers = merge_cookie_headers(headers, cookies);
        transport_request.body = HttpBody::Bytes(body);
        transport_request.retry = RetryClass::Write;
        transport_request.redirects = RedirectMode::FollowValidated;
        transport_request.cancellation = cancellation.clone();
        transport_request.max_response_bytes = Some(MAX_PLAY_REPORT_RESPONSE_BYTES);

        let response = tokio::select! {
            biased;
            _ = cancellation.cancelled() => return Err(QmError::cancelled()),
            result = self.base.context.execute_transport(transport_request) => result?,
        };
        if response.status != 200 {
            return Err(QmError::http(response.status, response.text()));
        }
        decode_response(&response.body)
    }
}

fn validate_request(request: &PlayDurationReportRequest) -> Result<()> {
    if request.song_id <= 0 {
        return Err(QmError::ValueError("song_id must be positive".into()));
    }
    if request.played_seconds == 0 || request.played_seconds > MAX_REPORTED_SECONDS {
        return Err(QmError::ValueError(
            "played_seconds must be between 1 and 86400".into(),
        ));
    }
    if request.vkey.len() > MAX_VKEY_BYTES {
        return Err(QmError::ValueError("vkey is too long".into()));
    }
    if request.co_singer.len() > MAX_SINGER_BYTES {
        return Err(QmError::ValueError("co_singer is too long".into()));
    }
    if request.from.len() > MAX_FROM_BYTES {
        return Err(QmError::ValueError("from is too long".into()));
    }
    Ok(())
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .and_then(|_| encoder.finish())
        .map_err(|_| QmError::Protocol {
            stage: "play-report-encode",
            message: "gzip encoding failed".into(),
        })
}

#[allow(clippy::too_many_arguments)]
fn build_play_report_xml(
    request: &PlayDurationReportRequest,
    credential: &Credential,
    device: &Device,
    session: &AndroidSession,
    qimei: Option<&(String, String)>,
    version_policy: &VersionPolicy,
    optime: i64,
) -> String {
    let user_qq = credential.str_musicid();
    let timekey = crate::utils::calc_md5(&[
        optime.to_string().as_bytes(),
        request.played_seconds.to_string().as_bytes(),
        user_qq.as_bytes(),
        TIMEKEY_SALT.as_bytes(),
    ])
    .to_ascii_uppercase();
    let scene = scene_json(&request.scene);
    let scene_b64 = base64::engine::general_purpose::STANDARD.encode(scene.as_bytes());
    let version = version_policy
        .get_profile(Platform::Android)
        .qimei_app_version
        .clone()
        .unwrap_or_else(|| "20.9.0.8".into());
    let played_ms = request.played_seconds.saturating_mul(1_000);

    let mut item = String::from("<item");
    let mut attr = |name: &str, value: &str| {
        item.push(' ');
        item.push_str(name);
        item.push_str("=\"");
        item.push_str(&escape_xml_attr(value));
        item.push('"');
    };
    attr("cmd", "1");
    attr("optime", &optime.to_string());
    attr("nettype", "1030");
    attr("QQ", &user_qq);
    attr("uid", &session.uid);
    attr("os", &device.version.release);
    attr("model", &device.model);
    attr("version", &version);
    attr("songtype", &request.song_type.to_string());
    attr("playtype", &request.play_type.to_string());
    attr("from", &request.from);
    attr("openstore", "0");
    attr("crytype", "2");
    attr("paytype", "1");
    attr("hijackflag", "1001");
    attr("desktoplyric", "0");
    attr("playdevice", "0");
    attr("playlist_mode", "0");
    attr("outdev", "0");
    attr("url", "16");
    attr("playmode", "1");
    attr("repeat_times", "-1");
    attr("string25", "free");
    attr("string26", "n");
    attr("string29", "0");
    attr("supersound", "5");
    attr("cdn", "");
    attr("cdnip", "");
    attr("hasFirstBuffer", "3");
    attr("filetype", "4");
    attr("err", "0");
    attr("time2", "161");
    attr("issoftdecode", "1");
    attr("component_type", "-1");
    attr("wait_time", "325");
    attr("player_retry", "0");
    attr("audiotime", &request.audio_duration_ms.to_string());
    attr("timekey", &timekey);
    attr("co_singer", &request.co_singer);
    attr("vkey", &request.vkey);
    attr("time", &request.played_seconds.to_string());
    attr("play_duration_mi", &played_ms.to_string());
    attr("errcode", "");
    attr("play_speed", "1.0");
    attr("vip_level", "69632");
    attr("audio_effect", "0:0");
    attr("string27", &scene_b64);
    attr("songid", &request.song_id.to_string());
    attr("singerid", &request.singer_id.to_string());
    attr("fversion", "0");
    attr("buildver", "1");
    item.push_str("/>");

    let comm =
        version_policy.build_comm(Platform::Android, credential, device, qimei, Some(session));
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<root>\r\n");
    if let Value::Object(map) = comm {
        for (key, value) in map {
            xml.push_str("    <");
            xml.push_str(&key);
            xml.push('>');
            xml.push_str(&escape_xml_text(value.as_str().unwrap_or("")));
            xml.push_str("</");
            xml.push_str(&key);
            xml.push_str(">\r\n");
        }
    }
    xml.push_str("    <cid>228</cid>\r\n");
    xml.push_str("    ");
    xml.push_str(&item);
    xml.push_str("\r\n</root>");
    xml
}

fn scene_json(scene: &PlayDurationScene) -> String {
    serde_json::to_string(scene).unwrap_or_else(|_| "{}".into())
}

fn escape_xml_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_xml_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' | '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn decode_response(body: &[u8]) -> Result<PlayDurationReportResponse> {
    let payload = if body.len() > 5 && body[..5] == [0u8; 5] {
        let mut decoder =
            ZlibDecoder::new(&body[5..]).take(MAX_PLAY_REPORT_RESPONSE_BYTES as u64 + 1);
        let mut out = Vec::new();
        decoder
            .read_to_end(&mut out)
            .map_err(|_| QmError::Protocol {
                stage: "play-report-response",
                message: "invalid zlib response body".into(),
            })?;
        if out.len() > MAX_PLAY_REPORT_RESPONSE_BYTES {
            return Err(QmError::Protocol {
                stage: "play-report-response",
                message: "decompressed response exceeds limit".into(),
            });
        }
        out
    } else if body.first() == Some(&b'{') {
        body.to_vec()
    } else {
        return Err(QmError::Protocol {
            stage: "play-report-response",
            message: "unexpected response encoding".into(),
        });
    };
    serde_json::from_slice(&payload).map_err(|_| QmError::Protocol {
        stage: "play-report-response",
        message: "invalid JSON response".into(),
    })
}

#[cfg(test)]
#[path = "play_report_tests.rs"]
mod tests;
