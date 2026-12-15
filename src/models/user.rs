//! User API 返回模型定义 (对应 Python 端 `models/user.py`).

use serde::Deserialize;
use serde_json::Value;

use super::base::{Album, Singer, Song, SongList, MV};
use crate::jsonpath_model;
use crate::models::de::null_as_default;

/// Current account profile decoded from the desktop base-info service.
#[derive(Debug, Clone)]
pub struct CurrentUserProfile {
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub encrypted_uin: Option<String>,
}

impl CurrentUserProfile {
    pub(crate) fn parse(data: &serde_json::Value, uin: &str) -> crate::Result<Self> {
        use serde_json::Value;
        let profile = if let Some(map) = data.get("map_userinfo") {
            map.get(uin).ok_or_else(|| {
                crate::QmError::ApiData("profile account identity mismatch".into())
            })?
        } else {
            data.get("userInfo")
                .or_else(|| data.get("info"))
                .unwrap_or(data)
        };
        let field = |value: &Value, names: &[&str]| {
            names.iter().find_map(|name| {
                let value = value.get(*name)?;
                value
                    .as_str()
                    .map(ToOwned::to_owned)
                    .or_else(|| value.as_u64().map(|v| v.to_string()))
            })
        };
        let nickname = field(profile, &["nick", "nickname", "name", "Name", "NickName"])
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| crate::QmError::ApiData("profile nickname missing".into()))?;
        let avatar_url = field(
            profile,
            &[
                "headurl",
                "headUrl",
                "avatar",
                "avatarUrl",
                "Avatar",
                "logo",
                "ifpicurl",
            ],
        )
        .as_deref()
        .and_then(crate::artwork::normalize_avatar_url)
        .or_else(|| crate::artwork::fallback_qq_avatar_url(uin));
        let encrypted_uin = field(
            profile,
            &["encryptUin", "encrypt_uin", "euin", "EncryptUin"],
        )
        .or_else(|| field(data, &["encryptUin", "encrypt_uin", "euin", "EncryptUin"]))
        .filter(|value| !value.trim().is_empty());
        Ok(Self {
            nickname,
            avatar_url,
            encrypted_uin,
        })
    }
}

/// 用户歌单列表中的单个歌单摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserPlaylistSummary {
    #[serde(flatten)]
    pub base: SongList,
    #[serde(alias = "createTime")]
    pub create_time: i64,
    #[serde(alias = "updateTime")]
    pub update_time: i64,
    pub uin: String,
    pub nick: String,
    #[serde(alias = "bigpicUrl")]
    pub bigpic_url: String,
    #[serde(alias = "albumPicUrl")]
    pub album_pic_url: String,
    pub avatar: String,
    #[serde(alias = "identIcon")]
    pub ident_icon: String,
    #[serde(alias = "layerUrl")]
    pub layer_url: String,
    pub invalid: bool,
    #[serde(alias = "dirShow")]
    pub dir_show: i64,
    #[serde(alias = "fav_cnt")]
    pub create_fav_cnt: i64,
    pub play_cnt: i64,
    pub comment_cnt: i64,
    #[serde(alias = "opType")]
    pub op_type: i64,
    #[serde(alias = "sortWeight")]
    pub sort_weight: i64,
}

jsonpath_model!(UserCreatedSonglistResponse {
    total: "$.total" => i64,
    playlists: "$.v_playlist[*]" => Vec<UserPlaylistSummary>,
    deleted_ids: "$.v_delTid" => Vec<i64>,
    finished: "$.bFinish" => bool,
});

/// 用户收藏歌单列表中的单个条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserFavSonglistItem {
    #[serde(flatten)]
    pub base: SongList,
    pub uin: String,
    pub nickname: String,
    #[serde(alias = "createtime")]
    pub create_time: i64,
    #[serde(alias = "updateTime")]
    pub update_time: i64,
    #[serde(alias = "orderTime")]
    pub order_time: i64,
    #[serde(alias = "dirShow")]
    pub dir_show: i64,
    #[serde(alias = "dirType")]
    pub dir_type: i64,
    #[serde(alias = "edgeMark")]
    pub edge_mark: String,
    #[serde(alias = "layerUrl")]
    pub layer_url: String,
    #[serde(alias = "albumPicUrl")]
    pub album_pic_url: String,
    #[serde(alias = "opType")]
    pub op_type: i64,
    #[serde(alias = "sortWeight")]
    pub sort_weight: i64,
    pub readtime: i64,
}

