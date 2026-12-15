//! 听歌报告 (Music Report) API.
//!
//! 对应官方新版听歌报告 H5 (`i2.y.qq.com/n3/client/pages/listen_report_new/`),
//! 覆盖主页、总览以及音乐年龄 / 音乐心情 / 口味多样性 / 歌手星图 /
//! 歌词关键词 / 听歌时长 / 音乐时刻等子页的数据接口。
//!
//! 全部接口需要登录; 使用 `credential` 覆盖客户端默认凭证时只对本次请求生效.
//! 主页的 `date` 必须是 8 位 `YYYYMMDD` (6 位 `YYYYMM` 服务端会返回 `code=1`);
//! 直接省略则使用服务端当前日期.

use serde_json::{json, Map, Value};

use super::ApiModule;
use crate::context::RequestOptions;
use crate::error::{QmError, Result};
use crate::models::listen_report::*;
use crate::models::Credential;

const LISTEN_REPORT_SVR: &str = "music.individuation.ListenReportSvr";
const LISTEN_AGE_MOOD_SVR: &str = "music.individuation.ListenReportAgeMoodSvr";
const TASTE_DIVERSITY_SVR: &str = "music.individuation.TasteDiversity";
const STAR_ATLAS_SVR: &str = "music.individuation.StarAtlasSvr";
const LYRIC_KEYWORD_SVR: &str = "music.individuation.LyricKeywordSvr";
const LISTEN_TIME_SVR: &str = "music.individuation.ListenReportTimeSrv";
const MUSIC_MOMENT_SVR: &str = "music.individuation.ListenReportMusicMomentSvr";

/// 听歌报告相关 API.
#[derive(Clone, Debug)]
pub struct ListenReportApi {
    pub(crate) base: ApiModule,
}

impl ListenReportApi {
    pub(crate) fn new(context: std::sync::Arc<crate::context::ApiContext>) -> Self {
        Self {
            base: ApiModule::new(context),
        }
    }

    fn login_options(credential: Option<&Credential>) -> RequestOptions {
        let mut options = RequestOptions::default();
        options.require_login = true;
        options.credential = credential.cloned();
        options
    }

