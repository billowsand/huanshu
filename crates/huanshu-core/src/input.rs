use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadingLevel {
    H2,
    H3,
}

/// Count heading occurrences and recommend the level with the most headings.
/// Falls back to H3 when tied or when neither level has headings.
pub fn detect_granularity(raw: &str) -> HeadingLevel {
    let h2 = raw.lines().filter(|l| l.starts_with("## ")).count();
    let h3 = raw.lines().filter(|l| l.starts_with("### ")).count();
    if h2 > h3 {
        HeadingLevel::H2
    } else {
        HeadingLevel::H3
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDocument {
    pub title: String,
    pub intro: Vec<String>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub title: String,
    pub paragraphs: Vec<String>,
    pub subsections: Vec<Subsection>,
    /// chart 围栏块（H2 直属、未进入任何 H3 之前出现的）
    #[serde(default)]
    pub charts: Vec<crate::types::ChartSpec>,
    /// GFM 管道表（H2 直属、未进入任何 H3 之前出现的）
    #[serde(default)]
    pub tables: Vec<crate::types::TableSpec>,
    /// 引文块（H2 直属、未进入任何 H3 之前出现的）
    #[serde(default)]
    pub quotes: Vec<crate::types::QuoteSpec>,
    /// 本节引用的配图（`![说明](media:12)`，按出现顺序）。
    #[serde(default)]
    pub images: Vec<crate::types::PageImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subsection {
    pub title: String,
    pub paragraphs: Vec<String>,
    #[serde(default)]
    pub charts: Vec<crate::types::ChartSpec>,
    #[serde(default)]
    pub tables: Vec<crate::types::TableSpec>,
    #[serde(default)]
    pub quotes: Vec<crate::types::QuoteSpec>,
    #[serde(default)]
    pub images: Vec<crate::types::PageImage>,
}

/// A table being read: the header and alignment are known, data rows follow.
struct TableCapture {
    columns: Vec<String>,
    align: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// A Markdown blockquote being read. `raw` keeps the original lines (including the
/// `>` prefix) so a blockquote that turns out to be a note, not a quotation, can go
/// back into the body exactly as before.
struct QuoteCapture {
    raw: Vec<String>,
    text: Vec<String>,
}

pub fn parse_markdown(raw: &str) -> Result<ParsedDocument> {
    let mut title = None::<String>;
    let mut intro = Vec::new();
    let mut sections = Vec::new();
    let mut current_section = None::<Section>;
    let mut current_subsection = None::<Subsection>;
    let mut paragraph_buf = Vec::<String>::new();
    // ```chart 围栏块捕获缓冲（None = 不在块内）
    let mut chart_fence = None::<Vec<String>>;
    // 正在读取的 GFM 管道表（表头与分隔行已解析，等待数据行）。
    let mut table_capture = None::<TableCapture>;
    // 正在读取的 Markdown 引用块（连续 `>` 行）；块结束时判定是引文还是普通提示。
    let mut quote_capture = None::<QuoteCapture>;
    // 上一行是图片、正等着紧随的斜体图注（`*…*`）。
    let mut awaiting_image_caption = false;
    // $$ 块级公式状态：公式块可能跨空行，期间空行不 flush、标题 / --- 不生效
    let mut in_display_math = false;

    let flush_paragraphs = |buf: &mut Vec<String>,
                            section: &mut Option<Section>,
                            subsection: &mut Option<Subsection>,
                            intro: &mut Vec<String>| {
        if buf.is_empty() {
            return;
        }
        let chunk = buf.join("\n").trim().to_string();
        buf.clear();
        if chunk.is_empty() {
            return;
        }
        if let Some(sub) = subsection.as_mut() {
            sub.paragraphs.push(chunk);
        } else if let Some(sec) = section.as_mut() {
            sec.paragraphs.push(chunk);
        } else {
            intro.push(chunk);
        }
    };

    let flush_subsection = |section: &mut Option<Section>, subsection: &mut Option<Subsection>| {
        if let Some(sub) = subsection.take() {
            if let Some(sec) = section.as_mut() {
                sec.subsections.push(sub);
            }
        }
    };

    let flush_section = |sections: &mut Vec<Section>, section: &mut Option<Section>| {
        if let Some(sec) = section.take() {
            sections.push(sec);
        }
    };

    for raw_line in raw.lines() {
        let line = raw_line.trim();

        // 图片行：`![说明](media:12)`。图本身不进正文（否则 LLM 会把 Markdown 语法当内容），
        // 图注取 alt，或紧随其后的单层斜体行。
        if let Some(image) = parse_image_line(line) {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            if let Some(sub) = current_subsection.as_mut() {
                sub.images.push(image);
            } else if let Some(sec) = current_section.as_mut() {
                sec.images.push(image);
            }
            // 文档标题之后、任何 H2 之前的图片没有归属页，直接忽略。
            awaiting_image_caption = true;
            continue;
        }
        if awaiting_image_caption {
            // 图片与斜体图注之间允许空行（文稿里就是空一行再写图注）。
            if line.is_empty() {
                continue;
            }
            awaiting_image_caption = false;
            if is_single_emphasis(line) {
                let caption = line.trim_matches('*').trim().to_string();
                let target = current_subsection
                    .as_mut()
                    .map(|sub| sub.images.last_mut())
                    .or_else(|| current_section.as_mut().map(|sec| sec.images.last_mut()));
                if let Some(Some(image)) = target {
                    if !caption.is_empty() {
                        image.caption = Some(caption);
                    }
                }
                continue;
            }
        }

        // ```chart 围栏块：收集 JSON 行，闭合时解析为 ChartSpec 挂到当前小节
        if let Some(buf) = chart_fence.as_mut() {
            if line == "```" {
                let json = buf.join("\n");
                chart_fence = None;
                let raw_chart: serde_json::Value = serde_json::from_str(&json)
                    .map_err(|e| anyhow::anyhow!("```chart 块 JSON 解析失败: {e}"))?;
                let contract_errors = crate::slide_contract::chart_errors(&raw_chart);
                if !contract_errors.is_empty() {
                    bail!("```chart 块字段不合法：{}", contract_errors.join("；"));
                }
                let chart: crate::types::ChartSpec = serde_json::from_str(&json)
                    .map_err(|e| anyhow::anyhow!("```chart 块 JSON 解析失败: {e}\n{json}"))?;
                // 数据错误只有用户能修；放进生成流程只会被 repair 反复打回，最后换模板把图丢掉。
                let problems = chart.problems();
                if !problems.is_empty() {
                    bail!(
                        "```chart 块「{}」数据不合法：{}\n{json}",
                        chart.title,
                        problems.join("；")
                    );
                }
                if let Some(sub) = current_subsection.as_mut() {
                    sub.charts.push(chart);
                } else if let Some(sec) = current_section.as_mut() {
                    sec.charts.push(chart);
                } else {
                    bail!("```chart 块必须位于某个 H2/H3 小节内（文档标题之后）");
                }
            } else {
                buf.push(raw_line.to_string());
            }
            continue;
        }
        if line == "```chart" {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            chart_fence = Some(Vec::new());
            continue;
        }

        // $$ 块级公式：某行 trim 后以 `$$` 开头且该行 `$$` 出现奇数次时切换状态
        //（`$$x$$` 单行出现偶数次，不切换）。在公式块期间所有行原样进段落缓冲，
        // 空行不 flush、标题 / --- 不生效，保证跨空行的公式完整留在同一段落。
        // ```chart 围栏在上面先匹配，优先级更高。
        if in_display_math {
            paragraph_buf.push(raw_line.to_string());
            if line.starts_with("$$") && line.matches("$$").count() % 2 == 1 {
                in_display_math = false;
            }
            continue;
        }
        if line.starts_with("$$") && line.matches("$$").count() % 2 == 1 {
            in_display_math = true;
            paragraph_buf.push(raw_line.to_string());
            continue;
        }

        // GFM 管道表：表头行 + 分隔行 + 数据行。与 ```chart 块一样按出现位置归属到小节；
        // 表格数据是用户内容，不进正文，生成与渲染都从 TableSpec 走。
        if let Some(mut capture) = table_capture.take() {
            if is_table_row(line) {
                capture.rows.push(parse_table_row(line));
                table_capture = Some(capture);
                continue;
            }
            attach_table(
                capture,
                &mut current_section,
                &mut current_subsection,
            )?;
        }

        // Markdown 引用块：连续以 `>` 开头的行。块结束后判定它是引文还是普通提示：
        // 末尾有出处行（`—— 作者`）或正文整体被引号包住才算引文；其余原样留在正文里。
        if let Some(mut capture) = quote_capture.take() {
            if let Some(rest) = line.strip_prefix('>') {
                capture.raw.push(raw_line.to_string());
                capture
                    .text
                    .push(rest.strip_prefix(' ').unwrap_or(rest).to_string());
                quote_capture = Some(capture);
                continue;
            }
            attach_quote(
                capture,
                &mut current_section,
                &mut current_subsection,
                &mut paragraph_buf,
            )?;
        }
        if line.starts_with('>') {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            let rest = line.strip_prefix('>').unwrap_or(line);
            quote_capture = Some(QuoteCapture {
                raw: vec![raw_line.to_string()],
                text: vec![rest.strip_prefix(' ').unwrap_or(rest).to_string()],
            });
            continue;
        }

        if is_table_separator(line) {
            // 表头就是缓冲里的上一行：空行会把缓冲冲掉，所以表头与分隔行必须相邻。
            if let Some(header) = paragraph_buf.pop() {
                if is_table_row(&header) {
                    let columns = parse_table_row(&header);
                    let align = parse_table_align(line);
                    if columns.len() == align.len() {
                        flush_paragraphs(
                            &mut paragraph_buf,
                            &mut current_section,
                            &mut current_subsection,
                            &mut intro,
                        );
                        table_capture = Some(TableCapture {
                            columns,
                            align,
                            rows: Vec::new(),
                        });
                        continue;
                    }
                }
                paragraph_buf.push(header);
            }
        }

        if line == "---" {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            continue;
        }
        if let Some(rest) = line.strip_prefix("# ") {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            flush_subsection(&mut current_section, &mut current_subsection);
            flush_section(&mut sections, &mut current_section);
            title = Some(clean_heading(rest));
            continue;
        }
        if let Some(rest) = line.strip_prefix("## ") {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            flush_subsection(&mut current_section, &mut current_subsection);
            flush_section(&mut sections, &mut current_section);
            current_section = Some(Section {
                title: clean_heading(rest),
                paragraphs: Vec::new(),
                subsections: Vec::new(),
                charts: Vec::new(),
                tables: Vec::new(),
                quotes: Vec::new(),
                images: Vec::new(),
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix("### ") {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
            flush_subsection(&mut current_section, &mut current_subsection);
            current_subsection = Some(Subsection {
                title: clean_heading(rest),
                paragraphs: Vec::new(),
                charts: Vec::new(),
                tables: Vec::new(),
                quotes: Vec::new(),
                images: Vec::new(),
            });
            continue;
        }

        if line.is_empty() {
            flush_paragraphs(
                &mut paragraph_buf,
                &mut current_section,
                &mut current_subsection,
                &mut intro,
            );
        } else {
            paragraph_buf.push(line.to_string());
        }
    }

    if chart_fence.is_some() {
        bail!("```chart 块未闭合（缺少结尾 ```）");
    }
    if let Some(capture) = table_capture.take() {
        attach_table(capture, &mut current_section, &mut current_subsection)?;
    }
    if let Some(capture) = quote_capture.take() {
        attach_quote(
            capture,
            &mut current_section,
            &mut current_subsection,
            &mut paragraph_buf,
        )?;
    }

    flush_paragraphs(
        &mut paragraph_buf,
        &mut current_section,
        &mut current_subsection,
        &mut intro,
    );
    flush_subsection(&mut current_section, &mut current_subsection);
    flush_section(&mut sections, &mut current_section);

    let title = title
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| anyhow::anyhow!("missing document H1 title"))?;

    if sections.is_empty() {
        bail!("input markdown has no H2 sections");
    }

    Ok(ParsedDocument {
        title,
        intro,
        sections,
    })
}

fn clean_heading(raw: &str) -> String {
    raw.replace('*', "").trim().to_string()
}

/// A table data row: any non-empty line carrying a pipe. GFM continues a table
/// until a blank line, so a paragraph line with a pipe inside the table is a row.
fn is_table_row(line: &str) -> bool {
    !line.trim().is_empty() && line.contains('|')
}

/// The `| --- | :--: | ---: |` line under a header. Requires a pipe so a bare
/// `---` document separator never starts a table.
fn is_table_separator(line: &str) -> bool {
    let line = line.trim();
    if !line.contains('|') {
        return false;
    }
    let cells = parse_table_row(line);
    !cells.is_empty()
        && cells.iter().all(|cell| {
            let cell = cell.trim();
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            !cell.is_empty() && cell.chars().all(|ch| ch == '-')
        })
}

fn parse_table_align(line: &str) -> Vec<String> {
    parse_table_row(line)
        .into_iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            match (left, right) {
                (true, true) => "center".to_string(),
                (true, false) => "left".to_string(),
                (false, true) => "right".to_string(),
                (false, false) => "left".to_string(),
            }
        })
        .collect()
}

/// Split a GFM row on unescaped pipes, trimming cells and dropping the empty
/// cells produced by leading/trailing pipes (`\|` is a literal pipe).
fn parse_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in trimmed.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            cells.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if escaped {
        current.push('\\');
    }
    cells.push(current.trim().to_string());
    if trimmed.starts_with('|') {
        cells.remove(0);
    }
    if trimmed.ends_with('|') && !trimmed.ends_with("\\|") {
        cells.pop();
    }
    cells
}

fn attach_table(
    capture: TableCapture,
    section: &mut Option<Section>,
    subsection: &mut Option<Subsection>,
) -> Result<()> {
    let table = crate::types::TableSpec {
        title: None,
        columns: capture.columns,
        rows: capture.rows,
        align: capture.align,
        source_note: None,
    };
    if let Some(sub) = subsection.as_mut() {
        sub.tables.push(table);
    } else if let Some(sec) = section.as_mut() {
        sec.tables.push(table);
    } else {
        bail!("表格必须位于某个 H2/H3 小节内（文档标题之后）");
    }
    Ok(())
}

/// Attach a finished blockquote as a `QuoteSpec`, or put it back into the body.
///
/// Only a blockquote that reads as a quotation becomes a quote page: its last line
/// is an attribution (`—— 作者`, `-- author`, …) or the whole text is wrapped in a
/// matching pair of quotation marks. A blockquote used as a callout/note has
/// neither, so it stays in the paragraph flow exactly as before.
fn attach_quote(
    capture: QuoteCapture,
    section: &mut Option<Section>,
    subsection: &mut Option<Subsection>,
    paragraph_buf: &mut Vec<String>,
) -> Result<()> {
    let mut lines = capture.text;
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return Ok(());
    }

    let mut attribution = None;
    if let Some(last) = lines.last() {
        if let Some(attr) = parse_quote_attribution(last) {
            attribution = Some(attr);
            lines.pop();
        }
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let joined = lines.join("\n");
    let (text, wrapped) = strip_quote_marks(joined.trim());
    if (attribution.is_none() && !wrapped) || text.trim().is_empty() {
        // Not a quotation (a callout or note): keep the original lines in the body.
        paragraph_buf.extend(capture.raw);
        return Ok(());
    }

    let quote = crate::types::QuoteSpec {
        text: text.trim().to_string(),
        attribution,
    };
    if let Some(sub) = subsection.as_mut() {
        sub.quotes.push(quote);
    } else if let Some(sec) = section.as_mut() {
        sec.quotes.push(quote);
    } else {
        bail!("引文必须位于某个 H2/H3 小节内（文档标题之后）");
    }
    Ok(())
}

/// `—— 马歇尔·麦克卢汉` / `-- Marshall McLuhan` → the attribution text. A single
/// hyphen is a list marker, not an attribution, so only em/en dashes and `--` count.
fn parse_quote_attribution(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix("——")
        .or_else(|| trimmed.strip_prefix('—'))
        .or_else(|| trimmed.strip_prefix('–'))
        .or_else(|| trimmed.strip_prefix("--"))?;
    let attribution = rest.trim();
    (!attribution.is_empty()).then(|| attribution.to_string())
}

/// Strip one matching pair of quotation marks (`“…”`, `「…」`, `"…"`, …). The quote
/// element draws its own opening mark, so keeping the source pair would double it.
fn strip_quote_marks(text: &str) -> (&str, bool) {
    const PAIRS: &[(&str, &str)] = &[
        ("“", "”"),
        ("「", "」"),
        ("『", "』"),
        ("‘", "’"),
        ("\"", "\""),
    ];
    for (open, close) in PAIRS {
        if text.len() > open.len() + close.len()
            && text.starts_with(open)
            && text.ends_with(close)
        {
            return (&text[open.len()..text.len() - close.len()], true);
        }
    }
    (text, false)
}

/// `![说明](media:12 "可选标题")` → 一张 `PageImage`（尺寸稍后由素材库补）。
fn parse_image_line(line: &str) -> Option<crate::types::PageImage> {
    let rest = line.strip_prefix("![")?;
    let close = rest.find("](")?;
    let alt = rest[..close].trim();
    let after = &rest[close + 2..];
    let end = after.rfind(')')?;
    let mut reference = after[..end].trim();
    // Markdown 允许 `url "title"`，标题不参与引用。
    if let Some(space) = reference.find(char::is_whitespace) {
        reference = &reference[..space];
    }
    if reference.is_empty() {
        return None;
    }
    Some(crate::types::PageImage {
        reference: reference.to_string(),
        caption: (!alt.is_empty()).then(|| alt.to_string()),
        width: None,
        height: None,
    })
}

/// 单层斜体行（`*图注*`），用作上一张图片的图注；`**` 加粗不算。
fn is_single_emphasis(line: &str) -> bool {
    line.len() > 2
        && line.starts_with('*')
        && line.ends_with('*')
        && !line.starts_with("**")
        && !line.ends_with("**")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHART_JSON: &str = r#"{
      "type": "bar",
      "title": "季度交付量",
      "data": [{"quarter": "Q1", "count": 12}],
      "encoding": {"x": "quarter", "y": "count"},
      "source": "user_input"
    }"#;

    #[test]
    fn images_attach_to_the_section_with_their_caption() {
        let raw = "# 标题\n\n## 章节\n\n### 小节\n\n段落一。\n\n![示意图](img/a.png)\n\n*来源：Wikimedia*\n\n段落二。\n";
        let doc = parse_markdown(raw).unwrap();
        let sub = &doc.sections[0].subsections[0];
        assert_eq!(sub.images.len(), 1);
        assert_eq!(sub.images[0].reference, "img/a.png");
        assert_eq!(sub.images[0].caption.as_deref(), Some("来源：Wikimedia"));
        assert_eq!(sub.paragraphs, vec!["段落一。", "段落二。"]);
    }

    #[test]
    fn images_before_any_h2_are_ignored() {
        let raw = "# 标题\n\n![封面图](img/cover.png)\n\n## 章节\n\n段落。\n";
        let doc = parse_markdown(raw).unwrap();
        assert!(doc.sections[0].images.is_empty());
        assert_eq!(doc.sections[0].paragraphs, vec!["段落。"]);
    }
    #[test]
    fn chart_fence_attaches_to_subsection() {
        let raw = format!(
            "# 标题\n\n## 章节\n\n### 小节\n\n段落。\n\n```chart\n{CHART_JSON}\n```\n\n后续段落。\n"
        );
        let doc = parse_markdown(&raw).unwrap();
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].charts.len(), 0);
        assert_eq!(doc.sections[0].subsections.len(), 1);
        let charts = &doc.sections[0].subsections[0].charts;
        assert_eq!(charts.len(), 1);
        assert_eq!(charts[0].chart_type, "bar");
        assert_eq!(charts[0].title, "季度交付量");
        assert_eq!(charts[0].data.len(), 1);
    }

    #[test]
    fn chart_fence_before_any_h3_attaches_to_section() {
        let raw = format!("# 标题\n\n## 章节\n\n```chart\n{CHART_JSON}\n```\n");
        let doc = parse_markdown(&raw).unwrap();
        assert_eq!(doc.sections[0].charts.len(), 1);
        assert!(doc.sections[0].subsections.is_empty());
    }

    #[test]
    fn chart_fence_flushes_pending_paragraph() {
        let raw = format!("# 标题\n\n## 章节\n\n同段落第一行\n```chart\n{CHART_JSON}\n```\n");
        let doc = parse_markdown(&raw).unwrap();
        assert_eq!(doc.sections[0].paragraphs, vec!["同段落第一行"]);
        assert_eq!(doc.sections[0].charts.len(), 1);
    }

    #[test]
    fn chart_fence_in_intro_is_rejected() {
        let raw = format!("# 标题\n\n```chart\n{CHART_JSON}\n```\n\n## 章节\n\n");
        assert!(parse_markdown(&raw).is_err());
    }

    #[test]
    fn unclosed_chart_fence_is_rejected() {
        let raw = format!("# 标题\n\n## 章节\n\n```chart\n{CHART_JSON}\n");
        assert!(parse_markdown(&raw).is_err());
    }

    #[test]
    fn chart_with_non_numeric_values_is_rejected_at_parse_time() {
        let raw = "# 标题\n\n## 章节\n\n```chart\n{\"type\": \"bar\", \"title\": \"T\", \"data\": [{\"q\": \"Q1\", \"n\": \"很多\"}], \"encoding\": {\"x\": \"q\", \"y\": \"n\"}}\n```\n";
        let err = parse_markdown(raw).unwrap_err().to_string();
        assert!(err.contains("数据不合法"), "{err}");
    }

    #[test]
    fn invalid_chart_json_reports_source() {
        let raw = "# 标题\n\n## 章节\n\n```chart\n{\"type\": 123}\n```\n";
        let err = parse_markdown(raw).unwrap_err().to_string();
        assert!(err.contains("chart.type"), "{err}");
    }

    #[test]
    fn display_math_spanning_blank_lines_stays_in_one_paragraph() {
        let raw = "# 标题\n\n## 章节\n\n公式如下\n$$\n\\frac{a}{b}\n\n= c\n$$\n\n后续段落。\n";
        let doc = parse_markdown(raw).unwrap();
        assert_eq!(
            doc.sections[0].paragraphs,
            vec![
                "公式如下\n$$\n\\frac{a}{b}\n\n= c\n$$".to_string(),
                "后续段落。".to_string()
            ]
        );
    }

    #[test]
    fn headings_and_hrules_inside_display_math_are_kept_as_text() {
        let raw = "# 标题\n\n## 章节\n\n$$\n# 不是标题\n---\n$$\n\n后续段落。\n";
        let doc = parse_markdown(raw).unwrap();
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].title, "章节");
        assert_eq!(
            doc.sections[0].paragraphs,
            vec![
                "$$\n# 不是标题\n---\n$$".to_string(),
                "后续段落。".to_string()
            ]
        );
    }

    #[test]
    fn single_line_display_math_does_not_swallow_following_lines() {
        // `$$...$$` 单行出现两次 $$（偶数），不进入块级公式状态
        let raw = "# 标题\n\n## 章节\n\n$$\\frac{a}{b}$$\n\n后续段落。\n";
        let doc = parse_markdown(raw).unwrap();
        assert_eq!(
            doc.sections[0].paragraphs,
            vec!["$$\\frac{a}{b}$$".to_string(), "后续段落。".to_string()]
        );
    }

    #[test]
    fn gfm_tables_attach_to_the_subsection_and_stay_out_of_the_body() {
        let raw = "# 标题\n\n## 章节\n\n### 小节\n\n说明。\n\n| 季度 | 交付量 | 说明 |\n| :-- | :-: | --: |\n| Q1 | 12 | 起步 |\n| Q2 | 19 | 增长 |\n\n后续段落。\n";
        let doc = parse_markdown(raw).unwrap();
        let sub = &doc.sections[0].subsections[0];
        assert_eq!(sub.tables.len(), 1);
        let table = &sub.tables[0];
        assert_eq!(table.columns, vec!["季度", "交付量", "说明"]);
        assert_eq!(table.align, vec!["left", "center", "right"]);
        assert_eq!(table.rows, vec![vec!["Q1", "12", "起步"], vec!["Q2", "19", "增长"]]);
        assert_eq!(sub.paragraphs, vec!["说明。", "后续段落。"]);
    }

    #[test]
    fn escaped_pipes_stay_inside_one_cell() {
        let raw = "# 标题\n\n## 章节\n\n| 项 | 值 |\n| --- | --- |\n| a \\| b | 1 |\n";
        let doc = parse_markdown(raw).unwrap();
        let table = &doc.sections[0].tables[0];
        assert_eq!(table.rows, vec![vec!["a | b", "1"]]);
    }

    #[test]
    fn a_table_before_any_section_is_rejected() {
        let raw = "# 标题\n\n| 项 | 值 |\n| --- | --- |\n| a | 1 |\n";
        let error = parse_markdown(raw).unwrap_err().to_string();
        assert!(error.contains("表格必须位于"), "{error}");
    }

    #[test]
    fn a_bare_hr_is_not_a_table_separator() {
        let raw = "# 标题\n\n## 章节\n\n上文\n\n---\n\n下文\n";
        let doc = parse_markdown(raw).unwrap();
        assert!(doc.sections[0].tables.is_empty());
        assert_eq!(doc.sections[0].paragraphs, vec!["上文", "下文"]);
    }

    #[test]
    fn attributed_blockquotes_become_quotes_and_leave_the_body() {
        let raw = "# 标题\n\n## 章节\n\n### 小节\n\n> 我们塑造工具，此后工具塑造我们。\n> —— 马歇尔·麦克卢汉\n\n后续段落。\n";
        let doc = parse_markdown(raw).unwrap();
        let sub = &doc.sections[0].subsections[0];
        assert_eq!(sub.quotes.len(), 1);
        assert_eq!(sub.quotes[0].text, "我们塑造工具，此后工具塑造我们。");
        assert_eq!(
            sub.quotes[0].attribution.as_deref(),
            Some("马歇尔·麦克卢汉")
        );
        assert_eq!(sub.paragraphs, vec!["后续段落。"]);
    }

    #[test]
    fn quoted_blockquotes_become_quotes_without_an_attribution() {
        let raw = "# 标题\n\n## 章节\n\n> “少即是多。”\n\n后续。\n";
        let doc = parse_markdown(raw).unwrap();
        let quote = &doc.sections[0].quotes[0];
        // The element draws its own opening mark, so the source pair is stripped.
        assert_eq!(quote.text, "少即是多。");
        assert_eq!(quote.attribution, None);
        assert_eq!(doc.sections[0].paragraphs, vec!["后续。"]);
    }

    #[test]
    fn callout_blockquotes_stay_in_the_body() {
        let raw = "# 标题\n\n## 章节\n\n> 注意：这是一条提示。\n\n后续。\n";
        let doc = parse_markdown(raw).unwrap();
        assert!(doc.sections[0].quotes.is_empty());
        assert_eq!(
            doc.sections[0].paragraphs,
            vec!["> 注意：这是一条提示。", "后续。"]
        );
    }
}
