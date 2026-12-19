//! A local playback request is scoped to QQ Music, not a general keyboard macro.
use crate::{launcher, platform::run, update, valid};
use serde_json::{json, Value};
use tokio::time::{sleep, Duration};

fn request_body(text: &str) -> Option<&str> {
    let stripped = text.trim().trim_end_matches(['。', '！', '!', '.']).trim();
    let prefix = ["请帮我", "帮我", "请"]
        .iter()
        .find_map(|s| stripped.strip_prefix(s))
        .unwrap_or(stripped)
        .trim();
    // Restrict filler handling to the gap between a launch verb and the app.
    // Titles such as 我的祖国 and Q Q must survive transcription unchanged.
    let app = ["打开", "启动", "切换到", "开一下"]
        .iter()
        .find_map(|s| prefix.strip_prefix(s))
        .map(|rest| {
            let rest = rest.trim_start();
            ["我的", "我", "一下"]
                .iter()
                .find_map(|s| rest.strip_prefix(s))
                .unwrap_or(rest)
                .trim_start()
        })
        .unwrap_or(prefix);
    let q = |c: char| matches!(c, 'q' | 'Q' | 'Ｑ' | 'ｑ');
    let service = app
        .strip_prefix(q)?
        .trim_start()
        .strip_prefix(q)?
        .trim_start();
    let tail = service
        .strip_prefix("音乐")
        .or_else(|| {
            service
                .get(..5)
                .filter(|s| s.eq_ignore_ascii_case("music"))
                .map(|_| &service[5..])
        })?
        .trim_start_matches(['，', ',', '、', '。', ' ']);
    let verb = ["然后", "并", "帮我"]
        .iter()
        .find_map(|s| tail.strip_prefix(s))
        .unwrap_or(tail)
        .trim();
    ["播放", "放一首", "听"]
        .iter()
        .find_map(|s| verb.strip_prefix(s))
        .map(str::trim)
}

pub fn is_request(text: &str) -> bool {
    request_body(text).is_some()
}

pub struct Request {
    pub title: String,
    pub artist: Option<String>,
}

pub fn parse(text: &str) -> Option<Request> {
    let raw = request_body(text)?;
    if let Some(req) = parse_song_target(raw) {
        return Some(req);
    }
    parse_single_replacement(raw)
}

fn parse_song_target(raw: &str) -> Option<Request> {
    let raw = raw.trim();
    let (artist, raw) = if let Some((name, title)) = raw
        .split_once("的《")
        .filter(|_| raw.ends_with('》') && !raw.starts_with('《'))
    {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 40
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " -·&".contains(c))
            || correction(name)
        {
            return None;
        }
        (Some(name.to_owned()), title.strip_suffix('》')?)
    } else {
        (None, raw)
    };
    let quoted = [('《', '》'), ('“', '”'), ('「', '」')]
        .into_iter()
        .find_map(|(a, b)| raw.strip_prefix(a)?.strip_suffix(b));
    if artist.is_none() && quoted.is_none() && correction(raw) {
        return None;
    }
    let title = quoted.unwrap_or(raw).trim();
    if title.is_empty()
        || title.chars().count() > 45
        || !title
            .chars()
            .all(|c| c.is_alphanumeric() || " -·'&()（）".contains(c))
    {
        return None;
    }
    Some(Request {
        title: title.to_owned(),
        artist,
    })
}

fn parse_single_replacement(raw: &str) -> Option<Request> {
    let mut parts = raw.split(['，', ',', '。', '；', ';']);
    let first = parts.next()?.trim();
    let second = parts.next()?.trim();
    if parts.next().is_some() || first.is_empty() || second.is_empty() {
        return None;
    }
    // Segment 1 must be a valid song title/request.
    parse_song_target(first)?;
    // Segment 2 must start with a single positive replacement marker.
    let after_marker = ["改成", "换成", "改为", "换为", "改播"]
        .iter()
        .find_map(|m| second.strip_prefix(m))?
        .trim_start();
    // Optionally followed by a playback verb.
    let target = ["播放", "放一首", "听"]
        .iter()
        .find_map(|v| after_marker.strip_prefix(v))
        .map(str::trim_start)
        .unwrap_or(after_marker);
    if target.is_empty() {
        return None;
    }
    parse_song_target(target)
}

fn correction(raw: &str) -> bool {
    let compact: String = raw.split_whitespace().collect();
    [
        "改成",
        "换成",
        "改为",
        "换为",
        "不对",
        "还是播放",
        "不要播放",
        "取消播放",
        "重新播放",
        "然后播放",
        "先别",
        "算了",
        "我是说",
        "改播",
        "不要改",
        "不用改",
        "别改",
        "别换",
    ]
    .iter()
    .any(|v| compact.contains(v))
}

