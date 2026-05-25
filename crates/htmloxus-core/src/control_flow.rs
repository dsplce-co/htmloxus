//! Detect and synthesise bare `for` / `if` / `if let` / `while let` / `match`
//! statements that appear as direct children inside `view! { … }`.
//!
//! `rstml` parses these as a `RawText` carrying the keyword plus header
//! tokens, followed by a sibling `NodeBlock` whose body is the inner JSX (and
//! is therefore *invalid* Rust on its own — `recover_block(true)` is what lets
//! us recover the tokens). We pair the two siblings, re-parse the block body
//! as JSX, and emit a real Rust statement that Dioxus `rsx!` accepts as a
//! child.

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use rstml::node::{Node, NodeBlock, RawText};

/// What kind of control-flow construct a `RawText` opens.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CtrlKind {
    For,
    If,
    IfLet,
    Match,
    While,
    WhileLet,
}

/// A `RawText` classified as the start of a control-flow construct.
pub(crate) struct CtrlHead {
    pub kind: CtrlKind,
    /// Tokens that appeared before the control keyword (often empty / pure
    /// whitespace). Should be emitted as a normal literal child.
    pub leading: TokenStream,
    /// Tokens from the keyword onward: `for x in xs`, `if cond`, `match scrut`,
    /// etc. — i.e. everything up to (but not including) the opening `{`.
    pub header: TokenStream,
}

/// Tag for an `else` / `else if` / `else if let` continuation that follows an
/// `if` arm.
pub(crate) enum ElseShape {
    /// Bare `else` — terminates the chain after this arm.
    Else,
    /// `else if HEAD` — continues the chain.
    ElseIf { header: TokenStream },
}

/// Look at the trailing portion of a `RawText` and decide whether it opens a
/// control-flow statement. Returns `None` if the RawText is plain text (or
/// trailing whitespace) with no recognisable keyword.
///
/// We scan top-level (depth-0) token trees because RawText, by construction,
/// is the flat slice of tokens between two structural nodes — it never
/// contains element tags or `{…}` blocks itself.
pub(crate) fn classify_raw(raw: &RawText) -> Option<CtrlHead> {
    let tokens = raw.to_token_stream();
    let trees: Vec<TokenTree> = tokens.into_iter().collect();

    // Find the LAST occurrence of a control keyword. This way, if the RawText
    // contains plain leading text followed by a keyword (e.g.
    // `"prefix" for x in xs`), we split correctly.
    let mut keyword_at: Option<(usize, CtrlKind)> = None;
    for (i, tt) in trees.iter().enumerate() {
        if let TokenTree::Ident(id) = tt {
            let s = id.to_string();
            let kind = match s.as_str() {
                "for" => Some(CtrlKind::For),
                "if" => {
                    // `if let` is decided when we see the next ident.
                    if matches!(
                        trees.get(i + 1),
                        Some(TokenTree::Ident(next)) if next.to_string() == "let"
                    ) {
                        Some(CtrlKind::IfLet)
                    } else {
                        Some(CtrlKind::If)
                    }
                }
                "match" => Some(CtrlKind::Match),
                "while" => {
                    if matches!(
                        trees.get(i + 1),
                        Some(TokenTree::Ident(next)) if next.to_string() == "let"
                    ) {
                        Some(CtrlKind::WhileLet)
                    } else {
                        Some(CtrlKind::While)
                    }
                }
                _ => None,
            };
            if let Some(k) = kind {
                keyword_at = Some((i, k));
            }
        }
    }

    let (idx, kind) = keyword_at?;
    let leading: TokenStream = trees[..idx].iter().cloned().collect();
    let header: TokenStream = trees[idx..].iter().cloned().collect();
    Some(CtrlHead {
        kind,
        leading,
        header,
    })
}

/// Extract the inner tokens of a `Node::Block`, regardless of whether rstml
/// classified it as a valid `syn::Block` or as recovered `InvalidBlock`.
pub(crate) fn try_block_body(node: &Node) -> Option<TokenStream> {
    match node {
        Node::Block(NodeBlock::Invalid(invalid)) => Some(invalid.body.clone()),
        Node::Block(NodeBlock::ValidBlock(block)) => {
            // Re-serialise the statements; this round-trips through quote
            // without losing tokens for our purposes (we hand the result back
            // to rstml which doesn't care about exact span fidelity).
            let mut ts = TokenStream::new();
            for stmt in &block.stmts {
                stmt.to_tokens(&mut ts);
            }
            Some(ts)
        }
        _ => None,
    }
}

/// Peek a sibling `RawText` for `else` / `else if [let]`.
///
/// We do not consume the RawText here — the caller decides whether to advance
/// past it. Returns `None` if the RawText is anything other than a pure
/// continuation (e.g. extra siblings between arms would prevent matching).
pub(crate) fn is_else_continuation(node: &Node) -> Option<ElseShape> {
    let raw = match node {
        Node::RawText(r) => r,
        _ => return None,
    };
    let tokens = raw.to_token_stream();
    let trees: Vec<TokenTree> = tokens.into_iter().collect();

    // Trim leading whitespace-ish — rstml gives us only real tokens here, so
    // there is nothing to trim. The first ident must be `else`.
    let mut iter = trees.iter();
    match iter.next()? {
        TokenTree::Ident(id) if id.to_string() == "else" => {}
        _ => return None,
    }
    match iter.next() {
        None => Some(ElseShape::Else),
        Some(TokenTree::Ident(id)) if id.to_string() == "if" => {
            let header: TokenStream = trees[..].iter().cloned().collect();
            // We pass the whole "else if …" header through so the emitted
            // chain reads naturally.
            Some(ElseShape::ElseIf { header })
        }
        _ => None,
    }
}
