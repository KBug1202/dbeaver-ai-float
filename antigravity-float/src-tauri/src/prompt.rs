use crate::state::Turn;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    Sql,
    Question,
}

#[derive(Debug, Clone)]
pub struct PromptMode {
    pub kind: PromptKind,
    pub body: String,
}

impl PromptMode {
    pub fn detect(raw_input: &str) -> Self {
        static RE: OnceLock<Regex> = OnceLock::new();
        let re = RE.get_or_init(|| {
            Regex::new(r"(?is)^\s*/question(?:\s*[:\-]\s*|\s+)(.+)$").expect("valid regex")
        });
        let trimmed = raw_input.trim();
        if let Some(caps) = re.captures(trimmed) {
            if let Some(m) = caps.get(1) {
                return Self {
                    kind: PromptKind::Question,
                    body: m.as_str().trim().to_string(),
                };
            }
        }
        Self {
            kind: PromptKind::Sql,
            body: trimmed.to_string(),
        }
    }

    pub fn is_question(&self) -> bool {
        self.kind == PromptKind::Question
    }
}

pub fn build_prompt(
    mode: &PromptMode,
    dialect_name: &str,
    schema_text: &str,
    include_schema: bool,
    selected_sql: &str,
    fallback_turns: Option<&[Turn]>,
) -> String {
    let dialect = if dialect_name.trim().is_empty() {
        "MySQL"
    } else {
        dialect_name.trim()
    };

    let mut out = String::new();
    if mode.is_question() {
        out.push_str("SYSTEM INSTRUCTIONS:\n");
        out.push_str(&format!("- You are a concise database assistant for {dialect}.\n"));
        out.push_str("- Do NOT call any tools, do NOT inspect files, and do NOT run shell commands. Answer directly in plain text only.\n");
        out.push_str("- Answer the user's question directly and concisely in the same language as the question.\n");
        out.push_str("- No greetings, no fluff, no markdown fences, plain short lines suitable for reading inside a SQL file.\n");
        out.push_str("- Use only the provided schema and conversation context.\n\n");
    } else {
        out.push_str("SYSTEM INSTRUCTIONS:\n");
        out.push_str(&format!("- You are an expert {dialect} SQL generator.\n"));
        out.push_str("- Do NOT call any tools, do NOT inspect files, and do NOT run shell commands. Answer directly in plain text only.\n");
        out.push_str(&format!("- Output ONLY raw executable {dialect} SQL statement(s).\n"));
        out.push_str("- STRICT RULES: ZERO explanations, ZERO greetings, ZERO markdown code fences (```), ZERO SQL comments, ZERO filler text.\n");
        out.push_str("- Use ONLY real table and column names from the provided schema and prior conversation context.\n");
        out.push_str("- If selected SQL from the editor is provided, modify/fix/optimize it according to the request.\n\n");
    }

    if include_schema && !schema_text.trim().is_empty() {
        let trimmed = schema_text.trim();
        let safe_schema: String = if trimmed.chars().count() > 12000 {
            let mut s: String = trimmed.chars().take(12000).collect();
            s.push_str("\n-- (Schema truncated; use table selector for specific tables)");
            s
        } else {
            trimmed.to_string()
        };
        out.push_str(&format!("DATABASE SCHEMA ({dialect}):\n{safe_schema}\n\n"));
    }

    if let Some(turns) = fallback_turns {
        if !turns.is_empty() {
            out.push_str("RECENT CONVERSATION HISTORY:\n");
            for turn in turns {
                out.push_str(&format!("User: {}\nAssistant: {}\n", turn.prompt, turn.response));
            }
            out.push('\n');
        }
    }

    if !selected_sql.trim().is_empty() {
        out.push_str(&format!("SELECTED SQL IN EDITOR:\n{}\n\n", selected_sql.trim()));
    }

    if mode.is_question() {
        out.push_str(&format!("USER QUESTION:\n{}\n", mode.body));
    } else {
        out.push_str(&format!("USER REQUEST:\n{}\n", mode.body));
    }

    out
}

