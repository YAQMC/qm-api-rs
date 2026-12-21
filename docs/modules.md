# 模块 API 参考

> 业务请求方法通常为 `async fn`，返回 `Result<T, QmError>`；构造器、枚举辅助与
> 纯数据处理方法为同步 `fn`。需要登录的接口在未登录时会返回
> `QmError::CredentialInvalid`。
>
> **Raw 透传**：以 `raw_` 前缀命名的方法用于桌面客户端协议互操作，直接
> 透传未验证的 `serde_json::Value` 参数与响应，仅作为底层能力；稳定业务代码
> 应优先使用类型化方法，自行封装 DTO。

## 通用能力

### Web 目录与推荐

以下入口把 Web / 手机首页推荐协议收口为类型化接口，调用方不需要构造 QQ URL、
module/method 或原始响应层级。Web 公共接口固定匿名；手机首页楼层固定 Android comm；
`get_daily_recommendation` 访问官方 Mac 首页并使用显式凭据。

| 入口 | 参数 | 返回 |
| --- | --- | --- |
| `client.discovery.categories` | 无 | 分类卡片，含编码后的 `area_key` |
| `client.discovery.podcasts` | 无 | 播客卡片 |
| `client.discovery.new_mvs` | offset、limit（1–100） | MV 卡片，时长单位为秒 |
| `client.discovery.featured` | 无 | 焦点卡片 |
| `client.discovery.area` | `area_key` | 区域标题、楼层与类型化卡片 |
| `client.top.get_web_detail` | top_id、offset、limit（1–100）、period | 榜单元数据与歌曲 |
| `client.recommend.get_web_home_feed` | page（从 1 开始）、seen_shelves、cached_shelf_ids、显式 Credential | 个性化 Feed 楼层 |
| `client.recommend.get_web_songlists` | offset、limit（1–100） | 公共推荐歌单摘要 |
| `client.recommend.get_web_newsongs` | kind（上游新歌类型） | 公共新歌列表 |
| `client.recommend.get_home_module` / `_with_credential` | module_id、shelf_id、seen_ids、可选显式 Credential | 手机端首页单楼层刷新（卡片含 song_id/cover/tempVKey） |
| `client.recommend.get_home_feed_modules` / `_with_credential` | seen_ids、可选显式 Credential | 手机端首页整页楼层（含 `extra_info.moduleID`、标题与卡片） |
| `client.recommend.get_minister_recommendations` / `_with_credential` | seen_ids、可选显式 Credential | 首页“大家都在听”36 首推荐（完整 Song） |
| `client.recommend.get_minister_recommendations_detailed` / `_with_credential` | seen_ids、可选显式 Credential | 推荐歌曲、服务端标题与首页入口卡 `shortcuts` |
| `client.search.search_songlists` | keyword、num、page（从 1 开始） | Android 歌单搜索分页，兼容数字/字符串字段 |

### 同账号跨平台当前播放

```rust
let snapshot = client
    .device_playback
    .get_other_platform_current_playlist_for(&credential)
    .await?;
```

也可调用 `get_other_platform_current_playlist()` 使用客户端当前凭证，或调用
`get_other_platform_current_playlist_with_cancellation(credential, cancellation)` 取消请求。
该接口只读取 `music.richFlag.listening / GetOtherPlatCurrentPlaylist`，需要登录，使用安全读重试
类别并限制响应大小；它不执行接管或播放控制。

`OtherPlatformCurrentPlaylist` 暴露响应中的 `ct`、`cv`、秒单位的 `update_timestamp_sec`、
`play_list`、`listening_song_id`、`text` 和秒单位的 `keep_sec`。可用
`display_text()` 解码已观察到的 `text` 内层 JSON（`txt`、`songName`）。该响应本身不含
精确播放位置或播放模式；`play_list` 是上游当前快照中的歌曲 ID 列表，不是完整播放队列状态。
空快照中的 `playList: null` 解码为空列表。

播放器适配器在明确发生播放/暂停/进度更新时，如决定发布当前状态，可显式调用
`report_listening_music(&ListeningMusicReportRequest, &Credential, cancellation)`。这是有副作用的状态写入，
不会由快照读取自动触发，也设置为不自动重试。`remaining_time_ms` 与 `song_play_time_ms` 按观察到的
移动端契约分别表示剩余时长和曲目总时长（毫秒）；当前进度须由调用方计算，避免误把剩余时长当作位置。
该上报不是专用接管命令，且是否会触发其他设备暂停仍应由宿主用测试会话核验。
回执中的 `need_play_list` 是移动端客户端“下次附带播放列表”的提示，不是失败标志：成功上报也会返回 `1`。
客户端默认平台不是 Android 时，本方法会改用移动端 CGI 配置（QIMEI、GetSession、authst）发送上报，
并覆盖 `comm` 的 `ct`/`cv`/`chid`/`platform` 为调用方平台的标记（例如桌面为 `ct=19, cv=2201`）。
live 验证（2026-12-18）显示：直接用 Desktop 配置（`ct=19`）上报会返回 `code=0`，但
`GetOtherPlatCurrentPlaylist` 不会更新；只有携带移动端会话字段的请求才会真正写入快照。

同模块还提供跨设备记录的一组接口：

```rust
let devices = client.device_playback.get_listening_device_list().await?;
for device in &devices {
    println!("{} {} ct={} sync={}", device.uid, device.text, device.ct, device.sync_enabled());
}
// 显式指定账号快照，不继承 Client 默认账户：
let devices = client.device_playback.get_listening_device_list_for(&credential).await?;
client.device_playback.set_sync_status(&uid, ListeningSyncStatus::Disabled).await?;
client.device_playback.delete_listening_device(&uid).await?;
```

`GetOtherPlatCurrentPlaylist` 的响应本身不含设备身份；`GetListeningDeviceList` 把
`ct + updateTimestampSec` 映射到具体设备的 `uid`、显示名 `text`、`closeSync` 和更新时间。
`ListeningDevice::sync_enabled()` 按官方客户端语义返回 `close_sync != 1`；`ListeningSyncStatus`
以 `1 = 启用`、`2 = 停用` 发送 `SetSyncStatus`。`SetSyncStatus` 与 `DeleteListeningDevice` 都是
远端状态写入，使用 `RetryClass::Write`，不会在结果不明的网络失败后自动重放。`uid` 为空、超长或含空白
会在发送前返回 `ValueError`。

live 检查（2026-12-18）显示 `GetListeningDeviceList` 只接受 Android CGI 配置：同一请求用 Desktop 配置
返回 `code=22006, itemList=null`，用 Android 配置返回设备列表（例如 `uid=6883722790, ct=19, text=PC端 PC`
与 `uid=6885464536, ct=11, text=手机端 iQOO 13`）。客户端平台不是 Android 时，这些方法会自动改用
Android 配置发送。设备列表中的 `ct + updateTimestampSec` 可与当前快照匹配，从而确认快照来自哪台设备。

