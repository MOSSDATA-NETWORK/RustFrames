use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use windows::Win32::Graphics::DirectWrite::*;
#[derive(Clone)]
enum Style {
    Header(u8),
    Bold,
    Italic,
    Code,
    Strike,
    Link(String),
    Body,
}
#[derive(Default)]
struct Document {
    chars: Vec<u16>,
    spans: Vec<(Style, DWRITE_TEXT_RANGE)>,
}
impl Document {
    fn push(&mut self, s: &str) {
        self.chars.extend(s.encode_utf16())
    }
    fn newline(&mut self) {
        if !self.chars.is_empty() && self.chars.last() != Some(&10) {
            self.chars.push(10)
        }
    }
    fn end(&mut self, style: Style, start: u32) {
        let len = self.chars.len() as u32 - start;
        if len > 0 {
            self.spans.push((
                style,
                DWRITE_TEXT_RANGE {
                    startPosition: start,
                    length: len,
                },
            ))
        }
    }
}
fn parse(src: &str) -> Document {
    let mut doc = Document::default();
    let mut stack = vec![];
    let mut lists = vec![];
    for ev in Parser::new_ext(
        src,
        Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TABLES
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_FOOTNOTES,
    ) {
        let pos = doc.chars.len() as u32;
        match ev {
            Event::Start(tag) => {
                let mut style = Style::Body;
                match tag {
                    Tag::Heading { level, .. } => {
                        doc.newline();
                        style = Style::Header(level as u8)
                    }
                    Tag::Strong | Tag::TableHead => style = Style::Bold,
                    Tag::Emphasis => style = Style::Italic,
                    Tag::Strikethrough => style = Style::Strike,
                    Tag::CodeBlock(_) => {
                        doc.newline();
                        style = Style::Code
                    }
                    Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                        style = Style::Link(dest_url.into_string())
                    }
                    Tag::List(start) => lists.push(start),
                    Tag::Item => {
                        doc.newline();
                        doc.push(&"   ".repeat(lists.len().saturating_sub(1)));
                        if let Some(Some(n)) = lists.last_mut() {
                            doc.push(&format!("{n}. "));
                            *n += 1
                        } else {
                            doc.push("• ")
                        }
                    }
                    Tag::BlockQuote(_) => {
                        doc.newline();
                        doc.push("▎ ");
                        style = Style::Italic
                    }
                    Tag::FootnoteDefinition(id) => doc.push(&format!("[{id}] ")),
                    _ => {}
                }
                stack.push((style, doc.chars.len() as u32))
            }
            Event::End(t) => {
                if let Some((style, start)) = stack.pop() {
                    doc.end(style, start)
                }
                match t {
                    TagEnd::List(_) => {
                        lists.pop();
                        doc.newline()
                    }
                    TagEnd::TableCell => doc.push("   │   "),
                    TagEnd::TableHead
                    | TagEnd::TableRow
                    | TagEnd::Heading(_)
                    | TagEnd::Item
                    | TagEnd::Paragraph
                    | TagEnd::CodeBlock
                    | TagEnd::BlockQuote(_) => doc.newline(),
                    _ => {}
                }
            }
            Event::Code(t) => {
                doc.push(&t);
                doc.end(Style::Code, pos)
            }
            Event::Text(t)
            | Event::Html(t)
            | Event::InlineHtml(t)
            | Event::InlineMath(t)
            | Event::DisplayMath(t) => doc.push(&t),
            Event::HardBreak | Event::SoftBreak => doc.newline(),
            Event::Rule => {
                doc.newline();
                doc.push("────────────\n")
            }
            Event::TaskListMarker(b) => doc.push(if b { "☑ " } else { "☐ " }),
            Event::FootnoteReference(id) => doc.push(&format!("[{id}]")),
        }
    }
    doc
}
pub struct Note {
    pub text: IDWriteTextLayout,
    links: Vec<(DWRITE_TEXT_RANGE, String)>,
    pub height: f32,
}
impl Note {
    pub unsafe fn create(
        dw: &IDWriteFactory,
        src: &str,
        size: f32,
        width: f32,
    ) -> windows::core::Result<Self> {
        let d = parse(src);
        let font = dw.CreateTextFormat(
            windows::core::w!("Microsoft YaHei UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            windows::core::w!("zh-CN"),
        )?;
        let text = dw.CreateTextLayout(&d.chars, &font, width, 1_000_000.)?;
        let mut links = vec![];
        for (style, r) in d.spans {
            match style {
                Style::Header(n) => {
                    text.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, r)?;
                    text.SetFontSize(size * (1.65 - f32::from(n) * 0.1), r)?
                }
                Style::Bold => text.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, r)?,
                Style::Italic => text.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?,
                Style::Code => text.SetFontFamilyName(windows::core::w!("Consolas"), r)?,
                Style::Strike => text.SetStrikethrough(true, r)?,
                Style::Link(s) if s.starts_with("https://") || s.starts_with("http://") => {
                    text.SetUnderline(true, r)?;
                    links.push((r, s))
                }
                _ => {}
            }
        }
        let mut metrics = DWRITE_TEXT_METRICS::default();
        text.GetMetrics(&mut metrics)?;
        Ok(Self {
            text,
            links,
            height: metrics.height,
        })
    }
    pub unsafe fn link(&self, x: f32, y: f32) -> Option<String> {
        let mut inside = Default::default();
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        self.text
            .HitTestPoint(x, y, &mut Default::default(), &mut inside, &mut hit)
            .ok()?;
        if !inside.as_bool() {
            return None;
        }
        self.links
            .iter()
            .find(|(r, _)| {
                (r.startPosition..r.startPosition + r.length).contains(&hit.textPosition)
            })
            .map(|(_, s)| s.clone())
    }
}
#[test]
fn rich() {
    let d = parse("# 标题\n**中文** *test* [链接](https://example.org)\n\n- [x] 好了");
    assert!(String::from_utf16_lossy(&d.chars).contains("☑"));
    assert!(d
        .spans
        .iter()
        .any(|(t, r)| matches!(t, Style::Link(_)) && r.length == 2));
}
