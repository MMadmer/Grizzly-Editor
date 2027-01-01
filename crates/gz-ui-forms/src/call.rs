//! How the tabs run commands: off the UI thread, the answer posted back to the start of a frame.
//! The window and MCP so share one code path.

use std::sync::Arc;

use gz_app::{UiQueue, on_ui};
use gz_base::Origin;
use gz_editor::{Args, CmdError, Editor, Value};

/// Runs `name` with `args` as the window would (its origin) and hands the reply to `then` on the
/// UI thread at the start of the next frame.
pub fn call_then(
    editor: &Arc<Editor>,
    name: &'static str,
    args: Args,
    then: impl FnOnce(&Value, &egui::Context) + Send + 'static,
) {
    let ed = editor.clone();
    let origin = editor.ui_origin();
    let _task = editor.exec.spawn(async move {
        let reply = ed.call(name, args, origin).await;
        post_ui(&ed, move |ctx| then(&reply, ctx));
    });
}

/// Runs `f` on the UI thread at the start of the next frame, when there is a window.
pub fn post_ui(editor: &Editor, f: impl FnOnce(&egui::Context) + Send + 'static) {
    if let Ok(queue) = UiQueue::of(editor) {
        queue.post(move |_, ctx| {
            f(ctx);
            ctx.request_repaint();
        });
    }
}

/// Asks for a frame: what a task left in a tab's inbox is drawn.
pub fn wake_ui(editor: &Editor) {
    post_ui(editor, |_| {});
}

/// The reply said `ok`.
pub fn ok(reply: &Value) -> bool {
    reply.get("ok").and_then(Value::as_bool) == Some(true)
}

/// The reply's `error`, or a sentence when it has none.
pub fn error_text(reply: &Value) -> String {
    reply.get("error").and_then(Value::as_str).unwrap_or("The command failed.").to_owned()
}

/// Arguments from `(key, value)` pairs.
pub fn args<const N: usize>(pairs: [(&str, Value); N]) -> Args {
    let mut a = Args::new();
    for (k, v) in pairs {
        a.insert(k.to_owned(), v);
    }
    a
}

/// A string argument.
pub fn s(text: &str) -> Value {
    Value::String(text.to_owned())
}

/// Logs what a kit question returned, at its level.
pub fn log_line(editor: &Editor, line: Option<gz_base::Finding>) {
    if let Some(f) = line {
        editor.log.finding(&f);
    }
}

/// Who answers a kit question asked from the window.
pub fn asker(editor: &Editor) -> gz_ui::Asker {
    if editor.flags.unattended { gz_ui::Asker::Unattended } else { gz_ui::Asker::Ui }
}

/// Brings a tab up through the shell's own opener; a window-less editor has none to bring.
pub async fn open_tab(ed: &Arc<Editor>, kind: &str, origin: Origin) -> Result<(), CmdError> {
    let reply = ed.call("ui.tab", args([("action", s("open")), ("kind", s(kind))]), origin).await;
    if !ok(&reply) && reply.get("error").and_then(Value::as_str) != Some("the editor runs without a window") {
        return Err(CmdError::new("refused", error_text(&reply)));
    }
    Ok(())
}

/// Whether a tab of this kind is open; `false` without a window.
pub async fn is_open(ed: &Arc<Editor>, id: &'static str) -> Result<bool, CmdError> {
    match on_ui(ed, move |shell, _| Ok(shell.document_mut(id).is_some())).await {
        Ok(v) => Ok(v),
        Err(e) if e.code == "no_window" => Ok(false),
        Err(e) => Err(e),
    }
}
