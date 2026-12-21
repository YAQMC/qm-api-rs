//! 登录相关业务接口 (对应 Python 端 `modules/login.py`).

use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

/// Non-sensitive progress events emitted by the mobile QR login transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileLoginEvent {
    Connected,
    Subscribed,
    Scanned,
    CredentialsParsed,
    Exchanging,
    Exchanged,
    Refused,
    Expired,
    Failure { code: Option<i64> },
}

use super::ApiModule;
use crate::context::RequestOptions;
use crate::error::{QmError, Result};
use crate::models::login::*;
use crate::models::Credential;
use crate::reply::CgiReply;
use crate::transport::{HttpMethod, RedirectMode, RetryClass};
use crate::utils::hash33;
use crate::versioning::Platform;

/// WeChat Music application id used by the desktop authorization-code exchange.
pub(crate) const WECHAT_MUSIC_APP_ID: &str = "wx48db31d50e334801";

/// Wire shape of one OAuth authorization-code exchange.
///
/// The library owns `module`/`method`/`param`/`comm`; callers own transport,
/// retry policy, cookies and login-attempt ownership. This keeps the upstream
/// CGI contract in one place instead of duplicating literals per host.
#[derive(Clone, PartialEq)]
pub(crate) struct OAuthCodeExchangeRequest {
    pub module: &'static str,
    pub method: &'static str,
    pub param: Value,
    pub comm: Value,
}

impl std::fmt::Debug for OAuthCodeExchangeRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthCodeExchangeRequest")
            .field("module", &self.module)
            .field("method", &self.method)
            .finish_non_exhaustive()
    }
}

/// Build the authorization-code exchange request for QQ or WeChat desktop OAuth.
///
/// `gtk` is included only when the caller already resolved the csrf token for
/// the current cookie jar; omitting it preserves the existing payload shape.
pub(crate) fn build_oauth_code_exchange_request(
    provider: OAuthLoginProvider,
    code: &str,
    gtk: Option<u32>,
) -> OAuthCodeExchangeRequest {
    let (module, method, param, login_type) = match provider {
        OAuthLoginProvider::Qq => (
            "QQConnectLogin.LoginServer",
            "QQLogin",
            json!({ "code": code }),
            2,
        ),
        OAuthLoginProvider::Wechat => (
            "music.login.LoginServer",
            "Login",
            json!({ "code": code, "strAppid": WECHAT_MUSIC_APP_ID }),
            1,
        ),
    };
    let mut comm = json!({
        "platform": "yqq",
        "ct": 24,
        "cv": 0,
        "tmeLoginType": login_type,
    });
    if let Some(gtk) = gtk {
        comm["g_tk"] = json!(gtk);
    }
    OAuthCodeExchangeRequest {
        module,
        method,
        param,
        comm,
    }
}

/// Decode the `data` object of a login exchange into a [`Credential`].
///
/// Handles the alternate wire spellings used by the desktop exchange
/// (`uin`, `musicKey`) so callers never re-declare the response contract.
pub(crate) fn credential_from_login_data(data: &Value) -> Result<Credential> {
    let mut credential: Credential = serde_json::from_value(data.clone())?;
    if credential.str_musicid.is_empty() && credential.musicid == 0 {
        if let Some(uin) = string_field(data, "uin") {
            credential.str_musicid = uin;
        }
    }
    if credential.musickey.is_empty() {
        if let Some(music_key) = string_field(data, "musicKey") {
            credential.musickey = music_key;
        }
    }
    Ok(credential)
}

fn string_field(data: &Value, key: &str) -> Option<String> {
    match data.get(key)? {
        Value::String(value) if !value.is_empty() => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn extract_quoted(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = args.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            let mut s = String::new();
            while let Some(&n) = chars.peek() {
                if n == '\\' {
                    chars.next();
                    if let Some(escaped) = chars.next() {
                        s.push(escaped);
                    }
                } else if n == '\'' {
                    chars.next();
                    break;
                } else {
                    s.push(n);
                    chars.next();
                }
            }
            out.push(s);
        }
    }
    out
}

/// 登录相关的 API.
#[derive(Clone, Debug)]
pub struct LoginApi {
    pub(crate) base: ApiModule,
}

impl LoginApi {
    pub(crate) fn new(context: std::sync::Arc<crate::context::ApiContext>) -> Self {
        LoginApi {
            base: ApiModule::new(context),
        }
    }

    fn validate_result(reply: crate::reply::CgiReply<Value>) -> Result<Credential> {
        let CgiReply { code, data } = reply;
        match code {
            0 => serde_json::from_value(data).map_err(QmError::from),
            1000 | 104401 | 104400 => Err(QmError::CredentialExpired(format!(
                "登录鉴权参数无效或已过期 (code {code})"
            ))),
            20261 => Err(QmError::Login {
                message: "登录参数错误".into(),
                code,
            }),
            20271 => Err(QmError::Login {
                message: "验证码错误".into(),
                code,
            }),
            20272 => Err(QmError::Login {
                message: "账号绑定异常".into(),
                code,
            }),
            20274 => Err(QmError::Login {
                message: "账号绑定缺失".into(),
                code,
            }),
            20277 | 20278 => Err(QmError::Login {
                message: "账号受限".into(),
                code,
            }),
            20279 => Err(QmError::Login {
                message: "登录设备数量超限".into(),
                code,
            }),
            20450 => Err(QmError::Login {
                message: "账号已被封禁".into(),
                code,
            }),
            104604 => Err(QmError::Login {
                message: "操作过于频繁".into(),
                code,
            }),
            _ => Err(QmError::Login {
                message: format!(
                    "登录失败: {}",
                    crate::error::redact_payload(&data.to_string(), 200)
                ),
                code,
            }),
        }
    }

    /// Build the provider-owned Web OAuth authorization URL.
    ///
    /// This is intentionally a pure construction step: it does not open a
    /// browser, send credentials, or exchange an authorization code. `state`
    /// must be the fresh 32-character hexadecimal value owned by the caller.
    pub fn build_oauth_authorize_url(
        provider: OAuthLoginProvider,
        state: &str,
    ) -> Result<url::Url> {
        Self::build_oauth_authorize_url_for(provider, OAuthPresentation::Desktop, state).and_then(
            |url| {
                url.ok_or_else(|| QmError::ApiData("OAuth desktop presentation unavailable".into()))
            },
        )
    }

    /// Build the optional mobile OAuth presentation.
    ///
    /// QQ has a mobile authorize endpoint (`display=mobile`); WeChat has no
    /// distinct mobile URL and therefore returns `Ok(None)`, matching the
    /// provider's existing behavior. No URL is built for that unsupported
    /// presentation, so its unused `state` is not validated.
    pub fn build_oauth_mobile_authorize_url(
        provider: OAuthLoginProvider,
        state: &str,
    ) -> Result<Option<url::Url>> {
        Self::build_oauth_authorize_url_for(provider, OAuthPresentation::Mobile, state)
    }