jsonpath_model!(UserFavSonglistResponse {
    number: "$.number" => i64,
    total: "$.total" => i64,
    hasmore: "$.hasmore" => i64,
    hide: "$.hide" => bool,
    playlists: "$.v_list" => Vec<UserFavSonglistItem>,
    deleted_ids: "$.v_delTids" => Vec<i64>,
    failed_ids: "$.v_failTids" => Vec<i64>,
});

/// 用户收藏专辑列表中的单个专辑条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserFavAlbumItem {
    #[serde(flatten)]
    pub base: Album,
    pub songnum: i64,
    pub pubtime: i64,
    pub ordertime: i64,
    pub status: i64,
    pub loc: i64,
    #[serde(alias = "v_singer")]
    pub singers: Vec<Singer>,
}

jsonpath_model!(UserFavAlbumResponse {
    number: "$.number" => i64,
    total: "$.total" => i64,
    hasmore: "$.hasmore" => i64,
    hide: "$.hide" => bool,
    albums: "$.v_list[*]" => Vec<UserFavAlbumItem>,
    failed_album_ids: "$.v_failAlbumId" => Vec<i64>,
});

/// 音乐基因头部卡片的偏好设置入口.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGenePreferences {
    #[serde(alias = "JumpUrl")]
    pub jump_url: String,
    #[serde(alias = "PreferencesJumpUrl")]
    pub preferences_jump_url: String,
}

/// 用户音乐基因页头部卡片信息.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserInfoCard {
    #[serde(alias = "HeadUrl")]
    pub head_url: String,
    #[serde(alias = "NickName")]
    pub nick_name: String,
    #[serde(alias = "Signature")]
    pub signature: String,
    #[serde(alias = "EncryptionAccount")]
    pub encryption_account: String,
    #[serde(alias = "Preferences")]
    pub preferences: MusicGenePreferences,
}

/// 音乐基因条目共用的展示基座 (`Base`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneBase {
    #[serde(alias = "EnglishName")]
    pub english_name: String,
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "KeyWord")]
    pub key_word: String,
    #[serde(alias = "Pic")]
    pub pic: String,
    #[serde(alias = "ShowType")]
    pub show_type: i64,
    #[serde(alias = "Slogan")]
    pub slogan: String,
    #[serde(alias = "TypeTitle")]
    pub type_title: String,
}

/// 只带 `Base` 的音乐基因卡片 (时段口味 / 性格色彩 / 慢热程度 / 流派 / 歌手).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneCard {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: MusicGeneBase,
}

/// 音乐年龄条目 (`Ages[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneAge {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: MusicGeneBase,
    #[serde(alias = "ChangeAge")]
    pub change_age: i64,
    #[serde(alias = "ChangeAgeTag")]
    pub change_age_tag: String,
}

/// 耳感 BPM (`BPM`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneBpm {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: MusicGeneBase,
    #[serde(alias = "CardBPMActExt", deserialize_with = "null_as_default")]
    pub card_bpm_act_ext: Vec<Value>,
    #[serde(alias = "MaxScore")]
    pub max_score: i64,
    #[serde(alias = "MinScore")]
    pub min_score: i64,
}

/// 律动感 (`Grooving`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneGrooving {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: MusicGeneBase,
    #[serde(alias = "Level")]
    pub level: i64,
}

/// 人格 (`Personality`): `base.type_title` 即 MBTI (如 `INTJ`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGenePersonality {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: MusicGeneBase,
    #[serde(alias = "GuideScheme")]
    pub guide_scheme: String,
    #[serde(alias = "GuideTxt")]
    pub guide_txt: String,
    #[serde(alias = "RealMBTI", deserialize_with = "null_as_default")]
    pub real_mbti: MusicGeneBase,
}

/// 状态指数条目 (`StatusIndex.Base[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneStatus {
    #[serde(alias = "ChangeNum")]
    pub change_num: i64,
    #[serde(alias = "EnglishName")]
    pub english_name: String,
    #[serde(alias = "Num")]
    pub num: i64,
    #[serde(alias = "Pic")]
    pub pic: String,
    #[serde(alias = "ShowType")]
    pub show_type: i64,
    /// 服务端下发的是 JSON 字符串 (如 `"[]"`), 保持原样.
    #[serde(alias = "StatusTimes")]
    pub status_times: String,
    #[serde(alias = "TypeTitle")]
    pub type_title: String,
}