> **互操作边界：** Android 20.7.0.8 静态调用链与受控运行日志确认了上述 module/method 及
> `u6.y.qq.com/cgi-bin/musics.fcg` 路径；本实现通过现有签名 CGI transport 发出请求。
> 该版本日志 URL 还包含不透明的 `cgiKey` 查询参数。它的生成/含义尚未复现，因此此库接口
> 尚未宣称与移动端请求逐字节等价，也没有执行 live 接口验证。状态上报是显式写入接口；
> 本模块未提供专用“接管”命令，也未验证上报会使其他设备暂停。

个性化 Web Feed 必须显式提供凭据，不修改或继承 Client 的默认账户。上述公共 Web 方法
显式使用匿名身份，即使 Client 默认平台为 Android 或已经登录也不带入该账户。
CGI 的空 Cookie header 是隔离信号，自定义 transport 不得移除它再从 Cookie jar 补登录信息。

`FeedCard` 暴露 `id`、`title`、`subtitle`、`cover_url`、`play_count`、`kind`、`scheme` 与
`target`。`play_count` 取自 `miscellany.cnt_content`；`target: Option<FeedCardTarget>` 把受约束的
`qqmusic://qq.com/...` scheme 解析为 `Album`（`/ui/album`）、`Playlist`
（`/ui/gedan|playlist|songlist`）、`Artist`（`/ui/singer|artist`）、`Song`（`/ui/song`）、
`Mv`（`/ui/mv`）或 `Url`（`/ui/openUrl`，只接受 `https://y.qq.com/...`）。未知、畸形或带
用户信息/显式端口的 scheme 保留原始 `scheme` 并让 `target = None`，不会令整个 shelf 解码失败。

Web Discovery 与推荐区分合法空列表、未知卡片类型和畸形数据：未知类型保留为 `Other`；
缺失列表或畸形条目返回错误，不转为空成功。歌单搜索兼容方法允许跳过单个非对象条目，
但保留上游 `total`，它不等于当前页有效条目数量。
封面地址属于元数据，不代表下载许可；宿主仍需校验 origin、重定向和资源大小。

### Android 听歌流水上报（play_report）

```rust
let mut request = client.play_report::PlayDurationReportRequest::new(97_773, 60, 269_000);
request.vkey = "vkey".into();
request.singer_id = 4558;
request.co_singer = "周杰伦".into();
client
    .play_report
    .report_play_duration(&request, &credential, cancellation)
    .await?;
```

`play_report` 对应 Android 客户端在切歌/播放结束时提交的 `imusic_tj` 流水：向
`stat6.y.qq.com/android/fcgi-bin/imusic_tj` POST gzip 压缩的 XML，响应为 5 字节前缀
加 zlib 压缩 JSON。该接口需要登录凭证，构造 `timekey` 与 `string27` 场景统计，并固定使用
`RetryClass::Write`，网络结果不明时不会自动重放。它只写入单曲播放时长，不读取逐条听歌历史；
是否上报、何时上报以及去重由宿主控制。`PlayDurationReportRequest::new` 会填充与移动端一致的
场景默认值，调用方可在上报前覆盖 `vkey`、`singer_id`、`co_singer` 等字段。

### 批量 CGI 请求

多个请求合并为一次 `req_0..req_N` 调用，减少网络往返（对应参考库 `client.gather`）：

```rust
let reqs: Vec<(&str, &str, serde_json::Value)> = mids.iter()
    .map(|m| ("music.trackInfo.UniformRuleCtrl", "CgiGetTrackInfo",
             json!({"ctx": 0, "client": 1, "types": [0], "modify_stamp": [0], "mids": [m]})))
    .collect();
// 每个子请求返回固定形状 CgiReply { code, data }, 不因单个子请求的业务错误码整体失败
let replies = client.request_cgi_batch(&reqs, &Default::default()).await?; // Vec<CgiReply<Value>>
// 或要求全部成功并直接反序列化: let typed: Vec<QuerySongResponse> = client.cgi_batch(&reqs, &Default::default()).await?;
```

### CGI 响应契约（`CgiReply`）

transport 层（`Client::request_cgi` / `ApiContext::request_cgi`）**始终**返回固定形状
`CgiReply { code, data }`，不解释业务错误码（已移除旧的 `allow_error_codes` /
`parse_on_allow` 多态返回）：

```rust
use qqmusic_api::CgiReply;

// 普通接口: 成功才返回 data, code != 0 时映射为错误
let data: serde_json::Value = reply.require_success()?;

// 需要解释特殊状态码的接口 (如登录): 直接读取 code
if reply.code == 20276 { /* 需要验证码 */ }
```

`CgiReply::require_success_allowing(&[10007])` 允许透传"携带有效数据的业务状态码"
（如曲谱不存在 10007）。

### 代理

创建客户端时指定 HTTP 代理（`Client::new_with_proxy`）：

```rust
let client = Client::new_with_proxy(None, None, Some("http://127.0.0.1:7890"))?;
```

注入自定义 HTTP 传输（超时 / allowlist / 取消由实现自行保证）：

```rust
use std::sync::Arc;
use qqmusic_api::{ApiTransport, Client};

let transport: Arc<dyn ApiTransport> = Arc::new(/* 你的实现 */);
let client = Client::new_with_transport(None, None, transport);
```

> 说明：当前仅支持 HTTP 代理；未暴露 DNS resolver/resolve 配置。手机 / PC 客户端
> MQTT 扫码登录使用独立的 WebSocket 连接，不经过该代理，也不走 `ApiTransport`。

### 限流

客户端内置令牌桶限流（默认 10 请求/秒、突发容量 50，与参考库一致），
避免触发服务端 `2001` 限流。可通过 `Client::context().limiter` 调整。

### 设备指纹持久化

Android 平台的 QIMEI（设备身份）可持久化，避免每次重启重新申请：

```rust
client.save_device(std::path::Path::new("device.json"))?;
// 下次启动:
let client = Client::new(None, None)?;
client.load_device(std::path::Path::new("device.json"))?;
```

需要可复现且内部一致的 Android 设备快照时，可用
`Device::with_profile(DeviceProfile::{Vivo, Xiaomi, Oppo}, seed)` 生成。设备档案会统一
board、product、model、fingerprint、系统版本及 QIMEI 请求字段，避免手工混搭字段。

> 说明：Android session 是**账号运行态**（按 `musicid` 缓存在内存中），不属于
> 设备身份，不随 `save_device` 持久化；每次启动会按需重新申请。

### 凭证管理（多账号 + 自动刷新）

`CredentialStore` 提供多账号管理与过期自动刷新，持久化通过可插拔的
`CredentialPersist` 后端委托给宿主：

- 默认 `FileCredentialPersist` 为**明文 JSON，仅限开发环境**；
- 生产环境请实现安全后端（系统 Keychain / 加密文件），再以
  `from_backend` / `with_backend` 注入；
- `Credential` 的 `Debug` 已对令牌字段做 redaction，不会泄漏进日志。