    /// Build one provider/presentation combination without performing I/O.
    pub fn build_oauth_authorize_url_for(
        provider: OAuthLoginProvider,
        presentation: OAuthPresentation,
        state: &str,
    ) -> Result<Option<url::Url>> {
        if provider == OAuthLoginProvider::Wechat && presentation == OAuthPresentation::Mobile {
            return Ok(None);
        }
        if state.len() != 32 || !state.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(QmError::ValueError(
                "OAuth state must be exactly 32 hexadecimal characters".into(),
            ));
        }

        const QQ_CLIENT_ID: &str = "100497308";
        const QQ_REDIRECT_URI: &str =
            "https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/";
        const WECHAT_APP_ID: &str = "wx48db31d50e334801";
        const WECHAT_REDIRECT_URI: &str =
            "https://y.qq.com/portal/wx_redirect.html?login_type=2&surl=https://y.qq.com/";

        let mut url = url::Url::parse(match (provider, presentation) {
            (OAuthLoginProvider::Qq, OAuthPresentation::Desktop) => {
                "https://graph.qq.com/oauth2.0/show"
            }
            (OAuthLoginProvider::Qq, OAuthPresentation::Mobile) => {
                "https://graph.qq.com/oauth2.0/authorize"
            }
            (OAuthLoginProvider::Wechat, _) => "https://open.weixin.qq.com/connect/qrconnect",
        })
        .expect("OAuth authorization URL constants are valid");
        {
            let mut query = url.query_pairs_mut();
            match provider {
                OAuthLoginProvider::Qq => {
                    query
                        .append_pair("which", "Login")
                        .append_pair(
                            "display",
                            match presentation {
                                OAuthPresentation::Desktop => "pc",
                                OAuthPresentation::Mobile => "mobile",
                            },
                        )
                        .append_pair("response_type", "code")
                        .append_pair("client_id", QQ_CLIENT_ID)
                        .append_pair("redirect_uri", QQ_REDIRECT_URI)
                        .append_pair("scope", "get_user_info,get_app_friends")
                        .append_pair("state", state);
                }
                OAuthLoginProvider::Wechat => {
                    query
                        .append_pair("appid", WECHAT_APP_ID)
                        .append_pair("redirect_uri", WECHAT_REDIRECT_URI)
                        .append_pair("response_type", "code")
                        .append_pair("scope", "snsapi_login")
                        .append_pair("state", state)
                        .append_pair(
                            "href",
                            "https://y.qq.com/mediastyle/music_v17/src/css/popup_wechat.css",
                        );
                }
            }
        }
        if provider == OAuthLoginProvider::Wechat {
            url.set_fragment(Some("wechat_redirect"));
        }
        Ok(Some(url))
    }

    /// 检查登录凭证是否已过期.
    pub async fn check_expired(&self, credential: Option<&Credential>) -> Result<bool> {
        let target = credential
            .cloned()
            .unwrap_or_else(|| self.base.credential());
        if self.base.context.platform == Platform::Web {
            let opts = crate::client::HttpOptions {
                params: vec![
                    (
                        "g_tk".to_string(),
                        hash33(&target.musickey, 5381).to_string(),
                    ),
                    ("format".to_string(), "json".to_string()),
                    ("inCharset".to_string(), "utf-8".to_string()),
                    ("outCharset".to_string(), "utf-8".to_string()),
                    ("notice".to_string(), "0".to_string()),
                    ("cid".to_string(), "205360838".to_string()),
                    ("needNewCode".to_string(), "0".to_string()),
                    ("loginUin".to_string(), target.str_musicid()),
                    ("hostUin".to_string(), "0".to_string()),
                    ("userid".to_string(), target.str_musicid()),
                    ("reqfrom".to_string(), "1".to_string()),
                ],
                credential: Some(target),
                ..Default::default()
            };
            let text = self
                .base
                .context
                .request_http(
                    HttpMethod::Get,
                    "https://c6.y.qq.com/rsc/fcgi-bin/fcg_get_profile_homepage.fcg",
                    &opts,
                )
                .await?;
            let value: Value = serde_json::from_str(&text)?;
            let code = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
            // 仅已知的凭证过期码视为过期; 未知 code 返回错误而非一律视为过期.
            if code == 0 {
                return Ok(false);
            }
            if [1000, 104401, 104400].contains(&code) {
                return Ok(true);
            }
            return Err(QmError::Login {
                message: format!(
                    "检查过期失败: {}",
                    crate::error::redact_payload(&value.to_string(), 200)
                ),
                code,
            });
        }

        let mut opts = RequestOptions::default();
        opts.credential = Some(target);
        let reply = self
            .base
            .cgi_reply(
                "music.UserInfo.userInfoServer",
                "GetLoginUserInfo",
                json!({}),
                opts,
            )
            .await?;
        // 仅把凭证过期码 (1000/104401/104400) 判为过期;
        // 其他业务码 (如 2001 限流、10007 等) 不是"过期", 应透传为错误,
        // 避免上层误判后触发更多请求.
        match reply.code {
            0 => Ok(false),
            1000 | 104401 | 104400 => Ok(true),
            other => Err(QmError::CgiApi {
                code: other,
                data: crate::error::redact_payload(&reply.data.to_string(), 200),
            }),
        }
    }

    /// 尝试刷新登录凭证.
    pub async fn refresh_credential(&self, credential: Option<&Credential>) -> Result<Credential> {
        let target = credential
            .cloned()
            .unwrap_or_else(|| self.base.credential());
        let param = match target.login_type {
            1 => json!({
                "openid": target.openid,
                "refresh_token": target.refresh_token,
                "str_musicid": target.str_musicid(),
                "musickey": target.musickey,
                "unionid": target.unionid,
                "refresh_key": target.refresh_key,
                "loginMode": 2,
            }),
            2 => json!({
                "openid": target.openid,
                "access_token": target.access_token,
                "refresh_token": target.refresh_token,
                "expired_in": target.expired_at,
                "musicid": target.musicid,
                "musickey": target.musickey,
                "refresh_key": target.refresh_key,
                "loginMode": 2,
            }),
            _ => json!({
                "openid": target.openid,
                "access_token": target.access_token,
                "refresh_token": target.refresh_token,
                "expired_in": target.expired_at,
                "str_musicid": target.str_musicid(),
                "musicid": target.musicid,
                "musickey": target.musickey,
                "unionid": target.unionid,
                "refresh_key": target.refresh_key,
                "loginMode": 2,
            }),
        };
        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "tmeLoginType": target.login_type }));
        opts.credential = Some(target);
        opts.retry = RetryClass::Write;
        let reply = self
            .base
            .cgi_reply("music.login.LoginServer", "Login", param, opts)
            .await?;
        Self::validate_result(reply).map_err(|e| match e {
            QmError::Login { message, code } => {
                QmError::CredentialRefresh(format!("{message} (code {code})"))
            }
            other => other,
        })
    }

    /// 登出当前账号.
    pub async fn logout(&self, credential: Option<&Credential>) -> Result<()> {
        let target = credential
            .cloned()
            .unwrap_or_else(|| self.base.credential());
        let mut opts = RequestOptions::default();
        opts.require_login = true;
        opts.retry = RetryClass::Write;
        opts.credential = Some(target.clone());
        let reply = self
            .base
            .cgi_reply("music.login.LoginServer", "Logout", json!({}), opts)
            .await?;
        // transport 成功 ≠ 业务成功: Logout 有本地 side effect, 必须确认业务码.
        if reply.code != 0 {
            return Err(QmError::Login {
                message: format!(
                    "登出失败: {}",
                    crate::error::redact_payload(&reply.data.to_string(), 200)
                ),
                code: reply.code,
            });
        }
        // 业务成功后清除本地状态.
        if credential.is_none() {
            self.base.context.set_credential(Credential::default());
        }
        // 使该账号的 Android session 失效 (旧鉴权状态下申请的 session 不再可用).
        self.base.context.invalidate_session(target.musicid).await;
        Ok(())
    }

    /// 获取指定类型的登录二维码.
    pub async fn get_qrcode(&self, login_type: QRLoginType) -> Result<QR> {
        match login_type {
            QRLoginType::Wx => self.get_wx_qr().await,
            QRLoginType::Mobile => self.get_mobile_qr().await,
            QRLoginType::Pc => self.get_pc_qr().await,
            QRLoginType::Qq => self.get_qq_qr().await,
        }
    }

    /// 获取 QQ 授权二维码.
    pub async fn get_qq_qr(&self) -> Result<QR> {
        let url = "https://ssl.ptlogin2.qq.com/ptqrshow";
        let params: Vec<(String, String)> = vec![
            ("appid".to_string(), "716027609".to_string()),
            ("e".to_string(), "2".to_string()),
            ("l".to_string(), "M".to_string()),
            ("s".to_string(), "3".to_string()),
            ("d".to_string(), "72".to_string()),
            ("v".to_string(), "4".to_string()),
            ("t".to_string(), format!("{}", now_ms() as f64 / 1000.0)),
            ("daid".to_string(), "383".to_string()),
            ("pt_3rd_aid".to_string(), "100497308".to_string()),
        ];
        let mut opts = crate::client::HttpOptions::default();
        opts.headers
            .push(("Referer".into(), "https://xui.ptlogin2.qq.com/".into()));
        opts.params = params;
        opts.redirects = RedirectMode::None;
        let resp = self
            .base
            .context
            .request_http_raw(HttpMethod::Get, url, &opts)
            .await?;
        if resp.status != 200 {
            return Err(QmError::http(resp.status, String::new()));
        }
        let qrsig = extract_cookie(&resp.headers, "qrsig");
        if qrsig.is_empty() {
            return Err(QmError::ApiData("获取 qrsig 失败".into()));
        }
        Ok(QR {
            data: resp.body,
            qr_type: QRLoginType::Qq,
            mimetype: "image/png".into(),
            identifier: qrsig,
        })
    }

    /// 获取微信登录二维码.
    pub async fn get_wx_qr(&self) -> Result<QR> {
        let params = vec![
            ("appid", "wx48db31d50e334801"),
            (
                "redirect_uri",
                "https://y.qq.com/portal/wx_redirect.html?login_type=2&surl=https://y.qq.com/",
            ),
            ("response_type", "code"),
            ("scope", "snsapi_login"),
            ("state", "STATE"),
            (
                "href",
                "https://y.qq.com/mediastyle/music_v17/src/css/popup_wechat.css#wechat_redirect",
            ),
        ];
        let opts = crate::client::HttpOptions {
            params: params
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Default::default()
        };
        let text = self
            .base
            .context
            .request_http(
                HttpMethod::Get,
                "https://open.weixin.qq.com/connect/qrconnect",
                &opts,
            )
            .await?;
        // 提取 uuid="..."
        let uuid = extract_between(&text, "uuid=", "\"");
        let uuid = uuid.ok_or_else(|| QmError::ApiData("获取 uuid 失败".into()))?;
        let opts = crate::client::HttpOptions {
            headers: vec![(
                "Referer".into(),
                "https://open.weixin.qq.com/connect/qrconnect".into(),
            )],
            ..Default::default()
        };
        let text = self
            .base
            .context
            .request_http(
                HttpMethod::Get,
                &format!("https://open.weixin.qq.com/connect/qrcode/{uuid}"),
                &opts,
            )
            .await?;
        Ok(QR {
            data: text.into_bytes(),
            qr_type: QRLoginType::Wx,
            mimetype: "image/jpeg".into(),
            identifier: uuid,
        })
    }

    /// 获取手机客户端登录二维码 (状态检查需要 MQTT, 参见文档).
    pub async fn get_mobile_qr(&self) -> Result<QR> {
        self.get_mqtt_qr(QRLoginType::Mobile, Platform::Android)
            .await
    }

    /// 获取 QQ 音乐 PC 客户端登录二维码 (状态检查需要 MQTT, 参见文档).
    ///
    /// 二维码由 QQ 音乐 App 扫描，但 `CreateQRCode` 使用官方 Windows 客户端的
    /// `ct=19` / `cv=2201` 参数，因此服务端按 PC 客户端身份签发登录会话。
    pub async fn get_pc_qr(&self) -> Result<QR> {
        self.get_mqtt_qr(QRLoginType::Pc, Platform::Desktop).await
    }

    async fn get_mqtt_qr(&self, qr_type: QRLoginType, platform: Platform) -> Result<QR> {
        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "ct": 23, "cv": 0 }));
        opts.platform = Some(platform);
        opts.retry = RetryClass::Write;
        let mut param = json!({ "tmeAppID": "qqmusic" });
        let version_params = self.base.build_version_params(Some(platform));
        if let Value::Object(map) = version_params {
            for (k, v) in map {
                param[k] = v;
            }
        }
        let data = self
            .base
            .cgi("music.login.LoginServer", "CreateQRCode", param, opts)
            .await?;
        let qrcode = data.get("qrcode").and_then(Value::as_str).unwrap_or("");
        let qrcode_id = data.get("qrcodeID").and_then(Value::as_str).unwrap_or("");
        if qrcode.is_empty() || qrcode_id.is_empty() {
            return Err(QmError::ApiData("获取二维码失败".into()));
        }
        // base64 data URL, 如 "data:image/png;base64,xxxx".
        let b64_part = qrcode.split(',').next_back().unwrap_or("");
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64_part)
            .map_err(|e| QmError::ApiData(format!("解码二维码失败: {e}")))?;
        Ok(QR {
            data: bytes,
            qr_type,
            mimetype: "image/png".into(),
            identifier: qrcode_id.to_string(),
        })
    }

    /// 检查二维码登录状态 (QQ / 微信).
    pub async fn check_qrcode(&self, qrcode: &QR) -> Result<QRLoginResult> {
        match qrcode.qr_type {
            QRLoginType::Wx => self.check_wx_qr(qrcode).await,
            QRLoginType::Mobile | QRLoginType::Pc => Err(QmError::ApiData(
                "手机客户端二维码状态需要 MQTT, 请使用 checking_mobile_qrcode".into(),
            )),
            QRLoginType::Qq => self.check_qq_qr(qrcode).await,
        }
    }

    /// 检查手机 / PC 客户端二维码登录状态 (基于 MQTT 推送).
    ///
    /// 建立 MQTT 连接并订阅 `management.qrcode_login/{qrcode_id}`,
    /// 持续接收服务端推送的登录状态事件. 到达终端事件
    /// (DONE / REFUSE / TIMEOUT) 时停止.
    ///
    /// `timeout` 是**整个二维码生命周期**的总时限, 不会因为中间收到非终止
    /// 消息而重新计时. 连接期间按 MQTT Keep Alive (含服务端 override) 发送 PINGREQ.
    ///
    /// Args:
    ///     qrcode: 由 `get_qrcode(QRLoginType::Mobile | QRLoginType::Pc)` 获取的二维码对象.
    ///     timeout: 整体登录超时; 超时产出 `TIMEOUT` 事件后结束.
    pub async fn checking_mobile_qrcode(
        &self,
        qrcode: &QR,
        timeout: std::time::Duration,
    ) -> Result<Vec<QRLoginResult>> {
        self.checking_mobile_qrcode_observed(qrcode, timeout, Arc::new(|_| {}))
            .await
    }

    /// Run one MQTT QR attempt and report progress as it occurs.
    /// The callback carries only typed, non-sensitive state.
    pub async fn checking_mobile_qrcode_observed(
        &self,
        qrcode: &QR,
        timeout: std::time::Duration,
        observer: Arc<dyn Fn(MobileLoginEvent) + Send + Sync>,
    ) -> Result<Vec<QRLoginResult>> {
        use crate::mqtt::{keep_alive_interval, MqttClient, MqttProperties};
        use rand::Rng;
        use std::time::Instant;

        let login_platform = match qrcode.qr_type {
            QRLoginType::Mobile => Platform::Android,
            QRLoginType::Pc => Platform::Desktop,
            _ => {
                return Err(QmError::ValueError(
                    "MQTT 二维码登录仅支持 Mobile 或 Pc 类型".into(),
                ));
            }
        };
        let qrcode_id = qrcode.identifier.clone();
        let now_ms = now_ms();
        let rand_part: i64 = rand::thread_rng().gen_range(1000..9999);
        let client_id = format!("{now_ms}{rand_part}");

        let connect_props = MqttProperties::default()
            .auth_method("pass")
            .user_property(&[
                ("tmeAppID", "qqmusic"),
                ("business", "management"),
                ("hashTag", &qrcode_id),
                ("clientTag", "management.user"),
                ("userID", &qrcode_id),
            ]);
        let headers = vec![
            ("Origin".to_string(), "https://y.qq.com".to_string()),
            ("Referer".to_string(), "https://y.qq.com/".to_string()),
            (
                "User-Agent".to_string(),
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) Chrome/123.0.0.0 Safari/537.36"
                    .to_string(),
            ),
        ];

        let mut client = MqttClient::connect(
            "mu.y.qq.com",
            443,
            "/ws/handshake",
            &client_id,
            45,
            &connect_props,
            &headers,
        )
        .await
        .map_err(|e| QmError::network(format!("MQTT 连接失败: {e}")))?;
        observer(MobileLoginEvent::Connected);

        let topic = format!("management.qrcode_login/{qrcode_id}");
        let sub_props = MqttProperties::default()
            .user_property(&[("authorization", "tmelogin"), ("pubsub", "unicast")]);
        client.subscribe(&topic, &sub_props).await?;
        observer(MobileLoginEvent::Subscribed);

        let mut events = vec![QRLoginResult {
            event: QRCodeLoginEvents::Scan,
            credential: None,
        }];

        let deadline = Instant::now() + timeout;
        let ping_period = keep_alive_interval(client.keep_alive);
        let mut ping = match ping_period {
            Some(period) => {
                let mut iv = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
                iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                Some(iv)
            }
            None => None,
        };

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                events.push(QRLoginResult {
                    event: QRCodeLoginEvents::Timeout,
                    credential: None,
                });
                break;
            }

            let timed_out = if let Some(iv) = ping.as_mut() {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep(remaining) => true,
                    msg = client.next_message() => {
                        match msg {
                            Ok(message) => {
                                if self
                                    .ingest_mobile_mqtt(
                                        &qrcode_id,
                                        login_platform,
                                        message,
                                        &mut events,
                                        &observer,
                                    )
                                    .await?
                                {
                                    break;
                                }
                            }
                            Err(e) => return Err(e),
                        }
                        false
                    }
                    _ = iv.tick() => {
                        if let Err(e) = client.ping().await {
                            if !e.is_retryable() {
                                return Err(e);
                            }
                        }
                        false
                    }
                }
            } else {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep(remaining) => true,
                    msg = client.next_message() => {
                        match msg {
                            Ok(message) => {
                                if self
                                    .ingest_mobile_mqtt(
                                        &qrcode_id,
                                        login_platform,
                                        message,
                                        &mut events,
                                        &observer,
                                    )
                                    .await?
                                {
                                    break;
                                }
                            }
                            Err(e) => return Err(e),
                        }
                        false
                    }
                }
            };
            if timed_out {
                events.push(QRLoginResult {
                    event: QRCodeLoginEvents::Timeout,
                    credential: None,
                });
                break;
            }
        }
        Ok(events)
    }

    /// 消化一条 MQTT 推送. 返回 `true` 表示已到达终端事件.
    async fn ingest_mobile_mqtt(
        &self,
        qrcode_id: &str,
        login_platform: Platform,
        message: crate::mqtt::MqttMessage,
        events: &mut Vec<QRLoginResult>,
        observer: &Arc<dyn Fn(MobileLoginEvent) + Send + Sync>,
    ) -> Result<bool> {
        // Bind every business event to the attempt's exact subscription.  The
        // broker normally enforces this, but retaining the check here prevents
        // a stale/incorrectly routed PUBLISH from completing another attempt.
        let expected_topic = format!("management.qrcode_login/{qrcode_id}");
        if message.topic != expected_topic {
            return Ok(false);
        }
        let message_type = message.properties.get("type").cloned();
        let payload = message.json();
        let item = self
            .handle_mobile_message(
                qrcode_id,
                login_platform,
                message_type.as_deref(),
                payload,
                observer,
            )
            .await?;
        if let Some(item) = item {
            let terminal = matches!(
                item.event,
                QRCodeLoginEvents::Done | QRCodeLoginEvents::Refuse | QRCodeLoginEvents::Timeout
            );
            events.push(item);
            return Ok(terminal);
        }
        Ok(false)
    }

    /// 处理手机客户端登录事件消息.
    async fn handle_mobile_message(
        &self,
        qrcode_id: &str,
        login_platform: Platform,
        event_type: Option<&str>,
        payload: Option<Value>,
        observer: &Arc<dyn Fn(MobileLoginEvent) + Send + Sync>,
    ) -> Result<Option<QRLoginResult>> {
        match event_type {
            Some("scanned") => {
                observer(MobileLoginEvent::Scanned);
                Ok(Some(QRLoginResult {
                    event: QRCodeLoginEvents::Conf,
                    credential: None,
                }))
            }
            Some("canceled") => {
                observer(MobileLoginEvent::Refused);
                Ok(Some(QRLoginResult {
                    event: QRCodeLoginEvents::Refuse,
                    credential: None,
                }))
            }
            Some("timeout") => {
                observer(MobileLoginEvent::Expired);
                Ok(Some(QRLoginResult {
                    event: QRCodeLoginEvents::Timeout,
                    credential: None,
                }))
            }
            Some("loginFailed") => {
                observer(MobileLoginEvent::Failure { code: None });
                Err(QmError::QrLogin {
                    reason: crate::QrLoginReason::LoginFailed,
                })
            }
            Some("cookies") => {
                let payload =
                    payload.ok_or_else(|| QmError::ApiData("无效的 MQTT 消息格式".into()))?;
                let cookies = &payload["cookies"];
                let uin = cookies["qqmusic_uin"]["value"].as_str().unwrap_or("");
                let key = cookies["qqmusic_key"]["value"].as_str().unwrap_or("");
                if uin.is_empty() || key.is_empty() {
                    return Err(QmError::QrLogin {
                        reason: crate::QrLoginReason::MissingCredential,
                    });
                }
                let music_id =
                    uin.parse::<i64>()
                        .ok()
                        .filter(|id| *id > 0)
                        .ok_or(QmError::QrLogin {
                            reason: crate::QrLoginReason::MissingCredential,
                        })?;
                observer(MobileLoginEvent::CredentialsParsed);
                let mut opts = RequestOptions::default();
                opts.comm = Some(json!({ "tmeLoginType": 6 }));
                opts.platform = Some(login_platform);
                opts.retry = RetryClass::Write;
                observer(MobileLoginEvent::Exchanging);
                let reply = self
                    .base
                    .cgi_reply(
                        "music.login.LoginServer",
                        "Login",
                        json!({
                            "musicid": music_id,
                            "qrCodeID": qrcode_id,
                            "token": key,
                        }),
                        opts,
                    )
                    .await?;
                let credential = Self::validate_result(reply).inspect_err(|error| {
                    let code = match error {
                        QmError::Login { code, .. }
                        | QmError::GlobalApi { code, .. }
                        | QmError::CgiApi { code, .. } => Some(*code),
                        _ => None,
                    };
                    observer(MobileLoginEvent::Failure { code });
                })?;
                observer(MobileLoginEvent::Exchanged);
                Ok(Some(QRLoginResult {
                    event: QRCodeLoginEvents::Done,
                    credential: Some(credential),
                }))
            }
            _ => Ok(None),
        }
    }

    async fn check_qq_qr(&self, qrcode: &QR) -> Result<QRLoginResult> {
        let qrsig = qrcode.identifier.clone();
        let ptqrtoken = hash33(&qrsig, 0);
        let ptqrtoken_str = ptqrtoken.to_string();
        let action = format!("0-0-{}", now_ms());
        let params: Vec<(String, String)> = vec![
            (
                "u1".to_string(),
                "https://graph.qq.com/oauth2.0/login_jump".to_string(),
            ),
            ("ptqrtoken".to_string(), ptqrtoken_str),
            ("ptredirect".to_string(), "0".to_string()),
            ("h".to_string(), "1".to_string()),
            ("t".to_string(), "1".to_string()),
            ("g".to_string(), "1".to_string()),
            ("from_ui".to_string(), "1".to_string()),
            ("ptlang".to_string(), "2052".to_string()),
            ("action".to_string(), action),
            ("js_ver".to_string(), "20102616".to_string()),
            ("js_type".to_string(), "1".to_string()),
            ("pt_uistyle".to_string(), "40".to_string()),
            ("aid".to_string(), "716027609".to_string()),
            ("daid".to_string(), "383".to_string()),
            ("pt_3rd_aid".to_string(), "100497308".to_string()),
            ("has_onekey".to_string(), "1".to_string()),
        ];
        let mut opts = crate::client::HttpOptions::default();
        opts.headers
            .push(("Referer".into(), "https://xui.ptlogin2.qq.com/".into()));
        opts.cookies = vec![("qrsig".to_string(), qrsig)];
        opts.params = params;
        opts.retry = RetryClass::AuthPoll;
        let text = self
            .base
            .context
            .request_http(
                HttpMethod::Get,
                "https://ssl.ptlogin2.qq.com/ptqrlogin",
                &opts,
            )
            .await?;

        let body = extract_between(&text, "ptuiCB(", ")").unwrap_or_default();
        let args = extract_quoted(body.as_str());
        if args.is_empty() {
            return Err(QmError::ApiData("获取二维码状态失败: 无法解析响应".into()));
        }
        let code = args[0]
            .parse::<i64>()
            .map_err(|_| QmError::ApiData("无效的状态码".into()))?;
        let event = QRCodeLoginEvents::get_by_value(code)
            .ok_or_else(|| QmError::ApiData(format!("无法识别的状态码: {code}")))?;
        if event != QRCodeLoginEvents::Done {
            return Ok(QRLoginResult {
                event,
                credential: None,
            });
        }
        if args.len() < 3 {
            return Err(QmError::ApiData("获取登录凭据失败: 缺少必要参数".into()));
        }
        let sigx = extract_between(&args[2], "ptsigx=", "&s_url").unwrap_or_default();
        let uin = extract_between(&args[2], "uin=", "&service").unwrap_or_default();
        if sigx.is_empty() || uin.is_empty() {
            return Err(QmError::ApiData(
                "获取登录凭据失败: 无法解析必要参数".into(),
            ));
        }
        let credential = self.authorize_qq_qr(&uin, &sigx).await?;
        Ok(QRLoginResult {
            event,
            credential: Some(credential),
        })
    }

    async fn check_wx_qr(&self, qrcode: &QR) -> Result<QRLoginResult> {
        let uuid = qrcode.identifier.clone();
        let opts = crate::client::HttpOptions {
            params: vec![
                ("uuid".to_string(), uuid.clone()),
                ("_".to_string(), now_ms().to_string()),
            ],
            headers: vec![("Referer".into(), "https://open.weixin.qq.com/".into())],
            timeout: Some(std::time::Duration::from_secs(35)),
            retry: RetryClass::AuthPoll,
            ..Default::default()
        };
        let text = self
            .base
            .context
            .request_http(
                HttpMethod::Get,
                "https://lp.open.weixin.qq.com/connect/l/qrconnect",
                &opts,
            )
            .await
            .map_err(|e| match e {
                // 微信长轮询到点返回超时是正常"暂无结果"信号, 其余网络错误
                // (DNS/连接失败等) 保持分类, 不吞成 timeout.
                QmError::Network(n) if n.kind == crate::error::NetworkErrorKind::Timeout => {
                    QmError::Other("timeout".into())
                }
                other => other,
            })?;

        // 形如 window.wx_errcode=408;window.wx_code=''
        let errcode = extract_between(&text, "window.wx_errcode=", ";");
        let wx_code = extract_between(&text, "window.wx_code='", "'");
        let code = errcode
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(|| QmError::ApiData("获取二维码状态失败: 无法解析响应".into()))?;
        let event = QRCodeLoginEvents::get_by_value(code)
            .ok_or_else(|| QmError::ApiData(format!("无法识别的状态码: {code}")))?;
        if event != QRCodeLoginEvents::Done {
            return Ok(QRLoginResult {
                event,
                credential: None,
            });
        }
        let wx_code = wx_code.ok_or_else(|| QmError::ApiData("获取 code 失败".into()))?;
        let credential = self.authorize_wx_qr(&wx_code).await?;
        Ok(QRLoginResult {
            event,
            credential: Some(credential),
        })
    }

    /// 完成 QQ 二维码鉴权并返回凭证.
    async fn authorize_qq_qr(&self, uin: &str, sigx: &str) -> Result<Credential> {
        let params = vec![
            ("uin", uin),
            ("pttype", "1"),
            ("service", "ptqrlogin"),
            ("nodirect", "0"),
            ("ptsigx", sigx),
            ("s_url", "https://graph.qq.com/oauth2.0/login_jump"),
            ("ptlang", "2052"),
            ("ptredirect", "100"),
            ("aid", "716027609"),
            ("daid", "383"),
            ("j_later", "0"),
            ("low_login_hour", "0"),
            ("regmaster", "0"),
            ("pt_login_type", "3"),
            ("pt_aid", "0"),
            ("pt_aaid", "16"),
            ("pt_light", "0"),
            ("pt_3rd_aid", "100497308"),
        ];
        let mut opts = crate::client::HttpOptions::default();
        opts.headers
            .push(("Referer".into(), "https://xui.ptlogin2.qq.com/".into()));
        opts.params = params
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        opts.redirects = RedirectMode::None;
        opts.retry = RetryClass::Write;
        let resp = self
            .base
            .context
            .request_http_raw(
                HttpMethod::Get,
                "https://ssl.ptlogin2.graph.qq.com/check_sig",
                &opts,
            )
            .await?;
        let p_skey = extract_cookie(&resp.headers, "p_skey");
        if p_skey.is_empty() {
            return Err(QmError::ApiData("获取 p_skey 失败".into()));
        }

        // 构造 authorize 表单请求
        let data = json!({
            "response_type": "code",
            "client_id": "100497308",
            "redirect_uri": "https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/",
            "scope": "get_user_info,get_app_friends",
            "state": "state",
            "switch": "",
            "from_ptlogin": "1",
            "src": "1",
            "update_auth": "1",
            "openapi": "1010_1030",
            "g_tk": hash33(&p_skey, 5381),
            "auth_time": now_ms().to_string(),
        });
        let mut auth_opts = crate::client::HttpOptions::default();
        auth_opts
            .headers
            .push(("Referer".into(), "https://xui.ptlogin2.qq.com/".into()));
        auth_opts.cookies = vec![("uin".into(), uin.to_string()), ("p_skey".into(), p_skey)];
        auth_opts.data = Some(data);
        auth_opts.retry = RetryClass::Write;
        auth_opts.redirects = RedirectMode::FollowValidated;
        let resp = self
            .base
            .context
            .request_http_raw(
                HttpMethod::Post,
                "https://graph.qq.com/oauth2.0/authorize",
                &auth_opts,
            )
            .await?;
        let code = query_param(&resp.final_url, "code").unwrap_or_default();
        if resp.status != 200 || code.is_empty() {
            return Err(QmError::ApiData("获取 code 失败".into()));
        }

        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "tmeLoginType": 2 }));
        opts.retry = RetryClass::Write;
        let reply = self
            .base
            .cgi_reply(
                "QQConnectLogin.LoginServer",
                "QQLogin",
                json!({ "code": code }),
                opts,
            )
            .await?;
        Self::validate_result(reply)
    }

    /// 完成微信二维码鉴权并返回凭证.
    async fn authorize_wx_qr(&self, code: &str) -> Result<Credential> {
        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "tmeLoginType": 1 }));
        opts.retry = RetryClass::Write;
        let reply = self
            .base
            .cgi_reply(
                "music.login.LoginServer",
                "Login",
                json!({ "code": code, "strAppid": "wx48db31d50e334801" }),
                opts,
            )
            .await?;
        Self::validate_result(reply)
    }

    /// 发送手机验证码.
    pub async fn send_authcode(
        &self,
        phone: &str,
        is_encrypted: bool,
        country_code: i64,
    ) -> Result<PhoneAuthCodeResult> {
        let mut param = json!({ "tmeAppid": "qqmusic", "areaCode": country_code.to_string() });
        if is_encrypted {
            param["encryptedPhoneNo"] = json!(phone);
        } else {
            param["phoneNo"] = json!(phone);
        }
        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "tmeLoginMethod": 3 }));
        opts.platform = Some(Platform::Android);
        opts.retry = RetryClass::Write;
        let reply = self
            .base
            .cgi_reply("music.login.LoginServer", "SendPhoneAuthCode", param, opts)
            .await?;
        match reply.code {
            20276 => Ok(PhoneAuthCodeResult {
                event: PhoneLoginEvents::Captcha,
                info: reply
                    .data
                    .get("securityURL")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string()),
            }),
            100001 => Ok(PhoneAuthCodeResult {
                event: PhoneLoginEvents::Frequency,
                info: None,
            }),
            0 => Ok(PhoneAuthCodeResult {
                event: PhoneLoginEvents::Send,
                info: None,
            }),
            _ => Err(QmError::Login {
                message: "发送验证码失败".into(),
                code: reply.code,
            }),
        }
    }

    /// 使用手机验证码鉴权.
    pub async fn phone_authorize(
        &self,
        phone: &str,
        is_encrypted: bool,
        auth_code: &str,
    ) -> Result<Credential> {
        let mut param = json!({ "code": auth_code, "loginMode": 1 });
        if is_encrypted {
            param["encryptedPhoneNo"] = json!(phone);
        } else {
            param["phoneNo"] = json!(phone);
        }
        let mut opts = RequestOptions::default();
        opts.comm = Some(json!({ "tmeLoginMethod": 3, "tmeLoginType": 0 }));
        opts.platform = Some(Platform::Android);
        opts.retry = RetryClass::Write;
        let reply = self
            .base
            .cgi_reply("music.login.LoginServer", "Login", param, opts)
            .await?;
        Self::validate_result(reply)
    }
}

