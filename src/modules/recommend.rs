//! 推荐模块 (对应 Python 端 `modules/recommend.py`).

use serde_json::json;
use serde_json::Value;

use super::ApiModule;
use crate::client::HttpOptions;
use crate::context::RequestOptions;
use crate::error::{QmError, Result};
use crate::models::recommend::*;
use crate::models::Credential;
use crate::models::{discovery::FeedShelf, Song};
use crate::modules::song::SongQueryInfo;
use crate::transport::HttpMethod;
use crate::versioning::Platform;
use serde::Deserialize;

/// 首页“为你推荐”模块 ID (基于收藏/口味).
pub const HOME_MINISTER_MODULE_ID: &str = "minister@5@liked_songs";
/// 首页“为你推荐”模块所在的 shelf id.
pub const HOME_MINISTER_SHELF_ID: &str = "207";
/// 新用户冷启动推荐模块 ID.
pub const HOME_MINISTER_NEW_USER_MODULE_ID: &str = "minister@24@new_user_songs";
/// `HOME_MINISTER_SHELF_ID` 的数值形式.
const HOME_MINISTER_SHELF_ID_I64: i64 = 207;
/// 首页第一排功能入口卡所在的 shelf id.
const HOME_ENTRY_SHELF_ID_I64: i64 = 301;
/// 入口卡里表示"可打开的官方歌单"的卡片类型.
const HOME_ENTRY_PLAYLIST_CARD_TYPE: i64 = 500;

const MAX_RECOMMEND_BATCH: u32 = 30;
/// `GetAutoPlayList` 单次可取的候选曲目上限 (服务端截断值).
pub const MAX_AUTOPLAY_AMOUNT: u32 = 50;
const MAX_RECOMMEND_SEED_IDS: usize = 100;
const DAILY_RECOMMENDATION_PAGE: &str = "https://c.y.qq.com/node/musicmac/v6/index.html";
const DAILY_RECOMMENDATION_LABEL: &str = "今日私享";
const DAILY_RECOMMENDATION_SCAN_BYTES: usize = 4_096;

/// 推荐 API.
#[derive(Clone, Debug)]
pub struct RecommendApi {
    pub(crate) base: ApiModule,
}

impl RecommendApi {
    pub(crate) fn new(context: std::sync::Arc<crate::context::ApiContext>) -> Self {
        RecommendApi {
            base: ApiModule::new(context),
        }
    }