```rust
use qqmusic_api::{CredentialPersist, CredentialStore, FileCredentialPersist};

// 开发环境: 明文 JSON 文件后端
let store = CredentialStore::load(Path::new("accounts.json"))
    .unwrap_or_else(|_| CredentialStore::new())
    .with_path(Path::new("accounts.json"));

// 生产环境: 宿主实现安全后端
struct SecureBackend { /* ... */ }
impl CredentialPersist for SecureBackend {
    fn load(&self) -> qqmusic_api::Result<Option<String>> { /* 系统安全存储读取 */ }
    fn save(&self, data: &str) -> qqmusic_api::Result<()> { /* 加密落盘 */ }
}
let store = CredentialStore::from_backend(SecureBackend { /* ... */ })?;

// 登录成功后添加账号并持久化
store.add(credential)?;                 // 空库自动设为当前账号
store.set_current(musicid)?;            // 切换账号
store.apply_current(&client)?;          // 应用到客户端
store.ensure_current(&client).await?;   // 过期时自动 refresh_credential
```

### QMC 加密音质解密

`qqmusic_api::qmc` 提供 QMCDecode QMCv2 Map/分段 RC4 解密与 EKey 还原，详见 [下载歌曲](./download.md)。

### 歌词解析（LRC / QRC）

`qqmusic_api::lyric_parser` 提供结构化歌词，详见 [下载歌曲](./download.md)。

### HTTP 服务

参考库的 `web/` 目录提供了 HTTP 服务封装；本仓库以示例形式提供
`examples/web_server.rs`（基于 axum）：

```bash
cargo run --example web_server
curl 'http://127.0.0.1:3000/search?keyword=周杰伦&num=3'
curl 'http://127.0.0.1:3000/song/url?mid=0039MnYb0qxYhV'
```

## 分页

支持连续翻页：`Pager` 通用分页器 + `page` / `offset` 便捷策略。
每次 `new` / `page` / `offset` 默认最多拉取 `DEFAULT_PAGER_LIMIT`（100）页，防止错误的分页策略无限请求；
需要明确遍历更多页时调用 `.with_limit(n)`，确实需要关闭保护时调用 `.without_limit()`。

```rust
use qqmusic_api::{Pager, offset, page};
use serde_json::json;

// offset 策略示例: 拉取排行榜歌曲
let mut pager = offset(
    "offset", "num",
    json!({"topId": tid, "offset": 0, "num": 10}),
    {
        let client = client.clone();
        move |params| {
            let client = client.clone();
            Box::pin(async move {
                Ok::<_, qqmusic_api::QmError>(
                    client.top.get_detail(
                        params["topId"].as_i64().unwrap(),
                        params["num"].as_i64().unwrap(),
                        params["offset"].as_i64().unwrap() / params["num"].as_i64().unwrap() + 1,
                        true,
                    ).await?
                )
            })
        }
    },
    |resp: &qqmusic_api::models::top::TopDetailResponse| resp.songs.len() >= 10,
).with_limit(10);   // 可选: 覆盖默认的 100 页上限

let songs = pager.collect_items(|r| r.songs.clone()).await?;   // 跨页展开条目
// 或: let pages = pager.collect().await?;                       // 收集各页响应
```

## song（歌曲）

```rust
// 批量获取歌曲信息
song.query_song(&[SongQueryInfo::by_id(id)]) -> QuerySongResponse
song.query_song(&[SongQueryInfo::by_mid(mid)]) -> QuerySongResponse

// 获取播放链接
song.get_song_urls(&[SongFileInfo], &SongFileType, credential: Option<&Credential>) -> GetSongUrlsResponse
song.get_cdn_dispatch() -> GetCdnDispatchResponse

// 公开歌曲页链接
canonical_song_url(song_id: &str) -> Option<String>            // 经过校验的 https://y.qq.com/ 页面

// 可用音质与媒体来源 (播放器入口)
song.available_qualities(&song) -> Vec<SongQuality>
song.get_best_song_url(&song, credential, allow_encrypted) -> (SongQuality, GetSongUrlsResponse)
song.media_source(&song, credential, allow_encrypted) -> MediaSource
song.best_playable(&song, credential, allow_encrypted) -> MediaSource
song.download_quality(&song, quality, credential) -> (Vec<u8>, String)
song.download_best(&song, credential) -> (SongQuality, Vec<u8>, String)

// 详情 / 相似 / 标签
song.get_detail(value: &str /* id 或 mid */) -> GetSongDetailResponse
song.get_similar_song(songid) -> GetSimilarSongResponse
song.get_labels(songid) -> GetSongLabelsResponse
song.get_other_version(value) -> GetOtherVersionResponse
song.get_producer(value) -> GetProducerResponse

// 手机端歌曲数据 (全部匿名可用)
song.get_relate_info(mid, simple: bool) -> GetRelateInfoResponse   // 歌曲百科: 创作背景/获奖/公司/曲风/语种/词曲编分工
song.get_genre(songid) -> GetSongGenreResponse                     // 曲风标签 (id/name/跳转 scheme)
song.get_bullets(subject_id, start_time_sec) -> GetFeedBulletsResponse   // 歌曲弹幕, 按播放秒数分批
song.get_bullets_with_cancellation(subject_id, start_time_sec, token) -> GetFeedBulletsResponse
song.get_bullets_count(subject_id) -> GetBulletsCountResponse      // 弹幕累计互动数
song.get_listening_entrance(songid) -> QueryListeningEntranceResponse    // “正在听”: 在线人数/留言/听众头像

// 关联
song.get_related_songlist(songid, last: &[i64]) -> GetRelatedSonglistResponse
song.get_related_mv(songid, last_mvid: Option<&str>) -> GetRelatedMvResponse

// 曲谱
song.get_sheet(mid, SheetType::User /* 或 EngineAi / ChongChong */) -> GetSheetResponse
song.has_sheet(mid) -> HasSheetMusicResponse

// 收藏数
song.get_fav_num(&[songid]) -> GetFavNumResponse

// 桌面客户端互操作 — Raw 透传 (schema 未 live 验证)
song.raw_is_song_fan_by_mid(param, credential) -> Value   // 检查是否已收藏 (需要登录)
song.raw_get_fav_songlist(param, credential) -> Value      // 收藏歌曲列表 (需要登录)
song.raw_get_url_vkey(param) -> Value                      // 桌面端下载链接 (GetUrl)
```

文件类型（`modules::song`）：
- `SongFileType::{Mp3_128, Mp3_320, Flac, Master, Atmos2, Atmos51, Atmos71, AtmosDb, Nac, Ogg640, Ogg320, Ogg192, Ogg96, Acc192, Acc96, Acc48, DtsX}`
- `EncryptedSongFileType::{Flac, Master, Vinyl, Atmos2, ...}`（走 `GetEVkey`）
- `SpecialSongFileType::{Try, Accom, Piano, Guzheng, ...}`
- `RingSongFileType::{Ring128, Ring96, Ring48}`

`get_other_version` 的 `versionList[]` 每项是完整 `Song`，`Song::version` 保留版本码
（0 原版 / 3 Live / 52 女声版 …），版本名则在 `title` 后缀里（如 `晴天 (Live)`）；
同歌名的多个版本只能靠这两者区分。`version` 同时接受数字与数字字符串，缺省/异常回退 0。

