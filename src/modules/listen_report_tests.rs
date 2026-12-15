use super::*;
use crate::{
    ApiTransport, Client, Credential, HttpBody, Platform, RetryClass, TransportRequest,
    TransportResponse,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Fixture {
    response: Mutex<Option<Vec<u8>>>,
    requests: Mutex<Vec<RecordedRequest>>,
}

struct RecordedRequest {
    url: String,
    body: Value,
    retry: RetryClass,
}

#[async_trait::async_trait]
impl ApiTransport for Fixture {
    async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
        let HttpBody::Json(body) = request.body else {
            panic!("expected JSON CGI request");
        };
        self.requests.lock().unwrap().push(RecordedRequest {
            url: request.url.clone(),
            body,
            retry: request.retry,
        });
        let body = self
            .response
            .lock()
            .unwrap()
            .take()
            .expect("unexpected extra request");
        Ok(TransportResponse {
            status: 200,
            final_url: request.url,
            headers: Vec::new(),
            body,
        })
    }
}

fn mock_client(response: Value) -> (Client, Arc<Fixture>) {
    let fixture = Arc::new(Fixture {
        response: Mutex::new(Some(serde_json::to_vec(&response).unwrap())),
        ..Default::default()
    });
    let client = Client::new_with_transport(None, Some(Platform::Web), fixture.clone());
    (client, fixture)
}

fn successful_reply(data: Value) -> Value {
    json!({"code":0,"req_0":{"code":0,"data":data}})
}