/// 从字符串中提取两个标记之间的内容.
fn extract_between(text: &str, start: &str, end: &str) -> Option<String> {
    let idx = text.find(start)?;
    let rest = &text[idx + start.len()..];
    let end_idx = rest.find(end)?;
    Some(rest[..end_idx].to_string())
}

fn query_param(url: &str, name: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// 从响应头中提取指定 Cookie 值.
fn extract_cookie(headers: &[(String, String)], name: &str) -> String {
    let mut value = String::new();
    for (k, s) in headers {
        if !k.eq_ignore_ascii_case("set-cookie") {
            continue;
        }
        if let Some(part) = s.split(';').next() {
            let part = part.trim();
            if let Some((ck, cv)) = part.split_once('=') {
                if ck.trim() == name {
                    value = cv.to_string();
                }
            }
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{BTreeMap, HashMap},
        sync::Mutex,
    };

    use super::*;
    use crate::{
        context::ApiContext,
        mqtt::MqttMessage,
        transport::{ApiTransport, HttpBody, TransportRequest, TransportResponse},
        QrLoginReason,
    };

    fn api() -> LoginApi {
        LoginApi::new(Arc::new(ApiContext::new(None, None).unwrap()))
    }

    fn query_map(url: &url::Url) -> BTreeMap<String, String> {
        url.query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect()
    }

    #[test]
    fn oauth_authorize_urls_preserve_complete_provider_contracts() {
        let state = "0123456789abcdef0123456789abcdef";
        let qq = LoginApi::build_oauth_authorize_url(OAuthLoginProvider::Qq, state).unwrap();
        assert_eq!(
            qq.as_str().split('?').next(),
            Some("https://graph.qq.com/oauth2.0/show")
        );
        assert_eq!(
            query_map(&qq),
            BTreeMap::from([
                ("client_id".into(), "100497308".into()),
                ("display".into(), "pc".into()),
                (
                    "redirect_uri".into(),
                    "https://y.qq.com/portal/wx_redirect.html?login_type=1&surl=https://y.qq.com/"
                        .into()
                ),
                ("response_type".into(), "code".into()),
                ("scope".into(), "get_user_info,get_app_friends".into()),
                ("state".into(), state.into()),
                ("which".into(), "Login".into()),
            ])
        );

        let qq_mobile = LoginApi::build_oauth_mobile_authorize_url(OAuthLoginProvider::Qq, state)
            .unwrap()
            .unwrap();
        assert_eq!(qq_mobile.path(), "/oauth2.0/authorize");
        let mut expected_qq_mobile = query_map(&qq);
        expected_qq_mobile.insert("display".into(), "mobile".into());
        assert_eq!(query_map(&qq_mobile), expected_qq_mobile);

        let wechat =
            LoginApi::build_oauth_authorize_url(OAuthLoginProvider::Wechat, state).unwrap();
        assert_eq!(wechat.host_str(), Some("open.weixin.qq.com"));
        assert_eq!(wechat.path(), "/connect/qrconnect");
        assert_eq!(wechat.fragment(), Some("wechat_redirect"));
        assert_eq!(
            query_map(&wechat),
            BTreeMap::from([
                ("appid".into(), "wx48db31d50e334801".into()),
                (
                    "href".into(),
                    "https://y.qq.com/mediastyle/music_v17/src/css/popup_wechat.css".into()
                ),
                (
                    "redirect_uri".into(),
                    "https://y.qq.com/portal/wx_redirect.html?login_type=2&surl=https://y.qq.com/"
                        .into()
                ),
                ("response_type".into(), "code".into()),
                ("scope".into(), "snsapi_login".into()),
                ("state".into(), state.into()),
            ])
        );
        assert!(
            LoginApi::build_oauth_mobile_authorize_url(OAuthLoginProvider::Wechat, state)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn oauth_authorize_url_rejects_invalid_state_without_network() {
        let invalid = [
            "",
            "short",
            "0123456789abcdef0123456789abcdefg",
            "0123456789abcdef0123456789abcdeg",
            "0123456789abcdef0123456789abcde\0",
        ];
        for state in invalid {
            assert!(matches!(
                LoginApi::build_oauth_authorize_url(OAuthLoginProvider::Qq, state),
                Err(QmError::ValueError(_))
            ));
            assert!(matches!(
                LoginApi::build_oauth_mobile_authorize_url(OAuthLoginProvider::Qq, state),
                Err(QmError::ValueError(_))
            ));
        }
        assert!(
            LoginApi::build_oauth_mobile_authorize_url(OAuthLoginProvider::Wechat, "")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn oauth_code_exchange_wire_shape_covers_both_providers() {
        let qq = build_oauth_code_exchange_request(OAuthLoginProvider::Qq, "SYNTHETIC_CODE", None);
        assert_eq!(qq.module, "QQConnectLogin.LoginServer");
        assert_eq!(qq.method, "QQLogin");
        assert_eq!(qq.param, json!({ "code": "SYNTHETIC_CODE" }));
        assert_eq!(
            qq.comm,
            json!({ "platform": "yqq", "ct": 24, "cv": 0, "tmeLoginType": 2 })
        );
        assert!(qq.comm.get("g_tk").is_none());
        assert!(!format!("{qq:?}").contains("SYNTHETIC_CODE"));

        let wechat = build_oauth_code_exchange_request(
            OAuthLoginProvider::Wechat,
            "SYNTHETIC_CODE",
            Some(5381),
        );
        assert_eq!(wechat.module, "music.login.LoginServer");
        assert_eq!(wechat.method, "Login");
        assert_eq!(
            wechat.param,
            json!({ "code": "SYNTHETIC_CODE", "strAppid": WECHAT_MUSIC_APP_ID })
        );
        assert_eq!(wechat.comm["tmeLoginType"], json!(1));
        assert_eq!(wechat.comm["g_tk"], json!(5381));
        assert_eq!(wechat.comm["platform"], json!("yqq"));
    }

    #[test]
    fn login_data_decodes_musicid_and_alternate_spellings() {
        let numeric = credential_from_login_data(&json!({
            "musicid": 1000000001_i64,
            "musickey": "SYNTHETIC_KEY",
            "musickeyCreateTime": 1_700_000_000_i64,
            "keyExpiresIn": 86_400_i64
        }))
        .expect("numeric musicid");
        assert_eq!(numeric.musicid, 1_000_000_001);
        assert_eq!(numeric.str_musicid(), "1000000001");
        assert_eq!(numeric.musickey, "SYNTHETIC_KEY");
        assert_eq!(numeric.musickey_create_time, 1_700_000_000);
        assert_eq!(numeric.key_expires_in, 86_400);

        let aliased = credential_from_login_data(&json!({
            "uin": "1000000002",
            "musicKey": "SYNTHETIC_KEY_2"
        }))
        .expect("aliased uin and musicKey");
        assert_eq!(aliased.str_musicid, "1000000002");
        assert_eq!(aliased.str_musicid(), "1000000002");
        assert_eq!(aliased.musicid, 0);
        assert_eq!(aliased.musickey, "SYNTHETIC_KEY_2");

        let numeric_uin =
            credential_from_login_data(&json!({ "uin": 1000000003_i64 })).expect("numeric uin");
        assert_eq!(numeric_uin.str_musicid, "1000000003");

        let empty = credential_from_login_data(&json!({})).expect("empty object decodes");
        assert!(empty.str_musicid().is_empty());
        assert!(empty.musickey.is_empty());
    }

    fn observer(
        events: &Arc<Mutex<Vec<MobileLoginEvent>>>,
    ) -> Arc<dyn Fn(MobileLoginEvent) + Send + Sync> {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    }

    #[derive(Default)]
    struct RecordingLoginTransport(Mutex<Vec<Value>>);

    #[async_trait::async_trait]
    impl ApiTransport for RecordingLoginTransport {
        async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
            let HttpBody::Json(payload) = request.body else {
                panic!("expected JSON request body");
            };
            self.0.lock().unwrap().push(payload);
            Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: Vec::new(),
                body: serde_json::to_vec(&json!({
                    "code": 0,
                    "req_0": {
                        "code": 0,
                        "data": {
                            "musicid": 1_000_000_001_i64,
                            "str_musicid": "1000000001",
                            "musickey": "RETURNED_KEY"
                        }
                    }
                }))
                .unwrap(),
            })
        }
    }

    #[tokio::test]
    async fn mobile_events_preserve_terminal_outcomes_without_credentials() {
        let api = api();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let observer = observer(&observed);

        let scanned = api
            .handle_mobile_message("qr", Platform::Android, Some("scanned"), None, &observer)
            .await
            .unwrap()
            .unwrap();
        let refused = api
            .handle_mobile_message("qr", Platform::Android, Some("canceled"), None, &observer)
            .await
            .unwrap()
            .unwrap();
        let expired = api
            .handle_mobile_message("qr", Platform::Android, Some("timeout"), None, &observer)
            .await
            .unwrap()
            .unwrap();
        let failed = api
            .handle_mobile_message(
                "qr",
                Platform::Android,
                Some("loginFailed"),
                None,
                &observer,
            )
            .await
            .unwrap_err();

        assert_eq!(scanned.event, QRCodeLoginEvents::Conf);
        assert_eq!(refused.event, QRCodeLoginEvents::Refuse);
        assert_eq!(expired.event, QRCodeLoginEvents::Timeout);
        assert!(matches!(
            failed,
            QmError::QrLogin {
                reason: QrLoginReason::LoginFailed
            }
        ));
        assert_eq!(
            *observed.lock().unwrap(),
            [
                MobileLoginEvent::Scanned,
                MobileLoginEvent::Refused,
                MobileLoginEvent::Expired,
                MobileLoginEvent::Failure { code: None },
            ]
        );
    }

    #[tokio::test]
    async fn mobile_ingest_ignores_messages_from_another_qr_topic() {
        let api = api();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let observer = observer(&observed);
        let mut results = Vec::new();
        let message = MqttMessage {
            topic: "management.qrcode_login/other".into(),
            payload: Vec::new(),
            properties: HashMap::from([("type".into(), "canceled".into())]),
        };

        assert!(!api
            .ingest_mobile_mqtt(
                "expected",
                Platform::Android,
                message,
                &mut results,
                &observer,
            )
            .await
            .unwrap());
        assert!(results.is_empty());
        assert!(observed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn pc_mqtt_cookie_exchange_uses_desktop_login_context() {
        let transport = Arc::new(RecordingLoginTransport::default());
        let api = LoginApi::new(Arc::new(ApiContext::new_with_transport(
            None,
            Some(Platform::Android),
            transport.clone(),
        )));
        let observed = Arc::new(Mutex::new(Vec::new()));
        let observer = observer(&observed);

        let result = api
            .handle_mobile_message(
                "pc-qr-id",
                Platform::Desktop,
                Some("cookies"),
                Some(json!({
                    "cookies": {
                        "qqmusic_uin": { "value": "1000000001" },
                        "qqmusic_key": { "value": "SYNTHETIC_KEY" }
                    }
                })),
                &observer,
            )
            .await
            .unwrap()
            .expect("terminal result");

        assert_eq!(result.event, QRCodeLoginEvents::Done);
        assert_eq!(result.credential.unwrap().musickey, "RETURNED_KEY");
        assert_eq!(
            *observed.lock().unwrap(),
            [
                MobileLoginEvent::CredentialsParsed,
                MobileLoginEvent::Exchanging,
                MobileLoginEvent::Exchanged,
            ]
        );

        let requests = transport.0.lock().unwrap();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request["req_0"]["module"], "music.login.LoginServer");
        assert_eq!(request["req_0"]["method"], "Login");
        assert_eq!(request["req_0"]["param"]["musicid"], 1_000_000_001_i64);
        assert_eq!(request["req_0"]["param"]["qrCodeID"], "pc-qr-id");
        assert_eq!(request["req_0"]["param"]["token"], "SYNTHETIC_KEY");
        assert_eq!(request["comm"]["ct"], "19");
        assert_eq!(request["comm"]["cv"], "2201");
        assert_eq!(request["comm"]["platform"], "yqq");
        assert_eq!(request["comm"]["tmeLoginType"], 6);
    }
}