手机端数据接口要点：

- `get_relate_info` 的 `authors[].author_type` 是职责码（0 演唱 / 1 作曲 / 11 作词），用 `GetRelateInfoResponse::author_names(author_type)` 直接取名单；单曲一次请求，建议缓存。
- `get_bullets` 的 `subjectId` 传歌曲 mid（`subjectType` 固定 0），`startTime` 是播放进度秒数；单次响应可达数百 KB，按 `endTime` 分段拉取。曲末之后服务端会返回 `normal: null`（已按空数组处理），且 `hasMore` 仍可能为 1，不能单靠它判断结束；应结合歌曲时长与 `endTime` 停止。MV 弹幕走同一服务，`subjectId` 传 MV vid、`subjectType` 用 250/251，暂未封装。
- `get_listening_entrance` 的 `message` 常回空对象，模型已容错；`cnt` 实时变化。

播放器取流推荐 `best_playable`：它按 `available_qualities` 从高到低尝试，仅当前档位
权限不足或不可播时降级，并返回第一个 `MediaSource::playable()` 的来源；限流、鉴权失效、
协议或网络错误会立即返回。`media_source` 只解析最高可用档位；`download_best` 在权限错误时
继续降档下载/解密。完整示例见 [下载歌曲](./download.md)。

`SongFileInfo` 构建器：

```rust
SongFileInfo::new(mid)
    .with_type(SongFileType::Flac)                 // 或 .with_type_ref(&SongFileType::Flac)
    .with_song_type(0)
    .with_media_mid(media_mid)
```

## search（搜索）

```rust
search.search_by_type(keyword, SearchType, num, page, selectors: &[SearchSelector], searchid, highlight)
    -> SearchByTypeResponse
// 字段: song/singer/album/songlist/mv/user/audio_alum, nextpage, total_num 等

search.search_songs(keyword, num, page) -> Vec<Song>              // 歌曲搜索快捷封装，仅返回当前页 Song
search.general_search(keyword, page, num, searchid, page_start, highlight) -> GeneralSearchResponse
search.get_hotkey() -> HotkeyResponse
search.get_hotkey_all_business() -> GetHotkeyAllBusinessResponse  // 手机端多榜热搜, 匿名可用
search.complete(keyword) -> CompleteResponse
search.quick_search(keyword) -> QuickSearchResponse
```

`get_hotkey_all_business` 一次返回 5 个业务榜（`hotkey` 热门搜索 / `weibo` 微博热搜 / `collect` 收藏人气榜 / `tiktok` 抖音热搜 / `audiobook` 听书热搜）：`businesses` 是榜单元信息，`hotkeys_of(business)` 取对应榜的热搜词（`query` / `description` / `score` / `jump_url` 等）。响应可达 300 KB 级。

`search_songs` 只返回当前页的 `Song` 基础模型；需要筛选/原唱等搜索元数据时使用
`search_by_type(..., SearchType::Song, ...)` 并读取 `SongSearch`。`SongSearch::tag` 是服务端原样角标码，
已观察到 `11` 表示“原唱”，官方客户端可据此展示原唱标签。

`SearchType` 枚举：`Song(0)` `Singer(1)` `Album(2)` `Songlist(3)` `Mv(4)` `Lyric(7)` `User(8)` `Ringtone(10)` `AudioAlbum(15)` `Audio(18)`。

## singer（歌手）

```rust
singer.get_singer_list(area, sex, genre) -> SingerTypeListResponse
singer.get_singer_list_index(area, sex, genre, index, page, num) -> SingerIndexPageResponse
singer.get_info(mid) -> HomepageHeaderResponse        // Android
singer.get_tab_detail(mid, TabType, page, num) -> HomepageTabDetailResponse
singer.get_tab_detail_with_options(mid, TabType, page, num, OrderType, Option<SingerTabExtension>) -> HomepageTabDetailResponse
singer.get_desc(&[mids], ex_singer, wiki_singer, group_singer, pic, photos) -> SingerDetailResponse
singer.get_similar(mid, number) -> SimilarSingerResponse
singer.get_songs_list(mid, num, page) -> SingerSongListResponse
singer.get_songs_list_with_order(mid, num, page, OrderType) -> SingerSongListResponse
singer.get_album_list(mid, num, page) -> SingerAlbumListResponse
singer.get_album_list_with_filter(mid, num, page, OrderType, Option<AlbumFilterType>) -> SingerAlbumListResponse
singer.get_mv_tag(mid) -> SingerMvTagResponse
singer.get_mv_list(mid, num, page) -> SingerMvListResponse
singer.get_mv_list_with_filter(mid, num, page, OrderType, Option<i64>) -> SingerMvListResponse
```

枚举：`AreaType` `GenreType` `SexType` `IndexType` `TabType` `OrderType` `AlbumFilterType`。
主页扩展参数使用 `SingerTabExtension::{Album(AlbumTabOptions), Video(VideoTabOptions)}`；专辑可筛选
Studio/Live/EP，视频可按标签过滤并请求标签列表。原有列表方法保持兼容：歌曲、专辑和 MV 默认按热度，
主页 Tab 默认按最新排序。

## album（专辑）

```rust
album.get_detail(value /* id 或 mid */) -> GetAlbumDetailResponse
album.get_song(value, num, page) -> GetAlbumSongResponse
album.get_new_album(area, num, page) -> GetNewAlbumResponse
```

> ⚠️ `album.fav_album` / `album.del_fav_album` 属于 **Experimental** 写接口
> （`AlbumFavWrite / FavAlbum / CancelFavAlbum`，语义未 live 验证），
> 默认不编译，需启用 `--features experimental`。详见 [experimental](./experimental.md)。

## lyric（歌词）

```rust
lyric.get_lyric(value, song_type, qrc, trans, roma, singing_annotations) -> GetLyricResponse
// 钉 Web + 未签名 musicu.fcg；同时带 songMID/songMid（数字 id 则 songID）
// crypt 默认省略；需要加密字段时用 get_lyric_with_crypt(..., Some(1))
// GetLyricResponse::parse 对加密字段就地解密（不是下游 LyricDocument）
lyric.get_lyric_with_crypt(..., crypt: Option<i64>) -> GetLyricResponse
lyric.get_singing_annotations_info(songid) -> GetSingingAnnotationsInfoResponse
lyric.get_multi_style_trans_lyric(songid) -> BatchGetMultiStyleTransLyricResponse
lyric.is_ai_dict_exists(songid) -> IsAIDictExistsResponse
lyric.get_ai_dict(songid) -> GetAIDictResponse
```

## mv（MV）

```rust
mv.get_detail(&[vid]) -> GetMvDetailResponse
mv.get_mv_urls(&[vid]) -> GetMvUrlsResponse  // 默认 H.264 (264)
mv.get_mv_urls_with_format(&[vid], 264 | 265) -> GetMvUrlsResponse
mv.get_mv_list(area, version, order, num, page) -> GetMvListResponse
```

