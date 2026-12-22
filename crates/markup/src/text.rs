//! Small readings of a markdown text the gate's records share: its fenced code blocks and its prose, and the mark a
//! text not translated yet stands under. Markdown is read here as CommonMark reads it.

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

/// The fenced code blocks of a markdown text in order, each whole from its opening fence to its closing one.
pub fn fenced_blocks(text: &str) -> Vec<String> {
  Parser::new(text)
    .into_offset_iter()
    .filter_map(|(event, range)| match event {
      Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
        Some(text[range].trim_end_matches(['\n', '\r']).to_owned())
      }
      _ => None,
    })
    .collect()
}

/// A markdown text's prose: its text as read, with its code blocks, its code spans and its links read past,
/// and a line break where a block or a break stood.
pub fn prose(text: &str) -> String {
  let mut out = String::new();
  let mut code = 0usize;
  let mut link = 0usize;

  for event in Parser::new(text) {
    match event {
      Event::Start(Tag::CodeBlock(_)) => code += 1,
      Event::End(TagEnd::CodeBlock) => {
        code = code.saturating_sub(1);
        out.push('\n');
      }
      Event::Start(Tag::Link { .. } | Tag::Image { .. }) => link += 1,
      Event::End(TagEnd::Link | TagEnd::Image) => link = link.saturating_sub(1),
      Event::Text(words) if code == 0 && link == 0 => out.push_str(&words),
      Event::SoftBreak | Event::HardBreak => out.push('\n'),
      Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => out.push('\n'),
      _ => {}
    }
  }

  out
}
