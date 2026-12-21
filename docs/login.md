# 登录

`client.login` 提供五类登录方式：

1. **QQ 二维码登录**（HTTP 轮询）
2. **微信二维码登录**（HTTP 轮询）
3. **手机客户端二维码登录**（MQTT 推送，Android 身份，需要 QQ 音乐 App 扫码）
4. **QQ 音乐 PC 客户端二维码登录**（MQTT 推送，Windows PC 身份，需要 QQ 音乐 App 扫码）
5. **手机验证码登录**

## Web OAuth 授权 URL

库提供不创建 Client、不执行网络请求的 URL 构造函数：

```rust
use qqmusic_api::{modules::LoginApi, OAuthLoginProvider};

// state 由宿主使用安全随机数生成，每次尝试使用新的 32 位十六进制值。
let desktop = LoginApi::build_oauth_authorize_url(OAuthLoginProvider::Qq, &state)?;
let mobile = LoginApi::build_oauth_mobile_authorize_url(OAuthLoginProvider::Qq, &state)?;
```

QQ 桌面与手机展示使用各自的 endpoint 和 display 参数；微信支持桌面授权 URL，
手机专用 URL 返回 `None`，不自动改写成另一条授权路线。

这不是完整的 OAuth broker 或 code exchange 接口。宿主仍负责安全打开页面、
回调 origin/path 校验、state 的一次性验证、取消/超时和登录尝试的生命周期。
URL 格式测试不等于真实授权已通过；不要记录 state、code 或登录凭据。

## QQ 二维码登录

```rust
use qqmusic_api::models::login::{QRLoginType, QRCodeLoginEvents};

// 1. 获取二维码
let qr = client.login.get_qrcode(QRLoginType::Qq).await?;
println!("qrsig = {}", qr.identifier);
std::fs::write("qrcode.png", &qr.data)?; // 展示给用户扫描

// 2. 轮询检查状态 (建议间隔 2~3 秒)
loop {
    let result = client.login.check_qrcode(&qr).await?;
    match result.event {
        QRCodeLoginEvents::Scan => { /* 等待扫描 */ }
        QRCodeLoginEvents::Conf => { /* 已扫描, 等待确认 */ }
        QRCodeLoginEvents::Done => {
            let credential = result.credential.unwrap();
            client.set_credential(credential.clone());
            println!("登录成功: musicid={}", credential.musicid);
            break;
        }
        QRCodeLoginEvents::Timeout => { /* 二维码过期, 重新获取 */ }
        QRCodeLoginEvents::Refuse => { /* 用户拒绝 */ }
    }
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
}
```

## 微信二维码登录

```rust
let qr = client.login.get_qrcode(QRLoginType::Wx).await?;
// identifier 为 uuid, data 为二维码图片
```

流程与 QQ 一致，调用 `check_qrcode` 即可。

## 手机 / PC 客户端二维码登录（MQTT）

通过 `mu.y.qq.com` 的 MQTT 5.0 over WebSocket 长连接接收扫码推送：

```rust
use qqmusic_api::{models::login::QRLoginType, QRCodeLoginSession};

// 手机客户端：CreateQRCode 使用 Android 参数 ct=11 / cv=20090008
let qr = client.login.get_qrcode(QRLoginType::Mobile).await?;
std::fs::write("mobile_qrcode.png", &qr.data)?;
let mut session = QRCodeLoginSession::new(client.login.clone(), QRLoginType::Mobile);
let credential = session.wait_qrcode_login().await?;
client.set_credential(credential);

// QQ 音乐 PC 客户端：CreateQRCode 使用 Windows 参数 ct=19 / cv=2201
let pc_qr = client.login.get_qrcode(QRLoginType::Pc).await?;
std::fs::write("pc_qrcode.png", &pc_qr.data)?;
let mut pc_session = QRCodeLoginSession::new(client.login.clone(), QRLoginType::Pc);
let pc_credential = pc_session.wait_qrcode_login().await?;
client.set_credential(pc_credential);
```

`Mobile` 与 `Pc` 共用同一套 MQTT 推送主题，但换取凭证时的最终请求分别使用
Android 与 Desktop 平台上下文。桌面端需要以 PC 身份登录时应选择 `QRLoginType::Pc`，
不要因为扫码设备运行 QQ 音乐 App 就选择 `Mobile`。