## top（排行榜）

```rust
top.get_category() -> TopCategoryResponse
top.get_detail(top_id, num, page, tag) -> TopDetailResponse
```

## songlist（歌单）

```rust
songlist.get_detail(songlist_id, dirid, num, page, onlysong, tag, userinfo) -> GetSonglistDetailResponse
songlist.create(dirname, credential) -> CreateDeleteSonglistResp          // 需要登录
songlist.delete(dirid, credential) -> CreateDeleteSonglistResp            // 需要登录
songlist.add_songs(dirid, &[(song_id, song_type)], tid, credential) -> bool
songlist.del_songs(dirid, &[(song_id, song_type)], tid, credential) -> bool
songlist.reorder_songs(dirid, &[(song_id, song_type)], tid, credential) -> bool
songlist.like_song(&[(song_id, song_type)], credential) -> bool   // 添加到"我喜欢"(dirid=201)
songlist.unlike_song(&[(song_id, song_type)], credential) -> bool

// 桌面客户端互操作 — Raw 透传 (schema 未 live 验证)
songlist.raw_get_uniform_song_detail(param, credential) -> Value       // 歌单歌曲详情 (dirId=201 为"我喜欢")
songlist.raw_get_song_detail_info_list_by_dirid(param, credential) -> Value
songlist.raw_is_playlist_fan(param, credential) -> Value               // 检查歌单是否已收藏 (需要登录)
songlist.raw_seq_songlist(param, credential) -> bool                   // 歌单排序 (需要登录)
songlist.raw_cancel_fav_audio(param, credential) -> Value              // 取消收藏长音频 (需要登录)
```

`add_songs`、`del_songs`、`reorder_songs` 接受读取接口或 `Song::r#type` 提供的歌曲类型，并在写请求边界
转换成上游要求的 `songType` 值。`reorder_songs` 的列表必须包含歌单内全部歌曲的新顺序。

## sound_power（音响力）

```rust
sound_power.get_detail(credential) -> SoundPowerDetailResponse
sound_power.get_hugevip_rule(credential) -> HugevipLevelRuleResponse
sound_power.get_friend_rank(offset, limit, last_uin, rankno, credential) -> FriendRankResponse
sound_power.like_friend(uin, cancel, credential) -> LikeFriendResponse
sound_power.set_rank_privacy(status, credential) -> SetRankPrivacyResponse
sound_power.get_medal_entry(enc_uin, credential) -> SoundPowerMedalEntryResponse
sound_power.get_tasks(credential) -> ActTaskModulesResponse
sound_power.get_tasks_with(act_id, Option<&[String]>, credential) -> ActTaskModulesResponse
```

该模块所有请求都需要登录。`credential` 为 `Some` 时使用该显式账户，不会切换或修改 `Client` 的默认账户；
为 `None` 时使用客户端当前凭证。点赞和隐私设置是写操作，调用方应自行防止重复提交。

## listen_report（听歌报告）

```rust
listen_report.get_home(date: Option<&str>, credential) -> ListenReportHomeResponse
listen_report.get_overview(credential) -> ListenReportOverviewResponse
listen_report.get_listen_age(credential) -> ListenReportAgeResponse
listen_report.get_mood_report(credential) -> ListenReportMoodResponse
listen_report.get_mood_curve(month: Option<&str>, credential) -> ListenReportMoodCurveResponse
listen_report.get_taste_diversity(credential) -> ListenReportTasteDiversityResponse
listen_report.get_taste_diversity_trends(credential) -> ListenReportTasteDiversityTrendsResponse
listen_report.get_star_atlas(credential) -> ListenReportStarAtlasResponse
listen_report.get_star_atlas_singer_detail(singer_id: i64, credential) -> ListenReportStarAtlasSingerDetailResponse
listen_report.get_lyric_keyword(credential) -> ListenReportLyricKeywordResponse
listen_report.get_listen_time(select_type: Option<i64>, credential) -> ListenReportListenTimeResponse
listen_report.get_included_devices(credential) -> ListenReportIncludedDevicesResponse
listen_report.get_moment_cards_by_date(date: Option<&str>, credential) -> ListenReportMomentCardsResponse
listen_report.get_play_curve(start_date: Option<&str>, end_date: Option<&str>, credential) -> ListenReportPlayCurveResponse
```

对应官方新版听歌报告 H5（`i2.y.qq.com/n3/client/pages/listen_report_new/`）使用的
`music.individuation.*` 接口，全部需要登录；`credential` 语义与 `sound_power` 相同。
`date` / `start_date` / `end_date` 接受 8 位 `YYYYMMDD`（也接受 `YYYY-MM-DD`，会规整为 8 位；
主页传 6 位 `YYYYMM` 服务端会返回 `code=1`），`month` 接受 6 位 `YYYYMM`。
`get_home` 返回主页全部卡片（音乐年龄 / 心情 / 听歌时长 / 口味多样性 / 今日音乐时刻 / 听歌护照 /
歌手星图 / 月度之歌 / 月度艺人 / 歌词关键词 / 口味相似度 / 我的轨迹 / 听力报告 / 听歌画像等）。

> 口味相似度详情（`TasteSimilaritySvr/*`）、听歌护照（`ListenPassportSvr/*`）与
> `GetListenReportHomeShare` 在登录态下仍返回 `500031`，暂未封装。

## comment（评论）

```rust
comment.get_song_comments(&SongCommentsRequest) -> SongCommentsPage
comment.get_song_comments_with_cancellation(&SongCommentsRequest, CancellationToken) -> SongCommentsPage
comment.get_song_comments_with_credential(&SongCommentsRequest, Option<&Credential>) -> SongCommentsPage
comment.get_song_comments_with_credential_and_cancellation(&SongCommentsRequest, Option<&Credential>, CancellationToken) -> SongCommentsPage
comment.song_comments_pages(SongCommentsRequest, CancellationToken) -> Pager<SongCommentsPage>
comment.get_comment_count(biz_id, CommentBizType, biz_sub_type) -> CommentCountResponse
comment.get_hot_comments(biz_id, page_num, page_size, last_seq, CommentBizType, sub_type) -> CommentListResponse
comment.get_new_comments(biz_id, page_num, page_size, last_seq, CommentBizType, sub_type) -> CommentListResponse
comment.get_recommend_comments(biz_id, page_num, page_size, last_seq, CommentBizType, sub_type) -> CommentListResponse
comment.get_moment_comments(biz_id, page_size, last_pos, CommentBizType, sub_type) -> MomentCommentResponse
comment.add_comment(biz_id, content, reply_cmt_id, CommentBizType, sub_type, credential) -> AddCommentResponse
comment.set_comment_praise(cm_id, liked: bool, credential) -> PraiseCommentResponse
comment.delete_comment(cm_id, credential) -> bool

// 桌面客户端互操作 — Raw 透传 (schema 未 live 验证)
comment.raw_get_reply_comments(param, credential) -> Value   // 回复列表
comment.raw_update_hot_comment(param, credential) -> Value   // 更新热评状态 (需要登录)
```