    /// 将 `YYYYMMDD` / `YYYY-MM-DD` 规整为 8 位 `YYYYMMDD`.
    fn compact_date(value: &str, name: &str) -> Result<String> {
        let compact: String = value.chars().filter(|c| *c != '-').collect();
        if compact.len() != 8 || !compact.bytes().all(|b| b.is_ascii_digit()) {
            return Err(QmError::ValueError(format!(
                "{name} must be a 8-digit YYYYMMDD date"
            )));
        }
        let month: u32 = compact[4..6].parse().unwrap_or(0);
        let day: u32 = compact[6..8].parse().unwrap_or(0);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(QmError::ValueError(format!(
                "{name} is not a valid calendar date"
            )));
        }
        Ok(compact)
    }

    /// 将 `YYYYMM` / `YYYY-MM` 规整为 6 位 `YYYYMM`.
    fn compact_month(value: &str) -> Result<String> {
        let compact: String = value.chars().filter(|c| *c != '-').collect();
        if compact.len() != 6 || !compact.bytes().all(|b| b.is_ascii_digit()) {
            return Err(QmError::ValueError(
                "month must be a 6-digit YYYYMM value".into(),
            ));
        }
        let month: u32 = compact[4..6].parse().unwrap_or(0);
        if !(1..=12).contains(&month) {
            return Err(QmError::ValueError(
                "month must be between 01 and 12".into(),
            ));
        }
        Ok(compact)
    }

    /// 获取听歌报告主页的全部卡片数据.
    ///
    /// `date` 为 8 位 `YYYYMMDD` (也接受 `YYYY-MM-DD`); 省略时返回服务端当天报告.
    pub async fn get_home(
        &self,
        date: Option<&str>,
        credential: Option<&Credential>,
    ) -> Result<ListenReportHomeResponse> {
        let mut param = Map::new();
        if let Some(date) = date {
            param.insert(
                "date".into(),
                Value::String(Self::compact_date(date, "date")?),
            );
        }
        let data = self
            .base
            .cgi(
                LISTEN_REPORT_SVR,
                "GetListenReportHome",
                Value::Object(param),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取听歌报告总览 (月度次数、入口卡、周/月/年榜单与好友榜入口).
    pub async fn get_overview(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportOverviewResponse> {
        let data = self
            .base
            .cgi(
                LISTEN_REPORT_SVR,
                "GetOverview",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取音乐年龄页数据.
    pub async fn get_listen_age(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportAgeResponse> {
        let data = self
            .base
            .cgi(
                LISTEN_AGE_MOOD_SVR,
                "GetListenAge",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取音乐心情页数据.
    pub async fn get_mood_report(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportMoodResponse> {
        let data = self
            .base
            .cgi(
                LISTEN_AGE_MOOD_SVR,
                "GetMoodReport",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取音乐心情曲线.
    ///
    /// `month` 为 6 位 `YYYYMM` (也接受 `YYYY-MM`); 省略时为默认周期.
    pub async fn get_mood_curve(
        &self,
        month: Option<&str>,
        credential: Option<&Credential>,
    ) -> Result<ListenReportMoodCurveResponse> {
        let mut param = Map::new();
        if let Some(month) = month {
            param.insert("month".into(), Value::String(Self::compact_month(month)?));
        }
        let data = self
            .base
            .cgi(
                LISTEN_AGE_MOOD_SVR,
                "GetMoodCurve",
                Value::Object(param),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取口味多样性页数据.
    pub async fn get_taste_diversity(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportTasteDiversityResponse> {
        let data = self
            .base
            .cgi(
                TASTE_DIVERSITY_SVR,
                "Home",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取口味多样性趋势数据.
    pub async fn get_taste_diversity_trends(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportTasteDiversityTrendsResponse> {
        let data = self
            .base
            .cgi(
                TASTE_DIVERSITY_SVR,
                "TgTrend",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取歌手星图.
    pub async fn get_star_atlas(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportStarAtlasResponse> {
        let data = self
            .base
            .cgi(
                STAR_ATLAS_SVR,
                "GetStarAtlas",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取歌手星图详情 (单个歌手的月度曲线与常听曲目).
    pub async fn get_star_atlas_singer_detail(
        &self,
        singer_id: i64,
        credential: Option<&Credential>,
    ) -> Result<ListenReportStarAtlasSingerDetailResponse> {
        if singer_id <= 0 {
            return Err(QmError::ValueError(
                "singer_id must be a positive integer".into(),
            ));
        }
        let data = self
            .base
            .cgi(
                STAR_ATLAS_SVR,
                "GetStarAtlasSingerDetail",
                json!({ "singerId": singer_id }),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取歌词关键词页数据.
    pub async fn get_lyric_keyword(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportLyricKeywordResponse> {
        let data = self
            .base
            .cgi(
                LYRIC_KEYWORD_SVR,
                "GetLyricKeyword",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取听歌时长页数据.
    ///
    /// `select_type` 对应页面切换的统计口径 (省略时使用服务端默认).
    pub async fn get_listen_time(
        &self,
        select_type: Option<i64>,
        credential: Option<&Credential>,
    ) -> Result<ListenReportListenTimeResponse> {
        let param = match select_type {
            Some(select_type) => json!({ "selectType": select_type }),
            None => json!({}),
        };
        let data = self
            .base
            .cgi(
                LISTEN_TIME_SVR,
                "GetPageData",
                param,
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取听歌时长统计纳入的设备列表.
    pub async fn get_included_devices(
        &self,
        credential: Option<&Credential>,
    ) -> Result<ListenReportIncludedDevicesResponse> {
        let data = self
            .base
            .cgi(
                LISTEN_TIME_SVR,
                "GetIncludedDevices",
                json!({}),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取指定日期的音乐时刻卡片.
    ///
    /// `date` 为 8 位 `YYYYMMDD` (也接受 `YYYY-MM-DD`); 省略时由服务端决定范围.
    pub async fn get_moment_cards_by_date(
        &self,
        date: Option<&str>,
        credential: Option<&Credential>,
    ) -> Result<ListenReportMomentCardsResponse> {
        let mut param = Map::new();
        if let Some(date) = date {
            param.insert(
                "date".into(),
                Value::String(Self::compact_date(date, "date")?),
            );
        }
        let data = self
            .base
            .cgi(
                MUSIC_MOMENT_SVR,
                "GetMusicMomentCardsByDate",
                Value::Object(param),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取音乐时刻播放曲线 (可按日期区间过滤).
    pub async fn get_play_curve(
        &self,
        start_date: Option<&str>,
        end_date: Option<&str>,
        credential: Option<&Credential>,
    ) -> Result<ListenReportPlayCurveResponse> {
        let mut param = Map::new();
        if let Some(start_date) = start_date {
            param.insert(
                "startDate".into(),
                Value::String(Self::compact_date(start_date, "start_date")?),
            );
        }
        if let Some(end_date) = end_date {
            param.insert(
                "endDate".into(),
                Value::String(Self::compact_date(end_date, "end_date")?),
            );
        }
        let data = self
            .base
            .cgi(
                MUSIC_MOMENT_SVR,
                "GetPlayCurve",
                Value::Object(param),
                Self::login_options(credential),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }
}

#[cfg(test)]
#[path = "listen_report_tests.rs"]
mod tests;