pub fn build_screenshot_sql_prompt(
    mode: &PromptMode,
    dialect_name: &str,
    schema_text: &str,
    include_schema: bool,
    selected_sql: &str,
    fallback_turns: Option<&[Turn]>,
    image_path: &str,
) -> String {
    let dialect = if dialect_name.trim().is_empty() {
        "MySQL"
    } else {
        dialect_name.trim()
    };

    let mut out = String::new();
    out.push_str("SYSTEM INSTRUCTIONS:\n");
    out.push_str(&format!(
        "- FIRST call read_file on the attached screenshot at exact path: {image_path}\n"
    ));
    out.push_str("- Do NOT call any other tools, do NOT inspect any other files, and do NOT run shell commands. After reading the screenshot, answer directly in plain text only.\n");
    if mode.is_question() {
        out.push_str(&format!("- You are a concise database assistant for {dialect}.\n"));
        out.push_str("- Answer directly and concisely in the same language as the request/screenshot (default Vietnamese if ambiguous).\n");
        out.push_str("- No greetings, no fluff, no markdown fences, plain short lines suitable for reading inside a SQL file.\n\n");
    } else {
        out.push_str(&format!("- You are an expert {dialect} SQL generator.\n"));
        out.push_str(&format!("- Output ONLY raw executable {dialect} SQL statement(s).\n"));
        out.push_str("- STRICT RULES: ZERO explanations, ZERO greetings, ZERO markdown code fences (```), ZERO SQL comments, ZERO filler text.\n");
        out.push_str("- Use ONLY real table and column names from the provided schema, screenshot, and prior conversation context.\n\n");
    }

    if include_schema && !schema_text.trim().is_empty() {
        let trimmed = schema_text.trim();
        let safe_schema: String = if trimmed.chars().count() > 12000 {
            let mut s: String = trimmed.chars().take(12000).collect();
            s.push_str("\n-- (Schema truncated; use table selector for specific tables)");
            s
        } else {
            trimmed.to_string()
        };
        out.push_str(&format!("DATABASE SCHEMA ({dialect}):\n{safe_schema}\n\n"));
    }

    if let Some(turns) = fallback_turns {
        if !turns.is_empty() {
            out.push_str("RECENT CONVERSATION HISTORY:\n");
            for turn in turns {
                out.push_str(&format!("User: {}\nAssistant: {}\n", turn.prompt, turn.response));
            }
            out.push('\n');
        }
    }

    if !selected_sql.trim().is_empty() {
        out.push_str(&format!("SELECTED SQL IN EDITOR:\n{}\n\n", selected_sql.trim()));
    }

    let body = if mode.body.trim().is_empty() {
        "Đọc ảnh chụp màn hình đính kèm và viết câu lệnh SQL chính xác nhất giải quyết yêu cầu/vấn đề trong ảnh dựa trên schema database đã cho."
    } else {
        mode.body.trim()
    };

    if mode.is_question() {
        out.push_str(&format!("USER QUESTION:\n{body}\n"));
    } else {
        out.push_str(&format!("USER REQUEST:\n{body}\n"));
    }

    out
}

pub fn build_screenshot_inline_prompt(
    user_prompt: &str,
    fallback_turns: Option<&[Turn]>,
    image_path: &str,
) -> String {
    let mut out = String::new();
    out.push_str("SYSTEM INSTRUCTIONS:\n");
    out.push_str(&format!(
        "- FIRST call read_file on the attached screenshot at exact path: {image_path}\n"
    ));
    out.push_str("- Do NOT call any other tools, do NOT inspect any other files, and do NOT run shell commands. After reading the screenshot, answer directly in plain text only.\n");
    out.push_str("- Answer concisely, directly, and accurately in the same language as the user's request or screenshot (default Vietnamese if ambiguous).\n");
    out.push_str("- No greetings, no fluff, keep lines compact and scannable for a small floating overlay.\n\n");

    if let Some(turns) = fallback_turns {
        if !turns.is_empty() {
            out.push_str("RECENT CONVERSATION HISTORY:\n");
            for turn in turns {
                out.push_str(&format!("User: {}\nAssistant: {}\n", turn.prompt, turn.response));
            }
            out.push('\n');
        }
    }

    let body = if user_prompt.trim().is_empty() {
        "Phân tích ảnh chụp màn hình đính kèm và trả lời/giải quyết trực tiếp, ngắn gọn, đúng trọng tâm nội dung hoặc câu hỏi trong ảnh."
    } else {
        user_prompt.trim()
    };
    out.push_str(&format!("USER REQUEST:\n{body}\n"));
    out
}