`get_mobile_qr()` / `get_pc_qr()` 分别是 `get_qrcode(QRLoginType::Mobile / Pc)` 的便捷封装。
底层也暴露 `login.checking_mobile_qrcode(&qr, timeout)`，返回 `Vec<QRLoginResult>` 事件序列
（`Scan` → `Conf` → `Done` / `Refuse` / `Timeout`），同时支持 `Mobile` 与 `Pc`。

> 事件推送消息类型: `scanned`(已扫码) / `canceled`(取消) / `timeout`(超时) /
> `cookies`(登录成功, 携带凭证) / `loginFailed`(失败)。
>
> MQTT WebSocket 使用独立的 Rustls 0.23 connector，显式选择 `ring` provider 与
> `webpki-roots` 根证书；当前 HTTP 代理配置不会代理这条连接。

## 手机验证码登录

```rust
// 1. 发送验证码 (明文手机号)
let result = client.login.send_authcode("13800138000", false, 86).await?;
// event: Send / Captcha(需要滑块) / Frequency(过于频繁)

// 2. 使用验证码换取凭证
let credential = client.login.phone_authorize("13800138000", false, "123456").await?;
client.set_credential(credential);
```

加密手机号场景：

```rust
// 若手机号已加密, 传入 is_encrypted = true, 字段为 encryptedPhoneNo
client.login.send_authcode("encrypted-phone", true, 86).await?;
```

## 检查 / 刷新 / 登出

```rust
// 检查凭证是否过期
let expired = client.login.check_expired(None).await?;

// 刷新凭证 (返回新凭证, 不会自动写入客户端)
let new_credential = client.login.refresh_credential(None).await?;
client.set_credential(new_credential);

// 登出
client.login.logout(None).await?;
```

## 登录会话工具

```rust
use qqmusic_api::{PhoneLoginSession, QRCodeLoginSession, QRLoginType};

// 手机验证码会话
let mut phone = PhoneLoginSession::new(client.login.clone(), "13800138000", false, 86);
phone.send_authcode().await?;
let credential = phone.authorize("123456").await?;

// 二维码登录会话
let mut session = QRCodeLoginSession::new(client.login.clone(), QRLoginType::Qq)
    .try_with_timeout(300.0)?;              // 非法超时返回错误, 不会 panic
let qr = session.get_qrcode().await?;       // 二维码数据用于展示

// GUI: 逐个事件实时更新 (QQ / 微信 HTTP 轮询)
loop {
    let result = session.next_event().await?;
    match result.event {
        QRCodeLoginEvents::Scan => { /* 等待扫描 */ }
        QRCodeLoginEvents::Conf => { /* 已扫码, 等待确认 */ }
        QRCodeLoginEvents::Done => {
            client.set_credential(result.credential.unwrap());
            break;
        }
        QRCodeLoginEvents::Timeout | QRCodeLoginEvents::Refuse => break,
    }
}

// 便利 API: 收集直到终端状态后一次性返回 (不是实时流)
let mut session = QRCodeLoginSession::new(client.login.clone(), QRLoginType::Qq);
let _events = session.iter_events().await?;
```

手机 / PC 客户端 MQTT 登录请使用 `wait_qrcode_login` / `iter_events`，或直接调用
`checking_mobile_qrcode`（`timeout` 是整个二维码生命周期的总时限，连接期间会按
Keep Alive 发送 ping）。`next_event()` 只用于 QQ / 微信 HTTP 轮询；对 `Mobile` / `Pc`
调用会返回 `ValueError`，提示使用 MQTT 流程。

## 登录错误码

| 错误码 | 含义 | Rust 错误 |
| --- | --- | --- |
| `1000 / 104401 / 104400` | 鉴权参数无效或过期 | `QmError::CredentialExpired` |
| `20261` | 登录参数错误 | `QmError::Login` |
| `20271` | 验证码错误 | `QmError::Login` |
| `20277 / 20278` | 账号受限 | `QmError::Login` |
| `20279` | 登录设备数量超限 | `QmError::Login` |
| `20450` | 账号已被封禁 | `QmError::Login` |
| `104604` | 操作过于频繁 | `QmError::Login` |

## 下一步

- [下载歌曲](./download.md)
- [错误处理](./error-handling.md)
