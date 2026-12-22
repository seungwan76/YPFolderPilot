//! User-defined Markdown (`.md`) organization rules parser and template.
//!
//! Supports **both**:
//! 1. Simple FolderPilot Markdown rules (`## 기본 정책`, `## 형식명 접두사`,
//!    `## 주제 키워드`, `## 확장자 형식 폴더`)
//! 2. Rich **PARA-JD Hybrid** specs like `pilot_rules.md`:
//!    - YAML frontmatter (`algorithm_name`, `max_folder_depth`, `ai_policy`, `safety_policy`, `naming_convention`)
//!    - `# [MACHINE_READABLE_TAXONOMY]` YAML block (fixed directory tree + `#` comment keywords)
//!    - `# [MACHINE_READABLE_RULES]` YAML block (Stage 2 deterministic fast-path rules with
//!      `extensions`, `filename_regex`, and `{mtime.year}`/`{mtime.month}` template interpolation)
//!
//! Zero external YAML/regex crates are required; parsing is 100% pure Rust and deterministic.

use crate::{
    classifier::{
        prefix::PrefixFamily,
        taxonomy::{SeedTaxonomy, TaxonomyKeyword, TaxonomyTopic},
    },
    error::CoreError,
};
use std::path::Path;

/// Maximum allowed `.md` rules file size (100 KiB).
const MAX_RULES_MD_BYTES: u64 = 100 * 1024;

/// Ready-to-edit Korean/English Markdown template users can save and customize.
pub const DEFAULT_RULES_TEMPLATE_KO: &str = r#"# FolderPilot 정리 규칙

이 파일은 FolderPilot이 폴더를 정리할 때 사용하는 사용자 정의 규칙입니다.
- **오프라인 로컬 엔진**: 아래 구조화된 섹션(`기본 정책`, `형식명/접두사`, `주제 키워드`, `확장자 형식 폴더`) 또는 `pilot_rules.md` 형식(YAML frontmatter + `[MACHINE_READABLE_TAXONOMY]` + `[MACHINE_READABLE_RULES]`)을 직접 파싱해 적용합니다.
- **외부 AI 보조 분류(활성화 시)**: 이 파일에 적은 자유로운 한국어/영어 설명도 함께 반영됩니다.

## 기본 정책
- group_by_format: true
- min_group_size: 2

## 형식명 접두사
- IEEE -> IEEE
- KEPIC, ENB, END, ENE -> KEPIC
- IEC -> IEC
- ISO -> ISO

## 주제 키워드
- 이력서 및 경력: 이력서, 자기소개서, 자소서, 경력기술서, 포트폴리오, resume, cv, portfolio
- 보고서 및 기획: 보고서, 제안서, 기획서, 계획서, report, proposal
- 회의록 및 메모: 회의록, 회의자료, 안건, 메모, meeting, minutes
- 재무 및 회계: 영수증, 견적서, 세금계산서, 정산, 급여, invoice, receipt, tax
- 계약 및 법무: 계약서, 협약서, 합의서, 약관, 비밀유지, contract, nda, agreement

## 확장자 형식 폴더
- PDF: pdf
- Markdown: md, markdown
- Word: doc, docx, hwp, hwpx
- Excel: xls, xlsx, csv
- PowerPoint: ppt, pptx

## 추가 메모 (AI 참고용)
- 같은 목적으로 작성된 문서들은 회사명·날짜별로 나누지 말고 하나의 주제 폴더로 묶어 주세요.
- 주제 폴더에는 최소 2개 이상의 파일이 들어가야 하며, 묶이지 못한 파일은 모두 `00. Resources`로 이동해 주세요.
"#;

/// User-defined prefix mapping (e.g. `ENB, END, ENE -> KEPIC`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomPrefixRule {
    /// Uppercase leading tokens triggering this family.
    pub prefixes: Vec<String>,
    /// Canonical family topic key (`custom_prefix_<slug>`).
    pub topic_key: String,
    /// Display folder name (e.g. `"KEPIC"`).
    pub label: String,
}

/// User-defined topic keyword rule (e.g. `이력서 및 경력: 이력서, 자소서, resume`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomTopicRule {
    /// Stable topic key (`custom_topic_<slug>` or `tax::<path>` for direct taxonomy routing).
    pub topic_key: String,
    /// Display folder label or exact relative target path (e.g. `"20_Areas/21_Finance_Tax"`).
    pub label: String,
    /// Lowercase keywords matched against filename/title/parent/content.
    pub keywords: Vec<String>,
    /// Optional exact target path when defined inside `[MACHINE_READABLE_TAXONOMY]`.
    pub direct_target_path: Option<String>,
}

/// User-defined extension-to-format bucket rule (e.g. `CAD: dwg, dxf`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomFormatRule {
    /// Display format folder name (e.g. `"PDF"`, `"Markdown"`, `"CAD"`).
    pub label: String,
    /// Lowercase extensions without leading dots.
    pub extensions: Vec<String>,
}