pub fn build_inline_text_prompt(user_prompt: &str, fallback_turns: Option<&[Turn]>) -> String {
    let mut out = String::new();
    out.push_str("SYSTEM INSTRUCTIONS:\n");
    out.push_str("- You are a concise, accurate assistant inside a compact floating overlay.\n");
    out.push_str("- Do NOT call any tools, do NOT inspect files, and do NOT run shell commands. Answer directly in plain text only.\n");
    out.push_str("- Answer directly and concisely in the same language as the user's request.\n");
    out.push_str("- No greetings, no fluff, keep lines compact and scannable.\n\n");

    if let Some(turns) = fallback_turns {
        if !turns.is_empty() {
            out.push_str("RECENT CONVERSATION HISTORY:\n");
            for turn in turns {
                out.push_str(&format!("User: {}\nAssistant: {}\n", turn.prompt, turn.response));
            }
            out.push('\n');
        }
    }

    out.push_str(&format!("USER REQUEST:\n{}\n", user_prompt.trim()));
    out
}

pub fn clean_sql(raw: &str) -> String {
    static FENCE_RE: OnceLock<Regex> = OnceLock::new();
    let re = FENCE_RE.get_or_init(|| {
        Regex::new(r"(?s)```(?:[a-zA-Z0-9_+-]*)\s*\r?\n(.*?)\r?\n?```").expect("valid regex")
    });

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let blocks: Vec<String> = re
        .captures_iter(trimmed)
        .filter_map(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
        .filter(|b| !b.is_empty())
        .collect();

    if !blocks.is_empty() {
        return normalize_newlines(&blocks.join("\n\n")).trim().to_string();
    }

    let stripped = if trimmed.starts_with("```") && trimmed.ends_with("```") && trimmed.len() > 6 {
        trimmed[3..trimmed.len() - 3].trim()
    } else {
        trimmed
    };
    normalize_newlines(stripped).trim().to_string()
}

pub fn format_question_comments(raw: &str) -> String {
    static FENCE_LINE: OnceLock<Regex> = OnceLock::new();
    let fence_re = FENCE_LINE.get_or_init(|| Regex::new(r"(?m)^```[a-zA-Z0-9_+-]*\s*$").unwrap());

    let text = normalize_newlines(raw);
    let text = fence_re.replace_all(&text, "");
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            if l.starts_with("--") {
                l.to_string()
            } else {
                format!("-- {l}")
            }
        })
        .collect();

    if lines.is_empty() {
        "-- (Không có phản hồi)".to_string()
    } else {
        lines.join("\n")
    }
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sql_and_question_modes() {
        let m1 = PromptMode::detect("lấy top 10 đơn hàng");
        assert_eq!(m1.kind, PromptKind::Sql);
        assert_eq!(m1.body, "lấy top 10 đơn hàng");

        let m2 = PromptMode::detect("/question tại sao query chậm?");
        assert_eq!(m2.kind, PromptKind::Question);
        assert_eq!(m2.body, "tại sao query chậm?");

        let m3 = PromptMode::detect("/QUESTION: giải thích LEFT JOIN");
        assert_eq!(m3.kind, PromptKind::Question);
        assert_eq!(m3.body, "giải thích LEFT JOIN");
    }

    #[test]
    fn cleans_sql_and_formats_comments() {
        assert_eq!(
            clean_sql("```sql\nSELECT * FROM users;\n```"),
            "SELECT * FROM users;"
        );
        assert_eq!(
            format_question_comments("Thiếu index.\nNên thêm index (user_id)."),
            "-- Thiếu index.\n-- Nên thêm index (user_id)."
        );
    }

    #[test]
    fn builds_screenshot_and_inline_prompts() {
        let mode = PromptMode::detect("");
        let sql_p = build_screenshot_sql_prompt(
            &mode,
            "MySQL",
            "CREATE TABLE users(id INT);",
            true,
            "",
            None,
            "screenshots/shot.png",
        );
        assert!(sql_p.contains(
            "FIRST call read_file on the attached screenshot at exact path: screenshots/shot.png"
        ));
        assert!(sql_p.contains("DATABASE SCHEMA (MySQL):"));

        let inline_p = build_screenshot_inline_prompt("", None, "screenshots/shot.png");
        assert!(inline_p.contains(
            "FIRST call read_file on the attached screenshot at exact path: screenshots/shot.png"
        ));
        assert!(inline_p.contains("Phân tích ảnh chụp màn hình đính kèm"));

        let text_p = build_inline_text_prompt("2+2=?", None);
        assert!(text_p.contains("Do NOT call any tools"));
        assert!(text_p.contains("2+2=?"));
    }
}
