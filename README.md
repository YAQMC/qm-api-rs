# QQMusicApi (Rust)

> 纯 Rust 实现的 QQ 音乐异步 API 客户端。

独立实现的 Rust 版本，未直接使用任何上游源码文件；接口形状与协议行为参考
[L-1124/QQMusicApi](https://github.com/L-1124/QQMusicApi) (Python)，并自主实现
桌面客户端互操作所需的 `raw_*` 请求。许可证与第三方版权声明见 [LICENSE](./LICENSE) 和 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。来源审阅记录仅保留在维护者本地。

> [!NOTE]
> **音乐平台不易，请尊重版权，支持正版。**
> **维护不易，觉得不错，点个star！**

## 特性

- 🎵 涵盖常见 API：歌曲 / 搜索 / 歌手 / 专辑 / 歌词 / MV / 排行榜 / 歌单 / 音响力 / 评论 / 推荐 / 用户 / 登录 / 私信 / 听歌报告 / 跨端播放与设备同步 / 播放上报 / 上传辅助
- 🚀 调用简便，函数命名易懂，方法均带详细文档
- ⚡ 完全异步（`tokio` + 可注入 `ApiTransport`，默认 reqwest 0.12）
- 🔐 内置签名算法（`zzc_sign`）与 QRC 歌词 3DES 解密
- 📱 支持 Android / Desktop / Web 三种平台请求
- 🔁 连续翻页（`Pager`）、批量 CGI 请求（`request_cgi_batch`）、内置限流
- 🔓 内置 **QMCv2 加密音质解密**（QMCDecode Map/RC4 + EKey TEA）
- 📝 **LRC/QRC 歌词解析器**（`lyric_parser`）
- 👥 **多账号凭证管理**（`CredentialStore` 持久化 + 自动刷新）
- 🌐 **HTTP 代理支持**（`Client::new_with_proxy`；MQTT 登录 WebSocket 为独立连接，不受该代理控制）
- 🧰 附带 axum HTTP 服务示例（`examples/web_server.rs`）与设备指纹持久化

## 安装

在 `Cargo.toml` 中加入依赖：

```toml
[dependencies]
qqmusic-api = { git = "https://github.com/YAQMC/qm-api-rs" }
tokio = { version = "1", features = ["full"] }
```

## 快速使用

```rust
use qqmusic_api::{Client, SearchType};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new(None, None)?;
    let result = client
        .search
        .search_by_type("周杰伦", SearchType::Song, 5, 1, &[], None, true)
        .await?;
    println!("单曲结果数量: {}", result.song.len());
    Ok(())
}
```

更多示例见 [`examples/demo.rs`](./examples/demo.rs)，运行：

```bash
cargo run --example demo
```

## 文档

- [快速开始](./docs/quickstart.md)
- [登录](./docs/login.md)
- [下载歌曲（获取播放链接）](./docs/download.md)
- [错误处理](./docs/error-handling.md)
- [架构与签名](./docs/architecture.md)
- [QQ 协议与宿主边界](./docs/api-ownership.md)
- [模块 API 参考](./docs/modules.md)
- [Experimental 接口](./docs/experimental.md)

## 模块概览

| 模块 | 说明 | 主要方法 |
| --- | --- | --- |
| `client.song` | 歌曲与媒体 | `get_song_urls`, `get_detail`, `available_qualities`, `media_source`, `best_playable`, `download_best`, `get_sheet(SheetType)` 等；`canonical_song_url` 生成经过验证的公开歌曲页链接 |
| `client.search` | 搜索 | `search_by_type`, `search_songs`, `search_songlists`, `general_search`, `get_hotkey`, `get_hotkey_all_business`, `complete`, `quick_search`；`SongSearch::tag` 保留原唱角标 |
| `client.singer` | 歌手 | `get_info`, `get_songs_list_with_order`, `get_album_list_with_filter`, `get_mv_tag`, `get_mv_list_with_filter` 等 |
| `client.album` | 专辑 | `get_detail`, `get_song`, `get_new_album` |
| `client.lyric` | 歌词 | `get_lyric`（自动 QRC 解密）, `get_ai_dict` 等 |
| `client.mv` | MV | `get_detail`, `get_mv_urls`, `get_mv_list` |
| `client.top` | 排行榜 | `get_category`, `get_detail`, `get_web_detail` |
| `client.discovery` | Web 发现 | `categories`, `podcasts`, `new_mvs`, `featured`, `area`；`FeedCard` 含 `play_count`、`scheme` 与类型化 `target` |
| `client.device_playback` | 跨端播放 | `get_other_platform_current_playlist`（只读快照）、`report_listening_music`（显式状态上报）、`get_listening_device_list`、`set_sync_status`、`delete_listening_device` |
| `client.play_report` | Android 听歌流水 | `report_play_duration` (显式上报单曲播放时长，需要登录，不自动重试) |
| `client.songlist` | 歌单 | `get_detail`, `create`, `delete`, `add_songs`, `reorder_songs`, `like_song` 等 |
| `client.sound_power` | 音响力 | `get_detail`, `get_hugevip_rule`, `get_friend_rank`, `get_medal_entry`, `get_tasks` 等 |
| `client.listen_report` | 听歌报告 | `get_home`, `get_overview`, `get_listen_age`, `get_mood_report`, `get_taste_diversity`, `get_star_atlas`, `get_lyric_keyword`, `get_listen_time`, `get_moment_cards_by_date` 等 |
| `client.comment` | 评论 | `get_song_comments`, `get_song_comments_with_credential`, `get_hot_comments`, `get_new_comments`, `add_comment`, `set_comment_praise`, `delete_comment`；`CommentItem::location` 为 IP 属地 |
| `client.recommend` | 推荐 | `get_web_home_feed`, `get_home_feed_modules`, `get_home_module`, `get_minister_recommendations_detailed`, `get_autoplay`, `get_daily_recommendation` 等；详情结果含首页入口卡 `shortcuts` |
| `client.user` | 用户 | `get_current_profile`, `get_homepage`, `get_music_gene`, `get_music_profile_list`, `get_music_profile_detail_with_ext`, `fav_songlist`, `is_vip` 等 |
| `client.login` | 登录 | `get_qrcode`（QQ / 微信）、`get_mobile_qr` / `get_pc_qr`（MQTT）、`check_qrcode`, `checking_mobile_qrcode`, `send_authcode`, `phone_authorize`, `refresh_credential` |
| `client.helper` | 上传辅助 | `init_upload`, `finish_upload`, `UploadFileSession` |
| `client.private_message` | 私信 | `get_sessions`, `get_messages`, `send_message` 等 |

通用能力：`Pager` / `page` / `offset` 连续翻页，`request_cgi_batch` 批量请求，
内置令牌桶限流，`PhoneLoginSession`、`QRCodeLoginSession`（QQ / 微信 HTTP 轮询与
Mobile / Pc MQTT 登录）、`UploadFileSession` 上传会话，
`Client::save_device` / `load_device` 设备指纹持久化，axum HTTP 服务示例
（`examples/web_server.rs`）。

## 覆盖范围

接口覆盖情况对照参考来源：

- **Python 参考库 (L-1124/QQMusicApi)**：参考库的 14 个基础模块均已对照实现
  （仅参考接口形状，未复制上游源码），含
  `helper_utils.UploadFileSession` 与 `login_utils.PhoneLoginSession / QRCodeLoginSession`。
- **官方移动端扩展**：听歌报告（`listen_report`）、Android 播放时长流水（`play_report`）、
  跨设备播放快照与设备同步（`device_playback`）、评论登录态读取/点赞/IP 属地、
  多榜热搜、搜索原唱角标、音乐基因完整字段、Web Discovery 结构化目标，
  以及手机端首页楼层与 36 首推荐入口卡均已提供类型化接口。
- **桌面客户端互操作**：自主实现了桌面端专用接口，包括
  `IsSongFanByMid / GetFavSonglist / GetUrl / GetUniformSongDetailInfo /
  GetSongDetailInfoListByDirId / IsPlaylistFan / SeqSonglist / do_favor /
  GetReplyCommentList / UpdateHotComment / SRFVipQuery_V2 / get_user_baseinfo_v2 /
  get_favor_list / GetAlbumFavInfo / QueryUpdate`（这些未经 live 验证的接口以
  `raw_*` 前缀提供，未验证的写操作另在 feature `experimental` 下）。
- **登录**：QQ / 微信二维码、手机验证码、手机与 PC 客户端二维码（MQTT 5.0 over WebSocket，
  `src/mqtt.rs`；二维码最终凭证交换分别使用 Android / Desktop 平台上下文）全部支持。
  MQTT WebSocket 使用显式 Rustls/ring 与 webpki roots。
- **第三方客户端能力**：QMC 加密音质解密（`qmc`）、LRC/QRC 歌词解析（`lyric_parser`）、
  多账号凭证管理（`credential_store`，可插拔安全后端）、HTTP 代理支持（`new_with_proxy`；
  MQTT 为独立 WebSocket，不受该代理控制）、**VIP 音质**（`MediaSource` 来源描述 +
  `song.media_source` / `best_playable` / `download_best`，播放器可直接消费；
  `song.available_qualities` / `get_best_song_url` / `download_quality` + `user.is_vip`，
  配合账号已购的 VIP 权益）。

> 实现状态：音质选择与解密、凭证管理、歌词解析、桌面签名、HTTP 代理、登录，以及
> 移动端统计/同步接口均已提供；尚未 live 验证的桌面写接口仍由 feature `experimental`
> 控制，默认关闭，见 `docs/experimental.md`。

## 质量门禁

```bash
cargo fmt --check
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
```

## 许可证

本项目采用 **[GNU General Public License v3.0 or later](./LICENSE)**。

QMC 解密实现所适用的 MIT 许可见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

本项目仅用于对技术可行性的探索及研究，请勿将其用于任何商业用途或侵犯版权的行为。

## 免责声明

由于使用本项目产生的包括由于本协议或由于使用或无法使用本项目而引起的任何性质的任何直接、间接、特殊、
偶然或结果性损害（包括但不限于因商誉损失、停工、计算机故障或故障引起的损害赔偿，或任何及所有其他商业
损害或损失）由使用者负责。
