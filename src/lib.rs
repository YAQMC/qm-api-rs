//! # qqmusic-api
//!
//! 纯 Rust 实现的 QQ 音乐异步 API 客户端, 独立编写, 未直接使用上游源码文件;
//! 接口形状与协议行为参考
//! [L-1124/QQMusicApi](https://github.com/L-1124/QQMusicApi) (Python),
//! 并自主实现了桌面客户端互操作所需的签名接口、平台参数等细节.

// 模块内普遍使用 `let mut opts = RequestOptions::default(); opts.x = ...;` 的
// builder 式初始化 (字段数量多且逐个配置), 属有意的可读性选择.
#![allow(clippy::field_reassign_with_default)]
//!
//! ## 快速开始
//!
//! ```no_run
//! use qqmusic_api::Client;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let client = Client::new(None, None)?;
//!     let result = client.search.search_by_type("周杰伦", qqmusic_api::SearchType::Song, 5, 1, &[], None, true).await?;
//!     println!("单曲结果数量: {}", result.song.len());
//!     Ok(())
//! }
//! ```
//!
//! ## 模块概览
//!
//! - `Client::song` —— 歌曲信息、播放链接、曲谱等
//! - `Client::search` —— 搜索 (综合/类型/热搜/补全)
//! - `Client::singer` —— 歌手
//! - `Client::album` —— 专辑
//! - `Client::lyric` —— 歌词 (含 QRC 解密)
//! - `Client::mv` —— MV
//! - `Client::top` —— 排行榜
//! - `Client::songlist` —— 歌单
//! - `Client::sound_power` —— 音响力、好友听歌榜与勋章入口
//! - `Client::listen_report` —— 听歌报告 (主页、音乐年龄/心情、口味多样性、歌手星图等)
//! - `Client::comment` —— 评论
//! - `Client::recommend` —— 推荐、手机端首页楼层与 36 首推荐入口卡
//! - `Client::discovery` —— Web 分类、播客、新 MV、焦点卡、区域页与结构化卡片目标
//! - `Client::device_playback` —— 同账号跨平台播放快照、设备列表/同步与显式播放状态上报
//! - `Client::play_report` —— Android 播放时长流水上报
//! - `Client::user` —— 用户
//! - `Client::login` —— 登录 (QQ/微信二维码、手机验证码、手机 / PC 客户端 MQTT 二维码)
//! - `Client::helper` —— 上传等辅助接口
//! - `Client::private_message` —— 私信

pub mod account;
pub mod artwork;
pub mod auth;
mod client;
mod context;
#[cfg(test)]
mod contract_tests;
// Unix 与非 Unix 持久化分支各自作为函数尾表达式；保留显式 return 让跨平台
// 控制流更直观，避免仅为 lint 改写 cfg 分支结构。
#[allow(clippy::needless_return)]
pub mod credential_store;
mod device;
mod error;
mod jsonpath;
pub mod lyric_parser;
pub mod media;
mod mqtt;
mod pagination;
pub mod playback;
mod qimei;
pub mod qmc;
mod rate_limiter;
mod reply;
mod sign;
mod transport;
// 该模块按 DES PC-2 位序表的规范索引实现。显式 range 索引便于逐位核对协议位序，
// 避免为 iterator 风格重写密码学兼容代码而引入位序回归。
#[allow(clippy::needless_range_loop)]
mod tripledes;
mod utils;
mod versioning;

pub mod models;
pub mod modules;

pub use client::{CgiOptions, Client, HttpOptions};
pub use credential_store::{CredentialPersist, CredentialStore, FileCredentialPersist};
pub use device::{random_imei, Device, DeviceProfile, OSVersion};
pub use error::{ErrorCategory, NetworkError, NetworkErrorKind, QmError, QrLoginReason, Result};
pub use media::MediaSource;
pub use models::login::{OAuthLoginProvider, OAuthPresentation};
pub use models::song::SheetType;
pub use models::user::{ConcernAction, DislikeIdType, MvFavAction};
pub use models::Credential;
pub use modules::helper_utils::UploadFileSession;
pub use modules::login_utils::{PhoneLoginSession, PollInterval, QRCodeLoginSession};
pub use modules::search::SearchType;
pub use modules::singer::{
    AlbumFilterType, AlbumTabOptions, AreaType, GenreType, IndexType, OrderType, SexType,
    SingerTabExtension, TabType, VideoTabOptions,
};
pub use modules::song::{canonical_song_url, SongFileInfo, SongFileType, SongQuality};
pub use pagination::{offset, page, Pager, DEFAULT_PAGER_LIMIT};
pub use reply::{BatchReport, CgiReply};
pub use transport::{
    ApiTransport, CancellationToken, HttpBody, HttpMethod, RedirectMode, ReqwestApiTransport,
    RetryClass, TransportConfig, TransportRequest, TransportResponse,
};
pub use utils::{calc_md5, get_guid, get_search_id, hash33};
pub use versioning::{Platform, VersionPolicy};

/// 模块子类型便捷导出.
pub use models::{Album, File, Pay, Singer, Song, SongList, MV};