/// 状态指数 (`StatusIndex`): 压力值 / 孤独值 / 含糖量 / 鸡血值.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneStatusIndex {
    #[serde(alias = "Base", deserialize_with = "null_as_default")]
    pub base: Vec<MusicGeneStatus>,
    #[serde(alias = "ShowType")]
    pub show_type: i64,
}

/// 主描述里的引导信息 (`MainDescription.Bootstrapping`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneBootstrapping {
    #[serde(alias = "JumpTitle")]
    pub jump_title: String,
    #[serde(alias = "LogoName")]
    pub logo_name: String,
    #[serde(alias = "Scheme")]
    pub scheme: String,
    #[serde(alias = "Title")]
    pub title: String,
}

/// 音乐人格主文案 (`MainDescription`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneMainDescription {
    #[serde(alias = "Bootstrapping", deserialize_with = "null_as_default")]
    pub bootstrapping: MusicGeneBootstrapping,
    #[serde(alias = "Description")]
    pub description: String,
}

/// 深度解读占位 (`DeepseekInterpretation`), 当前服务端多回空.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicGeneDeepseek {
    #[serde(alias = "BlockPage")]
    pub block_page: i64,
    #[serde(alias = "Cards")]
    pub cards: Option<Value>,
    #[serde(alias = "IfBlock")]
    pub if_block: bool,
    #[serde(alias = "ReportFiled")]
    pub report_filed: String,
    #[serde(alias = "Tags")]
    pub tags: Option<Value>,
}

/// 听歌报告里的单个月份统计.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListeningReportMonth {
    #[serde(alias = "Month")]
    pub month: i64,
    #[serde(alias = "Num")]
    pub num: i64,
}

/// 用户听歌报告摘要: 近几个月的播放数.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListeningReport {
    #[serde(alias = "CurrentMonth")]
    pub current_month: i64,
    #[serde(alias = "Report", deserialize_with = "null_as_default")]
    pub report: Vec<ListeningReportMonth>,
    #[serde(alias = "ShowType")]
    pub show_type: i64,
}

/// 用户音乐基因视图响应 (`music.recommend.UserProfileSettingSvr/GetProfileReport`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserMusicGeneResponse {
    #[serde(alias = "UserInfoCard")]
    pub user_info_card: UserInfoCard,
    #[serde(alias = "ListeningReport")]
    pub listening_report: ListeningReport,
    #[serde(alias = "SortArray")]
    pub sort_array: Vec<i64>,
    /// 服务端下发 0/1, 不是 JSON bool.
    #[serde(alias = "IsVisitAccount")]
    pub is_visit_account: i64,
    #[serde(alias = "Ages", deserialize_with = "null_as_default")]
    pub ages: Vec<MusicGeneAge>,
    #[serde(alias = "BPM")]
    pub bpm: MusicGeneBpm,
    #[serde(alias = "CharacterColor")]
    pub character_color: MusicGeneCard,
    #[serde(alias = "DeepseekInterpretation")]
    pub deepseek_interpretation: MusicGeneDeepseek,
    #[serde(alias = "Genres", deserialize_with = "null_as_default")]
    pub genres: Vec<MusicGeneCard>,
    #[serde(alias = "Grooving")]
    pub grooving: MusicGeneGrooving,
    #[serde(alias = "MainDescription")]
    pub main_description: MusicGeneMainDescription,
    /// 音乐口味标签; 服务端常回空数组, 结构未定, 保留原始值.
    #[serde(alias = "MusicTastes", deserialize_with = "null_as_default")]
    pub music_tastes: Vec<Value>,
    #[serde(alias = "Personality")]
    pub personality: MusicGenePersonality,
    #[serde(alias = "Singers", deserialize_with = "null_as_default")]
    pub singers: Vec<MusicGeneCard>,
    #[serde(alias = "SlowDegrees")]
    pub slow_degrees: MusicGeneCard,
    #[serde(alias = "StatusIndex")]
    pub status_index: MusicGeneStatusIndex,
    #[serde(alias = "TimePreference")]
    pub time_preference: MusicGeneCard,
}

