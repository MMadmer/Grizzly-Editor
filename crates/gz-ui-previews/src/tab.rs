//! How a command puts a tab up and answers with it: opened through the shell, the frames it owes
//! waited for, the document read.

use std::sync::Arc;
use std::time::Duration;

use gz_editor::{Args, CmdError, Editor, Origin};
use serde_json::{Map, Value, json};

/// The longest a command waits for what a tab loads.
pub const LOAD_WAIT: Duration = Duration::from_secs(60);

/// The frames an answer owes: drawn, and read again. Without a window there are none.
pub async fn owe_frames(editor: &Editor, n: u64) {
    if editor.frames.has_window() {
        let _ = editor.frames.after(n).await;
    }
}

/// Opens a tab through the shell's own opener (`ui.tab open`), so a person and an agent share
/// one path; an error reply becomes this command's error.
pub async fn open_tab(
    editor: &Arc<Editor>,
    kind: &str,
    path: Option<&str>,
    source: Option<&str>,
) -> Result<(), CmdError> {
    let mut args = Args::new();
    args.insert("action".into(), json!("open"));
    args.insert("kind".into(), json!(kind));
    if let Some(p) = path {
        args.insert("path".into(), json!(p));
    }
    if let Some(s) = source {
        args.insert("source".into(), json!(s));
    }
    let reply = editor.call("ui.tab", args, Origin::Mcp).await;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    let text = reply.get("error").and_then(Value::as_str).unwrap_or("the tab did not open").to_owned();
    let mut e = CmdError::invalid(text);
    if let Value::Object(mut data) = reply {
        data.remove("ok");
        data.remove("error");
        if !data.is_empty() {
            e = e.with_data(Value::Object(data));
        }
    }
    Err(e)
}

/// The open document of a tab, as the type it is.
pub fn doc<'a, T: 'static>(shell: &'a mut gz_app::ShellState, id: &str) -> Option<&'a mut T> {
    shell.document_mut(id).and_then(|d| d.as_any_mut()).and_then(|a| a.downcast_mut::<T>())
}

/// An answer's head and the tab's own fields after it.
#[must_use]
pub fn merge(head: Map<String, Value>, tail: Map<String, Value>) -> Value {
    let mut out = head;
    for (k, v) in tail {
        out.insert(k, v);
    }
    Value::Object(out)
}
