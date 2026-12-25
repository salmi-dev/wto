//! Ordered-field JSON serialization and escaping for the `status` document
//! (R-JSN-01, R-JSN-02, R-JSN-04). Hand-rolled rather than a dependency
//! (design.md's "Hand-rolled JSON serialization" decision): the shape is
//! small, fixed, and specified byte-for-byte.

/// One `worktrees[]` element, holding exactly the twelve R-JSN-02 keys in
/// their documented order and types.
pub struct WorktreeJson {
    /// `current`: true for the one worktree containing the process cwd.
    pub current: bool,
    /// `name`: the worktree path relative to `baseDir` (`.` for `baseDir` itself).
    pub name: String,
    /// `branch`: the checked-out branch, or `(detached)`.
    pub branch: String,
    /// `remoteBranch`: the resolved upstream/remote reference, or `-`.
    pub remote_branch: String,
    /// `pr`: `#<n>` or `-`.
    pub pr: String,
    /// `prState`: the GitHub state, `unknown`, or `-`.
    pub pr_state: String,
    /// `prUrl`: the PR URL, or empty.
    pub pr_url: String,
    /// `tmuxSession`: the session name, or `-`.
    pub tmux_session: String,
    /// `state`: `missing`, `dirty`, or `clean`.
    pub state: String,
    /// `ahead`: commit count ahead of `remoteBranch`.
    pub ahead: i64,
    /// `behind`: commit count behind `remoteBranch`.
    pub behind: i64,
    /// `path`: the worktree's absolute path.
    pub path: String,
}

/// Escapes `value` per R-JSN-04: the canonical short escapes for backslash,
/// double quote, tab, carriage return, and newline, and the lowercase
/// six-character `\u00xx` escape for every other control character
/// U+0000-U+001F. Every other character passes through unchanged (this
/// contract does not require escaping non-ASCII or non-control characters).
pub fn escape_json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) <= 0x1f => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Renders `value` as a quoted, escaped JSON string.
fn json_string(value: &str) -> String {
    format!("\"{}\"", escape_json_string(value))
}

/// Renders one `worktrees[]` element in the exact R-JSN-02 key order.
fn render_worktree(worktree: &WorktreeJson) -> String {
    format!(
        "{{\"current\":{current},\"name\":{name},\"branch\":{branch},\"remoteBranch\":{remote_branch},\
         \"pr\":{pr},\"prState\":{pr_state},\"prUrl\":{pr_url},\"tmuxSession\":{tmux_session},\
         \"state\":{state},\"ahead\":{ahead},\"behind\":{behind},\"path\":{path}}}",
        current = worktree.current,
        name = json_string(&worktree.name),
        branch = json_string(&worktree.branch),
        remote_branch = json_string(&worktree.remote_branch),
        pr = json_string(&worktree.pr),
        pr_state = json_string(&worktree.pr_state),
        pr_url = json_string(&worktree.pr_url),
        tmux_session = json_string(&worktree.tmux_session),
        state = json_string(&worktree.state),
        ahead = worktree.ahead,
        behind = worktree.behind,
        path = json_string(&worktree.path),
    )
}

/// Renders the complete `status` document (R-JSN-01): a single line, in
/// `baseDir`/`worktrees` key order, followed by one trailing newline.
pub fn render_document(base_dir: &str, worktrees: &[WorktreeJson]) -> String {
    let mut out = String::new();
    out.push_str("{\"baseDir\":");
    out.push_str(&json_string(base_dir));
    out.push_str(",\"worktrees\":[");
    for (index, worktree) in worktrees.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&render_worktree(worktree));
    }
    out.push_str("]}\n");
    out
}

#[cfg(test)]
#[path = "json/tests.rs"]
mod tests;