/// 用户主页头部基础信息.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserHomepageBaseInfo {
    #[serde(alias = "EncryptedUin")]
    pub encrypted_uin: String,
    #[serde(alias = "Name")]
    pub name: String,
    #[serde(alias = "Avatar")]
    pub avatar: String,
    #[serde(alias = "BackgroundImage")]
    pub background_image: String,
    #[serde(alias = "UserType")]
    pub user_type: i64,
}

jsonpath_model!(UserHomepageResponse {
    base_info: "$.Info.BaseInfo" => strict(UserHomepageBaseInfo),
    singer: "$.Info.Singer" => default(Value),
    is_followed: "$.Info.IsFollowed" => default(i64),
    tab_detail: "$.TabDetail" => default(Value),
});

/// VIP 信息响应中的会员身份明细块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct VipIdentity {
    pub vip: i64,
    #[serde(alias = "HugeVip")]
    pub huge_vip: i64,
    #[serde(alias = "HugeVipStart")]
    pub huge_vip_start: String,
    #[serde(alias = "HugeVipEnd")]
    pub huge_vip_end: String,
    #[serde(alias = "yearflag")]
    pub year_flag: i64,
    #[serde(alias = "HugeYearFlag")]
    pub huge_year_flag: i64,
    pub twelve: i64,
    #[serde(alias = "twelveStart")]
    pub twelve_start: String,
    #[serde(alias = "twelveEnd")]
    pub twelve_end: String,
    #[serde(alias = "ChildVip")]
    pub child_vip: i64,
    #[serde(alias = "ExpVip")]
    pub exp_vip: i64,
    #[serde(alias = "GroupVipFlag")]
    pub group_vip_flag: i64,
    #[serde(alias = "GroupVipStart")]
    pub group_vip_start: String,
    #[serde(alias = "GroupVipEnd")]
    pub group_vip_end: String,
    #[serde(alias = "CPLoverFlag")]
    pub cp_lover_flag: i64,
    #[serde(alias = "CPLoverStart")]
    pub cp_lover_start: String,
    #[serde(alias = "CPLoverEnd")]
    pub cp_lover_end: String,
    #[serde(alias = "AdVipFlag")]
    pub ad_vip_flag: i64,
    pub eight: i64,
    #[serde(alias = "eightStart")]
    pub eight_start: String,
    #[serde(alias = "eightEnd")]
    pub eight_end: String,
    pub level: i64,
    #[serde(alias = "nextlevel")]
    pub next_level: i64,
    pub icon: String,
    #[serde(alias = "purchaseUrl")]
    pub purchase_url: String,
}

/// VIP 信息响应中的用户权益摘要块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct VipUserInfo {
    #[serde(alias = "buy_url", alias = "buyurl")]
    pub buy_url: String,
    #[serde(alias = "my_vip_url", alias = "myvipurl")]
    pub my_vip_url: String,
    pub score: i64,
    pub expire: i64,
    #[serde(alias = "music_level")]
    pub music_level: i64,
}

/// VIP 信息视图响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserVipInfoResponse {
    #[serde(alias = "auto_down", alias = "autoDown", alias = "autodown")]
    pub auto_down: i64,
    #[serde(alias = "canRenew")]
    pub can_renew: i64,
    #[serde(alias = "max_dir_num", alias = "maxDirNum", alias = "maxdirnum")]
    pub max_dir_num: i64,
    #[serde(alias = "max_song_num", alias = "maxSongNum", alias = "maxsongnum")]
    pub max_song_num: i64,
    #[serde(alias = "song_limit_msg", alias = "songLimitMsg")]
    pub song_limit_msg: String,
    pub svip: i64,
    pub star: i64,
    #[serde(alias = "starstart")]
    pub star_start: String,
    #[serde(alias = "starend")]
    pub star_end: String,
    pub ystar: i64,
    #[serde(alias = "ystarstart")]
    pub ystar_start: String,
    #[serde(alias = "ystarend")]
    pub ystar_end: String,
    pub identity: VipIdentity,
    pub userinfo: VipUserInfo,
}

/// 关注或粉丝列表中的单个用户条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RelationUser {
    #[serde(alias = "MID")]
    pub mid: String,
    #[serde(alias = "EncUin")]
    pub enc_uin: String,
    #[serde(alias = "Name")]
    pub name: String,
    #[serde(alias = "Desc")]
    pub desc: String,
    #[serde(alias = "AvatarUrl")]
    pub avatar_url: String,
    #[serde(alias = "FanNum")]
    pub fan_num: i64,
    #[serde(alias = "IsFollow")]
    pub is_follow: bool,
}