fn credential() -> Credential {
    Credential {
        musicid: 12345,
        str_musicid: "12345".into(),
        musickey: "synthetic-account-token".into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn home_decodes_observed_shape_and_sends_login_cookie() {
    let (client, fixture) = mock_client(successful_reply(json!({
        "consecutiveDays": 1,
        "totalDays": 3227,
        "reportDate": "20261215",
        "token": "share-token",
        "userInfo": {
            "avatar": "https://example.invalid/avatar.jpg",
            "nick": "tester",
            "personaCode": "INTJ",
            "personaName": "建筑师",
            "uin": "enc-uin**"
        },
        "musicMood": {"enable": true, "mood": "低落消沉", "ratio": 51, "title": "音乐心情"},
        "musicAge": {"age": 21.6, "diff": 0.2, "enable": true, "title": "音乐年龄", "upOrDown": 1},
        "listenTime": {
            "chart": null,
            "diffMin": 2455,
            "durationchart": [{"date": "12/15", "value": 2455}],
            "enable": true,
            "listenTimeMin": 2455,
            "title": "听歌时长",
            "upOrDown": 1
        },
        "tasteDiversitys": {
            "enable": true,
            "score": 88,
            "title": "口味多样性",
            "genre": {"label": "今日曲风", "totalCount": 17, "value": 6},
            "language": {"label": "今日语种", "totalCount": 5, "value": 3}
        },
        "todayMoment": {
            "enable": true,
            "scenes": [{
                "cover": "cover.jpg",
                "data": {"songName": "发如雪"},
                "date": "20261211",
                "desc": "红心收藏",
                "hasDetail": false,
                "subtitle": "1首新歌",
                "tag": "",
                "timeRange": "",
                "title": "音乐时刻 · 红心收藏",
                "ts": 0,
                "type": 6
            }]
        },
        "passport": {"cover": "", "enable": true, "hasNewUnlock": false, "title": "听歌护照", "totalCountryCnt": 195, "visitedCountryCnt": 25},
        "starCloud": {"enable": true, "mainNode": {"cover": "a", "name": "HOYO-MiX"}, "musicCnt": 39, "newCnt": 12, "nodes": [{"cover": "b", "name": "周杰伦"}], "title": "歌手星图"},
        "tasteSimilarity": {"enable": true, "friendEncUin": "friend**", "mainCover": "", "similarity": 22, "subCover": "", "title": "口味相似度"},
        "hearingHealth": {"enable": true, "healthScore": 94, "healthSeverity": "正常", "title": "听力报告"},
        "listenProfile": {"cover": "", "enable": true, "ext": {"userMusicProfileSvr_year": "2025"}, "scheme": "", "subTitle": "2025年12月", "subType": 17, "title": "2025年曾经挚爱收藏"}
    })));

    let home = client
        .listen_report
        .get_home(Some("2026-12-15"), Some(&credential()))
        .await
        .unwrap();

    assert_eq!(home.report_date, "20261215");
    assert_eq!(home.consecutive_days, 1);
    assert_eq!(home.total_days, 3227);
    assert_eq!(home.user_info.persona_code, "INTJ");
    assert_eq!(home.user_info.uin, "enc-uin**");
    assert_eq!(home.listen_time.duration_chart.len(), 1);
    assert_eq!(home.listen_time.duration_chart[0].value, 2455);
    assert!(home.listen_time.chart.is_empty());
    assert_eq!(home.taste_diversitys.genre.value, 6);
    assert_eq!(home.today_moment.scenes[0].scene_type, 6);
    assert_eq!(home.star_cloud.nodes[0].name, "周杰伦");
    assert_eq!(home.listen_profile.sub_type, 17);

    let requests = fixture.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url, "https://u.y.qq.com/cgi-bin/musicu.fcg");
    assert_eq!(request.retry, RetryClass::SafeRead);
    assert_eq!(
        request.body["req_0"]["module"],
        "music.individuation.ListenReportSvr"
    );
    assert_eq!(request.body["req_0"]["method"], "GetListenReportHome");
    assert_eq!(request.body["req_0"]["param"], json!({"date": "20261215"}));
}

#[tokio::test]
async fn date_and_month_validation_reject_non_compact_values_without_network() {
    let (client, fixture) = mock_client(successful_reply(json!({})));

    let error = client
        .listen_report
        .get_home(Some("202612"), Some(&credential()))
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::ValueError(_)), "got {error:?}");

    let error = client
        .listen_report
        .get_mood_curve(Some("2026-13"), Some(&credential()))
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::ValueError(_)), "got {error:?}");

    let error = client
        .listen_report
        .get_star_atlas_singer_detail(0, Some(&credential()))
        .await
        .unwrap_err();
    assert!(matches!(error, QmError::ValueError(_)), "got {error:?}");

    assert!(fixture.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn overview_decodes_tracks_modules_and_null_chart() {
    let (client, _) = mock_client(successful_reply(json!({
        "bar": {"202611": 145, "202612": 66},
        "card": {
            "cmd": 8,
            "cover": "cover.jpg",
            "subTitle": "#月榜",
            "title": "#12.7循环2次",
            "tracks": [{
                "id": 97773,
                "mid": "0039MnYb0qxYhV",
                "name": "晴天",
                "title": "晴天",
                "singer": [{"id": 4558, "mid": "0025NhlN2yWrP4", "name": "周杰伦"}],
                "album": {"id": 8220, "mid": "000MkMni19ClKG", "name": "叶惠美"},
                "interval": 269
            }]
        },
        "modules": [{
            "chart": null,
            "data": {"biz": "music_mood", "mood": "mood.png"},
            "jumpUrl": "https://example.invalid/mood.html",
            "moduleType": 1,
            "subTitle": "51%",
            "title": "音乐心情",
            "words": "低落消沉"
        }, {
            "chart": [{"label": "12/7", "value": 21.5}],
            "data": {"age": "21.6", "biz": "music_age"},
            "jumpUrl": "https://example.invalid/age.html",
            "moduleType": 4,
            "subTitle": "21.6",
            "title": "音乐年龄",
            "words": "岁"
        }],
        "modulesEnable": true,
        "friendRank": {"jumpTo": "qqmusic://x", "rank": "3"},
        "listenTime": {"activeHour": 0, "listenCnt": 66, "listenTimeSec": 0, "percent": 0, "upOrDown": 0},
        "dayTracks": [{"id": 1, "name": "a"}],
        "weekTracks": [],
        "monthTracks": [],
        "yearTracks": [{"id": 2, "name": "b"}]
    })));

    let overview = client
        .listen_report
        .get_overview(Some(&credential()))
        .await
        .unwrap();

    assert_eq!(overview.bar.get("202612"), Some(&66));
    assert_eq!(overview.card.cmd, 8);
    assert_eq!(overview.card.tracks[0].name, "晴天");
    assert!(overview.modules[0].chart.is_empty());
    assert_eq!(overview.modules[1].chart[0].value, 21.5);
    assert_eq!(overview.friend_rank.rank, "3");
    assert_eq!(overview.day_tracks[0].id, 1);
    assert_eq!(overview.year_tracks[0].id, 2);
}

#[tokio::test]
async fn mood_curve_and_play_curve_map_optional_params() {
    let (client, fixture) = mock_client(successful_reply(json!({
        "curve": [{"date": "20261201", "moodIndex": 9}]
    })));
    let curve = client
        .listen_report
        .get_mood_curve(Some("2026-12"), Some(&credential()))
        .await
        .unwrap();
    assert_eq!(curve.curve[0].mood_index, 9);
    {
        let requests = fixture.requests.lock().unwrap();
        assert_eq!(requests[0].body["req_0"]["module"], LISTEN_AGE_MOOD_SVR);
        assert_eq!(requests[0].body["req_0"]["method"], "GetMoodCurve");
        assert_eq!(
            requests[0].body["req_0"]["param"],
            json!({"month": "202612"})
        );
    }

    let (client, fixture) = mock_client(successful_reply(json!({
        "curve": [{"date": "20261215", "value": 0}]
    })));
    client
        .listen_report
        .get_play_curve(Some("2026-12-01"), Some("2026-12-15"), Some(&credential()))
        .await
        .unwrap();
    let requests = fixture.requests.lock().unwrap();
    assert_eq!(requests[0].body["req_0"]["module"], MUSIC_MOMENT_SVR);
    assert_eq!(requests[0].body["req_0"]["method"], "GetPlayCurve");
    assert_eq!(
        requests[0].body["req_0"]["param"],
        json!({"startDate": "20261201", "endDate": "20261215"})
    );
}

#[tokio::test]
async fn subpage_endpoints_require_login_and_route_to_expected_module() {
    let (client, fixture) = mock_client(successful_reply(json!({})));
    let error = client.listen_report.get_overview(None).await.unwrap_err();
    assert!(matches!(error, QmError::CredentialInvalid(_)));
    assert!(fixture.requests.lock().unwrap().is_empty());

    let (client, fixture) = mock_client(successful_reply(json!({})));
    client
        .listen_report
        .get_overview(Some(&credential()))
        .await
        .unwrap();
    let requests = fixture.requests.lock().unwrap();
    assert_eq!(requests[0].body["req_0"]["module"], LISTEN_REPORT_SVR);
    assert_eq!(requests[0].body["req_0"]["method"], "GetOverview");
    assert_eq!(requests[0].body["req_0"]["param"], json!({}));
}

#[tokio::test]
async fn star_atlas_singer_detail_decodes_related_singers_and_routes() {
    let (client, _fixture) = mock_client(successful_reply(json!({
        "recentLitCnt": 12,
        "totalSingerCnt": 740,
        "statDate": "2026-12-15",
        "uin": "enc-uin**",
        "singersByPlayCnt": [{
            "avatar": "a.jpg",
            "hotTrack": {"cover": "c.jpg", "name": "发如雪", "singerName": "周杰伦", "songId": 718475, "songMid": "0027oMO61wWi55"},
            "playTimes": 54,
            "relatedSingers": [{
                "avatar": "b.jpg",
                "hotTrack": {"cover": "", "name": "", "singerName": "", "songId": 0, "songMid": ""},
                "playTimes": 22,
                "relatedSingers": null,
                "singerId": 4286,
                "singerMid": "001BLpXF2DyJe2",
                "singerName": "林俊杰",
                "songCnt": 13
            }],
            "singerId": 4558,
            "singerMid": "0025NhlN2yWrP4",
            "singerName": "周杰伦",
            "songCnt": 0
        }],
        "singersBySongCnt": []
    })));

    let atlas = client
        .listen_report
        .get_star_atlas(Some(&credential()))
        .await
        .unwrap();
    assert_eq!(atlas.total_singer_cnt, 740);
    assert_eq!(atlas.singers_by_play_cnt[0].singer_name, "周杰伦");
    assert_eq!(
        atlas.singers_by_play_cnt[0].related_singers[0].singer_id,
        4286
    );
    assert_eq!(
        atlas.singers_by_play_cnt[0].related_singers[0]
            .related_singers
            .len(),
        0
    );

    let (client, fixture) = mock_client(successful_reply(json!({
        "avatar": "a.jpg",
        "belovedDesc": "TA的歌本月播放3次",
        "curve": [{"cnt": 20, "month": "2025-12"}],
        "relatedSingers": [],
        "singerName": "HOYO-MiX",
        "tracks": [{"cover": "c.jpg", "name": "DAMIDAMI", "singerName": "HOYO-MiX", "songId": 610083715, "songMid": "004Nn9kj2qndCo"}],
        "tracksDesc": "都在你的常听列表里",
        "uin": "enc-uin**"
    })));
    let detail = client
        .listen_report
        .get_star_atlas_singer_detail(980851, Some(&credential()))
        .await
        .unwrap();
    assert_eq!(detail.singer_name, "HOYO-MiX");
    assert_eq!(detail.curve[0].month, "2025-12");
    assert_eq!(detail.tracks[0].song_id, 610083715);
    let requests = fixture.requests.lock().unwrap();
    assert_eq!(requests[0].body["req_0"]["module"], STAR_ATLAS_SVR);
    assert_eq!(
        requests[0].body["req_0"]["method"],
        "GetStarAtlasSingerDetail"
    );
    assert_eq!(
        requests[0].body["req_0"]["param"],
        json!({"singerId": 980851})
    );
}

#[tokio::test]
async fn mood_and_listen_time_payloads_decode() {
    let (client, _) = mock_client(successful_reply(json!({
        "date": "202612",
        "period": 3,
        "concentration": {
            "concentration": 51,
            "desc": "desc",
            "diff": 7,
            "enable": true,
            "mood": 4,
            "pic": "pic.png",
            "ratios": [{"mood": 1, "ratio": 22}],
            "title": "心情浓度"
        },
        "curve": {"curve": [{"date": "20261201", "moodIndex": 9}], "date": "202612", "period": 3, "title": "心情曲线"},
        "bloomSongs": {
            "desc": "desc",
            "enable": true,
            "songs": [{"isFav": false, "track": {"id": 1, "name": "晴天"}}],
            "title": "情绪疏解"
        },
        "playlist": {
            "desc": "desc",
            "enable": true,
            "playlists": [{"pic1": "a", "pic2": "b", "songIds": [1, 2], "subtitle": "", "title": "充电打气"}],
            "title": "充电打气歌单"
        }
    })));
    let mood = client
        .listen_report
        .get_mood_report(Some(&credential()))
        .await
        .unwrap();
    assert_eq!(mood.concentration.concentration, 51);
    assert_eq!(mood.concentration.ratios[0].ratio, 22);
    assert_eq!(mood.bloom_songs.songs[0].track.name, "晴天");
    assert_eq!(mood.playlist.playlists[0].song_ids, vec![1, 2]);
    assert_eq!(mood.curve.curve[0].mood_index, 9);

    let (client, _) = mock_client(successful_reply(json!({
        "errCode": 0,
        "selectType": 1,
        "durationModule": {
            "scopeType": 1,
            "durationSongList": [{
                "availableCount": 0,
                "hourlyListenTime": [0, 0, 0, 0],
                "listId": 1,
                "listenTime": 0,
                "listenTimeAvailable": false,
                "songs": []
            }]
        },
        "songList": [{"listenCnt": 2, "track": {"id": 97773, "name": "晴天"}}],
        "topModule": {
            "currentListenTime": 2455,
            "dataList": [{"avgDiff": 0.85, "highBpm": 87, "lowBpm": 63, "stabilityLevel": 1, "topListenTime": 1}],
            "diffSeconds": 2455,
            "diffState": 1,
            "highBpm": 139,
            "listenList": [{
                "listenSeconds": 2436,
                "periodDate": "2026-12-09",
                "pointList": [{
                    "listId": 2,
                    "listenTime": 2436,
                    "songs": [{"listenSeconds": 296, "track": {"id": 1, "name": "晴天"}}]
                }]
            }],
            "lowBpm": 63,
            "reportDate": "20261215",
            "stabilityLevel": 2,
            "topListenTime": 6
        }
    })));
    let time = client
        .listen_report
        .get_listen_time(None, Some(&credential()))
        .await
        .unwrap();
    assert_eq!(time.top_module.current_listen_time, 2455);
    assert_eq!(
        time.top_module.listen_list[0].point_list[0].songs[0]
            .track
            .id,
        1
    );
    assert_eq!(time.song_list[0].listen_cnt, 2);

    let (client, _) = mock_client(successful_reply(json!({
        "devices": [{"deviceType": 1, "includeType": 1, "name": "手机端"}],
        "errCode": 0
    })));
    let devices = client
        .listen_report
        .get_included_devices(Some(&credential()))
        .await
        .unwrap();
    assert_eq!(devices.devices[0].name, "手机端");
}