#[cfg(test)]
pub fn song(text: &str) -> Option<String> {
    parse(text).map(|r| r.title)
}

// Only rank exact matches from the current frame. Reverse iteration makes
// max_by_key keep QQ's first result for equal scores.
fn choose(rows: &[Value], featured: &str, preferred: Option<&str>) -> Option<Value> {
    rows.iter().rev().max_by_key(|row| {
        let artist = row["artist"].as_str().unwrap_or("");
        (!artist.is_empty() && Some(artist) == preferred,
         row["original"] == true,
         !artist.is_empty() && artist == featured)
    }).cloned()
}

pub async fn play(id: u64, request: &Request, rank: bool) -> Result<String, String> {
    let title = &request.title;
    let mut artist_filter = request.artist.clone();
    launcher::launch(id, "QQ音乐".into()).await?;
    valid(id)?;
    update(id, "music", "正在核对 QQ 音乐播放栏");
    let mut status =
        run(json!({"op":"musicStatus","artist":artist_filter,"epoch":id,"title":title})).await?;
    for _ in 0..12 {
        if status["ready"] != false {
            break;
        }
        sleep(Duration::from_millis(250)).await;
        valid(id)?;
        status =
            run(json!({"op":"musicStatus","artist":artist_filter,"epoch":id,"title":title,"target":status["target"]}))
                .await?;
    }
    if status["ready"] == false {
        return Err(format!(
            "未读取到 QQ 音乐播放栏或搜索框（{} 个控件，{} 个按钮）。",
            status["nodes"], status["buttons"]
        ));
    }
    let target = &status["target"];
    if !status["match"].is_boolean()
        || (status["match"] == true
            && (!status["playing"].is_boolean()
                || !status["paused"].is_boolean()
                || status["playing"] == status["paused"]))
    {
        return Err("已找到目标曲目，但无法确定播放状态。".into());
    }
    if status["match"] == true {
        if status["paused"] == true {
            update(id, "music", "正在继续播放");
            run(json!({"op":"musicResume","artist":artist_filter,"target":target,"epoch":id,"title":title})).await?;
        }
    } else {
        update(id, "music", &format!("正在搜索《{title}》"));
        let search =
            run(json!({"op":"musicSearch","target":target,"epoch":id,"title":title})).await?;
        sleep(Duration::from_millis(500)).await;
        valid(id)?;
        run(json!({"op":"musicQuery","target":target,"epoch":id,"title":title,"menu":search["menu"]==true,"clicked":search["clicked"]==true})).await?;
        valid(id)?;
        run(json!({"op":"musicType","target":target,"epoch":id,"title":title,"clicked":search["clicked"]==true})).await?;
        // Allow QQ's asynchronous autocomplete to arrive before submitting.
        sleep(Duration::from_millis(950)).await;
        valid(id)?;
        run(json!({"op":"musicSubmit","target":target,"epoch":id,"title":title})).await?;
        sleep(Duration::from_millis(600)).await;
        valid(id)?;
        run(json!({"op":"musicDismissSuggestions","target":target,"epoch":id})).await?;
        update(id, "music", "正在核对搜索结果");
        let mut selected = false;
        let mut relocated = false;
        let mut retried_ocr = false;
        let mut consult = rank && artist_filter.is_none();
        let mut preferred = None;
        for attempt in 0..6 {
            sleep(Duration::from_millis(if relocated { 450 } else { 700 })).await;
            valid(id)?;
            let mut found =
                run(json!({"op":"musicLocate","artist":artist_filter,"target":target,"epoch":id,"title":title})).await?;
            valid(id)?;
            if found["stale"] == true {
                continue;
            }
            if let Some(rows) = found["candidates"].as_array() {
                if consult && attempt < 5 {
                    consult = false;
                    let mut artists = Vec::new();
                    for row in rows.iter().take(8) {
                        if let Some(name) = row["artist"].as_str() {
                            if !name.is_empty() && name.chars().count() <= 40
                                && name.chars().all(|c| c.is_alphanumeric() || "-·&".contains(c))
                                && !artists.iter().any(|s| s == name) {
                                artists.push(name.to_owned());
                            }
                        }
                    }
                    if artists.len() >= 2 {
                        update(id, "music", "正在判断原唱");
                        preferred = tokio::time::timeout(Duration::from_secs(3),
                            crate::original_artist(id, title, &artists)).await.ok().flatten();
                        valid(id)?;
                        // Never click pre-inference coordinates, even on timeout.
                        continue;
                    }
                }
                found = choose(rows, found["featured"].as_str().unwrap_or(""), preferred.as_deref())
                    .unwrap_or(Value::Null);
            }
            if let Some(reason) = found["ocrError"].as_str() {
                if retried_ocr || attempt == 5 {
                    return Err(format!("本机无法读取搜索结果（{reason}）。"));
                }
                retried_ocr = true;
                update(id, "music", "正在重新识别搜索结果");
                continue;
            }
            if found["found"] == true {
                if artist_filter.is_none() {
                    artist_filter = found["artist"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
                update(id, "music", &format!("正在播放《{title}》"));
                valid(id)?;
                let result =
                    run(json!({"op":"musicSelect","target":target,"epoch":id,"point":found}))
                        .await?;
                if result["wait"] == true {
                    if relocated {
                        return Err("结果仍被遮挡，未点击。".into());
                    }
                    relocated = true;
                    continue;
                }
                // Yield to AppKit so takeover events between presses are delivered.
                sleep(Duration::from_millis(40)).await;
                valid(id)?;
                let receipt = run(json!({"op":"musicConfirmClick","target":target,"epoch":id,"point":found}))
                    .await?;
                valid(id)?;
                if let Some(ms) = receipt["gapMs"].as_u64() {
                    update(id, "music", &format!("正在复核播放栏（双击间隔 {ms}ms）"));
                }
                selected = true;
                break;
            }
            if relocated {
                break;
            }
        }
        if !selected {
            return Err("没有在搜索结果里确认同名歌曲，已停止。".into());
        }
    }
    for _ in 0..18 {
        sleep(Duration::from_millis(380)).await;
        valid(id)?;
        let check =
            run(json!({"op":"musicStatus","artist":artist_filter,"target":target,"epoch":id,"title":title})).await?;
        if check["match"] == true && check["playing"] == true && check["paused"] == false {
            let artist = check["artist"]
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or("未能核实歌手。")?;
            // Never repeat an action just because the player is still buffering.
            // A cold launch may restore the requested song in paused state.
            // Only a fresh clock reading proves that playback advanced.
            let mut first = None;
            let mut progress = String::new();
            if check["screen"] == false {
                return Err("播放栏显示正在播放，但没有屏幕录制权限，未确认播放进度。".into());
            }
            update(id, "music", "正在核对播放进度");
            for _ in 0..4 {
                valid(id)?;
                let clock = run(json!({"op":"musicClock","target":target,"epoch":id}))
                    .await
                    .map_err(|e| format!("看到播放状态，但未确认播放进度：{e}"))?;
                if let Some(now) = clock["elapsed"].as_u64() {
                    let start = *first.get_or_insert(now);
                    if now > start && now - start <= 20 {
                        progress = format!(" · {start}→{now} 秒");
                        break;
                    }
                }
                sleep(Duration::from_millis(1050)).await;
            }
            valid(id)?;
            let after =
                    run(json!({"op":"musicStatus","artist":artist_filter,"target":target,"epoch":id,"title":title}))
                        .await?;
            if after["match"] != true
                || after["playing"] != true
                || after["paused"] != false
                || after["artist"] != artist
            {
                return Err("复核时曲目、歌手或播放状态发生变化。".into());
            }
            if progress.is_empty() {
                return Err("已选中歌曲，但未确认播放进度推进。".into());
            }
            return Ok(format!("正在播放《{title}》 {artist}{progress}"));
        }
    }
    Err("未确认匹配的曲目正在播放，请查看 QQ 音乐。".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_fillers_are_scoped_to_the_application() {
        for (speech, title) in [
            ("打开我 q q 音乐播放我的祖国", "我的祖国"),
            ("打开我的 Q  q 音乐，播放光辉岁月。", "光辉岁月"),
            ("打开 ＱＱ 音乐播放 Q Q", "Q Q"),
            ("打开一下 Qq Music 播放我的歌", "我的歌"),
        ] {
            assert_eq!(song(speech).as_deref(), Some(title));
        }
        for speech in [
            "我QQ音乐播放我的祖国",
            "打开我不想QQ音乐播放我的祖国",
            "打开我音乐播放我的祖国",
            "打开我 q q 音乐播放我的祖国，然后下载",
        ] {
            assert!(song(speech).is_none());
        }
    }
    #[test]
    fn explicit_artist() {
        let r = parse("打开QQ音乐，播放BEYOND的《光辉岁月》").unwrap();
        assert_eq!(r.artist.as_deref(), Some("BEYOND"));
        assert_eq!(r.title, "光辉岁月");
        assert!(is_request("打开qq 音乐播放光辉岁月改成海阔天空"));
        assert!(parse("打开qq 音乐播放光辉岁月改成海阔天空").is_none());
    }
    #[test]
    fn music_requests() {
        for s in [
            "打开QQ音乐，播放光辉岁月",
            "打开 Q Q 音乐，播放光辉岁月。",
            "打开 q q 音乐播放光辉岁月",
            "打开 QQ 音乐，播放《光辉岁月》。",
            "请帮我启动QQ音乐然后播放光辉岁月",
            "QQ音乐播放光辉岁月",
        ] {
            assert_eq!(song(s).as_deref(), Some("光辉岁月"))
        }
        assert_eq!(song("打开QQ音乐，播放七里香").as_deref(), Some("七里香"));
        for s in [
            "打开QQ音乐",
            "打开音乐，播放光辉岁月",
            "打开QQ音乐，播放",
            "打开QQ音乐，播放歌; rm",
            "打开QQ音乐，播放歌，然后下载",
        ] {
            assert!(song(s).is_none())
        }
    }
    #[test]
    fn punctuated_single_replacement_and_d0_guard() {
        // Positive punctuated single-replacement cases
        for (speech, expected_title, expected_artist) in [
            ("打开 QQ 音乐播放光辉岁月，改成海阔天空", "海阔天空", None),
            ("QQ 音乐播放光辉岁月，换成海阔天空", "海阔天空", None),
            ("打开QQ音乐，播放光辉岁月，改为播放海阔天空", "海阔天空", None),
            ("打开QQ音乐播放光辉岁月,换为放一首海阔天空", "海阔天空", None),
            ("QQ音乐播放光辉岁月；改播海阔天空。", "海阔天空", None),
            ("QQ音乐播放光辉岁月。改成听海阔天空！", "海阔天空", None),
            ("打开QQ音乐，播放光辉岁月，改成《我的祖国》", "我的祖国", None),
            ("打开QQ音乐，播放我的祖国，换成我的歌", "我的歌", None),
            (
                "打开QQ音乐，播放光辉岁月，改成BEYOND的《海阔天空》",
                "海阔天空",
                Some("BEYOND"),
            ),
            (
                "打开QQ音乐，播放BEYOND的《光辉岁月》，换成海阔天空",
                "海阔天空",
                None,
            ),
        ] {
            let req = parse(speech).unwrap_or_else(|| panic!("expected Some for: {speech}"));
            assert_eq!(req.title, expected_title, "title mismatch for: {speech}");
            assert_eq!(
                req.artist.as_deref(),
                expected_artist,
                "artist mismatch for: {speech}"
            );
        }

        // Titles with《我的祖国》and stop-words remain intact
        assert_eq!(
            song("打开QQ音乐，播放《我的祖国》").as_deref(),
            Some("我的祖国")
        );
        assert_eq!(
            song("打开我 q q 音乐播放我的祖国").as_deref(),
            Some("我的祖国")
        );

        // D0 unpunctuated correction MUST still return None (draft)
        for speech in [
            "打开 qq 音乐播放光辉岁月改成海阔天空",
            "打开QQ音乐播放光辉岁月改成海阔天空",
            "QQ音乐播放光辉岁月换成海阔天空",
            "打开QQ音乐播放光辉岁月改为播放海阔天空",
            // Half-sentence
            "打开QQ音乐，播放光辉岁月，改成",
            "QQ音乐播放光辉岁月，改为播放",
            "QQ音乐播放光辉岁月，换成 ",
            // Multiple revisions
            "打开QQ音乐，播放光辉岁月，改成海阔天空，再改成真的爱你",
            "打开QQ音乐，播放光辉岁月，改成海阔天空改成真的爱你",
            "打开QQ音乐，播放光辉岁月，改成换成海阔天空",
            // Negations
            "打开QQ音乐，播放光辉岁月，不要改成海阔天空",
            "打开QQ音乐，播放光辉岁月，别换成海阔天空",
            "打开QQ音乐，播放光辉岁月，不用改",
            "打开QQ音乐，播放光辉岁月，算了",
            "打开QQ音乐，播放光辉岁月，改成不要播放海阔天空",
            "打开QQ音乐，播放光辉岁月，改成算了",
            "打开QQ音乐，播放光辉岁月，改成不用改",
            // Invalid chars / overly long / missing context
            "播放光辉岁月，改成海阔天空",
            "打开QQ音乐，播放光辉岁月，改成海阔天空; rm",
            "打开QQ音乐，播放光辉岁月，改成海阔天空@bad",
            "打开QQ音乐，播放光辉岁月，改成一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六",
            // Invalid segment 1
            "打开QQ音乐，播放，改成海阔天空",
            "打开QQ音乐，播放光辉岁月改成真的爱你，改成海阔天空",
        ] {
            assert!(
                parse(speech).is_none(),
                "expected None (draft) for: {speech}"
            );
        }
    }
}