    /// Personalized web feed, bound to one explicit credential snapshot. It
    /// does not mutate or inherit the Client's default account / platform.
    pub async fn get_web_home_feed(
        &self,
        page: u32,
        seen_shelves: u32,
        cached_shelf_ids: &[String],
        credential: &Credential,
    ) -> Result<Vec<FeedShelf>> {
        if page == 0
            || cached_shelf_ids.len() > 100
            || cached_shelf_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > 64 || id.chars().any(char::is_control))
        {
            return Err(QmError::ValueError("invalid web feed pagination".into()));
        }
        #[derive(Deserialize)]
        struct Response {
            v_shelf: Vec<FeedShelf>,
        }
        let mut options = super::discovery::anonymous_web_read();
        options.credential = Some(credential.clone());
        options.require_login = true;
        let data = self
            .base
            .cgi(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                json!({"direction":0,"page":page,"s_num":seen_shelves,"v_cache":cached_shelf_ids}),
                options,
            )
            .await?;
        super::require_data_code(&data, "retcode", "recommend.web.home")?;
        let response: Response = serde_json::from_value(data)?;
        Ok(response.v_shelf)
    }

    /// Public web playlist recommendations, independent of the logged-in account.
    pub async fn get_web_songlists(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<WebRecommendedSonglist>> {
        if !(1..=100).contains(&limit) {
            return Err(QmError::ValueError(
                "web songlist limit must be between 1 and 100".into(),
            ));
        }
        #[derive(Deserialize)]
        struct Playlist {
            basic: WebRecommendedSonglist,
        }
        #[derive(Deserialize)]
        struct Item {
            #[serde(rename = "Playlist")]
            playlist: Playlist,
        }
        #[derive(Deserialize)]
        struct Response {
            #[serde(rename = "List")]
            items: Vec<Item>,
        }
        let data = self
            .base
            .cgi(
                "music.playlist.PlaylistSquare",
                "GetRecommendFeed",
                json!({"From":offset,"Size":limit}),
                super::discovery::anonymous_web_read(),
            )
            .await?;
        let response: Response = serde_json::from_value(data)?;
        Ok(response
            .items
            .into_iter()
            .map(|item| item.playlist.basic)
            .collect())
    }

    /// Public new-song feed using the web envelope, not the Client's platform.
    pub async fn get_web_newsongs(&self, kind: u32) -> Result<Vec<Song>> {
        #[derive(Deserialize)]
        struct Response {
            songlist: Vec<Song>,
        }
        let data = self
            .base
            .cgi(
                "newsong.NewSongServer",
                "get_new_song_info",
                json!({"type":kind}),
                super::discovery::anonymous_web_read(),
            )
            .await?;
        let response: Response = serde_json::from_value(data)?;
        if response
            .songlist
            .iter()
            .any(|song| song.mid.trim().is_empty())
        {
            return Err(QmError::Protocol {
                stage: "recommend.web.newsongs",
                message: "song requires a MID".into(),
            });
        }
        Ok(response.songlist)
    }

    /// 获取首页推荐 Feed.
    pub async fn get_home_feed(
        &self,
        page: i64,
        direction: i64,
        s_num: i64,
        v_cache: &[String],
    ) -> Result<RecommendFeedCardResponse> {
        let data = self
            .base
            .cgi(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                json!({
                    "direction": direction,
                    "page": page,
                    "s_num": s_num,
                    "v_cache": v_cache,
                }),
                RequestOptions::default(),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取猜你喜欢推荐.
    pub async fn get_guess_recommend(
        &self,
        credential: Option<&Credential>,
    ) -> Result<GuessRecommendResponse> {
        self.get_guess_recommend_with_request(&GuessRecommendRequest::default(), credential)
            .await
    }

    /// 获取参数化猜你喜欢推荐.
    pub async fn get_guess_recommend_with_request(
        &self,
        request: &GuessRecommendRequest,
        credential: Option<&Credential>,
    ) -> Result<GuessRecommendResponse> {
        validate_guess_request(request)?;
        let mut opts = RequestOptions::default();
        opts.credential = credential.cloned();
        let data = self
            .base
            .cgi(
                "music.radioProxy.MbTrackRadioSvr",
                "get_radio_track",
                json!({
                    "id": 99,
                    "num": request.limit,
                    "from": request.offset,
                    "scene": 0,
                    "song_ids": request.seed_song_ids,
                }),
                opts,
            )
            .await?;
        require_object_array(&data, "tracks", "recommend.guess.tracks")?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取自动续播候选 (`GetAutoPlayList`).
    ///
    /// 与 `get_guess_recommend` 的电台流互补: 这里按调用方给出的当前队列续推完整曲目,
    /// 单次最多 [`MAX_AUTOPLAY_AMOUNT`] 首。`song_ids` 建议传最近播放的 1–3 首。
    pub async fn get_autoplay(
        &self,
        song_ids: &[i64],
        amount: u32,
    ) -> Result<GetAutoPlayListResponse> {
        if !(1..=MAX_AUTOPLAY_AMOUNT).contains(&amount) {
            return Err(QmError::ValueError(format!(
                "autoplay amount must be between 1 and {MAX_AUTOPLAY_AMOUNT}"
            )));
        }
        validate_seed_count(song_ids.len())?;
        let data = self
            .base
            .cgi(
                "music.recommend.AutoPlayServer",
                "GetAutoPlayList",
                json!({ "from": 0, "vecSong": song_ids, "amount": amount }),
                RequestOptions::default(),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 解析当前登录账号的“今日私享”歌单入口.
    ///
    /// QQ 音乐为每个账号返回不同的 `data-rid`; 该值不是稳定的公共歌单 ID.
    /// 此方法只访问固定的 QQ 音乐 Mac 首页，并显式携带调用方提供的凭证.
    pub async fn get_daily_recommendation(
        &self,
        credential: Option<&Credential>,
    ) -> Result<DailyRecommendationResponse> {
        let credential = credential.filter(|credential| {
            !credential.str_musicid().trim().is_empty() && !credential.musickey.trim().is_empty()
        });
        let credential = credential.ok_or_else(|| {
            QmError::CredentialInvalid("daily recommendation requires a signed-in account".into())
        })?;
        let opts = HttpOptions {
            headers: vec![
                ("User-Agent".into(), "QQMusic/21".into()),
                ("Referer".into(), "https://y.qq.com/".into()),
            ],
            credential: Some(credential.clone()),
            ..Default::default()
        };
        let html = self
            .base
            .context
            .request_http(HttpMethod::Get, DAILY_RECOMMENDATION_PAGE, &opts)
            .await?;
        Ok(DailyRecommendationResponse {
            songlist_id: parse_daily_recommendation_songlist_id(&html)?,
        })
    }

    /// 获取雷达推荐.
    pub async fn get_radar_recommend(&self, page: i64) -> Result<RadarRecommendResponse> {
        let page = u32::try_from(page).map_err(|_| {
            QmError::ValueError("radar recommendation page must be a positive integer".into())
        })?;
        self.get_radar_recommend_with_request(
            &RadarRecommendRequest {
                page,
                ..Default::default()
            },
            None,
        )
        .await
    }

    /// 获取参数化雷达推荐.
    pub async fn get_radar_recommend_with_request(
        &self,
        request: &RadarRecommendRequest,
        credential: Option<&Credential>,
    ) -> Result<RadarRecommendResponse> {
        validate_radar_request(request)?;
        let mut opts = RequestOptions::default();
        opts.credential = credential.cloned();
        let data = self
            .base
            .cgi(
                "music.recommend.TrackRelationServer",
                "GetRadarSong",
                json!({
                    "Page": request.page,
                    "ReqType": request.request_type,
                    "FavSongs": request.favorite_song_ids,
                    "EntranceSongs": request.entrance_song_ids,
                }),
                opts,
            )
            .await?;
        require_radar_tracks(&data)?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取推荐歌单.
    pub async fn get_recommend_songlist(
        &self,
        page: i64,
        num: i64,
    ) -> Result<RecommendSonglistResponse> {
        let data = self
            .base
            .cgi(
                "music.playlist.PlaylistSquare",
                "GetRecommendFeed",
                json!({ "From": num * (page - 1), "Size": num }),
                RequestOptions::default(),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 获取推荐新歌.
    pub async fn get_recommend_newsong(&self, r#type: i64) -> Result<RecommendNewSongResponse> {
        let data = self
            .base
            .cgi(
                "newsong.NewSongServer",
                "get_new_song_info",
                json!({ "type": r#type }),
                RequestOptions::default(),
            )
            .await?;
        Ok(serde_json::from_value(data)?)
    }

    /// 刷新首页单个推荐模块 (手机端下拉刷新 `refresh_info` 协议).
    ///
    /// `module_id` / `shelf_id` 取自首页 feed 的
    /// `v_shelf[].extra_info.moduleID` 与 `v_shelf[].id`; 传入 `seen_ids`
    /// (上一批已展示的歌曲 id) 可让服务端换取新一批推荐.
    ///
    /// 只需要 `ModuleID` + `ShelfID`, 不必先拉整页 feed; `LayoutTrace` /
    /// `LayoutSeq` 非必需 (缺省会返回 `11915` 之外的行为差异, 见契约测试).
    pub async fn get_home_module(
        &self,
        module_id: &str,
        shelf_id: &str,
        seen_ids: &[i64],
    ) -> Result<HomeModule> {
        self.get_home_module_with_credential(module_id, shelf_id, seen_ids, None)
            .await
    }

    /// 同 [`get_home_module`](Self::get_home_module), 但使用调用方显式提供的凭证
    /// 快照 (不改动全局账号). 传 `None` 时沿用全局凭证.
    pub async fn get_home_module_with_credential(
        &self,
        module_id: &str,
        shelf_id: &str,
        seen_ids: &[i64],
        credential: Option<&Credential>,
    ) -> Result<HomeModule> {
        validate_home_module_request(module_id, shelf_id, seen_ids)?;
        let target_shelf = shelf_id
            .trim()
            .parse::<i64>()
            .map_err(|_| QmError::ValueError("home module shelf id must be a number".into()))?;
        let effective_musicid = credential
            .map(|credential| credential.musicid)
            .unwrap_or_else(|| self.base.credential().musicid);
        let has_login = if effective_musicid != 0 { "1" } else { "0" };
        let param = json!({
            "refresh_info": {
                "ModuleID": module_id,
                "ShelfID": shelf_id,
            },
            "client_time": unix_timestamp(),
            "v_cache": [],
            "v_uniq": seen_ids
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>(),
            "ext": {
                "bluetooth": "0",
                "has_login": has_login,
            },
        });
        let mut opts = RequestOptions::default();
        opts.credential = credential.cloned();
        // 该 `refresh_info` 协议只由手机端使用: Web comm 下服务端返回的
        // 布局不含 shelf 207, 因此固定按 Android 平台构造 comm/UA.
        opts.platform = Some(Platform::Android);
        let data = self
            .base
            .cgi(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                param,
                opts,
            )
            .await?;
        super::require_data_code(&data, "retcode", "recommend.home.module")?;
        let shelves = data
            .get("v_shelf")
            .and_then(Value::as_array)
            .ok_or_else(|| QmError::Protocol {
                stage: "recommend.home.module.v_shelf",
                message: "missing or non-array v_shelf".into(),
            })?;
        let shelf = shelves
            .iter()
            .find(|shelf| shelf["id"].as_i64() == Some(target_shelf))
            .ok_or_else(|| QmError::Protocol {
                stage: "recommend.home.module.shelf",
                message: format!("response has no shelf {target_shelf}"),
            })?;
        Ok(serde_json::from_value(shelf.clone())?)
    }

    /// 拉取手机端首页推荐整页, 返回每个楼层 (shelf) 的模块 ID、标题与卡片.
    ///
    /// 手机端从不硬编码推荐模块: 它读 feed 里 `v_shelf[].extra_info.moduleID`
    /// 与楼层标题, 只在"换一批"时用该 moduleID 调 `refresh_info`. 这里暴露同样
    /// 的整页结果, 便于宿主完全按服务端下发的模块/标题渲染.
    pub async fn get_home_feed_modules(&self, seen_ids: &[i64]) -> Result<Vec<HomeModule>> {
        self.get_home_feed_modules_with_credential(seen_ids, None)
            .await
    }

    /// 同 [`get_home_feed_modules`](Self::get_home_feed_modules), 但使用调用方
    /// 显式提供的凭证快照.
    pub async fn get_home_feed_modules_with_credential(
        &self,
        seen_ids: &[i64],
        credential: Option<&Credential>,
    ) -> Result<Vec<HomeModule>> {
        validate_seen_ids(seen_ids)?;
        let effective_musicid = credential
            .map(|credential| credential.musicid)
            .unwrap_or_else(|| self.base.credential().musicid);
        let has_login = if effective_musicid != 0 { "1" } else { "0" };
        let param = json!({
            "direction": 0,
            "page": 1,
            "s_num": 0,
            "client_time": unix_timestamp(),
            "v_cache": [],
            "v_uniq": seen_ids
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>(),
            "ext": {
                "bluetooth": "0",
                "has_login": has_login,
            },
        });
        let mut opts = RequestOptions::default();
        opts.credential = credential.cloned();
        // 与 `refresh_info` 一致: 手机端布局只在 Android comm 下下发.
        opts.platform = Some(Platform::Android);
        let data = self
            .base
            .cgi(
                "music.recommend.RecommendFeed",
                "get_recommend_feed",
                param,
                opts,
            )
            .await?;
        super::require_data_code(&data, "retcode", "recommend.home.feed")?;
        let shelves = data
            .get("v_shelf")
            .and_then(Value::as_array)
            .ok_or_else(|| QmError::Protocol {
                stage: "recommend.home.feed.v_shelf",
                message: "missing or non-array v_shelf".into(),
            })?;
        shelves
            .iter()
            .cloned()
            .map(|shelf| {
                serde_json::from_value::<HomeModule>(shelf).map_err(|error| QmError::Protocol {
                    stage: "recommend.home.feed.shelf",
                    message: error.to_string(),
                })
            })
            .collect()
    }

    /// 首页“推荐 36 首”模块 (`minister@5@liked_songs`, shelf 207).
    ///
    /// 未登录时服务端返回新用户池; 输出按卡片顺序去重后批量补全为完整 [`Song`].
    pub async fn get_minister_recommendations(&self, seen_ids: &[i64]) -> Result<Vec<Song>> {
        Ok(self
            .get_minister_recommendations_detailed(seen_ids)
            .await?
            .songs)
    }

    /// 同 [`get_minister_recommendations`](Self::get_minister_recommendations),
    /// 但使用调用方显式提供的凭证快照.
    pub async fn get_minister_recommendations_with_credential(
        &self,
        seen_ids: &[i64],
        credential: Option<&Credential>,
    ) -> Result<Vec<Song>> {
        Ok(self
            .get_minister_recommendations_detailed_with_credential(seen_ids, credential)
            .await?
            .songs)
    }

    /// 同 [`get_minister_recommendations`](Self::get_minister_recommendations),
    /// 但额外返回服务端下发的模块标题 (供宿主展示真实文案).
    pub async fn get_minister_recommendations_detailed(
        &self,
        seen_ids: &[i64],
    ) -> Result<MinisterRecommendations> {
        self.get_minister_recommendations_detailed_with_credential(seen_ids, None)
            .await
    }

    /// 同 [`get_minister_recommendations_detailed`](Self::get_minister_recommendations_detailed),
    /// 但使用调用方显式提供的凭证快照.
    pub async fn get_minister_recommendations_detailed_with_credential(
        &self,
        seen_ids: &[i64],
        credential: Option<&Credential>,
    ) -> Result<MinisterRecommendations> {
        // 与手机端一致: 先用首页 feed 下发的楼层 (含 moduleID 与标题),
        // 找不到可用的推荐楼层时再退回硬编码的 `minister` 模块刷新.
        let (picked, shortcuts) = match self
            .get_home_feed_modules_with_credential(seen_ids, credential)
            .await
        {
            Ok(modules) => (pick_recommend_shelf(&modules), pick_entry_cards(&modules)),
            Err(_) => (None, Vec::new()),
        };
        let module = match picked {
            Some(module) => module,
            None => {
                self.get_home_module_with_credential(
                    HOME_MINISTER_MODULE_ID,
                    HOME_MINISTER_SHELF_ID,
                    seen_ids,
                    credential,
                )
                .await?
            }
        };
        let title = module.display_title().unwrap_or_default();
        let mut unique = std::collections::HashSet::new();
        let infos: Vec<SongQueryInfo> = module
            .cards
            .iter()
            .filter_map(HomeModuleCard::song_id)
            .filter(|id| unique.insert(*id))
            .map(SongQueryInfo::by_id)
            .collect();
        if infos.is_empty() {
            return Ok(MinisterRecommendations {
                title,
                songs: Vec::new(),
                shortcuts,
            });
        }
        let songs = crate::modules::SongApi::new(self.base.context.clone());
        Ok(MinisterRecommendations {
            title,
            songs: songs.query_song(&infos).await?.tracks,
            shortcuts,
        })
    }
}

/// 收集首页第一排 (shelf 301, `recforyou@0@0`) 里的入口卡.
///
/// 这一排混装了功能入口和账号运营位: 只有 `type=500` 且带数字 id 的卡片才是真正能打开的
/// 官方歌单 (每日30首 / 新歌推荐 / 百万收藏 / 歌手漫游), `type=900` 的游戏与活动入口
/// (星光农场、宠物消消乐、年度音乐诗篇 …) 宿主无法落地, 直接丢弃.
fn pick_entry_cards(modules: &[HomeModule]) -> Vec<HomeModuleCard> {
    let mut seen = std::collections::HashSet::new();
    modules
        .iter()
        .filter(|module| {
            module.shelf_id == Some(HOME_ENTRY_SHELF_ID_I64)
                || module.module_id.starts_with("recforyou@")
        })
        .flat_map(|module| module.cards.iter())
        .filter(|card| card.card_type == HOME_ENTRY_PLAYLIST_CARD_TYPE)
        .filter(|card| {
            card.id
                .trim()
                .parse::<i64>()
                .map(|id| id > 0)
                .unwrap_or(false)
        })
        .filter(|card| !card.title.trim().is_empty())
        .filter(|card| seen.insert(card.id.clone()))
        .cloned()
        .collect()
}

/// 从首页 feed 的楼层里挑出"推荐歌曲"那一层: 优先 shelf 207, 其次任何
/// `minister@` 模块; 只接受含歌曲卡的楼层.
fn pick_recommend_shelf(modules: &[HomeModule]) -> Option<HomeModule> {
    fn has_song_cards(module: &HomeModule) -> bool {
        module.cards.iter().any(|card| card.song_id().is_some())
    }
    modules
        .iter()
        .find(|module| {
            module.shelf_id == Some(HOME_MINISTER_SHELF_ID_I64) && has_song_cards(module)
        })
        .or_else(|| {
            modules
                .iter()
                .find(|module| module.module_id.starts_with("minister@") && has_song_cards(module))
        })
        .cloned()
}

fn validate_seen_ids(seen_ids: &[i64]) -> Result<()> {
    if seen_ids.iter().any(|id| *id <= 0) {
        return Err(QmError::ValueError(
            "home module seen ids must be positive".into(),
        ));
    }
    validate_seed_count(seen_ids.len())
}

fn validate_home_module_request(module_id: &str, shelf_id: &str, seen_ids: &[i64]) -> Result<()> {
    if module_id.trim().is_empty() || module_id.chars().any(char::is_control) {
        return Err(QmError::ValueError(
            "home module id must be a non-empty single-line string".into(),
        ));
    }
    match shelf_id.trim().parse::<i64>() {
        Ok(id) if id > 0 => {}
        _ => {
            return Err(QmError::ValueError(
                "home module shelf id must be a positive integer".into(),
            ))
        }
    }
    if seen_ids.iter().any(|id| *id <= 0) {
        return Err(QmError::ValueError(
            "home module seen ids must be positive".into(),
        ));
    }
    validate_seed_count(seen_ids.len())
}

fn unix_timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

fn validate_guess_request(request: &GuessRecommendRequest) -> Result<()> {
    if !(1..=MAX_RECOMMEND_BATCH).contains(&request.limit) {
        return Err(QmError::ValueError(format!(
            "guess recommendation limit must be between 1 and {MAX_RECOMMEND_BATCH}"
        )));
    }
    validate_seed_count(request.seed_song_ids.len())
}

fn validate_radar_request(request: &RadarRecommendRequest) -> Result<()> {
    if request.page == 0 {
        return Err(QmError::ValueError(
            "radar recommendation page must be a positive integer".into(),
        ));
    }
    validate_seed_count(request.favorite_song_ids.len())?;
    validate_seed_count(request.entrance_song_ids.len())
}

fn validate_seed_count(count: usize) -> Result<()> {
    if count > MAX_RECOMMEND_SEED_IDS {
        return Err(QmError::ValueError(format!(
            "recommendation seed list may contain at most {MAX_RECOMMEND_SEED_IDS} ids"
        )));
    }
    Ok(())
}

fn require_object_array(data: &Value, key: &'static str, stage: &'static str) -> Result<()> {
    let items = data
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| QmError::Protocol {
            stage,
            message: format!("missing or non-array {key}"),
        })?;
    if items.iter().any(|item| !item.is_object()) {
        return Err(QmError::Protocol {
            stage,
            message: format!("{key} contains a non-object item"),
        });
    }
    Ok(())
}

fn require_radar_tracks(data: &Value) -> Result<()> {
    let items = data
        .get("VecSongs")
        .and_then(Value::as_array)
        .ok_or_else(|| QmError::Protocol {
            stage: "recommend.radar.VecSongs",
            message: "missing or non-array VecSongs".into(),
        })?;
    if items
        .iter()
        .any(|item| item.get("Track").is_none_or(|track| !track.is_object()))
    {
        return Err(QmError::Protocol {
            stage: "recommend.radar.VecSongs.Track",
            message: "VecSongs contains an item without an object Track".into(),
        });
    }
    Ok(())
}

fn parse_daily_recommendation_songlist_id(html: &str) -> Result<i64> {
    let bytes = html.as_bytes();
    for (marker_start, _) in html.match_indices(DAILY_RECOMMENDATION_LABEL) {
        let before_start = marker_start.saturating_sub(DAILY_RECOMMENDATION_SCAN_BYTES);
        let card_start = bytes[before_start..marker_start]
            .windows(b"<li".len())
            .rposition(|window| window.eq_ignore_ascii_case(b"<li"))
            .map_or(before_start, |position| before_start + position);
        if let Some(songlist_id) = find_last_data_rid(&bytes[card_start..marker_start]) {
            return Ok(songlist_id);
        }

        let after_start = marker_start + DAILY_RECOMMENDATION_LABEL.len();
        let scan_end = after_start
            .saturating_add(DAILY_RECOMMENDATION_SCAN_BYTES)
            .min(bytes.len());
        let after_end = bytes[after_start..scan_end]
            .windows(b"</li>".len())
            .position(|window| window.eq_ignore_ascii_case(b"</li>"))
            .map_or(scan_end, |position| after_start + position);
        if let Some(songlist_id) = find_first_data_rid(&bytes[after_start..after_end]) {
            return Ok(songlist_id);
        }
    }
    Err(QmError::Protocol {
        stage: "recommend.daily.data-rid",
        message: "daily recommendation card is missing a valid songlist id".into(),
    })
}

fn find_last_data_rid(bytes: &[u8]) -> Option<i64> {
    let needle = b"data-rid";
    let mut end = bytes.len();
    while end >= needle.len() {
        let position = bytes[..end]
            .windows(needle.len())
            .rposition(|window| window.eq_ignore_ascii_case(needle))?;
        if let Some(songlist_id) = parse_data_rid(bytes, position + needle.len()) {
            return Some(songlist_id);
        }
        end = position;
    }
    None
}

fn find_first_data_rid(bytes: &[u8]) -> Option<i64> {
    let needle = b"data-rid";
    let mut start = 0;
    while start + needle.len() <= bytes.len() {
        let relative = bytes[start..]
            .windows(needle.len())
            .position(|window| window.eq_ignore_ascii_case(needle))?;
        let position = start + relative;
        if let Some(songlist_id) = parse_data_rid(bytes, position + needle.len()) {
            return Some(songlist_id);
        }
        start = position + needle.len();
    }
    None
}

fn parse_data_rid(bytes: &[u8], mut cursor: usize) -> Option<i64> {
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'=') {
        return None;
    }
    cursor += 1;
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'\\') && matches!(bytes.get(cursor + 1), Some(b'\'' | b'"')) {
        cursor += 1;
    }
    if matches!(bytes.get(cursor), Some(b'\'' | b'"')) {
        cursor += 1;
    }
    let digits_start = cursor;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == digits_start || cursor - digits_start > 19 {
        return None;
    }
    std::str::from_utf8(&bytes[digits_start..cursor])
        .ok()?
        .parse::<i64>()
        .ok()
        .filter(|songlist_id| *songlist_id > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    use crate::transport::{ApiTransport, TransportRequest, TransportResponse};

    type CapturedRequest = (String, Vec<(String, String)>);

    #[derive(Debug, Default)]
    struct DailyRecommendationTransport {
        requests: Mutex<Vec<CapturedRequest>>,
    }

    #[async_trait]
    impl ApiTransport for DailyRecommendationTransport {
        async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
            self.requests
                .lock()
                .expect("request capture")
                .push((request.url.clone(), request.headers.clone()));
            Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: Vec::new(),
                body: r#"<li><a class="playlist__link" data-rid="7654321"><img></a><h4><a>今日私享</a></h4></li>"#
                    .as_bytes()
                    .to_vec(),
            })
        }
    }

    #[test]
    fn recommendation_request_validation_is_bounded() {
        assert!(validate_guess_request(&GuessRecommendRequest::default()).is_ok());
        assert!(validate_guess_request(&GuessRecommendRequest {
            limit: 0,
            ..Default::default()
        })
        .is_err());
        assert!(validate_guess_request(&GuessRecommendRequest {
            limit: MAX_RECOMMEND_BATCH + 1,
            ..Default::default()
        })
        .is_err());
        assert!(validate_radar_request(&RadarRecommendRequest {
            page: 0,
            ..Default::default()
        })
        .is_err());
        assert!(validate_radar_request(&RadarRecommendRequest {
            entrance_song_ids: vec![1; MAX_RECOMMEND_SEED_IDS + 1],
            ..Default::default()
        })
        .is_err());
    }

    #[test]
    fn entry_cards_keep_only_openable_playlists_in_order() {
        let module: HomeModule = serde_json::from_value(serde_json::json!({
            "id": 301,
            "extra_info": {"moduleID": "recforyou@0@0"},
            "title_template": "Hi {String}  今日为你推荐",
            "title_content": "tester",
            "v_niche": [{"v_card": [
                {"id": "99", "type": 700, "subtype": 711, "title": "猜你喜欢-沉浸刷歌"},
                {"id": "5505165762", "type": 500, "subtype": 510, "title": "每日30首"},
                {"id": "211207", "type": 500, "subtype": 513, "title": "新歌推荐"},
                {"id": "211111", "type": 500, "subtype": 513, "title": "百万收藏"},
                {"id": "123123124", "type": 900, "subtype": 991, "title": "星光农场"},
                {"id": "211192", "type": 500, "subtype": 513, "title": "歌手漫游"},
                {"id": "211111", "type": 500, "subtype": 513, "title": "百万收藏"},
                {"id": "", "type": 500, "subtype": 0, "title": "更多为你推荐"}
            ]}]
        }))
        .expect("entry module");
        let cards = pick_entry_cards(&[module]);
        assert_eq!(
            cards
                .iter()
                .map(|card| (card.id.as_str(), card.title.as_str()))
                .collect::<Vec<_>>(),
            [
                ("5505165762", "每日30首"),
                ("211207", "新歌推荐"),
                ("211111", "百万收藏"),
                ("211192", "歌手漫游"),
            ]
        );
    }

    #[test]
    fn daily_recommendation_parser_selects_the_account_card() {
        let html = r#"
            <li><a data-rid="111"><img></a><h4>其他歌单</h4></li>
            <li><a class="playlist__link" data-rid='222'><img></a>
                <h4><a>Food rain的今日私享</a></h4></li>
            <li><a data-rid="333"><img></a><h4>下一歌单</h4></li>
        "#;
        assert_eq!(parse_daily_recommendation_songlist_id(html).unwrap(), 222);
    }

    #[test]
    fn daily_recommendation_parser_rejects_missing_or_invalid_ids() {
        let error = parse_daily_recommendation_songlist_id(
            r#"<li><a data-rid="not-a-number"></a><h4>今日私享</h4></li>"#,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            QmError::Protocol {
                stage: "recommend.daily.data-rid",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn daily_recommendation_requires_and_scopes_explicit_credentials() {
        let transport = Arc::new(DailyRecommendationTransport::default());
        let client = crate::Client::new_with_transport(None, None, transport.clone());
        let missing = client
            .recommend
            .get_daily_recommendation(None)
            .await
            .unwrap_err();
        assert!(matches!(missing, QmError::CredentialInvalid(_)));
        assert!(transport.requests.lock().unwrap().is_empty());

        let credential = Credential {
            musicid: 10_001,
            str_musicid: "10001".into(),
            musickey: "synthetic-key".into(),
            ..Default::default()
        };
        let response = client
            .recommend
            .get_daily_recommendation(Some(&credential))
            .await
            .unwrap();
        assert_eq!(response.songlist_id, 7_654_321);

        let requests = transport.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].0, DAILY_RECOMMENDATION_PAGE);
        let cookie = requests[0]
            .1
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("cookie"))
            .map(|(_, value)| value.as_str())
            .expect("credential cookie");
        assert!(cookie.contains("uin=10001"));
        assert!(cookie.contains("qm_keyst=synthetic-key"));
    }
}