/// Deterministic Stage 2 fast-path rule parsed from `[MACHINE_READABLE_RULES]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastPathRule {
    /// Rule identifier (e.g. `"R01_Installers"`).
    pub id: String,
    /// Optional lowercase extensions (without leading dot).
    pub extensions: Vec<String>,
    /// Optional simple filename regex/alternation pattern (e.g. `"(?i)(영수증|invoice)"`).
    pub filename_regex: Option<String>,
    /// Whether EXIF capture date is required (skipped honestly if EXIF is not extracted).
    pub has_exif_date: bool,
    /// Target relative path template (may contain `{mtime.year}`, `{exif.year}`, etc.).
    pub target: String,
    /// Optional destination filename template (e.g. `"{exif.year}-{exif.month}-{exif.day}_{exif.time}_{orig_name}"`).
    pub rename_template: Option<String>,
}

/// Parsed structured rules extracted from a user-selected Markdown file.
#[derive(Debug, Clone, Default)]
pub struct CustomRules {
    /// Optional algorithm name from YAML frontmatter (e.g. `"PARA-JD-Hybrid-Adaptive"`).
    pub algorithm_name: Option<String>,
    /// Optional max folder depth from YAML frontmatter.
    pub max_folder_depth: Option<usize>,
    /// Optional AI confidence threshold from frontmatter `ai_policy.confidence_threshold`.
    pub confidence_threshold: Option<f64>,
    /// Optional fallback folder path from frontmatter `ai_policy.fallback_folder`
    /// (e.g. `"00. Inbox/00.01. Needs_Review"`).
    pub fallback_folder: Option<String>,
    /// Optional fallback folder for items/folders without a Johnny.Decimal prefix
    /// (defaults to `"30. Resources/99. Etc"`).
    pub unnumbered_fallback_folder: Option<String>,
    /// Optional extra exclude patterns from frontmatter `safety_policy.never_touch_patterns`.
    pub never_touch_patterns: Vec<String>,
    /// Optional redundant suffixes from frontmatter `naming_convention.strip_redundant_suffixes`.
    pub strip_redundant_suffixes: Vec<String>,
    /// Optional override for `group_by_format` (`true`: `01. PDF/<Topic>`, `false`: `01. <Topic>`).
    pub group_by_format: Option<bool>,
    /// Optional override for minimum files per topic subfolder (clamped `>= 1`).
    pub min_group_size: Option<usize>,
    /// Optional override for maximum top-level classification topics (`>= 1`).
    pub max_top_level_topics: Option<usize>,
    /// True when the rules file defines an explicit fixed directory taxonomy
    /// (`[MACHINE_READABLE_TAXONOMY]` or `[MACHINE_READABLE_RULES]`), routing files
    /// directly to target paths without `01. PDF/` wrapping or singleton demotion.
    pub direct_taxonomy_mode: bool,
    /// Custom prefix family mappings (checked before built-in prefixes).
    pub prefix_rules: Vec<CustomPrefixRule>,
    /// Custom topic keyword rules (merged into taxonomy).
    pub topic_rules: Vec<CustomTopicRule>,
    /// Custom extension-to-format bucket mappings (checked before built-in buckets).
    pub format_rules: Vec<CustomFormatRule>,
    /// Stage 2 deterministic fast-path rules (evaluated first-match before taxonomy).
    pub fast_path_rules: Vec<FastPathRule>,
    /// Parsed direct taxonomy target paths (e.g. `"20_Areas/21_Finance_Tax"`).
    pub taxonomy_targets: Vec<String>,
}

impl CustomRules {
    /// Returns `true` if no structured rules or overrides were parsed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.group_by_format.is_none()
            && self.min_group_size.is_none()
            && self.max_top_level_topics.is_none()
            && self.prefix_rules.is_empty()
            && self.topic_rules.is_empty()
            && self.format_rules.is_empty()
            && self.fast_path_rules.is_empty()
            && self.taxonomy_targets.is_empty()
    }
}