`CommentBizType`：`Song(1)` `Album(2)` `Mv(4)` `Songlist(3)` `Singer(4)` `Video(5)` `Audio(6)` `AudioAlbum(7)`。
歌曲类型默认子类型 `biz_sub_type = 2`。

`get_song_comments` 每次只取一页，`limit` 是期望大小，允许返回额外条目。`song_comments_pages`
按需取页，无总评论数限制；用 `next().await` 消费和释放各页，避免 `collect()` 累积整个评论区。
每页响应有独立的 4 MiB 解压字节保护及取消支持，详见 [QQ 协议与宿主边界](api-ownership.md)。

默认评论读取接口始终按匿名身份请求，不继承 Client 登录态；需要让 `IsPraised` 等字段反映查看者时，
用 `get_song_comments_with_credential` 显式传 `Some(&credential)`，传 `None` 仍保持匿名。
`CommentItem::location` 是服务端下发的 IP 属地文本。`add_comment`、`set_comment_praise`（`Type=1`
点赞 / `Type=2` 取消点赞）与 `delete_comment` 属于远端写入，使用 `RetryClass::Write`，结果不明时
不会自动重放；`AddCommentResponse` 与 `PraiseCommentResponse` 保留 `sub_code` / `msg`，可通过
`succeeded()` 判断业务是否成功。

## recommend（推荐）

```rust
recommend.get_home_feed(page, direction, s_num, v_cache) -> RecommendFeedCardResponse
recommend.get_guess_recommend(credential) -> GuessRecommendResponse
recommend.get_autoplay(song_ids: &[i64], amount) -> GetAutoPlayListResponse  // 队列续推, 单次上限 50
recommend.get_guess_recommend_with_request(request, credential) -> GuessRecommendResponse
recommend.get_radar_recommend(page) -> RadarRecommendResponse
recommend.get_radar_recommend_with_request(request, credential) -> RadarRecommendResponse
recommend.get_recommend_songlist(page, num) -> RecommendSonglistResponse
recommend.get_recommend_newsong(type) -> RecommendNewSongResponse
recommend.get_daily_recommendation(credential) -> DailyRecommendationResponse  # 账号临时 songlist_id
recommend.get_home_feed_modules(seen_ids) -> Vec<HomeModule>          # 整页 feed, 含 moduleID/标题
recommend.get_home_feed_modules_with_credential(seen_ids, credential) -> Vec<HomeModule>
recommend.get_home_module(module_id, shelf_id, seen_ids) -> HomeModule
recommend.get_home_module_with_credential(module_id, shelf_id, seen_ids, credential) -> HomeModule
recommend.get_minister_recommendations(seen_ids) -> Vec<Song>
recommend.get_minister_recommendations_with_credential(seen_ids, credential) -> Vec<Song>
recommend.get_minister_recommendations_detailed(seen_ids) -> MinisterRecommendations  # { title, songs, shortcuts }
recommend.get_minister_recommendations_detailed_with_credential(seen_ids, credential) -> MinisterRecommendations
```

手机端首页推荐位由**服务端下发**，客户端的正确做法是：

1. `get_home_feed_modules(seen_ids)` 拉整页 feed（`direction/page/client_time/v_uniq/ext{has_login,bluetooth}`，Android comm），每个楼层的 `HomeModule::module_id` 取自 `extra_info.moduleID`；
2. 取推荐歌曲那一层（shelf `207`，或任意 `minister@…` 模块），其 `module_id` 可能是 `minister@1@<种子歌曲id>`、`minister@5@liked_songs`、`minister@24@new_user_songs` 等，**标题也随之变化**；
3. “换一批”时用该 `module_id` + shelf id 调 `get_home_module`（`refresh_info` 协议）。

`get_autoplay` 与 `get_guess_recommend`（电台流）互补：传入当前队列最近的 1–3 首 songid，服务端按队列续推完整曲目，单次上限 `modules::recommend::MAX_AUTOPLAY_AMOUNT = 50`；`GetAutoPlayListResponse::songs()` 直接取曲目列表，`song_col_cnt` 是播放量文案（如 `2000w+`）。

`get_minister_recommendations_detailed` 已按此实现：先读整页 feed 的 207 楼层，缺失时才退回硬编码的 `minister@5@liked_songs` 刷新。该接口固定按 Android 平台构造 comm/UA：Web 布局下服务端不会下发 minister 楼层（shelf 207）。`get_minister_recommendations` 是其上的便捷封装：去重后批量补全为完整 `Song`；`get_minister_recommendations_detailed` 还返回服务端下发的楼层标题，供宿主直接展示真实文案。标题按手机端规则拼成：`HomeModule::display_title()` = `title_template.replaceFirst("{String}", title_content)`，例如 `title_template = "「{String}」，这是你的惊喜好歌✨"`、`title_content = "昵称"` → `「昵称」，这是你的惊喜好歌✨`；`title_content` 也可能是歌手名、歌名或纯文案（此时模板无占位符）。原始字段分别保留在 `HomeModule::title_template` 与 `HomeModule::title` 中。

`MinisterRecommendations::shortcuts` 收集同次首页 feed 第一排（shelf 301 / `recforyou@`）的入口卡，
只保留 `type=500` 且 id 为正整数的歌单卡（如百万收藏、歌手漫游、新歌推荐），按 id 去重并过滤
游戏/活动运营位。`HomeModuleCard` 保留 `id`、`title`、`subtitle`、`cover_url`、`jump_type`、
`subtype`、`card_type`、`temp_vkey` 与 `shelf_type`。`get_daily_recommendation` 则从官方 Mac
首页解析当前账号的 `data-rid` 临时歌单入口，返回 `songlist_id`，不可当作稳定公共歌单 ID 持久化。

## user（用户）