jsonpath_model!(UserRelationListResponse {
    total: "$.Total" => strict(i64),
    users: "$.List[*]" => strict(Vec<RelationUser>),
    has_more: "$.HasMore" => default(bool),
    last_pos: "$.LastPos" => default(String),
    msg: "$.Msg" => default(String),
    lock_flag: "$.LockFlag" => default(i64),
    lock_msg: "$.LockMsg" => default(String),
});

/// 好友列表中的单个好友条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FriendEntry {
    #[serde(alias = "EncryptUin")]
    pub encrypt_uin: String,
    #[serde(alias = "UserName")]
    pub user_name: String,
    #[serde(alias = "AvatarUrl")]
    pub avatar_url: String,
    #[serde(alias = "IsFollow")]
    pub is_follow: bool,
}

/// 好友列表视图响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserFriendListResponse {
    #[serde(alias = "Friends")]
    pub friends: Vec<FriendEntry>,
    #[serde(alias = "HasMore")]
    pub has_more: bool,
}

/// 用户收藏 MV 列表中的单个条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserFavMvItem {
    #[serde(flatten)]
    pub base: MV,
    #[serde(alias = "picUrl")]
    pub picurl: String,
    pub playcount: i64,
    pub publish_date: i64,
    #[serde(alias = "singerId")]
    pub singer_id: i64,
    #[serde(alias = "singerMid")]
    pub singer_mid: String,
    #[serde(alias = "singerName")]
    pub singer_name: String,
    pub status: i64,
}

/// 用户收藏 MV 列表视图响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserFavMvResponse {
    pub code: i64,
    #[serde(alias = "subCode", alias = "subcode")]
    pub sub_code: i64,
    pub msg: String,
    #[serde(alias = "mvlist")]
    pub mv_list: Vec<UserFavMvItem>,
}

/// 不喜欢列表中的单个条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DislikeItem {
    #[serde(alias = "ID")]
    pub id: String,
    #[serde(alias = "Name")]
    pub name: String,
    #[serde(alias = "Img")]
    pub img: String,
    #[serde(alias = "IdType")]
    pub id_type: i64,
    #[serde(alias = "Time")]
    pub time: i64,
}

/// GetDislikeList 响应数据.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DislikeListData {
    #[serde(alias = "Retcode")]
    pub retcode: i64,
    #[serde(alias = "Msg")]
    pub msg: String,
    #[serde(alias = "Singers")]
    pub singers: Vec<DislikeItem>,
    #[serde(alias = "Songs")]
    pub songs: Vec<DislikeItem>,
    #[serde(alias = "Styles")]
    pub styles: Vec<DislikeItem>,
    #[serde(alias = "Page")]
    pub page: i64,
    #[serde(alias = "Token")]
    pub token: String,
}

/// 不喜欢条目类型 (`music.feedback.FeedbackBlack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DislikeIdType {
    /// 歌曲.
    Songs = 1,
    /// 歌手.
    Singers = 2,
    /// 曲风.
    Styles = 3,
}

impl DislikeIdType {
    /// 对应的请求键名 (如 `Songs`).
    pub fn as_key(self) -> &'static str {
        match self {
            DislikeIdType::Songs => "Songs",
            DislikeIdType::Singers => "Singers",
            DislikeIdType::Styles => "Styles",
        }
    }
}

/// 关注 / 取关动作 (`cgi_concern_user_v2` 的 `opertype`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcernAction {
    /// 关注.
    Follow = 0,
    /// 取消关注.
    Unfollow = 1,
}

/// MV 收藏动作 (`AddDelFavMV` 的 `opType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MvFavAction {
    /// 收藏.
    Fav = 0,
    /// 取消收藏.
    Unfav = 1,
}

/// 听歌档案统计块 (`GetUserMusicProfileList.stat` / `GetUserMusicProfileDetail.stat`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicProfileStat {
    #[serde(alias = "cacheStatus")]
    pub cache_status: i64,
    #[serde(alias = "cacheUpdateTime")]
    pub cache_update_time: i64,
    pub now: i64,
    #[serde(alias = "sameSingerID")]
    pub same_singer_id: i64,
}

