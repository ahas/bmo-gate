//! The small readings the records share: the fenced blocks of a markdown text and its prose.

use gate_markup::text::{fenced_blocks, prose};

#[test]
fn a_fenced_block_is_read_whole_fence_and_all() {
  let text = "Before.\n\n```rust\nlet a = 1;\n```\n\nBetween.\n\n~~~~\nx\n~~~~\n";

  assert_eq!(fenced_blocks(text), ["```rust\nlet a = 1;\n```", "~~~~\nx\n~~~~"]);
  assert!(fenced_blocks("    indented code\n").is_empty());
  assert!(fenced_blocks("no code at all").is_empty());
}

#[test]
fn prose_reads_past_code_and_links() {
  let read = prose("A `span` and [a link](https://example.com) stay out.\n\n```\ncode\n```\n\n- an item\n");

  assert!(read.contains("A  and  stay out."), "{read}");
  assert!(read.contains("an item"), "{read}");
  assert!(!read.contains("code") && !read.contains("span") && !read.contains("link"), "{read}");
}