```rust
user.get_current_profile(&Credential, CancellationToken) -> CurrentUserProfile  // 当前账号资料映射, 不串号
user.get_homepage(euin, credential) -> UserHomepageResponse      // 未登录时自动使用占位凭证
user.get_vip_info(credential) -> UserVipInfoResponse             // 需要登录
user.is_vip(credential) -> bool                                  // 绿钻/超级会员/星级会员任一权益
user.get_follow_singers(euin, page, num, credential) -> UserRelationListResponse
user.get_fans(euin, page, num, credential) -> UserRelationListResponse
user.get_friend(page, num, credential) -> UserFriendListResponse
user.get_follow_user(euin, page, num, credential) -> UserRelationListResponse
user.get_created_songlist(uin, credential) -> UserCreatedSonglistResponse
user.get_fav_song(euin, page, num, credential) -> GetSonglistDetailResponse
user.get_fav_songlist(euin, page, num, credential) -> UserFavSonglistResponse
user.fav_songlist(songlist_id, credential) -> bool               // 需要登录
user.unfav_songlist(songlist_id, credential) -> bool             // 需要登录
user.get_fav_album(euin, page, num, credential) -> UserFavAlbumResponse
user.get_fav_mv(euin, page, num, credential) -> UserFavMvResponse
user.get_music_gene(euin, credential) -> UserMusicGeneResponse
user.get_music_profile_list(credential) -> UserMusicProfileListResponse      // 听歌档案总览, 需要登录
user.get_music_profile_detail(cmd, credential) -> UserMusicProfileDetailResponse  // 某张卡的完整曲目, 需要登录
user.get_music_profile_detail_with_ext(cmd, tj_report, ext, credential) -> UserMusicProfileDetailResponse
user.get_dislike_list(cmd, page, lastid, credential) -> DislikeListData
user.add_dislike(DislikeIdType::Songs /* 或 Singers / Styles */, &[values], credential) -> bool
user.cancel_dislike(DislikeIdType, &[values], credential) -> bool
user.cancel_all_dislike_song(credential) -> bool

// 听歌档案 (music.individuation.UserMusicProfileSvr) 返回的卡片按 cmd 分类:
//   4 周榜 / 5 月榜 / 6 年榜 / 13 好友排行
//   3 曾经常听 / 17 年度曾经挚爱 / 19 那年本月回忆 / 20 那年本季回忆
//   14 语种 / 15 流派 / 22 偏爱歌手 / 7..12 晨起·上午·午休·下午·夜晚·深夜最爱

// 桌面客户端互操作 — Raw 透传 (schema 未 live 验证)
user.raw_get_user_vip_info(param, credential) -> Value   // 桌面端 VIP 查询 (SRFVipQuery_V2)
user.raw_get_user_base_info(param, credential) -> Value  // 用户基础信息 (get_user_baseinfo_v2)
user.raw_get_favor_list(param, credential) -> Value      // 收藏的电台列表
user.raw_get_collect_album_list(param, credential) -> Value // 收藏专辑列表 (GetAlbumFavInfo)
```

> ⚠️ `user.focus_singer` / `user.fav_mv` 属于 **Experimental** 写接口
> （`cgi_concern_user_v2` 的 `opertype` 正反值、`AddDelFavMV` 的 cmdtype 语义
> 均未 live 验证），默认不编译，需启用 `--features experimental`。
> 详见 [experimental](./experimental.md)。

`get_music_gene`（`music.recommend.UserProfileSettingSvr/GetProfileReport`，传目标账号的 `encuin`）返回完整的
音乐基因：`user_info_card` 保留 `head_url`、`nick_name`、`signature`、`encryption_account` 与 `preferences`；
另有 `listening_report`（当前月及按月播放数）、`sort_array` 与 `is_visit_account`（服务端 0/1 整数）。
各卡片的 `Base` 保留 `english_name`、`id`、`key_word`、`pic`、`show_type`、`slogan` 与 `type_title`，
顶层字段包含 `ages`（音乐年龄）、`bpm`（`Base` / `CardBPMActExt` / `MaxScore` / `MinScore`）、
`character_color`、`deepseek_interpretation`、`genres`、`grooving`（`Base` / `Level`）、
`main_description`（`Description` / `Bootstrapping{jump_title,logo_name,scheme,title}`）、`music_tastes`、
`personality`（`Base` / `GuideScheme` / `GuideTxt` / `RealMBTI`）、`singers`、`slow_degrees`、
`status_index`（`Base` / `ShowType`，条内保留 `StatusTimes`）与 `time_preference`；服务端返回 `null`
的列表字段按空数组处理。

`get_current_profile` 只读取当前 `Credential` 对应账号的映射项并支持取消，避免并发多账号时以其他账号资料兜底。

`get_music_profile_list` 返回若干行，每行若干卡片；`MusicProfileCard::song_ids` 是服务端排序后的歌曲 id
（卡片只带 id），再用 `get_music_profile_detail_with_ext(card.cmd, &card.tj_report, card.ext, credential)` 取完整 `tracks`（已是 `Song`，周榜约
20 KB、月/年榜约 200 KB）。`cards_with_cmd(cmd)` 可按分类筛选；同一 cmd 可能出现多张（不同年份的回忆榜、
多位偏爱歌手），必须原样传回该卡片的 `tj_report` / `ext` 才能取到对应卡片。`cmd = 13` 的“好友排行”详情会回 `39001`，好友日榜请改用
`sound_power.get_friend_rank`。匿名调用总览返回 `1000`，必须登录。

## account（显式账户读写边界）

`account::read_page` 使用 `AccountRead` 选择收藏歌曲、自建/收藏歌单列表、歌单曲目或最近播放，
返回校验后的 `AccountPage`。`account::write` 使用 `AccountWrite` 选择收藏歌曲、
歌单增删改、歌曲增删及歌单收藏；不再公开 `write_legacy(module, method, param)`。

`AccountRead::PlaylistTracks` 严格校验返回的歌单 TID。自建歌单的 DissInfo 可能仅返回
目录 ID，此时使用 `OwnedPlaylistTracks { tid, dir_id }`；`dir_id` 必须取自当前账户已验证的
自建歌单列表，不能从本次待验证响应中推导。目录别名必须一致，显式 TID 冲突仍然拒绝。

`OwnedPlaylists` 按 `offset/limit` 生成包含结束行的列表区间；`CollectedPlaylists`
从本次显式凭据取加密账户标识。翻页按原始响应行数推进，不按宿主筛选后的条目数推进。
响应偏移、页大小、总数和 `hasmore`/`bFinish` 必须一致；非空无总数页可继续，明确结束标志
可终止未知总数列表。缺失列表、重复第一页、零进展和矛盾结束标志不会被伪装成空列表成功。

两者都要求传入单次请求的 `Credential` 和 `CancellationToken`，不继承 Client 的默认账户。
歌单收藏还要求该凭据的 `encrypt_uin` 非空；不得用普通 UIN 或其他账户的身份代替。
写入使用固定 Web 请求契约，即使 Client 默认平台是 Android 也不先创建 Android session。

写请求不自动重放，返回的 `CgiReply` 保留业务码供宿主解释。网络错误、响应格式错误、
取消都不能证明远端没有产生副作用；宿主应按账户代次和写入语义决定是否执行安全读取对账，
不能把重新发送写操作当作通用恢复方式。取消之后不发布成功结果，也不撤销已发生的远端操作。

## artwork（图片）

`artwork::album(mid)` 与 `artwork::from_url(url)` 返回 URL 和已知尺寸变体；
`artwork::download(&client, url, cancellation)` 返回 `DownloadedArtwork`，不接受账户凭据。
下载只接受已验证 HTTPS 图片 URL，发送显式空 Cookie，不继承 Client 的登录账户；
禁止重定向并校验最终 URL、成功状态和 `image/*` Content-Type。

默认上限为 5 MiB。`HttpOptions::max_response_bytes` 会传递到 `TransportRequest`，
默认 transport 在解码后的响应块累计超过上限前停止，不把大响应完整读入内存再拒绝。
自定义 transport 必须遵守该字段；图片 API 也会复核返回体大小。未设置该字段的既有 API
保留原来的响应策略。取消及不合格响应不会返回图片成功结果；宿主负责缓存及 UI 映射。

## login（登录）

