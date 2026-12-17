//! Only user-submitted, single application names can take the local route.
//! No model, script, URL, file path or arbitrary command reaches Launch Services.
use crate::{platform::run, valid};
use serde_json::json;
use std::time::Duration;
pub fn application(text: &str) -> Option<String> {
    let s = text.trim().trim_end_matches(['。', '！', '!', '.']).trim();
    let s = ["请帮我", "帮我", "请"]
        .iter()
        .find_map(|p| s.strip_prefix(p))
        .unwrap_or(s)
        .trim();
    let name = ["打开", "启动", "切换到", "开一下", "open ", "launch "]
        .iter()
        .find_map(|p| s.strip_prefix(p))?
        .trim();
    let name = name.strip_prefix("一下").unwrap_or(name).trim();
    if name.is_empty()
        || name.chars().count() > 60
        || !name.chars().all(|c| {
            c.is_alphanumeric()
                || matches!(c, ' ' | '-' | '+' | '·' | '_' | '（' | '）' | '(' | ')')
        })
    {
        return None;
    }
    Some(name.to_owned())
}
pub async fn launch(id: u64, name: String) -> Result<String, String> {
    valid(id)?;
    let result = run(json!({"op":"launch","name":name,"epoch":id})).await?;
    let display = result["name"].as_str().unwrap_or(&name);
    for _ in 0..48 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        valid(id)?;
        let status = run(json!({"op":"launched","bundle":result["bundle"],"epoch":id})).await?;
        if status["front"] == true && status["visible"] == true {
            return Ok(format!("已打开{display}，窗口已在前台。"));
        }
    }
    Err(format!("已请求打开{display}，但未确认前台窗口。"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_chinese() {
        for t in [
            "打开QQ音乐。",
            " 请帮我打开 QQ音乐！",
            "启动QQ音乐",
            "切换到QQ音乐",
        ] {
            assert_eq!(application(t).as_deref(), Some("QQ音乐"))
        }
    }
    #[test]
    fn only_names() {
        for t in [
            "打开 /etc/hosts",
            "打开",
            "打开https://example.com",
            "打开QQ音乐，然后播放",
            "打开QQ音乐;echo 1",
            "下载QQ音乐",
            "打开QQ音乐\n退出",
            "KiteDive",
        ] {
            assert!(application(t).is_none())
        }
    }
}