/// Safely reads a UTF-8 Markdown rules file from disk (rejects files larger than 100 KiB).
///
/// # Errors
/// Returns [`CoreError::InvalidConfig`] on read/size/UTF-8 failure.
pub fn load_rules_markdown_file(path: &Path) -> Result<(String, CustomRules), CoreError> {
    let meta = std::fs::metadata(path).map_err(|e| CoreError::InvalidConfig {
        reason: format!("cannot read rules markdown '{}': {e}", path.display()),
    })?;
    if !meta.is_file() {
        return Err(CoreError::InvalidConfig {
            reason: format!("rules path is not a file: {}", path.display()),
        });
    }
    if meta.len() > MAX_RULES_MD_BYTES {
        return Err(CoreError::InvalidConfig {
            reason: format!(
                "rules markdown file exceeds 100 KiB limit ({} bytes)",
                meta.len()
            ),
        });
    }
    let text = std::fs::read_to_string(path).map_err(|e| CoreError::InvalidConfig {
        reason: format!("rules markdown must be valid UTF-8: {e}"),
    })?;
    let parsed = parse_rules_markdown(&text);
    Ok((text, parsed))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Settings,
    Prefix,
    Topic,
    Format,
    Notes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum YamlBlockKind {
    None,
    Taxonomy,
    Rules,
}

/// Parses structured rules from a Markdown document (fault-tolerant, deterministic).
#[must_use]
pub fn parse_rules_markdown(md: &str) -> CustomRules {
    let mut rules = CustomRules::default();

    // 1) Parse optional YAML frontmatter (`---` ... `---`).
    let body = if let Some(rest) = md
        .strip_prefix("---\r\n")
        .or_else(|| md.strip_prefix("---\n"))
    {
        if let Some(end_idx) = rest.find("\n---") {
            parse_frontmatter(&rest[..end_idx], &mut rules);
            let after = &rest[end_idx + 4..];
            after
                .strip_prefix("\r\n")
                .or_else(|| after.strip_prefix('\n'))
                .unwrap_or(after)
        } else {
            md
        }
    } else {
        md
    };

    // 2) Scan Markdown body + fenced YAML blocks (`[MACHINE_READABLE_TAXONOMY]`, `[MACHINE_READABLE_RULES]`).
    let mut section = Section::None;
    let mut in_fence = false;
    let mut yaml_buf: Vec<&str> = Vec::new();
    let mut yaml_kind = YamlBlockKind::None;

    for raw_line in body.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            if in_fence {
                match yaml_kind {
                    YamlBlockKind::Taxonomy => {
                        parse_taxonomy_yaml(&yaml_buf, &mut rules);
                    }
                    YamlBlockKind::Rules => {
                        parse_rules_yaml(&yaml_buf, &mut rules);
                    }
                    YamlBlockKind::None => {}
                }
                yaml_buf.clear();
                yaml_kind = YamlBlockKind::None;
                in_fence = false;
            } else {
                in_fence = true;
                yaml_buf.clear();
                yaml_kind = YamlBlockKind::None;
            }
            continue;
        }

        if in_fence {
            if trimmed.contains("[MACHINE_READABLE_TAXONOMY]") {
                yaml_kind = YamlBlockKind::Taxonomy;
            } else if trimmed.contains("[MACHINE_READABLE_RULES]") {
                yaml_kind = YamlBlockKind::Rules;
            }
            yaml_buf.push(raw_line);
            continue;
        }

        if trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with('#') {
            let heading = trimmed.trim_start_matches('#').trim().to_lowercase();
            section = classify_heading(&heading);
            continue;
        }

        let item = strip_bullet(trimmed);
        if item.is_empty() {
            continue;
        }

        match section {
            Section::Settings | Section::None => {
                if let Some((k, v)) = item.split_once(':') {
                    let key = k.trim().to_lowercase();
                    let val = v.trim().trim_matches('`').to_lowercase();
                    match key.as_str() {
                        "group_by_format" | "형식별묶기" | "형식별_묶기" => {
                            if val == "true" || val == "yes" || val == "on" {
                                rules.group_by_format = Some(true);
                            } else if val == "false" || val == "no" || val == "off" {
                                rules.group_by_format = Some(false);
                            }
                        }
                        "min_group_size" | "최소묶음" | "최소_파일수" => {
                            if let Ok(n) = val.parse::<usize>()
                                && n >= 1
                            {
                                rules.min_group_size = Some(n);
                            }
                        }
                        "max_top_level_topics" | "max_topics" | "최대주제수" | "최대_주제수" => {
                            if let Ok(n) = val.parse::<usize>()
                                && n >= 1
                            {
                                rules.max_top_level_topics = Some(n);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Section::Prefix => {
                let pair = item.split_once("->").or_else(|| item.split_once("=>"));
                if let Some((left, right)) = pair {
                    let label = right.trim().trim_matches('`').to_string();
                    let prefixes: Vec<String> = left
                        .split(',')
                        .map(|s| s.trim().trim_matches('`').to_ascii_uppercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !label.is_empty() && !prefixes.is_empty() {
                        let topic_key = format!("custom_prefix_{}", slugify(&label));
                        rules.prefix_rules.push(CustomPrefixRule {
                            prefixes,
                            topic_key,
                            label,
                        });
                    }
                }
            }
            Section::Topic => {
                if let Some((left, right)) = item.split_once(':') {
                    let label = left.trim().trim_matches('`').to_string();
                    let keywords: Vec<String> = right
                        .split(',')
                        .map(|s| s.trim().trim_matches('`').to_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !label.is_empty() && !keywords.is_empty() {
                        let topic_key = format!("custom_topic_{}", slugify(&label));
                        rules.topic_rules.push(CustomTopicRule {
                            topic_key,
                            label,
                            keywords,
                            direct_target_path: None,
                        });
                    }
                }
            }
            Section::Format => {
                if let Some((left, right)) = item.split_once(':') {
                    let label = left.trim().trim_matches('`').to_string();
                    let extensions: Vec<String> = right
                        .split(',')
                        .map(|s| {
                            s.trim()
                                .trim_matches('`')
                                .trim_start_matches('.')
                                .to_ascii_lowercase()
                        })
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !label.is_empty() && !extensions.is_empty() {
                        rules
                            .format_rules
                            .push(CustomFormatRule { label, extensions });
                    }
                }
            }
            Section::Notes => {}
        }
    }

    if !rules.taxonomy_targets.is_empty() || !rules.fast_path_rules.is_empty() {
        rules.direct_taxonomy_mode = true;
        if rules.group_by_format.is_none() {
            rules.group_by_format = Some(false);
        }
        if rules.min_group_size.is_none() {
            rules.min_group_size = Some(1);
        }
    }

    rules
}

fn parse_frontmatter(fm: &str, rules: &mut CustomRules) {
    let mut active_parent = String::new();
    let mut in_never_touch = false;

    for raw_line in fm.lines() {
        let indent = raw_line.len() - raw_line.trim_start().len();
        let line = strip_inline_comment(raw_line.trim()).trim();
        if line.is_empty() {
            continue;
        }

        if indent == 0 {
            in_never_touch = false;
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = unquote(v.trim());
                active_parent = key.to_string();
                match key {
                    "algorithm_name" if !val.is_empty() => rules.algorithm_name = Some(val),
                    "max_folder_depth" => {
                        if let Ok(n) = val.parse::<usize>()
                            && n >= 1
                        {
                            rules.max_folder_depth = Some(n);
                        }
                    }
                    "max_top_level_topics" | "max_topics" => {
                        if let Ok(n) = val.parse::<usize>()
                            && n >= 1
                        {
                            rules.max_top_level_topics = Some(n);
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }

        if in_never_touch && let Some(item) = line.strip_prefix("- ") {
            let pat = unquote(item.trim());
            if !pat.is_empty() {
                rules.never_touch_patterns.push(pat);
            }
            continue;
        }

        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = unquote(v.trim());
            match (active_parent.as_str(), key) {
                ("ai_policy", "confidence_threshold") => {
                    if let Ok(score) = val.parse::<f64>()
                        && (0.0..=1.0).contains(&score)
                    {
                        rules.confidence_threshold = Some(score);
                    }
                }
                ("ai_policy", "fallback_folder") if !val.is_empty() => {
                    rules.fallback_folder = Some(
                        crate::organizer::naming::normalize_johnny_decimal_path(&val),
                    );
                }
                ("ai_policy", "unnumbered_fallback_folder") if !val.is_empty() => {
                    rules.unnumbered_fallback_folder = Some(
                        crate::organizer::naming::normalize_johnny_decimal_path(&val),
                    );
                }
                ("safety_policy", "never_touch_patterns") => {
                    in_never_touch = true;
                }
                ("naming_convention", "strip_redundant_suffixes") => {
                    rules.strip_redundant_suffixes = parse_inline_list(v.trim());
                }
                _ => {}
            }
        }
    }
}

fn parse_taxonomy_yaml(lines: &[&str], rules: &mut CustomRules) {
    let mut current_area = String::new();
    let mut in_subfolders = false;

    for raw_line in lines {
        let indent = raw_line.len() - raw_line.trim_start().len();
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "taxonomy:" {
            continue;
        }

        if indent <= 2 && trimmed.ends_with(':') {
            let raw_area = trimmed.trim_end_matches(':').trim();
            current_area = crate::organizer::naming::normalize_johnny_decimal_segment(raw_area);
            in_subfolders = false;
            continue;
        }

        if trimmed == "subfolders:" {
            in_subfolders = true;
            continue;
        }

        if in_subfolders && let Some(rest) = trimmed.strip_prefix("- ") {
            let (value_part, comment_opt) = match rest.split_once('#') {
                Some((v, c)) => (v.trim(), Some(c.trim())),
                None => (rest.trim(), None),
            };
            let raw_sub = unquote(value_part);
            if raw_sub.is_empty() || current_area.is_empty() {
                continue;
            }
            let sub = normalize_taxonomy_subfolder_template(
                &crate::organizer::naming::normalize_johnny_decimal_segment(&raw_sub),
            );
            let target_path = format!("{current_area}/{sub}");
            rules.taxonomy_targets.push(target_path.clone());

            // Skip fallback/temp/quarantine/etc folders from becoming competing keyword topics.
            if current_area.starts_with("00.")
                || current_area.starts_with("00_")
                || current_area.starts_with("90.")
                || current_area.starts_with("90_")
                || sub.starts_with("99.")
                || sub.starts_with("99_")
            {
                continue;
            }

            if let Some(comment) = comment_opt {
                let keywords = extract_comment_keywords(comment);
                if !keywords.is_empty() {
                    rules.topic_rules.push(CustomTopicRule {
                        topic_key: format!("direct::{target_path}"),
                        label: target_path.clone(),
                        keywords,
                        direct_target_path: Some(target_path),
                    });
                }
            }
        }
    }
}

fn parse_rules_yaml(lines: &[&str], rules: &mut CustomRules) {
    let mut cur: Option<FastPathRule> = None;

    for raw_line in lines {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "rules:" {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("- id:") {
            if let Some(prev) = cur.take()
                && !prev.target.is_empty()
            {
                rules.fast_path_rules.push(prev);
            }
            cur = Some(FastPathRule {
                id: unquote(rest.trim()),
                extensions: Vec::new(),
                filename_regex: None,
                has_exif_date: false,
                target: String::new(),
                rename_template: None,
            });
            continue;
        }

        let Some(rule) = cur.as_mut() else {
            continue;
        };

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "extensions" => {
                    rule.extensions = parse_inline_list(val)
                        .into_iter()
                        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                        .filter(|e| !e.is_empty())
                        .collect();
                }
                "filename_regex" => {
                    let pat = unquote(val);
                    if !pat.is_empty() {
                        rule.filename_regex = Some(pat);
                    }
                }
                "has_exif_date" => {
                    rule.has_exif_date = val.eq_ignore_ascii_case("true");
                }
                "target" => {
                    let t = unquote(val);
                    if !t.is_empty() {
                        rule.target = crate::organizer::naming::normalize_johnny_decimal_path(&t);
                    }
                }
                "rename_template" => {
                    let rt = unquote(val);
                    if !rt.is_empty() {
                        rule.rename_template = Some(rt);
                    }
                }
                _ => {}
            }
        }
    }

    if let Some(last) = cur
        && !last.target.is_empty()
    {
        rules.fast_path_rules.push(last);
    }
}

/// Resolved Stage 2 fast-path match outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastPathMatch {
    /// Matched rule ID (e.g. `"R02_Personal_Photos_EXIF"`).
    pub rule_id: String,
    /// Resolved target directory path (e.g. `"20_Areas/24_Media_Personal/2026/07"`).
    pub target_dir: String,
    /// Optional resolved destination filename from `rename_template`.
    pub suggested_filename: Option<String>,
}

/// Evaluates Stage 2 deterministic fast-path rules (first match wins).
#[must_use]
pub fn match_fast_path_rule(
    filename: &str,
    extension: Option<&str>,
    modified_at: Option<&str>,
    exif_date: Option<&crate::extractor::ExifDate>,
    rules: &[FastPathRule],
) -> Option<FastPathMatch> {
    let ext_lower = extension.map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase());
    for rule in rules {
        if rule.has_exif_date && exif_date.is_none() {
            continue;
        }
        if !rule.extensions.is_empty() {
            let Some(ref ext) = ext_lower else {
                continue;
            };
            if !rule.extensions.iter().any(|e| e == ext) {
                continue;
            }
        }
        if let Some(ref pat) = rule.filename_regex
            && !match_simple_regex(pat, filename)
        {
            continue;
        }
        let target_dir = interpolate_target_template(&rule.target, modified_at, exif_date);
        let suggested_filename = rule
            .rename_template
            .as_deref()
            .map(|tpl| interpolate_filename_template(tpl, filename, modified_at, exif_date));
        return Some(FastPathMatch {
            rule_id: rule.id.clone(),
            target_dir,
            suggested_filename,
        });
    }
    None
}

/// Evaluates simple regex patterns used in `pilot_rules.md` (`(?i)(a|b|c)`, `\s?`).
fn match_simple_regex(pattern: &str, text: &str) -> bool {
    let mut pat = pattern.trim();
    let case_insensitive = if let Some(rest) = pat.strip_prefix("(?i)") {
        pat = rest;
        true
    } else {
        false
    };
    let haystack = if case_insensitive {
        text.to_lowercase()
    } else {
        text.to_string()
    };
    let pat_owned = if case_insensitive {
        pat.to_lowercase()
    } else {
        pat.to_string()
    };
    let inner = pat_owned
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&pat_owned);

    for branch in inner.split('|') {
        let b = branch.trim();
        if b.is_empty() {
            continue;
        }
        // Support `\s?` (optional whitespace), e.g. `화면\s?캡처` -> `화면캡처` or `화면 캡처`.
        if b.contains(r"\s?") {
            let with_space = b.replace(r"\s?", " ");
            let without_space = b.replace(r"\s?", "");
            if haystack.contains(&with_space) || haystack.contains(&without_space) {
                return true;
            }
        } else if haystack.contains(b) {
            return true;
        }
    }
    false
}

/// Interpolates `{mtime.year}`, `{mtime.month}`, `{mtime.day}`, and `{exif.*}`
/// placeholders in a target folder template. Segments whose required timestamp
/// is unavailable are omitted rather than emitted verbatim.
#[must_use]
pub fn interpolate_target_template(
    template: &str,
    modified_at: Option<&str>,
    exif_date: Option<&crate::extractor::ExifDate>,
) -> String {
    let (year, month, day) = parse_rfc3339_ymd(modified_at);
    let mut segs = Vec::new();
    for seg in template.split('/') {
        let mut s = seg.to_string();
        if s.contains("{exif.") {
            if let Some(ex) = exif_date {
                s = s
                    .replace("{exif.year}", &ex.year_str())
                    .replace("{exif.month}", &ex.month_str())
                    .replace("{exif.day}", &ex.day_str())
                    .replace("{exif.time}", &ex.time_str());
            } else {
                continue;
            }
        }
        if s.contains("{mtime.year}") || s.contains("{mtime.month}") || s.contains("{mtime.day}") {
            if let (Some(y), Some(m), Some(d)) = (year, month, day) {
                s = s
                    .replace("{mtime.year}", y)
                    .replace("{mtime.month}", m)
                    .replace("{mtime.day}", d);
            } else {
                continue;
            }
        }
        if s.contains('{') && s.contains('}') {
            continue;
        }
        let clean = s.trim();
        if !clean.is_empty() {
            segs.push(clean.to_string());
        }
    }
    segs.join("/")
}

fn interpolate_filename_template(
    template: &str,
    orig_name: &str,
    modified_at: Option<&str>,
    exif_date: Option<&crate::extractor::ExifDate>,
) -> String {
    let mut out = template.replace("{orig_name}", orig_name);
    if let Some(ex) = exif_date {
        out = out
            .replace("{exif.year}", &ex.year_str())
            .replace("{exif.month}", &ex.month_str())
            .replace("{exif.day}", &ex.day_str())
            .replace("{exif.time}", &ex.time_str());
    }
    if let (Some(y), Some(m), Some(d)) = parse_rfc3339_ymd(modified_at) {
        out = out
            .replace("{mtime.year}", y)
            .replace("{mtime.month}", m)
            .replace("{mtime.day}", d);
    }
    out
}

fn parse_rfc3339_ymd(raw: Option<&str>) -> (Option<&str>, Option<&str>, Option<&str>) {
    let Some(ts) = raw else {
        return (None, None, None);
    };
    if ts.len() >= 10
        && ts.as_bytes()[4] == b'-'
        && ts.as_bytes()[7] == b'-'
        && ts[..4].chars().all(|c| c.is_ascii_digit())
    {
        return (Some(&ts[0..4]), Some(&ts[5..7]), Some(&ts[8..10]));
    }
    (None, None, None)
}

/// Checks user-defined prefix rules against a filename stem (case-insensitive).
#[must_use]
pub fn match_custom_prefix(filename: &str, rules: &[CustomPrefixRule]) -> Option<PrefixFamily> {
    let stem = match filename.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.trim(),
        _ => filename.trim(),
    };
    let cleaned = stem
        .trim_start_matches(['[', '(', '{', ' '])
        .to_ascii_uppercase();

    for rule in rules {
        for pref in &rule.prefixes {
            if let Some(rest) = cleaned.strip_prefix(pref.as_str()) {
                let valid_boundary = rest.is_empty()
                    || rest.chars().next().is_some_and(|ch| {
                        ch.is_ascii_digit()
                            || ch == ' '
                            || ch == '_'
                            || ch == '-'
                            || ch == '.'
                            || ch == ']'
                            || ch == ')'
                            || ch == '}'
                    });
                if valid_boundary {
                    return Some(PrefixFamily {
                        topic_key: rule.topic_key.clone(),
                        label: rule.label.clone(),
                        is_known_standard: true,
                        matched_token: pref.clone(),
                    });
                }
            }
        }
    }
    None
}

/// Checks user-defined extension-to-format overrides before built-in buckets.
#[must_use]
pub fn match_custom_format(
    ext: Option<&str>,
    rules: &[CustomFormatRule],
) -> Option<(usize, String)> {
    let lower = ext?.trim().trim_start_matches('.').to_ascii_lowercase();
    for (idx, rule) in rules.iter().enumerate() {
        if rule.extensions.iter().any(|e| e == &lower) {
            return Some((idx, rule.label.clone()));
        }
    }
    None
}

/// Merges user-defined topic keyword rules into a [`SeedTaxonomy`].
/// Existing topics with matching display names receive the extra keywords with high weight;
/// direct taxonomy entries (`[MACHINE_READABLE_TAXONOMY]`) keep their exact target path label.
pub fn apply_custom_topics(taxonomy: &mut SeedTaxonomy, topic_rules: &[CustomTopicRule]) {
    for rule in topic_rules {
        if let Some(ref direct_path) = rule.direct_target_path {
            taxonomy.topics.push(TaxonomyTopic {
                topic_key: rule.topic_key.clone(),
                display_name: direct_path.clone(),
                display_name_ko: direct_path.clone(),
                keywords: rule
                    .keywords
                    .iter()
                    .map(|kw| TaxonomyKeyword {
                        term: kw.clone(),
                        weight: 1.9,
                    })
                    .collect(),
                extensions_hint: Vec::new(),
                filename_prefixes: Vec::new(),
                always_extensions: Vec::new(),
                min_distinct_matches: 1,
            });
            continue;
        }

        let label_lower = rule.label.to_lowercase();
        if let Some(existing) = taxonomy.topics.iter_mut().find(|t| {
            t.display_name_ko.to_lowercase() == label_lower
                || t.display_name.to_lowercase() == label_lower
        }) {
            for kw in &rule.keywords {
                if !existing.keywords.iter().any(|k| k.term == *kw) {
                    existing.keywords.push(TaxonomyKeyword {
                        term: kw.clone(),
                        weight: 1.8,
                    });
                }
            }
            existing.min_distinct_matches = 1;
        } else {
            taxonomy.topics.push(TaxonomyTopic {
                topic_key: rule.topic_key.clone(),
                display_name: rule.label.clone(),
                display_name_ko: rule.label.clone(),
                keywords: rule
                    .keywords
                    .iter()
                    .map(|kw| TaxonomyKeyword {
                        term: kw.clone(),
                        weight: 1.8,
                    })
                    .collect(),
                extensions_hint: Vec::new(),
                filename_prefixes: Vec::new(),
                always_extensions: Vec::new(),
                min_distinct_matches: 1,
            });
        }
    }
    taxonomy
        .topics
        .sort_by(|a, b| a.topic_key.cmp(&b.topic_key));
}

fn normalize_taxonomy_subfolder_template(sub: &str) -> String {
    match sub.trim() {
        "연도별" | "{연도}" | "{year}" | "{YYYY}" | "YYYY" => "{mtime.year}".to_string(),
        _ => sub.to_string(),
    }
}

fn extract_comment_keywords(comment: &str) -> Vec<String> {
    // Strip parenthetical notes like `(하위 연도/월 자동 생성: YYYY/MM)`.
    let cleaned = match comment.find('(') {
        Some(idx) => &comment[..idx],
        None => comment,
    };
    cleaned
        .split([',', '·', '/'])
        .flat_map(|part| part.split_whitespace())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| {
            s.chars().count() >= 2
                && !matches!(
                    s.as_str(),
                    "파일" | "서류" | "문서" | "자료" | "및" | "등" | "사본" | "노트" | "스톡"
                )
        })
        .collect()
}

fn parse_inline_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    inner
        .split(',')
        .map(|s| unquote(s.trim()))
        .filter(|s| !s.is_empty())
        .collect()
}

fn unquote(raw: &str) -> String {
    let t = raw.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].replace(r"\\", r"\")
    } else if t.len() >= 2 && t.starts_with('\'') && t.ends_with('\'') {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut quote_char = ' ';
    for (idx, ch) in line.char_indices() {
        if (ch == '"' || ch == '\'') && !in_quotes {
            in_quotes = true;
            quote_char = ch;
        } else if in_quotes && ch == quote_char {
            in_quotes = false;
        } else if !in_quotes && ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn classify_heading(heading: &str) -> Section {
    if heading.contains("기본 정책") || heading.contains("setting") || heading.contains("policy")
    {
        Section::Settings
    } else if heading.contains("접두사") || heading.contains("형식명") || heading.contains("prefix")
    {
        Section::Prefix
    } else if heading.contains("주제") || heading.contains("키워드") || heading.contains("topic")
    {
        Section::Topic
    } else if heading.contains("확장자")
        || heading.contains("형식 폴더")
        || heading.contains("format")
    {
        Section::Format
    } else {
        Section::Notes
    }
}

fn strip_bullet(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return rest.trim();
    }
    if let Some((num, rest)) = line.split_once(". ")
        && !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
    {
        return rest.trim();
    }
    line
}

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            for low in ch.to_lowercase() {
                out.push(low);
            }
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "custom".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_template_markdown_cleanly() {
        let rules = parse_rules_markdown(DEFAULT_RULES_TEMPLATE_KO);
        assert_eq!(rules.group_by_format, Some(true));
        assert_eq!(rules.min_group_size, Some(2));
        assert!(rules.prefix_rules.len() >= 4);
        assert!(rules.topic_rules.len() >= 5);
        assert!(rules.format_rules.len() >= 5);
    }

    #[test]
    fn parses_para_jd_pilot_rules_markdown() {
        let md = include_str!("../../../../rules/para_jd.md");
        let rules = parse_rules_markdown(md);

        assert_eq!(
            rules.algorithm_name.as_deref(),
            Some("PARA-JD-Hybrid-Adaptive")
        );
        assert_eq!(rules.max_folder_depth, Some(4));
        assert_eq!(rules.confidence_threshold, Some(0.78));
        assert_eq!(
            rules.fallback_folder.as_deref(),
            Some("00. Inbox/00.01. Needs_Review")
        );
        assert_eq!(
            rules.unnumbered_fallback_folder.as_deref(),
            Some("30. Resources/99. Etc")
        );
        assert!(rules.direct_taxonomy_mode);
        assert!(rules.never_touch_patterns.iter().any(|p| p == ".git/**"));
        assert!(
            rules
                .taxonomy_targets
                .iter()
                .any(|t| t == "20. Areas/21. Finance_Tax")
        );
        assert!(
            rules
                .taxonomy_targets
                .iter()
                .any(|t| t == "20. Areas/23. Career_Admin")
        );
        assert!(
            rules
                .taxonomy_targets
                .iter()
                .any(|t| t == "30. Resources/99. Etc")
        );
        assert_eq!(rules.fast_path_rules.len(), 22);

        // Fast-path R01, R02 (EXIF), R03, R04, R05 match accurately.
        assert_eq!(
            match_fast_path_rule(
                "ChromeSetup.exe",
                Some("exe"),
                None,
                None,
                &rules.fast_path_rules
            )
            .map(|m| m.target_dir),
            Some("00. Inbox/00.02. Installers_Temp".to_string())
        );
        let sample_exif = crate::extractor::ExifDate {
            year: 2026,
            month: 7,
            day: 14,
            hour: 15,
            minute: 32,
            second: 9,
        };
        let r02 = match_fast_path_rule(
            "DSC_0042.JPG",
            Some("jpg"),
            None,
            Some(&sample_exif),
            &rules.fast_path_rules,
        );
        assert_eq!(
            r02.as_ref().map(|m| m.target_dir.as_str()),
            Some("20. Areas/24. Media_Personal/2026/07")
        );
        assert_eq!(
            r02.as_ref().and_then(|m| m.suggested_filename.as_deref()),
            Some("2026-07-14_153209_DSC_0042.JPG")
        );
        // Without EXIF date, R02 MUST NOT fire.
        assert!(
            match_fast_path_rule(
                "DSC_0042.JPG",
                Some("jpg"),
                None,
                None,
                &rules.fast_path_rules
            )
            .is_none()
        );
        assert_eq!(
            match_fast_path_rule(
                "화면 캡처 2026-12-20.png",
                Some("png"),
                Some("2026-12-20T10:00:00Z"),
                None,
                &rules.fast_path_rules
            )
            .map(|m| m.target_dir),
            Some("30. Resources/34. Screenshots_Clips/2026-12".to_string())
        );
        assert_eq!(
            match_fast_path_rule(
                "영수증_12월.pdf",
                Some("pdf"),
                Some("2026-12-01T00:00:00Z"),
                None,
                &rules.fast_path_rules
            )
            .map(|m| m.target_dir),
            Some("20. Areas/21. Finance_Tax/2026".to_string())
        );
        assert_eq!(
            match_fast_path_rule("brand.fig", Some("fig"), None, None, &rules.fast_path_rules)
                .map(|m| m.target_dir),
            Some("30. Resources/32. Design_Assets".to_string())
        );
    }

    #[test]
    fn matches_custom_prefix_format_and_topic_rules() {
        let md = r#"
## 기본 정책
- group_by_format: true
- min_group_size: 3

## 형식명 접두사
- MYSTD, MS -> MyStandard

## 주제 키워드
- 사내 보안: 보안점검, 취약점, pentest

## 확장자 형식 폴더
- CAD: dwg, dxf
"#;
        let rules = parse_rules_markdown(md);
        assert_eq!(rules.min_group_size, Some(3));
        assert_eq!(
            match_custom_prefix("MYSTD-001.pdf", &rules.prefix_rules).map(|f| f.label),
            Some("MyStandard".to_string())
        );
        assert_eq!(
            match_custom_format(Some("dwg"), &rules.format_rules),
            Some((0, "CAD".to_string()))
        );
        assert_eq!(rules.topic_rules[0].label, "사내 보안");
    }

    #[test]
    fn parses_office_rules_and_binds_year_template_in_taxonomy() {
        let md = include_str!("../../../../rules/office_rules.md");
        let rules = parse_rules_markdown(md);

        assert_eq!(
            rules.algorithm_name.as_deref(),
            Some("Office-Topic-Year-KO")
        );
        assert!(rules.direct_taxonomy_mode);
        assert!(
            rules
                .taxonomy_targets
                .iter()
                .any(|t| t == "10. 회의기록/{mtime.year}")
        );
        assert!(
            rules
                .taxonomy_targets
                .iter()
                .any(|t| t == "70. 기술_규격/{mtime.year}")
        );
        assert!(
            !rules.taxonomy_targets.iter().any(|t| t.ends_with("/연도별"))
        );

        let resolved = interpolate_target_template(
            "10. 회의기록/{mtime.year}",
            Some("2025-05-10T09:00:00Z"),
            None,
        );
        assert_eq!(resolved, "10. 회의기록/2025");

        let resolved_no_mtime =
            interpolate_target_template("10. 회의기록/{mtime.year}", None, None);
        assert_eq!(resolved_no_mtime, "10. 회의기록");
    }
}