桌面 OAuth 授权码交换使用 `auth::exchange_oauth_code`。`OAuthExchange` 绑定 QQ/微信、
授权码、可选 gtk、当前尝试的 Cookie 和宿主时间；库负责固定端点、Web 请求格式、
不自动重试、响应解码及会话 Cookie 整理，返回 `OAuthSession`。无 Cookie 的调用显式
发送空 Cookie，不能借用 Client 的默认账户或环境 cookie jar；宿主仍负责 state/回调校验、
尝试 ownership、取消及安全存储。

响应限制 256 KiB，底层 transport 必须在读取时执行 `max_response_bytes`。错误不得包含
原始授权码、Cookie 或登录响应；输出会话和旧 payload builder 的 Debug 均隐藏秘密。
已取消、格式错误、业务失败和无效身份不产生可持久化会话；登录类型以请求选定的 provider
为准。请求载荷构造与响应字段解码均为库内实现，外部不暴露“只构造但不执行”的业务 API。

纯 URL 构造由 `LoginApi::build_oauth_authorize_url`、`build_oauth_mobile_authorize_url`
与 `build_oauth_authorize_url_for` 提供，不执行网络请求或交换授权码。桌面 QQ 二维码使用
`auth::create_desktop_qr` 和 `auth::poll_desktop_qr`。库负责
`ptqrshow`、`ptqrlogin`、`check_sig`、QQ authorize 和最终 code exchange；`ptqrtoken`
采用参考实现的 hash33 默认 0 种子，`g_tk` 采用 5381。手机 QR 系统浏览器地址使用
`auth::mobile_qr_launch_url`，OAuth 宿主回调校验共享 `auth::oauth_callback_contract`。

新挑战显式发送空 Cookie，轮询只发送该挑战的 qrsig。所有文本/图片响应有读取上限，
非轮询步骤不自动重放；桌面 QQ 实时轮询同时接受带/不带结尾分号的完整 `ptuiCB(...)`，
但仍拒绝截断、重复或尾随垃圾，以及非预期最终 URL、跨域/错路径跳转和重复授权码。
宿主仍负责登录尝试生命周期、state、窗口导航与安全持久化。

```rust
login.get_qrcode(QRLoginType) -> QR                       // QQ / WX / Mobile / Pc
login.get_qq_qr() -> QR                                   // QQ 便捷入口
login.get_wx_qr() -> QR                                   // 微信便捷入口
login.get_mobile_qr() -> QR                               // 手机客户端身份 (ct=11)
login.get_pc_qr() -> QR                                   // PC 客户端身份 (ct=19)
login.check_qrcode(&QR) -> QRLoginResult                  // QQ / 微信 HTTP 轮询
login.checking_mobile_qrcode(&QR, timeout) -> Vec<QRLoginResult>  // Mobile / Pc MQTT
login.checking_mobile_qrcode_observed(&QR, timeout, observer) -> Vec<QRLoginResult>
login.send_authcode(phone, is_encrypted, country_code) -> PhoneAuthCodeResult
login.phone_authorize(phone, is_encrypted, auth_code) -> Credential
login.check_expired(credential) -> bool
login.refresh_credential(credential) -> Credential
login.logout(credential) -> ()
```

详见 [登录](./login.md)。

## helper（上传辅助）

```rust
helper.init_upload(bus_id, &[InitUploadFileDict], credential) -> InitUploadResponse   // 需要登录 + 签名
helper.finish_upload(bus_id, &[FinishUploadResultDict], credential) -> FinishUploadResponse
helper.raw_query_update(cv) -> Value   // 客户端更新检查 (官方桌面端, Raw 透传)

// 完整 COS 上传流程 (helper_utils::UploadFileSession)
use qqmusic_api::UploadFileSession;
use std::path::PathBuf;

let files = [PathBuf::from("cover.png")];
let session = UploadFileSession::new(client.helper.clone(), "songlist")
    .with_credential(credential);
session.prepare(&files).await?;              // 可复用本次 InitUpload 计划
let objects = session.upload(&files).await?;
println!("URL: {}", objects[0].url.url);
```

`InitUploadFileDict { file_sha1, file_name, file_size }` 可由 `UploadFileSession::get_file_info(path)`
计算，`sha1_file(path)` 提供流式 SHA1 摘要。`prepare` 与 `upload` 共用 session 级事务锁，避免同一会话的
上传计划被并发覆盖；当前 `upload()` 在单个 session 内按文件顺序串行执行，不同 session 可独立并发。
`with_max_concurrency` 仅设置公开配置字段 `max_concurrency`。

## 登录会话工具

```rust
use qqmusic_api::{PhoneLoginSession, PollInterval, QRCodeLoginSession, QRLoginType};

// 手机验证码会话
let mut phone = PhoneLoginSession::new(client.login.clone(), "13800138000", false, 86);
phone.send_authcode().await?;
let credential = phone.authorize("123456").await?;

// 二维码登录会话
let mut session = QRCodeLoginSession::new(client.login.clone(), QRLoginType::Qq)
    .with_interval(PollInterval::default())        // 可用 scanned_interval() / error_interval() 查看退避
    .with_emit_repeat(false)
    .try_with_timeout(300.0)?;                     // 总超时（秒）
let qr = session.get_qrcode().await?;              // 拿到二维码给用户扫
// QQ / 微信 GUI: 循环 session.next_event().await? 逐个处理事件
// QQ / 微信汇总: session.iter_events().await? 直到终端状态才返回 Vec
// Mobile / Pc MQTT: 使用 iter_events() 或 wait_qrcode_login()；next_event() 不支持这两类
let credential = session.wait_qrcode_login().await?;
client.set_credential(credential);
```

## private_message（私信）

> 全部接口固定使用 Android 平台，需要登录。已提供类型化返回模型。

```rust
private_message.get_sessions(...) -> PrivateSessionListResponse
private_message.delete_session(session_id, super_msg_flag, credential) -> PrivateOperationResponse
private_message.get_messages(...) -> PrivateMessageListResponse
private_message.send_message(...) -> PrivateSendMessageResponse
private_message.delete_message(session_id, msg_id, super_msg_flag, credential) -> PrivateOperationResponse
private_message.clear_session(session_id, super_msg_flag, credential) -> PrivateOperationResponse
private_message.set_config(config_type, config_value, credential) -> PrivateOperationResponse
private_message.get_config(config_type, config_value, credential) -> PrivateConfigResponse
private_message.get_musician_message_card(enc_uin, credential) -> PrivateMusicianCardResponse
private_message.report_card_message_action(...) -> PrivateOperationResponse
private_message.get_chat_entries(scenes, ...) -> PrivateChatEntriesResponse
private_message.get_media_message_details(session_id, msg_ids, credential) -> PrivateMediaMessageDetailsResponse
private_message.mark_all_messages_read(cmd_flag, encrypt_uin, credential) -> PrivateOperationResponse
private_message.get_safety_hint(enc_uin, close, credential) -> PrivateSafetyHintResponse
private_message.raw_get_friendship_badge(target_enc_uin, credential) -> Value   // Raw 透传
```