/// 听歌档案里的一张榜单 / 偏好卡片.
///
/// 卡片只带 `song_ids`; 要拿完整曲目需用 [`MusicProfileCard::cmd`] 调
/// `get_music_profile_detail_with_ext` 并原样传回 `tj_report` / `ext`。
/// 同一 `cmd` 可能出现多次 (例如不同年份的回忆榜)。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicProfileCard {
    /// 详情接口 (`GetUserMusicProfileDetail`) 的 `cmd` 入参.
    pub cmd: i64,
    pub cover: String,
    #[serde(alias = "subTitle")]
    pub subtitle: String,
    pub title: String,
    /// 埋点串, 宿主一般不需要.
    #[serde(alias = "tj_report")]
    pub tj_report: String,
    pub r#type: i64,
    /// 该卡片的歌曲 id 列表; 服务端可能回 `null` (例如“好友排行”).
    #[serde(alias = "idList", deserialize_with = "null_as_default")]
    pub song_ids: Vec<i64>,
    #[serde(alias = "singerID")]
    pub singer_id: i64,
    pub url: String,
    pub year: i64,
    pub ext: Option<Value>,
}

/// 听歌档案的一行 (例如“偏爱歌曲排行榜”).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MusicProfileRow {
    pub title: String,
    #[serde(deserialize_with = "null_as_default")]
    pub cards: Vec<MusicProfileCard>,
}

/// 听歌档案总览响应 (`music.individuation.UserMusicProfileSvr/GetUserMusicProfileList`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserMusicProfileListResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub rows: Vec<MusicProfileRow>,
    pub stat: MusicProfileStat,
}

impl UserMusicProfileListResponse {
    /// 按行顺序遍历全部卡片.
    pub fn cards(&self) -> impl Iterator<Item = &MusicProfileCard> + '_ {
        self.rows.iter().flat_map(|row| row.cards.iter())
    }

    /// 按 `cmd` 取卡片 (可能出现多张, 例如多个年份).
    pub fn cards_with_cmd(&self, cmd: i64) -> impl Iterator<Item = &MusicProfileCard> + '_ {
        self.cards().filter(move |card| card.cmd == cmd)
    }
}

/// 听歌档案单卡详情 (`music.individuation.UserMusicProfileSvr/GetUserMusicProfileDetail`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UserMusicProfileDetailResponse {
    #[serde(alias = "autoplayAbtID")]
    pub autoplay_abt_id: String,
    pub cover: String,
    #[serde(alias = "isShowAutoplay")]
    pub is_show_autoplay: i64,
    pub stat: MusicProfileStat,
    #[serde(alias = "subTitle")]
    pub subtitle: String,
    pub title: String,
    #[serde(alias = "tj_report")]
    pub tj_report: String,
    /// 该卡片的完整曲目 (已按服务端口径排好序).
    #[serde(deserialize_with = "null_as_default")]
    pub tracks: Vec<Song>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn music_profile_list_parses_rows_cards_and_stats() {
        let response: UserMusicProfileListResponse = serde_json::from_value(json!({
            "rows": [
                {
                    "title": "偏爱歌曲排行榜",
                    "cards": [
                        {
                            "cmd": 4, "cover": "https://example.invalid/week.jpg",
                            "ext": null, "idList": [222530517, 329006143],
                            "singerID": 0, "subTitle": "你的听歌周榜",
                            "title": "你的听歌周榜", "tj_report": "15_10000225_0_11_20044_0",
                            "type": 3, "url": "", "year": 0
                        },
                        {
                            "cmd": 13, "cover": "https://example.invalid/friends.png",
                            "ext": null, "idList": null, "singerID": 0,
                            "subTitle": "", "title": "好友排行", "tj_report": "",
                            "type": 3, "url": "https://example.invalid/friends", "year": 0
                        }
                    ]
                },
                {
                    "title": "你的偏好口味",
                    "cards": [
                        {
                            "cmd": 22, "cover": "https://example.invalid/singer.jpg",
                            "ext": {"k": "v"}, "idList": [1, 2, 3], "singerID": 5021,
                            "subTitle": "你最爱听", "title": "最近偏爱歌手卫兰",
                            "tj_report": "", "type": 3, "url": "", "year": 0
                        },
                        {
                            "cmd": 22, "cover": "https://example.invalid/singer2.jpg",
                            "ext": null, "idList": [4], "singerID": 980851,
                            "subTitle": "你最爱听", "title": "最近偏爱歌手imase",
                            "tj_report": "", "type": 3, "url": "", "year": 0
                        }
                    ]
                }
            ],
            "stat": {"cacheStatus": 2, "cacheUpdateTime": 1797301244, "now": 1797301244, "sameSingerID": 0}
        }))
        .expect("music profile list should deserialize");

        assert_eq!(response.rows.len(), 2);
        assert_eq!(response.cards().count(), 4);
        assert_eq!(response.stat.cache_status, 2);

        let week = response.cards_with_cmd(4).next().expect("weekly card");
        assert_eq!(week.title, "你的听歌周榜");
        assert_eq!(week.subtitle, "你的听歌周榜");
        assert_eq!(week.song_ids, vec![222530517, 329006143]);

        let friends = response.cards_with_cmd(13).next().expect("friend card");
        assert!(friends.song_ids.is_empty(), "null idList becomes empty");
        assert_eq!(friends.url, "https://example.invalid/friends");

        let singers: Vec<&MusicProfileCard> = response.cards_with_cmd(22).collect();
        assert_eq!(singers.len(), 2);
        assert_eq!(singers[0].singer_id, 5021);
        assert_eq!(singers[0].ext, Some(json!({"k": "v"})));
    }

    #[test]
    fn music_profile_list_tolerates_missing_and_null_rows() {
        for payload in [
            json!({}),
            json!({"rows": null}),
            json!({"rows": [{"cards": null}]}),
        ] {
            let response: UserMusicProfileListResponse = serde_json::from_value(payload.clone())
                .unwrap_or_else(|e| panic!("payload {payload} must deserialize: {e}"));
            assert_eq!(response.cards().count(), 0, "payload {payload}");
        }
    }

    #[test]
    fn music_profile_detail_parses_full_tracks() {
        let response: UserMusicProfileDetailResponse = serde_json::from_value(json!({
            "autoplayAbtID": "32016_32016006",
            "cover": "https://example.invalid/week.jpg",
            "isShowAutoplay": 1,
            "stat": {"cacheStatus": 2, "cacheUpdateTime": 1797301266, "now": 1797301266, "sameSingerID": 0},
            "subTitle": "你的听歌周榜",
            "title": "你的听歌周榜",
            "tj_report": "",
            "tracks": [
                {
                    "id": 222530517, "mid": "002bUURG2lNn87", "name": "Cage (NTv)(feat.Tielle)",
                    "title": "Cage (NTv)(feat.Tielle)", "subtitle": "《机动战士高达NT》动画电影插曲",
                    "version": 0, "type": 1, "interval": 282,
                    "singer": [{"id": 2716822, "mid": "004femAh43yIZG", "name": "SawanoHiroyuki[nZk]"}],
                    "album": {"id": 5274437, "mid": "000aLFiU17t7gH", "name": "narrative / NOISEofRAIN"}
                }
            ]
        }))
        .expect("music profile detail should deserialize");

        assert_eq!(response.title, "你的听歌周榜");
        assert_eq!(response.autoplay_abt_id, "32016_32016006");
        assert_eq!(response.is_show_autoplay, 1);
        assert_eq!(response.tracks.len(), 1);
        assert_eq!(response.tracks[0].mid, "002bUURG2lNn87");
        assert_eq!(response.tracks[0].interval, 282);
    }

    #[test]
    fn music_profile_detail_tolerates_null_tracks() {
        let response: UserMusicProfileDetailResponse =
            serde_json::from_value(json!({"title": "好友排行", "tracks": null}))
                .expect("null tracks should deserialize");
        assert!(response.tracks.is_empty());
    }

    #[test]
    fn music_gene_decodes_every_section_with_pascal_case_keys() {
        let response: UserMusicGeneResponse = serde_json::from_value(json!({
            "IsVisitAccount": 0,
            "SortArray": [90, 20, 54, 30, 70, 80, 51, 53, 40],
            "UserInfoCard": {
                "EncryptionAccount": "oin**", "HeadUrl": "https://example.invalid/a.jpg",
                "NickName": "n", "Signature": "",
                "Preferences": {"JumpUrl": "https://example.invalid/j", "PreferencesJumpUrl": "qqmusic://p"}
            },
            "ListeningReport": {
                "CurrentMonth": 12, "ShowType": 10,
                "Report": [{"Month": 7, "Num": 230}, {"Month": 12, "Num": 51}]
            },
            "Ages": [{
                "Base": {"EnglishName": "", "Id": "", "KeyWord": "音乐年龄", "Pic": "p",
                         "ShowType": 30, "Slogan": "s", "TypeTitle": "15岁"},
                "ChangeAge": 0, "ChangeAgeTag": "岁月静好"
            }],
            "BPM": {
                "Base": {"TypeTitle": "BPM 3档", "ShowType": 51},
                "CardBPMActExt": [], "MaxScore": 114, "MinScore": 88
            },
            "Grooving": {"Base": {"TypeTitle": "1级"}, "Level": 2},
            "Personality": {
                "Base": {"TypeTitle": "INTJ", "Slogan": "神秘的「理性能力者」"},
                "GuideScheme": "", "GuideTxt": "",
                "RealMBTI": {"TypeTitle": ""}
            },
            "TimePreference": {"Base": {"TypeTitle": "日暮耳机党"}},
            "CharacterColor": {"Base": {"TypeTitle": "水墨蓝"}},
            "SlowDegrees": {"Base": {"TypeTitle": ""}},
            "Genres": [{"Base": {"TypeTitle": "流行", "EnglishName": "Pop"}}],
            "Singers": [{"Base": {"TypeTitle": "卫兰"}}, {"Base": {"TypeTitle": "imase"}}],
            "StatusIndex": {
                "ShowType": 90,
                "Base": [
                    {"ChangeNum": -3, "EnglishName": "pressure", "Num": 1, "Pic": "p1",
                     "ShowType": 90, "StatusTimes": "[]", "TypeTitle": "压力值"},
                    {"ChangeNum": 27, "EnglishName": "loneliness", "Num": 63, "Pic": "p2",
                     "ShowType": 90, "StatusTimes": "[]", "TypeTitle": "孤独值"}
                ]
            },
            "MainDescription": {
                "Bootstrapping": {"JumpTitle": "", "LogoName": "", "Scheme": "", "Title": "t"},
                "Description": "与你同是“INTJ”人格的朋友仅有罕见的3.74%。"
            },
            "MusicTastes": [],
            "DeepseekInterpretation": {"BlockPage": 0, "Cards": null, "IfBlock": false, "ReportFiled": "", "Tags": null}
        }))
        .expect("music gene should deserialize");

        assert_eq!(response.is_visit_account, 0);
        assert_eq!(response.user_info_card.nick_name, "n");
        assert_eq!(
            response.user_info_card.preferences.preferences_jump_url,
            "qqmusic://p"
        );
        assert_eq!(response.listening_report.current_month, 12);
        assert_eq!(
            response
                .listening_report
                .report
                .iter()
                .map(|m| (m.month, m.num))
                .collect::<Vec<_>>(),
            vec![(7, 230), (12, 51)]
        );

        assert_eq!(response.ages[0].base.type_title, "15岁");
        assert_eq!(response.ages[0].change_age_tag, "岁月静好");
        assert_eq!(response.bpm.base.type_title, "BPM 3档");
        assert_eq!((response.bpm.min_score, response.bpm.max_score), (88, 114));
        assert_eq!(response.grooving.level, 2);
        assert_eq!(response.personality.base.type_title, "INTJ");
        assert_eq!(response.time_preference.base.type_title, "日暮耳机党");
        assert_eq!(response.character_color.base.type_title, "水墨蓝");
        assert_eq!(response.genres[0].base.english_name, "Pop");
        assert_eq!(response.singers.len(), 2);

        assert_eq!(response.status_index.base.len(), 2);
        let pressure = &response.status_index.base[0];
        assert_eq!(pressure.type_title, "压力值");
        assert_eq!((pressure.num, pressure.change_num), (1, -3));
        assert_eq!(pressure.pic, "p1");
        assert_eq!(pressure.status_times, "[]");

        assert_eq!(response.main_description.bootstrapping.title, "t");
        assert!(response
            .main_description
            .description
            .starts_with("与你同是"));
        assert!(response.music_tastes.is_empty());
        assert!(!response.deepseek_interpretation.if_block);
    }

    #[test]
    fn music_gene_tolerates_empty_body() {
        let response: UserMusicGeneResponse =
            serde_json::from_value(json!({})).expect("empty gene body should deserialize");
        assert_eq!(response.is_visit_account, 0);
        assert!(response.ages.is_empty());
        assert!(response.genres.is_empty());
        assert!(response.listening_report.report.is_empty());
        assert!(response.main_description.description.is_empty());
    }
}
